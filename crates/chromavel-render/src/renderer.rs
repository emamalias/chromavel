//! The renderer: GPU state, pools and the executor of a frame's layers
//! (SPEC-RND-001 steps 1 – 3).

use std::collections::BTreeSet;

use chromavel_core::{Affine, AssetHash, ChangeSet, Color, Node, NodeId, NodeKind, PageId, Rect};

use crate::RenderError;
use crate::adjust::gpu::AdjustPipelines;
use crate::assets::{AssetImage, AssetTexture, AssetTextures};
use crate::atlas::ContentAtlas;
use crate::cache::ContentCache;
use crate::content::{Content, ContentProducer, ImageProducer};
use crate::frame::{Frame, Item};
use crate::gpu::{Gpu, GpuInfo};
use crate::icon;
use crate::invalidation::Invalidation;
use crate::overlay::OverlayList;
use crate::pipeline::{INSTANCE_BYTES, Instance, QuadPipelines};
use crate::readback::PendingReadback;
use crate::scene::{ExportArea, FrameOutcome, FrameSpec, RenderMode, RenderRequest, Viewport};
use crate::swatch::{SwatchAtlas, premultiplied_rgba8};
use crate::targets::TargetPool;
use crate::text::TextProducer;
use crate::texture::{self, Binding, Sampling, TextureHandle, TextureStore, Usage};
use crate::vector::VectorProducer;

#[cfg(not(target_arch = "wasm32"))]
use crate::gpu::AdapterPreference;

/// Settings of a renderer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RendererConfig {
    /// Background of the page around artboards in screen mode; from the UI theme.
    pub pasteboard: Color,
    /// One-device-pixel outline of artboards in screen mode.
    pub artboard_outline: Color,
    /// Color of the soft shadow around artboards in screen mode, at its darkest, next to
    /// the outline; it fades to nothing outward.
    pub artboard_shadow: Color,
    /// Budget for cached content and pooled targets (TR-3).
    pub cache_budget_bytes: u64,
    /// Budget for asset textures with their mip chains (SPEC-AST-001 section 5); the
    /// textures of the current frame are kept even above it.
    pub asset_budget_bytes: u64,
    /// Texels a settled screen frame may rasterize to refine content that is shown
    /// stale meanwhile (SPEC-VEC-001 TR-2); content a node has never had is produced
    /// regardless. At least 1.
    pub refine_texel_budget: u64,
}

impl RendererConfig {
    /// Default cache budget: 256 MiB.
    pub const DEFAULT_CACHE_BUDGET_BYTES: u64 = 256 * 1024 * 1024;
    /// Default asset-texture budget: 512 MiB, an 8,192-pixel square working copy with
    /// its mip chain (about 358 MiB) and some more.
    pub const DEFAULT_ASSET_BUDGET_BYTES: u64 = 512 * 1024 * 1024;
    /// Default refinement budget: 1,000,000 texels, about 4 ms in WebAssembly by the
    /// ADR-024 measurements.
    pub const DEFAULT_REFINE_TEXEL_BUDGET: u64 = 1_000_000;
}

impl Default for RendererConfig {
    /// The light theme's pasteboard, outline and shadow, and the default budgets.
    fn default() -> Self {
        Self {
            pasteboard: Color::from_rgba8(0xE5, 0xE5, 0xE5, 0xFF),
            artboard_outline: Color::from_rgba8(0x00, 0x00, 0x00, 0x33),
            artboard_shadow: Color::from_rgba8(0x00, 0x00, 0x00, 0x14),
            cache_budget_bytes: Self::DEFAULT_CACHE_BUDGET_BYTES,
            asset_budget_bytes: Self::DEFAULT_ASSET_BUDGET_BYTES,
            refine_texel_budget: Self::DEFAULT_REFINE_TEXEL_BUDGET,
        }
    }
}

/// What a renderer draws to.
pub enum RenderTarget {
    /// A browser canvas or a window.
    Surface {
        /// The instance the surface was created with.
        instance: wgpu::Instance,
        /// The surface.
        surface: wgpu::Surface<'static>,
    },
    /// Offscreen, on a native adapter: the CLI, tests and benchmarks. `render` draws
    /// into a texture the renderer keeps, at the size of `resize`.
    #[cfg(not(target_arch = "wasm32"))]
    Headless {
        /// Which adapter.
        adapter: AdapterPreference,
    },
}

/// Bytes the renderer holds on the GPU (`Renderer::memory_stats`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MemoryStats {
    /// All textures: content, swatches, pooled targets and assets.
    pub texture_bytes: u64,
    /// Asset textures with their mip chains, included in `texture_bytes`.
    pub asset_bytes: u64,
    /// Number of asset textures.
    pub assets: usize,
    /// Pooled isolation targets, included in `texture_bytes`.
    pub target_bytes: u64,
    /// Cached content, included in `texture_bytes`.
    pub content_bytes: u64,
    /// Number of live textures.
    pub textures: usize,
    /// Number of content-cache entries.
    pub content_entries: usize,
    /// Number of pooled isolation targets.
    pub targets: usize,
}

/// Counts of the last frame (`Renderer::stats`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RenderStats {
    /// Frames rendered so far.
    pub frame: u64,
    /// Draw calls of the last frame.
    pub draw_calls: u32,
    /// Render passes of the last frame.
    pub passes: u32,
    /// Content productions of the last frame (cache misses that called a producer).
    pub productions: u32,
    /// Content-cache entries evicted in the last frame (TR-3).
    pub evictions: u32,
    /// Asset textures evicted in the last frame.
    pub asset_evictions: u32,
    /// Whether the last frame's content and targets exceeded the cache budget even
    /// after eviction: it was drawn anyway (edge case "cache budget exceeded").
    pub over_budget: bool,
    /// Adjustment passes of the last frame (SPEC-IMG-001 T-5).
    pub adjustment_passes: u32,
    /// Adjustment pipelines compiled since the device was created (TR-12).
    pub adjustment_pipelines: u32,
    /// Adjustment chains that failed since the device was created (FR-18).
    pub adjustment_failures: u32,
}

