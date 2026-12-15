// Scene pass of the M1.4 spike: draws the textured quads into the intermediate target.
// Colour handling (ADR-009): the content texture holds gamma-encoded sRGB with
// premultiplied alpha; tints are gamma-encoded and straight; the output is
// gamma-encoded and premultiplied, blended with One / OneMinusSrcAlpha.

struct Viewport {
    // Canvas size in CSS pixels; the scene is laid out in CSS pixels, so the
    // device-pixel ratio changes only the resolution of the target.
    size_css_px: vec2<f32>,
    unused: vec2<f32>,
}

@group(0) @binding(0) var<uniform> viewport: Viewport;
@group(0) @binding(1) var content: texture_2d<f32>;
@group(0) @binding(2) var content_sampler: sampler;

struct Instance {
    // Columns of the 2 × 2 transform of the unit square, in CSS pixels.
    @location(0) linear: vec4<f32>,
    // xy: centre relative to the canvas centre in CSS pixels, y down; z: opacity.
    @location(1) translation_opacity: vec4<f32>,
    // rgb: tint, gamma-encoded, straight.
    @location(2) tint: vec4<f32>,
}

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) tint: vec3<f32>,
    @location(2) opacity: f32,
}

@vertex
fn vs_main(@builtin(vertex_index) vertex: u32, instance: Instance) -> VertexOutput {
    // Triangle strip over the unit square: (0, 0), (1, 0), (0, 1), (1, 1).
    let corner = vec2<f32>(f32(vertex & 1u), f32((vertex >> 1u) & 1u));
    let transform = mat2x2<f32>(instance.linear.xy, instance.linear.zw);
    let offset_css_px = transform * (corner - vec2<f32>(0.5)) + instance.translation_opacity.xy;
    // The viewport is at least one CSS pixel (SpikeRenderer::resize), so the division is safe.
    let clip = offset_css_px / (viewport.size_css_px * 0.5) * vec2<f32>(1.0, -1.0);

    var out: VertexOutput;
    out.position = vec4<f32>(clip, 0.0, 1.0);
    out.uv = corner;
    out.tint = instance.tint.rgb;
    out.opacity = instance.translation_opacity.z;
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    // Premultiplied texel: scaling rgb by the tint and all four channels by the
    // opacity keeps it premultiplied.
    let texel = textureSample(content, content_sampler, in.uv);
    return vec4<f32>(texel.rgb * in.tint, texel.a) * in.opacity;
}
