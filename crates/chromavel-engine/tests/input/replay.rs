//! Replay of recorded input (SPEC-EDT-003 FR-23, T-8; SPEC-EDT-002 T-9).
//!
//! A recording holds `messages`, the bridge messages of a session from `init`
//! on (commands and `input` with their times), and `expect`, the states of
//! view models after them, keyed by the model's name with a lower-case first
//! letter (`viewport`, `tool`, `layerTree`). A command message may carry `bind`: the
//! first node its outcome created is then substituted for the string
//! `"$<bind>"` in later messages, since node IDs are random in WebAssembly.
//! The `Selection` model is compared by its count and bounds for the same
//! reason, the `Guides` and `ArtboardLabels` models without their IDs, the
//! `LayerTree` model by its rows' names, kinds and places in the tree, and the
//! `Tool` model's `textInput` without its node. [`replay_recording`] sends every message, then asks for each
//! expected model, and returns every reply in order; it panics if a model
//! differs from `expect`.
//!
//! Shared by the native tests (`tests/input.rs`) and the WebAssembly ones
//! (`chromavel-wasm/tests/input.rs`), which include this file. Each provides
//! `send`, which delivers one message and returns every reply.

#![allow(
    clippy::panic,
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support: a failed expectation panics"
)]

use std::collections::BTreeMap;

use serde_json::{Value, json};

/// The recording of SPEC-EDT-003 T-8.
pub const RECORDED: &str = include_str!("recorded.json");

/// The selection recording of SPEC-EDT-002 T-9.
pub const SELECTION: &str = include_str!("selection.json");

/// The creation recording of SPEC-EDT-004 T-9.
pub const CREATION: &str = include_str!("creation.json");

/// The editing recording of SPEC-TYP-002 T-10.
pub const EDITING: &str = include_str!("editing.json");

/// The snapping recording of SPEC-EDT-011 T-12 and T-13.
pub const SNAPPING: &str = include_str!("snapping.json");

/// The guide recording of SPEC-EDT-011 T-14.
pub const GUIDES: &str = include_str!("guides.json");

/// The artboard recording of SPEC-EDT-012 T-10 and T-11.
pub const ARTBOARDS: &str = include_str!("artboards.json");

/// Replaces every string `"$name"` bound in `bindings`.
fn substitute(value: &mut Value, bindings: &BTreeMap<String, Value>) {
    match value {
        Value::String(text) => {
            if let Some(bound) = text.strip_prefix('$').and_then(|name| bindings.get(name)) {
                *value = bound.clone();
            }
        }
        Value::Array(items) => items.iter_mut().for_each(|item| substitute(item, bindings)),
        Value::Object(members) => members
            .values_mut()
            .for_each(|member| substitute(member, bindings)),
        _ => {}
    }
}

/// The part of a model's patch, a snapshot, that is the same natively and in
/// WebAssembly.
fn comparable(model: &str, patch: &Value) -> Value {
    let state = &patch["state"];
    if model == "layerTree" {
        // The rows without the IDs of the nodes and their parents.
        let mut rows = patch["reset"].clone();
        for row in rows.as_array_mut().into_iter().flatten() {
            *row = json!({
                "name": row["name"],
                "kind": row["kind"],
                "depth": row["depth"],
                "index": row["index"],
            });
        }
        rows
    } else if model == "artboardLabels" {
        let mut state = state.clone();
        for label in state["labels"].as_array_mut().into_iter().flatten() {
            if let Some(label) = label.as_object_mut() {
                label.remove("id");
            }
        }
        state
    } else if model == "selection" {
        json!({
            "count": state["ids"].as_array().map_or(0, Vec::len),
            "bounds": state["bounds"],
        })
    } else if model == "guides" {
        // Guide IDs are random in WebAssembly too.
        let mut state = state.clone();
        if let Some(guides) = state["guides"].as_array_mut() {
            for guide in guides {
                if let Some(guide) = guide.as_object_mut() {
                    guide.remove("id");
                }
            }
        }
        state
    } else if model == "tool" && state["textInput"].is_object() {
        let mut state = state.clone();
        if let Some(text_input) = state["textInput"].as_object_mut() {
            text_input.remove("node");
        }
        state
    } else {
        state.clone()
    }
}

/// Sends `recording` through `send`; returns every reply.
pub fn replay_recording(recording: &str, send: &mut dyn FnMut(Value) -> Vec<Value>) -> Vec<Value> {
    let recording: Value = serde_json::from_str(recording).expect("the recording is JSON");
    let mut bindings = BTreeMap::new();
    let mut replies = Vec::new();
    for message in recording["messages"].as_array().expect("`messages`") {
        let mut message = message.clone();
        substitute(&mut message, &bindings);
        let bind = message
            .as_object_mut()
            .and_then(|members| members.remove("bind"));
        let answer = send(message.clone());
        if let Some(Value::String(name)) = bind {
            let created = answer
                .iter()
                .find(|reply| reply["id"] == message["id"])
                .map(|reply| reply["value"]["created"][0].clone())
                .filter(|id| !id.is_null())
                .unwrap_or_else(|| panic!("no node created for {name}: {answer:?}"));
            bindings.insert(name, created);
        }
        replies.extend(answer);
    }
    let expect = recording["expect"].as_object().expect("`expect`");
    for (index, (key, expected)) in (1_000_u32..).zip(expect) {
        let mut model = key.clone();
        model[..1].make_ascii_uppercase();
        let answer = send(json!({
            "kind": "query", "id": index,
            "query": { "type": "GetViewModel", "model": model }
        }));
        let state = answer
            .iter()
            .find(|reply| reply["id"] == index)
            .map(|reply| comparable(key, &reply["value"]["patch"]))
            .unwrap_or_else(|| panic!("no answer for {model}: {answer:?}"));
        assert!(
            same(&state, expected),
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
