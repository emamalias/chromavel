//! The spike's test scene, independent of the GPU: the content texture and the
//! per-frame quad instances. Pure functions, so they are tested natively.

use std::f32::consts::TAU;

/// Edge length of the square content texture.
pub const CONTENT_TEXTURE_SIZE_PX: u32 = 64;
/// Edge length of one checker cell of the content texture.
const CHECKER_CELL_PX: u32 = 8;
/// Number of quads in the scene.
pub const QUAD_COUNT: usize = 6;
/// Edge length of a quad before its transform.
const QUAD_SIZE_CSS_PX: f32 = 150.0;
/// Distance of each quad's centre from the canvas centre.
const RING_RADIUS_CSS_PX: f32 = 120.0;
/// Full turns of the ring per second of animation time.
const RING_TURNS_PER_SECOND: f32 = 0.05;
/// Full turns of each quad about its own centre per second.
const QUAD_TURNS_PER_SECOND: f32 = 0.15;
/// Layout reference: below this canvas edge length the scene is scaled down to fit.
const SCENE_EXTENT_CSS_PX: f32 = 2.0 * (RING_RADIUS_CSS_PX + QUAD_SIZE_CSS_PX);

/// Tints of the quads, gamma-encoded sRGB with straight alpha (ADR-009).
const TINTS: [[f32; 3]; QUAD_COUNT] = [
    [0.95, 0.30, 0.25],
    [0.98, 0.75, 0.20],
    [0.35, 0.80, 0.40],
    [0.20, 0.65, 0.95],
    [0.55, 0.40, 0.95],
    [0.95, 0.40, 0.80],
];
/// Opacities of the quads, so that overlaps show the blending.
const OPACITIES: [f32; QUAD_COUNT] = [0.85, 0.7, 0.6, 0.75, 0.65, 0.8];

/// Background of the intermediate target, gamma-encoded sRGB, opaque.
pub const BACKDROP: [f64; 4] = [0.08, 0.09, 0.11, 1.0];

/// One quad, as the vertex shader reads it (three `vec4<f32>` attributes).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct QuadInstance {
    /// Columns of the 2 × 2 linear transform of the unit square, in CSS pixels.
    pub linear: [f32; 4],
    /// Centre of the quad relative to the canvas centre, in CSS pixels, y down.
    pub translation: [f32; 2],
    /// Opacity, 0 to 1.
    pub opacity: f32,
    /// Tint, gamma-encoded sRGB.
    pub tint: [f32; 3],
}

/// Size of one [`QuadInstance`] in the instance buffer.
pub const QUAD_INSTANCE_STRIDE_BYTES: u64 = 12 * 4;

impl QuadInstance {
    /// Appends the instance in the vertex buffer layout (little-endian `f32`, as GPUs read it).
    pub fn write_to(&self, bytes: &mut Vec<u8>) {
        let values = [
            self.linear[0],
            self.linear[1],
            self.linear[2],
            self.linear[3],
            self.translation[0],
            self.translation[1],
            self.opacity,
            0.0,
            self.tint[0],
            self.tint[1],
            self.tint[2],
            1.0,
        ];
        bytes.extend(values.iter().flat_map(|value| value.to_le_bytes()));
    }
}

/// The quads at `time_seconds` on a canvas of the given CSS size: a rotating ring of
/// rotated, scaled, semi-transparent squares, scaled down to fit small canvases.
#[must_use]
pub fn quads(time_seconds: f32, canvas_css_px: [f32; 2]) -> [QuadInstance; QUAD_COUNT] {
    let shortest_edge = canvas_css_px[0].min(canvas_css_px[1]).max(1.0);
    let fit = (shortest_edge / SCENE_EXTENT_CSS_PX).min(1.0);
    let ring_angle = time_seconds * RING_TURNS_PER_SECOND * TAU;
    std::array::from_fn(|index| {
        #[expect(clippy::cast_precision_loss, reason = "index is below QUAD_COUNT")]
        let phase = index as f32 / QUAD_COUNT as f32;
        let position_angle = ring_angle + phase * TAU;
        let rotation = time_seconds * QUAD_TURNS_PER_SECOND * TAU + phase * TAU;
        // Alternate sizes so that the transforms are not all alike.
        let scale = if index.is_multiple_of(2) { 1.0 } else { 0.7 } * QUAD_SIZE_CSS_PX * fit;
        let (sin, cos) = rotation.sin_cos();
        QuadInstance {
            linear: [cos * scale, sin * scale, -sin * scale, cos * scale],
            translation: [
                position_angle.cos() * RING_RADIUS_CSS_PX * fit,
                position_angle.sin() * RING_RADIUS_CSS_PX * fit,
            ],
            opacity: OPACITIES[index],
            tint: TINTS[index],
        }
    })
}

