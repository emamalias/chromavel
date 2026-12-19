//! The editor canvas in the worker (SPEC-EDT-001 section 5): the session's
//! renderer on the `OffscreenCanvas` the canvas host transfers, and its frames.
//!
//! The browser host's `Host::request_frame` calls the frame requester the worker
//! registers, which asks for one animation frame and then calls
//! [`EngineBridge::render_frame`]. Both calls here are asynchronous (creating a
//! renderer and recovering one from a device loss wait for the GPU), so the worker
//! runs them in its message queue: nothing else uses the bridge until they finish.

use std::cell::RefCell;
use std::rc::Rc;

use chromavel_engine::protocol::{Bridge, EngineError, FromEngine, Severity};
use chromavel_engine::render::{
    self, BackendPreference, RenderError, RenderTarget, Renderer, RendererConfig, wgpu,
};
use chromavel_engine::session::{ExportStep, Session};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::future_to_promise;

use crate::{EngineBridge, encode};

#[wasm_bindgen]
impl EngineBridge {
    /// Registers `callback`, called with no arguments whenever the session asks
    /// for a frame; it should call [`Self::render_frame`] on the next animation
    /// frame, once however often it was called before then.
    #[wasm_bindgen(js_name = setFrameRequester)]
    pub fn set_frame_requester(
        &self,
        #[wasm_bindgen(unchecked_param_type = "() => void")] callback: js_sys::Function,
    ) {
        *self.frames.borrow_mut() = Some(callback);
    }

    /// Creates the session's renderer on `canvas`, WebGPU where available and
    /// WebGL2 otherwise, and attaches it. Resolves with the messages to post: the
    /// view models it published, or a `gpu.unavailable` notice when no renderer
    /// can be created, which leaves the editor without a canvas.
    #[wasm_bindgen(js_name = attachCanvas, unchecked_return_type = "Promise<FromEngine[]>")]
    pub fn attach_canvas(&self, canvas: web_sys::OffscreenCanvas) -> js_sys::Promise {
        let bridge = Rc::clone(&self.bridge);
        future_to_promise(async move {
            let replies = match create_renderer(canvas).await {
                Ok(renderer) => {
                    session_call(&bridge, |session| session.attach_renderer(renderer)).1
                }
                Err(error) => vec![notice(&error, Severity::Error)],
            };
            Ok(encode(&replies)?.into())
        })
    }

    /// Draws a frame and resolves with the messages to post. After a device loss
    /// the renderer is rebuilt (SPEC-RND-001 FR-11) and draws on the frame it then
    /// asks for; the loss is reported as a warning. Other render errors become
    /// notices.
    #[wasm_bindgen(js_name = renderFrame, unchecked_return_type = "Promise<FromEngine[]>")]
    pub fn render_frame(&self) -> js_sys::Promise {
        let bridge = Rc::clone(&self.bridge);
        future_to_promise(async move {
            let (result, mut replies) = session_call(&bridge, Session::render_frame);
            match result.flatten() {
                Some(Err(error @ RenderError::DeviceLost(_))) => {
                    replies.push(notice(&error, Severity::Warning));
                    // Recovering waits for the GPU: the renderer leaves the session
                    // meanwhile, so no borrow of the bridge is held across it.
                    let (renderer, more) = session_call(&bridge, Session::detach_renderer);
                    replies.extend(more);
                    if let Some(mut renderer) = renderer.flatten() {
                        match renderer.recover().await {
                            Ok(()) => {
                                let (_, more) = session_call(&bridge, |session| {
                                    session.attach_renderer(renderer);
                                });
                                replies.extend(more);
                            }
                            Err(error) => replies.push(notice(&error, Severity::Error)),
                        }
                    }
                }
                Some(Err(error)) => replies.push(notice(&error, Severity::Error)),
                Some(Ok(_)) | None => {}
            }
            Ok(encode(&replies)?.into())
        })
    }
}

/// Runs `f` on the bridge's session: its value (`None` without a session) and
/// the messages to post.
fn session_call<R>(
    bridge: &Rc<RefCell<Bridge>>,
    f: impl FnOnce(&mut Session) -> R,
) -> (Option<R>, Vec<FromEngine>) {
    match bridge.borrow_mut().with_session(f) {
        Some((value, replies)) => (Some(value), replies),
        None => (None, Vec::new()),
    }
}

async fn create_renderer(canvas: web_sys::OffscreenCanvas) -> Result<Renderer, RenderError> {
    let instance = render::create_instance(BackendPreference::Auto).await;
    let surface = instance
        .create_surface(wgpu::SurfaceTarget::OffscreenCanvas(canvas))
        .map_err(|error| RenderError::Unavailable(error.to_string()))?;
    Renderer::new(
        RenderTarget::Surface { instance, surface },
        RendererConfig::default(),
    )
    .await
}

