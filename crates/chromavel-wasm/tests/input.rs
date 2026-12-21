//! SPEC-EDT-003 T-8, SPEC-EDT-002 T-9, SPEC-EDT-004 T-9 and SPEC-EDT-011
//! T-12 and T-13, WebAssembly half: the recorded input and the selection,
//! creation, editing and snapping recordings replay through the WebAssembly adapter to the view-model states the native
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

/// SPEC-EDT-011 T-12 and T-13: the snapping recording.
#[wasm_bindgen_test]
fn spec_edt_011_t12_t13_recorded_snapping_replays_in_webassembly() {
    replay_in_webassembly(replay::SNAPPING);
}

/// SPEC-EDT-011 T-14: the guide recording.
#[wasm_bindgen_test]
fn spec_edt_011_t14_recorded_guides_replay_in_webassembly() {
    replay_in_webassembly(replay::GUIDES);
}

/// SPEC-EDT-012 T-10 and T-11: the artboard recording.
#[wasm_bindgen_test]
fn spec_edt_012_t10_t11_recorded_artboards_replay_in_webassembly() {
    replay_in_webassembly(replay::ARTBOARDS);
}
