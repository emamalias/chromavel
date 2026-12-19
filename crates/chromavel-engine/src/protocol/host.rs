//! Host requests (SPEC-ENG-003 envelope; SPEC-AST-001 section 6, SPEC-TYP-001
//! section 5, ADR-023):
//! work the engine asks of its host, and the host's replies.

use chromavel_core::{AssetHash, ImageMeta};
use serde::{Deserialize, Serialize};

use std::collections::BTreeMap;

use super::{EngineError, ParamValue};

/// Correlates a host request with its reply. Chosen by the engine.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct HostRequestId(pub u32);

/// Work the engine asks of the host, answered by one [`HostReply`].
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum HostRequest {
    /// Run a job, off the engine thread where the host can.
    Job {
        /// The job.
        job: Job,
    },
    /// Load a bundled font file (SPEC-TYP-001 section 5), at its first use;
    /// answered by [`HostReply::Font`] or [`HostReply::Failed`].
    LoadFont {
        /// The file name, one of the bundled set's, such as `Inter-Variable.ttf`.
        file: String,
    },
}

/// A job (SPEC-AST-001 section 5, "Jobs").
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all_fields = "camelCase")]
pub enum Job {
    /// Hash, probe, decode and store imported bytes; answered by
    /// [`HostReply::Imported`] or [`HostReply::Failed`]. Decoding at import
    /// rejects corrupt files before a node exists (FR-13) and gives the first
    /// texture without a second decode.
    ImportAsset {
        /// The file's bytes.
        #[serde(with = "serde_bytes")]
        #[cfg_attr(test, ts(type = "Uint8Array"))]
        bytes: Vec<u8>,
        /// Longest side of the decoded pixels.
        max_dimension: u32,
    },
    /// Decode a stored image; answered by [`HostReply::Decoded`] or
    /// [`HostReply::Failed`] (`asset.missing` when the store lacks it).
    DecodeImage {
        /// The asset.
        hash: AssetHash,
        /// Longest side of the result in pixels.
        max_dimension: u32,
    },
    /// Which of these assets the store holds (SPEC-EDT-008 FR-11); answered
    /// by [`HostReply::AssetsChecked`] or [`HostReply::Failed`].
    CheckAssets {
        /// The assets asked about.
        hashes: Vec<AssetHash>,
    },
    /// Encode an export's pixels as a file (SPEC-EXP-001 FR-23); answered by
    /// [`HostReply::Encoded`] or [`HostReply::Failed`] (`export.encode_failed`,
    /// `export.out_of_memory`).
    EncodeImage {
        /// Width in pixels.
        width: u32,
        /// Height in pixels.
        height: u32,
        /// RGBA8, premultiplied, rows top to bottom without padding:
        /// `width × height × 4` bytes.
        #[serde(with = "serde_bytes")]
        #[cfg_attr(test, ts(type = "Uint8Array"))]
        pixels: Vec<u8>,
        /// The exporter's ID.
        format: String,
        /// Its options, every one given.
        options: BTreeMap<String, ParamValue>,
    },
}

/// The host's answer to a [`HostRequest`].
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum HostReply {
    /// `ImportAsset` succeeded: the bytes are in the store.
    Imported {
        /// What the probe found.
        asset: ImportedAsset,
        /// The decoded pixels.
        image: DecodedPixels,
    },
    /// `DecodeImage` succeeded.
    Decoded {
        /// The pixels.
        image: DecodedPixels,
    },
    /// `LoadFont` succeeded.
    Font {
        /// The font file's bytes.
        #[serde(with = "serde_bytes")]
        #[cfg_attr(test, ts(type = "Uint8Array"))]
        bytes: Vec<u8>,
    },
    /// `CheckAssets` succeeded.
    AssetsChecked {
        /// The asked assets the store holds.
        present: Vec<AssetHash>,
    },
    /// `EncodeImage` succeeded.
    Encoded {
        /// The file's bytes.
        #[serde(with = "serde_bytes")]
        #[cfg_attr(test, ts(type = "Uint8Array"))]
        bytes: Vec<u8>,
    },
    /// The request failed.
    Failed {
        /// Why, with an `asset.*` code.
        error: EngineError,
    },
}

/// A probed and stored asset (`chromavel_imaging::Probe` on the wire).
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedAsset {
    /// Hash of the bytes.
    pub hash: AssetHash,
    /// Sniffed media type, such as `image/png`.
    pub media_type: String,
    /// Size of the bytes.
    #[cfg_attr(test, ts(type = "number"))]
    pub byte_length: u64,
    /// Oriented size, alpha, orientation and profile.
    pub image: ImageMeta,
    /// An animated GIF or WebP.
    pub animated: bool,
    /// A CMYK JPEG.
    pub cmyk: bool,
}

/// A decoded image (`chromavel_imaging::DecodedImage` on the wire).
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DecodedPixels {
    /// Width of level 0.
    pub width: u32,
    /// Height of level 0.
    pub height: u32,
    /// Number of mip levels.
    pub levels: u32,
    /// Premultiplied RGBA8, all levels concatenated from level 0.
    #[serde(with = "serde_bytes")]
    #[cfg_attr(test, ts(type = "Uint8Array"))]
    pub pixels: Vec<u8>,
    /// The oriented size before the downscale to the working limit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub downscaled_from: Option<[u32; 2]>,
}
