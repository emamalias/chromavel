//! SPEC-AST-001 T-2, T-3, T-6 (decode side) and the edge cases of section 9 on a
//! corpus encoded at test time.

mod common;

use chromavel_imaging::{ImageError, Limits, MediaType, decode, hash, probe};
use common::*;
use image::imageops;
use image::{ImageFormat, Rgba, RgbaImage};

const FORMATS: [(ImageFormat, MediaType); 4] = [
    (ImageFormat::Png, MediaType::Png),
    (ImageFormat::Jpeg, MediaType::Jpeg),
    (ImageFormat::WebP, MediaType::Webp),
    (ImageFormat::Gif, MediaType::Gif),
];

#[test]
fn t2_formats_are_detected_by_content_and_decode() {
    let image = quadrants(32, 16);
    for (format, media_type) in FORMATS {
        let bytes = encode(&image, format);
        let probed =
            probe(&bytes, &Limits::default()).unwrap_or_else(|e| panic!("{format:?}: {e}"));
        assert_eq!(probed.media_type, media_type);
        assert_eq!(probed.hash, hash(&bytes));
        assert_eq!(probed.byte_length, bytes.len() as u64);
        assert_eq!((probed.meta.width, probed.meta.height), (32, 16));
        assert_eq!(probed.meta.orientation, 1);
        assert!(!probed.animated && !probed.cmyk && !probed.meta.has_color_profile);
        let decoded = decode(&bytes, 8_192, &Limits::default()).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!((decoded.width, decoded.height, decoded.levels), (32, 16, 6));
        let tolerance = if matches!(format, ImageFormat::Jpeg | ImageFormat::Gif) {
            24
        } else {
            0
        };
        for (x, y, expected) in [(8, 4, RED), (24, 4, GREEN), (8, 12, BLUE), (24, 12, WHITE)] {
            let actual = pixel(&decoded, x, y);
            assert!(
                close(actual, expected, tolerance),
                "{format:?} at {x},{y}: {actual:?}"
            );
        }
    }
}

#[test]
fn t2_a_mislabeled_file_is_judged_by_its_content() {
    // Content is all the decoders see; no name or declared type is passed.
    let png = encode(&quadrants(4, 4), ImageFormat::Png);
    assert_eq!(
        probe(&png, &Limits::default()).map(|p| p.media_type),
        Ok(MediaType::Png)
    );
    for bytes in [
        &b"<svg xmlns='http://www.w3.org/2000/svg'/>"[..],
        b"BM\0\0\0\0",
        b"",
        b"%PDF-1.7",
    ] {
        assert!(matches!(
            probe(bytes, &Limits::default()),
            Err(ImageError::UnsupportedFormat(_))
        ));
        assert!(matches!(
            decode(bytes, 64, &Limits::default()),
            Err(ImageError::UnsupportedFormat(_))
        ));
    }
}

/// The raw image that EXIF `orientation` turns into `upright`.
fn raw_for(upright: &RgbaImage, orientation: u8) -> RgbaImage {
    match orientation {
        2 => imageops::flip_horizontal(upright),
        3 => imageops::rotate180(upright),
        4 => imageops::flip_vertical(upright),
        5 => imageops::flip_horizontal(&imageops::rotate90(upright)),
        6 => imageops::rotate270(upright),
        7 => imageops::flip_horizontal(&imageops::rotate270(upright)),
        8 => imageops::rotate90(upright),
        _ => upright.clone(),
    }
}

#[test]
fn t3_all_eight_exif_orientations_decode_upright() {
    let upright = quadrants(32, 16);
    for orientation in 1..=8 {
        let bytes = jpeg_with_orientation(&raw_for(&upright, orientation), orientation);
        let probed = probe(&bytes, &Limits::default()).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(probed.meta.orientation, orientation);
        assert_eq!(
            (probed.meta.width, probed.meta.height),
            (32, 16),
            "orientation {orientation}"
        );
        let decoded = decode(&bytes, 8_192, &Limits::default()).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(
            (decoded.width, decoded.height),
            (32, 16),
            "orientation {orientation}"
        );
        for (x, y, expected) in [(8, 4, RED), (24, 4, GREEN), (8, 12, BLUE), (24, 12, WHITE)] {
            let actual = pixel(&decoded, x, y);
            assert!(
                close(actual, expected, 24),
                "orientation {orientation} at {x},{y}: {actual:?}"
            );
        }
    }
}

