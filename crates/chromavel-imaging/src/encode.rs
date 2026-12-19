//! Encoding of rendered pictures: the PNG of the selection's picture on the
//! clipboard (SPEC-EDT-008 TR-10), and the PNG and JPEG files of an export
//! (SPEC-EXP-001 FR-3, FR-4, FR-8, FR-26, TR-6).
//!
//! Pictures arrive as the renderer reads them back: RGBA8, premultiplied,
//! gamma-encoded sRGB, rows top to bottom without padding. The export
//! encoders convert that buffer in place, so that no second buffer of its
//! size exists (SPEC-EXP-001 TR-5).

use image::ImageEncoder;
use image::codecs::png::PngEncoder;

/// Why a picture could not be encoded.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum EncodeError {
    /// The buffer does not hold exactly `width × height × 4` bytes, or a side
    /// is zero or too large for the format.
    #[error("the pixels do not match the size")]
    Size,
    /// The encoder could not reserve its memory.
    #[error("out of memory")]
    OutOfMemory,
    /// The encoder failed.
    #[error("{0}")]
    Encoder(String),
}

/// How hard the PNG encoder compresses (SPEC-EXP-001 FR-26).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PngCompression {
    /// Faster, larger files.
    Fast,
    /// The default.
    Balanced,
    /// Slower, smaller files.
    Small,
}

/// Options of [`encode_png_image`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PngOptions {
    /// How hard to compress.
    pub compression: PngCompression,
    /// Write RGBA even when every pixel is opaque (FR-3).
    pub keep_alpha: bool,
}

/// Options of [`encode_jpeg_image`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JpegOptions {
    /// 1 – 100; values outside are clamped to that range.
    pub quality: u8,
    /// The sRGB color what is not opaque is flattened onto.
    pub background: [u8; 3],
}

/// The number of bytes of a `width` × `height` RGBA8 picture, if it fits in
/// memory.
fn rgba_len(width: u32, height: u32) -> Option<usize> {
    usize::try_from(u128::from(width) * u128::from(height) * 4).ok()
}

/// Encodes a premultiplied RGBA8 picture of `width` × `height`, rows top to
/// bottom without padding, as an 8-bit straight-alpha RGBA PNG. `None` when
/// `rgba` does not hold exactly that many pixels or the encoder fails.
#[must_use]
pub fn encode_png(width: u32, height: u32, rgba: &[u8]) -> Option<Vec<u8>> {
    if rgba_len(width, height) != Some(rgba.len()) {
        return None;
    }
    let mut straight = rgba.to_vec();
    unpremultiply(&mut straight);
    let mut out = Vec::new();
    PngEncoder::new(&mut out)
        .write_image(&straight, width, height, image::ExtendedColorType::Rgba8)
        .ok()?;
    Some(out)
}

/// Encodes an export as an 8-bit, non-interlaced PNG (SPEC-EXP-001 FR-3, FR-8,
/// FR-26): straight alpha rounded by TR-6; RGB when `keep_alpha` is off and
/// every pixel is opaque, RGBA otherwise; an `sRGB` chunk with the perceptual
/// intent and no other metadata. Converts `pixels` in place.
///
/// # Errors
///
/// [`EncodeError::Size`] when `pixels` does not hold `width × height × 4`
/// bytes or a side is zero; [`EncodeError::OutOfMemory`] when the output
/// cannot be reserved; [`EncodeError::Encoder`] when the encoder fails.
pub fn encode_png_image(
    width: u32,
    height: u32,
    mut pixels: Vec<u8>,
    options: &PngOptions,
) -> Result<Vec<u8>, EncodeError> {
    if width == 0 || height == 0 || rgba_len(width, height) != Some(pixels.len()) {
        return Err(EncodeError::Size);
    }
    let opaque = pixels
        .as_chunks::<4>()
        .0
        .iter()
        .all(|pixel| pixel[3] == 255);
    let color = if opaque && !options.keep_alpha {
        // Opaque premultiplied pixels are their straight values: drop alpha.
        drop_alpha(&mut pixels);
        png::ColorType::Rgb
    } else {
        unpremultiply(&mut pixels);
        png::ColorType::Rgba
    };
    let mut out = Vec::new();
    out.try_reserve(pixels.len() / 4)
        .map_err(|_| EncodeError::OutOfMemory)?;
    let mut encoder = png::Encoder::new(&mut out, width, height);
    encoder.set_color(color);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
    encoder.set_compression(match options.compression {
        PngCompression::Fast => png::Compression::Fast,
        PngCompression::Balanced => png::Compression::Balanced,
        PngCompression::Small => png::Compression::High,
    });
    let failed = |error: png::EncodingError| EncodeError::Encoder(error.to_string());
    let mut writer = encoder.write_header().map_err(failed)?;
    writer.write_image_data(&pixels).map_err(failed)?;
    writer.finish().map_err(failed)?;
    Ok(out)
}

