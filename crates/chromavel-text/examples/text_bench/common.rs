//! Shared by the native and WebAssembly runners of the OQ-03 benchmark (T-0050).

use chromavel_text::spike::{self, Candidate, Sample, Summary};

/// Scenarios timed by the benchmark.
pub const SCENARIOS: [&str; 4] = [
    "5,000 Latin characters, wrapped at 600",
    "5,000 mixed-script characters, wrapped at 600",
    "5,000 Latin characters, auto-width",
    "corpus, all samples",
];

/// Runs scenario `scenario` once; returns a checksum so nothing is optimized away.
pub fn run(candidate: &mut dyn Candidate, scenario: usize, paragraphs: &[String; 2]) -> usize {
    match scenario {
        0 => {
            candidate
                .layout(&paragraphs[0], 16.0, 400.0, Some(600.0))
                .glyphs
        }
        1 => {
            candidate
                .layout(&paragraphs[1], 16.0, 400.0, Some(600.0))
                .glyphs
        }
        2 => candidate.layout(&paragraphs[0], 16.0, 400.0, None).glyphs,
        _ => spike::CORPUS
            .iter()
            .map(|s| candidate.layout(s.text, spike::SIZE, 400.0, s.width).glyphs)
            .sum(),
    }
}

/// The corpus summary of one sample.
pub fn summary(candidate: &mut dyn Candidate, sample: &Sample) -> Summary {
    candidate.layout(sample.text, spike::SIZE, 400.0, sample.width)
}

/// Advance of "Weight" at 400 and 700: different if the variable font's weight axis is
/// applied (FR-9 without synthesis).
pub fn weights(candidate: &mut dyn Candidate) -> (f32, f32) {
    let regular = candidate.layout("Weight", spike::SIZE, 400.0, None).width;
    let bold = candidate.layout("Weight", spike::SIZE, 700.0, None).width;
    (regular, bold)
}
