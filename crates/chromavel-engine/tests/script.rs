//! The shared script against `Bridge` and `Session`, natively (SPEC-ENG-003
//! T-2). The same file runs in WebAssembly (`chromavel-wasm/tests/script.rs`)
//! and in browsers.

#[path = "script/runner.rs"]
mod runner;

use chromavel_engine::protocol::{Bridge, ToEngine};
use chromavel_engine::session::SequentialHost;
use serde_json::Value;

#[test]
fn t2_the_shared_script_passes_natively() {
    let mut bridge = Bridge::new(Box::new(SequentialHost::new()));
    runner::run(&mut |message: Value| {
        let message: ToEngine = serde_json::from_value(message).unwrap();
        bridge
            .handle(message)
            .into_iter()
            .map(|reply| serde_json::to_value(reply).unwrap())
            .collect()
    });
}
