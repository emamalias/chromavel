//! Tests of the encoders (SPEC-EXP-001 T-2's unit part, T-3, T-4's encoder
//! part, T-14).

use super::*;

const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

/// A premultiplied test picture of `width` × `height`: a gradient whose alpha
/// covers every value, with straight colors that differ per pixel.
fn picture(width: u32, height: u32, transparent: bool) -> Vec<u8> {
    let mut pixels = Vec::new();
    for y in 0..height {
        for x in 0..width {
            let a = if transparent {
                u8::try_from((x * 7 + y * 13) % 256).unwrap()
            } else {
                255
            };
            let straight = [
                u8::try_from((x * 5) % 256).unwrap(),
                u8::try_from((y * 9) % 256).unwrap(),
                u8::try_from((x + y) % 256).unwrap(),
            ];
            for value in straight {
                pixels.push(premultiply(value, a));
            }
            pixels.push(a);
        }
    }
    pixels
}

fn premultiply(value: u8, a: u8) -> u8 {
    u8::try_from((u32::from(value) * u32::from(a) + 127) / 255).unwrap()
}

/// The chunk types of a PNG, in order.
fn png_chunks(bytes: &[u8]) -> Vec<String> {
    assert_eq!(bytes[..8], PNG_SIGNATURE);
    let mut chunks = Vec::new();
    let mut at = 8;
    while at < bytes.len() {
        let length = u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
        chunks.push(String::from_utf8(bytes[at + 4..at + 8].to_vec()).unwrap());
        at += 12 + length;
    }
    assert_eq!(at, bytes.len());
    chunks
}

/// The markers of a JPEG's segments up to the start of scan, and the frame
/// header's sampling factors of each component.
fn jpeg_segments(bytes: &[u8]) -> (Vec<u8>, Vec<(u8, u8)>) {
    assert_eq!(bytes[..2], [0xFF, 0xD8]);
    let mut markers = Vec::new();
    let mut sampling = Vec::new();
    let mut at = 2;
    loop {
        assert_eq!(bytes[at], 0xFF);
        let marker = bytes[at + 1];
        markers.push(marker);
        let length = usize::from(u16::from_be_bytes([bytes[at + 2], bytes[at + 3]]));
        if (0xC0..=0xC3).contains(&marker) {
            let frame = &bytes[at + 4..at + 2 + length];
            assert_eq!(frame[0], 8, "8-bit samples");
            for component in frame[6..].chunks(3) {
                sampling.push((component[1] >> 4, component[1] & 0x0F));
            }
        }
        if marker == 0xDA {
            break;
        }
        at += 2 + length;
    }
    assert_eq!(bytes[bytes.len() - 2..], [0xFF, 0xD9]);
    (markers, sampling)
}

fn decode_png(bytes: &[u8]) -> (png::ColorType, u32, u32, Vec<u8>) {
    let decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    let mut reader = decoder.read_info().unwrap();
    let mut out = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut out).unwrap();
    assert_eq!(info.bit_depth, png::BitDepth::Eight);
    out.truncate(info.buffer_size());
    (info.color_type, info.width, info.height, out)
}

const PNG: PngOptions = PngOptions {
    compression: PngCompression::Balanced,
    keep_alpha: false,
};

#[test]
fn a_premultiplied_picture_round_trips_as_straight_alpha() {
    // One opaque red pixel and one half-transparent premultiplied green one.
    let rgba = [255, 0, 0, 255, 0, 64, 0, 128];
    let png = encode_png(2, 1, &rgba).unwrap();
    let decoded = image::load_from_memory(&png).unwrap().into_rgba8();
    assert_eq!(decoded.dimensions(), (2, 1));
    assert_eq!(decoded.as_raw(), &[255, 0, 0, 255, 0, 128, 0, 128]);
}

#[test]
fn a_wrong_length_gives_nothing() {
    assert_eq!(encode_png(2, 2, &[0; 4]), None);
    assert_eq!(encode_png(u32::MAX, u32::MAX, &[]), None);
}