/// The content texture: a light checkerboard with a half-transparent ring, as RGBA8
/// with premultiplied alpha, gamma-encoded (ADR-009). Row-major, top row first.
#[must_use]
pub fn content_texture() -> Vec<u8> {
    let size = CONTENT_TEXTURE_SIZE_PX;
    #[expect(clippy::cast_precision_loss, reason = "the texture is small")]
    let centre = (size as f32 - 1.0) / 2.0;
    let mut pixels = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let light = ((x / CHECKER_CELL_PX) + (y / CHECKER_CELL_PX)).is_multiple_of(2);
            let value: u8 = if light { 255 } else { 190 };
            #[expect(clippy::cast_precision_loss, reason = "the texture is small")]
            let distance = (x as f32 - centre).hypot(y as f32 - centre) / centre;
            // A half-transparent ring shows that texture alpha and quad opacity combine.
            let alpha: u8 = if (0.55..0.75).contains(&distance) {
                128
            } else {
                255
            };
            let premultiplied = premultiply(value, alpha);
            pixels.extend_from_slice(&[premultiplied, premultiplied, premultiplied, alpha]);
        }
    }
    pixels
}

/// `value × alpha / 255`, rounded to nearest.
fn premultiply(value: u8, alpha: u8) -> u8 {
    let product = u16::from(value) * u16::from(alpha);
    // The quotient is at most 255.
    u8::try_from((product + 127) / 255).unwrap_or(u8::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_texture_has_the_expected_size_and_premultiplied_texels() {
        let pixels = content_texture();
        assert_eq!(pixels.len(), (CONTENT_TEXTURE_SIZE_PX.pow(2) * 4) as usize);
        for texel in pixels.as_chunks::<4>().0 {
            assert!(texel[0] <= texel[3], "colour exceeds alpha: {texel:?}");
        }
        assert!(
            pixels
                .as_chunks::<4>()
                .0
                .iter()
                .any(|texel| texel[3] == 128)
        );
        assert!(
            pixels
                .as_chunks::<4>()
                .0
                .iter()
                .any(|texel| texel[3] == 255)
        );
    }

    #[test]
    fn premultiply_rounds_to_nearest() {
        assert_eq!(premultiply(255, 128), 128);
        assert_eq!(premultiply(190, 128), 95);
        assert_eq!(premultiply(255, 255), 255);
        assert_eq!(premultiply(0, 255), 0);
    }

    #[test]
    fn quads_fit_a_small_canvas_and_keep_their_size_on_a_large_one() {
        let large = quads(0.0, [2000.0, 1500.0]);
        let small = quads(0.0, [270.0, 400.0]);
        let edge = |quad: &QuadInstance| quad.linear[0].hypot(quad.linear[1]);
        assert!((edge(&large[0]) - QUAD_SIZE_CSS_PX).abs() < 1e-3);
        assert!((edge(&small[0]) - QUAD_SIZE_CSS_PX * 0.5).abs() < 1e-3);
        for quad in &small {
            // Half the diagonal bounds how far a rotated square reaches from its centre.
            let reach = quad.translation[0].hypot(quad.translation[1])
                + edge(quad) * std::f32::consts::FRAC_1_SQRT_2;
            assert!(reach <= 135.0, "quad leaves the canvas: {quad:?}");
        }
    }

    #[test]
    fn quads_move_over_time() {
        assert_ne!(quads(0.0, [800.0, 600.0]), quads(1.0, [800.0, 600.0]));
    }

    #[test]
    fn instance_layout_matches_the_stride() {
        let mut bytes = Vec::new();
        quads(0.0, [800.0, 600.0])[0].write_to(&mut bytes);
        assert_eq!(bytes.len() as u64, QUAD_INSTANCE_STRIDE_BYTES);
    }
}
