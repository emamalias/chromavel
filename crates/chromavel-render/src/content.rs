//! Content: what a node draws, as a texture region in the node's local space
//! (SPEC-RND-001 section 6).

use std::hash::{Hash, Hasher};

use chromavel_core::{AssetHash, Color, Node, NodeKind, Rect};
use chromavel_text::Typesetter;

use crate::RenderError;
use crate::assets::{AssetTexture, AssetTextures};
use crate::atlas::{AtlasSlot, ContentAtlas};
use crate::swatch::SwatchAtlas;
use crate::texture::{Binding, Sampling, TextureHandle, TextureStore, Usage, texture_bytes};

/// Content of one node in its local space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Content {
    /// A texture or a swatch-atlas page.
    pub texture: TextureHandle,
    /// Where the texture maps in node-local units.
    pub local_rect: Rect,
    /// The sub-region of the texture shown, in texture coordinates (0 – 1).
    pub uv: Rect,
    /// Texels per local unit this was produced at.
    pub scale: f64,
}

/// The kind of node a producer draws (SPEC-RND-001 FR-13).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NodeKindTag {
    /// Artboards; their backgrounds are drawn by the compositor itself.
    Artboard,
    /// Groups; drawn through their children.
    Group,
    /// Parametric shapes.
    Shape,
    /// Placed images.
    Image,
    /// Text boxes.
    Text,
    /// Kinds this build does not know.
    Unknown,
}

impl NodeKindTag {
    /// The tag of `kind`.
    #[must_use]
    pub fn of(kind: &NodeKind) -> Self {
        match kind {
            NodeKind::Artboard(_) => Self::Artboard,
            NodeKind::Group(_) => Self::Group,
            NodeKind::Shape(_) => Self::Shape,
            NodeKind::Image(_) => Self::Image,
            NodeKind::Text(_) => Self::Text,
            NodeKind::Unknown(_) => Self::Unknown,
        }
    }
}

/// A key that changes whenever the produced pixels would change; with the node's ID it
/// names an entry of the content cache.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ContentKey(pub u64);

impl ContentKey {
    /// A key from anything hashable, deterministic within a build.
    #[must_use]
    pub fn of(value: &impl Hash) -> Self {
        let mut hasher = std::hash::DefaultHasher::new();
        value.hash(&mut hasher);
        Self(hasher.finish())
    }
}

/// Resolution content is produced at: `sqrt(2)^bucket` texels per local unit
/// (rendering-engine.md, "Scale buckets").
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ScaleBucket(pub i32);

impl ScaleBucket {
    /// Range of buckets: 2^-16 to 2^16 texels per unit.
    const LIMIT: i32 = 32;

    /// The smallest bucket not below `texels_per_unit`.
    #[must_use]
    pub fn for_scale(texels_per_unit: f64) -> Self {
        if !(texels_per_unit.is_finite() && texels_per_unit > 0.0) {
            return Self(0);
        }
        let bucket = (2.0 * texels_per_unit.log2() - 1e-9).ceil();
        // Clamped to ±LIMIT first, so the cast neither truncates nor wraps.
        #[expect(clippy::cast_possible_truncation, reason = "clamped to ±32")]
        let bucket = bucket.clamp(-f64::from(Self::LIMIT), f64::from(Self::LIMIT)) as i32;
        Self(bucket)
    }

    /// Texels per local unit of the bucket.
    #[must_use]
    pub fn scale(self) -> f64 {
        std::f64::consts::SQRT_2.powi(self.0)
    }
}

/// What content is asked for (SPEC-VEC-001 section 5).
#[derive(Clone, Copy, Debug)]
pub struct ProduceRequest<'a> {
    /// Resolution.
    pub scale_bucket: ScaleBucket,
    /// The part of the node's local space visible in the target, for producers that
    /// rasterize oversized content by region (SPEC-VEC-001 TR-3); others ignore it.
    pub visible: Rect,
    /// The layouts of text nodes (SPEC-TYP-001 section 5).
    pub text: &'a Typesetter,
}