#[test]
fn t2_unpremultiplication_follows_the_formula_for_every_alpha() {
    for a in 0..=255_u8 {
        for v in (0..=a).step_by(3) {
            let mut pixel = [v, v, v, a];
            unpremultiply(&mut pixel);
            let expected = match a {
                0 => 0,
                255 => v,
                _ => {
                    u8::try_from(((u32::from(v) * 255 + u32::from(a) / 2) / u32::from(a)).min(255))
                        .unwrap()
                }
            };
            assert_eq!(pixel, [expected, expected, expected, a], "v {v}, a {a}");
            // Premultiplied again, the straight value gives back the original within 1.
            if a != 0 {
                assert!(premultiply(expected, a).abs_diff(v) <= 1, "v {v}, a {a}");
            }
        }
    }
    // A fully transparent pixel loses its color.
    let mut pixel = [3, 2, 1, 0];
    unpremultiply(&mut pixel);
    assert_eq!(pixel, [0; 4]);
}

#[test]
fn t3_flattening_follows_the_formula_onto_each_background() {
    for background in [[255, 255, 255], [0, 0, 0], [32, 160, 224]] {
        for a in [0_u8, 1, 64, 128, 200, 254, 255] {
            let v = a / 2;
            let mut pixel = [v, v, a, a];
            flatten(&mut pixel, background);
            let over = |value: u8, b: u8| {
                u8::try_from(u32::from(value) + (u32::from(b) * (255 - u32::from(a)) + 127) / 255)
                    .unwrap()
            };
            assert_eq!(
                pixel,
                [
                    over(v, background[0]),
                    over(v, background[1]),
                    over(a, background[2]),
                    255
                ],
                "a {a}, background {background:?}"
            );
        }
    }
    // An opaque picture is unchanged by any background.
    let opaque = picture(9, 7, false);
    for background in [[255, 255, 255], [0, 0, 0], [10, 200, 30]] {
        let mut flat = opaque.clone();
        flatten(&mut flat, background);
        assert_eq!(flat, opaque);
    }
}

#[test]
fn t3_a_fully_transparent_picture_is_the_background() {
    let options = JpegOptions {
        quality: 95,
        background: [200, 40, 90],
    };
    let jpeg = encode_jpeg_image(16, 16, vec![0; 16 * 16 * 4], &options).unwrap();
    let decoded = image::load_from_memory(&jpeg).unwrap().into_rgb8();
    for pixel in decoded.pixels() {
        for (channel, expected) in pixel.0.iter().zip(options.background) {
            assert!(channel.abs_diff(expected) <= 2, "{pixel:?}");
        }
    }
}

#[test]
fn t3_subsampling_is_4_2_0_below_quality_90_and_4_4_4_from_90() {
    let pixels = picture(33, 17, true);
    for (quality, luma) in [(1, (2, 2)), (89, (2, 2)), (90, (1, 1)), (100, (1, 1))] {
        let options = JpegOptions {
            quality,
            background: [255; 3],
        };
        let jpeg = encode_jpeg_image(33, 17, pixels.clone(), &options).unwrap();
        let (markers, sampling) = jpeg_segments(&jpeg);
        // Baseline: SOF0, never SOF1 – SOF3 (extended, progressive, lossless).
        assert!(markers.contains(&0xC0), "quality {quality}: {markers:x?}");
        assert!(!markers.iter().any(|m| (0xC1..=0xC3).contains(m)));
        assert_eq!(sampling, [luma, (1, 1), (1, 1)], "quality {quality}");
    }
}

#[test]
fn t3_a_higher_quality_gives_a_larger_file_and_a_smaller_error() {
    let pixels = picture(64, 48, false);
    let error = |quality: u8| {
        let options = JpegOptions {
            quality,
            background: [255; 3],
        };
        let jpeg = encode_jpeg_image(64, 48, pixels.clone(), &options).unwrap();
        let decoded = image::load_from_memory(&jpeg).unwrap().into_rgb8();
        let sum: u64 = decoded
            .as_raw()
            .iter()
            .zip(pixels.as_chunks::<4>().0.iter().flat_map(|p| &p[..3]))
            .map(|(a, b)| u64::from(a.abs_diff(*b)))
            .sum();
        (jpeg.len(), sum)
    };
    let (low_size, low_error) = error(30);
    let (high_size, high_error) = error(95);
    assert!(high_size > low_size, "{high_size} > {low_size}");
    assert!(high_error < low_error, "{high_error} < {low_error}");
}

