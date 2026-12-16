//! What loading noticed (SPEC-ENG-004 section 7, `LoadReport`).

use chromavel_core::{AssetHash, DecodeReport, NodeId, Subject};

/// What a load noticed. A clean report says the file was current and complete.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LoadReport {
    /// The file's format version.
    pub source_version: u32,
    /// The versions migrated from, in order.
    pub migrations: Vec<u32>,
    /// Nodes of kinds this build does not know, with their tag.
    pub unknown_kinds: Vec<(NodeId, String)>,
    /// Members this build does not know, kept for saving.
    pub unknown_members: Vec<(Subject, String)>,
    /// Cosmetic values that were out of range and were clamped.
    pub clamped: Vec<(NodeId, &'static str)>,
    /// Referenced assets the archive does not hold.
    pub missing_assets: Vec<AssetHash>,
    /// Referenced assets whose bytes do not match their hash
    /// (`format.asset_hash_mismatch`) or could not be read; treated as missing.
    pub damaged_assets: Vec<AssetHash>,
    /// Font families the document uses that are not available; filled in by
    /// whoever knows the fonts (the session or the CLI).
    pub missing_fonts: Vec<String>,
    /// Entries ignored: names outside the format, including path traversal.
    pub ignored_entries: Vec<String>,
}

impl LoadReport {
    pub(crate) fn new(source_version: u32, migrations: Vec<u32>, decoded: DecodeReport) -> Self {
        Self {
            source_version,
            migrations,
            unknown_kinds: decoded.unknown_kinds,
            unknown_members: decoded.unknown_members,
            clamped: decoded.clamped,
            ..Self::default()
        }
    }

    /// Whether there is nothing to tell the user: no migration, no unknown or
    /// clamped data, nothing missing, damaged or ignored.
    #[must_use]
    pub fn is_clean(&self) -> bool {
        self.migrations.is_empty()
            && self.unknown_kinds.is_empty()
            && self.unknown_members.is_empty()
            && self.clamped.is_empty()
            && self.missing_assets.is_empty()
            && self.damaged_assets.is_empty()
            && self.missing_fonts.is_empty()
            && self.ignored_entries.is_empty()
    }
}
