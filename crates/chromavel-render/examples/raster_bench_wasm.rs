//! The OQ-02 rasterizer benchmark as a WebAssembly module (T-0048), run in Node by
//! `raster_bench_wasm.mjs`; the host supplies `env.now` in milliseconds.
#![allow(
    unsafe_code,
    reason = "raw WebAssembly exports and imports, no bindings"
)]

#[path = "raster_bench/common.rs"]
#[allow(dead_code, reason = "the names are the JavaScript runner's")]
mod common;

use chromavel_render::raster::PixelBuffer;

#[link(wasm_import_module = "env")]
unsafe extern "C" {
    fn now() -> f64;
}

/// Median milliseconds of scenario `scenario` on candidate `candidate` over `runs`
/// runs after three warm-up runs.
#[unsafe(no_mangle)]
pub extern "C" fn bench(candidate: u32, scenario: u32, runs: u32) -> f64 {
    let mut rasterizer = common::rasterizer(candidate as usize);
    let mut out = PixelBuffer::new();
    let mut times = Vec::new();
    let mut checksum = 0;
    for run in 0..runs + 3 {
        // SAFETY: an import without arguments or memory access.
        let start = unsafe { now() };
        checksum += common::run(rasterizer.as_mut(), &mut out, scenario as usize);
        if run >= 3 {
            // SAFETY: as above.
            times.push(unsafe { now() } - start);
        }
    }
    std::hint::black_box(checksum);
    times.sort_by(f64::total_cmp);
    times.get(times.len() / 2).copied().unwrap_or(f64::NAN)
}

/// Quality case `case` on candidate `candidate`: `what` 0 is the mean alpha error, 1
/// the maximum, 2 the relative area error.
#[unsafe(no_mangle)]
pub extern "C" fn quality(candidate: u32, case: u32, what: u32) -> f64 {
    let q = common::quality(
        common::rasterizer(candidate as usize).as_mut(),
        case as usize,
    );
    match what {
        0 => q.mean,
        1 => q.max,
        _ => q.area,
    }
}