#[test]
fn t6_oversized_images_decode_to_a_working_copy() {
    let bytes = encode(&quadrants(64, 32), ImageFormat::Png);
    let decoded = decode(&bytes, 16, &Limits::default()).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!((decoded.width, decoded.height), (16, 8));
    assert_eq!(decoded.downscaled_from, Some((64, 32)));
    assert_eq!(decoded.levels, 5);
    assert!(close(pixel(&decoded, 2, 1), RED, 0));
    let full = decode(&bytes, 64, &Limits::default()).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(full.downscaled_from, None);
}

#[test]
fn pixels_are_premultiplied_and_mips_follow() {
    let image = RgbaImage::from_pixel(4, 2, Rgba([255, 64, 0, 128]));
    let bytes = encode(&image, ImageFormat::Png);
    let decoded = decode(&bytes, 64, &Limits::default()).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(pixel(&decoded, 1, 1), [128, 32, 0, 128]);
    assert_eq!(decoded.levels, 3);
    let (w, h, last) = decoded.level(2).unwrap_or_else(|| panic!("no level 2"));
    assert_eq!((w, h, last), (1, 1, &[128, 32, 0, 128][..]));
    assert!(decoded.level(3).is_none());
    assert_eq!(decoded.pixels.len(), (8 + 2 + 1) * 4);
}

#[test]
fn sixteen_bit_pngs_reduce_to_eight_bits() {
    let image =
        image::ImageBuffer::<Rgba<u16>, _>::from_pixel(2, 2, Rgba([65535, 32896, 0, 65535]));
    let mut bytes = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba16(image)
        .write_to(&mut bytes, ImageFormat::Png)
        .unwrap_or_else(|e| panic!("{e}"));
    let decoded = decode(bytes.get_ref(), 64, &Limits::default()).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(pixel(&decoded, 0, 0), [255, 128, 0, 255]);
}

#[test]
fn animated_gifs_are_flagged_and_decode_their_first_frame() {
    let bytes = animated_gif();
    let probed = probe(&bytes, &Limits::default()).unwrap_or_else(|e| panic!("{e}"));
    assert!(probed.animated);
    let decoded = decode(&bytes, 64, &Limits::default()).unwrap_or_else(|e| panic!("{e}"));
    assert!(
        close(pixel(&decoded, 6, 6), WHITE, 24),
        "{:?}",
        pixel(&decoded, 6, 6)
    );
    let still = encode(&quadrants(8, 8), ImageFormat::Gif);
    assert!(
        !probe(&still, &Limits::default())
            .map(|p| p.animated)
            .unwrap_or(true)
    );
}

#[test]
fn rgb_jpegs_are_not_flagged_as_cmyk() {
    // The CMYK scan itself is a unit test of the probe; no encoder writes CMYK.
    let rgb = encode(&quadrants(16, 16), ImageFormat::Jpeg);
    assert_eq!(
        probe(&rgb, &Limits::default()).map(|p| p.cmyk).ok(),
        Some(false)
    );
}

#[test]
fn truncated_files_fail_to_decode() {
    for (format, _) in FORMATS {
        let bytes = encode(&quadrants(64, 64), format);
        let cut = &bytes[..bytes.len() / 2];
        let result = decode(cut, 64, &Limits::default());
        assert!(
            matches!(result, Err(ImageError::DecodeFailed(_))),
            "{format:?}: {result:?}"
        );
    }
}

#[test]
fn errors_carry_their_codes() {
    assert_eq!(
        ImageError::TooLarge(String::new()).code(),
        "asset.too_large"
    );
    assert_eq!(
        ImageError::DecodeFailed(String::new()).code(),
        "asset.decode_failed"
    );
    assert_eq!(
        ImageError::UnsupportedFormat(String::new()).code(),
        "asset.unsupported_format"
    );
}
