// Post pass of the M1.4 spike, the custom fragment shader: reads the intermediate
// target, applies a vignette in linear light, dithers, and writes the output target.
// Input: gamma-encoded sRGB, premultiplied (ADR-009). Output: gamma-encoded sRGB,
// premultiplied, to an 8-bit target with a non-sRGB format, so values are stored as
// they are (SPEC-RND-001, "Surface format").

struct Post {
    // Output size in device pixels.
    size_px: vec2<f32>,
    // Darkening at the corners, 0 to 1.
    vignette_strength: f32,
    // Dither amplitude in output units: 1 / 255 for 8-bit output, 0 to disable.
    dither_amplitude: f32,
}

@group(0) @binding(0) var<uniform> post: Post;
@group(0) @binding(1) var intermediate: texture_2d<f32>;

@vertex
fn vs_main(@builtin(vertex_index) vertex: u32) -> @builtin(position) vec4<f32> {
    // One triangle covering the target: (-1, -1), (3, -1), (-1, 3).
    let x = f32((vertex & 1u) * 4u) - 1.0;
    let y = f32((vertex & 2u) * 2u) - 1.0;
    return vec4<f32>(x, y, 0.0, 1.0);
}

// sRGB transfer functions, per channel. `encoded` and `linear` are straight (not
// premultiplied) and clamped to [0, 1], so `pow` never sees a negative base.
fn srgb_to_linear(encoded: vec3<f32>) -> vec3<f32> {
    let c = clamp(encoded, vec3<f32>(0.0), vec3<f32>(1.0));
    return select(pow((c + 0.055) / 1.055, vec3<f32>(2.4)), c / 12.92, c <= vec3<f32>(0.04045));
}

fn linear_to_srgb(linear: vec3<f32>) -> vec3<f32> {
    let c = clamp(linear, vec3<f32>(0.0), vec3<f32>(1.0));
    return select(1.055 * pow(c, vec3<f32>(1.0 / 2.4)) - 0.055, c * 12.92, c <= vec3<f32>(0.0031308));
}

// 4 × 4 ordered-dither threshold in [0, 1).
fn bayer4(pixel: vec2<u32>) -> f32 {
    var matrix = array<f32, 16>(0.0, 8.0, 2.0, 10.0, 12.0, 4.0, 14.0, 6.0, 3.0, 11.0, 1.0, 9.0, 15.0, 7.0, 13.0, 5.0);
    return (matrix[(pixel.y & 3u) * 4u + (pixel.x & 3u)] + 0.5) / 16.0;
}

@fragment
fn fs_main(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let pixel = vec2<u32>(position.xy);
    // Premultiplied, gamma-encoded.
    let source = textureLoad(intermediate, vec2<i32>(pixel), 0);
    // Unpremultiply; a fully transparent texel stays black.
    let straight = select(vec3<f32>(0.0), source.rgb / max(source.a, 1e-6), source.a > 0.0);

    // The vignette models light falloff, so it scales linear light.
    let centred = position.xy / max(post.size_px, vec2<f32>(1.0)) * 2.0 - 1.0;
    let falloff = 1.0 - post.vignette_strength * clamp(dot(centred, centred) * 0.5, 0.0, 1.0);
    let encoded = linear_to_srgb(srgb_to_linear(straight) * falloff);

    let dither = (bayer4(pixel) - 0.5) * post.dither_amplitude;
    let dithered = clamp(encoded + vec3<f32>(dither), vec3<f32>(0.0), vec3<f32>(1.0));
    return vec4<f32>(dithered * source.a, source.a);
}