fn notice(error: &RenderError, severity: Severity) -> FromEngine {
    FromEngine::notice(EngineError::new(error.code(), severity).with_debug(error.detail()))
}

#[wasm_bindgen(typescript_custom_section)]
const EXPORT_TYPES: &str = r#"
/** `stepExport`'s answer: what the step did, and the messages to post. */
export interface ExportStepResult {
  step: "idle" | "waiting" | "more";
  replies: FromEngine[];
}
"#;

#[wasm_bindgen]
impl EngineBridge {
    /// Advances the export task by one step (SPEC-EXP-001 section 5, TR-4).
    /// The worker calls it once per task while the answer is not `idle`,
    /// after the messages that arrived, so that the thread yields between
    /// steps; `waiting` means a host reply or a readback is outstanding.
    ///
    /// # Errors
    ///
    /// Throws if the messages cannot be encoded.
    #[wasm_bindgen(js_name = stepExport, unchecked_return_type = "ExportStepResult")]
    pub fn step_export(&self) -> Result<JsValue, JsValue> {
        let (step, replies) = session_call(&self.bridge, Session::step_export);
        let step = match step {
            Some(ExportStep::More) => "more",
            Some(ExportStep::Waiting) => "waiting",
            Some(ExportStep::Idle) | None => "idle",
        };
        let object = js_sys::Object::new();
        js_sys::Reflect::set(&object, &"step".into(), &step.into())?;
        js_sys::Reflect::set(&object, &"replies".into(), &encode(&replies)?.into())?;
        Ok(object.into())
    }
}

#[wasm_bindgen(typescript_custom_section)]
const SELECTION_TYPES: &str = r#"
/** `renderSelection`'s messages to post, and its picture being read back. */
export interface SelectionPicture {
  replies: FromEngine[];
  readback?: SelectionReadback;
}
"#;

#[wasm_bindgen]
impl EngineBridge {
    /// Starts reading back the selection's picture (SPEC-EDT-008 FR-24): the
    /// selected nodes on a transparent background at one pixel per page unit,
    /// scaled down so that neither side exceeds `max_side`. Without a
    /// renderer, or with nothing to draw, there is no readback.
    ///
    /// # Errors
    ///
    /// Throws if the messages cannot be encoded.
    #[wasm_bindgen(js_name = renderSelection, unchecked_return_type = "SelectionPicture")]
    pub fn render_selection(&self, max_side: u32) -> Result<JsValue, JsValue> {
        self.picture(|session| session.render_selection(max_side))
    }

    /// Starts reading back the thumbnail of a stored project (SPEC-EDT-009
    /// FR-14): the first artboard of the first page with its background,
    /// scaled down so that neither side exceeds `max_side`. Without a
    /// renderer or an artboard there is no readback.
    ///
    /// # Errors
    ///
    /// Throws if the messages cannot be encoded.
    #[wasm_bindgen(js_name = renderThumbnail, unchecked_return_type = "SelectionPicture")]
    pub fn render_thumbnail(&self, max_side: u32) -> Result<JsValue, JsValue> {
        self.picture(|session| session.render_thumbnail(max_side))
    }

    fn picture(
        &self,
        start: impl FnOnce(&mut Session) -> Option<render::PendingReadback>,
    ) -> Result<JsValue, JsValue> {
        let (readback, replies) = session_call(&self.bridge, start);
        let object = js_sys::Object::new();
        js_sys::Reflect::set(&object, &"replies".into(), &encode(&replies)?.into())?;
        if let Some(pending) = readback.flatten() {
            js_sys::Reflect::set(
                &object,
                &"readback".into(),
                &SelectionReadback { pending }.into(),
            )?;
        }
        Ok(object.into())
    }
}

/// A picture (the selection's or a thumbnail) being read back: call `poll` once per browser task
/// until it returns something other than `undefined`, then `free`.
#[wasm_bindgen]
pub struct SelectionReadback {
    pending: render::PendingReadback,
}

#[wasm_bindgen]
impl SelectionReadback {
    /// The picture as an 8-bit RGBA PNG once read back; `null` if the readback
    /// or the encoding failed; `undefined` before.
    #[wasm_bindgen(unchecked_return_type = "Uint8Array | null | undefined")]
    #[must_use]
    pub fn poll(&self) -> JsValue {
        match self.pending.poll() {
            None => JsValue::UNDEFINED,
            Some(Ok(image)) => {
                chromavel_engine::imaging::encode_png(image.width, image.height, &image.rgba)
                    .map_or(JsValue::NULL, |png| {
                        js_sys::Uint8Array::from(png.as_slice()).into()
                    })
            }
            Some(Err(_)) => JsValue::NULL,
        }
    }
}
