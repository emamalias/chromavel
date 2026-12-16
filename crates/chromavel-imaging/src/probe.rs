//! Header probing with limits (SPEC-AST-001 FR-5, FR-7): what an image is
//! before any pixels are decoded.

use std::io::Cursor;

use chromavel_core::{AssetHash, ImageMeta};
use image::metadata::Orientation;
use image::{ImageDecoder, codecs};

use crate::{ImageError, Limits, MediaType, hash, sniff};

/// What the import job learns about an image (SPEC-AST-001 section 6).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Probe {
    /// Hash of the bytes.
    pub hash: AssetHash,
    /// The sniffed format.
    pub media_type: MediaType,
    /// Size of the bytes.
    pub byte_length: u64,
    /// Oriented dimensions, alpha, orientation and profile.
    pub meta: ImageMeta,
    /// An animated GIF or WebP; only the first frame is used.
    pub animated: bool,
    /// A CMYK JPEG, converted to RGB on decode.
    pub cmyk: bool,
}

/// Probes `bytes`: size limit, format by content, declared dimensions against
/// `limits`, orientation, alpha and color profile; then the hash. Decodes no
/// pixels.
///
/// # Errors
///
/// [`ImageError::TooLarge`] over the file or dimension limits,
/// [`ImageError::UnsupportedFormat`] for content that is not a supported
/// image, [`ImageError::DecodeFailed`] for an unreadable header.
pub fn probe(bytes: &[u8], limits: &Limits) -> Result<Probe, ImageError> {
    let (media_type, mut decoder) = open(bytes, limits)?;
    let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let (width, height) = decoder.dimensions();
    let has_color_profile = decoder.icc_profile().ok().flatten().is_some();
    let has_alpha = decoder.color_type().has_alpha();
    let exif = orientation.to_exif();
    let (width, height) = if (5..=8).contains(&exif) {
        (height, width)
    } else {
        (width, height)
    };
    Ok(Probe {
        hash: hash(bytes),
        media_type,
        byte_length: bytes.len() as u64,
        meta: ImageMeta {
            width,
            height,
            has_alpha,
            orientation: exif,
            has_color_profile,
        },
        animated: match media_type {
            MediaType::Gif => gif_frames(bytes, 2) > 1,
            MediaType::Webp => webp_animated(bytes),
            MediaType::Png | MediaType::Jpeg => false,
        },
        cmyk: media_type == MediaType::Jpeg && jpeg_components(bytes) == Some(4),
    })
}

/// A decoder for `bytes` whose declared dimensions are within `limits`, with
/// the decoder's own limits set.
pub(crate) fn open<'a>(
    bytes: &'a [u8],
    limits: &Limits,
) -> Result<(MediaType, Box<dyn ImageDecoder + 'a>), ImageError> {
    if bytes.len() as u64 > limits.max_file_bytes {
        return Err(ImageError::TooLarge(format!(
            "{} bytes, limit {}",
            bytes.len(),
            limits.max_file_bytes
        )));
    }
    let media_type = sniff(bytes)
        .ok_or_else(|| ImageError::UnsupportedFormat("unknown signature".to_owned()))?;
    let reader = Cursor::new(bytes);
    let mut decoder: Box<dyn ImageDecoder + 'a> = match media_type {
        MediaType::Png => Box::new(codecs::png::PngDecoder::new(reader)?),
        MediaType::Jpeg => Box::new(codecs::jpeg::JpegDecoder::new(reader)?),
        MediaType::Webp => Box::new(codecs::webp::WebPDecoder::new(reader)?),
        MediaType::Gif => Box::new(codecs::gif::GifDecoder::new(reader)?),
    };
    let (width, height) = decoder.dimensions();
    if width == 0 || height == 0 {
        return Err(ImageError::DecodeFailed(format!(
            "empty image {width} × {height}"
        )));
    }
    if width > limits.max_side
        || height > limits.max_side
        || u64::from(width) * u64::from(height) > limits.max_pixels
    {
        return Err(ImageError::TooLarge(format!(
            "{width} × {height} px, limits {} px per side and {} px",
            limits.max_side, limits.max_pixels
        )));
    }
    let mut decoder_limits = image::Limits::no_limits();
    decoder_limits.max_image_width = Some(limits.max_side);
    decoder_limits.max_image_height = Some(limits.max_side);
    decoder_limits.max_alloc = Some(limits.max_alloc);
    decoder.set_limits(decoder_limits)?;
    Ok((media_type, decoder))
}

