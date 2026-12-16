//! Swatches: solid colors as content (SPEC-RND-001 section 5, "Swatches").
//!
//! One texture holds one texel per color. A swatch's content samples the center of its
//! texel at all four corners, so every pixel of the quad gets exactly that color and
//! solid content of every color batches into one draw.

use std::collections::HashMap;

use chromavel_core::{Color, Rect};

use crate::content::Content;
use crate::texture::{Binding, Sampling, TextureHandle, TextureStore, Usage};

/// Edge length of the atlas in texels: 65,536 colors in 256 KiB.
pub(crate) const ATLAS_SIZE: u32 = 256;

/// `color` as premultiplied, gamma-encoded 8-bit values (ADR-009), each component
/// clamped to 0 – 1 and rounded to the nearest code value.
#[must_use]
pub fn premultiplied_rgba8(color: Color) -> [u8; 4] {
    let alpha = unit(color.a());
    let code = |value: f32| {
        // In 0..=255 after clamping, so the cast neither truncates nor wraps.
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "clamped to 0..=255 first"
        )]
        let code = (unit(value) * 255.0).round() as u8;
        code
    };
    [
        code(color.r() * alpha),
        code(color.g() * alpha),
        code(color.b() * alpha),
        code(alpha),
    ]
}

fn unit(value: f32) -> f32 {
    if value.is_nan() {
        0.0
    } else {
        value.clamp(0.0, 1.0)
    }
}

/// The swatch atlas.
pub(crate) struct SwatchAtlas {
    texture: TextureHandle,
    cells: HashMap<[u8; 4], u32>,
}

impl SwatchAtlas {
    pub(crate) fn new(device: &wgpu::Device, binding: &Binding, store: &mut TextureStore) -> Self {
        Self {
            texture: store.create(
                device,
                binding,
                ATLAS_SIZE,
                ATLAS_SIZE,
                Usage::Content,
                Sampling::Linear,
            ),
            cells: HashMap::new(),
        }
    }

    /// Content of one color over the unit square. `None` when the atlas is full; the
    /// caller then [resets](Self::reset) it together with everything that used it.
    pub(crate) fn swatch(
        &mut self,
        queue: &wgpu::Queue,
        store: &TextureStore,
        color: Color,
    ) -> Option<Content> {
        let rgba = premultiplied_rgba8(color);
        let cell = match self.cells.get(&rgba) {
            Some(cell) => *cell,
            None => {
                let cell = u32::try_from(self.cells.len()).ok()?;
                if cell >= ATLAS_SIZE * ATLAS_SIZE {
                    return None;
                }
                let entry = store.get(self.texture)?;
                queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &entry.texture,
                        mip_level: 0,
                        origin: wgpu::Origin3d {
                            x: cell % ATLAS_SIZE,
                            y: cell / ATLAS_SIZE,
                            z: 0,
                        },
                        aspect: wgpu::TextureAspect::All,
                    },
                    &rgba,
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(4),
                        rows_per_image: None,
                    },
                    wgpu::Extent3d {
                        width: 1,
                        height: 1,
                        depth_or_array_layers: 1,
                    },
                );
                self.cells.insert(rgba, cell);
                cell
            }
        };
        let size = f64::from(ATLAS_SIZE);
        let u = (f64::from(cell % ATLAS_SIZE) + 0.5) / size;
        let v = (f64::from(cell / ATLAS_SIZE) + 0.5) / size;
        Some(Content {
            texture: self.texture,
            local_rect: Rect::new(0.0, 0.0, 1.0, 1.0),
            uv: Rect::new(u, v, u, v),
            scale: 1.0,
        })
    }

    /// Forgets every color; content made from earlier swatches must be dropped too.
    pub(crate) fn reset(&mut self) {
        self.cells.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn premultiplies_and_rounds() {
        assert_eq!(
            premultiplied_rgba8(Color::new(1.0, 0.0, 0.0, 0.5)),
            [128, 0, 0, 128]
        );
        assert_eq!(premultiplied_rgba8(Color::WHITE), [255, 255, 255, 255]);
        assert_eq!(
            premultiplied_rgba8(Color::new(0.2, 0.4, 0.6, 0.0)),
            [0, 0, 0, 0]
        );
    }

    #[test]
    fn out_of_range_and_nan_components_clamp() {
        assert_eq!(
            premultiplied_rgba8(Color::new(2.0, -1.0, f32::NAN, 1.0)),
            [255, 0, 0, 255]
        );
    }
}
