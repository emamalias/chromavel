//! Command scripts: documents built by running bridge commands through a session
//! (SPEC-RND-001 section 7). Until project files arrive (M2.8), scripts are how the CLI
//! and the golden tests describe a document.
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

use std::collections::HashMap;
use std::fmt;

use chromavel_engine::protocol::{Command, SessionConfig};
use chromavel_engine::render::Viewport;
use chromavel_engine::session::{SequentialHost, Session};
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
        let mut command = step
            .get("command")
            .cloned()
            .ok_or_else(|| ScriptError::Format(format!("step {index} has no `command`")))?;
        substitute(&mut command, &bindings)?;
        let command: Command = serde_json::from_value(command)
            .map_err(|error| ScriptError::Format(format!("step {index}: {error}")))?;
        let outcome = session
            .dispatch(command)
            .map_err(|error| ScriptError::Command {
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
    session.drain_events();
    Ok(Scripted {
        session,
        bindings,
        view,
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
        (Some(x), Some(y), Some(zoom)) if zoom > 0.0 => Ok(Viewport::new(
            chromavel_engine::core::Point::new(x, y),
            zoom,
        )),
        _ => Err(ScriptError::Format(
            "`view` needs `origin` [x, y] and a positive `zoom`".to_owned(),
        )),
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
            Some(Viewport::new(
                chromavel_engine::core::Point::new(-10.0, -10.0),
                2.0
            ))
        );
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
