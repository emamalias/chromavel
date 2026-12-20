//! Content: what a node draws, as a texture region in the node's local space
//! (SPEC-RND-001 section 6).

use std::hash::{Hash, Hasher};

use chromavel_core::{AssetHash, Color, ImageData, Node, NodeKind, Rect, Size};
use chromavel_text::Typesetter;

use crate::RenderError;
use crate::adjust::gpu::{AdjustPipelines, PassSpec};
use crate::adjust::{AdjustmentDef, AdjustmentRegistry, uniform_values};
use crate::assets::{AssetTexture, AssetTextures};
use crate::atlas::{AtlasSlot, ContentAtlas};
use crate::swatch::SwatchAtlas;
use crate::texture::{
    Binding, Sampling, TextureHandle, TextureStore, Usage, level_count, level_size, texture_bytes,
};
use crate::vector::{MAX_CONTENT_TEXELS, REGION_GRID_TEXELS};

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
    /// The adjustment definitions (SPEC-IMG-001 section 5).
    pub adjustments: &'a AdjustmentRegistry,
    /// Whether the node is drawn without its adjustments (SPEC-IMG-001 FR-22).
    pub unadjusted: bool,
    /// For an image node, the level-0 size of its asset's texture when it has one.
    pub(crate) image_texels: Option<[u32; 2]>,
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
    /// The adjustment pipeline (SPEC-IMG-001).
    pub(crate) adjust: &'a mut AdjustPipelines,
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

/// The active instances of an image's stack, in order (SPEC-IMG-001 section 3): known,
/// enabled and not an identity for their effective values; with their uniform values.
pub(crate) fn active_chain<'r>(
    registry: &'r AdjustmentRegistry,
    image: &ImageData,
) -> Vec<(&'r dyn AdjustmentDef, [f32; 4])> {
    crate::adjust::active(registry, image.adjustments())
        .into_iter()
        .map(|(def, values)| (def, uniform_values(def, &values)))
        .collect()
}

/// Which texels of which source level an adjusted image is produced from
/// (SPEC-IMG-001 section 5, "Resolution"); the result maps one to one to them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct ImagePlan {
    /// The source level.
    pub(crate) level: u32,
    /// The level's size in texels.
    pub(crate) level_size: [u32; 2],
    /// The produced region's origin in texels of the level.
    pub(crate) origin: [u32; 2],
    /// The produced region's size.
    pub(crate) size: [u32; 2],
}

impl ImagePlan {
    /// Where the produced region lies in local units of an image of `size`.
    pub(crate) fn local_rect(&self, size: Size) -> Rect {
        let sx = size.width / f64::from(self.level_size[0]);
        let sy = size.height / f64::from(self.level_size[1]);
        Rect::new(
            f64::from(self.origin[0]) * sx,
            f64::from(self.origin[1]) * sy,
            f64::from(self.origin[0] + self.size[0]) * sx,
            f64::from(self.origin[1] + self.size[1]) * sy,
        )
    }
}

