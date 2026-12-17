//! Command scripts: documents built by running bridge commands through a session
//! (SPEC-RND-001 section 7). Until project files arrive (M2.8), scripts are how the CLI,
//! the golden tests and the shared scripts describe a document; the browser's golden run
//! replays the same scene scripts through the editor's session.
//! Behind the `script` feature.
//!
//! A script is a JSON object:
//!
//! ```json
//! {
//!   "description": "what the scene shows",
//!   "view": { "origin": [-28, -28], "zoom": 1 },
//!   "steps": [
//!     { "command": { "type": "NewDocument", "...": "..." }, "bind": ["artboard"] },
//!     { "command": { "type": "InsertNode", "parent": { "node": "@artboard" }, "...": "..." } }
//!   ]
//! }
//! ```
//!
//! Each step's `command` is a bridge `Command` (SPEC-ENG-003). `bind` names the IDs in
//! the result's `created` list, in order; a string `"@name"` anywhere in a later command
//! stands for that ID, and `"@page"` for the document's first page once it exists. `view`
//! is optional: the screen-mode viewport golden tests and the browser use.
//!
//! A step may hold `input` instead of `command`: an input event (SPEC-EDT-003
//! FR-23), with an optional `time` on the host clock, handled as an `input`
//! message; [`gestures`] builds such steps. In an `ImportImage` command, `bytes` may be a base64 string (RFC 4648, with
//! padding); the import runs to completion through an in-memory
//! [`LocalHost`], which [`Scripted::host`] keeps for the decodes rendering asks
//! for. The fonts text needs load through the same host at the end of the script.

use std::collections::HashMap;
use std::fmt;

use crate::host::LocalHost;
use crate::protocol::{Command, InputEvent, SessionConfig};
use crate::render::Viewport;
use crate::session::{SequentialHost, Session};
use serde_json::Value;

/// A document built from a script.
#[derive(Debug)]
pub struct Scripted {
    /// The session holding the document.
    pub session: Session,
    /// The bound IDs, as their bridge strings.
    pub bindings: HashMap<String, String>,
    /// The script's viewport, if it names one.
    pub view: Option<Viewport>,
    /// The host that ran the script's jobs, with the imported assets.
    pub host: LocalHost,
}

/// Why a script failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScriptError {
    /// The script is not valid JSON or not in the format above.
    Format(String),
    /// A command failed; carries the step number and the engine error code.
    Command {
        /// Index of the step.
        step: usize,
        /// The engine's error code.
        code: String,
    },
}

impl ScriptError {
    /// The CLI error code.
    #[must_use]
    pub fn code(&self) -> &str {
        match self {
            Self::Format(_) => "script.invalid",
            Self::Command { code, .. } => code,
        }
    }
}

impl fmt::Display for ScriptError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Format(detail) => write!(formatter, "script.invalid: {detail}"),
            Self::Command { step, code } => write!(formatter, "{code} (step {step})"),
        }
    }
}

impl std::error::Error for ScriptError {}

/// Runs the script in `json` in a new session with sequential IDs.
///
/// # Errors
///
/// [`ScriptError::Format`] for malformed scripts and unknown bindings;
/// [`ScriptError::Command`] when a command fails.
pub fn run(json: &str) -> Result<Scripted, ScriptError> {
    run_with(json, LocalHost::default())
}