/// The size of the screen target.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TargetSize {
    pub(crate) width_px: u32,
    pub(crate) height_px: u32,
    pub(crate) device_pixel_ratio: f64,
}

/// What the screen target last showed completely; with nothing dirty, the same request
/// draws nothing (FR-9).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Shown {
    page: PageId,
    viewport: Viewport,
    size: TargetSize,
}

struct SurfaceState {
    // Kept with the surface, for recovery.
    instance: wgpu::Instance,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    configured: bool,
}

/// The renderer for one canvas or for offscreen rendering.
pub struct Renderer {
    pub(crate) gpu: Gpu,
    surface: Option<SurfaceState>,
    pub(crate) config: RendererConfig,
    pub(crate) size: TargetSize,
    pub(crate) binding: Binding,
    pipelines: QuadPipelines,
    pub(crate) textures: TextureStore,
    pub(crate) swatches: SwatchAtlas,
    pub(crate) targets: TargetPool,
    pub(crate) cache: ContentCache,
    pub(crate) atlas: ContentAtlas,
    pub(crate) assets: AssetTextures,
    /// The adjustment pipeline's GPU state (SPEC-IMG-001).
    pub(crate) adjust: AdjustPipelines,
    pub(crate) producers: Vec<Box<dyn ContentProducer>>,
    pub(crate) checkerboard: TextureHandle,
    /// The missing-image icon (SPEC-EDT-009 FR-74).
    pub(crate) missing_icon: TextureHandle,
    /// Assets the store does not have: their images show the icon.
    pub(crate) missing: BTreeSet<AssetHash>,
    pub(crate) frame: Frame,
    instance_data: Vec<u8>,
    instance_buffer: Option<wgpu::Buffer>,
    draws: Vec<Draw>,
    pub(crate) stats: RenderStats,
    /// Whether something changed since `shown` was drawn.
    pub(crate) dirty: bool,
    /// The overlay of screen frames (SPEC-EDT-003 FR-20).
    pub(crate) overlay: OverlayList,
    shown: Option<Shown>,
    /// Device pixels per page unit of the last screen frame: a frame at another scale is
    /// moving (SPEC-VEC-001 section 5, "Settling").
    screen_scale: Option<f64>,
    /// The screen target of a headless renderer.
    offscreen: Option<wgpu::Texture>,
    /// The adapter a headless renderer asks for again after device loss.
    #[cfg(not(target_arch = "wasm32"))]
    headless: Option<AdapterPreference>,
}

/// One instanced draw of a layer.
#[derive(Clone, Debug)]
struct Draw {
    layer: usize,
    texture: TextureHandle,
    scissor: Option<[u32; 4]>,
    instances: std::ops::Range<u32>,
}

impl Renderer {
    /// Selects an adapter and creates the device for `target`.
    ///
    /// # Errors
    ///
    /// [`RenderError::Unavailable`] if no adapter or device can be had, the surface offers
    /// no 8-bit non-sRGB format, or a baseline capability is missing.
    pub async fn new(target: RenderTarget, config: RendererConfig) -> Result<Self, RenderError> {
        #[cfg(not(target_arch = "wasm32"))]
        let mut headless = None;
        let (gpu, surface) = match target {
            RenderTarget::Surface { instance, surface } => {
                let (gpu, config) = surface_gpu(&instance, &surface).await?;
                (
                    gpu,
                    Some(SurfaceState {
                        instance,
                        surface,
                        config,
                        configured: false,
                    }),
                )
            }
            #[cfg(not(target_arch = "wasm32"))]
            RenderTarget::Headless { adapter } => {
                headless = Some(adapter);
                (
                    Gpu::new(&Gpu::headless_adapter(adapter).await?).await?,
                    None,
                )
            }
        };
        let renderer = Self::with_gpu(gpu, surface, config);
        #[cfg(not(target_arch = "wasm32"))]
        let renderer = Self {
            headless,
            ..renderer
        };
        renderer.gpu.check()?;
        Ok(renderer)
    }

    /// Rebuilds the GPU state after [`RenderError::DeviceLost`] (FR-11): a new adapter
    /// and device, with empty caches and pools; the size, settings and producers stay,
    /// and the next frame is drawn in full.
    ///
    /// # Errors
    ///
    /// [`RenderError::Unavailable`] if no adapter or device can be had any more.
    pub async fn recover(&mut self) -> Result<(), RenderError> {
        let mut surface = self.surface.take();
        let gpu = match &mut surface {
            Some(state) => {
                let (gpu, config) = surface_gpu(&state.instance, &state.surface).await?;
                state.config = config;
                state.configured = false;
                gpu
            }
            #[cfg(not(target_arch = "wasm32"))]
            None => {
                let preference = self.headless.unwrap_or(AdapterPreference::Any);
                Gpu::new(&Gpu::headless_adapter(preference).await?).await?
            }
            #[cfg(target_arch = "wasm32")]
            None => return Err(RenderError::Unavailable("no surface to recover".to_owned())),
        };
        let mut fresh = Self::with_gpu(gpu, surface, self.config);
        fresh.producers = std::mem::take(&mut self.producers);
        fresh.overlay = std::mem::take(&mut self.overlay);
        fresh.missing = std::mem::take(&mut self.missing);
        fresh.stats.frame = self.stats.frame;
        #[cfg(not(target_arch = "wasm32"))]
        {
            fresh.headless = self.headless;
        }
        let TargetSize {
            width_px,
            height_px,
            device_pixel_ratio,
        } = self.size;
        *self = fresh;
        self.resize(width_px, height_px, device_pixel_ratio);
        self.gpu.check()
    }

    /// A headless renderer, waiting for the adapter natively.
    ///
    /// # Errors
    ///
    /// As [`Self::new`].
    #[cfg(not(target_arch = "wasm32"))]
    pub fn headless(
        adapter: AdapterPreference,
        config: RendererConfig,
    ) -> Result<Self, RenderError> {
        pollster::block_on(Self::new(RenderTarget::Headless { adapter }, config))
    }

