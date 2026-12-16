//! Test images, encoded at test time with the `image` crate's encoders.

#![allow(dead_code, reason = "each test binary uses part of it")]
#![allow(clippy::panic, reason = "test helpers fail the test that calls them")]

use std::io::Cursor;

use image::codecs::gif::GifEncoder;
use image::codecs::jpeg::JpegEncoder;
use image::{Delay, DynamicImage, Frame, ImageFormat, Rgba, RgbaImage};

pub const RED: [u8; 4] = [255, 0, 0, 255];
pub const GREEN: [u8; 4] = [0, 255, 0, 255];
pub const BLUE: [u8; 4] = [0, 0, 255, 255];
pub const WHITE: [u8; 4] = [255, 255, 255, 255];

/// `width` × `height` with four quadrants: red, green on top; blue, white below.
pub fn quadrants(width: u32, height: u32) -> RgbaImage {
    RgbaImage::from_fn(width, height, |x, y| {
        Rgba(match (x < width / 2, y < height / 2) {
            (true, true) => RED,
            (false, true) => GREEN,
            (true, false) => BLUE,
            (false, false) => WHITE,
        })
    })
}

pub fn encode(image: &RgbaImage, format: ImageFormat) -> Vec<u8> {
    let mut out = Cursor::new(Vec::new());
    if format == ImageFormat::Jpeg {
        let rgb = DynamicImage::ImageRgb8(DynamicImage::ImageRgba8(image.clone()).into_rgb8());
        let mut encoder = JpegEncoder::new_with_quality(&mut out, 100);
        encoder.encode_image(&rgb).unwrap_or_else(|e| panic!("{e}"));
    } else {
        DynamicImage::ImageRgba8(image.clone())
            .write_to(&mut out, format)
            .unwrap_or_else(|e| panic!("{e}"));
    }
    out.into_inner()
}

pub fn animated_gif() -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut encoder = GifEncoder::new(&mut out);
        let frames = [quadrants(8, 8), RgbaImage::from_pixel(8, 8, Rgba(RED))]
            .into_iter()
            .map(|image| Frame::from_parts(image, 0, 0, Delay::from_numer_denom_ms(100, 1)));
        encoder
            .encode_frames(frames)
            .unwrap_or_else(|e| panic!("{e}"));
    }
    out
}

/// A JPEG of `image` with an EXIF APP1 segment declaring `orientation`.
pub fn jpeg_with_orientation(image: &RgbaImage, orientation: u8) -> Vec<u8> {
    let jpeg = encode(image, ImageFormat::Jpeg);
    let mut payload = b"Exif\0\0II\x2a\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0".to_vec();
    payload.extend_from_slice(&[orientation, 0, 0, 0, 0, 0, 0, 0]);
    let length = u16::try_from(payload.len() + 2).unwrap_or(u16::MAX);
    let mut out = jpeg[..2].to_vec();
    out.extend_from_slice(&[0xFF, 0xE1]);
    out.extend_from_slice(&length.to_be_bytes());
    out.extend_from_slice(&payload);
    out.extend_from_slice(&jpeg[2..]);
    out
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

/// A PNG whose header declares `width` × `height` RGBA8 pixels, followed by
/// a tiny IDAT and IEND; the declared size is a lie.
pub fn png_declaring(width: u32, height: u32) -> Vec<u8> {
    fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
        out.extend_from_slice(&u32::try_from(data.len()).unwrap_or(0).to_be_bytes());
        let mut body = kind.to_vec();
        body.extend_from_slice(data);
        out.extend_from_slice(&body);
        out.extend_from_slice(&crc32(&body).to_be_bytes());
    }
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ihdr = width.to_be_bytes().to_vec();
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(
        &mut out,
        b"IDAT",
        &[0x78, 0x9C, 0x03, 0x00, 0x00, 0x00, 0x00, 0x01],
    );
    chunk(&mut out, b"IEND", &[]);
    out
}

/// The pixel at (`x`, `y`) of level 0.
pub fn pixel(decoded: &chromavel_imaging::DecodedImage, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * decoded.width + x) * 4) as usize;
    [
        decoded.pixels[i],
        decoded.pixels[i + 1],
        decoded.pixels[i + 2],
        decoded.pixels[i + 3],
    ]
}

pub fn close(a: [u8; 4], b: [u8; 4], tolerance: u8) -> bool {
    a.iter().zip(b).all(|(x, y)| x.abs_diff(y) <= tolerance)
}

/// A real JPEG whose frame header is patched to declare `width` × `height`.
pub fn jpeg_patched_to(width: u16, height: u16) -> Vec<u8> {
    let mut jpeg = encode(&quadrants(16, 16), ImageFormat::Jpeg);
    let sof = jpeg
        .windows(2)
        .position(|pair| pair == [0xFF, 0xC0])
        .unwrap_or_else(|| panic!("no SOF0"));
    jpeg[sof + 5..sof + 7].copy_from_slice(&height.to_be_bytes());
    jpeg[sof + 7..sof + 9].copy_from_slice(&width.to_be_bytes());
    jpeg
}
