//! Tree queries (SPEC-ENG-001 FR-7).
//!
//! Every query is deterministic (TR-5) and total: an unknown ID gives `None` or
//! an empty result, and a corrupted tree with a cycle cannot make an iterator
//! run forever, because no iterator yields more items than the document has
//! nodes.

use crate::document::Document;
use crate::id::{NodeId, PageId};
use crate::node::{Node, NodeKind, ParentRef};

impl Document {
    /// Parent of a node.
    #[must_use]
    pub fn parent(&self, id: NodeId) -> Option<ParentRef> {
        self.node(id).map(Node::parent)
    }

    /// Children of a page or node in back-to-front order; empty for leaves and
    /// unknown IDs.
    #[must_use]
    pub fn children(&self, parent: ParentRef) -> &[NodeId] {
        match parent {
            ParentRef::Page(page) => self.page(page).map_or(&[], |page| page.children()),
            ParentRef::Node(node) => self.node(node).map_or(&[], Node::children),
        }
    }

    /// Ancestor nodes of a node, nearest first. Pages are not nodes and are not
    /// included; see [`Document::page_of`].
    pub fn ancestors(&self, id: NodeId) -> Ancestors<'_> {
        Ancestors {
            doc: self,
            next: self.node(id).map(Node::parent),
            remaining: self.node_count(),
        }
    }

    /// Descendants of a node in back-to-front pre-order, excluding the node itself.
    pub fn descendants(&self, id: NodeId) -> Descendants<'_> {
        let mut stack: Vec<NodeId> = self
            .node(id)
            .map(Node::children)
            .unwrap_or_default()
            .to_vec();
        stack.reverse();
        Descendants {
            doc: self,
            stack,
            remaining: self.node_count(),
        }
    }

    /// The artboard that contains a node; an artboard is its own. `None` for
    /// loose nodes on the pasteboard and unknown IDs.
    #[must_use]
    pub fn artboard_of(&self, id: NodeId) -> Option<NodeId> {
        let node = self.node(id)?;
        if matches!(node.kind(), NodeKind::Artboard(_)) {
            return Some(id);
        }
        self.ancestors(id).find(|&ancestor| {
            self.node(ancestor)
                .is_some_and(|node| matches!(node.kind(), NodeKind::Artboard(_)))
        })
    }

    /// The page that contains a node, through its ancestors.
    #[must_use]
    pub fn page_of(&self, id: NodeId) -> Option<PageId> {
        let mut parent = self.parent(id)?;
        for _ in 0..self.node_count() {
            match parent {
                ParentRef::Page(page) => return Some(page),
                ParentRef::Node(node) => parent = self.parent(node)?,
            }
        }
        None
    }
}

/// Iterator over a node's ancestors; see [`Document::ancestors`].
#[derive(Debug, Clone)]
pub struct Ancestors<'a> {
    doc: &'a Document,
    next: Option<ParentRef>,
    remaining: usize,
}

impl Iterator for Ancestors<'_> {
    type Item = NodeId;

    fn next(&mut self) -> Option<NodeId> {
        let Some(ParentRef::Node(id)) = self.next else {
            return None;
        };
        if self.remaining == 0 {
            return None;
        }
        self.remaining -= 1;
        self.next = self.doc.parent(id);
        Some(id)
    }
}

/// Iterator over a node's descendants; see [`Document::descendants`].
#[derive(Debug, Clone)]
pub struct Descendants<'a> {
    doc: &'a Document,
    stack: Vec<NodeId>,
    remaining: usize,
}

