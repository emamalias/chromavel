//! References to content-addressed assets (SPEC-ENG-001 section 6).
//!
//! The bytes live outside the document, with the host; the document holds one
//! [`AssetRef`] per asset that a node uses, with the original file name and,
//! for images, their [`ImageMeta`] (SPEC-AST-001).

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

#[cfg(feature = "schema")]
impl schemars::JsonSchema for AssetHash {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "AssetHash".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "description": "SHA-256 of the asset's bytes.",
            "type": "string",
            "pattern": "^[0-9a-f]{64}$"
        })
    }
}

impl Serialize for AssetHash {
    /// As 64 lowercase hexadecimal characters.
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl std::str::FromStr for AssetHash {
    type Err = InvalidHash;

    /// Parses 64 lowercase hexadecimal characters.
    fn from_str(text: &str) -> Result<Self, InvalidHash> {
        if text.len() != 64 || !text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
            return Err(InvalidHash);
        }
        let mut bytes = [0; 32];
        for (i, byte) in bytes.iter_mut().enumerate() {
            let pair = text.get(2 * i..2 * i + 2).ok_or(InvalidHash)?;
            *byte = u8::from_str_radix(pair, 16).map_err(|_| InvalidHash)?;
        }
        Ok(Self(bytes))
    }
}

/// Text that is not 64 lowercase hexadecimal characters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidHash;

impl fmt::Display for InvalidHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("expected 64 lowercase hexadecimal characters")
    }
}

impl std::error::Error for InvalidHash {}

impl<'de> Deserialize<'de> for AssetHash {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        text.parse().map_err(serde::de::Error::custom)
    }
}

/// What the document knows about one asset.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AssetRef {
    hash: AssetHash,
    pub(crate) media_type: String,
    byte_length: u64,
    /// Original file name, informational (SPEC-AST-001, M2.5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) name: Option<String>,
    /// Image metadata, for image assets (SPEC-AST-001, M2.5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    image: Option<ImageMeta>,
}

impl AssetRef {
    /// A reference to the asset with this hash, media type and size in bytes.
    #[must_use]
    pub fn new(hash: AssetHash, media_type: impl Into<String>, byte_length: u64) -> Self {
        Self {
            hash,
            media_type: media_type.into(),
            byte_length,
            name: None,
            image: None,
        }
    }

    /// The same reference with the original file name.
    #[must_use]
    pub fn with_name(self, name: impl Into<String>) -> Self {
        Self {
            name: Some(name.into()),
            ..self
        }
    }

    /// The same reference with image metadata.
    #[must_use]
    pub fn with_image(self, image: ImageMeta) -> Self {
        Self {
            image: Some(image),
            ..self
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

    /// Original file name, if known.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// Image metadata, for image assets.
    #[must_use]
    pub fn image(&self) -> Option<&ImageMeta> {
        self.image.as_ref()
    }
}

/// What an image asset looks like once decoded (SPEC-AST-001 section 6).
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImageMeta {
    /// Width in pixels, after the EXIF orientation is applied.
    pub width: u32,
    /// Height in pixels, after the EXIF orientation is applied.
    pub height: u32,
    /// Whether the pixels carry an alpha channel.
    pub has_alpha: bool,
    /// The EXIF orientation applied, 1 – 8; 1 is upright.
    pub orientation: u8,
    /// Whether the file embeds a color profile; informational until color
    /// management exists.
    pub has_color_profile: bool,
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
        assert_eq!(text.parse(), Ok(AssetHash::from_bytes(bytes)));
        assert_eq!("00".parse::<AssetHash>(), Err(InvalidHash));
        assert_eq!(text.to_uppercase().parse::<AssetHash>(), Err(InvalidHash));
    }

    #[test]
    fn asset_ref_keeps_its_fields() {
        let hash = AssetHash::from_bytes([7; 32]);
        let asset = AssetRef::new(hash, "image/png", 1024);
        assert_eq!(
            (asset.hash(), asset.media_type(), asset.byte_length()),
            (hash, "image/png", 1024)
        );
        assert_eq!((asset.name(), asset.image()), (None, None));
    }

    #[test]
    fn name_and_image_are_optional_on_the_wire() {
        let hash = AssetHash::from_bytes([7; 32]);
        let plain = AssetRef::new(hash, "image/png", 3);
        let text = serde_json::to_string(&plain).unwrap_or_default();
        assert!(
            !text.contains("name") && !text.contains("image\""),
            "{text}"
        );
        let full = plain.clone().with_name("cat.png").with_image(ImageMeta {
            width: 4,
            height: 2,
            has_alpha: true,
            orientation: 6,
            has_color_profile: false,
        });
        let text = serde_json::to_string(&full).unwrap_or_default();
        assert_eq!(serde_json::from_str::<AssetRef>(&text).ok(), Some(full));
        // A reference written before M2.5 still reads.
        let old = format!(r#"{{"hash":"{hash}","media_type":"image/png","byte_length":3}}"#);
        assert_eq!(serde_json::from_str::<AssetRef>(&old).ok(), Some(plain));
    }
}
