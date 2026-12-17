//! SPEC-EDT-003 T-8, SPEC-EDT-002 T-9 and SPEC-EDT-004 T-9, WebAssembly half:
//! the recorded input, the selection recording and the creation recording
//! replay through the WebAssembly adapter to the view-model states the native
//! tests check. Runs in Node (`just test-wasm`).

#![cfg(target_arch = "wasm32")]
#![allow(
    clippy::unwrap_used,
    reason = "test code: clippy.toml exempts #[test] functions but does not recognize #[wasm_bindgen_test]"
)]

#[path = "../../chromavel-engine/tests/input/replay.rs"]
mod replay;

use chromavel_wasm::EngineBridge;
use js_sys::JSON;
use serde_json::Value;
use wasm_bindgen_test::wasm_bindgen_test;

/// Sends `recording` through a new WebAssembly bridge.
fn replay_in_webassembly(recording: &str) {
    let mut bridge = EngineBridge::new().unwrap();
    replay::replay_recording(recording, &mut |message: Value| {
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

#[wasm_bindgen_test]
fn t8_recorded_input_replays_in_webassembly() {
    replay_in_webassembly(replay::RECORDED);
}

#[wasm_bindgen_test]
fn t9_recorded_selection_replays_in_webassembly() {
    replay_in_webassembly(replay::SELECTION);
}

#[wasm_bindgen_test]
fn t9_recorded_creation_replays_in_webassembly() {
    replay_in_webassembly(replay::CREATION);
}

#[wasm_bindgen_test]
fn t10_recorded_editing_replays_in_webassembly() {
    replay_in_webassembly(replay::EDITING);
}
