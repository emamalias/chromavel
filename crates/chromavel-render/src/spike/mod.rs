//! M1.4 rendering spike: the evidence for ADR-003 and ADR-005.
//!
//! Renders a test scene (textured, transformed, semi-transparent quads) into an
//! intermediate target, 16-bit float where the device allows it, and then through a
//! custom fragment shader to the surface. It handles resizes, device-pixel ratio,
//! backend selection and device loss, and reads frames back for comparison between
//! backends. It has no document concept; the compositor of M2.4 (SPEC-RND-001)
//! replaces it and reuses only what meets that specification.

mod readback;
mod scene;
#[cfg(test)]
mod shader_tests;

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

pub use readback::{Image, PendingReadback};

/// Which browser graphics API to use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackendPreference {
    /// WebGPU when the browser provides an adapter, otherwise WebGL2.
    Auto,
    /// WebGPU only.
    WebGpu,
    /// WebGL2 only.
    WebGl2,
}

/// Which format the intermediate target uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntermediatePreference {
    /// 16-bit float when renderable and blendable on the device, otherwise 8-bit (OQ-06).
    Auto,
    /// 8-bit, to exercise the fallback on devices that have float targets.
    Unorm8,
}

/// What the renderer runs on.
#[derive(Clone, Debug, PartialEq)]
pub struct RendererInfo {
    /// The backend of the adapter.
    pub backend: wgpu::Backend,
    /// The adapter's name as the browser reports it; may be empty or generic.
    pub adapter: String,
    /// Driver name and version where the platform reports them (native), else empty.
    pub driver: String,
    /// Format of the surface the frames are presented to, or of the headless output.
    pub surface_format: wgpu::TextureFormat,
    /// Format of the intermediate target.
    pub intermediate_format: wgpu::TextureFormat,
    /// Whether the device can render and blend into `Rgba16Float` (OQ-06).
    pub float16_renderable: bool,
    /// Largest 2D texture edge the device allows.
    pub max_texture_dimension_2d: u32,
}

/// Why rendering failed. [`RenderError::code`] gives the bridge error code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RenderError {
    /// No adapter for the requested backends, or the surface could not be created.
    Unavailable(String),
    /// The device was lost; drop the renderer and create a new one.
    DeviceLost(String),
    /// A GPU validation or out-of-memory error, or a failed surface.
    Gpu(String),
}

impl RenderError {
    /// The bridge error code (SPEC-ENG-003, "Errors").
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::Unavailable(_) => "gpu.unavailable",
            Self::DeviceLost(_) => "gpu.device_lost",
            Self::Gpu(_) => "gpu.error",
        }
    }

    /// Developer detail.
    #[must_use]
    pub fn detail(&self) -> &str {
        match self {
            Self::Unavailable(detail) | Self::DeviceLost(detail) | Self::Gpu(detail) => detail,
        }
    }
}

impl fmt::Display for RenderError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.code(), self.detail())
    }
}

impl std::error::Error for RenderError {}

/// Creates the instance for `preference`. `Auto` asks the browser for a WebGPU
/// adapter first, because a browser may expose `navigator.gpu` without one.
pub async fn create_instance(preference: BackendPreference) -> wgpu::Instance {
    let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
    descriptor.backends = match preference {
        BackendPreference::Auto => wgpu::Backends::BROWSER_WEBGPU | wgpu::Backends::GL,
        BackendPreference::WebGpu => wgpu::Backends::BROWSER_WEBGPU,
        BackendPreference::WebGl2 => wgpu::Backends::GL,
    };
    wgpu::util::new_instance_with_webgpu_detection(descriptor).await
}

/// Darkening of the corners by the post pass.
const VIGNETTE_STRENGTH: f32 = 0.35;
/// Dither amplitude for 8-bit output: one code value.
const DITHER_AMPLITUDE_8_BIT: f32 = 1.0 / 255.0;
/// Size of the viewport uniform (`vec2` size and padding).
const VIEWPORT_UNIFORM_BYTES: u64 = 16;
/// Size of the post uniform.
const POST_UNIFORM_BYTES: u64 = 16;

