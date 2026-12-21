//! Recorded input replays deterministically natively (SPEC-EDT-003 T-8). The
//! same recording runs in WebAssembly (`chromavel-wasm/tests/input.rs`).

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions: a failure panics"
)]

#[path = "input/replay.rs"]
mod replay;

use chromavel_engine::protocol::{Bridge, ToEngine};
use chromavel_engine::session::SequentialHost;
use serde_json::Value;

fn run() -> Vec<Value> {
    let mut bridge = Bridge::new(Box::new(SequentialHost::new()));
    replay::replay_recording(replay::RECORDED, &mut |message: Value| {
        let message: ToEngine = serde_json::from_value(message).unwrap();
        bridge
            .handle(message)
            .into_iter()
            .map(|reply| serde_json::to_value(reply).unwrap())
            .collect()
    })
}

#[test]
fn t8_recorded_input_replays_identically() {
    let first = run();
    let second = run();
    assert_eq!(first, second);
    // The recording reached the engine: no notice of malformed input.
    assert!(
        !first.iter().any(|reply| reply["event"]["type"] == "Notice"),
        "a notice was sent: {first:?}"
    );
}

/// SPEC-EDT-002 T-9: the selection recording replays identically, natively.
#[test]
fn t9_recorded_selection_replays_identically() {
    let replay_selection = || {
        let mut bridge = Bridge::new(Box::new(SequentialHost::new()));
        replay::replay_recording(replay::SELECTION, &mut |message: Value| {
            let message: ToEngine = serde_json::from_value(message).unwrap();
            bridge
                .handle(message)
                .into_iter()
                .map(|reply| serde_json::to_value(reply).unwrap())
                .collect()
        })
    };
    let first = replay_selection();
    assert_eq!(first, replay_selection());
    assert!(
        !first.iter().any(|reply| reply["event"]["type"] == "Notice"),
        "a notice was sent: {first:?}"
    );
}

/// SPEC-EDT-004 T-9: the creation recording replays identically, natively.
#[test]
fn t9_recorded_creation_replays_identically() {
    let replay_creation = || {
        let mut bridge = Bridge::new(Box::new(SequentialHost::new()));
        replay::replay_recording(replay::CREATION, &mut |message: Value| {
            let message: ToEngine = serde_json::from_value(message).unwrap();
            bridge
                .handle(message)
                .into_iter()
                .map(|reply| serde_json::to_value(reply).unwrap())
                .collect()
        })
    };
    let first = replay_creation();
    assert_eq!(first, replay_creation());
    assert!(
        !first.iter().any(|reply| reply["event"]["type"] == "Notice"),
        "a notice was sent: {first:?}"
    );
}

/// SPEC-TYP-002 T-10: the editing recording replays identically, natively.
#[test]
fn t10_recorded_editing_replays_identically() {
    let replay_editing = || {
        let mut bridge = Bridge::new(Box::new(SequentialHost::new()));
        replay::replay_recording(replay::EDITING, &mut |message: Value| {
            let message: ToEngine = serde_json::from_value(message).unwrap();
            bridge
                .handle(message)
                .into_iter()
                .map(|reply| serde_json::to_value(reply).unwrap())
                .collect()
        })
    };
    let first = replay_editing();
    assert_eq!(first, replay_editing());
    assert!(
        !first.iter().any(|reply| reply["event"]["type"] == "Notice"),
        "a notice was sent: {first:?}"
    );
}

/// SPEC-EDT-011 T-12 and T-13: the snapping recording replays identically,
/// natively.
#[test]
fn spec_edt_011_t12_t13_recorded_snapping_replays_identically() {
    let replay_snapping = || {
        let mut bridge = Bridge::new(Box::new(SequentialHost::new()));
        replay::replay_recording(replay::SNAPPING, &mut |message: Value| {
            let message: ToEngine = serde_json::from_value(message).unwrap();
            bridge
                .handle(message)
                .into_iter()
                .map(|reply| serde_json::to_value(reply).unwrap())
                .collect()
        })
    };
    let first = replay_snapping();
    assert_eq!(first, replay_snapping());
    assert!(
        !first.iter().any(|reply| reply["event"]["type"] == "Notice"),
        "a notice was sent: {first:?}"
    );
}

/// SPEC-EDT-011 T-14: the guide recording replays identically, natively.
#[test]
fn spec_edt_011_t14_recorded_guides_replay_identically() {
    let replay_guides = || {
        let mut bridge = Bridge::new(Box::new(SequentialHost::new()));
        replay::replay_recording(replay::GUIDES, &mut |message: Value| {
            let message: ToEngine = serde_json::from_value(message).unwrap();
            bridge
                .handle(message)
                .into_iter()
                .map(|reply| serde_json::to_value(reply).unwrap())
                .collect()
        })
    };
    let first = replay_guides();
    assert_eq!(first, replay_guides());
    assert!(
        !first.iter().any(|reply| reply["event"]["type"] == "Notice"),
        "a notice was sent: {first:?}"
    );
}

/// SPEC-EDT-012 T-10 and T-11: the artboard recording replays identically,
/// natively.
#[test]
fn spec_edt_012_t10_t11_recorded_artboards_replay_identically() {
    let replay_artboards = || {
        let mut bridge = Bridge::new(Box::new(SequentialHost::new()));
        replay::replay_recording(replay::ARTBOARDS, &mut |message: Value| {
            let message: ToEngine = serde_json::from_value(message).unwrap();
            bridge
                .handle(message)
                .into_iter()
                .map(|reply| serde_json::to_value(reply).unwrap())
                .collect()
        })
    };
    let first = replay_artboards();
    assert_eq!(first, replay_artboards());
    assert!(
        !first.iter().any(|reply| reply["event"]["type"] == "Notice"),
        "a notice was sent: {first:?}"
    );
}
