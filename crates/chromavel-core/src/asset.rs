//! References to content-addressed assets (SPEC-ENG-001 section 6).
//!
//! The bytes live outside the document, with the host; the document holds one
//! [`AssetRef`] per asset that a node uses. SPEC-AST-001 adds the original file
//! name and image metadata in M2.5.

use std::fmt;

/// SHA-256 of an asset's bytes, which identifies it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AssetHash([u8; 32]);

impl AssetHash {
    /// The hash with these bytes.
    #[must_use]
    pub const fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    /// The 32 bytes of the hash.
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

impl fmt::Display for AssetHash {
    /// Writes 64 lowercase hexadecimal characters.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|byte| write!(f, "{byte:02x}"))
    }
}

/// What the document knows about one asset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetRef {
    hash: AssetHash,
    pub(crate) media_type: String,
    byte_length: u64,
}

impl AssetRef {
    /// A reference to the asset with this hash, media type and size in bytes.
    #[must_use]
    pub fn new(hash: AssetHash, media_type: impl Into<String>, byte_length: u64) -> Self {
        Self {
            hash,
            media_type: media_type.into(),
            byte_length,
        }
    }

    /// Hash of the bytes.
    #[must_use]
    pub fn hash(&self) -> AssetHash {
        self.hash
    }

    /// Media type, such as `image/png`.
    #[must_use]
    pub fn media_type(&self) -> &str {
        &self.media_type
    }

    /// Size of the bytes.
    #[must_use]
    pub fn byte_length(&self) -> u64 {
        self.byte_length
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_displays_as_64_lowercase_hex_characters() {
        let mut bytes = [0u8; 32];
        bytes[0] = 0x3f;
        bytes[31] = 0xc1;
        let text = AssetHash::from_bytes(bytes).to_string();
        assert_eq!(text.len(), 64);
        assert!(text.starts_with("3f00"));
        assert!(text.ends_with("00c1"));
    }

    #[test]
    fn asset_ref_keeps_its_fields() {
        let hash = AssetHash::from_bytes([7; 32]);
        let asset = AssetRef::new(hash, "image/png", 1024);
        assert_eq!(
            (asset.hash(), asset.media_type(), asset.byte_length()),
            (hash, "image/png", 1024)
        );
    }
}