/// [`run`], with the jobs and font loads performed by `host`.
///
/// # Errors
///
/// As [`run`].
pub fn run_with(json: &str, mut host: LocalHost) -> Result<Scripted, ScriptError> {
    let script: Value =
        serde_json::from_str(json).map_err(|error| ScriptError::Format(error.to_string()))?;
    let steps = script
        .get("steps")
        .and_then(Value::as_array)
        .ok_or_else(|| ScriptError::Format("`steps` must be an array".to_owned()))?;
    let view = script.get("view").map(parse_view).transpose()?;
    let mut session = Session::new(SessionConfig::default(), Box::new(SequentialHost::new()));
    let mut bindings = HashMap::new();
    for (index, step) in steps.iter().enumerate() {
        if let Some(page) = session
            .document()
            .and_then(|document| document.pages().first())
        {
            bindings.insert("page".to_owned(), page.to_string());
        }
        if let Some(input) = step.get("input") {
            let mut input = input.clone();
            substitute(&mut input, &bindings)?;
            let event: InputEvent = serde_json::from_value(input)
                .map_err(|error| ScriptError::Format(format!("step {index}: {error}")))?;
            session.handle_input_at(event, step.get("time").and_then(Value::as_f64));
            continue;
        }
        let mut command = step
            .get("command")
            .cloned()
            .ok_or_else(|| ScriptError::Format(format!("step {index} has no `command`")))?;
        substitute(&mut command, &bindings)?;
        decode_bytes(&mut command)
            .map_err(|error| ScriptError::Format(format!("step {index}: {error}")))?;
        let command: Command = serde_json::from_value(command)
            .map_err(|error| ScriptError::Format(format!("step {index}: {error}")))?;
        let ticket = u32::try_from(index).unwrap_or(u32::MAX);
        let result = match session.submit(ticket, command) {
            Some(result) => result,
            None => {
                host.run(&mut session);
                session
                    .take_completed()
                    .into_iter()
                    .find_map(|(done, result)| (done == ticket).then_some(result))
                    .ok_or_else(|| ScriptError::Format(format!("step {index} did not finish")))?
            }
        };
        let outcome = result.map_err(|error| ScriptError::Command {
            step: index,
            code: error.code.clone(),
        })?;
        if let Some(names) = step.get("bind") {
            let names = names.as_array().ok_or_else(|| {
                ScriptError::Format(format!("step {index}: `bind` is not an array"))
            })?;
            for (name, id) in names.iter().zip(&outcome.created) {
                let name = name.as_str().ok_or_else(|| {
                    ScriptError::Format(format!("step {index}: a name is not a string"))
                })?;
                bindings.insert(name.to_owned(), id.to_string());
            }
        }
    }
    // The fonts the text wants (SPEC-TYP-001 section 5), from the host's font
    // directory; where it has none, text shows its substitutes.
    host.run(&mut session);
    session.drain_events();
    Ok(Scripted {
        session,
        bindings,
        view,
        host,
    })
}

fn parse_view(view: &Value) -> Result<Viewport, ScriptError> {
    let number = |value: Option<&Value>| value.and_then(Value::as_f64);
    let origin = view.get("origin").and_then(Value::as_array);
    match (
        origin.and_then(|origin| number(origin.first())),
        origin.and_then(|origin| number(origin.get(1))),
        number(view.get("zoom")),
    ) {
        (Some(x), Some(y), Some(zoom)) if zoom > 0.0 => {
            Ok(Viewport::new(crate::core::Point::new(x, y), zoom))
        }
        _ => Err(ScriptError::Format(
            "`view` needs `origin` [x, y] and a positive `zoom`".to_owned(),
        )),
    }
}

/// Replaces a base64 string in `bytes` of an `ImportImage` command by an array
/// of numbers.
fn decode_bytes(command: &mut Value) -> Result<(), String> {
    if command.get("type").and_then(Value::as_str) != Some("ImportImage") {
        return Ok(());
    }
    if let Some(Value::String(text)) = command.get("bytes") {
        let bytes = base64(text)?;
        command["bytes"] = Value::Array(bytes.into_iter().map(Value::from).collect());
    }
    Ok(())
}

