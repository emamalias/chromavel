//! The OQ-03 text-stack spike (T-0050): Parley and `cosmic-text` behind one small
//! trait, laid out over the same corpus and fonts, so `just text-bench` can compare
//! correctness, layout time, WebAssembly size and identical output across builds.
//!
//! Built with the `text-spike` feature only; nothing here is part of a build.

mod cosmic;
mod parley;

/// Skrifa, for the size probe's outlines (Parley's own is not public).
pub use skrifa;

pub use self::cosmic::CosmicText;
pub use self::parley::Parley;

/// Names of the candidates, in [`candidate`] order.
pub const CANDIDATES: [&str; 2] = ["parley", "cosmic-text"];

/// Candidate `index` of [`CANDIDATES`] over `fonts`.
#[must_use]
pub fn candidate(index: usize, fonts: &[FontFile]) -> Box<dyn Candidate> {
    if index == 0 {
        Box::new(Parley::new(fonts))
    } else {
        Box::new(CosmicText::new(fonts))
    }
}

/// A font file with the role it plays in the corpus.
#[derive(Clone, Debug)]
pub struct FontFile {
    /// The bytes.
    pub bytes: Vec<u8>,
    /// What the file covers.
    pub role: Role,
}

/// What a font file is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// The requested family (Inter).
    Primary,
    /// The fallback for one ISO 15924 script.
    Script(&'static str),
    /// The emoji fallback.
    Emoji,
}

/// The files the corpus needs, by file name, with their roles: the primary family
/// first, then the fallbacks.
pub const FONT_FILES: [(&str, Role); 6] = [
    ("Inter[opsz,wght].ttf", Role::Primary),
    ("NotoSansArabic[wdth,wght].ttf", Role::Script("Arab")),
    ("NotoSansHebrew[wdth,wght].ttf", Role::Script("Hebr")),
    ("NotoSansDevanagari[wdth,wght].ttf", Role::Script("Deva")),
    ("NotoSansSC-Regular.otf", Role::Script("Hani")),
    ("NotoEmoji[wght].ttf", Role::Emoji),
];

/// The family name of the primary file.
pub const PRIMARY_FAMILY: &str = "Inter";

/// One corpus sample: OQ-03's scripts and the cases SPEC-TYP-001 sections 3 and 9 name.
#[derive(Clone, Copy, Debug)]
pub struct Sample {
    /// Short name.
    pub name: &'static str,
    /// The text.
    pub text: &'static str,
    /// Wrapping width, or `None` for auto-width.
    pub width: Option<f32>,
}

/// The corpus, laid out at [`SIZE`].
pub const CORPUS: [Sample; 9] = [
    Sample {
        name: "latin",
        text: "The quick brown fox jumps over the lazy dog. Office affine, AV To Wa.",
        width: Some(400.0),
    },
    Sample {
        name: "arabic",
        text: "مرحبا بالعالم، هذا نص عربي للاختبار.",
        width: None,
    },
    Sample {
        name: "hebrew",
        text: "שלום עולם, זהו טקסט בעברית.",
        width: None,
    },
    Sample {
        name: "devanagari",
        text: "नमस्ते दुनिया, यह हिन्दी पाठ है।",
        width: None,
    },
    Sample {
        name: "cjk wrapped",
        text: "你好世界。这是一个中文排版测试，用于检查换行。",
        width: Some(170.0),
    },
    Sample {
        name: "emoji",
        text: "Hi 👋🏽 family 👨‍👩‍👧 flag 🇩🇪 ❤️",
        width: None,
    },
    Sample {
        name: "mixed direction",
        text: "Version 2 of שלום עולם ships with مرحبا today.",
        width: None,
    },
    Sample {
        name: "long word",
        text: "Supercalifragilisticexpialidocious",
        width: Some(120.0),
    },
    Sample {
        name: "explicit breaks",
        text: "one\ntwo\n\nfour\n",
        width: None,
    },
];

/// Font size of the corpus, in units.
pub const SIZE: f32 = 32.0;

