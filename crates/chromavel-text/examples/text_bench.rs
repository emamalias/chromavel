//! The OQ-03 text-stack benchmark, native (T-0050): `just text-bench` runs it with the
//! WebAssembly runner and the size probes. Fonts come from `CHROMAVEL_SPIKE_FONTS`, a
//! directory holding the files of `spike::FONT_FILES`.
#![allow(
    clippy::print_stdout,
    clippy::expect_used,
    reason = "a benchmark that reports on standard output"
)]

#[path = "text_bench/common.rs"]
mod common;

use std::time::Instant;

use chromavel_text::spike::{self, FontFile};

fn main() {
    let dir = std::env::var("CHROMAVEL_SPIKE_FONTS").expect("CHROMAVEL_SPIKE_FONTS");
    let fonts: Vec<FontFile> = spike::FONT_FILES
        .iter()
        .map(|(name, role)| FontFile {
            bytes: std::fs::read(format!("{dir}/{name}")).expect(name),
            role: *role,
        })
        .collect();
    let paragraphs = [spike::paragraph(false), spike::paragraph(true)];

    println!(
        "| Scenario (median ms) | {} |",
        spike::CANDIDATES.join(" | ")
    );
    println!("| --- |{}", " ---: |".repeat(spike::CANDIDATES.len()));
    for (scenario, name) in common::SCENARIOS.iter().enumerate() {
        let mut cells = Vec::new();
        for index in 0..spike::CANDIDATES.len() {
            let mut candidate = spike::candidate(index, &fonts);
            let mut times = Vec::new();
            let mut checksum = 0;
            for run in 0..23 {
                let start = Instant::now();
                checksum += common::run(candidate.as_mut(), scenario, &paragraphs);
                if run >= 3 {
                    times.push(start.elapsed().as_secs_f64() * 1000.0);
                }
            }
            times.sort_by(f64::total_cmp);
            cells.push(format!("{:.2}", times[times.len() / 2]));
            std::hint::black_box(checksum);
        }
        println!("| {name} | {} |", cells.join(" | "));
    }

    println!();
    println!(
        "| Sample | candidate | lines | glyphs | .notdef | width | height | right-to-left in visual order | hash |"
    );
    println!("| --- | --- | ---: | ---: | ---: | ---: | ---: | --- | --- |");
    for sample in &spike::CORPUS {
        for index in 0..spike::CANDIDATES.len() {
            let mut candidate = spike::candidate(index, &fonts);
            let s = common::summary(candidate.as_mut(), sample);
            println!(
                "| {} | {} | {} | {} | {} | {:.2} | {:.2} | {} | {:016x} |",
                sample.name,
                spike::CANDIDATES[index],
                s.lines,
                s.glyphs,
                s.notdef,
                s.width,
                s.height,
                s.rtl_reordered.map_or("–".to_owned(), |r| r.to_string()),
                s.hash
            );
        }
    }

    println!();
    for index in 0..spike::CANDIDATES.len() {
        let mut candidate = spike::candidate(index, &fonts);
        let (regular, bold) = common::weights(candidate.as_mut());
        let g = candidate.geometry(spike::GEOMETRY_LINE, spike::SIZE);
        println!(
            "{}: \"Weight\" {regular:.2} at 400, {bold:.2} at 700; carets {:?}; hits {:?}; selection {:?}",
            spike::CANDIDATES[index],
            g.carets,
            g.hits,
            g.selection
        );
    }
    println!(
        "cluster starts {:?}",
        spike::cluster_starts(spike::GEOMETRY_LINE)
    );
}
