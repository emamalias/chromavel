//! SPEC-TYP-001 T-10, WebAssembly half: the corpus lays out to the same glyph-position
//! fingerprints as natively (`chromavel-text/tests/cross_build.rs`; TR-3). Runs in
//! Node (`just test-wasm`).

#![cfg(target_arch = "wasm32")]
#![expect(clippy::expect_used, reason = "test helpers: a failure fails the test")]

use wasm_bindgen_test::wasm_bindgen_test;

include!("../../chromavel-text/tests/support/cross_build.rs");

#[wasm_bindgen_test]
fn t10_webassembly_glyph_positions_match_the_native_ones() {
    let expected = include_str!("../../chromavel-text/tests/cross_build/fingerprints.txt");
    assert_eq!(fingerprints(), expected);
}