/// Plans an adjusted image of `size` local units whose asset is `texels` at level 0,
/// asked for at `scale` texels per unit, with `visible` its visible part in local
/// units: the smallest level that covers the scale (level 0 when none does), all of it
/// up to 4,096 texels a side, else the visible region on the 256-texel grid (FR-19).
// TODO(TD-50): a level above the device's texture limit cannot be read; chains read one
// asset texture until tiled execution.
// TODO(TD-52): the result has no mip levels and is minified bilinearly up to 2.83 times.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "clamped to the level's size first"
)]
pub(crate) fn image_plan(
    texels: [u32; 2],
    size: Size,
    scale: f64,
    visible: Rect,
) -> Option<ImagePlan> {
    if !(size.width > 0.0 && size.height > 0.0 && scale.is_finite() && scale > 0.0) {
        return None;
    }
    let wanted = [size.width * scale, size.height * scale];
    let level = (0..level_count(texels))
        .rev()
        .find(|&level| {
            let [w, h] = level_size(texels, level);
            f64::from(w) >= wanted[0] && f64::from(h) >= wanted[1]
        })
        .unwrap_or(0);
    let level_size = level_size(texels, level);
    let max = MAX_CONTENT_TEXELS;
    if level_size[0] <= max && level_size[1] <= max {
        return Some(ImagePlan {
            level,
            level_size,
            origin: [0, 0],
            size: level_size,
        });
    }
    let grid = f64::from(REGION_GRID_TEXELS);
    let sx = f64::from(level_size[0]) / size.width;
    let sy = f64::from(level_size[1]) / size.height;
    let snap = |value: f64, per_unit: f64, up: bool, limit: u32| -> f64 {
        let cells = value * per_unit / grid;
        let edge = if up {
            cells.ceil() * grid + grid
        } else {
            cells.floor() * grid - grid
        };
        if edge.is_nan() {
            0.0
        } else {
            edge.clamp(0.0, f64::from(limit))
        }
    };
    let x0 = snap(visible.x0, sx, false, level_size[0]);
    let y0 = snap(visible.y0, sy, false, level_size[1]);
    let x1 = snap(visible.x1, sx, true, level_size[0]).min(x0 + f64::from(max));
    let y1 = snap(visible.y1, sy, true, level_size[1]).min(y0 + f64::from(max));
    if !(x1 > x0 && y1 > y0) {
        return None;
    }
    Some(ImagePlan {
        level,
        level_size,
        origin: [x0 as u32, y0 as u32],
        size: [(x1 - x0) as u32, (y1 - y0) as u32],
    })
}

/// Image nodes: the asset's texture stretched over the node's size, sampled through
/// its mip chain (SPEC-AST-001 FR-10, FR-11); with an adjustment chain, the chain's one
/// fused pass over the level that suits the scale (SPEC-IMG-001 section 5).
#[derive(Clone, Copy, Debug, Default)]
pub struct ImageProducer;

impl ImageProducer {
    /// The asset's texture as content, or the placeholder while it has none.
    fn unadjusted(ctx: &mut ProduceContext<'_>, image: &ImageData) -> ProduceResult {
        let size = image.size();
        match ctx.asset(image.asset()) {
            Some(texture) => ProduceResult::Ready(Content {
                texture: texture.texture,
                local_rect: size.to_rect(),
                uv: Rect::new(0.0, 0.0, 1.0, 1.0),
                scale: f64::from(texture.width) / size.width,
            }),
            None => Self::placeholder(ctx, size),
        }
    }

    fn placeholder(ctx: &mut ProduceContext<'_>, size: Size) -> ProduceResult {
        let swatch = ctx.swatch(IMAGE_PLACEHOLDER);
        ProduceResult::Pending {
            placeholder: Some(Content {
                local_rect: size.to_rect(),
                ..swatch
            }),
        }
    }
}

impl ContentProducer for ImageProducer {
    fn kind(&self) -> NodeKindTag {
        NodeKindTag::Image
    }

    fn cache_key(&self, node: &Node, request: &ProduceRequest<'_>) -> ContentKey {
        let NodeKind::Image(image) = node.kind() else {
            return ContentKey(0);
        };
        let base = (
            image.asset(),
            image.size().width.to_bits(),
            image.size().height.to_bits(),
        );
        let chain = if request.unadjusted {
            Vec::new()
        } else {
            active_chain(request.adjustments, image)
        };
        if chain.is_empty() {
            // Mipmapped sampling serves every scale from one texture.
            return ContentKey::of(&base);
        }
        let links: Vec<(&str, [u32; 4])> = chain
            .iter()
            .map(|(def, uniforms)| (def.id(), uniforms.map(f32::to_bits)))
            .collect();
        let plan = request.image_texels.and_then(|texels| {
            image_plan(
                texels,
                image.size(),
                request.scale_bucket.scale(),
                request.visible,
            )
        });
        ContentKey::of(&(base, links, plan))
    }

