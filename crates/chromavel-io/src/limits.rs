//! Limits on untrusted project files (SPEC-ENG-004 TR-1).

/// Limits checked while reading, before memory grows with untrusted values
/// (FR-9). The defaults are those of TR-1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Most entries an archive may hold.
    pub max_entries: usize,
    /// Largest `document.json`, uncompressed, in bytes.
    pub max_document_bytes: u64,
    /// Largest `manifest.json`, uncompressed, in bytes.
    pub max_manifest_bytes: u64,
    /// Largest single asset or thumbnail, uncompressed, in bytes.
    pub max_asset_bytes: u64,
    /// Most bytes read from all entries together, uncompressed.
    pub max_total_bytes: u64,
    /// Largest ratio of uncompressed to compressed size of an entry, checked
    /// once an entry exceeds [`Self::ratio_floor`] bytes.
    pub max_ratio: u64,
    /// Uncompressed size below which the ratio is not checked: small, highly
    /// repetitive entries such as indentation compress beyond any ratio.
    pub ratio_floor: u64,
    /// Deepest nesting of JSON arrays and objects.
    pub max_json_depth: usize,
    /// Limits of the document model: node depth and count.
    pub document: chromavel_core::Limits,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_entries: 10_000,
            max_document_bytes: 64 << 20,
            max_manifest_bytes: 1 << 20,
            max_asset_bytes: 256 << 20,
            max_total_bytes: 4 << 30,
            max_ratio: 200,
            ratio_floor: 1 << 20,
            max_json_depth: 192,
            document: chromavel_core::Limits::default(),
        }
    }
}
