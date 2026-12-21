//! The document and its pages (SPEC-ENG-001 sections 6 and 7).
//!
//! Nodes are stored in a map keyed by [`NodeId`]; order lives in child lists.
//! The maps use a fixed, non-random hasher, and no public API exposes their
//! iteration order (TR-5). A document is changed only by ops (SPEC-ENG-002),
//! so nothing here is publicly writable.

use std::collections::{BTreeMap, HashMap};
use std::hash::{BuildHasherDefault, Hasher};

use serde::{Deserialize, Serialize};

use crate::asset::{AssetHash, AssetRef};
use crate::extension::{ExtensionMap, UnknownMembers};
use crate::guide::Guide;
use crate::id::{DocumentId, GuideId, IdGenerator, NodeId, PageId};
use crate::node::{Node, ParentRef};

/// Hasher for 128-bit IDs: folds the value to 64 bits and mixes it with one
/// multiplication. It has no random state, so lookups behave the same on every
/// run and platform, and it is several times faster than SipHash, which
/// dominated the bounds pass (SPEC-ENG-001 T-7). Production IDs are random, so
/// they need no stronger mixing.
// TODO(TD-31): crafted IDs from untrusted files can collide; key per document if M2.8 shows it matters.
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct IdHasher(u64);

impl Hasher for IdHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.write_u64(u64::from(byte));
        }
    }

    #[allow(clippy::cast_possible_truncation)] // Folding to 64 bits is the point.
    fn write_u128(&mut self, value: u128) {
        self.write_u64((value as u64) ^ ((value >> 64) as u64));
    }

    fn write_u64(&mut self, value: u64) {
        // The multiplier of FxHash; the rotation spreads high bits into the low
        // bits that select buckets.
        self.0 = (self.0.rotate_left(5) ^ value).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
    }
}

/// Builds [`IdHasher`]s; no random state.
pub(crate) type FixedState = BuildHasherDefault<IdHasher>;

/// Color space of a document. Only sRGB exists in version 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ColorSpace {
    /// sRGB, with colors stored non-premultiplied.
    #[default]
    Srgb,
}

/// One page: an unbounded canvas holding top-level nodes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Page {
    pub(crate) id: PageId,
    pub(crate) name: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) children: Vec<NodeId>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) guides: Vec<Guide>,
    #[serde(default, skip_serializing_if = "ExtensionMap::is_empty")]
    pub(crate) extensions: ExtensionMap,
    #[serde(default, skip_serializing_if = "UnknownMembers::is_empty")]
    pub(crate) unknown: UnknownMembers,
}

impl Page {
    /// An empty page.
    #[must_use]
    pub fn new(id: PageId, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            children: Vec::new(),
            guides: Vec::new(),
            extensions: ExtensionMap::new(),
            unknown: UnknownMembers::new(),
        }
    }

    /// The same page with these top-level nodes, in back-to-front order,
    /// replacing any it had. For building a whole page for `Op::InsertPage`;
    /// the op checks that the child list and the children's parent fields
    /// agree.
    #[must_use]
    pub fn with_children(mut self, children: Vec<NodeId>) -> Self {
        self.children = children;
        self
    }

    /// The same page with these guides, in this order (SPEC-EDT-011 FR-16).
    #[must_use]
    pub fn with_guides(mut self, guides: Vec<Guide>) -> Self {
        self.guides = guides;
        self
    }

    /// The same page with these extensions.
    #[must_use]
    pub fn with_extensions(mut self, extensions: ExtensionMap) -> Self {
        self.extensions = extensions;
        self
    }

    /// The same page with these members that this build does not know.
    #[must_use]
    pub fn with_unknown_members(mut self, unknown: UnknownMembers) -> Self {
        self.unknown = unknown;
        self
    }

    /// Stable identifier.
    #[must_use]
    pub fn id(&self) -> PageId {
        self.id
    }

    /// Name shown in the pages list.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Top-level nodes in back-to-front order.
    #[must_use]
    pub fn children(&self) -> &[NodeId] {
        &self.children
    }

    /// The page's guides, in their order (SPEC-EDT-011 FR-16).
    #[must_use]
    pub fn guides(&self) -> &[Guide] {
        &self.guides
    }

    /// Plugin and future data by namespace.
    #[must_use]
    pub fn extensions(&self) -> &ExtensionMap {
        &self.extensions
    }

    /// Members of this page that this build does not know, kept for saving.
    #[must_use]
    pub fn unknown_members(&self) -> &UnknownMembers {
        &self.unknown
    }
}

