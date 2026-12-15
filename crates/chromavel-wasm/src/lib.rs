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

#[cfg(target_arch = "wasm32")]
pub use render_spike::{RenderSpike, RenderSpikeReadback};

use std::cell::RefCell;

use chromavel_engine::protocol::{Bridge, FromEngine, RequestId, ToEngine};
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

/// One engine session, driven by protocol messages.
#[wasm_bindgen]
pub struct EngineBridge {
    bridge: Bridge,
}

#[wasm_bindgen]
impl EngineBridge {
    /// A session waiting for the `init` message.
    #[wasm_bindgen(constructor)]
    #[must_use]
    pub fn new() -> Self {
        Self {
            bridge: Bridge::new(),
        }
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
            Ok(message) => self.bridge.handle(message),
            Err(error) => vec![Bridge::malformed(request_id(message), error.to_string())],
        };
        encode(&replies)
    }
}

impl Default for EngineBridge {
    fn default() -> Self {
        Self::new()
    }
}

/// The `id` field of a message that failed to decode, if it is a valid request ID.
fn request_id(message: &JsValue) -> Option<RequestId> {
    let id = js_sys::Reflect::get(message, &JsValue::from_str("id")).ok()?;
    serde_wasm_bindgen::from_value(id).ok()
}

/// Encodes replies as plain objects and arrays (no `Map`), so they survive `postMessage`.
fn encode(replies: &[FromEngine]) -> Result<js_sys::Array, JsError> {
    let serializer = serde_wasm_bindgen::Serializer::json_compatible();
    let array = js_sys::Array::new();
    for reply in replies {
        array.push(&reply.serialize(&serializer)?);
    }
    Ok(array)
}
