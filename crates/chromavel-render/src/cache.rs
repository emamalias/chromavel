//! The content cache (SPEC-RND-001 section 6, "Caches"): produced content per node and
//! content key, so that a frame is mostly compositing.

use std::collections::HashMap;

use chromavel_core::NodeId;

use crate::content::{Content, ContentKey};
use crate::texture::{TextureHandle, TextureStore, texture_bytes};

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
        let bytes = textures
            .iter()
            .filter_map(|handle| store.get(*handle))
            .map(|entry| texture_bytes(entry.width, entry.height))
            .sum();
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
