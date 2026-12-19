//! The missing-image icon (SPEC-EDT-009 FR-74): a picture frame with a diagonal stroke,
//! drawn once on the CPU into a mip chain, so that it stays smooth at every size it is
//! shown at, from a few pixels to [`ICON_MAX_PX`].

use crate::texture::{level_count, level_size};

/// Edge of the icon's largest level, in texels.
pub(crate) const ICON_SIDE: u32 = 128;

/// The icon's largest size on screen, in CSS pixels, and in export, in output pixels.
pub(crate) const ICON_MAX_PX: f64 = 48.0;

/// The icon's color, straight alpha: a dark gray that reads on the placeholder's fill.
const INK: [f64; 3] = [96.0 / 255.0, 96.0 / 255.0, 96.0 / 255.0];

/// Half the width of the icon's strokes, in texels of the largest level.
const HALF_STROKE: f64 = 4.5;

/// Distance from `p` to the segment `a`–`b`.
fn segment_distance(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let ab = [b[0] - a[0], b[1] - a[1]];
    let ap = [p[0] - a[0], p[1] - a[1]];
    let t = ((ap[0] * ab[0] + ap[1] * ab[1]) / (ab[0] * ab[0] + ab[1] * ab[1])).clamp(0.0, 1.0);
    (ap[0] - t * ab[0]).hypot(ap[1] - t * ab[1])
}

/// Distance from `p` to the outline of the rounded rectangle `min`–`max` with `radius`.
fn outline_distance(p: [f64; 2], min: [f64; 2], max: [f64; 2], radius: f64) -> f64 {
    let center = [(min[0] + max[0]) / 2.0, (min[1] + max[1]) / 2.0];
    let half = [
        (max[0] - min[0]) / 2.0 - radius,
        (max[1] - min[1]) / 2.0 - radius,
    ];
    let q = [
        (p[0] - center[0]).abs() - half[0],
        (p[1] - center[1]).abs() - half[1],
    ];
    let outside = q[0].max(0.0).hypot(q[1].max(0.0));
    let inside = q[0].max(q[1]).min(0.0);
    (outside + inside - radius).abs()
}

/// Coverage of the icon at point `p` of the largest level (128 units a side), 0 – 1.
fn coverage(p: [f64; 2]) -> f64 {
    let frame = outline_distance(p, [18.0, 26.0], [110.0, 102.0], 10.0);
    // A mountain inside the frame says "picture"; the diagonal says it is missing.
    let mountain = segment_distance(p, [32.0, 88.0], [56.0, 62.0])
        .min(segment_distance(p, [56.0, 62.0], [74.0, 80.0]))
        .min(segment_distance(p, [74.0, 80.0], [84.0, 70.0]))
        .min(segment_distance(p, [84.0, 70.0], [96.0, 82.0]));
    let slash = segment_distance(p, [14.0, 14.0], [114.0, 114.0]);
    (HALF_STROKE + 0.5 - frame.min(mountain).min(slash)).clamp(0.0, 1.0)
}

/// The icon's premultiplied RGBA8 pixels, every level of its mip chain in order, and
/// the number of levels.
pub(crate) fn missing_image_icon() -> (Vec<u8>, u32) {
    let size = [ICON_SIDE, ICON_SIDE];
    let levels = level_count(size);
    let unit = 128.0 / f64::from(ICON_SIDE);
    // Coverage at the largest level, averaged down by two for each further level.
    let mut alpha: Vec<f64> = (0..ICON_SIDE * ICON_SIDE)
        .map(|index| {
            let x = (f64::from(index % ICON_SIDE) + 0.5) * unit;
            let y = (f64::from(index / ICON_SIDE) + 0.5) * unit;
            coverage([x, y])
        })
        .collect();
    let mut pixels = Vec::new();
    for level in 0..levels {
        let [side, _] = level_size(size, level);
        for &a in &alpha {
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "a value in 0 – 255"
            )]
            let byte = |value: f64| (value * 255.0).round().clamp(0.0, 255.0) as u8;
            pixels.extend_from_slice(&[
                byte(INK[0] * a),
                byte(INK[1] * a),
                byte(INK[2] * a),
                byte(a),
            ]);
        }
        if side > 1 {
            let next = side / 2;
            let read = |x: u32, y: u32| alpha[(y * side + x) as usize];
            alpha = (0..next * next)
                .map(|index| {
                    let (x, y) = (index % next * 2, index / next * 2);
                    (read(x, y) + read(x + 1, y) + read(x, y + 1) + read(x + 1, y + 1)) / 4.0
                })
                .collect();
        }
    }
    (pixels, levels)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::texture::texture_bytes;

    #[test]
    fn the_icon_is_a_full_mip_chain_with_strokes_on_a_clear_background() {
        let (pixels, levels) = missing_image_icon();
        assert_eq!(levels, 8);
        let expected: u64 = (0..levels)
            .map(|level| {
                let [w, h] = level_size([ICON_SIDE, ICON_SIDE], level);
                texture_bytes(w, h)
            })
            .sum();
        assert_eq!(pixels.len() as u64, expected);
        let alpha = |x: u32, y: u32| pixels[((y * ICON_SIDE + x) * 4 + 3) as usize];
        // The diagonal and the frame are drawn; a corner and the frame's inside are clear.
        assert_eq!(alpha(64, 64), 255);
        assert_eq!(alpha(64, 26), 255);
        assert_eq!(alpha(2, 125), 0);
        assert_eq!(alpha(40, 50), 0);
        // Premultiplied: no channel exceeds alpha.
        assert!(
            pixels
                .as_chunks::<4>()
                .0
                .iter()
                .all(|p| p[0] <= p[3] && p[1] <= p[3] && p[2] <= p[3])
        );
    }
}
