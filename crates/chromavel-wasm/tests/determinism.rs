//! SPEC-COL-001 T-3, WebAssembly half: replaying the committed transaction log
//! in WebAssembly gives exactly the document that the native test
//! (`chromavel-core/tests/determinism.rs`) checks, byte for byte. Runs in Node
//! (`just test-wasm`).

#![cfg(target_arch = "wasm32")]

use wasm_bindgen_test::wasm_bindgen_test;

include!("../../chromavel-core/tests/support/determinism.rs");

#[wasm_bindgen_test]
fn t3_replaying_the_log_gives_the_native_document() {
    let log = include_str!("../../chromavel-core/tests/determinism/log.jsonl");
    let written = dump(&replay(log));
    assert!(
        written == include_str!("../../chromavel-core/tests/determinism/final-state.json"),
        "the document replayed in WebAssembly differs from the native one"
    );
}
