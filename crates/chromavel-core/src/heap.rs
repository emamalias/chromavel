//! Heap memory estimates, for the history budget (SPEC-ENG-002 FR-11,
//! TR-3).
//!
//! [`HeapSize::heap_size`] counts the bytes a value has allocated, not its
//! own size: vectors and strings by capacity, ordered maps by their nodes.
//! Values that own nothing report 0.

use std::collections::BTreeMap;
use std::mem::size_of;

use crate::adjust::AdjustmentInstance;
use crate::asset::{AssetHash, AssetRef};
use crate::document::Page;
use crate::extension::Value;
use crate::guide::Guide;
use crate::id::{NodeId, PageId};
use crate::node::{Node, NodeKind, ParentRef, TextStyle};
use crate::op::Op;
use crate::paint::{Paint, Stroke};
use crate::patch::{CommonPatch, DocumentPatch, KindPatch, PagePatch, PropPatch};
use crate::transaction::{Label, OriginKind, PluginId, Transaction};

/// Bytes allocated on the heap by a value, beyond `size_of` the value itself.
pub trait HeapSize {
    /// The estimate.
    fn heap_size(&self) -> usize;
}

macro_rules! no_heap {
    ($($ty:ty),* $(,)?) => {
        $(impl HeapSize for $ty {
            fn heap_size(&self) -> usize {
                0
            }
        })*
    };
}

no_heap!(
    (),
    bool,
    u32,
    u64,
    usize,
    f32,
    f64,
    NodeId,
    PageId,
    ParentRef,
    AssetHash,
    Paint,
    Stroke,
);

impl HeapSize for String {
    fn heap_size(&self) -> usize {
        self.capacity()
    }
}

impl<T: HeapSize> HeapSize for Vec<T> {
    fn heap_size(&self) -> usize {
        self.capacity() * size_of::<T>() + self.iter().map(HeapSize::heap_size).sum::<usize>()
    }
}

impl<T: HeapSize> HeapSize for Option<T> {
    fn heap_size(&self) -> usize {
        self.as_ref().map_or(0, HeapSize::heap_size)
    }
}

impl<A: HeapSize, B: HeapSize> HeapSize for (A, B) {
    fn heap_size(&self) -> usize {
        self.0.heap_size() + self.1.heap_size()
    }
}

/// Entries per node of the standard library's B-tree.
const BTREE_CAPACITY: usize = 11;

/// Bytes of the nodes of a B-tree holding `len` entries of `entry` bytes.
/// A map of up to 11 entries is one leaf; larger ones fill their nodes to
/// about three quarters.
const fn btree_nodes(len: usize, entry: usize) -> usize {
    let nodes = match len {
        0 => 0,
        1..=BTREE_CAPACITY => 1,
        _ => len.div_ceil(BTREE_CAPACITY * 3 / 4),
    };
    nodes * (2 * size_of::<usize>() + BTREE_CAPACITY * entry)
}

impl<K: HeapSize, V: HeapSize> HeapSize for BTreeMap<K, V> {
    fn heap_size(&self) -> usize {
        btree_nodes(self.len(), size_of::<K>() + size_of::<V>())
            + self
                .iter()
                .map(|(k, v)| k.heap_size() + v.heap_size())
                .sum::<usize>()
    }
}

impl HeapSize for Value {
    fn heap_size(&self) -> usize {
        match self {
            Self::Null | Self::Bool(_) | Self::Number(_) => 0,
            Self::String(text) => text.heap_size(),
            Self::Array(items) => items.heap_size(),
            Self::Object(map) => {
                btree_nodes(map.len(), size_of::<String>() + size_of::<Self>())
                    + map
                        .iter()
                        .map(|(k, v)| k.heap_size() + v.heap_size())
                        .sum::<usize>()
            }
        }
    }
}

impl HeapSize for AdjustmentInstance {
    fn heap_size(&self) -> usize {
        self.id.as_str().len() + self.params.heap_size()
    }
}