    fn with_gpu(gpu: Gpu, surface: Option<SurfaceState>, config: RendererConfig) -> Self {
        let binding = Binding::new(&gpu.device);
        let pipelines = QuadPipelines::new(&gpu.device, &binding);
        let adjust = AdjustPipelines::new(&gpu.device);
        let mut textures = TextureStore::default();
        let swatches = SwatchAtlas::new(&gpu.device, &binding, &mut textures);
        let checkerboard = textures.create(
            &gpu.device,
            &binding,
            2,
            2,
            Usage::Content,
            Sampling::NearestRepeat,
        );
        if let Some(entry) = textures.get(checkerboard) {
            const LIGHT: [u8; 4] = [0xFF, 0xFF, 0xFF, 0xFF];
            const DARK: [u8; 4] = [0xCC, 0xCC, 0xCC, 0xFF];
            gpu.queue.write_texture(
                entry.texture.as_image_copy(),
                &[LIGHT, DARK, DARK, LIGHT].concat(),
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(8),
                    rows_per_image: None,
                },
                wgpu::Extent3d {
                    width: 2,
                    height: 2,
                    depth_or_array_layers: 1,
                },
            );
        }
        let (icon, levels) = icon::missing_image_icon();
        let icon_size = [icon::ICON_SIDE, icon::ICON_SIDE];
        let missing_icon = textures.create_levels(
            &gpu.device,
            &binding,
            icon_size,
            levels,
            Usage::Content,
            Sampling::Mipmapped,
        );
        if let Some(entry) = textures.get(missing_icon) {
            let mut offset = 0usize;
            for level in 0..levels {
                let [w, h] = texture::level_size(icon_size, level);
                #[expect(clippy::cast_possible_truncation, reason = "a slice length")]
                let bytes = texture::texture_bytes(w, h) as usize;
                gpu.queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &entry.texture,
                        mip_level: level,
                        origin: wgpu::Origin3d::ZERO,
                        aspect: wgpu::TextureAspect::All,
                    },
                    &icon[offset..offset + bytes],
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(w * 4),
                        rows_per_image: None,
                    },
                    wgpu::Extent3d {
                        width: w,
                        height: h,
                        depth_or_array_layers: 1,
                    },
                );
                offset += bytes;
            }
        }
        Self {
            gpu,
            surface,
            config,
            size: TargetSize {
                width_px: 0,
                height_px: 0,
                device_pixel_ratio: 1.0,
            },
            binding,
            pipelines,
            textures,
            swatches,
            targets: TargetPool::default(),
            cache: ContentCache::default(),
            atlas: ContentAtlas::default(),
            assets: AssetTextures::default(),
            adjust,
            producers: vec![
                Box::new(VectorProducer::new()),
                Box::new(ImageProducer),
                Box::new(TextProducer::new()),
            ],
            checkerboard,
            missing_icon,
            missing: BTreeSet::new(),
            frame: Frame::default(),
            instance_data: Vec::new(),
            instance_buffer: None,
            draws: Vec::new(),
            stats: RenderStats::default(),
            dirty: true,
            overlay: OverlayList::default(),
            shown: None,
            screen_scale: None,
            offscreen: None,
            #[cfg(not(target_arch = "wasm32"))]
            headless: None,
        }
    }

    /// What the renderer runs on.
    #[must_use]
    pub fn info(&self) -> &GpuInfo {
        &self.gpu.info
    }

    /// The renderer's settings.
    #[must_use]
    pub fn config(&self) -> &RendererConfig {
        &self.config
    }

    /// Follows a change of the screen target's size (device pixels) or device-pixel
    /// ratio. A zero size pauses screen rendering until the next resize; sizes are
    /// clamped to the device's texture limit, and a ratio that is not finite and
    /// positive counts as 1.
    pub fn resize(&mut self, width_px: u32, height_px: u32, device_pixel_ratio: f64) {
        let max = self.gpu.info.max_texture_dimension_2d;
        self.dirty = true;
        self.size = TargetSize {
            width_px: width_px.min(max),
            height_px: height_px.min(max),
            device_pixel_ratio: if device_pixel_ratio.is_finite() && device_pixel_ratio > 0.0 {
                device_pixel_ratio
            } else {
                1.0
            },
        };
        if let Some(surface) = &mut self.surface
            && self.size.width_px > 0
            && self.size.height_px > 0
        {
            surface.config.width = self.size.width_px;
            surface.config.height = self.size.height_px;
            surface.surface.configure(&self.gpu.device, &surface.config);
            surface.configured = true;
        }
    }

    /// The screen target's size in device pixels.
    #[must_use]
    pub fn size_px(&self) -> (u32, u32) {
        (self.size.width_px, self.size.height_px)
    }

    /// Registers `producer` for its node kind, replacing the producer registered for that
    /// kind before (FR-13). Cached content is dropped, since it may come from the old one.
    pub fn register_producer(&mut self, producer: Box<dyn ContentProducer>) {
        self.cache.clear(&mut self.textures);
        self.dirty = true;
        let kind = producer.kind();
        self.producers.retain(|existing| existing.kind() != kind);
        self.producers.push(producer);
    }

    /// Whether the next [`Self::render`] would draw: something changed since the last
    /// complete frame. A new viewport or page also draws, without being reported here.
    #[must_use]
    pub fn needs_frame(&self) -> bool {
        self.dirty
    }

    /// Drops all cached content and marks the next frame dirty: for another document,
    /// whose changes the renderer has not seen.
    pub fn invalidate(&mut self) {
        self.cache.clear(&mut self.textures);
        self.dirty = true;
    }

    /// Marks the next frame dirty and keeps cached content: for changes outside the
    /// document whose content keys change, such as fonts the typesetter registered.
    pub fn redraw(&mut self) {
        self.dirty = true;
    }

    /// Sets the pasteboard color of screen mode, which follows the UI theme
    /// (SPEC-EDT-001 section 5); the next frame draws with it.
    pub fn set_pasteboard(&mut self, color: Color) {
        if self.config.pasteboard != color {
            self.config.pasteboard = color;
            self.dirty = true;
        }
    }

    /// Follows a transaction's changes (FR-10): drops the content they invalidate and
    /// marks the next frame dirty, by the table of SPEC-RND-001 section 6.
    pub fn apply_changes(&mut self, changes: &ChangeSet) {
        let Invalidation { dirty, drop } = Invalidation::of(changes.iter());
        self.cache.remove_nodes(&mut self.textures, &drop);
        self.dirty |= dirty;
    }

    /// Drops the cached content of `nodes` and marks the next frame to be drawn, as a
    /// change of their adjustments does: for the compare preview, which changes what
    /// they show without changing the document (SPEC-IMG-001 FR-22).
    pub fn invalidate_nodes(&mut self, nodes: &[chromavel_core::NodeId]) {
        if nodes.is_empty() {
            return;
        }
        self.cache.remove_nodes(&mut self.textures, nodes);
        self.dirty = true;
    }

    /// Renders `request` to the surface and presents it; a headless renderer draws into
    /// its own texture. When nothing changed since the same page and viewport were last
    /// drawn completely, it does no GPU work and returns [`FrameOutcome::Skipped`]
    /// (FR-9).
    ///
    /// # Errors
    ///
    /// [`RenderError::DeviceLost`] once the device is lost; [`RenderError::Gpu`] on a
    /// validation error or a lost surface.
    pub fn render(&mut self, request: &RenderRequest<'_>) -> Result<FrameOutcome, RenderError> {
        self.gpu.check()?;
        if !matches!(request.mode, RenderMode::Screen { .. }) {
            return Err(RenderError::InvalidRequest(
                "the surface shows screen mode; export renders offscreen".to_owned(),
            ));
        }
        let RenderMode::Screen { viewport } = request.mode else {
            return Ok(FrameOutcome::Skipped);
        };
        let shown = Shown {
            page: request.page,
            viewport,
            size: self.size,
        };
        if !self.dirty && self.shown == Some(shown) {
            self.stats = RenderStats {
                frame: self.stats.frame,
                ..RenderStats::default()
            };
            return Ok(FrameOutcome::Skipped);
        }
        let Some(refining) = self.build(request)? else {
            return Ok(FrameOutcome::Skipped);
        };
        if !self.execute_to_surface()? {
            return Ok(FrameOutcome::Skipped);
        }
        if refining {
            // Pending content asks for another frame.
            self.dirty = true;
            return Ok(FrameOutcome::Refining);
        }
        self.dirty = false;
        self.shown = Some(shown);
        Ok(FrameOutcome::Complete)
    }

    /// The number of adjustment chains that failed to compile since the last call
    /// (SPEC-IMG-001 FR-18): the session reports `adjust.shader_failed` once.
    pub fn take_adjustment_failures(&mut self) -> u32 {
        std::mem::take(&mut self.adjust.untaken)
    }

    /// Renders `request` into an offscreen target and starts reading it back (FR-8):
    /// screen mode at the size of [`Self::resize`], export mode at the size of its area.
    /// Natively, `wait()` for the image; in browsers, poll it once per task.
    ///
    /// # Errors
    ///
    /// [`RenderError::TargetTooLarge`] for a zero-size target or one above the device
    /// limit; [`RenderError::InvalidRequest`] for an export of something that is not an
    /// artboard on the page, or with a scale that is not positive and finite;
    /// [`RenderError::DeviceLost`] once the device is lost.
    pub fn render_to_image(
        &mut self,
        request: &RenderRequest<'_>,
    ) -> Result<PendingReadback, RenderError> {
        self.render_to_image_settled(request)
            .map(|(readback, _)| readback)
    }

    /// [`Self::render_to_image`], and whether some content was pending, such as an
    /// image still loading, so that the picture shows a placeholder for it: the
    /// export task draws such a tile again after the decode (SPEC-EXP-001 FR-20).
    ///
    /// # Errors
    ///
    /// As [`Self::render_to_image`].
    pub fn render_to_image_settled(
        &mut self,
        request: &RenderRequest<'_>,
    ) -> Result<(PendingReadback, bool), RenderError> {
        self.gpu.check()?;
        let Some(refining) = self.build(request)? else {
            return Err(RenderError::TargetTooLarge(format!(
                "empty target {} × {}",
                self.size.width_px, self.size.height_px
            )));
        };
        Ok((self.execute_to_image()?, refining))
    }

    /// Builds the frame of `request`; `None` for a zero-size target, else whether some
    /// content is pending.
    fn build(&mut self, request: &RenderRequest<'_>) -> Result<Option<bool>, RenderError> {
        self.stats.productions = 0;
        self.stats.evictions = 0;
        self.stats.asset_evictions = 0;
        self.stats.over_budget = false;
        self.adjust.passes = 0;
        let built = self.build_mode(request)?;
        self.stats.adjustment_passes = self.adjust.passes;
        self.stats.adjustment_pipelines = self.adjust.compiled;
        self.stats.adjustment_failures = self.adjust.failures;
        self.enforce_budget();
        self.enforce_asset_budget();
        let freed = self.cache.take_freed();
        self.atlas.release(&mut self.textures, freed);
        self.stats.over_budget =
            self.cache.bytes() + self.targets.bytes() > self.config.cache_budget_bytes;
        Ok(built)
    }

    /// Evicts content not used in this frame while content and pooled targets exceed the
    /// budget (TR-3).
    pub(crate) fn enforce_budget(&mut self) {
        let limit = self
            .config
            .cache_budget_bytes
            .saturating_sub(self.targets.bytes());
        self.stats.evictions += self
            .cache
            .evict(&mut self.textures, limit, self.stats.frame);
    }

    /// Evicts asset textures not used in this frame above their budget; content
    /// showing them is dropped, so the producer asks for them again when they are seen.
    fn enforce_asset_budget(&mut self) {
        // Content drawn from the cache shows its asset texture without marking it
        // used: the frame still draws it.
        let shown = self.cache.shown_in(self.stats.frame);
        let evicted = self.assets.evict(
            &mut self.textures,
            self.config.asset_budget_bytes,
            self.stats.frame,
            &shown,
        );
        self.stats.asset_evictions = u32::try_from(evicted.len()).unwrap_or(u32::MAX);
        for texture in evicted {
            self.cache.remove_showing(&mut self.textures, texture);
        }
    }

    /// Uploads the decoded pixels of asset `hash` with their mip chain (SPEC-AST-001
    /// step 7), replacing a texture it had, and marks the next frame dirty. The pixels
    /// can be released afterwards (TR-4).
    ///
    /// # Errors
    ///
    /// [`RenderError::TargetTooLarge`] if a side is zero or exceeds the device limit;
    /// [`RenderError::InvalidRequest`] if `levels` is not the full chain or `pixels` has
    /// the wrong length.
    pub fn upload_image(
        &mut self,
        hash: AssetHash,
        image: &AssetImage<'_>,
    ) -> Result<(), RenderError> {
        let max = self.gpu.info.max_texture_dimension_2d;
        let size = [image.width, image.height];
        if image.width == 0 || image.height == 0 || image.width > max || image.height > max {
            return Err(RenderError::TargetTooLarge(format!(
                "image {} × {}, limit {max}",
                image.width, image.height
            )));
        }
        if image.levels != texture::level_count(size) {
            return Err(RenderError::InvalidRequest(format!(
                "{} mip levels for a {} × {} image",
                image.levels, image.width, image.height
            )));
        }
        let expected: u64 = (0..image.levels)
            .map(|level| {
                let [w, h] = texture::level_size(size, level);
                texture::texture_bytes(w, h)
            })
            .sum();
        if image.pixels.len() as u64 != expected {
            return Err(RenderError::InvalidRequest(format!(
                "{} bytes for a {} × {} image with {} levels, expected {expected}",
                image.pixels.len(),
                image.width,
                image.height,
                image.levels
            )));
        }
        let handle = self.textures.create_levels(
            &self.gpu.device,
            &self.binding,
            size,
            image.levels,
            Usage::Content,
            Sampling::Mipmapped,
        );
        if let Some(entry) = self.textures.get(handle) {
            let mut offset = 0usize;
            for level in 0..image.levels {
                let [w, h] = texture::level_size(size, level);
                // Within `expected`, checked above, which fits the address space.
                #[expect(clippy::cast_possible_truncation, reason = "a slice length")]
                let bytes = texture::texture_bytes(w, h) as usize;
                self.gpu.queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &entry.texture,
                        mip_level: level,
                        origin: wgpu::Origin3d::ZERO,
                        aspect: wgpu::TextureAspect::All,
                    },
                    &image.pixels[offset..offset + bytes],
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(w * 4),
                        rows_per_image: None,
                    },
                    wgpu::Extent3d {
                        width: w,
                        height: h,
                        depth_or_array_layers: 1,
                    },
                );
                offset += bytes;
            }
        }
        self.missing.remove(&hash);
        let texture = AssetTexture {
            texture: handle,
            width: image.width,
            height: image.height,
        };
        if let Some(old) = self
            .assets
            .insert(&mut self.textures, hash, texture, self.stats.frame)
        {
            self.cache.remove_showing(&mut self.textures, old);
        }
        self.dirty = true;
        Ok(())
    }

    /// Marks asset `hash` as missing from the store, or no longer missing: images of a
    /// missing asset show the placeholder with the missing-image icon, those still
    /// loading the plain placeholder (SPEC-EDT-009 FR-74).
    pub fn set_asset_missing(&mut self, hash: AssetHash, missing: bool) {
        let changed = if missing {
            self.missing.insert(hash)
        } else {
            self.missing.remove(&hash)
        };
        self.dirty |= changed;
    }

    /// Forgets which assets are missing.
    pub fn clear_missing_assets(&mut self) {
        self.dirty |= !self.missing.is_empty();
        self.missing.clear();
    }

    /// Assets the image producer found without a texture since the last call, in hash
    /// order: the session asks the host to decode them.
    pub fn take_wanted_assets(&mut self) -> Vec<AssetHash> {
        self.assets.take_wanted()
    }

    /// Whether asset `hash` has a texture.
    #[must_use]
    pub fn has_asset(&self, hash: AssetHash) -> bool {
        self.assets.contains(hash)
    }

    fn build_mode(&mut self, request: &RenderRequest<'_>) -> Result<Option<bool>, RenderError> {
        match request.mode {
            RenderMode::Screen { viewport } => {
                let TargetSize {
                    width_px,
                    height_px,
                    device_pixel_ratio,
                } = self.size;
                if width_px == 0 || height_px == 0 {
                    return Ok(None);
                }
                let scale = viewport.zoom * device_pixel_ratio;
                // Any change counts: a gesture moves by small steps.
                let moving = self
                    .screen_scale
                    .is_some_and(|last| last.to_bits() != scale.to_bits());
                self.screen_scale = Some(scale);
                let refine_texels = if moving {
                    0
                } else {
                    self.config.refine_texel_budget.max(1)
                };
                let refining = self.build_frame(
                    request.document,
                    request.page,
                    request.text,
                    request.adjustments,
                    request.unadjusted,
                    &FrameSpec {
                        page_to_pixels: viewport.page_to_pixels(device_pixel_ratio),
                        size: [width_px, height_px],
                        clear: Some(self.config.pasteboard),
                        decorations: true,
                        only: None,
                        omit_background: None,
                        refine_texels,
                    },
                );
                self.push_overlay(device_pixel_ratio, [width_px, height_px]);
                Ok(Some(refining))
            }
            RenderMode::Export {
                area,
                scale,
                background,
                omit_artboard_background,
                tile,
            } => {
                if !(scale.is_finite() && scale > 0.0) {
                    return Err(RenderError::InvalidRequest(format!("export scale {scale}")));
                }
                let (region, only) = export_region(request, &area)?;
                let output = export_size(region, scale)?;
                let (origin, size) = match tile {
                    None => ([0, 0], output),
                    Some(tile) => {
                        let inside = tile.width > 0
                            && tile.height > 0
                            && tile
                                .x
                                .checked_add(tile.width)
                                .is_some_and(|x| x <= output[0])
                            && tile
                                .y
                                .checked_add(tile.height)
                                .is_some_and(|y| y <= output[1]);
                        if !inside {
                            return Err(RenderError::InvalidRequest(format!(
                                "tile {tile:?} outside the output {} × {}",
                                output[0], output[1]
                            )));
                        }
                        ([tile.x, tile.y], [tile.width, tile.height])
                    }
                };
                let max = self.gpu.info.max_texture_dimension_2d;
                if size[0] > max || size[1] > max {
                    return Err(RenderError::TargetTooLarge(format!(
                        "{} × {} exceeds the device limit {max}",
                        size[0], size[1]
                    )));
                }
                // Whole-pixel tile origins and one scale for every tile: a stitched
                // output is the untiled picture (SPEC-EXP-001 FR-22).
                let page_to_pixels =
                    Affine::translate((-f64::from(origin[0]), -f64::from(origin[1])))
                        * Affine::scale(scale)
                        * Affine::translate(-region.origin().to_vec2());
                let omit_background = match area {
                    ExportArea::Artboard(id) if omit_artboard_background => Some(id),
                    _ => None,
                };
                Ok(Some(self.build_frame(
                    request.document,
                    request.page,
                    request.text,
                    request.adjustments,
                    request.unadjusted,
                    &FrameSpec {
                        page_to_pixels,
                        size,
                        clear: background,
                        decorations: false,
                        only,
                        omit_background,
                        refine_texels: u64::MAX,
                    },
                )))
            }
        }
    }

    /// Bytes held on the GPU.
    #[must_use]
    pub fn memory_stats(&self) -> MemoryStats {
        MemoryStats {
            texture_bytes: self.textures.bytes(),
            asset_bytes: self.assets.bytes(),
            assets: self.assets.len(),
            target_bytes: self.targets.bytes(),
            content_bytes: self.cache.bytes(),
            textures: self.textures.len(),
            content_entries: self.cache.len(),
            targets: self.targets.len(),
        }
    }

    /// Counts of the last frame.
    #[must_use]
    pub fn stats(&self) -> RenderStats {
        self.stats
    }

    /// Destroys the device, as a driver reset would; the next frame reports
    /// [`RenderError::DeviceLost`]. For testing recovery.
    pub fn destroy_device(&self) {
        // wgpu reports a destroyed device once its queue is empty: let it empty first.
        let _ = self.gpu.device.poll(wgpu::PollType::wait_indefinitely());
        self.gpu.device.destroy();
    }

    /// Content of one solid color, from the swatch atlas.
    pub(crate) fn swatch(&mut self, color: Color) -> Content {
        if let Some(content) = self.swatches.swatch(&self.gpu.queue, &self.textures, color) {
            return content;
        }
        // The atlas is full: start it again. Cached content made from earlier swatches
        // would show other colors, so it is dropped with them; this frame's earlier
        // items keep their colors only if the atlas is not full again before it ends,
        // which takes 65,536 distinct colors in one frame.
        self.swatches.reset();
        self.cache.clear(&mut self.textures);
        self.swatches
            .swatch(&self.gpu.queue, &self.textures, color)
            .unwrap_or(Content {
                texture: TextureHandle::NONE,
                local_rect: Rect::ZERO,
                uv: Rect::ZERO,
                scale: 1.0,
            })
    }

    /// Premultiplied clear color of `color` for a render pass.
    pub(crate) fn clear_color(color: Option<Color>) -> [f64; 4] {
        color.map_or([0.0; 4], |color| {
            premultiplied_rgba8(color).map(|code| f64::from(code) / 255.0)
        })
    }

    /// Executes the frame's layers into `root`, whose format is `format`, and returns the
    /// encoder with the passes recorded.
    fn encode(
        &mut self,
        root: &wgpu::TextureView,
        format: wgpu::TextureFormat,
    ) -> Result<wgpu::CommandEncoder, RenderError> {
        let frame_number = self.stats.frame;
        let max = self.gpu.info.max_texture_dimension_2d;
        self.targets.release_all();
        // Targets for every layer but the root.
        let mut targets = Vec::with_capacity(self.frame.layers().len());
        for (index, layer) in self.frame.layers().iter().enumerate() {
            if index == 0 || layer.size[0] == 0 || layer.size[1] == 0 {
                targets.push(None);
            } else {
                targets.push(Some(self.targets.acquire(
                    &self.gpu.device,
                    &self.binding,
                    &mut self.textures,
                    layer.size[0].min(max),
                    layer.size[1].min(max),
                    max,
                    frame_number,
                )));
            }
        }

        // Instances and draws of every layer, in one buffer.
        self.instance_data.clear();
        self.draws.clear();
        let mut count: u32 = 0;
        for (index, layer) in self.frame.layers().iter().enumerate() {
            // A pooled target may be larger than its layer; clip space spans the texture.
            let pass_size = match targets.get(index) {
                Some(Some(target)) => [target.width, target.height],
                _ => layer.size,
            };
            let mut scissor: Option<[u32; 4]> = None;
            for item in &layer.items {
                let (texture, instance) = match *item {
                    Item::Quad { texture, instance } => (texture, instance),
                    Item::Scissor(rect) => {
                        scissor = rect.map(|rect| scissor_within(rect, layer.size));
                        continue;
                    }
                    Item::Layer {
                        index: child,
                        bounds,
                        opacity,
                    } => {
                        let (Some(Some(target)), Some(child_layer)) =
                            (targets.get(child), self.frame.layers().get(child))
                        else {
                            continue;
                        };
                        let uv = Rect::new(
                            0.0,
                            0.0,
                            f64::from(child_layer.size[0]) / f64::from(target.width),
                            f64::from(child_layer.size[1]) / f64::from(target.height),
                        );
                        (
                            target.handle,
                            Instance {
                                to_pixels: crate::frame::unit_to(
                                    bounds,
                                    chromavel_core::Affine::IDENTITY,
                                ),
                                uv,
                                opacity,
                            },
                        )
                    }
                };
                if scissor.is_some_and(|[_, _, w, h]| w == 0 || h == 0) || instance.opacity <= 0.0 {
                    continue;
                }
                instance.write(pass_size, &mut self.instance_data);
                match self.draws.last_mut() {
                    Some(draw)
                        if draw.layer == index
                            && draw.texture == texture
                            && draw.scissor == scissor
                            && draw.instances.end == count =>
                    {
                        draw.instances.end += 1;
                    }
                    _ => self.draws.push(Draw {
                        layer: index,
                        texture,
                        scissor,
                        instances: count..count + 1,
                    }),
                }
                count += 1;
            }
        }
        self.upload_instances();

        let mut encoder = self
            .gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        let mut draw_calls = 0;
        let mut passes = 0;
        for index in (0..self.frame.layers().len()).rev() {
            let layer = &self.frame.layers()[index];
            if index != 0 && (layer.size[0] == 0 || layer.size[1] == 0) {
                continue;
            }
            let (view, layer_format) = if index == 0 {
                (root, format)
            } else {
                let Some(Some(target)) = targets.get(index) else {
                    continue;
                };
                let Some(entry) = self.textures.get(target.handle) else {
                    continue;
                };
                (&entry.view, texture::FORMAT)
            };
            let [r, g, b, a] = layer.clear;
            let pipeline = self.pipelines.get(&self.gpu.device, layer_format);
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("compositor layer"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color { r, g, b, a }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..wgpu::RenderPassDescriptor::default()
            });
            passes += 1;
            let Some(buffer) = &self.instance_buffer else {
                continue;
            };
            pass.set_pipeline(pipeline);
            pass.set_vertex_buffer(0, buffer.slice(..));
            for draw in self.draws.iter().filter(|draw| draw.layer == index) {
                let Some(entry) = self.textures.get(draw.texture) else {
                    continue;
                };
                let [x, y, w, h] = draw.scissor.unwrap_or([0, 0, layer.size[0], layer.size[1]]);
                // The pass's target may be a larger pooled texture: scissors stay within
                // the layer's own size.
                pass.set_scissor_rect(x, y, w, h);
                pass.set_bind_group(0, &entry.bind_group, &[]);
                pass.draw(0..4, draw.instances.clone());
                draw_calls += 1;
            }
        }
        self.stats.draw_calls = draw_calls;
        self.stats.passes = passes;
        self.stats.frame += 1;
        self.targets.trim(
            &mut self.textures,
            self.config.cache_budget_bytes / 4,
            frame_number,
        );
        Ok(encoder)
    }

    fn upload_instances(&mut self) {
        let needed = self.instance_data.len() as u64;
        if needed == 0 {
            return;
        }
        let capacity = self.instance_buffer.as_ref().map_or(0, wgpu::Buffer::size);
        if capacity < needed {
            let size = needed.next_power_of_two().max(INSTANCE_BYTES * 64);
            self.instance_buffer = Some(self.gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("compositor instances"),
                size,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
        }
        if let Some(buffer) = &self.instance_buffer {
            self.gpu.queue.write_buffer(buffer, 0, &self.instance_data);
        }
    }

    /// Executes the frame into a new offscreen texture of the root layer's size and
    /// starts reading it back (FR-8).
    pub(crate) fn execute_to_image(&mut self) -> Result<PendingReadback, RenderError> {
        self.gpu.check()?;
        let [width, height] = self
            .frame
            .layers()
            .first()
            .map_or([0, 0], |layer| layer.size);
        let max = self.gpu.info.max_texture_dimension_2d;
        if width == 0 || height == 0 {
            return Err(RenderError::TargetTooLarge(format!(
                "empty target {width} × {height}"
            )));
        }
        if width > max || height > max {
            // Exports above the limit are rendered in tiles (SPEC-EXP-001 FR-22).
            return Err(RenderError::TargetTooLarge(format!(
                "{width} × {height} exceeds the device limit {max}"
            )));
        }
        let texture = self.gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("compositor read-back"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: texture::FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self.encode(&view, texture::FORMAT)?;
        let pending = PendingReadback::start(&self.gpu.device, &mut encoder, &texture, false);
        self.gpu.queue.submit([encoder.finish()]);
        pending.map();
        self.gpu.check()?;
        Ok(pending)
    }

    /// Executes the frame into the surface and presents it. Returns `false` when the
    /// surface could not take a frame at the moment (not configured, timeout, occluded,
    /// outdated).
    pub(crate) fn execute_to_surface(&mut self) -> Result<bool, RenderError> {
        self.gpu.check()?;
        let Some(surface) = &self.surface else {
            return self.execute_offscreen();
        };
        if !surface.configured {
            return Ok(false);
        }
        let frame = match surface.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame)
            | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                return Ok(false);
            }
            wgpu::CurrentSurfaceTexture::Outdated => {
                surface.surface.configure(&self.gpu.device, &surface.config);
                return Ok(false);
            }
            wgpu::CurrentSurfaceTexture::Lost => {
                return Err(RenderError::Gpu("surface lost".to_owned()));
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                self.gpu.check()?;
                return Err(RenderError::Gpu("surface validation error".to_owned()));
            }
        };
        let format = surface.config.format;
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let encoder = self.encode(&view, format)?;
        self.gpu.queue.submit([encoder.finish()]);
        self.gpu.queue.present(frame);
        self.gpu.check()?;
        Ok(true)
    }

    /// Executes the frame into the headless renderer's screen texture.
    fn execute_offscreen(&mut self) -> Result<bool, RenderError> {
        let size = [self.size.width_px, self.size.height_px];
        if self
            .offscreen
            .as_ref()
            .is_none_or(|texture| [texture.width(), texture.height()] != size)
        {
            self.offscreen = Some(self.gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("compositor headless screen"),
                size: wgpu::Extent3d {
                    width: size[0],
                    height: size[1],
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: texture::FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
                texture_binding_view_dimension: None,
            }));
        }
        let Some(view) = self
            .offscreen
            .as_ref()
            .map(|texture| texture.create_view(&wgpu::TextureViewDescriptor::default()))
        else {
            return Ok(false);
        };
        let encoder = self.encode(&view, texture::FORMAT)?;
        self.gpu.queue.submit([encoder.finish()]);
        self.gpu.check()?;
        Ok(true)
    }

    /// Whether read-back of the surface's format needs red and blue swapped.
    #[must_use]
    pub fn surface_is_bgra(&self) -> bool {
        self.surface
            .as_ref()
            .is_some_and(|surface| surface.config.format == wgpu::TextureFormat::Bgra8Unorm)
    }
}