/// Size of a render target.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Viewport {
    width_px: u32,
    height_px: u32,
    device_pixel_ratio: f32,
}

impl Viewport {
    #[expect(
        clippy::cast_precision_loss,
        reason = "target sizes are far below 2^24"
    )]
    fn size_css_px(self) -> [f32; 2] {
        [
            (self.width_px as f32 / self.device_pixel_ratio).max(1.0),
            (self.height_px as f32 / self.device_pixel_ratio).max(1.0),
        ]
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "target sizes are far below 2^24"
    )]
    fn size_px(self) -> [f32; 2] {
        [self.width_px as f32, self.height_px as f32]
    }
}

/// The intermediate target and the post-pass bind group that reads it; recreated on resize.
struct Intermediate {
    view: wgpu::TextureView,
    post_bind_group: wgpu::BindGroup,
}

/// Errors reported by the device's callbacks, read after each frame.
#[derive(Default)]
struct DeviceErrors {
    lost: Mutex<Option<String>>,
    uncaptured: Mutex<Option<String>>,
}

impl DeviceErrors {
    fn take(&self) -> Result<(), RenderError> {
        if let Some(detail) = self
            .lost
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
        {
            return Err(RenderError::DeviceLost(detail));
        }
        match self
            .uncaptured
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
        {
            Some(detail) => Err(RenderError::Gpu(detail)),
            None => Ok(()),
        }
    }
}

/// Which native adapter a [`HeadlessRenderer`] uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdapterPreference {
    /// The most capable adapter available, hardware when there is one.
    Any,
    /// A software (CPU) adapter only, such as Lavapipe: the adapter of golden images (M1.6).
    Software,
}

/// The device, pipelines and buffers that draw the scene, shared by the surface and the
/// headless renderer.
struct Core {
    device: wgpu::Device,
    queue: wgpu::Queue,
    info: RendererInfo,
    errors: Arc<DeviceErrors>,
    scene_pipeline: wgpu::RenderPipeline,
    post_pipeline: wgpu::RenderPipeline,
    post_layout: wgpu::BindGroupLayout,
    scene_bind_group: wgpu::BindGroup,
    viewport_buffer: wgpu::Buffer,
    post_buffer: wgpu::Buffer,
    instance_buffer: wgpu::Buffer,
}

