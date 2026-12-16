//! The error codes of SPEC-ENG-004 section 7.

use chromavel_core::{SchemaError, Violation};

/// Why a project file or a `document.json` could not be read.
#[derive(Debug, thiserror::Error)]
pub enum FormatError {
    /// Not a ZIP archive, or its manifest is missing or names another format.
    #[error("format.not_a_project: {0}")]
    NotAProject(String),
    /// The file's format version is newer than this build reads.
    #[error(
        "format.too_new: the file has format version {file}; this version reads up to {supported}"
    )]
    TooNew {
        /// The file's version.
        file: u32,
        /// The newest version this build reads.
        supported: u32,
    },
    /// Invalid JSON or archive structure.
    #[error("format.corrupt: {0}")]
    Corrupt(String),
    /// A limit of TR-1 was exceeded.
    #[error("format.limit_exceeded: {limit} (at most {max})")]
    LimitExceeded {
        /// Which limit, as named in [`crate::Limits`], such as `max_document_bytes`.
        limit: &'static str,
        /// Its value.
        max: u64,
    },
    /// The migrated document is malformed or breaks invariants.
    #[error("format.invalid_document: {0}")]
    InvalidDocument(InvalidDocument),
    /// A migration failed, or none exists, from this version.
    #[error("format.migration_failed: from version {version}: {message}")]
    MigrationFailed {
        /// The version the failing migration starts from.
        version: u32,
        /// What went wrong; not localized.
        message: String,
    },
}

impl FormatError {
    /// The stable error code, such as `format.too_new`.
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::NotAProject(_) => "format.not_a_project",
            Self::TooNew { .. } => "format.too_new",
            Self::Corrupt(_) => "format.corrupt",
            Self::LimitExceeded { .. } => "format.limit_exceeded",
            Self::InvalidDocument(_) => "format.invalid_document",
            Self::MigrationFailed { .. } => "format.migration_failed",
        }
    }
}

/// How a migrated document is invalid.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum InvalidDocument {
    /// A member is missing or malformed, or nodes exceed the model's limits.
    #[error("{0}")]
    Schema(SchemaError),
    /// Invariants of SPEC-ENG-001 are broken.
    #[error("{} violation(s), first: {}", .0.len(), .0.first().map(ToString::to_string).unwrap_or_default())]
    Violations(Vec<Violation>),
}