/// A paragraph of about 5,000 characters (OQ-03, SPEC-TYP-001 TR-1): Latin only, or
/// mixed with the other scripts after every sentence.
#[must_use]
pub fn paragraph(mixed: bool) -> String {
    let latin = "Design tools lay out text the same way everywhere, so a headline \
                 exported today looks like the one on screen. ";
    let other = [
        "مرحبا بالعالم. ",
        "שלום עולם. ",
        "नमस्ते दुनिया। ",
        "你好世界。",
    ];
    let mut text = String::new();
    let mut i = 0;
    while text.chars().count() < 5000 {
        text.push_str(latin);
        if mixed {
            text.push_str(other[i % other.len()]);
        }
        i += 1;
    }
    text
}

/// What a candidate's layout of a sample is reduced to for comparison.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Summary {
    /// Lines.
    pub lines: usize,
    /// Glyphs.
    pub glyphs: usize,
    /// Glyphs with ID 0 (`.notdef`): characters no font covered.
    pub notdef: usize,
    /// Widest line.
    pub width: f32,
    /// Total height.
    pub height: f32,
    /// Hash of every glyph's ID, position bits and line, for cross-build comparison
    /// (SPEC-TYP-001 TR-3).
    pub hash: u64,
    /// Whether every right-to-left run is in visual order (its clusters' text offsets
    /// decrease from left to right); `None` without right-to-left runs.
    pub rtl_reordered: Option<bool>,
}

/// The geometry queries SPEC-TYP-001 FR-12 needs, as a candidate answers them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Geometry {
    /// Caret x at each offset of [`cluster_starts`], then at the end of the text.
    pub carets: Vec<f32>,
    /// The offset a point just right of each caret maps back to.
    pub hits: Vec<usize>,
    /// Selection rectangles (x0, y0, x1, y1) of the whole text.
    pub selection: Vec<[f32; 4]>,
}

/// One text-stack candidate.
pub trait Candidate {
    /// Lays `text` out at `size` with `weight` (100 – 900), wrapping at `width` if
    /// given, and summarizes the result.
    fn layout(&mut self, text: &str, size: f32, weight: f32, width: Option<f32>) -> Summary;
    /// Caret, hit and selection geometry of a single line of left-to-right `text`.
    fn geometry(&mut self, text: &str, size: f32) -> Geometry;
}

/// Feeds a glyph to a running FNV-1a hash.
pub(crate) fn hash_glyph(hash: &mut u64, line: usize, id: u32, x: f32, y: f32) {
    for value in [
        line as u64,
        u64::from(id),
        u64::from(x.to_bits()),
        u64::from(y.to_bits()),
    ] {
        for byte in value.to_le_bytes() {
            *hash ^= u64::from(byte);
            *hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
    }
}

/// FNV-1a's offset basis.
pub(crate) const HASH_START: u64 = 0xcbf2_9ce4_8422_2325;

/// Whether `offsets` (text offsets of one right-to-left run's clusters, left to right)
/// decrease.
pub(crate) fn decreasing(offsets: &[usize]) -> bool {
    offsets.windows(2).all(|w| w[0] > w[1])
}

/// Byte offsets at which grapheme clusters start in `text`, by a rule good enough for
/// the left-to-right line of [`Candidate::geometry`]: every character except combining
/// marks, joiners and variation selectors.
#[must_use]
pub fn cluster_starts(text: &str) -> Vec<usize> {
    text.char_indices()
        .filter(
            |&(_, c)| !matches!(c, '\u{0300}'..='\u{036F}' | '\u{200D}' | '\u{FE00}'..='\u{FE0F}'),
        )
        .map(|(i, _)| i)
        .collect()
}

/// The line [`Candidate::geometry`] is measured on: a ligature, a combining mark and
/// kerning.
pub const GEOMETRY_LINE: &str = "office cafe\u{0301} AV";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_paragraphs_have_about_5000_characters() {
        for mixed in [false, true] {
            let n = paragraph(mixed).chars().count();
            assert!((5000..5200).contains(&n), "{n}");
        }
    }
}