/// Document-local revision: advances by one with every applied transaction
/// (SPEC-ENG-002 FR-14, SPEC-COL-001 FR-16), so that a change can name the
/// state it was based on.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize,
)]
pub struct Revision(pub u64);

impl Revision {
    /// The revision after this one. Wraps after `u64::MAX` transactions, which
    /// no session reaches.
    #[must_use]
    pub const fn next(self) -> Self {
        Self(self.0.wrapping_add(1))
    }
}

/// A design: ordered pages, the nodes on them, and the assets they use.
///
/// Equality is structural (SPEC-ENG-001 FR-12): two documents are equal when
/// they hold the same pages, nodes, assets and preserved data, whatever order
/// their maps were filled in. The [`Revision`] is not part of equality, so a
/// change followed by its inverse compares equal (SPEC-ENG-002 FR-14).
#[derive(Debug, Clone)]
pub struct Document {
    pub(crate) id: DocumentId,
    pub(crate) revision: Revision,
    pub(crate) name: String,
    pub(crate) color_space: ColorSpace,
    pub(crate) dpi: f64,
    pub(crate) pages: Vec<PageId>,
    pub(crate) page_data: HashMap<PageId, Page, FixedState>,
    pub(crate) nodes: HashMap<NodeId, Node, FixedState>,
    pub(crate) assets: BTreeMap<AssetHash, AssetRef>,
    pub(crate) extensions: ExtensionMap,
    pub(crate) unknown: UnknownMembers,
}

impl Document {
    /// Default resolution, informational only.
    pub const DEFAULT_DPI: f64 = 96.0;

    /// A document with one empty page and no nodes. Both IDs come from `ids`.
    pub fn new(
        ids: &mut dyn IdGenerator,
        name: impl Into<String>,
        first_page_name: impl Into<String>,
    ) -> Self {
        let id = DocumentId::generate(ids);
        let page = Page::new(PageId::generate(ids), first_page_name);
        let mut page_data = HashMap::default();
        let pages = vec![page.id];
        page_data.insert(page.id, page);
        Self {
            id,
            revision: Revision::default(),
            name: name.into(),
            color_space: ColorSpace::Srgb,
            dpi: Self::DEFAULT_DPI,
            pages,
            page_data,
            nodes: HashMap::default(),
            assets: BTreeMap::new(),
            extensions: ExtensionMap::new(),
            unknown: UnknownMembers::new(),
        }
    }

    /// Stable identifier.
    #[must_use]
    pub fn id(&self) -> DocumentId {
        self.id
    }

    /// The same document under another identifier: a copy made outside any
    /// session, such as a duplicated local project (SPEC-EDT-009 FR-16).
    /// Not an edit: copies are new documents, so no op exists for it.
    #[must_use]
    pub fn with_id(mut self, id: DocumentId) -> Self {
        self.id = id;
        self
    }

    /// Current revision; 0 for a new document.
    #[must_use]
    pub fn revision(&self) -> Revision {
        self.revision
    }

    /// Document name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Color space.
    #[must_use]
    pub fn color_space(&self) -> ColorSpace {
        self.color_space
    }

    /// Resolution for physical sizes; informational.
    #[must_use]
    pub fn dpi(&self) -> f64 {
        self.dpi
    }

    /// Pages in order.
    #[must_use]
    pub fn pages(&self) -> &[PageId] {
        &self.pages
    }

    /// The page with this ID.
    #[must_use]
    pub fn page(&self, id: PageId) -> Option<&Page> {
        self.page_data.get(&id)
    }

    /// The guide `id` of page `page`.
    #[must_use]
    pub fn guide(&self, page: PageId, id: GuideId) -> Option<&Guide> {
        self.page(page)?.guides.iter().find(|guide| guide.id == id)
    }

