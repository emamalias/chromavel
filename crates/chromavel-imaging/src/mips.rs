//! The mip chain (SPEC-AST-001 FR-11): each level a 2 × 2 box filter of the
//! one above, in premultiplied space, down to 1 × 1.

/// Number of levels of a full chain for a `width` × `height` image.
#[must_use]
pub fn level_count(width: u32, height: u32) -> u32 {
    32 - width.max(height).max(1).leading_zeros()
}

/// Size of `level` of a `width` × `height` image.
#[must_use]
pub fn level_size(width: u32, height: u32, level: u32) -> (u32, u32) {
    let shift = level.min(31);
    ((width >> shift).max(1), (height >> shift).max(1))
}

fn level_bytes(width: u32, height: u32) -> usize {
    width as usize * height as usize * 4
}

/// The full chain of the RGBA8 `level0`, all levels concatenated, and the
/// number of levels.
pub(crate) fn chain(level0: Vec<u8>, width: u32, height: u32) -> (Vec<u8>, u32) {
    let levels = level_count(width, height);
    let total: usize = (0..levels)
        .map(|level| {
            let (w, h) = level_size(width, height, level);
            level_bytes(w, h)
        })
        .sum();
    let mut out = level0;
    let mut offset = 0;
    out.resize(total, 0);
    for level in 1..levels {
        let (sw, sh) = level_size(width, height, level - 1);
        let (dw, dh) = level_size(width, height, level);
        let next = offset + level_bytes(sw, sh);
        let (head, tail) = out.split_at_mut(next);
        downsample(
            &head[offset..],
            sw,
            sh,
            &mut tail[..level_bytes(dw, dh)],
            dw,
            dh,
        );
        offset = next;
    }
    (out, levels)
}

fn downsample(src: &[u8], sw: u32, sh: u32, dst: &mut [u8], dw: u32, dh: u32) {
    let sw = sw as usize;
    let sh = sh as usize;
    let dw = dw as usize;
    for y in 0..dh as usize {
        let y0 = (2 * y).min(sh - 1);
        let y1 = (2 * y + 1).min(sh - 1);
        for x in 0..dw {
            let x0 = (2 * x).min(sw - 1);
            let x1 = (2 * x + 1).min(sw - 1);
            for c in 0..4 {
                let sum = u16::from(src[(y0 * sw + x0) * 4 + c])
                    + u16::from(src[(y0 * sw + x1) * 4 + c])
                    + u16::from(src[(y1 * sw + x0) * 4 + c])
                    + u16::from(src[(y1 * sw + x1) * 4 + c]);
                // At most 255 after the rounding division.
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "(4 × 255 + 2) / 4 fits a byte"
                )]
                let value = ((sum + 2) / 4) as u8;
                dst[(y * dw + x) * 4 + c] = value;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn level_counts_and_sizes() {
        assert_eq!(level_count(1, 1), 1);
        assert_eq!(level_count(2, 1), 2);
        assert_eq!(level_count(3, 2), 2);
        assert_eq!(level_count(8192, 5461), 14);
        assert_eq!(level_size(5, 3, 1), (2, 1));
        assert_eq!(level_size(5, 3, 2), (1, 1));
    }

    #[test]
    fn levels_average_two_by_two_blocks() {
        // 2 × 2: white, black, black, white → mid gray at level 1.
        let level0 = [[255; 4], [0, 0, 0, 255], [0, 0, 0, 255], [255; 4]].concat();
        let (pixels, levels) = chain(level0, 2, 2);
        assert_eq!(levels, 2);
        assert_eq!(pixels.len(), 4 * 4 + 4);
        assert_eq!(&pixels[16..], &[128, 128, 128, 255]);
    }

    #[test]
    fn odd_sizes_clamp_at_the_edge() {
        let level0 = vec![200; 3 * 4];
        let (pixels, levels) = chain(level0, 3, 1);
        assert_eq!(levels, 2);
        assert_eq!(&pixels[12..], &[200; 4]);
    }
}
