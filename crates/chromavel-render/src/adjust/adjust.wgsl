// The fused adjustment pass (SPEC-IMG-001 section 5, "Fusion"). The pipeline inserts
// the definitions' functions at DEFINITIONS and the chain's calls at CHAIN.
//
// Input: one mip level of an asset texture, premultiplied, gamma-encoded sRGB.
// Output: the adjusted texels of that level (or of a region of it), premultiplied.
// Every adjustment runs on straight color in f32, without clamping in between; the
// result is clamped once and premultiplied again (FR-7, FR-8).

struct Chain {
    // xy: the produced region's origin in texels of the level; z: the level.
    header: vec4<i32>,
    // One vec4 per instance of the chain, in order.
    params: array<vec4<f32>, 64>,
}

@group(0) @binding(0) var<uniform> chain: Chain;
@group(0) @binding(1) var source: texture_2d<f32>;

@vertex
fn vs_main(@builtin(vertex_index) vertex: u32) -> @builtin(position) vec4<f32> {
    // One triangle that covers the target: (-1, -1), (3, -1), (-1, 3).
    let corner = vec2<f32>(f32((vertex << 1u) & 2u), f32(vertex & 2u));
    return vec4<f32>(corner * 2.0 - 1.0, 0.0, 1.0);
}

// The sRGB transfer functions, extended to values outside 0 – 1 as `sign(x) f(|x|)`,
// so that unclamped intermediates survive them; arguments of `pow` are non-negative.
fn srgb_to_linear(c: vec3<f32>) -> vec3<f32> {
    let a = abs(c);
    let low = a / 12.92;
    let high = pow((a + 0.055) / 1.055, vec3<f32>(2.4));
    return sign(c) * select(high, low, a <= vec3<f32>(0.04045));
}

fn linear_to_srgb(c: vec3<f32>) -> vec3<f32> {
    let a = abs(c);
    let low = a * 12.92;
    let high = 1.055 * pow(a, vec3<f32>(1.0 / 2.4)) - 0.055;
    return sign(c) * select(high, low, a <= vec3<f32>(0.0031308));
}

// Luma with the Rec. 709 coefficients (SPEC-IMG-001 section 6).
fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

//#DEFINITIONS

@fragment
fn fs_main(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let texel = vec2<i32>(position.xy) + chain.header.xy;
    let source_texel = textureLoad(source, texel, chain.header.z);
    let a = source_texel.a;
    var c = vec3<f32>(0.0);
    if a > 0.0 {
        c = source_texel.rgb / a;
    }
    //#CHAIN
    c = clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
    return vec4<f32>(c * a, a);
}
