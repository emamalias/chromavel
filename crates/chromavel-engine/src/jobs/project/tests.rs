//! SPEC-EDT-009 T-3: the project job functions.

use std::io::Cursor;

use chromavel_core::{Color, Paint, SequentialIds};
use chromavel_io::{FORMAT_VERSION, read_project};

use super::*;
use crate::session::SequentialHost;

const FIXTURE: &[u8] =
    include_bytes!("../../../../../tests/fixtures/format/v1/all-kinds.chromavel");

/// IDs far from those of the fixture and of `SequentialIds`.
struct Far(u128);

impl IdGenerator for Far {
    fn next_id(&mut self) -> u128 {
        self.0 += 1;
        self.0
    }
}

fn far() -> Far {
    Far(1 << 100)
}

fn params() -> NewDocumentParams {
    NewDocumentParams {
        name: "Poster".to_owned(),
        page_name: "Page 1".to_owned(),
        artboard_name: "Artboard".to_owned(),
        artboard_size: [1080.0, 1350.0],
        background: Some(Paint::Solid(Color::WHITE)),
    }
}

fn fixture_json() -> Vec<u8> {
    let project = read_project(Cursor::new(FIXTURE), &chromavel_io::Limits::default())
        .expect("the fixture opens");
    document_to_json(&project.document).expect("encodes")
}

fn decode(bytes: &[u8]) -> Document {
    document_from_json(bytes, FORMAT_VERSION, &Limits::default())
        .expect("valid")
        .0
}

#[test]
fn new_document_gives_the_bytes_of_new_document_and_serialize() {
    let bytes = new_document(&params(), Box::new(SequentialHost::new())).expect("made");
    let mut session = Session::new(SessionConfig::default(), Box::new(SequentialHost::new()));
    let p = params();
    session
        .dispatch(Command::NewDocument {
            name: p.name,
            page_name: p.page_name,
            artboard_name: p.artboard_name,
            artboard_size: p.artboard_size,
            background: p.background,
        })
        .unwrap();
    let QueryResult::Document {
        bytes: expected, ..
    } = session.query(&Query::SerializeDocument).unwrap()
    else {
        panic!("a document");
    };
    assert_eq!(bytes, expected);
}

#[test]
fn the_summary_of_a_new_document() {
    let bytes = new_document(&params(), Box::new(SequentialHost::new())).unwrap();
    let summary = document_summary(&bytes, FORMAT_VERSION).unwrap();
    assert_eq!(summary.name, "Poster");
    assert_eq!(summary.format_version, FORMAT_VERSION);
    assert_eq!(summary.artboard, Some([1080.0, 1350.0]));
    assert!(summary.assets.is_empty());
    assert_eq!(summary.document_id, decode(&bytes).id());
}

#[test]
fn the_summary_of_the_v1_fixture_names_its_assets() {
    let bytes = fixture_json();
    let document = decode(&bytes);
    let summary = document_summary(&bytes, 1).unwrap();
    assert_eq!(summary.document_id, document.id());
    assert_eq!(summary.name, document.name());
    let mut expected: Vec<_> = document
        .assets()
        .map(chromavel_core::AssetRef::hash)
        .collect();
    expected.sort();
    assert!(!expected.is_empty());
    assert_eq!(summary.assets, expected);
    assert!(summary.artboard.is_some());
}

#[test]
fn a_document_without_an_artboard_has_no_artboard_size() {
    let document = Document::new(&mut SequentialIds::new(), "Empty", "Page 1");
    let bytes = document_to_json(&document).unwrap();
    let summary = document_summary(&bytes, FORMAT_VERSION).unwrap();
    assert_eq!(summary.artboard, None);
    assert!(summary.assets.is_empty());
}

fn rename(name: &str) -> RewriteParams {
    RewriteParams {
        name: Some(name.to_owned()),
        new_id: false,
    }
}

#[test]
fn rewrite_sets_the_name_the_id_both_or_neither() {
    let bytes = fixture_json();
    let original = decode(&bytes);
    let mut ids = far();

    let same = rewrite_document(&bytes, 1, &RewriteParams::default(), &mut ids).unwrap();
    assert_eq!(decode(&same), original, "neither");

    let renamed = decode(&rewrite_document(&bytes, 1, &rename("  Renamed "), &mut ids).unwrap());
    assert_eq!(renamed.name(), "Renamed");
    assert_eq!(renamed.id(), original.id());

    let new_id = RewriteParams {
        name: None,
        new_id: true,
    };
    let copied = decode(&rewrite_document(&bytes, 1, &new_id, &mut ids).unwrap());
    assert_ne!(copied.id(), original.id());
    assert_eq!(copied.name(), original.name());
    assert_eq!(copied.with_id(original.id()), original, "only the ID");

    let both = RewriteParams {
        name: Some("Copy".to_owned()),
        new_id: true,
    };
    let both = decode(&rewrite_document(&bytes, 1, &both, &mut ids).unwrap());
    assert_eq!(both.name(), "Copy");
    assert_ne!(both.id(), original.id());
}

#[test]
fn rewrite_keeps_unknown_data() {
    let bytes = fixture_json();
    let mut value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    value["x_future"] = serde_json::json!({ "kept": [1, 2, 3] });
    let bytes = serde_json::to_vec(&value).unwrap();
    let rewritten = rewrite_document(&bytes, 1, &rename("Renamed"), &mut far()).unwrap();
    let rewritten: serde_json::Value = serde_json::from_slice(&rewritten).unwrap();
    assert_eq!(rewritten["x_future"], value["x_future"]);
}

#[test]
fn invalid_names_and_bytes_are_refused() {
    let bytes = fixture_json();
    for name in ["", "   ", &"x".repeat(201)] {
        let error = rewrite_document(&bytes, 1, &rename(name), &mut far()).unwrap_err();
        assert_eq!(error.code, codes::INVALID_DOCUMENT_NAME);
    }
    let error = document_summary(b"{ not json", 1).unwrap_err();
    assert!(error.code.starts_with("format."), "{}", error.code);
    let error = document_summary(&bytes, FORMAT_VERSION + 1).unwrap_err();
    assert_eq!(error.code, "format.too_new");
    let error = rewrite_document(b"[]", 1, &RewriteParams::default(), &mut far()).unwrap_err();
    assert!(error.code.starts_with("format."), "{}", error.code);
}
