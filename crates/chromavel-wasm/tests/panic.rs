//! SPEC-ENG-003 T-5: with the panic reporter installed, `DebugPanic` traps, and the hook
//! that was installed before the reporter's (here the test harness's) still receives the
//! panic message. A trap leaves the instance unusable (the panic count is never reset),
//! so this test lives in its own binary and is the only one in it. That the reporter
//! receives the message and that later requests are refused is tested with the real
//! module in browsers by T-12, and with the worker in `packages/engine-client`.
//! Runs in Node (`just test-wasm`) and in headless Chromium and Firefox
//! (`just test-wasm-browsers`).

#![cfg(all(target_arch = "wasm32", feature = "test-hooks"))]
#![allow(
    clippy::unwrap_used,
    reason = "test code: clippy.toml exempts #[test] functions but does not recognize #[wasm_bindgen_test]"
)]

use chromavel_wasm::{EngineBridge, set_panic_reporter};
use js_sys::{Function, JSON};
use wasm_bindgen::JsValue;
use wasm_bindgen_test::wasm_bindgen_test;

fn parse(json: &str) -> JsValue {
    JSON::parse(json).unwrap()
}

#[wasm_bindgen_test]
#[should_panic(expected = "DebugPanic requested")]
fn t5_debug_panic_traps_with_its_message() {
    set_panic_reporter(Function::new_with_args(
        "message",
        "globalThis.chromavelRecordedPanic = message;",
    ));
    let mut bridge = EngineBridge::new().unwrap();
    bridge
        .handle(&parse(
            r#"{"kind":"init","protocol":1,"config":{"locale":"en","debug":true}}"#,
        ))
        .unwrap();
    let _ = bridge.handle(&parse(
        r#"{"kind":"query","id":1,"query":{"type":"DebugPanic"}}"#,
    ));
}
