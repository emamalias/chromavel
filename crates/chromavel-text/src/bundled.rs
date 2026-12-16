//! The bundled font set (SPEC-TYP-001 section 6): which file holds which family and
//! what it covers. The files live in the repository's `assets/fonts/`; hosts serve them
//! by these names (FR-2).

/// What a bundled file is used for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Coverage {
    /// A family users choose; part of the initial set (TR-5).
    Family,
    /// The fallback for these ISO 15924 scripts, loaded on demand.
    Scripts(&'static [&'static str]),
    /// The fallback for emoji, loaded on demand.
    Emoji,
}

/// One bundled font file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BundledFont {
    /// File name in `assets/fonts/`.
    pub file: &'static str,
    /// The family name the file declares.
    pub family: &'static str,
    /// Whether the file holds the italic faces.
    pub italic: bool,
    /// What it is for.
    pub coverage: Coverage,
}

/// The family used when none is given or the requested one is unavailable (FR-8,
/// FR-11).
pub const DEFAULT_FAMILY: &str = "Inter";

/// Every bundled file.
pub const BUNDLED_FONTS: [BundledFont; 9] = [
    BundledFont {
        file: "Inter-Variable.ttf",
        family: "Inter",
        italic: false,
        coverage: Coverage::Family,
    },
    BundledFont {
        file: "Inter-Italic-Variable.ttf",
        family: "Inter",
        italic: true,
        coverage: Coverage::Family,
    },
    BundledFont {
        file: "SourceSerif4-Variable.ttf",
        family: "Source Serif 4",
        italic: false,
        coverage: Coverage::Family,
    },
    BundledFont {
        file: "JetBrainsMono-Variable.ttf",
        family: "JetBrains Mono",
        italic: false,
        coverage: Coverage::Family,
    },
    BundledFont {
        file: "NotoSansArabic-Variable.ttf",
        family: "Noto Sans Arabic",
        italic: false,
        coverage: Coverage::Scripts(&["Arab"]),
    },
    BundledFont {
        file: "NotoSansHebrew-Variable.ttf",
        family: "Noto Sans Hebrew",
        italic: false,
        coverage: Coverage::Scripts(&["Hebr"]),
    },
    BundledFont {
        file: "NotoSansDevanagari-Variable.ttf",
        family: "Noto Sans Devanagari",
        italic: false,
        coverage: Coverage::Scripts(&["Deva"]),
    },
    BundledFont {
        file: "NotoSansSC-Regular.otf",
        family: "Noto Sans SC",
        italic: false,
        coverage: Coverage::Scripts(&["Hani", "Hira", "Kana", "Bopo"]),
    },
    BundledFont {
        file: "NotoEmoji-Variable.ttf",
        family: "Noto Emoji",
        italic: false,
        coverage: Coverage::Emoji,
    },
];

/// The bundled file named `file`.
#[must_use]
pub fn bundled(file: &str) -> Option<&'static BundledFont> {
    BUNDLED_FONTS.iter().find(|font| font.file == file)
}

/// The bundled files of family `family`, matched without regard to case.
pub fn bundled_family(family: &str) -> impl Iterator<Item = &'static BundledFont> + '_ {
    BUNDLED_FONTS.iter().filter(move |font| {
        font.coverage == Coverage::Family && font.family.eq_ignore_ascii_case(family)
    })
}

/// The bundled fallback for script `script` (ISO 15924), or for emoji with `None`.
#[must_use]
pub fn bundled_fallback(script: Option<&str>) -> Option<&'static BundledFont> {
    BUNDLED_FONTS
        .iter()
        .find(|font| match (font.coverage, script) {
            (Coverage::Scripts(scripts), Some(script)) => scripts.contains(&script),
            (Coverage::Emoji, None) => true,
            _ => false,
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lookups_find_families_fallbacks_and_files() {
        assert_eq!(bundled_family("inter").count(), 2);
        assert_eq!(bundled_family("Noto Sans Arabic").count(), 0);
        assert_eq!(
            bundled_fallback(Some("Hira")).map(|f| f.file),
            Some("NotoSansSC-Regular.otf")
        );
        assert_eq!(bundled_fallback(None).map(|f| f.family), Some("Noto Emoji"));
        assert!(bundled_fallback(Some("Thai")).is_none());
        assert!(bundled("Inter-Variable.ttf").is_some());
        assert!(bundled("Missing.ttf").is_none());
        assert!(bundled_family(DEFAULT_FAMILY).next().is_some());
    }

    #[test]
    fn every_bundled_file_is_in_the_repository_with_its_license_listed() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/fonts");
        let notice = std::fs::read_to_string(format!("{dir}/README.md")).unwrap();
        for font in &BUNDLED_FONTS {
            assert!(std::path::Path::new(&format!("{dir}/{}", font.file)).is_file());
            assert!(
                notice.contains(&format!("`{}`", font.file)),
                "{}",
                font.file
            );
        }
    }
}