impl Core {
    /// Requests a device on `adapter` and prepares the scene for output in `output_format`.
    async fn new(
        adapter: &wgpu::Adapter,
        output_format: wgpu::TextureFormat,
        intermediate_preference: IntermediatePreference,
    ) -> Result<Self, RenderError> {
        // The WebGL2 limits on every backend, so that the WebGPU path cannot depend on
        // more than the baseline (ADR-003).
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("spike"),
                required_limits: wgpu::Limits::downlevel_webgl2_defaults()
                    .using_resolution(adapter.limits()),
                ..wgpu::DeviceDescriptor::default()
            })
            .await
            .map_err(|error| RenderError::Unavailable(error.to_string()))?;

        let errors = Arc::new(DeviceErrors::default());
        let lost = Arc::clone(&errors);
        device.set_device_lost_callback(move |reason, message| {
            *lost.lost.lock().unwrap_or_else(PoisonError::into_inner) =
                Some(format!("{reason:?}: {message}"));
        });
        let uncaptured = Arc::clone(&errors);
        device.on_uncaptured_error(Arc::new(move |error: wgpu::Error| {
            uncaptured
                .uncaptured
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .get_or_insert_with(|| error.to_string());
        }));

        let float16_renderable = is_float16_renderable(adapter);
        let intermediate_format =
            if float16_renderable && intermediate_preference == IntermediatePreference::Auto {
                wgpu::TextureFormat::Rgba16Float
            } else {
                wgpu::TextureFormat::Rgba8Unorm
            };
        let adapter_info = adapter.get_info();
        let info = RendererInfo {
            backend: adapter_info.backend,
            adapter: adapter_info.name,
            driver: format!("{} {}", adapter_info.driver, adapter_info.driver_info)
                .trim()
                .to_owned(),
            surface_format: output_format,
            intermediate_format,
            float16_renderable,
            max_texture_dimension_2d: device.limits().max_texture_dimension_2d,
        };

        let pipelines = Pipelines::new(&device, intermediate_format, output_format);
        let viewport_buffer = uniform_buffer(&device, "spike viewport", VIEWPORT_UNIFORM_BYTES);
        let post_buffer = uniform_buffer(&device, "spike post", POST_UNIFORM_BYTES);
        let instance_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("spike quads"),
            size: scene::QUAD_INSTANCE_STRIDE_BYTES * scene::QUAD_COUNT as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let content = upload_content_texture(&device, &queue);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("spike content"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..wgpu::SamplerDescriptor::default()
        });
        let scene_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("spike scene"),
            layout: &pipelines.scene_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: viewport_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&content),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        Ok(Self {
            device,
            queue,
            info,
            errors,
            scene_pipeline: pipelines.scene,
            post_pipeline: pipelines.post,
            post_layout: pipelines.post_layout,
            scene_bind_group,
            viewport_buffer,
            post_buffer,
            instance_buffer,
        })
    }

    fn intermediate(&self, viewport: Viewport) -> Intermediate {
        create_intermediate(
            &self.device,
            &self.post_layout,
            &self.post_buffer,
            self.info.intermediate_format,
            viewport,
        )
    }

    fn read_frame(
        &self,
        time_seconds: f32,
        width_px: u32,
        height_px: u32,
    ) -> Result<PendingReadback, RenderError> {
        self.errors.take()?;
        let viewport = clamp_viewport(width_px, height_px, 1.0, self.info.max_texture_dimension_2d);
        let intermediate = self.intermediate(viewport);
        let target = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("spike readback"),
            size: extent(viewport),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.info.surface_format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        self.encode(&mut encoder, &intermediate, &view, viewport, time_seconds);
        let pending = PendingReadback::start(
            &self.device,
            &mut encoder,
            &target,
            self.info.surface_format == wgpu::TextureFormat::Bgra8Unorm,
        );
        self.queue.submit([encoder.finish()]);
        pending.map();
        Ok(pending)
    }

    fn write_uniforms(&self, viewport: Viewport) {
        let [width_css_px, height_css_px] = viewport.size_css_px();
        self.queue.write_buffer(
            &self.viewport_buffer,
            0,
            &f32_bytes(&[width_css_px, height_css_px, 0.0, 0.0]),
        );
        let [width_px, height_px] = viewport.size_px();
        self.queue.write_buffer(
            &self.post_buffer,
            0,
            &f32_bytes(&[
                width_px,
                height_px,
                VIGNETTE_STRENGTH,
                DITHER_AMPLITUDE_8_BIT,
            ]),
        );
    }

    fn encode(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        intermediate: &Intermediate,
        target: &wgpu::TextureView,
        viewport: Viewport,
        time_seconds: f32,
    ) {
        self.write_uniforms(viewport);
        let mut instances = Vec::new();
        for quad in scene::quads(time_seconds, viewport.size_css_px()) {
            quad.write_to(&mut instances);
        }
        self.queue
            .write_buffer(&self.instance_buffer, 0, &instances);

        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("spike scene"),
                color_attachments: &[color_attachment(
                    &intermediate.view,
                    wgpu::LoadOp::Clear(backdrop()),
                )],
                ..wgpu::RenderPassDescriptor::default()
            });
            pass.set_pipeline(&self.scene_pipeline);
            pass.set_bind_group(0, &self.scene_bind_group, &[]);
            pass.set_vertex_buffer(0, self.instance_buffer.slice(..));
            #[expect(clippy::cast_possible_truncation, reason = "QUAD_COUNT is small")]
            pass.draw(0..4, 0..scene::QUAD_COUNT as u32);
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("spike post"),
                color_attachments: &[color_attachment(
                    target,
                    wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                )],
                ..wgpu::RenderPassDescriptor::default()
            });
            pass.set_pipeline(&self.post_pipeline);
            pass.set_bind_group(0, &intermediate.post_bind_group, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}

/// The spike renderer for one canvas.
pub struct SpikeRenderer {
    core: Core,
    surface: wgpu::Surface<'static>,
    surface_config: wgpu::SurfaceConfiguration,
    viewport: Viewport,
    intermediate: Intermediate,
}