impl HeapSize for TextStyle {
    fn heap_size(&self) -> usize {
        self.family.heap_size()
    }
}

impl HeapSize for NodeKind {
    fn heap_size(&self) -> usize {
        match self {
            Self::Artboard(data) => data.children.heap_size(),
            Self::Group(data) => data.children.heap_size(),
            Self::Shape(_) => 0,
            Self::Image(data) => data.adjustments.heap_size(),
            Self::Text(data) => data.content.heap_size() + data.style.heap_size(),
            Self::Unknown(data) => {
                data.kind.heap_size() + data.data.heap_size() + data.children.heap_size()
            }
        }
    }
}

impl HeapSize for Node {
    fn heap_size(&self) -> usize {
        self.name.heap_size()
            + self.kind.heap_size()
            + self.extensions.heap_size()
            + self.unknown.heap_size()
    }
}

impl HeapSize for Page {
    fn heap_size(&self) -> usize {
        self.name.heap_size()
            + self.children.heap_size()
            + self.guides.heap_size()
            + self.extensions.heap_size()
            + self.unknown.heap_size()
    }
}

impl HeapSize for Guide {
    fn heap_size(&self) -> usize {
        self.unknown.heap_size()
    }
}

impl HeapSize for AssetRef {
    fn heap_size(&self) -> usize {
        self.media_type.heap_size() + self.name.heap_size()
    }
}

impl HeapSize for CommonPatch {
    fn heap_size(&self) -> usize {
        self.name.heap_size()
    }
}

impl HeapSize for KindPatch {
    fn heap_size(&self) -> usize {
        match self {
            Self::Text(patch) => patch.style.heap_size(),
            Self::Image(patch) => patch.adjustments.heap_size(),
            Self::Artboard(_) | Self::Shape(_) => 0,
        }
    }
}

impl HeapSize for PropPatch {
    fn heap_size(&self) -> usize {
        self.common.heap_size() + self.kind.heap_size() + self.extensions.heap_size()
    }
}

impl HeapSize for PagePatch {
    fn heap_size(&self) -> usize {
        self.name.heap_size() + self.extensions.heap_size()
    }
}

impl HeapSize for DocumentPatch {
    fn heap_size(&self) -> usize {
        self.name.heap_size() + self.extensions.heap_size()
    }
}

impl HeapSize for Op {
    fn heap_size(&self) -> usize {
        match self {
            Self::SetProps { patch, .. } => patch.heap_size(),
            Self::InsertSubtree { nodes, .. } => nodes.heap_size(),
            Self::RemoveNode { .. }
            | Self::MoveNode { .. }
            | Self::RemovePage { .. }
            | Self::MovePage { .. }
            | Self::RemoveAsset { .. }
            | Self::RemoveGuide { .. }
            | Self::SetGuideProps { .. } => 0,
            Self::InsertGuide { guide, .. } => guide.heap_size(),
            Self::EditText { insert, .. } => insert.heap_size(),
            Self::SetPageProps { patch, .. } => patch.heap_size(),
            Self::InsertPage { page, nodes, .. } => page.heap_size() + nodes.heap_size(),
            Self::SetDocumentProps { patch } => patch.heap_size(),
            Self::AddAsset { asset } => asset.heap_size(),
        }
    }
}

impl HeapSize for Label {
    fn heap_size(&self) -> usize {
        self.code.heap_size() + self.params.heap_size()
    }
}

impl HeapSize for Transaction {
    fn heap_size(&self) -> usize {
        let plugin = match &self.origin.kind {
            OriginKind::Plugin(id) => id.heap_size(),
            OriginKind::User | OriginKind::Remote | OriginKind::System | OriginKind::AiTask(_) => 0,
        };
        plugin + self.ops.heap_size() + self.label.heap_size()
    }
}

impl HeapSize for PluginId {
    fn heap_size(&self) -> usize {
        self.as_str().len()
    }
}
