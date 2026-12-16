//! JavaScript bindings of the M1.4 rendering spike ([`chromavel_engine::render::spike`]).
//!
//! The spike runs beside the bridge, not through it: it has no document and no
//! protocol messages, and is driven by the spike worker of `apps/web`'s development
//! route. Errors reject or throw with a [`SpikeError`] object.

use chromavel_engine::render::spike::{
    self, BackendPreference, IntermediatePreference, PendingReadback, RenderError, SpikeRenderer,
};
use chromavel_engine::render::wgpu;
use serde::Serialize;
use wasm_bindgen::prelude::*;

#[wasm_bindgen(typescript_custom_section)]
const SPIKE_TYPES: &str = r#"
/** What the spike renderer runs on (`RenderSpike.info`). */
export interface RenderSpikeInfo {
  backend: "webgpu" | "webgl2" | string;
  adapter: string;
  surfaceFormat: string;
  intermediateFormat: string;
  float16Renderable: boolean;
  maxTextureDimension2d: number;
}
/** Thrown or rejected by the spike: `gpu.unavailable`, `gpu.device_lost`, `gpu.error` or `gpu.invalid_option`. */
export interface RenderSpikeError {
  code: string;
  debug: string;
}
"#;

/// See `RenderSpikeError` above.
#[derive(Serialize)]
pub(crate) struct SpikeError {
    pub(crate) code: &'static str,
    pub(crate) debug: String,
}

impl From<RenderError> for SpikeError {
    fn from(error: RenderError) -> Self {
        Self {
            code: error.code(),
            debug: error.detail().to_owned(),
        }
    }
}

/// See `RenderSpikeInfo` above.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SpikeInfo {
    backend: String,
    adapter: String,
    surface_format: String,
    intermediate_format: String,
    float16_renderable: bool,
    max_texture_dimension_2d: u32,
}

pub(crate) fn to_js(value: &impl Serialize) -> JsValue {
    // Plain objects of strings, numbers and booleans always convert.
    value
        .serialize(&serde_wasm_bindgen::Serializer::json_compatible())
        .unwrap_or(JsValue::UNDEFINED)
}

pub(crate) fn js_error(error: impl Into<SpikeError>) -> JsValue {
    to_js(&error.into())
}

fn invalid_option(name: &str, value: &str) -> JsValue {
    js_error(SpikeError {
        code: "gpu.invalid_option",
        debug: format!("{name}: {value}"),
    })
}

/// The spike renderer on one `OffscreenCanvas`.
#[wasm_bindgen]
pub struct RenderSpike {
    renderer: SpikeRenderer,
}

#[wasm_bindgen]
impl RenderSpike {
    /// Starts the renderer on `canvas`, whose size is given in device pixels.
    /// `backend` is `auto`, `webgpu` or `webgl2`; `intermediate` is `auto` or `unorm8`.
    ///
    /// # Errors
    ///
    /// Rejects with a `RenderSpikeError`: `gpu.unavailable` when no adapter or device
    /// can be had, `gpu.invalid_option` for an unknown option.
    pub async fn create(
        canvas: web_sys::OffscreenCanvas,
        backend: String,
        intermediate: String,
        width_px: u32,
        height_px: u32,
        device_pixel_ratio: f32,
    ) -> Result<RenderSpike, JsValue> {
        let backend = match backend.as_str() {
            "auto" => BackendPreference::Auto,
            "webgpu" => BackendPreference::WebGpu,
            "webgl2" => BackendPreference::WebGl2,
            other => return Err(invalid_option("backend", other)),
        };
        let intermediate = match intermediate.as_str() {
            "auto" => IntermediatePreference::Auto,
            "unorm8" => IntermediatePreference::Unorm8,
            other => return Err(invalid_option("intermediate", other)),
        };
        let instance = spike::create_instance(backend).await;
        let surface = instance
            .create_surface(wgpu::SurfaceTarget::OffscreenCanvas(canvas))
            .map_err(|error| js_error(RenderError::Unavailable(error.to_string())))?;
        let renderer = SpikeRenderer::new(
            &instance,
            surface,
            intermediate,
            width_px,
            height_px,
            device_pixel_ratio,
        )
        .await
        .map_err(js_error)?;
        Ok(Self { renderer })
    }

    /// What the renderer runs on.
    #[wasm_bindgen(unchecked_return_type = "RenderSpikeInfo")]
    pub fn info(&self) -> JsValue {
        let info = self.renderer.info();
        to_js(&SpikeInfo {
            backend: match info.backend {
                wgpu::Backend::BrowserWebGpu => "webgpu".to_owned(),
                wgpu::Backend::Gl => "webgl2".to_owned(),
                other => format!("{other:?}"),
            },
            adapter: info.adapter.clone(),
            surface_format: format!("{:?}", info.surface_format),
            intermediate_format: format!("{:?}", info.intermediate_format),
            float16_renderable: info.float16_renderable,
            max_texture_dimension_2d: info.max_texture_dimension_2d,
        })
    }

    /// Follows a change of the canvas size (device pixels) or device-pixel ratio.
    pub fn resize(&mut self, width_px: u32, height_px: u32, device_pixel_ratio: f32) {
        self.renderer
            .resize(width_px, height_px, device_pixel_ratio);
    }

    /// Renders and presents the scene at `time_seconds`; `false` if the frame was skipped.
    ///
    /// # Errors
    ///
    /// Throws a `RenderSpikeError`: `gpu.device_lost` once the device is lost (free
    /// this object and create a new one), `gpu.error` on a GPU error.
    pub fn render(&mut self, time_seconds: f32) -> Result<bool, JsValue> {
        self.renderer.render(time_seconds).map_err(js_error)
    }

    /// Renders the scene at `time_seconds` at the given size offscreen and starts
    /// reading it back.
    ///
    /// # Errors
    ///
    /// Throws a `RenderSpikeError` with `gpu.device_lost` once the device is lost.
    #[wasm_bindgen(js_name = readFrame)]
    pub fn read_frame(
        &self,
        time_seconds: f32,
        width_px: u32,
        height_px: u32,
    ) -> Result<RenderSpikeReadback, JsValue> {
        self.renderer
            .read_frame(time_seconds, width_px, height_px)
            .map(|pending| RenderSpikeReadback { pending })
            .map_err(js_error)
    }

    /// Destroys the device, as a driver reset would; for testing recovery.
    #[wasm_bindgen(js_name = destroyDevice)]
    pub fn destroy_device(&self) {
        self.renderer.destroy_device();
    }
}

/// A frame being read back. Call `poll` once per browser task until it returns pixels.
#[wasm_bindgen]
pub struct RenderSpikeReadback {
    pending: PendingReadback,
}

#[wasm_bindgen]
impl RenderSpikeReadback {
    /// RGBA8 pixels, premultiplied, rows top to bottom, once ready; `undefined` before.
    ///
    /// # Errors
    ///
    /// Throws a `RenderSpikeError` with `gpu.error` if the readback failed.
    pub fn poll(&self) -> Result<Option<Vec<u8>>, JsValue> {
        self.pending
            .poll()
            .map(|result| result.map(|image| image.rgba))
            .transpose()
            .map_err(js_error)
    }
}
