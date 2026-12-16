//! JavaScript bindings of the compositor's golden run in browsers (SPEC-RND-001 T-13):
//! a renderer on one `OffscreenCanvas` that draws documents built by command scripts
//! ([`chromavel_engine::script`]) and reads them back, for `/dev/compositor`.
//!
//! Like the rendering spike, it runs beside the bridge: the editor canvas renders
//! through the session from M3.1, which replaces this harness.
//! TODO(TD-37): remove with the spike in M3.1.

use std::collections::BTreeMap;
use std::sync::Arc;

use chromavel_engine::core::NodeId;
use chromavel_engine::host::LocalHost;
use chromavel_engine::render::{
    self, BackendPreference, ExportArea, NodeKindTag, PendingReadback, RenderError, RenderMode,
    RenderRequest, RenderTarget, Renderer, RendererConfig, wgpu,
};
use chromavel_engine::script::{self, ScriptError, Scripted};
use serde::Serialize;
use wasm_bindgen::prelude::*;

use crate::render_spike::{SpikeError, js_error, to_js};

#[wasm_bindgen(typescript_custom_section)]
const COMPOSITOR_TYPES: &str = r#"
/** What the compositor harness runs on (`CompositorHarness.info`). */
export interface CompositorInfo {
  backend: "webgpu" | "webgl2" | string;
  adapter: string;
}
/** A read-back image: premultiplied RGBA8, rows top to bottom. */
export interface CompositorImage {
  width: number;
  height: number;
  rgba: Uint8Array;
}
"#;

/// See `CompositorInfo` above.
#[derive(Serialize)]
struct Info {
    backend: String,
    adapter: String,
}

impl From<ScriptError> for SpikeError {
    fn from(error: ScriptError) -> Self {
        Self {
            code: "script.invalid",
            debug: error.to_string(),
        }
    }
}

/// The compositor on one `OffscreenCanvas`.
#[wasm_bindgen]
pub struct CompositorHarness {
    renderer: Renderer,
    /// The bundled fonts given by `addFont`, by file name.
    fonts: BTreeMap<String, Arc<Vec<u8>>>,
}

#[wasm_bindgen]
impl CompositorHarness {
    /// Starts a renderer on `canvas`; `backend` is `auto`, `webgpu` or `webgl2`.
    ///
    /// # Errors
    ///
    /// Rejects with a `RenderSpikeError`: `gpu.unavailable` when no adapter or device
    /// can be had, `gpu.invalid_option` for an unknown backend.
    pub async fn create(
        canvas: web_sys::OffscreenCanvas,
        backend: String,
    ) -> Result<CompositorHarness, JsValue> {
        let backend = match backend.as_str() {
            "auto" => BackendPreference::Auto,
            "webgpu" => BackendPreference::WebGpu,
            "webgl2" => BackendPreference::WebGl2,
            other => {
                return Err(js_error(SpikeError {
                    code: "gpu.invalid_option",
                    debug: format!("backend: {other}"),
                }));
            }
        };
        let instance = render::create_instance(backend).await;
        let surface = instance
            .create_surface(wgpu::SurfaceTarget::OffscreenCanvas(canvas))
            .map_err(|error| js_error(RenderError::Unavailable(error.to_string())))?;
        let renderer = Renderer::new(
            RenderTarget::Surface { instance, surface },
            RendererConfig::default(),
        )
        .await
        .map_err(js_error)?;
        Ok(Self {
            renderer,
            fonts: BTreeMap::new(),
        })
    }

    /// Gives the bundled font `file` (SPEC-TYP-001): scripts load it from these bytes,
    /// as the browser has no font directory.
    #[wasm_bindgen(js_name = addFont)]
    pub fn add_font(&mut self, file: String, bytes: Vec<u8>) {
        self.fonts.insert(file, Arc::new(bytes));
    }

    /// What the renderer runs on.
    #[wasm_bindgen(unchecked_return_type = "CompositorInfo")]
    pub fn info(&self) -> JsValue {
        let info = self.renderer.info();
        to_js(&Info {
            backend: match info.backend {
                wgpu::Backend::BrowserWebGpu => "webgpu".to_owned(),
                wgpu::Backend::Gl => "webgl2".to_owned(),
                other => format!("{other:?}"),
            },
            adapter: info.adapter.clone(),
        })
    }