/// Decodes standard base64 with padding; whitespace is ignored.
fn base64(text: &str) -> Result<Vec<u8>, String> {
    fn value(c: u8) -> Option<u32> {
        match c {
            b'A'..=b'Z' => Some(u32::from(c - b'A')),
            b'a'..=b'z' => Some(u32::from(c - b'a') + 26),
            b'0'..=b'9' => Some(u32::from(c - b'0') + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    let clean: Vec<u8> = text.bytes().filter(|c| !c.is_ascii_whitespace()).collect();
    if !clean.len().is_multiple_of(4) {
        return Err("base64 length is not a multiple of 4".to_owned());
    }
    let mut out = Vec::with_capacity(clean.len() / 4 * 3);
    for chunk in clean.chunks(4) {
        let padding = chunk.iter().rev().take_while(|&&c| c == b'=').count();
        if padding > 2 {
            return Err("invalid base64 padding".to_owned());
        }
        let mut group = 0u32;
        for &c in &chunk[..4 - padding] {
            group = (group << 6) | value(c).ok_or("invalid base64 character")?;
        }
        for _ in 0..padding {
            group <<= 6;
        }
        let bytes = group.to_be_bytes();
        out.extend_from_slice(&bytes[1..4 - padding]);
    }
    Ok(out)
}

/// Input steps for scripts and tests (SPEC-EDT-003 FR-23): pointer gestures
/// as `{ "input": …, "time": … }` steps of one mouse pointer, 8 ms apart.
pub mod gestures {
    use serde_json::{Value, json};

    use crate::protocol::PointerButton;

    /// Milliseconds between the events of a gesture.
    pub const INTERVAL_MS: f64 = 8.0;

    fn step(event: &Value, time: f64) -> Value {
        json!({ "input": event, "time": time })
    }

    fn mask(button: PointerButton) -> u16 {
        match button {
            PointerButton::Primary => 1,
            PointerButton::Secondary => 2,
            PointerButton::Middle => 4,
            PointerButton::Other => 8,
        }
    }

    /// A press at `from`, `moves` evenly spaced moves to `to`, and a release
    /// there, starting at `time`.
    #[must_use]
    pub fn drag(
        from: [f64; 2],
        to: [f64; 2],
        moves: u32,
        button: PointerButton,
        time: f64,
    ) -> Vec<Value> {
        let held = mask(button);
        let pointer = |kind: &str, position: [f64; 2], buttons: u16| {
            let mut event = json!({
                "type": kind, "pointerId": 1, "position": position,
                "buttons": buttons, "pointerType": "Mouse"
            });
            if kind != "PointerMove" {
                event["button"] = json!(button);
            }
            event
        };
        let mut steps = vec![step(&pointer("PointerDown", from, held), time)];
        let mut now = time;
        for index in 1..=moves {
            let share = f64::from(index) / f64::from(moves.max(1));
            let position = [
                from[0] + (to[0] - from[0]) * share,
                from[1] + (to[1] - from[1]) * share,
            ];
            now += INTERVAL_MS;
            steps.push(step(&pointer("PointerMove", position, held), now));
        }
        steps.push(step(&pointer("PointerUp", to, 0), now + INTERVAL_MS));
        steps
    }

    /// A primary-button press and release at `at`.
    #[must_use]
    pub fn click(at: [f64; 2], time: f64) -> Vec<Value> {
        drag(at, at, 0, PointerButton::Primary, time)
    }

    /// A key press or release.
    #[must_use]
    pub fn key(code: &str, key: &str, down: bool, time: f64) -> Value {
        let kind = if down { "KeyDown" } else { "KeyUp" };
        step(&json!({ "type": kind, "key": key, "code": code }), time)
    }
}

/// Replaces `"@name"` strings by bound IDs.
fn substitute(value: &mut Value, bindings: &HashMap<String, String>) -> Result<(), ScriptError> {
    match value {
        Value::String(text) => {
            if let Some(name) = text.strip_prefix('@') {
                let id = bindings
                    .get(name)
                    .ok_or_else(|| ScriptError::Format(format!("unknown binding `@{name}`")))?;
                id.clone_into(text);
            }
        }
        Value::Array(items) => {
            for item in items {
                substitute(item, bindings)?;
            }
        }
        Value::Object(members) => {
            for member in members.values_mut() {
                substitute(member, bindings)?;
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCRIPT: &str = r#"{
        "view": { "origin": [-10, -10], "zoom": 2 },
        "steps": [
            {
                "command": {
                    "type": "NewDocument", "name": "Test", "pageName": "Page 1",
                    "artboardName": "Artboard", "artboardSize": [100, 100]
                },
                "bind": ["artboard"]
            },
            {
                "command": {
                    "type": "InsertNode",
                    "node": {
                        "name": "Rectangle", "kind": "shape",
                        "geometry": { "type": "rectangle", "corner_radii": [0, 0, 0, 0] },
                        "size": [10, 10]
                    },
                    "parent": { "node": "@artboard" }
                },
                "bind": ["rect"]
            },
            {
                "command": {
                    "type": "InsertNode",
                    "node": { "name": "Artboard", "kind": "artboard", "size": [50, 50], "clip_content": true },
                    "parent": { "page": "@page" }
                }
            }
        ]
    }"#;

    #[test]
    fn runs_commands_and_binds_ids() {
        let scripted = run(SCRIPT).unwrap();
        let document = scripted.session.document().unwrap();
        assert_eq!(document.node_count(), 3);
        assert!(scripted.bindings.contains_key("rect"));
        assert_eq!(
            scripted.view,
            Some(Viewport::new(crate::core::Point::new(-10.0, -10.0), 2.0))
        );
    }

    #[test]
    fn imports_images_given_as_base64() {
        let script = r#"{ "steps": [
            { "command": { "type": "NewDocument", "name": "T", "pageName": "P",
                           "artboardName": "A", "artboardSize": [10, 10] } },
            { "command": { "type": "ImportImage", "name": "red.png", "bytes": "BYTES" },
              "bind": ["image"] }
        ] }"#
        .replace("BYTES", "iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAYAAABytg0kAAAAEUlEQVR4nGP4z8DwH4QZYAwAR8oH+WdZbrcAAAAASUVORK5CYII=");
        let scripted = run(&script).unwrap();
        let document = scripted.session.document().unwrap();
        assert_eq!(document.node_count(), 2);
        assert_eq!(document.assets().len(), 1);
        assert!(scripted.bindings.contains_key("image"));
        let hash = document.assets().next().unwrap().hash();
        assert_eq!(scripted.host.store.contains(hash), Ok(true));
    }

    #[test]
    fn input_steps_drive_the_tools_deterministically() {
        let mut steps = vec![
            serde_json::json!({ "command": {
                "type": "NewDocument", "name": "T", "pageName": "P",
                "artboardName": "A", "artboardSize": [1000, 1000]
            } }),
            serde_json::json!({ "command": {
                "type": "SetCanvasSize", "size": [800, 600],
                "devicePixelRatio": 1, "pixelSize": [800, 600]
            } }),
            serde_json::json!({ "command": { "type": "SetTool", "tool": "chromavel.tool.hand" } }),
        ];
        steps.extend(gestures::drag(
            [100.0, 100.0],
            [160.0, 130.0],
            3,
            crate::protocol::PointerButton::Primary,
            0.0,
        ));
        steps.extend(gestures::click([10.0, 10.0], 100.0));
        let script = serde_json::json!({ "steps": steps }).to_string();
        let origin = |script: &str| {
            let scripted = run(script).unwrap();
            let state = scripted
                .session
                .query(&crate::protocol::Query::GetViewModel {
                    model: crate::protocol::ViewModelKind::Viewport,
                });
            format!("{state:?}")
        };
        let without = serde_json::json!({ "steps": steps[..3] }).to_string();
        assert_ne!(origin(&script), origin(&without), "the drag pans");
        assert_eq!(origin(&script), origin(&script));
        let malformed = r#"{ "steps": [{ "input": { "type": "PointerDown" } }] }"#;
        assert_eq!(run(malformed).unwrap_err().code(), "script.invalid");
    }

    #[test]
    fn base64_decodes_with_padding() {
        assert_eq!(base64("aGVsbG8="), Ok(b"hello".to_vec()));
        assert_eq!(base64("aGk="), Ok(b"hi".to_vec()));
        assert_eq!(base64("YWJj\nZA=="), Ok(b"abcd".to_vec()));
        assert!(base64("abc").is_err());
        assert!(base64("ab!=").is_err());
    }

    #[test]
    fn reports_malformed_scripts_and_failed_commands() {
        assert_eq!(run("[]").unwrap_err().code(), "script.invalid");
        let unknown =
            r#"{ "steps": [{ "command": { "type": "DeleteNodes", "ids": ["@nothing"] } }] }"#;
        assert_eq!(run(unknown).unwrap_err().code(), "script.invalid");
        let failing = r#"{ "steps": [{ "command": { "type": "Undo" } }] }"#;
        assert_eq!(
            run(failing).unwrap_err(),
            ScriptError::Command {
                step: 0,
                code: "session.no_document".to_owned()
            }
        );
    }
}
