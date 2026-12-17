//! Chromavel WebAssembly bindings.
//!
//! A thin adapter (SPEC-ENG-003, section 5): it decodes each JavaScript message into
//! a [`ToEngine`], passes it to the engine's [`Bridge`], and encodes the replies as
//! plain, structured-clone-compatible JavaScript values. It contains no logic a
//! native host would need.
//!
//! Panics abort in WebAssembly, so they cannot be returned as values. The worker
//! registers a reporter with [`set_panic_reporter`]; the panic hook calls it with
//! the panic message, the call then traps, and the worker turns the trap into a
//! `fatal` message and stops calling into the module.

// `wgpu` creates surfaces from canvases only in the browser.
// TODO(TD-24): replace with the session's renderer in M2.4; until then every build ships the spike.
#[cfg(target_arch = "wasm32")]
mod render_spike;

// The compositor's golden run in browsers (`/dev/compositor`).
// TODO(TD-37): replaced by the session's canvas in M3.1, with the spike.
#[cfg(target_arch = "wasm32")]
mod compositor;

#[cfg(target_arch = "wasm32")]
pub use compositor::{CompositorHarness, CompositorReadback};

// The editor canvas: the session's renderer and its frames (SPEC-EDT-001).
#[cfg(target_arch = "wasm32")]
mod canvas;

// The job worker's hashing, probing and decoding (SPEC-AST-001).
mod jobs;
pub use jobs::{decode_job, import_job};
#[cfg(target_arch = "wasm32")]
pub use render_spike::{RenderSpike, RenderSpikeReadback};

use std::cell::RefCell;
use std::rc::Rc;

use chromavel_engine::protocol::{Bridge, FromEngine, RequestId, ToEngine};
use chromavel_engine::session::Host;
use js_sys::{Function, Reflect, Uint8Array};
use serde::Serialize;
use wasm_bindgen::prelude::*;

// The generated `.d.ts` names the protocol types from `engine-client` instead of `any`
// (SPEC-ENG-003 TR-4). The path is relative to the wasm-bindgen output directories
// `packages/engine-client/wasm*/`.
#[wasm_bindgen(typescript_custom_section)]
const PROTOCOL_IMPORT: &str = r#"import type { FromEngine } from "../src/generated/protocol";"#;

/// The panic hook is installed once; later calls only replace the reporter.
static INSTALL_HOOK: std::sync::Once = std::sync::Once::new();

thread_local! {
    static PANIC_REPORTER: RefCell<Option<js_sys::Function>> = const { RefCell::new(None) };
}

/// Registers `reporter`, called with the panic message (a string) when the engine
/// panics, just before the call that panicked traps. Calling it again replaces the reporter.
#[wasm_bindgen(js_name = setPanicReporter)]
pub fn set_panic_reporter(
    #[wasm_bindgen(unchecked_param_type = "(message: string) => void")] reporter: js_sys::Function,
) {
    PANIC_REPORTER.with(|slot| *slot.borrow_mut() = Some(reporter));
    INSTALL_HOOK.call_once(|| {
        // The hook that was installed before (the default one, or a test harness's) still
        // runs after the reporter, so its output is kept.
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let message = JsValue::from_str(&info.to_string());
            PANIC_REPORTER.with(|slot| {
                if let Ok(slot) = slot.try_borrow()
                    && let Some(reporter) = slot.as_ref()
                {
                    // Nothing can be done if the reporter itself throws: the trap follows anyway.
                    let _ = reporter.call1(&JsValue::NULL, &message);
                }
            });
            previous(info);
        }));
    });
}

/// The worker's frame requester (`EngineBridge.setFrameRequester`), shared by the
/// bridge and its host.
type FrameRequester = Rc<RefCell<Option<Function>>>;

/// The browser host (SPEC-ENG-003 section 5): IDs come from `crypto.getRandomValues`
/// of the global scope, the worker's or Node's; frames from the worker's requester; the
/// clock is `performance.timeOrigin + performance.now()`, the same in the window and the
/// worker (SPEC-EDT-001 section 6).
#[derive(Debug)]
struct BrowserHost {
    crypto: JsValue,
    get_random_values: Function,
    buffer: Uint8Array,
    frames: FrameRequester,
    /// `performance`, its `now` and its `timeOrigin`; `None` without one.
    clock: Option<(JsValue, Function, f64)>,
}

impl BrowserHost {
    /// Fails if the global scope has no `crypto.getRandomValues`.
    fn new(frames: FrameRequester) -> Result<Self, JsError> {
        let crypto = Reflect::get(&js_sys::global(), &JsValue::from_str("crypto"))
            .map_err(|_| JsError::new("no crypto in the global scope"))?;
        let get_random_values = Reflect::get(&crypto, &JsValue::from_str("getRandomValues"))
            .ok()
            .and_then(|value| value.dyn_into::<Function>().ok())
            .ok_or_else(|| JsError::new("no crypto.getRandomValues"))?;
        let clock = Reflect::get(&js_sys::global(), &JsValue::from_str("performance"))
            .ok()
            .filter(JsValue::is_object)
            .and_then(|performance| {
                let now = Reflect::get(&performance, &JsValue::from_str("now"))
                    .ok()?
                    .dyn_into::<Function>()
                    .ok()?;
                let origin = Reflect::get(&performance, &JsValue::from_str("timeOrigin"))
                    .ok()?
                    .as_f64()?;
                Some((performance, now, origin))
            });
        Ok(Self {
            crypto,
            get_random_values,
            buffer: Uint8Array::new_with_length(16),
            frames,
            clock,
        })
    }
}

