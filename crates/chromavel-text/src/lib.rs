//! Chromavel text (SPEC-TYP-001): fonts, shaping and layout on Parley and Skrifa
//! (ADR-010), behind this crate's own types.
//!
//! Fonts are registered from bytes only; the engine never reads system fonts (FR-1).
//! Font bytes are untrusted input: they are parsed by memory-safe code and refused
//! with a [`TextError`] rather than a panic (TR-4).

mod bundled;
pub mod edit;
mod error;
mod layout;
mod registry;
mod typesetter;

pub use bundled::{
    BUNDLED_FONTS, BundledFont, Coverage, DEFAULT_FAMILY, bundled, bundled_fallback, bundled_family,
};
pub use error::TextError;
pub use layout::{
    Affinity, FontHandle, GlyphRun, LineMetrics, PositionedGlyph, Substitution, TextLayout,
    check_offset, layout,
};
pub use registry::{FontFaceInfo, FontLimits, FontRegistry, FontSource};
pub use typesetter::{DocumentText, Typesetter};

#[cfg(feature = "text-spike")]
pub mod spike;
