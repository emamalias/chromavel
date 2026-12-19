//! SPEC-EXP-001 T-14, WebAssembly half: the export encoders give in
//! WebAssembly exactly the bytes the native test checks
//! (`chromavel-imaging/src/encode/tests.rs`). Runs in Node (`just test-wasm`).

#![cfg(target_arch = "wasm32")]
#![allow(
    clippy::unwrap_used,
    reason = "test code: clippy.toml exempts #[test] functions but does not recognize #[wasm_bindgen_test]"
)]

use chromavel_engine::imaging;
use wasm_bindgen_test::wasm_bindgen_test;

include!("../../chromavel-imaging/tests/common/encode_determinism.rs");

#[wasm_bindgen_test]
fn t14_the_encoders_give_the_native_bytes() {
    assert_eq!(determinism_hashes(), DETERMINISM_HASHES);
    assert_eq!(determinism_files(), determinism_files());
}