impl Host for BrowserHost {
    /// # Panics
    ///
    /// If `crypto.getRandomValues` throws, which it does only for buffers over
    /// 65,536 bytes. Without random values no ID can be made safely, so the
    /// session stops with `engine.panic`.
    #[allow(
        clippy::panic,
        reason = "no safe identifier can be made without the random source"
    )]
    fn random_u128(&mut self) -> u128 {
        if let Err(error) = self.get_random_values.call1(&self.crypto, &self.buffer) {
            panic!("crypto.getRandomValues failed: {error:?}");
        }
        let mut bytes = [0; 16];
        self.buffer.copy_to(&mut bytes);
        u128::from_le_bytes(bytes)
    }

    /// Calls the worker's frame requester, if one is registered. It only schedules
    /// a callback; one that throws loses this request, and the next change asks again.
    fn now_ms(&self) -> Option<f64> {
        let (performance, now, origin) = self.clock.as_ref()?;
        Some(origin + now.call0(performance).ok()?.as_f64()?)
    }

    fn request_frame(&mut self) {
        if let Ok(frames) = self.frames.try_borrow()
            && let Some(callback) = frames.as_ref()
        {
            let _ = callback.call0(&JsValue::NULL);
        }
    }
}

/// One engine session, driven by protocol messages.
#[wasm_bindgen]
pub struct EngineBridge {
    // Shared with the futures of `attachCanvas` and `renderFrame`, which the worker
    // runs one at a time with the other messages.
    bridge: Rc<RefCell<Bridge>>,
    #[cfg_attr(
        not(target_arch = "wasm32"),
        expect(
            dead_code,
            reason = "frames are drawn only on a canvas, in the browser"
        )
    )]
    frames: FrameRequester,
}

#[wasm_bindgen]
impl EngineBridge {
    /// A session waiting for the `init` message.
    ///
    /// # Errors
    ///
    /// If the global scope has no `crypto.getRandomValues`, the random source for IDs.
    #[wasm_bindgen(constructor)]
    pub fn new() -> Result<Self, JsError> {
        let frames = FrameRequester::default();
        Ok(Self {
            bridge: Rc::new(RefCell::new(Bridge::new(Box::new(BrowserHost::new(
                Rc::clone(&frames),
            )?)))),
            frames,
        })
    }

    /// Handles one message and returns the messages to post back, in order.
    ///
    /// A message that does not decode is answered with `bridge.malformed_message`,
    /// as a result if its `id` is readable and as a notice otherwise.
    ///
    /// # Errors
    ///
    /// Only if a reply cannot be converted to a JavaScript value, which indicates a bug.
    #[wasm_bindgen(unchecked_return_type = "FromEngine[]")]
    pub fn handle(
        &mut self,
        // Untrusted: decoded and validated here, so any value is accepted.
        #[wasm_bindgen(unchecked_param_type = "unknown")] message: &JsValue,
    ) -> Result<js_sys::Array, JsError> {
        let replies = match serde_wasm_bindgen::from_value::<ToEngine>(message.clone()) {
            Ok(message) => self.bridge.borrow_mut().handle(message),
            Err(error) => vec![Bridge::malformed(request_id(message), error.to_string())],
        };
        encode(&replies)
    }
}

/// The `id` field of a message that failed to decode, if it is a valid request ID.
fn request_id(message: &JsValue) -> Option<RequestId> {
    let id = js_sys::Reflect::get(message, &JsValue::from_str("id")).ok()?;
    serde_wasm_bindgen::from_value(id).ok()
}

/// Encodes replies as plain objects and arrays (no `Map`), so they survive `postMessage`.
fn encode(replies: &[FromEngine]) -> Result<js_sys::Array, JsError> {
    let array = js_sys::Array::new();
    for reply in replies {
        array.push(&reply.serialize(&serializer())?);
    }
    Ok(array)
}

/// JSON-compatible values, except that bytes (images, imported files) become a
/// `Uint8Array` rather than an array of numbers, which `postMessage` can transfer.
fn serializer() -> serde_wasm_bindgen::Serializer {
    serde_wasm_bindgen::Serializer::json_compatible().serialize_bytes_as_arrays(false)
}

/// `value` as a JavaScript value; `undefined` if it does not convert, which the
/// protocol types always do.
pub(crate) fn to_js_value(value: &impl Serialize) -> JsValue {
    value.serialize(&serializer()).unwrap_or(JsValue::UNDEFINED)
}
