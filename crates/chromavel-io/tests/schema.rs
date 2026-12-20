//! The JSON Schema of `document.json`, version 1 (SPEC-ENG-004 section 6),
//! generated from the core types and committed next to the specification.
//! `CHROMAVEL_SCHEMA_UPDATE=1` (`just gen-schema`) rewrites the committed file;
//! otherwise the test fails when it is stale. Documents written by this build
//! validate against it.

#![allow(clippy::expect_used, reason = "test helpers: a failure fails the test")]

mod common;

use std::path::{Path, PathBuf};

use chromavel_core::{
    ArtboardData, AssetRef, BlendMode, DocumentId, GroupData, GuideAxis, GuideId, ImageData,
    NodeId, PageId, ShapeData, TextData,
};
use chromavel_io::document_to_json;
use schemars::generate::SchemaSettings;
use serde_json::{Map, Value, json};

fn committed() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/specifications/engine/project-file-format.schema.json")
}

/// A `$ref` to a definition.
fn reference(name: &str) -> Value {
    json!({ "$ref": format!("#/$defs/{name}") })
}

/// The schema: the core types' own schemas, with nodes and pages nested as
/// `document.json` writes them.
fn generate() -> Value {
    let mut generator = SchemaSettings::draft2020_12().into_generator();
    let kinds = [
        ("artboard", generator.subschema_for::<ArtboardData>()),
        ("group", generator.subschema_for::<GroupData>()),
        ("shape", generator.subschema_for::<ShapeData>()),
        ("image", generator.subschema_for::<ImageData>()),
        ("text", generator.subschema_for::<TextData>()),
    ];
    for schema in [
        generator.subschema_for::<DocumentId>(),
        generator.subschema_for::<PageId>(),
        generator.subschema_for::<NodeId>(),
        generator.subschema_for::<BlendMode>(),
        generator.subschema_for::<AssetRef>(),
        generator.subschema_for::<GuideId>(),
        generator.subschema_for::<GuideAxis>(),
    ] {
        assert!(
            schema.get("$ref").is_some(),
            "named types become definitions"
        );
    }
    let mut defs: Map<String, Value> = generator.take_definitions(true);

    // In `document.json`, children are nodes, not IDs.
    let nodes = json!({ "type": "array", "items": reference("Node") });
    for name in ["ArtboardData", "GroupData"] {
        defs[name]["properties"]["children"] = nodes.clone();
    }
    // Assets are keyed by their hash, which entries do not repeat.
    let entry = defs.get_mut("AssetRef").expect("AssetRef");
    entry["properties"]
        .as_object_mut()
        .expect("properties")
        .remove("hash");
    entry["required"]
        .as_array_mut()
        .expect("required")
        .retain(|name| name != "hash");
    let entry = defs.remove("AssetRef").expect("AssetRef");
    defs.insert("AssetEntry".into(), entry);

    defs.insert(
        "Extensions".into(),
        json!({
            "description": "Data of extensions, by namespace; preserved unchanged.",
            "type": "object"
        }),
    );
    defs.insert(
        "Transform".into(),
        json!({
            "description": "Affine transform [a, b, c, d, e, f], column-major; omitted when identity.",
            "type": "array", "items": { "type": "number" }, "minItems": 6, "maxItems": 6
        }),
    );
    // Each known kind adds its data; an unknown kind is preserved as written.
    let conditions: Vec<Value> = kinds
        .iter()
        .map(|(kind, data)| {
            json!({
                "if": { "properties": { "kind": { "const": kind } } },
                "then": data
            })
        })
        .collect();
    defs.insert(
        "Node".into(),
        json!({
            "description": "A node: its common members, then those of its kind. Members this version does not know are preserved, as are nodes of unknown kinds.",
            "type": "object",
            "required": ["id", "name", "kind"],
            "properties": {
                "id": reference("NodeId"),
                "name": { "type": "string" },
                "kind": { "type": "string" },
                "transform": reference("Transform"),
                "opacity": { "type": "number" },
                "blend_mode": reference("BlendMode"),
                "visible": { "type": "boolean" },
                "locked": { "type": "boolean" },
                "extensions": reference("Extensions")
            },
            "allOf": conditions
        }),
    );
    defs.insert(
        "Page".into(),
        json!({
            "description": "A page with its top-level nodes in back-to-front order. Unknown members are preserved.",
            "type": "object",
            "required": ["id", "name"],
            "properties": {
                "id": reference("PageId"),
                "name": { "type": "string" },
                "children": nodes,
                "guides": {
                    "type": "array",
                    "items": reference("Guide"),
                    "maxItems": chromavel_core::MAX_GUIDES_PER_PAGE
                },
                "extensions": reference("Extensions")
            }
        }),
    );
    defs.insert(
        "Guide".into(),
        json!({
            "description": "A guide of a page (SPEC-EDT-011): a horizontal guide is the line y = position, a vertical one x = position, in page units. IDs are unique on the page. Unknown members are preserved.",
            "type": "object",
            "required": ["id", "axis", "position"],
            "properties": {
                "id": reference("GuideId"),
                "axis": reference("GuideAxis"),
                "position": { "type": "number", "minimum": -1e9, "maximum": 1e9 }
            }
        }),
    );
    let mut schema = json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "title": "Chromavel document.json, format version 1",
        "description": "Generated from the Rust types by crates/chromavel-io/tests/schema.rs (SPEC-ENG-004); do not edit. Members this version does not know are preserved on the document, pages, nodes and guides; nested values are closed.",
        "type": "object",
        "required": ["id", "name", "color_space", "pages"],
        "properties": {
            "id": reference("DocumentId"),
            "name": { "type": "string" },
            "color_space": { "const": "srgb" },
            "dpi": { "type": "number", "exclusiveMinimum": 0 },
            "assets": {
                "type": "object",
                "propertyNames": { "pattern": "^[0-9a-f]{64}$" },
                "additionalProperties": reference("AssetEntry")
            },
            "pages": { "type": "array", "items": reference("Page") },
            "extensions": reference("Extensions")
        },
        "$defs": defs
    });
    schema.sort_all_objects();
    schema
}

