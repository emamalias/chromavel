//! Decoding (SPEC-AST-001 checklist step 3): one function for every format,
//! with orientation, premultiplication, downscale and the mip chain.

use image::DynamicImage;
use image::imageops::{self, FilterType};
use image::metadata::Orientation;

use crate::mips::{chain, level_size};
use crate::probe::open;
use crate::{ImageError, Limits};

/// A decoded image, ready for upload (SPEC-AST-001 section 6).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecodedImage {
    /// Width of level 0, after orientation and downscale.
    pub width: u32,
    /// Height of level 0.
    pub height: u32,
    /// Number of mip levels, down to 1 × 1.
    pub levels: u32,
    /// Premultiplied RGBA8, rows top to bottom, all levels concatenated from
    /// level 0.
    pub pixels: Vec<u8>,
    /// The oriented size before the downscale to the working limit, if any.
    pub downscaled_from: Option<(u32, u32)>,
}

impl DecodedImage {
    /// Size and pixels of mip `level`.
    #[must_use]
    pub fn level(&self, level: u32) -> Option<(u32, u32, &[u8])> {
        if level >= self.levels {
            return None;
        }
        let mut offset = 0;
        for above in 0..level {
            let (w, h) = level_size(self.width, self.height, above);
            offset += w as usize * h as usize * 4;
        }
        let (w, h) = level_size(self.width, self.height, level);
        let bytes = self
            .pixels
            .get(offset..offset + w as usize * h as usize * 4)?;
        Some((w, h, bytes))
    }
}

/// Decodes `bytes` upright, premultiplied, with the longest side at most
/// `max_dimension` (at least 1), and builds the mip chain.
///
/// # Errors
///
/// As [`crate::probe`], and [`ImageError::DecodeFailed`] for corrupt or
/// truncated pixel data or a decoder allocation over the limit.
pub fn decode(
    bytes: &[u8],
    max_dimension: u32,
    limits: &Limits,
) -> Result<DecodedImage, ImageError> {
    let (_, mut decoder) = open(bytes, limits)?;
    let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let mut image = DynamicImage::from_decoder(decoder)?;
    image.apply_orientation(orientation);
    let mut rgba = image.into_rgba8();
    premultiply(&mut rgba);
    let (width, height) = rgba.dimensions();
    let max_dimension = max_dimension.max(1);
    let longest = width.max(height);
    let (rgba, downscaled_from) = if longest > max_dimension {
        let scale = |side: u32| -> u32 {
            let scaled = u64::from(side) * u64::from(max_dimension) / u64::from(longest);
            u32::try_from(scaled).unwrap_or(max_dimension).max(1)
        };
        // A filter with non-negative weights keeps premultiplied pixels valid.
        let resized = imageops::resize(&rgba, scale(width), scale(height), FilterType::Triangle);
        (resized, Some((width, height)))
    } else {
        (rgba, None)
    };
    let (width, height) = rgba.dimensions();
    let (pixels, levels) = chain(rgba.into_raw(), width, height);
    Ok(DecodedImage {
        width,
        height,
        levels,
        pixels,
        downscaled_from,
    })
}

fn premultiply(image: &mut image::RgbaImage) {
    for pixel in image.pixels_mut() {
        let alpha = u16::from(pixel[3]);
        if alpha == 255 {
            continue;
        }
        for channel in &mut pixel.0[..3] {
            // At most 255 · 255 / 255.
            #[expect(
                clippy::cast_possible_truncation,
                reason = "(255 × 255 + 127) / 255 fits a byte"
            )]
            let value = ((u16::from(*channel) * alpha + 127) / 255) as u8;
            *channel = value;
        }
    }
}
