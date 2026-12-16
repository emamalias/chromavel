//! GPU textures with their bind groups and byte accounting (SPEC-RND-001 step 2).
//!
//! Every texture the compositor samples (content, swatch pages, isolation targets) lives
//! in one [`TextureStore`] and is named by a [`TextureHandle`]. A handle carries a
//! generation, so a handle kept after its texture was freed names nothing rather than
//! a newer texture in the same slot.

/// Format of every texture the compositor creates (SPEC-RND-001 section 5, "Target
/// formats in M2.4"): 8-bit, gamma-encoded values stored as they are.
pub(crate) const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// Bytes per texel of [`FORMAT`].
pub(crate) const BYTES_PER_TEXEL: u64 = 4;

/// A texture in the renderer's store.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TextureHandle {
    index: u32,
    generation: u32,
}

impl TextureHandle {
    /// A handle that names no texture; drawing it draws nothing.
    pub(crate) const NONE: Self = Self {
        index: u32::MAX,
        generation: u32::MAX,
    };
}

/// How a texture is sampled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Sampling {
    /// Bilinear, clamped to the edge: content and isolation targets.
    Linear,
    /// Nearest texel, repeating: the screen-mode checkerboard.
    NearestRepeat,
}

/// What a texture is for, which decides its usages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Usage {
    /// Written by uploads, sampled.
    Content,
    /// Rendered to, sampled, and copied from for read-back.
    Target,
}

struct Slot {
    generation: u32,
    entry: Option<Entry>,
}

pub(crate) struct Entry {
    pub(crate) texture: wgpu::Texture,
    pub(crate) view: wgpu::TextureView,
    pub(crate) bind_group: wgpu::BindGroup,
    pub(crate) width: u32,
    pub(crate) height: u32,
    bytes: u64,
}

/// The bind group layout and samplers that every texture's bind group uses.
pub(crate) struct Binding {
    pub(crate) layout: wgpu::BindGroupLayout,
    linear: wgpu::Sampler,
    nearest_repeat: wgpu::Sampler,
}

impl Binding {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("compositor texture"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let linear = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("compositor linear"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..wgpu::SamplerDescriptor::default()
        });
        let nearest_repeat = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("compositor nearest repeat"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            ..wgpu::SamplerDescriptor::default()
        });
        Self {
            layout,
            linear,
            nearest_repeat,
        }
    }
}

/// All textures, with the bytes they hold.
#[derive(Default)]
pub(crate) struct TextureStore {
    slots: Vec<Slot>,
    free: Vec<u32>,
    bytes: u64,
}

impl TextureStore {
    /// Creates a `width` × `height` texture; sizes must be within the device limits.
    pub(crate) fn create(
        &mut self,
        device: &wgpu::Device,
        binding: &Binding,
        width: u32,
        height: u32,
        usage: Usage,
        sampling: Sampling,
    ) -> TextureHandle {
        let usages = match usage {
            Usage::Content => wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            Usage::Target => {
                wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::COPY_SRC
            }
        };
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(match usage {
                Usage::Content => "compositor content",
                Usage::Target => "compositor target",
            }),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: usages,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &binding.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(match sampling {
                        Sampling::Linear => &binding.linear,
                        Sampling::NearestRepeat => &binding.nearest_repeat,
                    }),
                },
            ],
        });
        let bytes = texture_bytes(width, height);
        self.bytes += bytes;
        let entry = Entry {
            texture,
            view,
            bind_group,
            width,
            height,
            bytes,
        };
        if let Some(index) = self.free.pop() {
            let slot = &mut self.slots[index as usize];
            slot.entry = Some(entry);
            TextureHandle {
                index,
                generation: slot.generation,
            }
        } else {
            let index = u32::try_from(self.slots.len()).unwrap_or(u32::MAX);
            self.slots.push(Slot {
                generation: 0,
                entry: Some(entry),
            });
            TextureHandle {
                index,
                generation: 0,
            }
        }
    }

    /// The texture named by `handle`, if it still exists.
    pub(crate) fn get(&self, handle: TextureHandle) -> Option<&Entry> {
        let slot = self.slots.get(handle.index as usize)?;
        if slot.generation == handle.generation {
            slot.entry.as_ref()
        } else {
            None
        }
    }

    /// Frees the texture; later lookups of `handle` find nothing.
    pub(crate) fn free(&mut self, handle: TextureHandle) {
        let Some(slot) = self.slots.get_mut(handle.index as usize) else {
            return;
        };
        if slot.generation != handle.generation {
            return;
        }
        if let Some(entry) = slot.entry.take() {
            self.bytes -= entry.bytes;
            entry.texture.destroy();
            slot.generation = slot.generation.wrapping_add(1);
            self.free.push(handle.index);
        }
    }

    /// Bytes held by all textures.
    pub(crate) fn bytes(&self) -> u64 {
        self.bytes
    }

    /// Number of live textures.
    pub(crate) fn len(&self) -> usize {
        self.slots.len() - self.free.len()
    }
}

/// Bytes of a `width` × `height` texture of [`FORMAT`].
pub(crate) fn texture_bytes(width: u32, height: u32) -> u64 {
    u64::from(width) * u64::from(height) * BYTES_PER_TEXEL
}
