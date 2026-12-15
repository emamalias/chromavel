//! Structural ops and text edits: `InsertSubtree`, `RemoveNode`, `MoveNode`
//! and `EditText` (SPEC-ENG-002 section 6).
//!
//! Each checks the whole op against the document before changing anything, so
//! that a rejected op leaves the document as it was and an accepted one keeps
//! every invariant of SPEC-ENG-001.

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use super::{Op, OpError, OpErrorCode};
use crate::change::{Change, ChangeKind, ChangeSet, PropMask};
use crate::document::Document;
use crate::id::NodeId;
use crate::node::{Node, NodeKind, ParentRef};
use crate::validate::{Limits, Subject, node_values_valid};

/// The inverse op and the change records of an applied op.
type Applied = Result<(Op, ChangeSet), OpError>;

/// The subject of an error about a parent.
fn parent_subject(parent: ParentRef) -> Subject {
    match parent {
        ParentRef::Page(page) => Subject::Page(page),
        ParentRef::Node(node) => Subject::Node(node),
    }
}

/// The record of a change to a parent's child list.
fn order_change(parent: ParentRef) -> Change {
    let kind = ChangeKind::Props(PropMask::ORDER);
    match parent {
        ParentRef::Page(page) => Change::page(page, kind),
        ParentRef::Node(node) => Change::node(node, kind),
    }
}

fn node_error(code: OpErrorCode, id: NodeId) -> OpError {
    OpError::new(code, Subject::Node(id))
}

impl Document {
    /// Checks that `parent` exists and can hold children; returns its depth,
    /// 0 for a page.
    fn container_depth(&self, parent: ParentRef) -> Result<usize, OpError> {
        let error = |code| OpError::new(code, parent_subject(parent));
        match parent {
            ParentRef::Page(page) => self
                .page(page)
                .map(|_| 0)
                .ok_or_else(|| error(OpErrorCode::ParentNotFound)),
            ParentRef::Node(id) => {
                let node = self
                    .node(id)
                    .ok_or_else(|| error(OpErrorCode::ParentNotFound))?;
                if !node.kind().is_container() {
                    return Err(error(OpErrorCode::InvalidParent));
                }
                Ok(self.ancestors(id).count() + 1)
            }
        }
    }

    /// Height of the subtree rooted at `id`: 1 for a leaf.
    fn subtree_height(&self, id: NodeId) -> usize {
        let mut height = 0;
        let mut stack = vec![(id, 1)];
        // Bounded by the node count, so a corrupt tree cannot loop.
        let mut budget = self.node_count();
        while let Some((node, depth)) = stack.pop() {
            height = height.max(depth);
            if budget == 0 {
                break;
            }
            budget -= 1;
            let children = self.children(ParentRef::Node(node));
            stack.extend(children.iter().map(|&child| (child, depth + 1)));
        }
        height
    }

    /// Position of `id` in its parent's child list.
    fn index_in_parent(&self, id: NodeId, parent: ParentRef) -> Result<usize, OpError> {
        self.children(parent)
            .iter()
            .position(|&child| child == id)
            .ok_or_else(|| node_error(OpErrorCode::InvalidValue, id))
    }

    pub(super) fn insert_subtree(
        &mut self,
        nodes: Vec<Node>,
        root: NodeId,
        parent: ParentRef,
        index: usize,
    ) -> Applied {
        let limits = Limits::default();
        let parent_depth = self.container_depth(parent)?;
        if index > self.children(parent).len() {
            return Err(node_error(OpErrorCode::IndexOutOfRange, root));
        }
        let height = self.check_subtrees(&nodes, &[root], parent)?;
        if self.node_count() + nodes.len() > limits.max_nodes
            || parent_depth + height > limits.max_depth
        {
            return Err(node_error(OpErrorCode::LimitExceeded, root));
        }
        let mut changes = ChangeSet::new();
        changes.push(order_change(parent));
        for node in nodes {
            changes.push(Change::node(node.id(), ChangeKind::Inserted));
            self.put_node(node);
        }
        if let Some(children) = self.children_mut(parent) {
            children.insert(index, root);
        }
        Ok((Op::RemoveNode { id: root }, changes))
    }

