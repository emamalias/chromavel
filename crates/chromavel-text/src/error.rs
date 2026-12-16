//! Errors of `chromavel-text`, with the codes of SPEC-TYP-001 section 7.

/// What can go wrong with fonts and text offsets.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum TextError {
    /// The bytes are not a font this crate can read.
    #[error("not a parseable font")]
    InvalidFont,
    /// The font file exceeds the size limit (TR-4).
    #[error("font of {size} bytes, limit {limit}")]
    FontTooLarge {
        /// Size of the bytes.
        size: usize,
        /// The limit.
        limit: usize,
    },
    /// A text offset outside the text or inside a grapheme cluster (TR-6).
    #[error("offset {offset} is not a grapheme boundary of a {len}-byte text")]
    InvalidOffset {
        /// The offset given.
        offset: usize,
        /// Length of the text in bytes.
        len: usize,
    },
}

impl TextError {
    /// The error code of SPEC-TYP-001 section 7.
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::InvalidFont => "font.invalid",
            Self::FontTooLarge { .. } => "font.too_large",
            Self::InvalidOffset { .. } => "text.invalid_offset",
        }
    }
}
