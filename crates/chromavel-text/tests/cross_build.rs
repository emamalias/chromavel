//! SPEC-TYP-001 T-10, native half: the corpus lays out to the committed glyph-position
//! fingerprints, which the WebAssembly half (`chromavel-wasm/tests/text.rs`) checks too
//! (TR-3: identical glyph positions in both builds). After an intended layout change,
//! rewrite the file with `CHROMAVEL_FINGERPRINTS_UPDATE=1`.

#![expect(clippy::expect_used, reason = "test helpers: a failure fails the test")]

include!("support/cross_build.rs");

#[test]
fn t10_native_glyph_positions_match_the_committed_fingerprints() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/cross_build/fingerprints.txt"
    );
    let actual = fingerprints();
    if std::env::var_os("CHROMAVEL_FINGERPRINTS_UPDATE").is_some() {
        std::fs::write(path, &actual).expect("writable");
    }
    let expected = std::fs::read_to_string(path).expect("committed fingerprints");
    assert_eq!(actual, expected);
}