    /// Checks detached subtrees for insertion under `parent`: new and unique
    /// IDs, roots that name `parent`, every node reachable from exactly one
    /// root exactly once with matching parent fields, artboards only as roots
    /// on a page, valid values and known assets. Returns the height of the
    /// tallest subtree.
    pub(super) fn check_subtrees(
        &self,
        nodes: &[Node],
        roots: &[NodeId],
        parent: ParentRef,
    ) -> Result<usize, OpError> {
        let mut by_id: HashMap<NodeId, &Node> = HashMap::with_capacity(nodes.len());
        for node in nodes {
            if self.node(node.id()).is_some() || by_id.insert(node.id(), node).is_some() {
                return Err(node_error(OpErrorCode::DuplicateId, node.id()));
            }
        }
        let mut seen = HashSet::with_capacity(nodes.len());
        let mut stack = Vec::with_capacity(nodes.len());
        for &root in roots {
            let root_node = *by_id
                .get(&root)
                .ok_or_else(|| node_error(OpErrorCode::InvalidValue, root))?;
            if root_node.parent() != parent || !seen.insert(root) {
                return Err(node_error(OpErrorCode::InvalidValue, root));
            }
            if matches!(root_node.kind(), NodeKind::Artboard(_))
                && !matches!(parent, ParentRef::Page(_))
            {
                return Err(node_error(OpErrorCode::InvalidParent, root));
            }
            stack.push((root_node, 1));
        }
        let mut height = 0;
        while let Some((node, depth)) = stack.pop() {
            height = height.max(depth);
            if !node_values_valid(node) {
                return Err(node_error(OpErrorCode::InvalidValue, node.id()));
            }
            if let NodeKind::Image(image) = node.kind()
                && self.asset(image.asset()).is_none()
            {
                return Err(node_error(OpErrorCode::AssetMissing, node.id()));
            }
            for &child in node.children() {
                let child_node = *by_id
                    .get(&child)
                    .ok_or_else(|| node_error(OpErrorCode::InvalidValue, child))?;
                if child_node.parent() != ParentRef::Node(node.id()) || !seen.insert(child) {
                    return Err(node_error(OpErrorCode::InvalidValue, child));
                }
                if matches!(child_node.kind(), NodeKind::Artboard(_)) {
                    return Err(node_error(OpErrorCode::InvalidParent, child));
                }
                stack.push((child_node, depth + 1));
            }
        }
        if seen.len() != nodes.len() {
            // Some nodes are not reachable from any root.
            return Err(OpError::new(
                OpErrorCode::InvalidValue,
                parent_subject(parent),
            ));
        }
        Ok(height)
    }

    pub(super) fn remove_node(&mut self, id: NodeId) -> Applied {
        let node = self
            .node(id)
            .ok_or_else(|| node_error(OpErrorCode::NodeNotFound, id))?;
        let parent = node.parent();
        let index = self.index_in_parent(id, parent)?;
        let ids: Vec<NodeId> = std::iter::once(id).chain(self.descendants(id)).collect();
        if let Some(children) = self.children_mut(parent) {
            children.remove(index);
        }
        let mut changes = ChangeSet::new();
        changes.push(order_change(parent));
        let mut nodes = Vec::with_capacity(ids.len());
        for removed in ids {
            if let Some(node) = self.take_node(removed) {
                changes.push(Change::node(removed, ChangeKind::Removed));
                nodes.push(node);
            }
        }
        let inverse = Op::InsertSubtree {
            nodes,
            root: id,
            parent,
            index,
        };
        Ok((inverse, changes))
    }

