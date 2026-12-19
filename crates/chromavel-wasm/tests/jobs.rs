//! The job bindings and host requests through real JavaScript values (SPEC-AST-001
//! section 5; ADR-023): an `ImportImage` command asks for an `ImportAsset` job, the
//! job worker's `importJob` answers it, and the reply finishes the command. Runs with
//! `cargo test -p chromavel-wasm --target wasm32-unknown-unknown`.

#![cfg(target_arch = "wasm32")]
#![allow(
    clippy::unwrap_used,
    reason = "test code: clippy.toml exempts #[test] functions but does not recognize #[wasm_bindgen_test]"
)]

use chromavel_wasm::{EngineBridge, decode_job, encode_job, import_job};
use js_sys::{Array, JSON, Object, Reflect, Uint8Array};
use wasm_bindgen::{JsCast, JsValue};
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

fn set(object: &JsValue, key: &str, value: &JsValue) {
    Reflect::set(object, &JsValue::from_str(key), value).unwrap();
}

/// The replies of `message` whose `kind` is `kind`.
fn of_kind(replies: &Array, kind: &str) -> Vec<JsValue> {
    replies
        .iter()
        .filter(|reply| get(reply, "kind") == kind)
        .collect()
}

fn bridge_with_document() -> EngineBridge {
    let mut bridge = EngineBridge::new().unwrap();
    bridge
        .handle(&parse(
            r#"{"kind":"init","protocol":1,"config":{"locale":"en","debug":false}}"#,
        ))
        .unwrap();
    let replies = bridge
        .handle(&parse(
            r#"{"kind":"command","id":1,"command":{"type":"NewDocument","name":"Poster","pageName":"Page 1","artboardName":"Artboard","artboardSize":[100,100]}}"#,
        ))
        .unwrap();
    assert_eq!(get(&of_kind(&replies, "result")[0], "ok"), true);
    bridge
}

#[wasm_bindgen_test]
fn an_import_runs_as_a_job_and_finishes_with_the_reply() {
    let mut bridge = bridge_with_document();
    let command =
        parse(r#"{"kind":"command","id":2,"command":{"type":"ImportImage","name":"red.png"}}"#);
    set(
        &get(&command, "command"),
        "bytes",
        &Uint8Array::from(&PNG[..]).into(),
    );
    let replies = bridge.handle(&command).unwrap();
    assert!(of_kind(&replies, "result").is_empty(), "answered later");
    let requests = of_kind(&replies, "host_request");
    assert_eq!(requests.len(), 1);
    let job = get(&get(&requests[0], "request"), "job");
    assert_eq!(get(&job, "type"), "ImportAsset");
    // Bytes cross as a `Uint8Array`, which `postMessage` can transfer.
    let bytes = get(&job, "bytes").dyn_into::<Uint8Array>().unwrap();
    assert_eq!(bytes.to_vec(), PNG);

    assert_eq!(get(&job, "maxDimension"), 8192);
    let reply = import_job(&bytes.to_vec(), 8192);
    assert_eq!(get(&reply, "type"), "Imported");
    let image = get(&reply, "image");
    assert_eq!(get(&image, "width"), 2);
    assert_eq!(get(&image, "levels"), 2);
    let pixels = get(&image, "pixels").dyn_into::<Uint8Array>().unwrap();
    assert_eq!(pixels.length(), (4 + 1) * 4);
    assert_eq!(pixels.to_vec()[..4], [255, 0, 0, 255]);

    let message = Object::new();
    set(&message, "kind", &"host_reply".into());
    set(&message, "id", &get(&requests[0], "id"));
    set(&message, "reply", &reply);
    let replies = bridge.handle(&message.into()).unwrap();
    let results = of_kind(&replies, "result");
    assert_eq!(results.len(), 1);
    assert_eq!(get(&results[0], "id"), 2);
    assert_eq!(get(&results[0], "ok"), true);
    let created = get(&get(&results[0], "value"), "created");
    assert_eq!(Array::from(&created).length(), 1);
}

#[wasm_bindgen_test]
fn job_failures_are_replies_with_codes() {
    let failed = import_job(b"not an image", 8192);
    assert_eq!(get(&failed, "type"), "Failed");
    assert_eq!(
        get(&get(&failed, "error"), "code"),
        "asset.unsupported_format"
    );

    let hash = get(&get(&import_job(&PNG, 8192), "asset"), "hash")
        .as_string()
        .unwrap();
    let decoded = decode_job(&hash, &PNG, 8192);
    assert_eq!(get(&decoded, "type"), "Decoded");
    // Bytes that are not the asset's, and a hash that is not one.
    let other = decode_job(&hash, b"changed", 8192);
    assert_eq!(get(&get(&other, "error"), "code"), "asset.decode_failed");
    let invalid = decode_job("abc", &PNG, 8192);
    assert_eq!(get(&get(&invalid, "error"), "code"), "asset.decode_failed");
}

#[wasm_bindgen_test]
fn an_export_encodes_through_encode_job_and_steps_without_a_renderer() {
    // SPEC-EXP-001 FR-23: the encode worker's function, with the options of the job.
    let options = parse(r#"{"chromavel.export.png.compression":"fast"}"#);
    let reply = encode_job(2, 1, vec![255; 8], "chromavel.export.png", options);
    assert_eq!(get(&reply, "type"), "Encoded");
    let bytes = get(&reply, "bytes").dyn_into::<Uint8Array>().unwrap();
    assert_eq!(bytes.to_vec()[..8], *b"\x89PNG\r\n\x1a\n");
    // TR-7: a buffer of the wrong length and options that are not a record fail.
    let short = encode_job(2, 1, vec![255; 7], "chromavel.export.png", parse("{}"));
    assert_eq!(get(&get(&short, "error"), "code"), "export.encode_failed");
    let not_options = encode_job(1, 1, vec![0; 4], "chromavel.export.png", parse("3"));
    assert_eq!(
        get(&get(&not_options, "error"), "code"),
        "export.encode_failed"
    );

    // Without a renderer (Node has no GPU), `Export` fails at once with
    // `gpu.unavailable` and there is no task to step.
    let mut bridge = EngineBridge::new().unwrap();
    bridge
        .handle(&parse(
            r#"{"kind":"init","protocol":1,"config":{"locale":"en","debug":false}}"#,
        ))
        .unwrap();
    let replies = bridge
        .handle(&parse(
            r#"{"kind":"command","id":1,"command":{"type":"NewDocument","name":"Poster","pageName":"Page 1","artboardName":"Artboard","artboardSize":[100,100]}}"#,
        ))
        .unwrap();
    let created = get(&get(&of_kind(&replies, "result")[0], "value"), "created");
    let artboard = Array::from(&created).get(0).as_string().unwrap();
    let export = parse(&format!(
        r#"{{"kind":"command","id":2,"command":{{"type":"Export","request":{{"target":{{"type":"Artboard","id":"{artboard}"}},"scale":1,"format":"chromavel.export.png"}}}}}}"#
    ));
    let replies = bridge.handle(&export).unwrap();
    let result = &of_kind(&replies, "result")[0];
    assert_eq!(get(result, "id"), 2);
    assert_eq!(get(&get(result, "error"), "code"), "gpu.unavailable");
    let step = bridge.step_export().unwrap();
    assert_eq!(get(&step, "step"), "idle");
    assert_eq!(Array::from(&get(&step, "replies")).length(), 0);
}