fn text(schema: &Value) -> String {
    let mut text = serde_json::to_string_pretty(schema).expect("serializes");
    text.push('\n');
    text
}

#[test]
fn the_committed_schema_is_current() {
    let generated = text(&generate());
    let path = committed();
    if std::env::var_os("CHROMAVEL_SCHEMA_UPDATE").is_some() {
        std::fs::write(&path, &generated).expect("writes the schema");
    }
    let current = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        current == generated,
        "{} is stale; run `just gen-schema`",
        path.display()
    );
}

fn validator() -> jsonschema::Validator {
    jsonschema::validator_for(&generate()).expect("a valid schema")
}

fn errors(validator: &jsonschema::Validator, value: &Value) -> Vec<String> {
    validator
        .iter_errors(value)
        .map(|error| format!("{} at {}", error, error.instance_path()))
        .collect()
}

#[test]
fn written_documents_validate() {
    let validator = validator();
    let written: Value =
        serde_json::from_slice(&document_to_json(&common::reference_document()).expect("writes"))
            .expect("JSON");
    assert_eq!(errors(&validator, &written), Vec::<String>::new());
}

#[test]
fn unknown_members_and_kinds_validate_but_nested_values_are_closed() {
    let validator = validator();
    let mut value = common::reference_value();
    value["future"] = json!(1);
    let artboard = &mut value["pages"][0]["children"][0];
    artboard["grid"] = json!({ "size": 8 });
    artboard["children"]
        .as_array_mut()
        .expect("children")
        .push(json!({ "id": common::id(9), "kind": "hyperpath", "name": "Mystery", "sides": 7 }));
    assert_eq!(errors(&validator, &value), Vec::<String>::new());

    let mut closed = common::reference_value();
    closed["pages"][0]["children"][0]["background"]["gradient"] = json!(true);
    assert!(!errors(&validator, &closed).is_empty());
    let mut wrong = common::reference_value();
    wrong["pages"][0]["children"][0]["children"][0]["size"] = json!("big");
    assert!(!errors(&validator, &wrong).is_empty());
}