    pub(super) fn move_node(&mut self, id: NodeId, parent: ParentRef, index: usize) -> Applied {
        let node = self
            .node(id)
            .ok_or_else(|| node_error(OpErrorCode::NodeNotFound, id))?;
        let old_parent = node.parent();
        let is_artboard = matches!(node.kind(), NodeKind::Artboard(_));
        let parent_depth = self.container_depth(parent)?;
        if is_artboard && !matches!(parent, ParentRef::Page(_)) {
            return Err(node_error(OpErrorCode::InvalidParent, id));
        }
        if let ParentRef::Node(target) = parent
            && (target == id || self.ancestors(target).any(|ancestor| ancestor == id))
        {
            return Err(node_error(OpErrorCode::WouldCreateCycle, id));
        }
        let old_index = self.index_in_parent(id, old_parent)?;
        let len = self.children(parent).len() - usize::from(parent == old_parent);
        if index > len {
            return Err(node_error(OpErrorCode::IndexOutOfRange, id));
        }
        if parent_depth + self.subtree_height(id) > Limits::default().max_depth {
            return Err(node_error(OpErrorCode::LimitExceeded, id));
        }
        let inverse = Op::MoveNode {
            id,
            parent: old_parent,
            index: old_index,
        };
        let mut changes = ChangeSet::new();
        if parent == old_parent && index == old_index {
            return Ok((inverse, changes));
        }
        if let Some(children) = self.children_mut(old_parent) {
            children.remove(old_index);
        }
        if let Some(children) = self.children_mut(parent) {
            children.insert(index, id);
        }
        if let Some(node) = self.node_mut(id) {
            node.parent = parent;
        }
        changes.push(Change::node(id, ChangeKind::Moved));
        changes.push(order_change(old_parent));
        changes.push(order_change(parent));
        Ok((inverse, changes))
    }