    /// Draws the first page of the document `script` builds in screen mode, at the
    /// script's view, `width_px` × `height_px` device pixels and `device_pixel_ratio`,
    /// and starts reading it back.
    ///
    /// # Errors
    ///
    /// Throws a `RenderSpikeError`: `script.invalid` for a script that fails or names
    /// no view, a renderer error otherwise.
    pub fn screen(
        &mut self,
        script: &str,
        width_px: u32,
        height_px: u32,
        device_pixel_ratio: f64,
    ) -> Result<CompositorReadback, JsValue> {
        let mut scripted = script::run_with(script, self.host()).map_err(js_error)?;
        let viewport = scripted.view.ok_or_else(|| {
            js_error(ScriptError::Format("the script names no `view`".to_owned()))
        })?;
        self.renderer
            .resize(width_px, height_px, device_pixel_ratio);
        self.read(&mut scripted, |_| Some(RenderMode::Screen { viewport }))
    }

    /// Exports the first artboard of the first page of the document `script` builds at
    /// `scale`, with a transparent background, and starts reading it back.
    ///
    /// # Errors
    ///
    /// Throws a `RenderSpikeError`: `script.invalid` for a script that fails or has no
    /// artboard, a renderer error otherwise.
    pub fn export(&mut self, script: &str, scale: f64) -> Result<CompositorReadback, JsValue> {
        let mut scripted = script::run_with(script, self.host()).map_err(js_error)?;
        self.read(&mut scripted, |artboard| {
            Some(RenderMode::Export {
                area: ExportArea::Artboard(artboard?),
                scale,
                background: None,
            })
        })
    }

    /// A host with an in-memory store and the fonts given by `addFont`.
    fn host(&self) -> LocalHost {
        let mut host = LocalHost::default();
        host.fonts = None;
        host.font_bytes.clone_from(&self.fonts);
        host
    }

    fn read(
        &mut self,
        scripted: &mut Scripted,
        mode: impl FnOnce(Option<NodeId>) -> Option<RenderMode>,
    ) -> Result<CompositorReadback, JsValue> {
        let missing =
            |what: &str| js_error(ScriptError::Format(format!("the script has no {what}")));
        let document = scripted.session.document().ok_or_else(|| missing("page"))?;
        // The script's imports are in its in-memory store; decode them as a job would.
        scripted
            .host
            .upload_images(&mut self.renderer, document)
            .map_err(|error| {
                js_error(SpikeError {
                    code: "asset.decode_failed",
                    debug: format!("{}: {}", error.code, error.debug.unwrap_or_default()),
                })
            })?;
        let page = *document.pages().first().ok_or_else(|| missing("page"))?;
        let artboard = document.page(page).and_then(|page| {
            page.children().iter().copied().find(|&id| {
                document
                    .node(id)
                    .is_some_and(|node| NodeKindTag::of(node.kind()) == NodeKindTag::Artboard)
            })
        });
        let mode = mode(artboard).ok_or_else(|| missing("artboard"))?;
        // Each script is another document: nothing cached for the last one is shown,
        // not even as stale content while the scale changes (SPEC-VEC-001 section 5).
        self.renderer.invalidate();
        self.renderer
            .render_to_image(&RenderRequest {
                document,
                page,
                mode,
                text: scripted.session.typesetter(),
            })
            .map(|pending| CompositorReadback { pending })
            .map_err(js_error)
    }
}

/// An image being read back. Call `poll` once per browser task until it returns one.
#[wasm_bindgen]
pub struct CompositorReadback {
    pending: PendingReadback,
}

#[wasm_bindgen]
impl CompositorReadback {
    /// The image once ready; `undefined` before.
    ///
    /// # Errors
    ///
    /// Throws a `RenderSpikeError` with `gpu.error` if the readback failed.
    #[wasm_bindgen(unchecked_return_type = "CompositorImage | undefined")]
    pub fn poll(&self) -> Result<JsValue, JsValue> {
        match self.pending.poll() {
            None => Ok(JsValue::UNDEFINED),
            Some(Ok(image)) => {
                let object = js_sys::Object::new();
                let rgba = js_sys::Uint8Array::from(image.rgba.as_slice());
                for (key, value) in [
                    ("width", JsValue::from(image.width)),
                    ("height", JsValue::from(image.height)),
                    ("rgba", rgba.into()),
                ] {
                    js_sys::Reflect::set(&object, &JsValue::from_str(key), &value)?;
                }
                Ok(object.into())
            }
            Some(Err(error)) => Err(js_error(error)),
        }
    }
}