impl Iterator for Descendants<'_> {
    type Item = NodeId;

    fn next(&mut self) -> Option<NodeId> {
        if self.remaining == 0 {
            return None;
        }
        let id = self.stack.pop()?;
        self.remaining -= 1;
        if let Some(node) = self.doc.node(id) {
            self.stack.extend(node.children().iter().rev());
        }
        Some(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Size;
    use crate::id::SequentialIds;
    use crate::node::{ArtboardData, GroupData, ShapeData, ShapeGeometry};

    struct Tree {
        doc: Document,
        page: PageId,
        artboard: NodeId,
        group: NodeId,
        inner: NodeId,
        rect: NodeId,
        ellipse: NodeId,
        loose: NodeId,
    }

    fn shape(id: NodeId, parent: ParentRef) -> Node {
        Node::new(
            id,
            parent,
            "Shape",
            NodeKind::Shape(ShapeData::new(ShapeGeometry::Ellipse, Size::new(1.0, 1.0))),
        )
    }

    fn group(id: NodeId, parent: ParentRef) -> Node {
        Node::new(id, parent, "Group", NodeKind::Group(GroupData::new()))
    }

    /// page: [artboard: [group: [inner: [rect]], ellipse], loose]
    fn tree() -> Tree {
        let mut ids = SequentialIds::new();
        let mut doc = Document::new(&mut ids, "Doc", "Page 1");
        let page = doc.pages()[0];
        let [artboard, group_id, inner, rect, ellipse, loose] =
            std::array::from_fn(|_| NodeId::generate(&mut ids));
        doc.push_node(Node::new(
            artboard,
            ParentRef::Page(page),
            "Artboard",
            NodeKind::Artboard(ArtboardData::new(Size::new(10.0, 10.0))),
        ));
        doc.push_node(group(group_id, ParentRef::Node(artboard)));
        doc.push_node(group(inner, ParentRef::Node(group_id)));
        doc.push_node(shape(rect, ParentRef::Node(inner)));
        doc.push_node(shape(ellipse, ParentRef::Node(artboard)));
        doc.push_node(shape(loose, ParentRef::Page(page)));
        Tree {
            doc,
            page,
            artboard,
            group: group_id,
            inner,
            rect,
            ellipse,
            loose,
        }
    }

    #[test]
    fn parent_and_children() {
        let t = tree();
        assert_eq!(t.doc.parent(t.rect), Some(ParentRef::Node(t.inner)));
        assert_eq!(t.doc.parent(t.artboard), Some(ParentRef::Page(t.page)));
        assert_eq!(t.doc.parent(NodeId::from_raw(999)), None);
        assert_eq!(
            t.doc.children(ParentRef::Page(t.page)),
            &[t.artboard, t.loose]
        );
        assert_eq!(
            t.doc.children(ParentRef::Node(t.artboard)),
            &[t.group, t.ellipse]
        );
        assert!(t.doc.children(ParentRef::Node(t.rect)).is_empty());
        assert!(
            t.doc
                .children(ParentRef::Node(NodeId::from_raw(999)))
                .is_empty()
        );
        assert!(
            t.doc
                .children(ParentRef::Page(PageId::from_raw(999)))
                .is_empty()
        );
    }

    #[test]
    fn ancestors_nearest_first() {
        let t = tree();
        let ancestors: Vec<_> = t.doc.ancestors(t.rect).collect();
        assert_eq!(ancestors, [t.inner, t.group, t.artboard]);
        assert_eq!(t.doc.ancestors(t.artboard).count(), 0);
        assert_eq!(t.doc.ancestors(NodeId::from_raw(999)).count(), 0);
    }

    #[test]
    fn descendants_in_back_to_front_pre_order() {
        let t = tree();
        let all: Vec<_> = t.doc.descendants(t.artboard).collect();
        assert_eq!(all, [t.group, t.inner, t.rect, t.ellipse]);
        assert_eq!(t.doc.descendants(t.rect).count(), 0);
        assert_eq!(t.doc.descendants(NodeId::from_raw(999)).count(), 0);
    }

    #[test]
    fn containing_artboard_and_page() {
        let t = tree();
        assert_eq!(t.doc.artboard_of(t.rect), Some(t.artboard));
        assert_eq!(t.doc.artboard_of(t.artboard), Some(t.artboard));
        assert_eq!(t.doc.artboard_of(t.loose), None);
        assert_eq!(t.doc.artboard_of(NodeId::from_raw(999)), None);
        assert_eq!(t.doc.page_of(t.rect), Some(t.page));
        assert_eq!(t.doc.page_of(t.loose), Some(t.page));
        assert_eq!(t.doc.page_of(NodeId::from_raw(999)), None);
    }

    #[test]
    fn queries_terminate_on_a_cycle() {
        let mut ids = SequentialIds::new();
        let mut doc = Document::new(&mut ids, "Doc", "Page 1");
        let page = doc.pages()[0];
        let a = NodeId::generate(&mut ids);
        let b = NodeId::generate(&mut ids);
        doc.push_node(group(a, ParentRef::Page(page)));
        doc.push_node(group(b, ParentRef::Node(a)));
        // Re-link a under b: a and b are each other's parent and child (I-3 violated).
        let a_under_b = doc
            .node(a)
            .cloned()
            .expect("a")
            .with_parent(ParentRef::Node(b));
        doc.push_node(a_under_b);
        assert_eq!(doc.children(ParentRef::Node(a)), &[b]);
        assert_eq!(doc.children(ParentRef::Node(b)), &[a]);
        assert_eq!(doc.ancestors(a).count(), doc.node_count());
        assert_eq!(doc.descendants(a).count(), doc.node_count());
        assert_eq!(doc.page_of(a), None);
        assert_eq!(doc.artboard_of(a), None);
    }
}
