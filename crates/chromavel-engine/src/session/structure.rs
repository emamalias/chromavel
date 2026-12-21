//! The resolvers that restructure the tree: `Group`, `Ungroup` and
//! `Duplicate` (SPEC-ENG-003 section 7).

use std::collections::BTreeMap;

use chromavel_core::{
    Affine, Document, GroupData, IdGenerator, Label, Node, NodeId, NodeKind, Op, PageId, ParentRef,
    PropPatch,
};

use super::artboards;
use super::naming::numbered;
use super::registry::{
    CommandKind, CommandResolver, Registry, Resolution, ResolveContext, wrong_command,
};
use super::resolvers::{LABELS, counted, parent_to_page, targets};
use crate::protocol::{Command, EngineError, ErrorParam, Severity, codes};

/// Registers `Group`, `Ungroup` and `Duplicate`.
pub(super) fn register(registry: &mut Registry) {
    registry.register(CommandKind::Group, Box::new(Group));
    registry.register(CommandKind::Ungroup, Box::new(Ungroup));
    registry.register(CommandKind::Duplicate, Box::new(Duplicate));
}

/// Child lists as they will be after the ops built so far, to compute the
/// index of the next op.
struct Lists<'a> {
    doc: &'a Document,
    lists: BTreeMap<ParentRef, Vec<NodeId>>,
}

impl<'a> Lists<'a> {
    fn new(doc: &'a Document) -> Self {
        Self {
            doc,
            lists: BTreeMap::new(),
        }
    }

    fn list(&mut self, parent: ParentRef) -> &mut Vec<NodeId> {
        let doc = self.doc;
        self.lists
            .entry(parent)
            .or_insert_with(|| doc.children(parent).to_vec())
    }

    /// Position of `id` in `parent`'s list; it is there.
    fn position(&mut self, parent: ParentRef, id: NodeId) -> usize {
        self.list(parent)
            .iter()
            .position(|&other| other == id)
            .unwrap_or(0)
    }
}

/// A `SetProps` of the transform alone.
fn set_transform(id: NodeId, transform: Affine) -> Op {
    let mut patch = PropPatch::default();
    patch.common.transform = Some(transform);
    Op::SetProps { id, patch }
}

/// `Group`: an empty group inserted directly in front of the front-most
/// target, then each target moved into it, keeping its world transform.
struct Group;

impl CommandResolver for Group {
    fn resolve(
        &self,
        cx: &mut ResolveContext<'_>,
        command: &Command,
    ) -> Result<Resolution, EngineError> {
        let Command::Group { ids, name } = command else {
            return Err(wrong_command());
        };
        let doc = cx.document;
        let targets = targets(cx, ids.as_deref())?;
        // `targets` is not empty: an empty explicit list is handled below, an
        // empty selection is an error.
        let (Some(&front), Some(&first)) = (targets.last(), targets.first()) else {
            return Ok(Resolution {
                ops: Vec::new(),
                label: Label::new(LABELS[4]),
                selection: None,
                created: Vec::new(),
            });
        };
        let page = doc.page_of(first);
        if targets.iter().any(|&id| doc.page_of(id) != page) {
            return Err(EngineError::new(codes::MIXED_PAGES, Severity::Error));
        }
        let (Some(page), Some(parent)) = (page, doc.parent(front)) else {
            return Err(wrong_command());
        };
        let index = Lists::new(doc).position(parent, front) + 1;
        let group = NodeId::generate(cx.ids);
        let mut ops = vec![Op::InsertSubtree {
            nodes: vec![Node::new(
                group,
                parent,
                numbered(doc, page, name),
                NodeKind::Group(GroupData::new()),
            )],
            root: group,
            parent,
            index,
        }];
        ops.extend(targets.iter().enumerate().map(|(index, &id)| Op::MoveNode {
            id,
            parent: ParentRef::Node(group),
            index,
        }));
        // The group has an identity transform, so its children's page
        // transforms are the parent's.
        let to_local = parent_to_page(doc, parent).inverse();
        for &id in &targets {
            if doc.parent(id) == Some(parent) {
                continue;
            }
            if let Some(page_transform) = doc.local_to_page(id) {
                ops.push(set_transform(id, to_local * page_transform));
            }
        }
        Ok(Resolution {
            ops,
            label: Label::new(LABELS[4]),
            selection: Some(vec![group]),
            created: vec![group],
        })
    }
}

/// `Ungroup`: each group's children moved into its place, in order, with the
/// group's transform composed into theirs; then the empty group removed.
struct Ungroup;

