//! Golden-image tests (M1.6; testing-strategy.md, "Golden image tests").
//!
//! Each test renders a scene on the software adapter (Lavapipe) and compares it with
//! its reference in `tests/golden/`. They need Lavapipe, so plain `cargo test` skips
//! them; `just test-golden` runs them, and `just golden-update <name>` rewrites the
//! named references. On failure, the images are in `target/golden/<name>/`.

use std::time::{Duration, Instant};

use chromavel_cli::golden::{self, Harness, Tolerance};
use chromavel_cli::image_file;
use chromavel_engine::render::spike::{
    AdapterPreference, HeadlessRenderer, IntermediatePreference,
};

/// Scene time of the spike scene's reference frame; the browser test reads the same.
const SPIKE_TIME_SECONDS: f32 = 1.5;
/// Edge length of the spike scene's reference.
const SPIKE_SIZE_PX: u32 = 256;
/// Edge length of the performance check (phase file, M1.6 "Performance").
const LARGE_SIZE_PX: u32 = 1024;
/// Budget for rendering and comparing the large image once the adapter is ready.
const LARGE_BUDGET: Duration = Duration::from_secs(1);

#[expect(clippy::panic, reason = "a test helper: no adapter fails the test")]
fn software_renderer() -> HeadlessRenderer {
    let renderer = HeadlessRenderer::new(AdapterPreference::Software, IntermediatePreference::Auto)
        .unwrap_or_else(|error| {
            panic!("no software adapter; install Lavapipe (mesa-vulkan-drivers or vulkan-swrast): {error}")
        });
    let info = renderer.info();
    eprintln!("golden adapter: {} ({})", info.adapter, info.driver);
    // CI names the pinned adapter, so that an unnoticed upgrade cannot change the references.
    if let Ok(expected) = std::env::var("CHROMAVEL_GOLDEN_DRIVER") {
        assert!(
            info.driver.contains(&expected),
            "golden adapter is {}, not the pinned {expected}",
            info.driver
        );
    }
    renderer
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn spike_scene() {
    let image = software_renderer()
        .render(SPIKE_TIME_SECONDS, SPIKE_SIZE_PX, SPIKE_SIZE_PX)
        .unwrap();
    if let Err(failure) =
        Harness::for_repository().check("spike-scene", &image, Tolerance::SAME_BACKEND)
    {
        panic!("spike-scene: {failure}");
    }
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn rendering_and_comparing_1024_pixels_takes_under_a_second() {
    let renderer = software_renderer();
    let reference = renderer
        .render(SPIKE_TIME_SECONDS, LARGE_SIZE_PX, LARGE_SIZE_PX)
        .unwrap();
    let path =
        std::env::temp_dir().join(format!("chromavel-golden-large-{}.png", std::process::id()));
    image_file::write_png(&path, &reference).unwrap();

    // What a golden test does: render, read the reference, compare.
    let start = Instant::now();
    let image = renderer
        .render(SPIKE_TIME_SECONDS, LARGE_SIZE_PX, LARGE_SIZE_PX)
        .unwrap();
    let expected = image_file::read_png(&path).unwrap();
    let difference = golden::compare(&expected, &image, Tolerance::SAME_BACKEND).unwrap();
    let elapsed = start.elapsed();
    std::fs::remove_file(&path).unwrap();

    eprintln!("1024 × 1024 render and compare: {elapsed:?}");
    assert!(difference.passes(Tolerance::SAME_BACKEND), "{difference}");
    assert!(elapsed < LARGE_BUDGET, "took {elapsed:?}");
}
