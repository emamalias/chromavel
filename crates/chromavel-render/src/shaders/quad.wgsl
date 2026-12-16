// The compositor's only pipeline (SPEC-RND-001 step 3): instanced, textured quads.
// Colour handling (ADR-009): textures hold gamma-encoded sRGB with premultiplied alpha,
// and the output is blended with One / OneMinusSrcAlpha, so scaling all four channels
// by the opacity keeps the result premultiplied.

@group(0) @binding(0) var content: texture_2d<f32>;
@group(0) @binding(1) var content_sampler: sampler;

struct Instance {
    // Columns of the linear part of the unit square's transform to clip space.
    @location(0) linear: vec4<f32>,
    // xy: translation in clip space; z: opacity.
    @location(1) offset_opacity: vec4<f32>,
    // Texture coordinates of the unit square's (0, 0) and (1, 1) corners.
    @location(2) uv: vec4<f32>,
}

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) opacity: f32,
}

@vertex
fn vs_main(@builtin(vertex_index) vertex: u32, instance: Instance) -> VertexOutput {
    // Triangle strip over the unit square: (0, 0), (1, 0), (0, 1), (1, 1).
    let corner = vec2<f32>(f32(vertex & 1u), f32((vertex >> 1u) & 1u));
    let transform = mat2x2<f32>(instance.linear.xy, instance.linear.zw);
    var out: VertexOutput;
    out.position = vec4<f32>(transform * corner + instance.offset_opacity.xy, 0.0, 1.0);
    out.uv = mix(instance.uv.xy, instance.uv.zw, corner);
    out.opacity = instance.offset_opacity.z;
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    return textureSample(content, content_sampler, in.uv) * in.opacity;
}
