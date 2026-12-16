//! The content cache (SPEC-RND-001 section 6, "Caches"): produced content per node and
//! content key, so that a frame is mostly compositing.

use std::collections::{HashMap, HashSet};

use chromavel_core::NodeId;

use crate::content::{Content, ContentKey};
use crate::texture::{TextureHandle, TextureStore};

/// One cached production.
struct Entry {
    /// `None`: the producer said the node draws nothing.
    content: Option<Content>,
    /// Textures owned by the entry, freed with it.
    textures: Vec<TextureHandle>,
    bytes: u64,
    last_used: u64,
}

/// Content by node and key.
#[derive(Default)]
pub(crate) struct ContentCache {
    entries: HashMap<(NodeId, ContentKey), Entry>,
    bytes: u64,
}

impl ContentCache {
    /// The cached content of `node` under `key`, marked as used in `frame`:
    /// `Some(None)` for a node that draws nothing, `None` on a miss.
    pub(crate) fn get(
        &mut self,
        node: NodeId,
        key: ContentKey,
        frame: u64,
    ) -> Option<Option<Content>> {
        let entry = self.entries.get_mut(&(node, key))?;
        entry.last_used = frame;
        Some(entry.content)
    }

    /// Stores a production that owns `textures`.
    pub(crate) fn insert(
        &mut self,
        store: &mut TextureStore,
        node: NodeId,
        key: ContentKey,
        content: Option<Content>,
        textures: Vec<TextureHandle>,
        frame: u64,
    ) {
        let bytes = textures.iter().map(|handle| store.bytes_of(*handle)).sum();
        self.bytes += bytes;
        if let Some(old) = self.entries.insert(
            (node, key),
            Entry {
                content,
                textures,
                bytes,
                last_used: frame,
            },
        ) {
            self.release(store, old);
        }
    }

    fn release(&mut self, store: &mut TextureStore, entry: Entry) {
        self.bytes -= entry.bytes;
        for handle in entry.textures {
            store.free(handle);
        }
    }

    /// Drops the entries of `nodes` (invalidation).
    pub(crate) fn remove_nodes(&mut self, store: &mut TextureStore, nodes: &[NodeId]) {
        if nodes.is_empty() {
            return;
        }
        let nodes: HashSet<NodeId> = nodes.iter().copied().collect();
        let keys: Vec<(NodeId, ContentKey)> = self
            .entries
            .keys()
            .filter(|(node, _)| nodes.contains(node))
            .copied()
            .collect();
        self.remove(store, &keys);
    }

    /// Drops the entries whose content shows `texture`, which they do not own: an
    /// asset texture that was evicted or replaced.
    pub(crate) fn remove_showing(&mut self, store: &mut TextureStore, texture: TextureHandle) {
        let keys: Vec<(NodeId, ContentKey)> = self
            .entries
            .iter()
            .filter(|(_, entry)| {
                entry
                    .content
                    .is_some_and(|content| content.texture == texture)
            })
            .map(|(key, _)| *key)
            .collect();
        self.remove(store, &keys);
    }

    /// Evicts least-recently-used entries not used in `frame` until the entries hold at
    /// most `limit` bytes or only entries of `frame` are left (TR-3). Returns the
    /// number evicted.
    pub(crate) fn evict(&mut self, store: &mut TextureStore, limit: u64, frame: u64) -> u32 {
        if self.bytes <= limit {
            return 0;
        }
        let mut candidates: Vec<(u64, (NodeId, ContentKey), u64)> = self
            .entries
            .iter()
            .filter(|(_, entry)| entry.last_used < frame && entry.bytes > 0)
            .map(|(key, entry)| (entry.last_used, *key, entry.bytes))
            .collect();
        candidates.sort_unstable_by_key(|&(last_used, _, _)| last_used);
        let mut excess = self.bytes - limit;
        let mut keys = Vec::new();
        for (_, key, bytes) in candidates {
            if excess == 0 {
                break;
            }
            excess = excess.saturating_sub(bytes);
            keys.push(key);
        }
        self.remove(store, &keys);
        u32::try_from(keys.len()).unwrap_or(u32::MAX)
    }

    fn remove(&mut self, store: &mut TextureStore, keys: &[(NodeId, ContentKey)]) {
        for key in keys {
            if let Some(entry) = self.entries.remove(key) {
                self.release(store, entry);
            }
        }
    }

    /// Drops every entry.
    pub(crate) fn clear(&mut self, store: &mut TextureStore) {
        let entries: Vec<Entry> = self.entries.drain().map(|(_, entry)| entry).collect();
        for entry in entries {
            self.release(store, entry);
        }
    }

    /// Bytes of the textures the entries own.
    pub(crate) fn bytes(&self) -> u64 {
        self.bytes
    }

    /// Number of entries.
    pub(crate) fn len(&self) -> usize {
        self.entries.len()
    }
}
