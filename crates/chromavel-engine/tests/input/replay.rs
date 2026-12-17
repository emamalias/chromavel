//! Replay of the recorded input (SPEC-EDT-003 FR-23, T-8).
//!
//! `recorded.json` holds `messages`, the bridge messages of a session from
//! `init` on (commands and `input` with their times), and `expect`, the states
//! of the `Viewport` and `Tool` view models after them. [`replay`] sends every
//! message, then asks for both models, and returns every reply in order; it
//! panics if a model differs from `expect`.
//!
//! Shared by the native test (`tests/input.rs`) and the WebAssembly one
//! (`chromavel-wasm/tests/input.rs`), which include this file. Each provides
//! `send`, which delivers one message and returns every reply.

#![allow(
    clippy::panic,
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support: a failed expectation panics"
)]

use serde_json::{Value, json};

/// The recording.
pub const RECORDED: &str = include_str!("recorded.json");

/// Sends the recording through `send`; returns every reply.
pub fn replay(send: &mut dyn FnMut(Value) -> Vec<Value>) -> Vec<Value> {
    let recording: Value = serde_json::from_str(RECORDED).expect("recorded.json is JSON");
    let mut replies = Vec::new();
    for message in recording["messages"].as_array().expect("`messages`") {
        replies.extend(send(message.clone()));
    }
    for (id, model) in [(1_000, "Viewport"), (1_001, "Tool")] {
        let answer = send(json!({
            "kind": "query", "id": id,
            "query": { "type": "GetViewModel", "model": model }
        }));
        let state = answer
            .iter()
            .find(|reply| reply["id"] == id)
            .map(|reply| reply["value"]["patch"]["state"].clone())
            .unwrap_or_else(|| panic!("no answer for {model}: {answer:?}"));
        let key = model.to_lowercase();
        assert!(
            same(&state, &recording["expect"][&key]),
            "the {model} view model after the recording: {state}"
        );
        replies.extend(answer);
    }
    replies
}

/// Equal values, numbers compared as `f64` (JavaScript writes `800.0` as `800`).
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => a.as_f64() == b.as_f64(),
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b))
        }
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len()
                && a.iter()
                    .all(|(key, value)| b.get(key).is_some_and(|other| same(value, other)))
        }
        _ => a == b,
    }
}