    pub(super) fn edit_text(&mut self, id: NodeId, range: Range<usize>, insert: &str) -> Applied {
        let node = self
            .node(id)
            .ok_or_else(|| node_error(OpErrorCode::NodeNotFound, id))?;
        let NodeKind::Text(text) = node.kind() else {
            return Err(node_error(OpErrorCode::KindMismatch, id));
        };
        let content = text.content();
        let in_bounds = range.start <= range.end
            && range.end <= content.len()
            && content.is_char_boundary(range.start)
            && content.is_char_boundary(range.end);
        if !in_bounds {
            return Err(node_error(OpErrorCode::InvalidValue, id));
        }
        let removed = content[range.clone()].to_owned();
        let mut changes = ChangeSet::new();
        if removed != insert {
            if let Some(NodeKind::Text(text)) = self.node_mut(id).map(|node| &mut node.kind) {
                text.content.replace_range(range.clone(), insert);
            }
            changes.push(Change::node(id, ChangeKind::Props(PropMask::TEXT)));
        }
        let inverse = Op::EditText {
            id,
            range: range.start..range.start + insert.len(),
            insert: removed,
        };
        Ok((inverse, changes))
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;
    use crate::arb::{FreshIds, cases, document, op_plan};
    use crate::asset::{AssetHash, AssetRef};
    use crate::geometry::{Affine, Size};
    use crate::id::{PageId, SequentialIds};
    use crate::node::{
        ArtboardData, GroupData, ImageData, ShapeData, ShapeGeometry, TextData, TextStyle,
    };

    /// Page with an artboard holding a group (with a shape) and a text node.
    struct Fixture {
        doc: Document,
        page: PageId,
        artboard: NodeId,
        group: NodeId,
        shape: NodeId,
        text: NodeId,
    }

    fn fixture() -> Fixture {
        let mut ids = SequentialIds::new();
        let mut doc = Document::new(&mut ids, "Doc", "Page 1");
        let page = doc.pages()[0];
        let mut add = |doc: &mut Document, parent, kind| {
            let id = NodeId::generate(&mut ids);
            doc.push_node(Node::new(id, parent, "Node", kind));
            id
        };
        let artboard = add(
            &mut doc,
            ParentRef::Page(page),
            NodeKind::Artboard(ArtboardData::new(Size::new(100.0, 100.0))),
        );
        let group = add(
            &mut doc,
            ParentRef::Node(artboard),
            NodeKind::Group(GroupData::new()),
        );
        let shape = add(&mut doc, ParentRef::Node(group), rect());
        let text = add(
            &mut doc,
            ParentRef::Node(artboard),
            NodeKind::Text(TextData::new("héllo", TextStyle::new("Inter"))),
        );
        Fixture {
            doc,
            page,
            artboard,
            group,
            shape,
            text,
        }
    }

    fn rect() -> NodeKind {
        NodeKind::Shape(ShapeData::new(
            ShapeGeometry::Rectangle {
                corner_radii: [0.0; 4],
            },
            Size::new(10.0, 10.0),
        ))
    }

    fn id(raw: u128) -> NodeId {
        NodeId::from_raw(raw)
    }

    fn group(raw: u128, parent: ParentRef, children: &[u128]) -> Node {
        let mut node = Node::new(id(raw), parent, "Group", NodeKind::Group(GroupData::new()));
        if let Some(list) = node.children_mut() {
            list.extend(children.iter().map(|&c| id(c)));
        }
        node
    }

    fn leaf(raw: u128, parent: ParentRef) -> Node {
        Node::new(id(raw), parent, "Leaf", rect())
    }

    /// A group 100 with leaves 101 and 102, for insertion under `parent`.
    fn small_subtree(parent: ParentRef) -> Vec<Node> {
        let inside = ParentRef::Node(id(100));
        vec![
            leaf(102, inside),
            group(100, parent, &[101, 102]),
            leaf(101, inside),
        ]
    }

    fn insert(nodes: Vec<Node>, root: u128, parent: ParentRef, index: usize) -> Op {
        Op::InsertSubtree {
            nodes,
            root: id(root),
            parent,
            index,
        }
    }

    /// Applies `op`, its inverse, and the inverse of that; checks validity and
    /// the states after each, and returns the change records of `op`.
    fn round_trip(doc: &mut Document, op: &Op) -> ChangeSet {
        let before = doc.clone();
        let (inverse, changes) = doc.apply(op.clone()).expect("valid op");
        assert_eq!(doc.validate(), Ok(()), "{op:?}");
        let after = doc.clone();
        let (redo, _) = doc.apply(inverse).expect("valid inverse");
        assert_eq!(doc, &before, "{op:?}");
        assert_eq!(doc.validate(), Ok(()));
        doc.apply(redo).expect("valid redo");
        assert_eq!(doc, &after, "{op:?}");
        changes
    }

    fn assert_rejected(doc: &mut Document, op: &Op, code: OpErrorCode) {
        let before = doc.clone();
        let result = doc.apply(op.clone());
        assert_eq!(
            result.map(|_| ()).map_err(|e| e.code()),
            Err(code),
            "{op:?}"
        );
        assert_eq!(doc, &before, "a rejected op changes nothing: {op:?}");
    }

    #[test]
    fn insert_subtree_links_every_node_and_its_inverse_removes_them() {
        let Fixture {
            mut doc, artboard, ..
        } = fixture();
        let parent = ParentRef::Node(artboard);
        let op = insert(small_subtree(parent), 100, parent, 1);
        let changes = round_trip(&mut doc, &op);
        assert_eq!(
            changes.iter().collect::<Vec<_>>(),
            [
                Change::node(artboard, ChangeKind::Props(PropMask::ORDER)),
                Change::node(id(100), ChangeKind::Inserted),
                Change::node(id(101), ChangeKind::Inserted),
                Change::node(id(102), ChangeKind::Inserted),
            ]
        );
        assert_eq!(doc.children(parent)[1], id(100));
        assert_eq!(doc.children(ParentRef::Node(id(100))), [id(101), id(102)]);
    }

    #[test]
    fn remove_node_takes_the_subtree_and_its_inverse_restores_it() {
        let Fixture {
            mut doc,
            artboard,
            group,
            shape,
            ..
        } = fixture();
        let before = doc.clone();
        let (inverse, changes) = doc.apply(Op::RemoveNode { id: group }).expect("valid");
        assert!(doc.node(group).is_none() && doc.node(shape).is_none());
        assert_eq!(changes.node_structure(group), Some(ChangeKind::Removed));
        assert_eq!(changes.node_structure(shape), Some(ChangeKind::Removed));
        assert_eq!(changes.node_props(artboard), PropMask::ORDER);
        let Op::InsertSubtree {
            nodes,
            root,
            parent,
            index,
        } = &inverse
        else {
            panic!("the inverse of a removal is one insertion: {inverse:?}");
        };
        assert_eq!(
            (nodes.len(), *root, *parent, *index),
            (2, group, ParentRef::Node(artboard), 0)
        );
        doc.apply(inverse).expect("valid inverse");
        assert_eq!(doc, before);
        round_trip(&mut doc, &Op::RemoveNode { id: artboard });
    }

    #[test]
    fn move_node_reparents_and_reorders() {
        let Fixture {
            mut doc,
            page,
            artboard,
            group,
            shape,
            text,
        } = fixture();
        let on_artboard = ParentRef::Node(artboard);
        // Out of the group to the end of the artboard.
        let changes = round_trip(
            &mut doc,
            &Op::MoveNode {
                id: shape,
                parent: on_artboard,
                index: 2,
            },
        );
        assert_eq!(
            changes.iter().collect::<Vec<_>>(),
            [
                Change::node(artboard, ChangeKind::Props(PropMask::ORDER)),
                Change::node(group, ChangeKind::Props(PropMask::ORDER)),
                Change::node(shape, ChangeKind::Moved),
            ]
        );
        // Within one parent: text from index 1 to 0.
        let reorder = Op::MoveNode {
            id: text,
            parent: on_artboard,
            index: 0,
        };
        assert_eq!(round_trip(&mut doc, &reorder).len(), 2);
        // To the page, as a loose node.
        round_trip(
            &mut doc,
            &Op::MoveNode {
                id: group,
                parent: ParentRef::Page(page),
                index: 1,
            },
        );
        // To where it already is: no change.
        assert_eq!(doc.children(on_artboard), [text, shape]);
        let stay = Op::MoveNode {
            id: text,
            parent: on_artboard,
            index: 0,
        };
        let (inverse, changes) = doc.apply(stay.clone()).expect("valid");
        assert!(changes.is_empty());
        assert_eq!(inverse, stay);
    }

    #[test]
    fn edit_text_replaces_ranges_on_character_boundaries() {
        let Fixture { mut doc, text, .. } = fixture();
        let content = |doc: &Document| match doc.node(text).map(Node::kind) {
            Some(NodeKind::Text(data)) => data.content().to_owned(),
            _ => String::new(),
        };
        let edit = |range: Range<usize>, insert: &str| Op::EditText {
            id: text,
            range,
            insert: insert.into(),
        };
        // "héllo": é is two bytes, 1..3.
        let changes = round_trip(&mut doc, &edit(1..3, "e"));
        assert_eq!(
            changes.iter().collect::<Vec<_>>(),
            [Change::node(text, ChangeKind::Props(PropMask::TEXT))]
        );
        let (inverse, _) = doc
            .apply(edit(0..5, "Summer sale"))
            .expect("full-range edit");
        assert_eq!(content(&doc), "Summer sale");
        assert_eq!(inverse, edit(0..11, "hello"));
        // Insertion at the end, and an edit that changes nothing.
        round_trip(&mut doc, &edit(11..11, "!"));
        let (_, changes) = doc.apply(edit(0..6, "Summer")).expect("valid");
        assert!(changes.is_empty());
    }

    // T-4 (structural ops and EditText): each error code from a minimal failing case.
    #[test]
    fn t4_structural_ops_reject_invalid_input_with_specific_codes() {
        use OpErrorCode as E;
        let Fixture {
            mut doc,
            page,
            artboard,
            group: group_id,
            shape,
            text,
        } = fixture();
        let doc = &mut doc;
        let missing = id(999);
        let on_artboard = ParentRef::Node(artboard);
        let inner = id(100);
        let move_to = |node, parent, index| Op::MoveNode {
            id: node,
            parent,
            index,
        };
        let edit = |node, range: Range<usize>| Op::EditText {
            id: node,
            range,
            insert: String::new(),
        };

        assert_rejected(doc, &Op::RemoveNode { id: missing }, E::NodeNotFound);
        assert_rejected(doc, &move_to(missing, on_artboard, 0), E::NodeNotFound);
        assert_rejected(doc, &edit(missing, 0..0), E::NodeNotFound);

        let to_missing = ParentRef::Node(missing);
        assert_rejected(
            doc,
            &insert(small_subtree(to_missing), 100, to_missing, 0),
            E::ParentNotFound,
        );
        let missing_page = ParentRef::Page(PageId::from_raw(999));
        assert_rejected(doc, &move_to(shape, missing_page, 0), E::ParentNotFound);

        let into_leaf = ParentRef::Node(shape);
        assert_rejected(
            doc,
            &insert(small_subtree(into_leaf), 100, into_leaf, 0),
            E::InvalidParent,
        );
        assert_rejected(
            doc,
            &move_to(artboard, ParentRef::Node(group_id), 0),
            E::InvalidParent,
        );
        let artboard_node = |raw, parent| {
            Node::new(
                id(raw),
                parent,
                "Artboard",
                NodeKind::Artboard(ArtboardData::new(Size::new(5.0, 5.0))),
            )
        };
        let nested_artboard = vec![
            group(100, on_artboard, &[101]),
            artboard_node(101, ParentRef::Node(inner)),
        ];
        assert_rejected(
            doc,
            &insert(nested_artboard, 100, on_artboard, 0),
            E::InvalidParent,
        );
        let artboard_in_node = vec![artboard_node(100, on_artboard)];
        assert_rejected(
            doc,
            &insert(artboard_in_node, 100, on_artboard, 0),
            E::InvalidParent,
        );

        assert_rejected(
            doc,
            &move_to(group_id, ParentRef::Node(group_id), 0),
            E::WouldCreateCycle,
        );
        let in_group = ParentRef::Node(group_id);
        doc.apply(insert(small_subtree(in_group), 100, in_group, 0))
            .expect("valid insert");
        assert_rejected(
            doc,
            &move_to(group_id, ParentRef::Node(inner), 0),
            E::WouldCreateCycle,
        );
        doc.apply(Op::RemoveNode { id: inner })
            .expect("valid remove");

        assert_rejected(
            doc,
            &insert(small_subtree(on_artboard), 100, on_artboard, 3),
            E::IndexOutOfRange,
        );
        assert_rejected(doc, &move_to(text, on_artboard, 2), E::IndexOutOfRange);

        let existing = vec![leaf(shape.raw(), on_artboard)];
        assert_rejected(
            doc,
            &insert(existing, shape.raw(), on_artboard, 0),
            E::DuplicateId,
        );
        let twice = vec![
            group(100, on_artboard, &[101]),
            leaf(101, ParentRef::Node(inner)),
            leaf(101, ParentRef::Node(inner)),
        ];
        assert_rejected(doc, &insert(twice, 100, on_artboard, 0), E::DuplicateId);

        assert_rejected(doc, &edit(shape, 0..0), E::KindMismatch);

        // Invalid values: the root's parent field, a dangling child, an
        // unreachable node, a wrong back link, a missing root, bad values,
        // bad text ranges.
        let on_page = ParentRef::Page(page);
        let invalid = [
            insert(small_subtree(on_page), 100, on_artboard, 0),
            insert(vec![group(100, on_artboard, &[101])], 100, on_artboard, 0),
            {
                let mut nodes = small_subtree(on_artboard);
                nodes.push(leaf(103, ParentRef::Node(inner)));
                insert(nodes, 100, on_artboard, 0)
            },
            insert(
                vec![group(100, on_artboard, &[101]), leaf(101, on_artboard)],
                100,
                on_artboard,
                0,
            ),
            insert(small_subtree(on_artboard), 555, on_artboard, 0),
            insert(
                vec![leaf(100, on_artboard).with_opacity(2.0)],
                100,
                on_artboard,
                0,
            ),
            insert(
                vec![leaf(100, on_artboard).with_transform(Affine::scale(0.0))],
                100,
                on_artboard,
                0,
            ),
            edit(text, 0..7),
            edit(text, 2..3),
            edit(text, Range { start: 3, end: 1 }),
        ];
        for op in &invalid {
            assert_rejected(doc, op, E::InvalidValue);
        }

        let hash = AssetHash::from_bytes([7; 32]);
        let image = vec![Node::new(
            inner,
            on_artboard,
            "Image",
            NodeKind::Image(ImageData::new(hash, Size::new(1.0, 1.0))),
        )];
        let place = insert(image, 100, on_artboard, 0);
        assert_rejected(doc, &place, E::AssetMissing);
        doc.push_asset(AssetRef::new(hash, "image/png", 1));
        round_trip(doc, &place);

        assert_eq!(doc.validate(), Ok(()));
    }

    #[test]
    fn t4_depth_limit_is_enforced_on_insert_and_move() {
        let Fixture {
            mut doc,
            artboard,
            text,
            ..
        } = fixture();
        let limit = Limits::default().max_depth;
        let top = ParentRef::Node(artboard);
        // A chain of `len` groups below the artboard, which has depth 1.
        let chain = |len: u128| -> Vec<Node> {
            (0..len)
                .map(|i| {
                    let raw = 1000 + i;
                    let parent = if i == 0 {
                        top
                    } else {
                        ParentRef::Node(id(raw - 1))
                    };
                    let children: &[u128] = if i + 1 < len { &[raw + 1] } else { &[] };
                    group(raw, parent, children)
                })
                .collect()
        };
        let limit = u128::try_from(limit).expect("small limit");
        assert_rejected(
            &mut doc,
            &insert(chain(limit), 1000, top, 0),
            OpErrorCode::LimitExceeded,
        );
        doc.apply(insert(chain(limit - 1), 1000, top, 0))
            .expect("deepest allowed");
        assert_eq!(doc.validate(), Ok(()));
        let deepest = id(1000 + limit - 2);
        assert_rejected(
            &mut doc,
            &Op::MoveNode {
                id: text,
                parent: ParentRef::Node(deepest),
                index: 0,
            },
            OpErrorCode::LimitExceeded,
        );
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(cases(512)))]

        // T-1: random document, random valid op of any kind (node, page,
        // document and asset ops); apply then its inverse equals the original,
        // and the document validates in between.
        #[test]
        fn t1_op_then_inverse_restores_the_document(doc in document(), plan in op_plan()) {
            let op = plan.build(&doc, &mut FreshIds::default());
            let mut changed = doc.clone();
            let (inverse, changes) = changed.apply(op.clone()).expect("generated op is valid");
            prop_assert_eq!(changed.validate(), Ok(()));
            prop_assert_eq!(changes.is_empty(), changed == doc, "{:?}", op);
            changed.apply(inverse).expect("inverse is valid");
            prop_assert_eq!(&changed, &doc);
        }
    }
}