    fn produce(
        &self,
        ctx: &mut ProduceContext<'_>,
        node: &Node,
        request: &ProduceRequest<'_>,
    ) -> ProduceResult {
        let NodeKind::Image(image) = node.kind() else {
            return ProduceResult::Empty;
        };
        let size = image.size();
        if !(size.width > 0.0 && size.height > 0.0) {
            return ProduceResult::Empty;
        }
        let chain = if request.unadjusted {
            Vec::new()
        } else {
            active_chain(request.adjustments, image)
        };
        if chain.is_empty() {
            return Self::unadjusted(ctx, image);
        }
        let Some(texture) = ctx.asset(image.asset()) else {
            return Self::placeholder(ctx, size);
        };
        let Some(plan) = image_plan(
            [texture.width, texture.height],
            size,
            request.scale_bucket.scale(),
            request.visible,
        ) else {
            return ProduceResult::Empty;
        };
        let defs: Vec<&dyn AdjustmentDef> = chain.iter().map(|(def, _)| *def).collect();
        let Some(pipeline) = ctx.adjust.pipeline(ctx.device, &defs, ctx.frame) else {
            // FR-18: a chain that cannot be compiled draws the image unadjusted.
            return Self::unadjusted(ctx, image);
        };
        let target = ctx.textures.create(
            ctx.device,
            ctx.binding,
            plan.size[0],
            plan.size[1],
            Usage::Target,
            Sampling::Linear,
        );
        ctx.created.push(target);
        let params: Vec<[f32; 4]> = chain.iter().map(|(_, uniforms)| *uniforms).collect();
        if let (Some(source), Some(result)) =
            (ctx.textures.get(texture.texture), ctx.textures.get(target))
        {
            #[expect(clippy::cast_possible_wrap, reason = "below the texture limit")]
            let origin = [plan.origin[0] as i32, plan.origin[1] as i32];
            ctx.adjust.run(
                ctx.device,
                ctx.queue,
                pipeline,
                &PassSpec {
                    source: &source.view,
                    target: &result.texture,
                    origin,
                    level: plan.level,
                    params: &params,
                },
            );
        }
        ProduceResult::Ready(Content {
            texture: target,
            local_rect: plan.local_rect(size),
            uv: Rect::new(0.0, 0.0, 1.0, 1.0),
            scale: f64::from(plan.level_size[0]) / size.width,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_plans_take_the_level_of_the_scale_and_regions_above_4096() {
        // SPEC-IMG-001 section 5: the smallest level that covers the scale, whole up to
        // 4,096 texels a side.
        let size = Size::new(1000.0, 500.0);
        let all = size.to_rect();
        let plan = image_plan([1000, 500], size, 0.3, all).unwrap();
        assert_eq!(
            (plan.level, plan.size, plan.origin),
            (1, [500, 250], [0, 0])
        );
        assert_eq!(image_plan([1000, 500], size, 2.0, all).unwrap().level, 0);
        assert_eq!(image_plan([1000, 500], size, 0.0, all), None);

        // FR-19: the visible region on the 256-texel grid with a cell of margin.
        let size = Size::new(8192.0, 8192.0);
        let visible = Rect::new(1000.0, 1000.0, 2024.0, 2024.0);
        let plan = image_plan([8192, 8192], size, 1.0, visible).unwrap();
        assert_eq!(plan.level, 0);
        assert_eq!((plan.origin, plan.size), ([512, 512], [1792, 1792]));
        assert_eq!(
            plan.local_rect(size),
            Rect::new(512.0, 512.0, 2304.0, 2304.0)
        );
        // A pan within the same cell keeps the plan, so the cached result.
        let panned = Rect::new(1010.0, 1005.0, 2034.0, 2029.0);
        assert_eq!(image_plan([8192, 8192], size, 1.0, panned), Some(plan));
        // Never more than 4,096 a side, never outside the level.
        let plan = image_plan([8192, 8192], size, 1.0, size.to_rect()).unwrap();
        assert_eq!((plan.origin, plan.size), ([0, 0], [4096, 4096]));
        let edge = Rect::new(8000.0, 8000.0, 9000.0, 9000.0);
        let plan = image_plan([8192, 8192], size, 1.0, edge).unwrap();
        assert_eq!((plan.origin, plan.size), ([7680, 7680], [512, 512]));
    }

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
