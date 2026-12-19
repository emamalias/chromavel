//! SPEC-EDT-009 T-3, T-4 through real JavaScript values: the job worker's project
//! functions make, summarize and rewrite documents, and a file packed one asset at
//! a time reads back with its assets. Runs in Node (`just test-wasm`).

#![cfg(target_arch = "wasm32")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test code: clippy.toml exempts #[test] functions but does not recognize #[wasm_bindgen_test]"
)]

use chromavel_wasm::{
    ProjectArchive, ProjectPacker, document_summary, format_version, import_job, new_document,
    rewrite_document,
};
use js_sys::{JSON, Reflect, Uint8Array};
use wasm_bindgen::JsValue;
use wasm_bindgen_test::wasm_bindgen_test;

/// A 2 × 2 opaque red PNG.
const PNG: [u8; 74] = [
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 2, 0, 0, 0, 2, 8, 6, 0,
    0, 0, 114, 182, 13, 36, 0, 0, 0, 17, 73, 68, 65, 84, 120, 156, 99, 248, 207, 192, 240, 31, 132,
    25, 96, 12, 0, 71, 202, 7, 249, 103, 89, 110, 183, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96,
    130,
];

fn parse(json: &str) -> JsValue {
    JSON::parse(json).unwrap()
}

fn get(value: &JsValue, key: &str) -> JsValue {
    Reflect::get(value, &JsValue::from_str(key)).unwrap()
}

fn code(error: &JsValue) -> String {
    get(error, "code").as_string().unwrap()
}

fn json(value: &JsValue) -> String {
    JSON::stringify(value).unwrap().as_string().unwrap()
}

fn poster() -> Vec<u8> {
    new_document(parse(
        r#"{ "name": "Poster", "pageName": "Page 1", "artboardName": "Artboard", "artboardSize": [1080, 1350] }"#,
    ))
    .unwrap()
}

#[wasm_bindgen_test]
fn new_documents_are_summarized() {
    let bytes = poster();
    let summary = document_summary(&bytes, format_version()).unwrap();
    assert_eq!(get(&summary, "name").as_string().unwrap(), "Poster");
    assert_eq!(
        get(&summary, "formatVersion").as_f64(),
        Some(f64::from(format_version()))
    );
    assert_eq!(json(&get(&summary, "artboard")), "[1080,1350]");
    assert_eq!(json(&get(&summary, "assets")), "[]");
    // Two new documents have different IDs: they come from the random source.
    let other = document_summary(&poster(), 1).unwrap();
    assert_ne!(
        get(&summary, "documentId").as_string(),
        get(&other, "documentId").as_string()
    );
}

#[wasm_bindgen_test]
fn rewrite_renames_and_gives_a_new_id() {
    let bytes = poster();
    let before = document_summary(&bytes, 1).unwrap();
    let rewritten =
        rewrite_document(&bytes, 1, parse(r#"{ "name": "Sale", "newId": true }"#)).unwrap();
    let after = document_summary(&rewritten, 1).unwrap();
    assert_eq!(get(&after, "name").as_string().unwrap(), "Sale");
    assert_ne!(
        get(&before, "documentId").as_string(),
        get(&after, "documentId").as_string()
    );
    let error = rewrite_document(&bytes, 1, parse(r#"{ "name": "  " }"#)).unwrap_err();
    assert_eq!(code(&error), "document.invalid_name");
    let error = document_summary(b"not json", 1).unwrap_err();
    assert!(code(&error).starts_with("format."));
}

/// A document holding one image of `PNG`, and the image's hash.
fn with_image() -> (Vec<u8>, String) {
    let imported = import_job(&PNG, 4096);
    let hash = get(&get(&imported, "asset"), "hash").as_string().unwrap();
    let mut doc: serde_json::Value = serde_json::from_slice(&poster()).unwrap();
    doc["assets"] = serde_json::json!({
        hash.clone(): { "media_type": "image/png", "byte_length": PNG.len() }
    });
    doc["pages"][0]["children"][0]["children"] = serde_json::json!([{
        "id": "000000000000000000000000000000aa", "kind": "image", "name": "Image",
        "asset": hash, "size": [2.0, 2.0]
    }]);
    (serde_json::to_vec(&doc).unwrap(), hash)
}

#[wasm_bindgen_test]
fn a_file_packed_in_steps_reads_back_with_its_asset() {
    let (document, hash) = with_image();
    document_summary(&document, 1).expect("the test document is valid");
    let mut packer = ProjectPacker::new(
        &document,
        1,
        "2026-12-19T10:00:00Z",
        "2026-12-19T11:00:00Z",
        Some(b"thumbnail".to_vec()),
    )
    .unwrap();
    assert_eq!(packer.pending().unwrap(), std::slice::from_ref(&hash));
    packer.add_asset(&hash, Some(PNG.to_vec())).unwrap();
    assert!(packer.pending().unwrap().is_empty());
    let packed = packer.finish().unwrap();
    assert_eq!(json(&get(&packed, "missing")), "[]");
    let file = Uint8Array::new(&get(&packed, "file")).to_vec();

    let mut archive = ProjectArchive::open(file).unwrap();
    assert_eq!(
        get(&archive.manifest(), "created").as_string().unwrap(),
        "2026-12-19T10:00:00Z"
    );
    assert!(get(&archive.report(), "clean").as_bool().unwrap());
    assert_eq!(archive.assets(), std::slice::from_ref(&hash));
    assert_eq!(archive.asset(&hash).unwrap(), Some(PNG.to_vec()));
    assert_eq!(archive.thumbnail().unwrap(), Some(b"thumbnail".to_vec()));
    let read = document_summary(&archive.document().unwrap(), archive.document_version()).unwrap();
    assert_eq!(get(&read, "name").as_string().unwrap(), "Poster");
}

#[wasm_bindgen_test]
fn a_missing_asset_is_counted_and_garbage_refused() {
    let (document, hash) = with_image();
    let mut packer = ProjectPacker::new(
        &document,
        1,
        "2026-12-19T10:00:00Z",
        "2026-12-19T10:00:00Z",
        None,
    )
    .unwrap();
    assert!(packer.add_asset("not a hash", None).is_err());
    packer.add_asset(&hash, None).unwrap();
    let packed = packer.finish().unwrap();
    assert_eq!(json(&get(&packed, "missing")), format!("[\"{hash}\"]"));
    assert!(packer.finish().is_err(), "finished once");

    let archive = ProjectArchive::open(Uint8Array::new(&get(&packed, "file")).to_vec()).unwrap();
    assert!(!get(&archive.report(), "clean").as_bool().unwrap());

    let Err(error) = ProjectArchive::open(b"PK not a zip".to_vec()) else {
        panic!("refused");
    };
    assert!(code(&error).starts_with("format."), "{}", code(&error));
}