impl SpikeRenderer {
    /// Requests an adapter and a device for `surface` and prepares the scene.
    /// `width_px` and `height_px` are the canvas size in device pixels.
    ///
    /// # Errors
    ///
    /// [`RenderError::Unavailable`] if no adapter or device can be had, or the surface
    /// offers no usable format.
    pub async fn new(
        instance: &wgpu::Instance,
        surface: wgpu::Surface<'static>,
        intermediate_preference: IntermediatePreference,
        width_px: u32,
        height_px: u32,
        device_pixel_ratio: f32,
    ) -> Result<Self, RenderError> {
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                force_fallback_adapter: false,
                compatible_surface: Some(&surface),
                apply_limit_buckets: false,
            })
            .await
            .map_err(|error| RenderError::Unavailable(error.to_string()))?;

        let capabilities = surface.get_capabilities(&adapter);
        // Blending happens on gamma-encoded values, so the surface must store them as
        // they are: a non-sRGB format (SPEC-RND-001, "Surface format").
        let surface_format = capabilities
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

        let core = Core::new(&adapter, surface_format, intermediate_preference).await?;
        let viewport = clamp_viewport(
            width_px,
            height_px,
            device_pixel_ratio,
            core.info.max_texture_dimension_2d,
        );
        let surface_config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: surface_format,
            width: viewport.width_px,
            height: viewport.height_px,
            present_mode: wgpu::PresentMode::Fifo,
            desired_maximum_frame_latency: 2,
            alpha_mode,
            view_formats: Vec::new(),
            color_space: wgpu::SurfaceColorSpace::Auto,
        };
        surface.configure(&core.device, &surface_config);
        let intermediate = core.intermediate(viewport);
        core.errors.take()?;
        Ok(Self {
            core,
            surface,
            surface_config,
            viewport,
            intermediate,
        })
    }

    /// What the renderer runs on.
    #[must_use]
    pub fn info(&self) -> &RendererInfo {
        &self.core.info
    }

    /// Follows a change of the canvas size (device pixels) or device-pixel ratio.
    /// Sizes are clamped to at least one pixel and at most the device's texture limit.
    pub fn resize(&mut self, width_px: u32, height_px: u32, device_pixel_ratio: f32) {
        let viewport = clamp_viewport(
            width_px,
            height_px,
            device_pixel_ratio,
            self.core.info.max_texture_dimension_2d,
        );
        if viewport == self.viewport {
            return;
        }
        self.viewport = viewport;
        self.surface_config.width = viewport.width_px;
        self.surface_config.height = viewport.height_px;
        self.surface
            .configure(&self.core.device, &self.surface_config);
        self.intermediate = self.core.intermediate(viewport);
    }

    /// The current target size in device pixels.
    #[must_use]
    pub fn size_px(&self) -> (u32, u32) {
        (self.viewport.width_px, self.viewport.height_px)
    }

    /// Renders and presents the scene at `time_seconds`. A frame the surface cannot
    /// take at the moment (timeout, occluded, outdated) is skipped and `Ok(false)`
    /// returned; `Ok(true)` means it was presented.
    ///
    /// # Errors
    ///
    /// [`RenderError::DeviceLost`] once the device is lost; [`RenderError::Gpu`] on a
    /// validation error or a lost surface.
    pub fn render(&mut self, time_seconds: f32) -> Result<bool, RenderError> {
        let core = &self.core;
        core.errors.take()?;
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame)
            | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                return Ok(false);
            }
            wgpu::CurrentSurfaceTexture::Outdated => {
                self.surface.configure(&core.device, &self.surface_config);
                return Ok(false);
            }
            wgpu::CurrentSurfaceTexture::Lost => {
                return Err(RenderError::Gpu("surface lost".to_owned()));
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                core.errors.take()?;
                return Err(RenderError::Gpu("surface validation error".to_owned()));
            }
        };
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = core
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        core.encode(
            &mut encoder,
            &self.intermediate,
            &view,
            self.viewport,
            time_seconds,
        );
        core.queue.submit([encoder.finish()]);
        core.queue.present(frame);
        core.errors.take()?;
        Ok(true)
    }

    /// Renders the scene at `time_seconds` into an offscreen target of the given size
    /// and starts reading it back; poll the result until it is ready.
    ///
    /// # Errors
    ///
    /// [`RenderError::DeviceLost`] once the device is lost.
    pub fn read_frame(
        &self,
        time_seconds: f32,
        width_px: u32,
        height_px: u32,
    ) -> Result<PendingReadback, RenderError> {
        self.core.read_frame(time_seconds, width_px, height_px)
    }

    /// Destroys the device, as a driver reset would; the next [`Self::render`] reports
    /// [`RenderError::DeviceLost`]. For testing recovery.
    pub fn destroy_device(&self) {
        self.core.device.destroy();
    }
}

