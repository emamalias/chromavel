//! The instanced quad pipeline with premultiplied blending (SPEC-RND-001 step 3).
//!
//! Every draw of the compositor is a run of textured quads: content, swatches
//! (backgrounds and outlines) and isolated groups composited into their parent. One
//! pipeline exists per output format: `Rgba8Unorm` for offscreen targets, and the
//! surface's format when it differs.

use chromavel_core::{Affine, Rect};

use crate::texture::Binding;

/// Bytes of one instance: three `vec4<f32>`.
pub(crate) const INSTANCE_BYTES: u64 = 48;

/// One quad: the unit square mapped into a target's pixels, the texture region it shows
/// and its opacity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Instance {
    /// Maps the unit square to target pixels, y down.
    pub(crate) to_pixels: Affine,
    /// Texture coordinates of the unit square's (0, 0) and (1, 1) corners.
    pub(crate) uv: Rect,
    pub(crate) opacity: f32,
}

impl Instance {
    /// Appends the instance's vertex data for a target of `size` pixels.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "GPU vertex data is f32; coordinates are far below f32's range"
    )]
    pub(crate) fn write(&self, size: [u32; 2], out: &mut Vec<u8>) {
        // Pixels to clip space: x from 0..w to -1..1, y from 0..h to 1..-1.
        let to_clip = Affine::new([
            2.0 / f64::from(size[0].max(1)),
            0.0,
            0.0,
            -2.0 / f64::from(size[1].max(1)),
            -1.0,
            1.0,
        ]);
        let [a, b, c, d, e, f] = (to_clip * self.to_pixels).as_coeffs();
        let values = [
            a as f32,
            b as f32,
            c as f32,
            d as f32,
            e as f32,
            f as f32,
            self.opacity,
            0.0,
            self.uv.x0 as f32,
            self.uv.y0 as f32,
            self.uv.x1 as f32,
            self.uv.y1 as f32,
        ];
        for value in values {
            out.extend_from_slice(&value.to_le_bytes());
        }
    }
}

/// The quad pipelines, created for each output format on first use.
pub(crate) struct QuadPipelines {
    layout: wgpu::PipelineLayout,
    module: wgpu::ShaderModule,
    pipelines: Vec<(wgpu::TextureFormat, wgpu::RenderPipeline)>,
}

impl QuadPipelines {
    pub(crate) fn new(device: &wgpu::Device, binding: &Binding) -> Self {
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("compositor quads"),
            bind_group_layouts: &[Some(&binding.layout)],
            ..wgpu::PipelineLayoutDescriptor::default()
        });
        let module = device.create_shader_module(wgpu::include_wgsl!("shaders/quad.wgsl"));
        Self {
            layout,
            module,
            pipelines: Vec::new(),
        }
    }

    /// The pipeline that draws into `format`.
    pub(crate) fn get(
        &mut self,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
    ) -> &wgpu::RenderPipeline {
        let index = match self.pipelines.iter().position(|(f, _)| *f == format) {
            Some(index) => index,
            None => {
                let pipeline = self.create(device, format);
                self.pipelines.push((format, pipeline));
                self.pipelines.len() - 1
            }
        };
        &self.pipelines[index].1
    }

    fn create(&self, device: &wgpu::Device, format: wgpu::TextureFormat) -> wgpu::RenderPipeline {
        let attributes = wgpu::vertex_attr_array![
            0 => Float32x4,
            1 => Float32x4,
            2 => Float32x4,
        ];
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("compositor quads"),
            layout: Some(&self.layout),
            vertex: wgpu::VertexState {
                module: &self.module,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: INSTANCE_BYTES,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &attributes,
                })],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                ..wgpu::PrimitiveState::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &self.module,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn floats(bytes: &[u8]) -> Vec<f32> {
        bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|chunk| f32::from_le_bytes(*chunk))
            .collect()
    }

    #[test]
    fn a_full_target_quad_covers_clip_space() {
        let instance = Instance {
            to_pixels: Affine::scale_non_uniform(200.0, 100.0),
            uv: Rect::new(0.0, 0.0, 1.0, 1.0),
            opacity: 0.5,
        };
        let mut out = Vec::new();
        instance.write([200, 100], &mut out);
        assert_eq!(out.len() as u64, INSTANCE_BYTES);
        // Linear part (2, 0; 0, -2), offset (-1, 1): (0, 0) at the top-left corner.
        assert_eq!(
            floats(&out),
            [2.0, 0.0, 0.0, -2.0, -1.0, 1.0, 0.5, 0.0, 0.0, 0.0, 1.0, 1.0]
        );
    }
}
