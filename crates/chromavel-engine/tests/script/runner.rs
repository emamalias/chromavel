//! Runner of the shared script (SPEC-ENG-003 section 10, T-2 and T-3).
//!
//! `script.json` is a list of steps. Each step sends one command or query and
//! states what comes back:
//!
//! - `command` or `query`: the message body; the runner adds the envelope and
//!   a request ID.
//! - `error`: the expected error code; without it the request must succeed.
//! - `bind`: names for the IDs in the result's `created` list, in order.
//! - `keep`: names for members of the result's `value`, as
//!   `{ "name": "member" }`; a copied fragment's bytes, for example, kept as
//!   an array of numbers on every host.
//! - `result`: a pattern for the result's `value`.
//! - `expect`: a pattern for the state of each named view model after the
//!   step, read with `GetViewModel`: the `reset` rows of `LayerTree`, the
//!   `state` of `Selection`, `History` and `DocumentInfo`.
//!
//! A string `"@name"` anywhere in a message or a pattern stands for the ID
//! bound to `name`, or the value kept as `name`; IDs differ between hosts, so
//! the script never holds one.
//! A pattern matches a value when every member it names matches (members it
//! leaves out are not checked, and `null` also matches a missing member),
//! arrays have the same length and match element by element (an array whose
//! last element is the string `"..."` matches any array that starts with the
//! elements before it), and other values are equal.
//!
//! The runner is shared by the native test (`tests/script.rs`) and the
//! WebAssembly one (`chromavel-wasm/tests/script.rs`), which include this file.
//! Each provides `send`, which delivers one message and returns every reply.

#![allow(
    clippy::panic,
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support: a failed expectation panics with its step"
)]

use std::collections::HashMap;

use serde_json::{Value, json};

/// The shared script.
pub const SCRIPT: &str = include_str!("../script.json");

/// Runs every step of the script through `send`, from `init` on.
pub fn run(send: &mut dyn FnMut(Value) -> Vec<Value>) {
    let script: Value = serde_json::from_str(SCRIPT).expect("script.json is JSON");
    let replies = send(json!({
        "kind": "init",
        "protocol": 1,
        "config": { "locale": "en", "debug": false },
    }));
    assert!(
        matches!(replies.as_slice(), [ready] if ready["kind"] == "ready"),
        "init: {replies:?}"
    );
    let mut runner = Runner {
        send,
        bindings: HashMap::new(),
        next_id: 1,
    };
    let steps = script["steps"].as_array().expect("`steps` is an array");
    for (index, step) in steps.iter().enumerate() {
        let label = format!(
            "step {} ({})",
            index + 1,
            step["note"].as_str().unwrap_or("")
        );
        runner.step(&label, step);
    }
}

struct Runner<'a> {
    send: &'a mut dyn FnMut(Value) -> Vec<Value>,
    bindings: HashMap<String, Value>,
    next_id: u64,
}