    /// The node with this ID.
    #[must_use]
    pub fn node(&self, id: NodeId) -> Option<&Node> {
        self.nodes.get(&id)
    }

    /// Number of nodes on all pages.
    #[must_use]
    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    /// The asset reference with this hash.
    #[must_use]
    pub fn asset(&self, hash: AssetHash) -> Option<&AssetRef> {
        self.assets.get(&hash)
    }

    /// Plugin and future data by namespace.
    #[must_use]
    pub fn extensions(&self) -> &ExtensionMap {
        &self.extensions
    }

    /// Members of the document that this build does not know, kept for saving.
    #[must_use]
    pub fn unknown_members(&self) -> &UnknownMembers {
        &self.unknown
    }

    /// Asset references, ordered by hash.
    pub fn assets(&self) -> impl ExactSizeIterator<Item = &AssetRef> {
        self.assets.values()
    }
}

impl PartialEq for Document {
    fn eq(&self, other: &Self) -> bool {
        // Every field except `revision`.
        let Self {
            id,
            revision: _,
            name,
            color_space,
            dpi,
            pages,
            page_data,
            nodes,
            assets,
            extensions,
            unknown,
        } = self;
        *id == other.id
            && *name == other.name
            && *color_space == other.color_space
            && *dpi == other.dpi
            && *pages == other.pages
            && *page_data == other.page_data
            && *nodes == other.nodes
            && *assets == other.assets
            && *extensions == other.extensions
            && *unknown == other.unknown
    }
}

/// Unordered access for internal passes, such as validation, that impose their
/// own order on the result.
impl Document {
    /// Every node, in map order.
    pub(crate) fn nodes_unordered(&self) -> impl Iterator<Item = &Node> {
        self.nodes.values()
    }

    /// Every page ID that has page data, in map order.
    pub(crate) fn page_ids_unordered(&self) -> impl Iterator<Item = PageId> + '_ {
        self.page_data.keys().copied()
    }

    /// The node with this ID, for ops to change.
    pub(crate) fn node_mut(&mut self, id: NodeId) -> Option<&mut Node> {
        self.nodes.get_mut(&id)
    }

    /// The child list of a page, or of a container node; `None` for leaves
    /// and unknown parents.
    pub(crate) fn children_mut(&mut self, parent: ParentRef) -> Option<&mut Vec<NodeId>> {
        match parent {
            ParentRef::Page(page) => self.page_data.get_mut(&page).map(|p| &mut p.children),
            ParentRef::Node(node) => self.nodes.get_mut(&node).and_then(Node::children_mut),
        }
    }

    /// Puts a node into the map, without linking it into a child list.
    pub(crate) fn put_node(&mut self, node: Node) {
        self.nodes.insert(node.id(), node);
    }

    /// Takes a node out of the map, leaving any child list that names it.
    pub(crate) fn take_node(&mut self, id: NodeId) -> Option<Node> {
        self.nodes.remove(&id)
    }

    /// Moves to the next revision, once per applied transaction.
    pub(crate) fn advance_revision(&mut self) {
        self.revision = self.revision.next();
    }
}

/// Construction helpers for tests. They link nodes without checking any
/// invariant, so tests can also build invalid documents.
#[cfg(test)]
impl Document {
    /// Adds an empty page at the end.
    pub(crate) fn push_page(&mut self, page: Page) {
        self.pages.push(page.id);
        self.page_data.insert(page.id, page);
    }

    /// Adds `node` to the map and appends it to the child list named by its
    /// parent, if that list exists. Replaces a node with the same ID.
    pub(crate) fn push_node(&mut self, node: Node) {
        let id = node.id();
        match node.parent() {
            ParentRef::Page(page) => {
                if let Some(page) = self.page_data.get_mut(&page) {
                    page.children.push(id);
                }
            }
            ParentRef::Node(parent) => {
                if let Some(children) = self.nodes.get_mut(&parent).and_then(Node::children_mut) {
                    children.push(id);
                }
            }
        }
        self.nodes.insert(id, node);
    }

