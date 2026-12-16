//! Adapter and device management (SPEC-RND-001 step 1): backend selection, the device
//! with the WebGL2 baseline limits, and the errors its callbacks report.

use std::sync::{Arc, Mutex, PoisonError};

use crate::RenderError;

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

/// Which native adapter a headless renderer uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdapterPreference {
    /// The most capable adapter available, hardware when there is one.
    Any,
    /// A software (CPU) adapter only, such as Lavapipe: the adapter of golden images.
    Software,
}

/// Creates the browser instance for `preference`. `Auto` asks the browser for a WebGPU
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

/// What a renderer runs on.
#[derive(Clone, Debug, PartialEq)]
pub struct GpuInfo {
    /// The backend of the adapter.
    pub backend: wgpu::Backend,
    /// The adapter's name as the platform reports it; may be empty or generic.
    pub adapter: String,
    /// Driver name and version where the platform reports them (native), else empty.
    pub driver: String,
    /// Largest 2D texture edge the device allows.
    pub max_texture_dimension_2d: u32,
}

/// Errors reported by the device's callbacks, read after each frame.
#[derive(Default)]
struct DeviceErrors {
    lost: Mutex<Option<String>>,
    uncaptured: Mutex<Option<String>>,
}

/// An adapter with its device and queue.
pub(crate) struct Gpu {
    pub(crate) device: wgpu::Device,
    pub(crate) queue: wgpu::Queue,
    pub(crate) info: GpuInfo,
    errors: Arc<DeviceErrors>,
}

impl Gpu {
    /// Requests a device on `adapter` with the WebGL2 limits on every backend, so that
    /// no path can depend on more than the baseline (ADR-003).
    pub(crate) async fn new(adapter: &wgpu::Adapter) -> Result<Self, RenderError> {
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("compositor"),
                required_limits: wgpu::Limits::downlevel_webgl2_defaults()
                    .using_resolution(adapter.limits()),
                ..wgpu::DeviceDescriptor::default()
            })
            .await
            .map_err(|error| RenderError::Unavailable(error.to_string()))?;
        check_baseline(adapter)?;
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
        let adapter_info = adapter.get_info();
        let info = GpuInfo {
            backend: adapter_info.backend,
            adapter: adapter_info.name,
            driver: format!("{} {}", adapter_info.driver, adapter_info.driver_info)
                .trim()
                .to_owned(),
            max_texture_dimension_2d: device.limits().max_texture_dimension_2d,
        };
        Ok(Self {
            device,
            queue,
            info,
            errors,
        })
    }

    /// Requests a native adapter (Vulkan; `WGPU_BACKEND` may narrow the choice).
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) async fn headless_adapter(
        preference: AdapterPreference,
    ) -> Result<wgpu::Adapter, RenderError> {
        let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
        descriptor.backends = wgpu::Backends::PRIMARY.with_env();
        let instance = wgpu::Instance::new(descriptor);
        instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                force_fallback_adapter: preference == AdapterPreference::Software,
                compatible_surface: None,
                apply_limit_buckets: false,
            })
            .await
            .map_err(|error| RenderError::Unavailable(error.to_string()))
    }

    /// The first error the device reported since the last call: a loss, which stays
    /// reported, or an uncaptured validation error.
    pub(crate) fn check(&self) -> Result<(), RenderError> {
        // Native devices report a destroyed device from their maintenance, which a
        // non-blocking poll runs; in browsers the callback comes by itself and polling
        // does nothing. A failing poll is a lost device, reported by the callback.
        let _ = self.device.poll(wgpu::PollType::Poll);
        if let Some(detail) = self
            .errors
            .lost
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
        {
            return Err(RenderError::DeviceLost(detail));
        }
        match self
            .errors
            .uncaptured
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
        {
            Some(detail) if detail.contains("out of memory") || detail.contains("OutOfMemory") => {
                Err(RenderError::OutOfMemory(detail))
            }
            Some(detail) => Err(RenderError::Gpu(detail)),
            None => Ok(()),
        }
    }
}

/// The capabilities the compositor needs beyond what every adapter has: rendering to
/// and sampling `Rgba8Unorm` with blending (rendering-engine.md, "Backend baseline").
fn check_baseline(adapter: &wgpu::Adapter) -> Result<(), RenderError> {
    let features = adapter.get_texture_format_features(wgpu::TextureFormat::Rgba8Unorm);
    let usages = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
    if features.allowed_usages.contains(usages)
        && features
            .flags
            .contains(wgpu::TextureFormatFeatureFlags::BLENDABLE)
    {
        Ok(())
    } else {
        Err(RenderError::Unavailable(
            "Rgba8Unorm is not renderable, sampleable and blendable".to_owned(),
        ))
    }
}
