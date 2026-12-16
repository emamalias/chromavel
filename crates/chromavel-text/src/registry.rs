//! The font registry (SPEC-TYP-001 FR-1, TR-4): faces registered from bytes, the
//! per-script fallback chain, and a revision that changes with every registration so
//! layouts know when to recompute (TR-2).

use std::sync::Arc;

use parley::fontique::{
    Blob, Collection, CollectionOptions, FallbackKey, FontStyle, GenericFamily, Script, SourceCache,
};
use parley::{FontContext, LayoutContext};

use crate::bundled::{BundledFont, Coverage};
use crate::error::TextError;

/// Where a font came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FontSource {
    /// A file of the bundled set.
    Bundled(&'static BundledFont),
    /// Bytes registered by the host (`RegisterFont`); assets and the catalog arrive in
    /// M5.6.
    Registered,
}

/// One registered face.
#[derive(Clone, Debug, PartialEq)]
pub struct FontFaceInfo {
    /// Family name, as the font declares it.
    pub family: String,
    /// Weights the face covers: one value, or a range for a variable font.
    pub weight: (u16, u16),
    /// Whether the face is italic or oblique.
    pub italic: bool,
    /// Width as a ratio of normal (1.0).
    pub stretch: f32,
    /// Where it came from.
    pub source: FontSource,
}

/// Limits on fonts (TR-4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FontLimits {
    /// Largest font file in bytes.
    pub max_bytes: usize,
}

impl Default for FontLimits {
    /// 30 MB per file.
    fn default() -> Self {
        Self {
            max_bytes: 30 * 1024 * 1024,
        }
    }
}

/// Registered fonts, with no access to system fonts (FR-1).
pub struct FontRegistry {
    fonts: FontContext,
    /// Parley's scratch space, reused between layouts.
    layouts: LayoutContext<()>,
    faces: Vec<FontFaceInfo>,
    revision: u64,
    limits: FontLimits,
}

impl std::fmt::Debug for FontRegistry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FontRegistry")
            .field("faces", &self.faces)
            .field("revision", &self.revision)
            .field("limits", &self.limits)
            .finish_non_exhaustive()
    }
}

impl Default for FontRegistry {
    fn default() -> Self {
        Self::new(FontLimits::default())
    }
}

/// A weight as the 100 – 900 scale's integer.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "clamped to 1 – 1000 first"
)]
fn weight(value: f32) -> u16 {
    value.round().clamp(1.0, 1000.0) as u16
}

impl FontRegistry {
    /// An empty registry with `limits`.
    #[must_use]
    pub fn new(limits: FontLimits) -> Self {
        Self {
            fonts: FontContext {
                collection: Collection::new(CollectionOptions {
                    shared: false,
                    system_fonts: false,
                }),
                source_cache: SourceCache::default(),
            },
            layouts: LayoutContext::new(),
            faces: Vec::new(),
            revision: 0,
            limits,
        }
    }

    /// Registers every face in `bytes`, one file of any number of faces. A bundled
    /// fallback joins the fallback chain of the scripts it covers, or of emoji.
    ///
    /// # Errors
    ///
    /// [`TextError::FontTooLarge`] beyond the limit; [`TextError::InvalidFont`] if no
    /// face can be read. Nothing is registered then.
    pub fn register(
        &mut self,
        bytes: Arc<Vec<u8>>,
        source: FontSource,
    ) -> Result<Vec<FontFaceInfo>, TextError> {
        if bytes.len() > self.limits.max_bytes {
            return Err(TextError::FontTooLarge {
                size: bytes.len(),
                limit: self.limits.max_bytes,
            });
        }
        let collection = &mut self.fonts.collection;
        let registered = collection.register_fonts(Blob::new(bytes), None);
        let mut faces = Vec::new();
        for (family, fonts) in &registered {
            let Some(name) = collection.family_name(*family).map(str::to_owned) else {
                continue;
            };
            for font in fonts {
                let range = font
                    .axes()
                    .iter()
                    .find(|axis| axis.tag == *b"wght")
                    .map_or_else(
                        || (font.weight().value(), font.weight().value()),
                        |axis| (axis.min, axis.max),
                    );
                // A damaged axis may declare its minimum above its maximum (TR-4).
                let (low, high) = (weight(range.0), weight(range.1));
                faces.push(FontFaceInfo {
                    family: name.clone(),
                    weight: (low.min(high), low.max(high)),
                    italic: font.style() != FontStyle::Normal,
                    stretch: font.width().ratio(),
                    source,
                });
            }
        }
        if faces.is_empty() {
            return Err(TextError::InvalidFont);
        }
        if let FontSource::Bundled(bundled) = source {
            let families = registered.iter().map(|(family, _)| *family);
            match bundled.coverage {
                Coverage::Family => {}
                Coverage::Scripts(scripts) => {
                    for script in scripts {
                        let script = Script::parse(script).unwrap_or(Script::UNKNOWN);
                        collection
                            .append_fallbacks(FallbackKey::new(script, None), families.clone());
                    }
                }
                Coverage::Emoji => {
                    collection.append_generic_families(GenericFamily::Emoji, families);
                }
            }
        }
        self.faces.extend(faces.iter().cloned());
        self.revision += 1;
        Ok(faces)
    }

    /// Every registered face, in registration order.
    #[must_use]
    pub fn faces(&self) -> &[FontFaceInfo] {
        &self.faces
    }

    /// Registered family names, sorted and without duplicates.
    #[must_use]
    pub fn families(&self) -> Vec<&str> {
        let mut families: Vec<&str> = self.faces.iter().map(|face| face.family.as_str()).collect();
        families.sort_unstable();
        families.dedup();
        families
    }

    /// Whether family `name` has a registered face, without regard to case.
    #[must_use]
    pub fn has_family(&self, name: &str) -> bool {
        self.faces
            .iter()
            .any(|face| face.family.eq_ignore_ascii_case(name))
    }

    /// Whether bundled file `file` is registered.
    #[must_use]
    pub fn has_bundled(&self, file: &str) -> bool {
        self.faces
            .iter()
            .any(|face| matches!(face.source, FontSource::Bundled(b) if b.file == file))
    }

    /// Changes with every registration.
    #[must_use]
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// The limits.
    #[must_use]
    pub fn limits(&self) -> FontLimits {
        self.limits
    }

    /// Parley's font and layout contexts, for layout.
    pub(crate) fn contexts(&mut self) -> (&mut FontContext, &mut LayoutContext<()>) {
        (&mut self.fonts, &mut self.layouts)
    }
}

#[cfg(test)]
mod tests;
