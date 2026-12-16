//! References to content-addressed assets (SPEC-ENG-001 section 6).
//!
//! The bytes live outside the document, with the host; the document holds one
//! [`AssetRef`] per asset that a node uses. SPEC-AST-001 adds the original file
//! name and image metadata in M2.5.

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// SHA-256 of an asset's bytes, which identifies it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(as = "String"))]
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

impl Serialize for AssetHash {
    /// As 64 lowercase hexadecimal characters.
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for AssetHash {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        let invalid = || serde::de::Error::custom("expected 64 lowercase hexadecimal characters");
        if text.len() != 64 || !text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
            return Err(invalid());
        }
        let mut bytes = [0; 32];
        for (i, byte) in bytes.iter_mut().enumerate() {
            let pair = text.get(2 * i..2 * i + 2).ok_or_else(invalid)?;
            *byte = u8::from_str_radix(pair, 16).map_err(|_| invalid())?;
        }
        Ok(Self(bytes))
    }
}

/// What the document knows about one asset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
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
