//! SPEC-ENG-004 T-4 and T-6 for `document.json`, and its limits.

use chromavel_core::{Document, Limits as DocumentLimits, document_from_value};
use serde_json::{Value, json};

use super::*;
use crate::migrate::{Migration, MigrationError};

fn id(raw: u128) -> String {
    format!("{raw:032x}")
}

fn version_1() -> Value {
    json!({
        "id": id(1), "name": "Doc", "color_space": "srgb",
        "pages": [{ "id": id(2), "name": "Page 1", "children": [
            { "id": id(3), "kind": "artboard", "name": "Board", "size": [100.0, 50.0],
              "clip_content": true, "children": [
                { "id": id(4), "kind": "shape", "name": "Dot", "size": [10.0, 10.0],
                  "geometry": { "type": "ellipse" } }
            ] }
        ] }]
    })
}

fn doc(value: Value) -> Document {
    document_from_value(value, &DocumentLimits::default())
        .expect("valid")
        .document
}

/// A synthetic version 0: nodes were tagged `type`, children were `layers`
/// and the document's name was `title`.
fn version_0() -> Value {
    json!({
        "id": id(1), "title": "Doc", "color_space": "srgb",
        "pages": [{ "id": id(2), "name": "Page 1", "layers": [
            { "id": id(3), "type": "artboard", "name": "Board", "size": [100.0, 50.0],
              "clip_content": true, "layers": [
                { "id": id(4), "type": "shape", "name": "Dot", "size": [10.0, 10.0],
                  "geometry": { "type": "ellipse" } }
            ] }
        ] }]
    })
}

#[derive(Debug)]
struct ZeroToOne;

impl ZeroToOne {
    fn rename(container: &mut serde_json::Map<String, Value>) {
        if let Some(layers) = container.remove("layers") {
            container.insert("children".into(), layers);
        }
        if let Some(Value::Array(children)) = container.get_mut("children") {
            for node in children.iter_mut().filter_map(Value::as_object_mut) {
                if let Some(kind) = node.remove("type") {
                    node.insert("kind".into(), kind);
                }
                Self::rename(node);
            }
        }
    }
}

impl Migration for ZeroToOne {
    fn migrate(&self, document: &mut Value) -> Result<(), MigrationError> {
        let Value::Object(root) = document else {
            return Err(MigrationError("not an object".into()));
        };
        let title = root
            .remove("title")
            .ok_or_else(|| MigrationError("no title".into()))?;
        root.insert("name".into(), title);
        if let Some(Value::Array(pages)) = root.get_mut("pages") {
            for page in pages.iter_mut().filter_map(Value::as_object_mut) {
                Self::rename(page);
            }
        }
        Ok(())
    }
}

#[derive(Debug)]
struct Failing;

impl Migration for Failing {
    fn migrate(&self, _: &mut Value) -> Result<(), MigrationError> {
        Err(MigrationError("cannot convert".into()))
    }
}

fn bytes(value: &Value) -> Vec<u8> {
    serde_json::to_vec(value).expect("bytes")
}

// T-4: a synthetic version 0 migrates to version 1 before it is read.
#[test]
fn t4_version_0_migrates_to_version_1() {
    let migrations = Migrations::builtin().with(0, Box::new(ZeroToOne));
    let (document, report) =
        document_from_json_with(&bytes(&version_0()), 0, &Limits::default(), &migrations)
            .expect("migrates and loads");
    assert_eq!(document, doc(version_1()));
    assert_eq!((report.source_version, report.migrations), (0, vec![0]));
    // Without a migration from version 0, or when it fails, the load fails.
    let error =
        document_from_json(&bytes(&version_0()), 0, &Limits::default()).expect_err("no migration");
    assert_eq!(error.code(), "format.migration_failed");
    let failing = Migrations::builtin().with(0, Box::new(Failing));
    match document_from_json_with(&bytes(&version_0()), 0, &Limits::default(), &failing) {
        Err(FormatError::MigrationFailed { version, message }) => {
            assert_eq!((version, message.as_str()), (0, "cannot convert"));
        }
        other => panic!("expected a migration failure, got {other:?}"),
    }
}

// T-6 for `document.json`: a newer version is refused with both versions.
#[test]
fn t6_newer_version_is_refused() {
    match document_from_json(&bytes(&version_1()), 2, &Limits::default()) {
        Err(
            error @ FormatError::TooNew {
                file: 2,
                supported: 1,
            },
        ) => {
            assert_eq!(error.code(), "format.too_new");
            assert!(error.to_string().contains("version 2"), "{error}");
        }
        other => panic!("expected too new, got {other:?}"),
    }
}

#[test]
fn current_version_loads_with_a_clean_report() {
    let (document, report) =
        document_from_json(&bytes(&version_1()), 1, &Limits::default()).expect("loads");
    assert_eq!(document, doc(version_1()));
    assert!(report.is_clean(), "{report:?}");
}

#[test]
fn written_json_is_sorted_indented_and_reads_back() {
    let document = doc(version_1());
    let written = document_to_json(&document).expect("writes");
    let text = String::from_utf8(written.clone()).expect("UTF-8");
    assert!(
        text.starts_with("{\n  \"color_space\": \"srgb\",\n  \"id\": \""),
        "{text}"
    );
    assert_eq!(document_to_json(&document).expect("writes"), written);
    let (back, _) = document_from_json(&written, 1, &Limits::default()).expect("reads");
    assert_eq!(back, document);
}

// T-7 for `document.json`: size and nesting limits; JSON errors are corrupt.
#[test]
fn t7_size_and_depth_limits_and_invalid_json() {
    let limits = Limits {
        max_document_bytes: 64,
        ..Limits::default()
    };
    match document_from_json(&bytes(&version_1()), 1, &limits) {
        Err(FormatError::LimitExceeded {
            limit: "max_document_bytes",
            max: 64,
        }) => {}
        other => panic!("expected the size limit, got {other:?}"),
    }
    let deep = format!("{}{}", "[".repeat(10_000), "]".repeat(10_000));
    match document_from_json(deep.as_bytes(), 1, &Limits::default()) {
        Err(FormatError::LimitExceeded {
            limit: "max_json_depth",
            max: 192,
        }) => {}
        other => panic!("expected the depth limit, got {other:?}"),
    }
    // Within the limit, deeper than `serde_json`'s own 128: parsed, then
    // refused as a document, not as JSON.
    let nested = format!(
        r#"{{"id":"{}","name":"D","pages":[],"extensions":{{"x":{}0{}}}}}"#,
        id(1),
        "[".repeat(150),
        "]".repeat(150)
    );
    let error = document_from_json(nested.as_bytes(), 1, &Limits::default()).expect_err("no pages");
    assert_eq!(error.code(), "format.invalid_document");
    for text in ["", "{", "{\"id\": 1} trailing", "nul"] {
        let error =
            document_from_json(text.as_bytes(), 1, &Limits::default()).expect_err("not JSON");
        assert_eq!(error.code(), "format.corrupt", "{text:?}");
    }
}

#[test]
fn depth_ignores_brackets_in_strings() {
    assert_eq!(depth(br#"{"a": "[[[{{{\"]]"}"#), 1);
    assert_eq!(depth(br#"[[1], {"b": [2]}]"#), 3);
    assert_eq!(depth(b"no brackets"), 0);
}
