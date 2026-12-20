// The synthetic reference images of SPEC-IMG-001 T-2, T-7 and T-10 (section 10,
// "Reference images"): 128 × 96 px, opaque, 8-bit sRGB. This file is their exact
// definition; the `adjust-*` golden scenes embed them as PNG bytes, and
// `tests/golden.rs` checks that the embedded bytes are these pixels.

pub const WIDTH: u32 = 128;
pub const HEIGHT: u32 = 96;

const RED: [u8; 3] = [255, 0, 0];
const GREEN: [u8; 3] = [0, 255, 0];
const BLUE: [u8; 3] = [0, 0, 255];
const CYAN: [u8; 3] = [0, 255, 255];
const MAGENTA: [u8; 3] = [255, 0, 255];
const YELLOW: [u8; 3] = [255, 255, 0];
const COLORS: [[u8; 3]; 6] = [RED, GREEN, BLUE, CYAN, MAGENTA, YELLOW];

/// A code value from `0 – 255` as `f64`, rounded and clamped.
fn code(v: f64) -> u8 {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "0 – 255"
    )]
    let code = v.round().clamp(0.0, 255.0) as u8;
    code
}

/// `a + (b − a) × t`, rounded.
fn mix(a: [u8; 3], b: [u8; 3], t: f64) -> [u8; 3] {
    let mut out = [0; 3];
    for (slot, (x, y)) in out.iter_mut().zip(a.into_iter().zip(b)) {
        *slot = code(f64::from(x) + (f64::from(y) - f64::from(x)) * t);
    }
    out
}

/// The chart: 8 × 6 patches of 16 px.
pub fn chart() -> Vec<u8> {
    let half = |c: [u8; 3]| c.map(|v| if v == 255 { 128 } else { 0 });
    let row = |six: [[u8; 3]; 6], a: [u8; 3], b: [u8; 3]| -> [[u8; 3]; 8] {
        [six[0], six[1], six[2], six[3], six[4], six[5], a, b]
    };
    let rows: [[[u8; 3]; 8]; 6] = [
        row(COLORS, [255; 3], [0; 3]),
        row(COLORS.map(half), [64; 3], [192; 3]),
        std::array::from_fn(|i| [u8::try_from(i * 255 / 7).unwrap(); 3]),
        [
            [255, 224, 196],
            [241, 194, 125],
            [224, 172, 105],
            [198, 134, 66],
            [141, 85, 36],
            [92, 56, 37],
            [240, 200, 180],
            [60, 40, 30],
        ],
        row(COLORS.map(|c| mix(c, [255; 3], 0.5)), [250; 3], [5; 3]),
        row(COLORS.map(|c| mix(c, [128; 3], 0.75)), [128; 3], [128; 3]),
    ];
    let mut out = Vec::with_capacity((WIDTH * HEIGHT * 4) as usize);
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let [r, g, b] = rows[(y / 16) as usize][(x / 16) as usize];
            out.extend([r, g, b, 255]);
        }
    }
    out
}

/// A fully saturated hue at `value`, as sRGB code values.
fn hue(degrees: f64, value: f64) -> [u8; 3] {
    let h = degrees.rem_euclid(360.0) / 60.0;
    let x = 1.0 - (h % 2.0 - 1.0).abs();
    let (r, g, b) = if h < 1.0 {
        (1.0, x, 0.0)
    } else if h < 2.0 {
        (x, 1.0, 0.0)
    } else if h < 3.0 {
        (0.0, 1.0, x)
    } else if h < 4.0 {
        (0.0, x, 1.0)
    } else if h < 5.0 {
        (x, 0.0, 1.0)
    } else {
        (1.0, 0.0, x)
    };
    [r, g, b].map(|c: f64| code(c * value * 255.0))
}

/// The photo-like scene: a sky with a soft highlight, a hue sweep that darkens
/// downward, and a gray ramp under a soft elliptical shadow.
pub fn scene() -> Vec<u8> {
    let mut out = Vec::with_capacity((WIDTH * HEIGHT * 4) as usize);
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let (fx, fy) = (f64::from(x), f64::from(y));
            let rgb = if y < 48 {
                let sky = mix([70, 130, 220], [230, 235, 245], fy / 47.0);
                // A soft radial highlight centred at (96, 12), radius 28.
                let d = ((fx - 96.0).powi(2) + (fy - 12.0).powi(2)).sqrt() / 28.0;
                let glow = (1.0 - d).clamp(0.0, 1.0).powi(2) * 0.8;
                mix(sky, [255, 250, 235], glow)
            } else if y < 72 {
                let value = 1.0 - 0.5 * (fy - 48.0) / 23.0;
                hue(fx / f64::from(WIDTH) * 360.0, value)
            } else {
                let ramp = mix([0; 3], [255; 3], fx / 127.0);
                // A soft elliptical shadow centred at (64, 84), radii 40 × 10.
                let d = (((fx - 64.0) / 40.0).powi(2) + ((fy - 84.0) / 10.0).powi(2)).sqrt();
                let shade = (1.0 - d).clamp(0.0, 1.0) * 0.6;
                mix(ramp, [0; 3], shade)
            };
            out.extend([rgb[0], rgb[1], rgb[2], 255]);
        }
    }
    out
}

/// `rgba` as an 8-bit RGBA PNG.
pub fn png(rgba: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, WIDTH, HEIGHT);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(rgba).unwrap();
    writer.finish().unwrap();
    bytes
}

/// The pixels of an 8-bit RGBA PNG.
pub fn decode(bytes: &[u8]) -> Vec<u8> {
    let mut reader = png::Decoder::new(std::io::Cursor::new(bytes))
        .read_info()
        .unwrap();
    let mut out = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut out).unwrap();
    out.truncate(info.buffer_size());
    out
}

/// Standard base64 with padding (RFC 4648), as scene scripts carry bytes.
pub fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for (i, shift) in [18, 12, 6, 0].into_iter().enumerate() {
            if i <= chunk.len() {
                out.push(char::from(ALPHABET[((n >> shift) & 63) as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
}
