//! The shared script through the WebAssembly adapter and real JavaScript
//! values, unchanged (SPEC-ENG-003 T-3). Runs with
//! `cargo test -p chromavel-wasm --target wasm32-unknown-unknown`.

#![cfg(target_arch = "wasm32")]
#![allow(
    clippy::unwrap_used,
    reason = "test code: clippy.toml exempts #[test] functions but does not recognize #[wasm_bindgen_test]"
)]

#[path = "../../chromavel-engine/tests/script/runner.rs"]
mod runner;

use chromavel_wasm::EngineBridge;
use js_sys::JSON;
use serde_json::Value;
use wasm_bindgen_test::wasm_bindgen_test;

#[wasm_bindgen_test]
fn t3_the_shared_script_passes_in_webassembly() {
    let mut bridge = EngineBridge::new().unwrap();
    runner::run(&mut |message: Value| {
        let message = JSON::parse(&message.to_string()).unwrap();
        bridge
            .handle(&message)
            .unwrap()
            .iter()
            .map(|reply| {
                let text = JSON::stringify(&reply).unwrap().as_string().unwrap();
                serde_json::from_str(&text).unwrap()
            })
            .collect()
    });
}