/// What [`ContentProducer::produce`] returns.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ProduceResult {
    /// The content is ready.
    Ready(Content),
    /// The node draws nothing, for example a shape without fill.
    Empty,
    /// Production continues in later frames; the frame draws the placeholder, if any,
    /// and reports `FrameOutcome::Refining`.
    Pending {
        /// What to draw meanwhile.
        placeholder: Option<Content>,
    },
}

/// Draws one kind of node into content (SPEC-RND-001 FR-13). Registering a producer is
/// the only change needed to render a new kind (US-3).
pub trait ContentProducer {
    /// The kind of node it draws.
    fn kind(&self) -> NodeKindTag;
    /// Key that changes whenever the produced pixels would change.
    fn cache_key(&self, node: &Node, request: &ProduceRequest<'_>) -> ContentKey;
    /// Produces or schedules production.
    fn produce(
        &self,
        ctx: &mut ProduceContext<'_>,
        node: &Node,
        request: &ProduceRequest<'_>,
    ) -> ProduceResult;
}

/// What a producer can allocate.
pub struct ProduceContext<'a> {
    pub(crate) device: &'a wgpu::Device,
    pub(crate) queue: &'a wgpu::Queue,
    pub(crate) binding: &'a Binding,
    pub(crate) textures: &'a mut TextureStore,
    pub(crate) swatches: &'a mut SwatchAtlas,
    pub(crate) assets: &'a mut AssetTextures,
    pub(crate) frame: u64,
    pub(crate) max_dimension: u32,
    /// Textures created during this production, for the cache's accounting.
    pub(crate) created: Vec<TextureHandle>,
    pub(crate) atlas: &'a mut ContentAtlas,
    /// Atlas placements made during this production.
    pub(crate) slots: Vec<AtlasSlot>,
    /// An asset was missing: a pending result waits for an upload, not for later
    /// frames.
    pub(crate) awaiting_asset: bool,
    /// Texels rasterized on the CPU by this production (SPEC-VEC-001 TR-2).
    pub(crate) rasterized_texels: u64,
}

impl ProduceContext<'_> {
    /// A texture from `width` × `height` premultiplied RGBA8 pixels, rows top to bottom.
    ///
    /// # Errors
    ///
    /// [`RenderError::TargetTooLarge`] if a dimension is zero or exceeds the device
    /// limit; [`RenderError::Gpu`] if `rgba` has the wrong length.
    pub fn upload(
        &mut self,
        width: u32,
        height: u32,
        rgba: &[u8],
    ) -> Result<TextureHandle, RenderError> {
        if width == 0 || height == 0 || width > self.max_dimension || height > self.max_dimension {
            return Err(RenderError::TargetTooLarge(format!(
                "content {width} × {height}, limit {}",
                self.max_dimension
            )));
        }
        if rgba.len() as u64 != texture_bytes(width, height) {
            return Err(RenderError::Gpu(format!(
                "{} bytes for a {width} × {height} texture",
                rgba.len()
            )));
        }
        let handle = self.textures.create(
            self.device,
            self.binding,
            width,
            height,
            Usage::Content,
            Sampling::Linear,
        );
        if let Some(entry) = self.textures.get(handle) {
            self.queue.write_texture(
                entry.texture.as_image_copy(),
                rgba,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(width * 4),
                    rows_per_image: None,
                },
                wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
            );
        }
        self.created.push(handle);
        Ok(handle)
    }

    /// Content of `width` × `height` premultiplied RGBA8 pixels: placed in the shared
    /// content atlas when small, so that it batches with other nodes' content, or else
    /// in a texture of its own. Returns the texture and the pixels' texture coordinates.
    ///
    /// # Errors
    ///
    /// As [`Self::upload`].
    pub fn upload_content(
        &mut self,
        width: u32,
        height: u32,
        rgba: &[u8],
    ) -> Result<(TextureHandle, Rect), RenderError> {
        if rgba.len() as u64 == texture_bytes(width, height)
            && let Some((slot, uv)) = self.atlas.place(
                self.device,
                self.queue,
                self.binding,
                self.textures,
                (width, height),
                rgba,
            )
        {
            self.slots.push(slot);
            return Ok((slot.page, uv));
        }
        let texture = self.upload(width, height, rgba)?;
        Ok((texture, Rect::new(0.0, 0.0, 1.0, 1.0)))
    }

    /// The texture of asset `hash`, or `None` while it has none: the asset is then
    /// reported as wanted, and the frame waits for its upload instead of refining
    /// (SPEC-AST-001 FR-10). The texture belongs to the renderer, not to the content.
    pub fn asset(&mut self, hash: AssetHash) -> Option<AssetTexture> {
        let texture = self.assets.get(hash, self.frame);
        if texture.is_none() {
            self.awaiting_asset = true;
        }
        texture
    }

    /// Content of one color over the unit square, from the swatch atlas.
    pub fn swatch(&mut self, color: Color) -> Content {
        match self.swatches.swatch(self.queue, self.textures, color) {
            Some(content) => content,
            None => Content {
                texture: TextureHandle::NONE,
                local_rect: Rect::ZERO,
                uv: Rect::ZERO,
                scale: 1.0,
            },
        }
    }
}

