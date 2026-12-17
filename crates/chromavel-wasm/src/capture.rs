//! Test hook (feature `test-hooks`): the editor canvas's frame read back, for the
//! compositor's golden scenes in browsers (SPEC-RND-001 T-13). The browser test
//! builds each scene through the live session, then the worker calls a capture
//! until it returns a readback and polls that once per task.
//!
//! These methods exist only in the test-hooks build, so the worker reaches them
//! through an optional interface rather than the generated `.d.ts`.

use chromavel_engine::render::{PendingReadback, RenderError};
use chromavel_engine::session::Capture;
use wasm_bindgen::prelude::*;

use crate::{EngineBridge, encode};

#[wasm_bindgen(typescript_custom_section)]
const CAPTURE_TYPES: &str = r#"
/** A capture's messages to post, and its readback once the session has settled. */
export interface DebugCapture {
  replies: FromEngine[];
  readback?: CaptureReadback;
}
"#;

#[wasm_bindgen]
impl EngineBridge {
    /// Sets the canvas to `width` × `height` CSS pixels at `device_pixel_ratio`
    /// and the view to `origin_x`, `origin_y` at `zoom`, draws, and once the
    /// session has settled starts reading the frame back; no readback while
    /// something is pending. Returns the messages to post with it, which carry
    /// the decode jobs and font loads it waits for.
    ///
    /// # Errors
    ///
    /// Throws `"<code>: <detail>"` without a canvas or a document, for a
    /// malformed request, and for render errors.
    #[wasm_bindgen(js_name = debugCaptureScreen, unchecked_return_type = "DebugCapture")]
    pub fn debug_capture_screen(
        &self,
        width: f64,
        height: f64,
        device_pixel_ratio: f64,
        origin_x: f64,
        origin_y: f64,
        zoom: f64,
    ) -> Result<JsValue, JsValue> {
        self.capture(Capture::Screen {
            size: [width, height],
            device_pixel_ratio,
            origin: [origin_x, origin_y],
            zoom,
        })
    }

    /// Exports the first artboard at `scale` on a transparent background, once
    /// the session has settled; no readback while something is pending.
    ///
    /// # Errors
    ///
    /// As [`Self::debug_capture_screen`].
    #[wasm_bindgen(js_name = debugCaptureExport, unchecked_return_type = "DebugCapture")]
    pub fn debug_capture_export(&self, scale: f64) -> Result<JsValue, JsValue> {
        self.capture(Capture::Export { scale })
    }

    fn capture(&self, capture: Capture) -> Result<JsValue, JsValue> {
        let (result, replies) = self
            .bridge
            .borrow_mut()
            .with_session(|session| session.debug_capture(capture))
            .ok_or_else(|| JsValue::from_str("bridge.no_session: no session"))?;
        let readback = result.map_err(|error| thrown(&error))?;
        let object = js_sys::Object::new();
        js_sys::Reflect::set(&object, &"replies".into(), &encode(&replies)?.into())?;
        if let Some(pending) = readback {
            js_sys::Reflect::set(
                &object,
                &"readback".into(),
                &CaptureReadback { pending }.into(),
            )?;
        }
        Ok(object.into())
    }
}

/// A frame being read back: call `poll` once per browser task until it returns
/// an image.
#[wasm_bindgen]
pub struct CaptureReadback {
    pending: PendingReadback,
}

#[wasm_bindgen]
impl CaptureReadback {
    /// `{ width, height, rgba }` once ready (premultiplied RGBA8, rows top to
    /// bottom); `undefined` before.
    ///
    /// # Errors
    ///
    /// Throws `"gpu.error: <detail>"` if the readback failed.
    #[wasm_bindgen(
        unchecked_return_type = "{ width: number; height: number; rgba: Uint8Array } | undefined"
    )]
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
            Some(Err(error)) => Err(thrown(&error)),
        }
    }
}

fn thrown(error: &RenderError) -> JsValue {
    JsValue::from_str(&format!("{}: {}", error.code(), error.detail()))
}
