//! Execution of fused adjustment chains (SPEC-IMG-001 section 5, "Execution"): the
//! pipeline cache (TR-12), the shared uniform buffer, the pass and its counters, and
//! the chains that failed (FR-18).

use std::collections::HashSet;

use super::{AdjustmentDef, MAX_CHAIN, assemble};
use crate::texture::FORMAT;

/// Pipelines kept at most (TR-12).
const MAX_PIPELINES: usize = 64;

/// Bytes of the uniform block: a header `vec4<i32>` and 64 `vec4<f32>`.
const UNIFORM_LEN: usize = 16 + 16 * MAX_CHAIN;
/// [`UNIFORM_LEN`] for `wgpu`.
const UNIFORM_BYTES: u64 = UNIFORM_LEN as u64;

struct Cached {
    ids: Vec<String>,
    pipeline: wgpu::RenderPipeline,
    last_used: u64,
}

/// What one pass reads and writes.
pub(crate) struct PassSpec<'a> {
    /// The asset texture's view, with every level.
    pub(crate) source: &'a wgpu::TextureView,
    /// The result texture.
    pub(crate) target: &'a wgpu::Texture,
    /// The produced region's origin in texels of `level`.
    pub(crate) origin: [i32; 2],
    /// The source level.
    pub(crate) level: u32,
    /// Each chain instance's uniform values, in order.
    pub(crate) params: &'a [[f32; 4]],
}

/// GPU state of the adjustment pipeline, rebuilt with the device.
pub(crate) struct AdjustPipelines {
    layout: wgpu::BindGroupLayout,
    pipeline_layout: wgpu::PipelineLayout,
    uniforms: wgpu::Buffer,
    cache: Vec<Cached>,
    failed: HashSet<Vec<String>>,
    /// Pipelines compiled since the device was created.
    pub(crate) compiled: u32,
    /// Passes since the counter was last reset (once per frame).
    pub(crate) passes: u32,
    /// Chains that failed, since the device was created.
    pub(crate) failures: u32,
    /// Failures not yet taken by [`crate::Renderer::take_adjustment_failures`].
    pub(crate) untaken: u32,
}

impl AdjustPipelines {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("adjustment chain"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: wgpu::BufferSize::new(UNIFORM_BYTES),
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("adjustment chain"),
            bind_group_layouts: &[Some(&layout)],
            ..wgpu::PipelineLayoutDescriptor::default()
        });
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("adjustment chain"),
            size: UNIFORM_BYTES,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            layout,
            pipeline_layout,
            uniforms,
            cache: Vec::new(),
            failed: HashSet::new(),
            compiled: 0,
            passes: 0,
            failures: 0,
            untaken: 0,
        }
    }

    /// The index of the pipeline of `chain` in the cache, compiling it when needed;
    /// `None` for a chain that failed (FR-18).
    pub(crate) fn pipeline(
        &mut self,
        device: &wgpu::Device,
        chain: &[&dyn AdjustmentDef],
        frame: u64,
    ) -> Option<usize> {
        let ids: Vec<String> = chain.iter().map(|def| def.id().to_owned()).collect();
        if let Some(index) = self.cache.iter().position(|cached| cached.ids == ids) {
            self.cache[index].last_used = frame;
            return Some(index);
        }
        if self.failed.contains(&ids) {
            return None;
        }
        let Ok(source) = assemble(chain) else {
            self.failed.insert(ids);
            self.failures += 1;
            self.untaken += 1;
            return None;
        };
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("adjustment chain"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("adjustment chain"),
            layout: Some(&self.pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: FORMAT,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        self.compiled += 1;
        if self.cache.len() >= MAX_PIPELINES
            && let Some(oldest) = self
                .cache
                .iter()
                .enumerate()
                .min_by_key(|(_, cached)| cached.last_used)
                .map(|(index, _)| index)
        {
            self.cache.swap_remove(oldest);
        }
        self.cache.push(Cached {
            ids,
            pipeline,
            last_used: frame,
        });
        Some(self.cache.len() - 1)
    }

    /// Runs the pipeline at `index` (from [`Self::pipeline`]) as one pass and submits it.
    pub(crate) fn run(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        index: usize,
        spec: &PassSpec<'_>,
    ) {
        let mut bytes = Vec::with_capacity(UNIFORM_LEN);
        #[expect(clippy::cast_possible_wrap, reason = "levels are below 32")]
        let header = [spec.origin[0], spec.origin[1], spec.level as i32, 0];
        for value in header {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        for params in spec.params.iter().take(MAX_CHAIN) {
            for value in params {
                bytes.extend_from_slice(&value.to_le_bytes());
            }
        }
        bytes.resize(UNIFORM_LEN, 0);
        queue.write_buffer(&self.uniforms, 0, &bytes);
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("adjustment chain"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.uniforms.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(spec.source),
                },
            ],
        });
        let view = spec
            .target
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("adjustment chain"),
        });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("adjustment chain"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..wgpu::RenderPassDescriptor::default()
            });
            pass.set_pipeline(&self.cache[index].pipeline);
            pass.set_bind_group(0, &bind_group, &[]);
            pass.draw(0..3, 0..1);
        }
        queue.submit([encoder.finish()]);
        self.passes += 1;
    }
}
