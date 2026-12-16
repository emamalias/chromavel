//! Renderer errors and their bridge codes (SPEC-RND-001 section 7).

use std::fmt;

/// Why rendering failed. [`RenderError::code`] gives the bridge error code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RenderError {
    /// No adapter for the requested backends, a required capability is missing, or the
    /// surface could not be created.
    Unavailable(String),
    /// The device was lost; the GPU state must be rebuilt.
    DeviceLost(String),
    /// A GPU validation error or a failed surface.
    Gpu(String),
    /// The requested target exceeds the device's limits even with tiling.
    TargetTooLarge(String),
    /// An allocation failed after cache eviction.
    OutOfMemory(String),
}

impl RenderError {
    /// The bridge error code (SPEC-ENG-003, "Errors"; SPEC-RND-001 section 7).
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::Unavailable(_) => "gpu.unavailable",
            Self::DeviceLost(_) => "gpu.device_lost",
            Self::Gpu(_) => "gpu.error",
            Self::TargetTooLarge(_) => "render.target_too_large",
            Self::OutOfMemory(_) => "render.out_of_memory",
        }
    }

    /// Developer detail.
    #[must_use]
    pub fn detail(&self) -> &str {
        match self {
            Self::Unavailable(detail)
            | Self::DeviceLost(detail)
            | Self::Gpu(detail)
            | Self::TargetTooLarge(detail)
            | Self::OutOfMemory(detail) => detail,
        }
    }
}

impl fmt::Display for RenderError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.code(), self.detail())
    }
}

impl std::error::Error for RenderError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_stable() {
        let cases = [
            (RenderError::Unavailable(String::new()), "gpu.unavailable"),
            (RenderError::DeviceLost(String::new()), "gpu.device_lost"),
            (RenderError::Gpu(String::new()), "gpu.error"),
            (
                RenderError::TargetTooLarge(String::new()),
                "render.target_too_large",
            ),
            (
                RenderError::OutOfMemory(String::new()),
                "render.out_of_memory",
            ),
        ];
        for (error, code) in cases {
            assert_eq!(error.code(), code);
        }
        assert_eq!(
            RenderError::Gpu("lost".to_owned()).to_string(),
            "gpu.error: lost"
        );
    }
}
