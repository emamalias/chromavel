//! SPEC-ENG-004 T-10 (TR-5): the loader never panics on mutated archives,
//! mutated `document.json` bytes, or valid JSON with values swapped for
//! others. Cases: `CHROMAVEL_PROPTEST_CASES`, default 256; `just test-rust`
//! runs 20,000 in release.

#![allow(clippy::expect_used, reason = "test helpers: a failure fails the test")]

mod common;

use std::io::Cursor;

use chromavel_core::{AssetHash, Document, Limits as DocumentLimits, document_from_value};
use chromavel_io::{
    FORMAT_VERSION, Limits, Manifest, document_from_json, document_to_json, read_project,
    write_project,
};
use proptest::prelude::*;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const ASSET: &[u8] = b"\x89PNG\r\n\x1a\nbytes standing in for an image";

fn sha256(bytes: &[u8]) -> AssetHash {
    AssetHash::from_bytes(Sha256::digest(bytes).into())
}

/// A small document with one image whose bytes the archive holds.
fn small() -> Document {
    let hash = sha256(ASSET).to_string();
    let value = json!({
        "id": common::id(1), "name": "Small", "color_space": "srgb",
        "assets": { hash.clone(): { "media_type": "image/png", "byte_length": ASSET.len() } },
        "pages": [{ "id": common::id(2), "name": "Page 1", "children": [
            { "id": common::id(3), "kind": "image", "name": "Image", "asset": hash, "size": [4.0, 3.0],
              "adjustments": [
                { "id": "chromavel.test.invert", "params": { "amount": 0.5 } },
                { "id": "org.example.future", "enabled": false, "params": { "x": [1, null] } }
              ] }
        ] }]
    });
    document_from_value(value, &DocumentLimits::default())
        .expect("valid")
        .document
}

fn archive(doc: &Document) -> Vec<u8> {
    let mut source = |hash| Ok((hash == sha256(ASSET)).then(|| ASSET.to_vec()));
    write_project(
        doc,
        &Manifest::new(doc, "2026-12-16T00:00:00Z", "2026-12-16T00:00:00Z"),
        &mut source,
        Some(b"thumbnail"),
        Cursor::new(Vec::new()),
    )
    .expect("writes")
    .0
    .into_inner()
}

struct Corpus {
    archives: Vec<Vec<u8>>,
    documents: Vec<Vec<u8>>,
}

fn corpus() -> &'static Corpus {
    static CORPUS: std::sync::OnceLock<Corpus> = std::sync::OnceLock::new();
    CORPUS.get_or_init(|| {
        let documents = [small(), common::reference_document()];
        Corpus {
            archives: documents.iter().map(archive).collect(),
            documents: documents
                .iter()
                .map(|doc| document_to_json(doc).expect("writes"))
                .collect(),
        }
    })
}

#[derive(Clone, Debug)]
enum Mutation {
    Flip { at: usize, bits: u8 },
    Set { at: usize, value: u8 },
    Truncate { at: usize },
    Splice { at: usize, bytes: Vec<u8> },
}

fn mutation() -> impl Strategy<Value = Mutation> {
    prop_oneof![
        (any::<usize>(), 1..=255u8).prop_map(|(at, bits)| Mutation::Flip { at, bits }),
        (
            any::<usize>(),
            prop_oneof![Just(0u8), Just(0xFF), Just(b'"'), Just(b'['), any::<u8>()]
        )
            .prop_map(|(at, value)| Mutation::Set { at, value }),
        any::<usize>().prop_map(|at| Mutation::Truncate { at }),
        (
            any::<usize>(),
            proptest::collection::vec(any::<u8>(), 1..16)
        )
            .prop_map(|(at, bytes)| Mutation::Splice { at, bytes }),
    ]
}

