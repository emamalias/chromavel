// SPEC-TYP-001 T-10 (TR-3): the corpus and its glyph-position fingerprints, shared by
// the native test (`chromavel-text/tests/cross_build.rs`) and the WebAssembly one
// (`chromavel-wasm/tests/text.rs`), which both compare with `cross_build/fingerprints.txt`.

use std::sync::Arc;

use chromavel_core::{TextBoxMode, TextData, TextStyle};
use chromavel_text::{FontRegistry, FontSource, TextLayout, bundled, layout};

macro_rules! font {
    ($file:literal) => {
        (
            $file,
            include_bytes!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../assets/fonts/",
                $file
            ))
            .as_slice(),
        )
    };
}

/// Every bundled font file.
const FONTS: [(&str, &[u8]); 9] = [
    font!("Inter-Variable.ttf"),
    font!("Inter-Italic-Variable.ttf"),
    font!("SourceSerif4-Variable.ttf"),
    font!("JetBrainsMono-Variable.ttf"),
    font!("NotoSansArabic-Variable.ttf"),
    font!("NotoSansHebrew-Variable.ttf"),
    font!("NotoSansDevanagari-Variable.ttf"),
    font!("NotoSansSC-Regular.otf"),
    font!("NotoEmoji-Variable.ttf"),
];

/// The corpus: name, text, box width (`None`: auto width).
const CORPUS: [(&str, &str, Option<f64>); 10] = [
    (
        "latin",
        "The quick brown fox jumps over the lazy dog. Office affine, AV To Wa.",
        Some(400.0),
    ),
    ("arabic", "مرحبا بالعالم، هذا نص عربي للاختبار.", None),
    ("hebrew", "שלום עולם, זהו טקסט בעברית.", None),
    ("devanagari", "नमस्ते दुनिया, यह हिन्दी पाठ है।", None),
    (
        "cjk wrapped",
        "你好世界。这是一个中文排版测试，用于检查换行。",
        Some(170.0),
    ),
    ("emoji", "Hi 👋🏽 family 👨‍👩‍👧 flag 🇩🇪 ❤️", None),
    (
        "mixed direction",
        "Version 2 of שלום עולם ships with مرحبا today.",
        None,
    ),
    ("long word", "Supercalifragilisticexpialidocious", Some(120.0)),
    ("explicit breaks", "one\ntwo\n\nfour\n", None),
    ("missing glyph", "A\u{1F700}B", None),
];

/// A registry with every bundled font.
fn registry() -> FontRegistry {
    let mut registry = FontRegistry::default();
    for (file, bytes) in FONTS {
        let font = bundled(file).expect("a bundled file");
        registry
            .register(Arc::new(bytes.to_vec()), FontSource::Bundled(font))
            .expect("bundled fonts parse");
    }
    registry
}

/// FNV-1a, 64 bits: the same on every target, unlike the standard hasher's `usize`.
struct Fnv(u64);

impl Fnv {
    fn bytes(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.0 ^= u64::from(byte);
            self.0 = self.0.wrapping_mul(0x0100_0000_01b3);
        }
    }
}

/// A hash of everything a layout positions: line baselines, each glyph's ID and
/// position with its run's size and variation, and the missing-glyph boxes.
fn fingerprint(layout: &TextLayout) -> u64 {
    let mut hash = Fnv(0xcbf2_9ce4_8422_2325);
    hash.bytes(&layout.size.width.to_bits().to_le_bytes());
    hash.bytes(&layout.size.height.to_bits().to_le_bytes());
    for line in &layout.lines {
        hash.bytes(&line.baseline.to_bits().to_le_bytes());
    }
    for run in &layout.runs {
        hash.bytes(&run.size.to_bits().to_le_bytes());
        for coord in &run.coords {
            hash.bytes(&coord.to_le_bytes());
        }
        for glyph in &run.glyphs {
            hash.bytes(&glyph.id.to_le_bytes());
            hash.bytes(&glyph.x.to_bits().to_le_bytes());
            hash.bytes(&glyph.y.to_bits().to_le_bytes());
        }
    }
    for rect in &layout.missing {
        for value in [rect.x0, rect.y0, rect.x1, rect.y1] {
            hash.bytes(&value.to_bits().to_le_bytes());
        }
    }
    hash.0
}

/// One line per corpus sample: `name: fingerprint`, in hexadecimal.
fn fingerprints() -> String {
    let mut registry = registry();
    let mut out = String::new();
    for (name, text, width) in CORPUS {
        let data = TextData::new(text, TextStyle::new("Inter").with_size(32.0)).with_box_mode(
            width.map_or(TextBoxMode::AutoWidth, |width| TextBoxMode::FixedWidth {
                width,
            }),
        );
        let laid_out = layout(&mut registry, &data);
        out.push_str(&format!("{name}: {:016x}\n", fingerprint(&laid_out)));
    }
    out
}