impl CommandResolver for Ungroup {
    fn resolve(
        &self,
        cx: &mut ResolveContext<'_>,
        command: &Command,
    ) -> Result<Resolution, EngineError> {
        let Command::Ungroup { ids } = command else {
            return Err(wrong_command());
        };
        let doc = cx.document;
        let targets = targets(cx, ids.as_deref())?;
        let mut lists = Lists::new(doc);
        let mut ops = Vec::new();
        let mut transforms = Vec::new();
        let mut children = Vec::new();
        for &group in &targets {
            let (Some(node), Some(parent)) = (doc.node(group), doc.parent(group)) else {
                return Err(wrong_command());
            };
            if !matches!(node.kind(), NodeKind::Group(_)) {
                return Err(EngineError::new(codes::NOT_A_GROUP, Severity::Error)
                    .with_param("node", ErrorParam::Text(group.to_string())));
            }
            let at = lists.position(parent, group);
            for (offset, &child) in node.children().iter().enumerate() {
                let index = at + 1 + offset;
                ops.push(Op::MoveNode {
                    id: child,
                    parent,
                    index,
                });
                lists.list(parent).insert(index, child);
                children.push(child);
                if node.transform() != Affine::IDENTITY
                    && let Some(own) = doc.node(child).map(Node::transform)
                {
                    transforms.push(set_transform(child, node.transform() * own));
                }
            }
            ops.push(Op::RemoveNode { id: group });
            lists.list(parent).retain(|&other| other != group);
        }
        ops.extend(transforms);
        Ok(Resolution {
            ops,
            label: counted(LABELS[5], targets.len()),
            selection: Some(children),
            created: Vec::new(),
        })
    }
}

/// `Duplicate`: each subtree copied with new IDs and inserted directly in
/// front of its original. A copy of an artboard goes to the free place, in
/// front of the page's children, at the top of its original (SPEC-EDT-012 FR-22).
struct Duplicate;

impl CommandResolver for Duplicate {
    fn resolve(
        &self,
        cx: &mut ResolveContext<'_>,
        command: &Command,
    ) -> Result<Resolution, EngineError> {
        let Command::Duplicate { ids } = command else {
            return Err(wrong_command());
        };
        let doc = cx.document;
        let targets = targets(cx, ids.as_deref())?;
        let mut lists = Lists::new(doc);
        let mut ops = Vec::new();
        let mut copies = Vec::new();
        // The right-most artboard edge of each page, the copies so far counted.
        let mut edges: BTreeMap<PageId, Option<f64>> = BTreeMap::new();
        for &original in &targets {
            let Some(parent) = doc.parent(original) else {
                return Err(wrong_command());
            };
            let (root, mut nodes) = copy_subtree(doc, original, parent, cx.ids, &|_| true);
            let mut index = lists.position(parent, original) + 1;
            if let (ParentRef::Page(page), Some(bounds)) =
                (parent, artboards::bounds(doc, original))
            {
                let edge = edges
                    .entry(page)
                    .or_insert_with(|| artboards::right_edge(doc, page));
                let place = artboards::place_after(*edge, bounds.y0);
                *edge = Some(place.x + bounds.width());
                index = lists.list(parent).len();
                if let Some(copy) = nodes.first_mut() {
                    let beside = Affine::translate(place - bounds.origin());
                    *copy = copy.clone().with_transform(beside * copy.transform());
                }
            }
            lists.list(parent).insert(index, root);
            ops.push(Op::InsertSubtree {
                nodes,
                root,
                parent,
                index,
            });
            copies.push(root);
        }
        Ok(Resolution {
            ops,
            label: counted(LABELS[6], targets.len()),
            selection: Some(copies.clone()),
            created: copies,
        })
    }
}

/// A copy of the subtree of `root` under `parent`, with IDs drawn in
/// pre-order: the new root's ID and every node of the copy. Nodes that
/// `keep` rejects are left out with their subtrees (SPEC-EDT-008 FR-11).
pub(super) fn copy_subtree(
    doc: &Document,
    root: NodeId,
    parent: ParentRef,
    ids: &mut dyn IdGenerator,
    keep: &dyn Fn(NodeId) -> bool,
) -> (NodeId, Vec<Node>) {
    let mut originals: Vec<NodeId> = Vec::new();
    let mut stack = vec![root];
    // Bounded like `Document::descendants`, should a tree be corrupt.
    while let Some(id) = stack.pop()
        && originals.len() <= doc.node_count()
    {
        if !keep(id) {
            continue;
        }
        originals.push(id);
        if let Some(node) = doc.node(id) {
            stack.extend(node.children().iter().rev());
        }
    }
    let map: BTreeMap<NodeId, NodeId> = originals
        .iter()
        .map(|&id| (id, NodeId::generate(ids)))
        .collect();
    let new = |id: NodeId| map.get(&id).copied().unwrap_or(id);
    let nodes = originals
        .iter()
        .filter_map(|&id| doc.node(id))
        .map(|node| {
            let node_parent = if node.id() == root {
                parent
            } else {
                match node.parent() {
                    ParentRef::Node(id) => ParentRef::Node(new(id)),
                    page @ ParentRef::Page(_) => page,
                }
            };
            let children = || {
                node.children()
                    .iter()
                    .filter(|id| map.contains_key(id))
                    .map(|&id| new(id))
                    .collect()
            };
            let kind = match node.kind() {
                NodeKind::Artboard(data) => {
                    NodeKind::Artboard(data.clone().with_children(children()))
                }
                NodeKind::Group(data) => NodeKind::Group(data.clone().with_children(children())),
                NodeKind::Unknown(data) => {
                    NodeKind::Unknown(data.clone().with_children(children()))
                }
                other => other.clone(),
            };
            Node::new(new(node.id()), node_parent, node.name(), kind)
                .with_transform(node.transform())
                .with_opacity(node.opacity())
                .with_blend_mode(node.blend_mode())
                .with_visible(node.visible())
                .with_locked(node.locked())
                .with_extensions(node.extensions().clone())
                .with_unknown_members(node.unknown_members().clone())
        })
        .collect();
    (new(root), nodes)
}