fn apply(bytes: &mut Vec<u8>, mutation: &Mutation) {
    if bytes.is_empty() {
        return;
    }
    match mutation {
        Mutation::Flip { at, bits } => {
            let i = at % bytes.len();
            bytes[i] ^= bits;
        }
        Mutation::Set { at, value } => {
            let i = at % bytes.len();
            bytes[i] = *value;
        }
        Mutation::Truncate { at } => bytes.truncate(at % bytes.len()),
        Mutation::Splice { at, bytes: insert } => {
            let i = at % bytes.len();
            bytes.splice(i..i, insert.iter().copied());
        }
    }
}

/// JSON values that stress the reader: wrong types, extremes, deep nesting.
fn replacement() -> impl Strategy<Value = Value> {
    let leaf = prop_oneof![
        Just(Value::Null),
        any::<bool>().prop_map(Value::Bool),
        any::<i64>().prop_map(Value::from),
        prop_oneof![
            Just(0.0),
            Just(-1.0),
            Just(1e308),
            Just(-1e308),
            Just(5e-324),
            any::<f64>().prop_filter("finite", |x| x.is_finite())
        ]
        .prop_map(Value::from),
        Just(json!(u64::MAX)),
        "[a-z_]{0,12}".prop_map(Value::String),
        Just(json!(common::id(1))),
        Just(json!("artboard")),
        Just(json!("text")),
    ];
    leaf.prop_recursive(4, 32, 4, |inner| {
        prop_oneof![
            proptest::collection::vec(inner.clone(), 0..4).prop_map(Value::Array),
            proptest::collection::btree_map("[a-z_]{1,8}", inner, 0..4)
                .prop_map(|map| Value::Object(map.into_iter().collect())),
        ]
    })
}

/// The values of `value` in depth-first order, as JSON pointers.
fn pointers(value: &Value, at: String, out: &mut Vec<String>) {
    match value {
        Value::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                pointers(item, format!("{at}/{index}"), out);
            }
        }
        Value::Object(map) => {
            for (key, item) in map {
                pointers(item, format!("{at}/{key}"), out);
            }
        }
        _ => {}
    }
    out.push(at);
}

fn cases() -> u32 {
    std::env::var("CHROMAVEL_PROPTEST_CASES")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(256)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(cases()))]

    #[test]
    fn t10_mutated_archives_never_panic(
        index in 0..2usize,
        mutations in proptest::collection::vec(mutation(), 1..6),
    ) {
        let mut bytes = corpus().archives[index].clone();
        for mutation in &mutations {
            apply(&mut bytes, mutation);
        }
        if let Ok(mut project) = read_project(Cursor::new(&bytes[..]), &Limits::default()) {
            let hashes: Vec<_> = project.available_assets().collect();
            for hash in hashes {
                let _ = project.asset(hash);
            }
            let _ = project.thumbnail();
        }
    }

    #[test]
    fn t10_mutated_document_bytes_never_panic(
        index in 0..2usize,
        mutations in proptest::collection::vec(mutation(), 1..6),
        version in prop_oneof![Just(FORMAT_VERSION), Just(0u32), Just(FORMAT_VERSION + 1)],
    ) {
        let mut bytes = corpus().documents[index].clone();
        for mutation in &mutations {
            apply(&mut bytes, mutation);
        }
        let _ = document_from_json(&bytes, version, &Limits::default());
    }

    #[test]
    fn t10_documents_with_swapped_values_never_panic(
        index in 0..2usize,
        swaps in proptest::collection::vec((any::<prop::sample::Index>(), replacement()), 1..4),
    ) {
        let mut value: Value =
            serde_json::from_slice(&corpus().documents[index]).expect("JSON");
        for (at, replacement) in swaps {
            let mut all = Vec::new();
            pointers(&value, String::new(), &mut all);
            let pointer = at.get(&all).clone();
            match value.pointer_mut(&pointer) {
                Some(target) => *target = replacement,
                None => value = replacement,
            }
        }
        let bytes = serde_json::to_vec(&value).expect("serializes");
        let _ = document_from_json(&bytes, FORMAT_VERSION, &Limits::default());
    }
}