/// Encodes an export as a baseline, 8-bit, three-component YCbCr JFIF file
/// (SPEC-EXP-001 FR-4, FR-8): flattened onto `background` by TR-6, chroma
/// subsampling 4:2:0 below quality 90 and 4:4:4 from 90, and no segment
/// beyond the JFIF header, the tables, the frame and the scan. Converts
/// `pixels` in place.
///
/// # Errors
///
/// [`EncodeError::Size`] when `pixels` does not hold `width × height × 4`
/// bytes or a side is zero or above 65,535; [`EncodeError::OutOfMemory`]
/// when the output cannot be reserved; [`EncodeError::Encoder`] when the
/// encoder fails.
pub fn encode_jpeg_image(
    width: u32,
    height: u32,
    mut pixels: Vec<u8>,
    options: &JpegOptions,
) -> Result<Vec<u8>, EncodeError> {
    let (Ok(w), Ok(h)) = (u16::try_from(width), u16::try_from(height)) else {
        return Err(EncodeError::Size);
    };
    if w == 0 || h == 0 || rgba_len(width, height) != Some(pixels.len()) {
        return Err(EncodeError::Size);
    }
    flatten(&mut pixels, options.background);
    drop_alpha(&mut pixels);
    let quality = options.quality.clamp(1, 100);
    let mut out = Vec::new();
    out.try_reserve(pixels.len() / 8)
        .map_err(|_| EncodeError::OutOfMemory)?;
    let mut encoder = jpeg_encoder::Encoder::new(&mut out, quality);
    encoder.set_sampling_factor(if quality < 90 {
        jpeg_encoder::SamplingFactor::R_4_2_0
    } else {
        jpeg_encoder::SamplingFactor::R_4_4_4
    });
    encoder
        .encode(&pixels, w, h, jpeg_encoder::ColorType::Rgb)
        .map_err(|error| EncodeError::Encoder(error.to_string()))?;
    Ok(out)
}

/// Straight alpha from premultiplied, in place (SPEC-EXP-001 TR-6): opaque
/// pixels unchanged, transparent ones `0, 0, 0, 0`, others rounded to nearest
/// and capped at 255.
pub(crate) fn unpremultiply(rgba: &mut [u8]) {
    for pixel in rgba.as_chunks_mut::<4>().0 {
        let a = pixel[3];
        match a {
            255 => {}
            0 => *pixel = [0; 4],
            _ => {
                for channel in &mut pixel[..3] {
                    let straight = (u32::from(*channel) * 255 + u32::from(a) / 2) / u32::from(a);
                    *channel = u8::try_from(straight).unwrap_or(u8::MAX);
                }
            }
        }
    }
}

/// Premultiplied pixels composited over an opaque `background`, in place
/// (SPEC-EXP-001 TR-6): `v + (b × (255 − a) + 127) / 255` per channel; alpha
/// becomes 255.
pub(crate) fn flatten(rgba: &mut [u8], background: [u8; 3]) {
    for pixel in rgba.as_chunks_mut::<4>().0 {
        let rest = 255 - u32::from(pixel[3]);
        if rest != 0 {
            for (channel, b) in pixel[..3].iter_mut().zip(background) {
                let over = u32::from(*channel) + (u32::from(b) * rest + 127) / 255;
                *channel = u8::try_from(over).unwrap_or(u8::MAX);
            }
        }
        pixel[3] = 255;
    }
}

/// RGBA to RGB, in place; the buffer is truncated to three quarters.
fn drop_alpha(pixels: &mut Vec<u8>) {
    let count = pixels.len() / 4;
    for index in 0..count {
        pixels.copy_within(index * 4..index * 4 + 3, index * 3);
    }
    pixels.truncate(count * 3);
}

#[cfg(test)]
mod tests;