/// Fill of the placeholder of an image whose texture is pending or missing
/// (SPEC-AST-001 FR-10); a missing asset's also carries the icon of SPEC-EDT-009 FR-74,
/// drawn by the scene.
pub const IMAGE_PLACEHOLDER: Color = Color::new(196.0 / 255.0, 196.0 / 255.0, 196.0 / 255.0, 1.0);

/// Image nodes: the asset's texture stretched over the node's size, sampled through
/// its mip chain (SPEC-AST-001 FR-10, FR-11).
#[derive(Clone, Copy, Debug, Default)]
pub struct ImageProducer;

impl ContentProducer for ImageProducer {
    fn kind(&self) -> NodeKindTag {
        NodeKindTag::Image
    }

    fn cache_key(&self, node: &Node, _request: &ProduceRequest<'_>) -> ContentKey {
        // Mipmapped sampling serves every scale from one texture.
        match node.kind() {
            NodeKind::Image(image) => ContentKey::of(&(
                image.asset(),
                image.size().width.to_bits(),
                image.size().height.to_bits(),
            )),
            _ => ContentKey(0),
        }
    }

    fn produce(
        &self,
        ctx: &mut ProduceContext<'_>,
        node: &Node,
        _request: &ProduceRequest<'_>,
    ) -> ProduceResult {
        let NodeKind::Image(image) = node.kind() else {
            return ProduceResult::Empty;
        };
        let size = image.size();
        if !(size.width > 0.0 && size.height > 0.0) {
            return ProduceResult::Empty;
        }
        match ctx.asset(image.asset()) {
            Some(texture) => ProduceResult::Ready(Content {
                texture: texture.texture,
                local_rect: size.to_rect(),
                uv: Rect::new(0.0, 0.0, 1.0, 1.0),
                scale: f64::from(texture.width) / size.width,
            }),
            None => {
                let swatch = ctx.swatch(IMAGE_PLACEHOLDER);
                ProduceResult::Pending {
                    placeholder: Some(Content {
                        local_rect: size.to_rect(),
                        ..swatch
                    }),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scale_buckets_are_powers_of_root_two_not_below_the_scale() {
        assert_eq!(ScaleBucket::for_scale(1.0), ScaleBucket(0));
        assert_eq!(ScaleBucket::for_scale(2.0), ScaleBucket(2));
        assert_eq!(ScaleBucket::for_scale(1.5), ScaleBucket(2));
        assert_eq!(ScaleBucket::for_scale(1.3), ScaleBucket(1));
        assert_eq!(ScaleBucket::for_scale(0.5), ScaleBucket(-2));
        assert_eq!(ScaleBucket::for_scale(0.0), ScaleBucket(0));
        assert_eq!(ScaleBucket::for_scale(1e30), ScaleBucket(32));
        assert!(ScaleBucket::for_scale(1.3).scale() >= 1.3);
    }

    #[test]
    fn content_keys_follow_the_value() {
        assert_eq!(ContentKey::of(&(1, 2)), ContentKey::of(&(1, 2)));
        assert_ne!(ContentKey::of(&(1, 2)), ContentKey::of(&(2, 1)));
    }
}
