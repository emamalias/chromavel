//! SPEC-TYP-001 T-1: registering valid, invalid and oversized fonts.

use proptest::prelude::*;

use super::*;
use crate::bundled::{BUNDLED_FONTS, bundled};

fn bytes(file: &str) -> Arc<Vec<u8>> {
    let path = format!("{}/../../assets/fonts/{file}", env!("CARGO_MANIFEST_DIR"));
    Arc::new(std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}")))
}

fn register(registry: &mut FontRegistry, file: &str) -> Vec<FontFaceInfo> {
    let font = bundled(file).unwrap();
    registry
        .register(bytes(file), FontSource::Bundled(font))
        .unwrap()
}

#[test]
fn t1_every_bundled_file_registers_its_declared_family() {
    let mut registry = FontRegistry::default();
    for font in &BUNDLED_FONTS {
        let faces = register(&mut registry, font.file);
        assert!(!faces.is_empty(), "{}", font.file);
        for face in &faces {
            assert_eq!(face.family, font.family, "{}", font.file);
            assert_eq!(face.italic, font.italic, "{}", font.file);
            assert_eq!(face.source, FontSource::Bundled(font));
        }
        assert!(registry.has_bundled(font.file));
    }
    assert_eq!(registry.revision(), BUNDLED_FONTS.len() as u64);
    assert_eq!(
        registry.families(),
        [
            "Inter",
            "JetBrains Mono",
            "Noto Emoji",
            "Noto Sans Arabic",
            "Noto Sans Devanagari",
            "Noto Sans Hebrew",
            "Noto Sans SC",
            "Source Serif 4",
        ]
    );
}

#[test]
fn t1_variable_fonts_register_their_weight_range() {
    let mut registry = FontRegistry::default();
    let inter = register(&mut registry, "Inter-Variable.ttf");
    assert_eq!(inter[0].weight, (100, 900));
    let serif = register(&mut registry, "SourceSerif4-Variable.ttf");
    assert_eq!(serif[0].weight, (200, 900));
    let mono = register(&mut registry, "JetBrainsMono-Variable.ttf");
    assert_eq!(mono[0].weight, (100, 800));
    let sc = register(&mut registry, "NotoSansSC-Regular.otf");
    assert_eq!(sc[0].weight, (400, 400));
    assert!(registry.has_family("inter"));
    assert!(!registry.has_family("Helvetica"));
}

#[test]
fn t1_invalid_bytes_are_refused_and_change_nothing() {
    let mut registry = FontRegistry::default();
    for bad in [Vec::new(), b"not a font at all".to_vec(), vec![0; 4096]] {
        let error = registry
            .register(Arc::new(bad), FontSource::Registered)
            .unwrap_err();
        assert_eq!(error, TextError::InvalidFont);
        assert_eq!(error.code(), "font.invalid");
    }
    // A real font cut short.
    let inter = bytes("Inter-Variable.ttf");
    let truncated = Arc::new(inter[..1000].to_vec());
    assert!(
        registry
            .register(truncated, FontSource::Registered)
            .is_err()
    );
    assert!(registry.faces().is_empty());
    assert_eq!(registry.revision(), 0);
}

#[test]
fn t1_oversized_fonts_are_refused_before_parsing() {
    let mut registry = FontRegistry::new(FontLimits { max_bytes: 1000 });
    let error = registry
        .register(bytes("JetBrainsMono-Variable.ttf"), FontSource::Registered)
        .unwrap_err();
    assert_eq!(error.code(), "font.too_large");
    assert!(registry.faces().is_empty());
    assert_eq!(FontLimits::default().max_bytes, 30 * 1024 * 1024);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    /// T-1, TR-4: arbitrary bytes, and a real font with bytes flipped, never panic.
    #[test]
    fn t1_random_and_damaged_bytes_never_panic(
        random in proptest::collection::vec(any::<u8>(), 0..2048),
        flips in proptest::collection::vec((any::<prop::sample::Index>(), any::<u8>()), 1..32),
    ) {
        let mut registry = FontRegistry::default();
        let _ = registry.register(Arc::new(random), FontSource::Registered);
        let mut damaged = (*bytes("NotoSansHebrew-Variable.ttf")).clone();
        let len = damaged.len();
        for (at, value) in flips {
            damaged[at.index(len)] = value;
        }
        let _ = registry.register(Arc::new(damaged), FontSource::Registered);
    }
}
