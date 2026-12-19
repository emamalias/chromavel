//! SPEC-EDT-008 T-1: the clipboard fragment's envelope.

use chromavel_core::{Limits as DocumentLimits, document_from_value};
use serde_json::{Value, json};

use super::*;
use crate::migrate::{Migration, MigrationError};

fn id(raw: u128) -> String {
    format!("{raw:032x}")
}

const HASH: &str = "3f2a6c0e5d4b3a29181706f5e4d3c2b1a09f8e7d6c5b4a3928170615f4e3d2c1";

/// A document of one page holding a node of every kind, extensions, an
/// unknown kind, unknown members and an asset entry.
fn document() -> Value {
    json!({
        "id": id(1), "name": "Doc", "color_space": "srgb",
        "assets": { HASH: { "media_type": "image/png", "byte_length": 120, "name": "a.png",
            "image": { "width": 16, "height": 16, "has_alpha": true, "has_color_profile": false,
                       "orientation": 1 } } },
        "pages": [{ "id": id(2), "name": "Page 1", "children": [
            { "id": id(3), "kind": "artboard", "name": "Board", "size": [100.0, 50.0],
              "clip_content": true, "children": [
                { "id": id(4), "kind": "shape", "name": "Dot", "size": [10.0, 10.0],
                  "geometry": { "type": "ellipse" }, "future_member": [1, 2] }
              ] },
            { "id": id(5), "kind": "group", "name": "Group", "transform": [0.0, 1.0, -1.0, 0.0, 30.0, 40.0],
              "extensions": { "org.example": { "x": 1 } },
              "children": [
                { "id": id(6), "kind": "image", "name": "Pic", "size": [12.0, 8.0], "asset": HASH }
              ] },
            { "id": id(7), "kind": "text", "name": "Hello", "content": "Hi", "align": "start",
              "box": { "mode": "auto_width" },
              "style": { "family": "Inter", "fill": { "color": [0.0, 0.0, 0.0, 1.0], "type": "solid" },
                         "italic": false, "size": 12.0, "weight": 400 } },
            { "id": id(8), "kind": "sparkle", "name": "Future", "glow": 3 }
        ] }]
    })
}

fn fragment() -> Fragment {
    Fragment {
        id: 0x5f0c,
        source: FragmentSource {
            document: DocumentId::from_raw(9),
            page: PageId::from_raw(2),
            parents: vec![None, Some(NodeId::from_raw(11)), None, None],
        },
        document: document_from_value(document(), &DocumentLimits::default())
            .expect("valid")
            .document,
    }
}

fn envelope(document: Value) -> Value {
    let mut value = json!({
        "chromavel_clipboard": 1,
        "id": id(0x5f0c),
        "format_version": 1,
        "source": { "document": id(9), "page": id(2), "parents": [null, id(11), null, null] },
    });
    value["document"] = document;
    value
}

fn bytes(value: &Value) -> Vec<u8> {
    serde_json::to_vec(value).expect("bytes")
}

fn read(value: &Value) -> Result<Fragment, FragmentError> {
    fragment_from_json(&bytes(value), &Limits::default())
}

fn unreadable(value: &Value) {
    match read(value) {
        Err(error @ FragmentError::Unreadable(_)) => {
            assert_eq!(error.code(), "clipboard.unreadable");
        }
        other => panic!("expected unreadable, got {other:?}"),
    }
}

#[test]
fn t1_round_trip_is_identical() {
    let fragment = fragment();
    let written = fragment_to_json(&fragment).expect("writes");
    let read = fragment_from_json(&written, &Limits::default()).expect("reads");
    assert_eq!(read, fragment);
    assert_eq!(read.roots().len(), 4);
    // The same bytes again: keys in a stable order.
    assert_eq!(fragment_to_json(&read).expect("writes"), written);
    let text = String::from_utf8(written).expect("utf-8");
    let keys = [
        "\"chromavel_clipboard\"",
        "\"document\"",
        "\"format_version\"",
        "\"id\":\"0000",
        "\"source\"",
    ];
    let positions: Vec<usize> = keys
        .iter()
        .map(|key| text.find(key).expect("key"))
        .collect();
    assert!(positions[0] < positions[1], "{text}");
    assert!(text.rfind("\"source\"") > text.rfind("\"format_version\""));
    // Unknown kinds and unknown members are kept.
    assert!(text.contains("\"sparkle\"") && text.contains("future_member"));
}

