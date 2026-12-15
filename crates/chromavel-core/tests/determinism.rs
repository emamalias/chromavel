//! SPEC-COL-001 T-3, native half: replaying the committed transaction log
//! gives exactly the committed document. `chromavel-wasm/tests/determinism.rs`
//! checks the same in WebAssembly, so the two builds agree byte for byte.
//! Rewrite both fixtures with
//! `cargo test -p chromavel-core write_determinism_fixtures -- --ignored`.

include!("support/determinism.rs");

#[test]
fn t3_replaying_the_log_gives_the_committed_document() {
    let log = include_str!("determinism/log.jsonl");
    assert!(log.lines().count() >= 100, "the log is substantial");
    let written = dump(&replay(log));
    assert!(
        written == include_str!("determinism/final-state.json"),
        "the replayed document differs from the committed one"
    );
}
