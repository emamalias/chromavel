//! Migrations of `document.json` from one format version to the next
//! (SPEC-ENG-004 FR-7). They work on the JSON tree, so old shapes never need
//! Rust types.

use std::collections::BTreeMap;
use std::fmt;

use serde_json::Value;

use crate::FORMAT_VERSION;
use crate::error::FormatError;

/// Why a migration could not convert a document.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct MigrationError(pub String);

/// Converts `document.json` from one format version to the next.
pub trait Migration: fmt::Debug + Send + Sync {
    /// Rewrites `document`, of version N, as version N + 1.
    ///
    /// # Errors
    ///
    /// When the document cannot be converted.
    fn migrate(&self, document: &mut Value) -> Result<(), MigrationError>;
}

/// The migrations by the version they start from.
#[derive(Debug, Default)]
pub struct Migrations {
    by_version: BTreeMap<u32, Box<dyn Migration>>,
}

impl Migrations {
    /// The migrations this build ships: none yet, as version 1 is the first.
    #[must_use]
    pub fn builtin() -> Self {
        Self::default()
    }

    /// The same registry with `migration` from `version` to `version + 1`,
    /// replacing any other from that version.
    #[must_use]
    pub fn with(mut self, version: u32, migration: Box<dyn Migration>) -> Self {
        self.by_version.insert(version, migration);
        self
    }

    /// Migrates `document` from `version` to [`FORMAT_VERSION`] in sequence and
    /// returns the versions migrated from.
    ///
    /// # Errors
    ///
    /// [`FormatError::TooNew`] for a version newer than this build reads, and
    /// [`FormatError::MigrationFailed`] when a migration fails or is missing.
    pub fn run(&self, document: &mut Value, version: u32) -> Result<Vec<u32>, FormatError> {
        if version > FORMAT_VERSION {
            return Err(FormatError::TooNew {
                file: version,
                supported: FORMAT_VERSION,
            });
        }
        let mut applied = Vec::new();
        for from in version..FORMAT_VERSION {
            let Some(migration) = self.by_version.get(&from) else {
                return Err(FormatError::MigrationFailed {
                    version: from,
                    message: "no migration from this version".into(),
                });
            };
            migration
                .migrate(document)
                .map_err(|error| FormatError::MigrationFailed {
                    version: from,
                    message: error.0,
                })?;
            applied.push(from);
        }
        Ok(applied)
    }
}
