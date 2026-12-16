//! The content atlas: small produced content (shape rasters up to
//! [`MAX_ATLAS_CONTENT`] texels on a side) packed into shared pages, so that many
//! nodes draw from one texture in one instanced draw (SPEC-RND-001 TR-2).

use chromavel_core::Rect;
use etagere::{AllocId, BucketedAtlasAllocator, size2};

use crate::texture::{Binding, Sampling, TextureHandle, TextureStore, Usage, texture_bytes};

/// Edge of an atlas page in texels; within the WebGL2 baseline's 2,048 limit.
pub(crate) const PAGE_SIZE: u32 = 2048;
/// Largest content placed in the atlas, per side.
pub(crate) const MAX_ATLAS_CONTENT: u32 = 256;
/// Transparent texels around each placement, so that linear sampling at a content's
/// edge never reads its neighbor.
const GUTTER: u32 = 1;

/// One placement, owned by a cache entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct AtlasSlot {
    pub(crate) page: TextureHandle,
    id: AllocId,
    /// Bytes of the placement with its gutter, for the cache's accounting.
    pub(crate) bytes: u64,
}

struct Page {
    texture: TextureHandle,
    allocator: BucketedAtlasAllocator,
}

/// Pages of packed content.
#[derive(Default)]
pub(crate) struct ContentAtlas {
    pages: Vec<Page>,
}

impl ContentAtlas {
    /// Places `width` × `height` premultiplied pixels; `None` if they are too large for
    /// the atlas. Returns the page, the slot and the content's texture coordinates.
    pub(crate) fn place(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        binding: &Binding,
        store: &mut TextureStore,
        (width, height): (u32, u32),
        rgba: &[u8],
    ) -> Option<(AtlasSlot, Rect)> {
        if width == 0 || height == 0 || width > MAX_ATLAS_CONTENT || height > MAX_ATLAS_CONTENT {
            return None;
        }
        let (outer_w, outer_h) = (width + 2 * GUTTER, height + 2 * GUTTER);
        let size = size2(i32::try_from(outer_w).ok()?, i32::try_from(outer_h).ok()?);
        let (index, allocation) = match self
            .pages
            .iter_mut()
            .enumerate()
            .find_map(|(index, page)| page.allocator.allocate(size).map(|a| (index, a)))
        {
            Some(found) => found,
            None => {
                let side = i32::try_from(PAGE_SIZE).ok()?;
                let mut allocator = BucketedAtlasAllocator::new(size2(side, side));
                let allocation = allocator.allocate(size)?;
                let texture = store.create(
                    device,
                    binding,
                    PAGE_SIZE,
                    PAGE_SIZE,
                    Usage::Content,
                    Sampling::Linear,
                );
                self.pages.push(Page { texture, allocator });
                (self.pages.len() - 1, allocation)
            }
        };
        let page = &self.pages[index];
        let entry = store.get(page.texture)?;
        let x = u32::try_from(allocation.rectangle.min.x).ok()?;
        let y = u32::try_from(allocation.rectangle.min.y).ok()?;
        // The placement with its gutter cleared: freed placements leave old pixels.
        let row = usize::try_from(outer_w * 4).ok()?;
        let inner = usize::try_from(width * 4).ok()?;
        let mut padded = vec![0_u8; row * usize::try_from(outer_h).ok()?];
        for (line, source) in rgba.chunks_exact(inner).enumerate() {
            let start = (line + 1) * row + 4;
            padded[start..start + inner].copy_from_slice(source);
        }
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &entry.texture,
                mip_level: 0,
                origin: wgpu::Origin3d { x, y, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            &padded,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(outer_w * 4),
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width: outer_w,
                height: outer_h,
                depth_or_array_layers: 1,
            },
        );
        let page_size = f64::from(PAGE_SIZE);
        let (u0, v0) = (f64::from(x + GUTTER), f64::from(y + GUTTER));
        let uv = Rect::new(
            u0 / page_size,
            v0 / page_size,
            (u0 + f64::from(width)) / page_size,
            (v0 + f64::from(height)) / page_size,
        );
        Some((
            AtlasSlot {
                page: page.texture,
                id: allocation.id,
                bytes: texture_bytes(outer_w, outer_h),
            },
            uv,
        ))
    }

    /// Returns `slots` to their pages; pages left empty are freed.
    pub(crate) fn release(
        &mut self,
        store: &mut TextureStore,
        slots: impl IntoIterator<Item = AtlasSlot>,
    ) {
        for slot in slots {
            if let Some(page) = self.pages.iter_mut().find(|page| page.texture == slot.page) {
                page.allocator.deallocate(slot.id);
            }
        }
        self.pages.retain(|page| {
            let keep = !page.allocator.is_empty();
            if !keep {
                store.free(page.texture);
            }
            keep
        });
    }
}