impl Runner<'_> {
    fn step(&mut self, label: &str, step: &Value) {
        let (kind, body) = match (step.get("command"), step.get("query")) {
            (Some(body), None) => ("command", body),
            (None, Some(body)) => ("query", body),
            _ => panic!("{label}: needs one of `command` and `query`"),
        };
        let body = self.substitute(body, label);
        let result = self.request(kind, &body, label);
        match step.get("error").and_then(Value::as_str) {
            Some(code) => {
                assert_eq!(
                    result["ok"], false,
                    "{label}: expected {code}, got {result}"
                );
                assert_eq!(result["error"]["code"], code, "{label}: {result}");
            }
            None => assert_eq!(result["ok"], true, "{label}: {result}"),
        }
        if let Some(names) = step.get("bind") {
            let created = result["value"]["created"]
                .as_array()
                .unwrap_or_else(|| panic!("{label}: no `created` in {result}"));
            let names = names.as_array().expect("`bind` is an array");
            assert_eq!(names.len(), created.len(), "{label}: created {created:?}");
            for (name, id) in names.iter().zip(created) {
                let name = name.as_str().expect("a name").to_owned();
                assert!(id.is_string(), "{label}: {id} is not an ID");
                let id = id.clone();
                assert!(
                    self.bindings.insert(name.clone(), id).is_none(),
                    "{label}: `{name}` is bound twice"
                );
            }
        }
        if let Some(names) = step.get("keep").and_then(Value::as_object) {
            for (name, member) in names {
                let member = member.as_str().expect("a member name");
                let value = bytes_as_array(
                    result["value"]
                        .get(member)
                        .unwrap_or_else(|| panic!("{label}: no `{member}` in {result}")),
                );
                assert!(
                    self.bindings.insert(name.clone(), value).is_none(),
                    "{label}: `{name}` is bound twice"
                );
            }
        }
        if let Some(pattern) = step.get("result") {
            let pattern = self.substitute(pattern, label);
            check(&pattern, &result["value"], &format!("{label}: result"));
        }
        if let Some(models) = step.get("expect").and_then(Value::as_object) {
            for (model, pattern) in models {
                let pattern = self.substitute(pattern, label);
                let state = self.model(model, label);
                check(&pattern, &state, &format!("{label}: {model}"));
            }
        }
    }

    /// Sends one request; checks that only events come before its result and
    /// that the result carries its ID (FR-4).
    fn request(&mut self, kind: &str, body: &Value, label: &str) -> Value {
        let id = self.next_id;
        self.next_id += 1;
        let mut replies = (self.send)(json!({ "kind": kind, "id": id, kind: body }));
        let result = replies.pop().unwrap_or_else(|| panic!("{label}: no reply"));
        assert_eq!(result["kind"], "result", "{label}: last reply {result}");
        assert_eq!(result["id"], id, "{label}: result for another request");
        for reply in &replies {
            assert_eq!(
                reply["kind"], "event",
                "{label}: before the result: {reply}"
            );
        }
        result
    }

    /// The state of a view model, from a full snapshot.
    fn model(&mut self, model: &str, label: &str) -> Value {
        let result = self.request(
            "query",
            &json!({ "type": "GetViewModel", "model": model }),
            label,
        );
        assert_eq!(
            result["ok"], true,
            "{label}: GetViewModel {model}: {result}"
        );
        let patch = &result["value"]["patch"];
        let member = if model == "LayerTree" {
            "reset"
        } else {
            "state"
        };
        patch[member].clone()
    }

    fn substitute(&self, value: &Value, label: &str) -> Value {
        match value {
            Value::String(text) => match text.strip_prefix('@') {
                Some(name) => self
                    .bindings
                    .get(name)
                    .unwrap_or_else(|| panic!("{label}: `{name}` is not bound"))
                    .clone(),
                None => value.clone(),
            },
            Value::Array(items) => items
                .iter()
                .map(|item| self.substitute(item, label))
                .collect(),
            Value::Object(members) => members
                .iter()
                .map(|(key, item)| (key.clone(), self.substitute(item, label)))
                .collect(),
            Value::Null | Value::Bool(_) | Value::Number(_) => value.clone(),
        }
    }
}

/// `value`, with a `Uint8Array` that `JSON.stringify` wrote as an object of
/// indices (`{"0": 123, "1": 34}`, in WebAssembly) turned back into an array.
fn bytes_as_array(value: &Value) -> Value {
    match value {
        Value::Object(members)
            if !members.is_empty()
                && (0..members.len()).all(|index| members.contains_key(&index.to_string())) =>
        {
            (0..members.len())
                .map(|index| members[&index.to_string()].clone())
                .collect()
        }
        _ => value.clone(),
    }
}

/// Panics unless `actual` matches `pattern`.
fn check(pattern: &Value, actual: &Value, path: &str) {
    match (pattern, actual) {
        (Value::Object(expected), Value::Object(members)) => {
            for (key, item) in expected {
                let path = format!("{path}.{key}");
                match members.get(key) {
                    Some(value) => check(item, value, &path),
                    None => assert!(item.is_null(), "{path}: missing"),
                }
            }
        }
        (Value::Array(expected), Value::Array(items)) => {
            let (expected, prefix) = match expected.split_last() {
                Some((Value::String(last), rest)) if last == "..." => (rest, true),
                _ => (expected.as_slice(), false),
            };
            if prefix {
                assert!(
                    items.len() >= expected.len(),
                    "{path}: length; expected at least {pattern}, got {actual}"
                );
            } else {
                assert_eq!(
                    expected.len(),
                    items.len(),
                    "{path}: length; expected {pattern}, got {actual}"
                );
            }
            for (index, (item, value)) in expected.iter().zip(items).enumerate() {
                check(item, value, &format!("{path}[{index}]"));
            }
        }
        (Value::Number(expected), Value::Number(value)) => {
            let (expected, value) = (expected.as_f64().unwrap(), value.as_f64().unwrap());
            assert!(
                (expected - value).abs() < 1e-6,
                "{path}: expected {expected}, got {value}"
            );
        }
        _ => assert_eq!(pattern, actual, "{path}"),
    }
}
