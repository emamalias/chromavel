//! SPEC-ENG-004 T-11, WebAssembly half: saving the version 1 fixture through
//! the session writes, byte for byte, the archive the native build writes
//! (`chromavel-cli/tests/format_fixtures.rs` checks the same digest), so a
//! file saved in the browser opens in the CLI and renders identically. Runs in
//! Node (`just test-wasm`).

#![cfg(target_arch = "wasm32")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test code: clippy.toml exempts #[test] functions but does not recognize #[wasm_bindgen_test]"
)]

include!("../../chromavel-cli/tests/support/save.rs");

use wasm_bindgen_test::wasm_bindgen_test;

#[wasm_bindgen_test]
fn t11_saving_the_v1_fixture_writes_the_native_bytes() {
    let fixture = include_bytes!("../../../tests/fixtures/format/v1/all-kinds.chromavel");
    let recorded = include_str!("../../../tests/fixtures/format/v1/all-kinds.written.sha256");
    let written = save_through_session(fixture);
    assert_eq!(
        chromavel_engine::imaging::hash(&written).to_string(),
        recorded.trim()
    );
}