#[test]
fn t4_png_files_hold_only_the_expected_chunks_and_decode() {
    for (transparent, keep_alpha, color) in [
        (false, false, png::ColorType::Rgb),
        (false, true, png::ColorType::Rgba),
        (true, false, png::ColorType::Rgba),
    ] {
        let pixels = picture(37, 21, transparent);
        let options = PngOptions {
            compression: PngCompression::Balanced,
            keep_alpha,
        };
        let png = encode_png_image(37, 21, pixels.clone(), &options).unwrap();
        // IHDR: the size, bit depth 8, the color type and no interlace.
        assert_eq!(png[12..16], *b"IHDR");
        assert_eq!(u32::from_be_bytes(png[16..20].try_into().unwrap()), 37);
        assert_eq!(u32::from_be_bytes(png[20..24].try_into().unwrap()), 21);
        assert_eq!(png[24], 8);
        assert_eq!(png[25], if color == png::ColorType::Rgb { 2 } else { 6 });
        assert_eq!(png[28], 0, "not interlaced");
        let chunks = png_chunks(&png);
        assert!(chunks.contains(&"sRGB".to_owned()), "{chunks:?}");
        for chunk in &chunks {
            assert!(
                ["IHDR", "sRGB", "gAMA", "cHRM", "IDAT", "IEND"].contains(&chunk.as_str()),
                "unexpected chunk {chunk}"
            );
        }
        let (decoded_color, width, height, data) = decode_png(&png);
        assert_eq!((decoded_color, width, height), (color, 37, 21));
        let mut straight = pixels;
        unpremultiply(&mut straight);
        if color == png::ColorType::Rgb {
            drop_alpha(&mut straight);
        }
        assert_eq!(data, straight);
    }
}

#[test]
fn t4_png_compression_changes_the_size_but_not_the_pixels() {
    let pixels = picture(96, 64, true);
    let encode = |compression| {
        let options = PngOptions {
            compression,
            keep_alpha: false,
        };
        encode_png_image(96, 64, pixels.clone(), &options).unwrap()
    };
    let fast = encode(PngCompression::Fast);
    let balanced = encode(PngCompression::Balanced);
    let small = encode(PngCompression::Small);
    assert_eq!(decode_png(&fast).3, decode_png(&balanced).3);
    assert_eq!(decode_png(&small).3, decode_png(&balanced).3);
    assert!(
        small.len() <= fast.len(),
        "{} <= {}",
        small.len(),
        fast.len()
    );
}

#[test]
fn t4_jpeg_files_hold_no_metadata_and_decode() {
    for quality in [50, 95] {
        let options = JpegOptions {
            quality,
            background: [255; 3],
        };
        let jpeg = encode_jpeg_image(37, 21, picture(37, 21, true), &options).unwrap();
        let (markers, _) = jpeg_segments(&jpeg);
        // JFIF APP0 first; then only tables, the frame and the scan.
        assert_eq!(markers[0], 0xE0);
        assert_eq!(jpeg[6..11], *b"JFIF\0");
        for marker in &markers[1..] {
            assert!(
                [0xDB, 0xC4, 0xC0, 0xDA, 0xDD].contains(marker),
                "unexpected segment {marker:#x}"
            );
        }
        let decoded = image::load_from_memory(&jpeg).unwrap();
        assert_eq!((decoded.width(), decoded.height()), (37, 21));
        assert_eq!(decoded.color(), image::ColorType::Rgb8);
    }
}

mod determinism {
    use crate as imaging;

    include!("../../tests/common/encode_determinism.rs");

    #[test]
    fn t14_the_encoders_give_the_same_bytes_on_every_run() {
        assert_eq!(determinism_files(), determinism_files());
        // The same in WebAssembly: `chromavel-wasm`'s tests check these hashes.
        assert_eq!(determinism_hashes(), DETERMINISM_HASHES);
    }
}

#[test]
fn t14_a_buffer_of_the_wrong_length_is_refused() {
    assert_eq!(
        encode_png_image(2, 2, vec![0; 15], &PNG),
        Err(EncodeError::Size)
    );
    assert_eq!(encode_png_image(0, 2, vec![], &PNG), Err(EncodeError::Size));
    let jpeg = JpegOptions {
        quality: 90,
        background: [255; 3],
    };
    assert_eq!(
        encode_jpeg_image(2, 2, vec![0; 17], &jpeg),
        Err(EncodeError::Size)
    );
    assert_eq!(
        encode_jpeg_image(70_000, 1, vec![0; 280_000], &jpeg),
        Err(EncodeError::Size)
    );
}