    /// Adds an asset reference.
    pub(crate) fn push_asset(&mut self, asset: AssetRef) {
        self.assets.insert(asset.hash(), asset);
    }

    /// Puts `node` in the map without linking it into any child list.
    pub(crate) fn insert_unlinked(&mut self, node: Node) {
        self.nodes.insert(node.id(), node);
    }

    /// Removes `id` from the map, leaving any child list that names it.
    pub(crate) fn remove_unlinked(&mut self, id: NodeId) {
        self.nodes.remove(&id);
    }

    /// Replaces the resolution.
    pub(crate) fn set_dpi(&mut self, dpi: f64) {
        self.dpi = dpi;
    }

    /// Removes every page, with its page data.
    pub(crate) fn clear_pages(&mut self) {
        self.pages.clear();
        self.page_data.clear();
    }

    /// Removes a page's data but keeps it in the page list.
    pub(crate) fn remove_page_data(&mut self, id: PageId) {
        self.page_data.remove(&id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::asset::AssetHash;
    use crate::geometry::Size;
    use crate::id::SequentialIds;
    use crate::node::{ArtboardData, GroupData, NodeKind};

    #[test]
    fn new_document_has_one_empty_page_and_no_nodes() {
        let mut ids = SequentialIds::new();
        let doc = Document::new(&mut ids, "Untitled", "Page 1");
        assert_eq!(doc.id(), DocumentId::from_raw(1));
        assert_eq!(doc.name(), "Untitled");
        assert_eq!(doc.color_space(), ColorSpace::Srgb);
        assert!((doc.dpi() - 96.0).abs() < f64::EPSILON);
        assert_eq!(doc.pages(), &[PageId::from_raw(2)]);
        let page = doc.page(PageId::from_raw(2)).expect("first page");
        assert_eq!((page.name(), page.children()), ("Page 1", &[][..]));
        assert_eq!(doc.node_count(), 0);
        assert_eq!(doc.assets().len(), 0);
    }

    // T-12 (part): structural equality ignores the revision.
    #[test]
    fn t12_revision_starts_at_zero_and_is_not_part_of_equality() {
        let mut ids = SequentialIds::new();
        let doc = Document::new(&mut ids, "Doc", "Page 1");
        assert_eq!(doc.revision(), Revision(0));
        let mut advanced = doc.clone();
        advanced.advance_revision();
        advanced.advance_revision();
        assert_eq!(advanced.revision(), Revision(2));
        assert_eq!(advanced, doc);
        assert_eq!(Revision(u64::MAX).next(), Revision(0));
    }

    #[test]
    fn lookup_finds_stored_nodes_and_nothing_else() {
        let mut ids = SequentialIds::new();
        let mut doc = Document::new(&mut ids, "Doc", "Page 1");
        let page = doc.pages()[0];
        let artboard = NodeId::generate(&mut ids);
        let group = NodeId::generate(&mut ids);
        doc.push_node(Node::new(
            artboard,
            ParentRef::Page(page),
            "Artboard 1",
            NodeKind::Artboard(ArtboardData::new(Size::new(100.0, 100.0))),
        ));
        doc.push_node(Node::new(
            group,
            ParentRef::Node(artboard),
            "Group 1",
            NodeKind::Group(GroupData::new()),
        ));
        let hash = AssetHash::from_bytes([9; 32]);
        doc.push_asset(AssetRef::new(hash, "image/png", 10));

        assert_eq!(doc.node_count(), 2);
        assert_eq!(doc.node(group).map(Node::name), Some("Group 1"));
        assert_eq!(doc.node(artboard).map(Node::children), Some(&[group][..]));
        assert_eq!(doc.page(page).map(Page::children), Some(&[artboard][..]));
        assert!(doc.node(NodeId::from_raw(999)).is_none());
        assert!(doc.page(PageId::from_raw(999)).is_none());
        assert_eq!(doc.asset(hash).map(AssetRef::byte_length), Some(10));
        assert!(doc.asset(AssetHash::from_bytes([0; 32])).is_none());

        doc.push_page(Page::new(PageId::generate(&mut ids), "Page 2"));
        assert_eq!(doc.pages().len(), 2);
    }
}