#[test]
fn t1_newer_versions_are_refused_with_both() {
    let mut value = envelope(document());
    value["chromavel_clipboard"] = json!(2);
    let error = read(&value).expect_err("too new");
    assert_eq!(
        error,
        FragmentError::TooNew {
            envelope: 2,
            format: 1
        }
    );
    assert_eq!(error.code(), "clipboard.too_new");
    let mut value = envelope(document());
    value["format_version"] = json!(2);
    assert_eq!(
        read(&value).expect_err("too new"),
        FragmentError::TooNew {
            envelope: 1,
            format: 2
        }
    );
}

#[test]
fn t1_unknown_envelope_members_are_ignored() {
    let mut value = envelope(document());
    value["thumbnail"] = json!({ "later": true });
    assert_eq!(read(&value).expect("reads"), fragment());
}

#[test]
fn t1_over_the_limit_is_refused_before_parsing() {
    // Not JSON at all: refused for its size, not for its content.
    let large = vec![b'x'; CLIPBOARD_MAX_BYTES + 1];
    let error = fragment_from_json(&large, &Limits::default()).expect_err("too large");
    assert_eq!(
        error,
        FragmentError::TooLarge {
            bytes: CLIPBOARD_MAX_BYTES + 1
        }
    );
    assert_eq!(error.code(), "clipboard.too_large");
}

#[test]
fn t1_malformed_envelopes_are_unreadable() {
    unreadable(&json!([1, 2]));
    unreadable(&json!("text"));
    for key in [
        "chromavel_clipboard",
        "id",
        "format_version",
        "source",
        "document",
    ] {
        let mut value = envelope(document());
        value.as_object_mut().expect("object").remove(key);
        unreadable(&value);
    }
    let mut value = envelope(document());
    value["chromavel_clipboard"] = json!("one");
    unreadable(&value);
    let mut value = envelope(document());
    value["id"] = json!(12);
    unreadable(&value);
    let mut value = envelope(document());
    value["source"]["page"] = json!("not an id");
    unreadable(&value);
    let mut value = envelope(document());
    value["source"]["parents"] = json!([null, id(11)]);
    unreadable(&value);
    let mut value = envelope(document());
    value["source"]["parents"] = json!([null, 3, null, null]);
    unreadable(&value);
    // A document that fails validation: a duplicated node ID.
    let mut broken = document();
    broken["pages"][0]["children"][2]["id"] = json!(id(4));
    unreadable(&envelope(broken));
    // Two pages.
    let mut two = document();
    two["pages"]
        .as_array_mut()
        .expect("pages")
        .push(json!({ "id": id(20), "name": "Page 2" }));
    unreadable(&envelope(two));
    // Cut short, and not UTF-8.
    let written = fragment_to_json(&fragment()).expect("writes");
    assert!(matches!(
        fragment_from_json(&written[..written.len() / 2], &Limits::default()),
        Err(FragmentError::Unreadable(_))
    ));
    assert!(matches!(
        fragment_from_json(b"\xff\xfe", &Limits::default()),
        Err(FragmentError::Unreadable(_))
    ));
}

/// A synthetic version 0, as SPEC-ENG-004's tests define one: the
/// document's name was `title`.
#[derive(Debug)]
struct ZeroToOne;

impl Migration for ZeroToOne {
    fn migrate(&self, document: &mut Value) -> Result<(), MigrationError> {
        let root = document
            .as_object_mut()
            .ok_or_else(|| MigrationError("not an object".into()))?;
        let title = root
            .remove("title")
            .ok_or_else(|| MigrationError("no title".into()))?;
        root.insert("name".into(), title);
        Ok(())
    }
}

#[test]
fn t1_an_older_format_is_migrated() {
    let mut old = document();
    let name = old
        .as_object_mut()
        .expect("object")
        .remove("name")
        .expect("name");
    old["title"] = name;
    let mut value = envelope(old);
    value["format_version"] = json!(0);
    let migrations = Migrations::builtin().with(0, Box::new(ZeroToOne));
    let read =
        fragment_from_json_with(&bytes(&value), &Limits::default(), &migrations).expect("migrates");
    assert_eq!(read, fragment());
    // Without the migration it cannot be read.
    unreadable(&value);
}
