//! SPEC-ENG-004 T-12 (TR-3): `document.json` of the reference document is
//! written and read, each within 100 ms, without asset bytes. The budget
//! applies to release builds, so the test is ignored in debug builds;
//! `just test-rust` runs it in release.

#![allow(clippy::expect_used, reason = "test helpers: a failure fails the test")]

mod common;

use std::time::{Duration, Instant};

use chromavel_io::{FORMAT_VERSION, Limits, document_from_json, document_to_json};

const BUDGET: Duration = Duration::from_millis(100);

#[test]
#[cfg_attr(debug_assertions, ignore = "the budget applies to release builds")]
fn t12_reference_document_saves_and_loads_within_100_ms() {
    let doc = common::reference_document();
    assert_eq!(doc.node_count(), 101);
    // Best of five, to keep scheduler noise out of the measurement.
    let (mut save, mut load) = (Duration::MAX, Duration::MAX);
    for _ in 0..5 {
        let start = Instant::now();
        let bytes = document_to_json(&doc).expect("writes");
        save = save.min(start.elapsed());
        let start = Instant::now();
        let (loaded, report) =
            document_from_json(&bytes, FORMAT_VERSION, &Limits::default()).expect("reads");
        load = load.min(start.elapsed());
        assert_eq!(loaded, doc);
        assert!(report.is_clean(), "{report:?}");
    }
    println!("reference document: save {save:?}, load {load:?}");
    assert!(save < BUDGET, "save took {save:?}");
    assert!(load < BUDGET, "load took {load:?}");
}
