//! The OQ-02 rasterizer benchmark, native (T-0048, SPEC-VEC-001 T-11): `just
//! raster-bench` runs it with the WebAssembly runner and the size probes.
#![allow(
    clippy::print_stdout,
    reason = "the benchmark reports on standard output"
)]

#[path = "raster_bench/common.rs"]
mod common;

use std::time::Instant;

use chromavel_render::raster::PixelBuffer;

fn main() {
    println!("| Scenario | {} |", common::RASTERIZERS.join(" | "));
    println!("| --- |{}", " ---: |".repeat(common::RASTERIZERS.len()));
    for (scenario, name) in common::SCENARIOS.iter().enumerate() {
        let mut cells = Vec::new();
        for candidate in 0..common::RASTERIZERS.len() {
            let mut rasterizer = common::rasterizer(candidate);
            let mut out = PixelBuffer::new();
            let mut times = Vec::new();
            let mut checksum = 0;
            for run in 0..23 {
                let start = Instant::now();
                checksum += common::run(rasterizer.as_mut(), &mut out, scenario);
                if run >= 3 {
                    times.push(start.elapsed().as_secs_f64() * 1000.0);
                }
            }
            times.sort_by(f64::total_cmp);
            cells.push(format!("{:.2} ms", times[times.len() / 2]));
            std::hint::black_box(checksum);
        }
        println!("| {name} | {} |", cells.join(" | "));
    }
    println!();
    println!(
        "| Quality (mean / max alpha error, area error) | {} |",
        common::RASTERIZERS.join(" | ")
    );
    println!("| --- |{}", " --- |".repeat(common::RASTERIZERS.len()));
    for (case, name) in common::QUALITY_CASES.iter().enumerate() {
        let cells: Vec<String> = (0..common::RASTERIZERS.len())
            .map(|candidate| {
                let q = common::quality(common::rasterizer(candidate).as_mut(), case);
                format!("{:.2} / {:.0}, {:+.2}%", q.mean, q.max, q.area * 100.0)
            })
            .collect();
        println!("| {name} | {} |", cells.join(" | "));
    }
}
