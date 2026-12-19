//! Chromavel imaging (SPEC-AST-001): asset hashing, format sniffing, header
//! probing with limits, and decoding to premultiplied RGBA8 with the EXIF
//! orientation applied, a working-size downscale and the full mip chain; and
//! the encoding of rendered pictures: the clipboard's PNG (SPEC-EDT-008 TR-10)
//! and the PNG and JPEG files of an export (SPEC-EXP-001).
//!
//! Every function takes untrusted bytes and returns an [`ImageError`] instead
//! of panicking; declared dimensions are checked before anything is
//! allocated for pixels ([`Limits`]). Hosts run these functions in jobs, off
//! the engine thread.

mod decode;
mod encode;
mod error;
mod mips;
mod probe;
mod sniff;

pub use decode::{DecodedImage, decode};
pub use encode::{
    EncodeError, JpegOptions, PngCompression, PngOptions, encode_jpeg_image, encode_png,
    encode_png_image,
};
pub use error::ImageError;
pub use mips::{level_count, level_size};
pub use probe::{Probe, probe};
pub use sniff::{MediaType, sniff};

use chromavel_core::AssetHash;
use sha2::{Digest, Sha256};

/// The SHA-256 of `bytes`, which identifies them as an asset (FR-1).
#[must_use]
pub fn hash(bytes: &[u8]) -> AssetHash {
    AssetHash::from_bytes(Sha256::digest(bytes).into())
}

/// Limits on untrusted images (SPEC-AST-001 TR-3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// Largest file accepted, in bytes.
    pub max_file_bytes: u64,
    /// Largest declared width or height accepted, in pixels.
    pub max_side: u32,
    /// Largest declared pixel count accepted.
    pub max_pixels: u64,
    /// Largest allocation a decoder may make, in bytes.
    pub max_alloc: u64,
}

impl Limits {
    /// Longest side of the working copy, unless the device allows less (FR-6).
    pub const WORKING_DIMENSION: u32 = 8_192;
}

impl Default for Limits {
    /// 100 MB files; 30,000 px per side and 250 MP; 1 GiB decoder allocations.
    fn default() -> Self {
        Self {
            max_file_bytes: 100_000_000,
            max_side: 30_000,
            max_pixels: 250_000_000,
            max_alloc: 1 << 30,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn t1_hashes_match_known_vectors() {
        assert_eq!(
            hash(b"").to_string(),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            hash(b"abc").to_string(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