/// An adapter compatible with `surface`, its device, and the surface's configuration.
async fn surface_gpu(
    instance: &wgpu::Instance,
    surface: &wgpu::Surface<'static>,
) -> Result<(Gpu, wgpu::SurfaceConfiguration), RenderError> {
    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter: false,
            compatible_surface: Some(surface),
            apply_limit_buckets: false,
        })
        .await
        .map_err(|error| RenderError::Unavailable(error.to_string()))?;
    let config = surface_config(surface, &adapter)?;
    Ok((Gpu::new(&adapter).await?, config))
}

/// The page region of an export and the only nodes to draw, unless it is a region
/// export.
fn export_region<'r>(
    request: &'r RenderRequest<'_>,
    area: &'r ExportArea<'_>,
) -> Result<(Rect, Option<&'r [NodeId]>), RenderError> {
    let document = request.document;
    match area {
        ExportArea::Region(region) => Ok((*region, None)),
        ExportArea::Artboard(id) => {
            let artboard = document
                .node(*id)
                .filter(|_| document.page_of(*id) == Some(request.page));
            match (artboard.map(Node::kind), document.local_to_page(*id)) {
                (Some(NodeKind::Artboard(data)), Some(to_page)) => Ok((
                    to_page.transform_rect_bbox(data.size().to_rect()),
                    Some(std::slice::from_ref(id)),
                )),
                _ => Err(RenderError::InvalidRequest(format!(
                    "{id} is not an artboard on page {}",
                    request.page
                ))),
            }
        }
        ExportArea::Nodes(ids) => {
            let text = request.text.extents(document);
            ids.iter()
                .filter(|&&id| {
                    document.page_of(id) == Some(request.page)
                        && document.node(id).is_some_and(Node::visible)
                        && crate::scene::shown_parent_to_page(document, id).is_some()
                })
                .filter_map(|&id| document.visual_bounds(id, &text))
                .reduce(|a, b| a.union(b))
                .map(|region| (region, Some(*ids)))
                .ok_or_else(|| RenderError::InvalidRequest("nothing to draw".to_owned()))
        }
    }
}

