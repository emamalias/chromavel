//! Why an image could not be imported or decoded (SPEC-AST-001 section 7).

/// An import or decode failure, with its stable error code.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ImageError {
    /// The content is not PNG, JPEG, WebP or GIF, or uses a variant the
    /// decoders do not support.
    #[error("asset.unsupported_format: {0}")]
    UnsupportedFormat(String),
    /// The file size or the declared dimensions exceed the limits.
    #[error("asset.too_large: {0}")]
    TooLarge(String),
    /// Corrupt or truncated data, or a decoder allocation over the limit.
    #[error("asset.decode_failed: {0}")]
    DecodeFailed(String),
}

impl ImageError {
    /// The error code of SPEC-AST-001.
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::UnsupportedFormat(_) => "asset.unsupported_format",
            Self::TooLarge(_) => "asset.too_large",
            Self::DecodeFailed(_) => "asset.decode_failed",
        }
    }

    /// The developer detail.
    #[must_use]
    pub fn detail(&self) -> &str {
        match self {
            Self::UnsupportedFormat(detail)
            | Self::TooLarge(detail)
            | Self::DecodeFailed(detail) => detail,
        }
    }
}

impl From<image::ImageError> for ImageError {
    fn from(error: image::ImageError) -> Self {
        match error {
            image::ImageError::Limits(_) => Self::TooLarge(error.to_string()),
            image::ImageError::Unsupported(_) => Self::UnsupportedFormat(error.to_string()),
            _ => Self::DecodeFailed(error.to_string()),
        }
    }
}
