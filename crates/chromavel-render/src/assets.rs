//! Asset textures (SPEC-AST-001 step 7, section 5 "Asset textures"): decoded images
//! with their mip chains, by asset hash, least recently used under their own byte
//! budget, beside the content cache.
//!
//! The renderer never decodes: the host uploads pixels a decode job produced
//! ([`crate::Renderer::upload_image`]). The image producer looks textures up through
//! [`crate::ProduceContext::asset`]; a miss is recorded as *wanted*, and the session asks
//! for a decode of each wanted asset ([`crate::Renderer::take_wanted_assets`]).

use std::collections::{BTreeSet, HashMap, HashSet};

use chromavel_core::AssetHash;

use crate::texture::{TextureHandle, TextureStore};

/// The texture of an asset, as the image producer sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AssetTexture {
    /// The texture, with its full mip chain.
    pub texture: TextureHandle,
    /// Width of level 0 in texels.
    pub width: u32,
    /// Height of level 0 in texels.
    pub height: u32,
}

/// Decoded pixels of an asset for [`crate::Renderer::upload_image`]: what a decode job
/// returns.
#[derive(Clone, Copy, Debug)]
pub struct AssetImage<'a> {
    /// Width of level 0.
    pub width: u32,
    /// Height of level 0.
    pub height: u32,
    /// Number of mip levels: the full chain down to 1 × 1.
    pub levels: u32,
    /// Premultiplied RGBA8, rows top to bottom, all levels concatenated from level 0.
    pub pixels: &'a [u8],
}

struct Entry {
    texture: AssetTexture,
    bytes: u64,
    last_used: u64,
}

/// Asset textures by hash, and the assets asked for but not uploaded.
#[derive(Default)]
pub(crate) struct AssetTextures {
    entries: HashMap<AssetHash, Entry>,
    bytes: u64,
    wanted: BTreeSet<AssetHash>,
}

impl AssetTextures {
    /// The texture of `hash`, marked as used in `frame`; a miss marks the asset wanted.
    pub(crate) fn get(&mut self, hash: AssetHash, frame: u64) -> Option<AssetTexture> {
        if let Some(entry) = self.entries.get_mut(&hash) {
            entry.last_used = frame;
            Some(entry.texture)
        } else {
            self.wanted.insert(hash);
            None
        }
    }

    /// Whether `hash` has a texture.
    /// The level-0 size of `hash`'s texture, without marking it used or wanted.
    pub(crate) fn size_of(&self, hash: AssetHash) -> Option<[u32; 2]> {
        self.entries
            .get(&hash)
            .map(|entry| [entry.texture.width, entry.texture.height])
    }

    pub(crate) fn contains(&self, hash: AssetHash) -> bool {
        self.entries.contains_key(&hash)
    }

    /// Stores the texture of `hash`, used in `frame`; returns the texture it replaces,
    /// already freed.
    pub(crate) fn insert(
        &mut self,
        store: &mut TextureStore,
        hash: AssetHash,
        texture: AssetTexture,
        frame: u64,
    ) -> Option<TextureHandle> {
        let bytes = store.bytes_of(texture.texture);
        self.bytes += bytes;
        self.wanted.remove(&hash);
        let old = self.entries.insert(
            hash,
            Entry {
                texture,
                bytes,
                last_used: frame,
            },
        )?;
        self.bytes -= old.bytes;
        store.free(old.texture.texture);
        Some(old.texture.texture)
    }

    /// Evicts least-recently-used textures not used in `frame` and not in `shown`
    /// (shown by cached content the frame draws) until the textures hold at most
    /// `limit` bytes or only those of `frame` are left. Returns the textures evicted,
    /// already freed.
    pub(crate) fn evict(
        &mut self,
        store: &mut TextureStore,
        limit: u64,
        frame: u64,
        shown: &HashSet<TextureHandle>,
    ) -> Vec<TextureHandle> {
        if self.bytes <= limit {
            return Vec::new();
        }
        let mut candidates: Vec<(u64, AssetHash)> = self
            .entries
            .iter()
            .filter(|(_, entry)| entry.last_used < frame && !shown.contains(&entry.texture.texture))
            .map(|(hash, entry)| (entry.last_used, *hash))
            .collect();
        candidates.sort_unstable();
        let mut evicted = Vec::new();
        for (_, hash) in candidates {
            if self.bytes <= limit {
                break;
            }
            if let Some(entry) = self.entries.remove(&hash) {
                self.bytes -= entry.bytes;
                store.free(entry.texture.texture);
                evicted.push(entry.texture.texture);
            }
        }
        evicted
    }

    /// The assets the image producer found without a texture since the last call.
    pub(crate) fn take_wanted(&mut self) -> Vec<AssetHash> {
        std::mem::take(&mut self.wanted).into_iter().collect()
    }

    /// Bytes of all asset textures, with their mip levels.
    pub(crate) fn bytes(&self) -> u64 {
        self.bytes
    }

    /// Number of asset textures.
    pub(crate) fn len(&self) -> usize {
        self.entries.len()
    }
}