/// Whole pixels of an export of `region` at `scale`, by the rule of
/// [`crate::export_output_size`] (SPEC-EXP-001 FR-2).
fn export_size(region: Rect, scale: f64) -> Result<[u32; 2], RenderError> {
    crate::scene::export_output_size(region.width(), region.height(), scale)
        .filter(|_| region.width() > 0.0 && region.height() > 0.0)
        .ok_or_else(|| {
            RenderError::TargetTooLarge(format!(
                "export of {} × {} at scale {scale} is empty",
                region.width(),
                region.height()
            ))
        })
}

/// A whole-pixel rectangle as a scissor `[x, y, width, height]` within `size`.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "clamped to 0..=size, which fits u32"
)]
fn scissor_within(rect: Rect, size: [u32; 2]) -> [u32; 4] {
    let clamp = |value: f64, max: u32| value.round().clamp(0.0, f64::from(max)) as u32;
    let (x0, x1) = (clamp(rect.x0, size[0]), clamp(rect.x1, size[0]));
    let (y0, y1) = (clamp(rect.y0, size[1]), clamp(rect.y1, size[1]));
    [x0, y0, x1.saturating_sub(x0), y1.saturating_sub(y0)]
}

/// The configuration of a surface: an 8-bit format that stores gamma-encoded values as
/// they are (spike report, finding 1), opaque where possible.
fn surface_config(
    surface: &wgpu::Surface<'static>,
    adapter: &wgpu::Adapter,
) -> Result<wgpu::SurfaceConfiguration, RenderError> {
    let capabilities = surface.get_capabilities(adapter);
    let format = capabilities
        .formats
        .iter()
        .copied()
        .find(|format| {
            matches!(
                format,
                wgpu::TextureFormat::Rgba8Unorm | wgpu::TextureFormat::Bgra8Unorm
            )
        })
        .ok_or_else(|| {
            RenderError::Unavailable(format!(
                "no 8-bit non-sRGB surface format in {:?}",
                capabilities.formats
            ))
        })?;
    let alpha_mode = if capabilities
        .alpha_modes
        .contains(&wgpu::CompositeAlphaMode::Opaque)
    {
        wgpu::CompositeAlphaMode::Opaque
    } else {
        wgpu::CompositeAlphaMode::Auto
    };
    Ok(wgpu::SurfaceConfiguration {
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        format,
        width: 1,
        height: 1,
        present_mode: wgpu::PresentMode::Fifo,
        desired_maximum_frame_latency: 2,
        alpha_mode,
        view_formats: Vec::new(),
        color_space: wgpu::SurfaceColorSpace::Auto,
    })
}