/// The spike scene rendered offscreen with native `wgpu`, without a window: the
/// renderer of `chromavel render` and the golden-image tests (M1.6). Output is
/// `Rgba8Unorm`, as on a browser surface.
#[cfg(not(target_arch = "wasm32"))]
pub struct HeadlessRenderer {
    core: Core,
}

#[cfg(not(target_arch = "wasm32"))]
impl HeadlessRenderer {
    /// Requests a native adapter (Vulkan; `WGPU_BACKEND` may narrow the choice) and a
    /// device, and prepares the scene.
    ///
    /// # Errors
    ///
    /// [`RenderError::Unavailable`] if no adapter matches `adapter` or no device can be had.
    pub fn new(
        adapter: AdapterPreference,
        intermediate_preference: IntermediatePreference,
    ) -> Result<Self, RenderError> {
        let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
        descriptor.backends = wgpu::Backends::PRIMARY.with_env();
        let instance = wgpu::Instance::new(descriptor);
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter: adapter == AdapterPreference::Software,
            compatible_surface: None,
            apply_limit_buckets: false,
        }))
        .map_err(|error| RenderError::Unavailable(error.to_string()))?;
        let core = pollster::block_on(Core::new(
            &adapter,
            wgpu::TextureFormat::Rgba8Unorm,
            intermediate_preference,
        ))?;
        core.errors.take()?;
        Ok(Self { core })
    }

    /// What the renderer runs on.
    #[must_use]
    pub fn info(&self) -> &RendererInfo {
        &self.core.info
    }

    /// Renders the scene at `time_seconds` at the given size in device pixels, at a
    /// device-pixel ratio of 1, and waits for the pixels. Sizes are clamped to at least
    /// one pixel and at most the device's texture limit.
    ///
    /// # Errors
    ///
    /// [`RenderError::DeviceLost`] if the device is lost; [`RenderError::Gpu`] on a GPU
    /// error or a failed readback.
    pub fn render(
        &self,
        time_seconds: f32,
        width_px: u32,
        height_px: u32,
    ) -> Result<Image, RenderError> {
        let image = self
            .core
            .read_frame(time_seconds, width_px, height_px)?
            .wait()?;
        self.core.errors.take()?;
        Ok(image)
    }
}

/// Whether `Rgba16Float` can be rendered to, blended into and sampled on this adapter.
/// On WebGL2 this needs `EXT_color_buffer_float` (OQ-06).
fn is_float16_renderable(adapter: &wgpu::Adapter) -> bool {
    let features = adapter.get_texture_format_features(wgpu::TextureFormat::Rgba16Float);
    features
        .allowed_usages
        .contains(wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING)
        && features
            .flags
            .contains(wgpu::TextureFormatFeatureFlags::BLENDABLE)
}

fn clamp_viewport(
    width_px: u32,
    height_px: u32,
    device_pixel_ratio: f32,
    max_dimension_px: u32,
) -> Viewport {
    Viewport {
        width_px: width_px.clamp(1, max_dimension_px),
        height_px: height_px.clamp(1, max_dimension_px),
        device_pixel_ratio: if device_pixel_ratio.is_finite() && device_pixel_ratio > 0.0 {
            device_pixel_ratio
        } else {
            1.0
        },
    }
}

fn extent(viewport: Viewport) -> wgpu::Extent3d {
    wgpu::Extent3d {
        width: viewport.width_px,
        height: viewport.height_px,
        depth_or_array_layers: 1,
    }
}

