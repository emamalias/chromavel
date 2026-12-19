//! PNG encoding of rendered pictures (SPEC-EDT-008 TR-10): the selection's
//! picture on the clipboard is an 8-bit RGBA PNG made in the engine.

use image::ImageEncoder;
use image::codecs::png::PngEncoder;

/// Encodes a premultiplied RGBA8 picture of `width` × `height`, rows top to
/// bottom without padding, as an 8-bit straight-alpha RGBA PNG. `None` when
/// `rgba` does not hold exactly that many pixels or the encoder fails.
#[must_use]
pub fn encode_png(width: u32, height: u32, rgba: &[u8]) -> Option<Vec<u8>> {
    let bytes = u128::from(width) * u128::from(height) * 4;
    if usize::try_from(bytes).ok() != Some(rgba.len()) {
        return None;
    }
    let mut out = Vec::new();
    PngEncoder::new(&mut out)
        .write_image(
            &unpremultiply(rgba),
            width,
            height,
            image::ExtendedColorType::Rgba8,
        )
        .ok()?;
    Some(out)
}

/// Straight alpha from premultiplied, rounded to nearest.
fn unpremultiply(rgba: &[u8]) -> Vec<u8> {
    rgba.as_chunks::<4>()
        .0
        .iter()
        .flat_map(|&[r, g, b, a]| {
            let channel = |value: u8| match a {
                0 => 0,
                255 => value,
                _ => {
                    let straight = (u32::from(value) * 255 + u32::from(a) / 2) / u32::from(a);
                    u8::try_from(straight).unwrap_or(u8::MAX)
                }
            };
            [channel(r), channel(g), channel(b), a]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
