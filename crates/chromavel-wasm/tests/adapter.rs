//! The adapter carries messages through real JavaScript values (SPEC-ENG-003 T-1
//! through the WebAssembly boundary; TR-6). Runs with
//! `cargo test -p chromavel-wasm --target wasm32-unknown-unknown`.

#![cfg(target_arch = "wasm32")]
#![allow(
    clippy::unwrap_used,
    reason = "test code: clippy.toml exempts #[test] functions but does not recognize #[wasm_bindgen_test]"
)]

use chromavel_wasm::EngineBridge;
use js_sys::{Array, JSON, Object, Reflect};
use wasm_bindgen::JsValue;
use wasm_bindgen_test::wasm_bindgen_test;

fn parse(json: &str) -> JsValue {
    JSON::parse(json).unwrap()
}

fn get(value: &JsValue, key: &str) -> JsValue {
    Reflect::get(value, &JsValue::from_str(key)).unwrap()
}

fn only(replies: &Array) -> JsValue {
    assert_eq!(replies.length(), 1, "expected exactly one reply");
    replies.get(0)
}

fn ready_bridge() -> EngineBridge {
    let mut bridge = EngineBridge::new().unwrap();
    let ready = only(
        &bridge
            .handle(&parse(
                r#"{"kind":"init","protocol":1,"config":{"locale":"en","debug":false}}"#,
            ))
            .unwrap(),
    );
    assert_eq!(get(&ready, "kind"), "ready");
    bridge
}

/// True if `value` and everything inside it are plain objects, arrays or primitives.
fn is_plain(value: &JsValue) -> bool {
    if !value.is_object() {
        return true;
    }
    if Array::is_array(value) {
        return Array::from(value).iter().all(|item| is_plain(&item));
    }
    let object = Object::from(value.clone());
    Object::get_prototype_of(value) == Object::get_prototype_of(&Object::new())
        && Object::values(&object).iter().all(|item| is_plain(&item))
}

#[wasm_bindgen_test]
fn t1_ready_reports_engine_info_as_plain_objects() {
    let mut bridge = EngineBridge::new().unwrap();
    let ready = only(
        &bridge
            .handle(&parse(r#"{"kind":"init","protocol":1,"config":{}}"#))
            .unwrap(),
    );
    assert!(is_plain(&ready));
    let info = get(&ready, "info");
    assert_eq!(get(&info, "version"), env!("CARGO_PKG_VERSION"));
    assert_eq!(get(&info, "protocol"), 1);
    assert_eq!(get(&info, "graphicsBackend"), "none");
    assert_eq!(get(&get(&ready, "capabilities"), "testHooks"), false);
}

#[wasm_bindgen_test]
fn t1_get_engine_info_round_trip() {
    let mut bridge = ready_bridge();
    let result = only(
        &bridge
            .handle(&parse(
                r#"{"kind":"query","id":12,"query":{"type":"GetEngineInfo"}}"#,
            ))
            .unwrap(),
    );
    assert!(is_plain(&result));
    assert_eq!(get(&result, "kind"), "result");
    assert_eq!(get(&result, "id"), 12);
    assert_eq!(get(&result, "ok"), true);
    assert_eq!(get(&get(&result, "value"), "type"), "EngineInfo");
}

#[wasm_bindgen_test]
fn memory_stats_report_the_size_of_linear_memory() {
    let mut bridge = ready_bridge();
    let result = only(
        &bridge
            .handle(&parse(
                r#"{"kind":"query","id":13,"query":{"type":"GetMemoryStats"}}"#,
            ))
            .unwrap(),
    );
    let value = get(&result, "value");
    assert_eq!(get(&value, "type"), "MemoryStats");
    let heap = get(&value, "heapBytes").as_f64().unwrap();
    assert!(heap >= 65_536.0 && heap % 65_536.0 == 0.0);
    assert_eq!(get(&value, "nodeCount"), 0);
}

#[wasm_bindgen_test]
fn t1_undecodable_message_with_id_is_a_failed_result() {
    let mut bridge = ready_bridge();
    let result = only(
        &bridge
            .handle(&parse(r#"{"kind":"query","id":5,"query":"not an object"}"#))
            .unwrap(),
    );
    assert_eq!(get(&result, "id"), 5);
    assert_eq!(get(&result, "ok"), false);
    assert_eq!(
        get(&get(&result, "error"), "code"),
        "bridge.malformed_message"
    );
}

#[wasm_bindgen_test]
fn t1_unknown_kind_without_id_is_a_notice_and_session_continues() {
    let mut bridge = ready_bridge();
    let notice = only(&bridge.handle(&parse(r#"{"kind":"teleport"}"#)).unwrap());
    assert_eq!(get(&notice, "kind"), "event");
    assert_eq!(
        get(&get(&get(&notice, "event"), "notice"), "code"),
        "bridge.malformed_message"
    );

    let result = only(
        &bridge
            .handle(&parse(
                r#"{"kind":"query","id":1,"query":{"type":"GetEngineInfo"}}"#,
            ))
            .unwrap(),
    );
    assert_eq!(get(&result, "ok"), true);
}

#[wasm_bindgen_test]
fn t1_non_object_message_is_a_notice() {
    let mut bridge = ready_bridge();
    let notice = only(&bridge.handle(&JsValue::from_f64(3.0)).unwrap());
    assert_eq!(get(&notice, "kind"), "event");
}

#[wasm_bindgen_test]
fn t1_a_command_creates_nodes_with_ids_from_the_browser_random_source() {
    let mut bridge = ready_bridge();
    let command = r#"{"kind":"command","id":3,"command":{"type":"NewDocument","name":"Poster",
        "pageName":"Page 1","artboardName":"Artboard","artboardSize":[1080,1350]}}"#;
    let ids: Vec<String> = (0..2)
        .map(|_| {
            let replies = bridge.handle(&parse(command)).unwrap();
            // The view-model events of the new document, then the result.
            assert_eq!(replies.length(), 12);
            for index in 0..11 {
                let event = replies.get(index);
                assert!(is_plain(&event));
                assert_eq!(get(&event, "kind"), "event");
                assert_eq!(get(&get(&event, "event"), "type"), "ViewModel");
            }
            let result = replies.get(11);
            assert!(is_plain(&result));
            assert_eq!(get(&result, "ok"), true);
            let value = get(&result, "value");
            assert_eq!(get(&value, "type"), "CommandOutcome");
            let created = Array::from(&get(&value, "created"));
            assert_eq!(created.length(), 1);
            created.get(0).as_string().unwrap()
        })
        .collect();
    for id in &ids {
        assert_eq!(id.len(), 32);
        assert!(
            id.bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        );
    }
    // Random, not sequential: the two documents' artboards differ.
    assert_ne!(ids[0], ids[1]);
}