fn backdrop() -> wgpu::Color {
    let [r, g, b, a] = scene::BACKDROP;
    wgpu::Color { r, g, b, a }
}

fn f32_bytes(values: &[f32]) -> Vec<u8> {
    values
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect()
}

fn uniform_buffer(device: &wgpu::Device, label: &str, size: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn color_attachment(
    view: &wgpu::TextureView,
    load: wgpu::LoadOp<wgpu::Color>,
) -> Option<wgpu::RenderPassColorAttachment<'_>> {
    Some(wgpu::RenderPassColorAttachment {
        view,
        depth_slice: None,
        resolve_target: None,
        ops: wgpu::Operations {
            load,
            store: wgpu::StoreOp::Store,
        },
    })
}

fn upload_content_texture(device: &wgpu::Device, queue: &wgpu::Queue) -> wgpu::TextureView {
    let size = wgpu::Extent3d {
        width: scene::CONTENT_TEXTURE_SIZE_PX,
        height: scene::CONTENT_TEXTURE_SIZE_PX,
        depth_or_array_layers: 1,
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("spike content"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        // Gamma-encoded values sampled as they are (ADR-009), hence not `Rgba8UnormSrgb`.
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &scene::content_texture(),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(scene::CONTENT_TEXTURE_SIZE_PX * 4),
            rows_per_image: None,
        },
        size,
    );
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

fn create_intermediate(
    device: &wgpu::Device,
    post_layout: &wgpu::BindGroupLayout,
    post_buffer: &wgpu::Buffer,
    format: wgpu::TextureFormat,
    viewport: Viewport,
) -> Intermediate {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("spike intermediate"),
        size: extent(viewport),
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let post_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("spike post"),
        layout: post_layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: post_buffer.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(&view),
            },
        ],
    });
    Intermediate {
        view,
        post_bind_group,
    }
}

/// The two render pipelines and their bind group layouts.
struct Pipelines {
    scene: wgpu::RenderPipeline,
    scene_layout: wgpu::BindGroupLayout,
    post: wgpu::RenderPipeline,
    post_layout: wgpu::BindGroupLayout,
}

impl Pipelines {
    fn new(
        device: &wgpu::Device,
        intermediate_format: wgpu::TextureFormat,
        output_format: wgpu::TextureFormat,
    ) -> Self {
        let scene_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("spike scene"),
            entries: &[
                uniform_entry(0, wgpu::ShaderStages::VERTEX),
                texture_entry(1, true),
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let post_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("spike post"),
            entries: &[
                uniform_entry(0, wgpu::ShaderStages::FRAGMENT),
                // Read with `textureLoad`, so the float target need not be filterable.
                texture_entry(1, false),
            ],
        });

        let scene_module = device.create_shader_module(wgpu::include_wgsl!("shaders/scene.wgsl"));
        let instance_attributes = wgpu::vertex_attr_array![
            0 => Float32x4,
            1 => Float32x4,
            2 => Float32x4,
        ];
        let scene = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("spike scene"),
            layout: Some(&pipeline_layout(device, &scene_layout)),
            vertex: wgpu::VertexState {
                module: &scene_module,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: scene::QUAD_INSTANCE_STRIDE_BYTES,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &instance_attributes,
                })],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                ..wgpu::PrimitiveState::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &scene_module,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: intermediate_format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });

        let post_module = device.create_shader_module(wgpu::include_wgsl!("shaders/post.wgsl"));
        let post = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("spike post"),
            layout: Some(&pipeline_layout(device, &post_layout)),
            vertex: wgpu::VertexState {
                module: &post_module,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &post_module,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: output_format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });

        Self {
            scene,
            scene_layout,
            post,
            post_layout,
        }
    }
}

fn pipeline_layout(device: &wgpu::Device, layout: &wgpu::BindGroupLayout) -> wgpu::PipelineLayout {
    device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: &[Some(layout)],
        ..wgpu::PipelineLayoutDescriptor::default()
    })
}

fn uniform_entry(binding: u32, visibility: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

fn texture_entry(binding: u32, filterable: bool) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}