/// Number of frames of a GIF, counting no further than `stop`; a scan of the
/// block structure that decodes nothing.
fn gif_frames(bytes: &[u8], stop: usize) -> usize {
    fn table_bytes(flags: u8) -> usize {
        if flags & 0x80 == 0 {
            0
        } else {
            3 << ((flags & 0x07) + 1)
        }
    }
    fn skip_sub_blocks(bytes: &[u8], mut pos: usize) -> Option<usize> {
        loop {
            let length = usize::from(*bytes.get(pos)?);
            pos += 1;
            if length == 0 {
                return Some(pos);
            }
            pos += length;
        }
    }
    let Some(&flags) = bytes.get(10) else {
        return 0;
    };
    let mut pos = 13 + table_bytes(flags);
    let mut frames = 0;
    while frames < stop {
        let next = match bytes.get(pos) {
            Some(0x21) => skip_sub_blocks(bytes, pos + 2),
            Some(0x2C) => {
                frames += 1;
                match bytes.get(pos + 9) {
                    Some(&local) => skip_sub_blocks(bytes, pos + 11 + table_bytes(local)),
                    None => None,
                }
            }
            _ => None,
        };
        match next {
            Some(next) => pos = next,
            None => break,
        }
    }
    frames
}

/// Whether a WebP declares animation in its extended header.
fn webp_animated(bytes: &[u8]) -> bool {
    bytes.get(12..16) == Some(b"VP8X") && bytes.get(20).is_some_and(|flags| flags & 0x02 != 0)
}

/// Number of color components a JPEG's frame header declares.
fn jpeg_components(bytes: &[u8]) -> Option<u8> {
    let mut pos = 2;
    loop {
        if *bytes.get(pos)? != 0xFF {
            return None;
        }
        let marker = *bytes.get(pos + 1)?;
        pos += 2;
        match marker {
            0xFF => pos -= 1,
            0x01 | 0xD0..=0xD7 => {}
            0xD9 | 0xDA => return None,
            _ => {
                let length =
                    usize::from(u16::from_be_bytes([*bytes.get(pos)?, *bytes.get(pos + 1)?]));
                if matches!(marker, 0xC0..=0xCF) && !matches!(marker, 0xC4 | 0xC8 | 0xCC) {
                    return bytes.get(pos + 7).copied();
                }
                if length < 2 {
                    return None;
                }
                pos += length;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scanners_stop_on_truncated_input() {
        assert_eq!(gif_frames(b"GIF89a", 2), 0);
        assert_eq!(gif_frames(&[0; 13], 2), 0);
        assert!(!webp_animated(b"RIFF\0\0\0\0WEBPVP8X"));
        assert_eq!(jpeg_components(&[0xFF, 0xD8, 0xFF]), None);
        assert_eq!(jpeg_components(&[0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x01]), None);
    }

    #[test]
    fn cmyk_frame_headers_are_found_past_other_segments() {
        // SOI, APP0 of 4 bytes, fill byte, SOF2 with 4 components.
        let jpeg = [
            0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x04, 0xAA, 0xBB, 0xFF, 0xFF, 0xC2, 0x00, 0x14, 8, 0, 16,
            0, 16, 4,
        ];
        assert_eq!(jpeg_components(&jpeg), Some(4));
        let rgb = [0xFF, 0xD8, 0xFF, 0xC0, 0x00, 0x11, 8, 0, 16, 0, 16, 3];
        assert_eq!(jpeg_components(&rgb), Some(3));
        // A Huffman table (C4) is not a frame header.
        let dht = [
            0xFF, 0xD8, 0xFF, 0xC4, 0x00, 0x02, 0xFF, 0xC0, 0x00, 0x11, 8, 0, 1, 0, 1, 1,
        ];
        assert_eq!(jpeg_components(&dht), Some(1));
    }
}
