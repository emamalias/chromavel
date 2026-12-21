//! The resolvers of the initial commands (SPEC-ENG-003 section 7).

use std::collections::{BTreeMap, BTreeSet};

use chromavel_core::{
    Affine, Document, Label, Node, NodeId, NodeKind, Op, OpErrorCode, PageId, ParentRef, Value,
};
use chromavel_render::chromavel_text::{TextError, check_offset};

use super::errors::{node_error, nothing_selected};
use super::fonts::font_error;
use super::naming::numbered;
use super::registry::{
    CommandKind, CommandResolver, Registry, Resolution, ResolveContext, wrong_command,
};
use crate::protocol::{Command, CommandOutcome, EngineError, NewNode, ReorderTarget};

/// History label codes of the commands, message codes in the UI's catalog
/// (SPEC-ENG-003 section 7). Exported to TypeScript so that a test can check
/// that the catalog has each.
pub const LABELS: [&str; 33] = [
    "command.insert_node",
    "command.delete_nodes",
    "command.set_props",
    "command.reorder",
    "command.group",
    "command.ungroup",
    "command.duplicate",
    "command.import_image",
    "command.edit_text",
    "command.move",
    "command.resize",
    "command.rotate",
    "command.flip",
    "command.align",
    "command.distribute",
    "command.paste",
    "command.set_document_name",
    "command.add_adjustment",
    "command.remove_adjustment",
    "command.reorder_adjustment",
    "command.set_adjustment",
    "command.toggle_adjustment",
    "command.reset_adjustments",
    "command.add_guide",
    "command.move_guide",
    "command.remove_guide",
    "command.clear_guides",
    "command.add_page",
    "command.duplicate_page",
    "command.rename_page",
    "command.delete_page",
    "command.move_page",
    "command.add_artboard",
];

/// Registers the resolvers of the initial commands.
pub(crate) fn register_builtin(registry: &mut Registry) {
    registry.register(CommandKind::InsertNode, Box::new(InsertNode));
    registry.register(CommandKind::DeleteNodes, Box::new(DeleteNodes));
    registry.register(CommandKind::SetProps, Box::new(SetProps));
    registry.register(CommandKind::Reorder, Box::new(Reorder));
    registry.register(CommandKind::EditText, Box::new(EditText));
    registry.register(CommandKind::SetDocumentName, Box::new(SetDocumentName));
    registry.register(CommandKind::SetParam, Box::new(super::params::SetParam));
    super::structure::register(registry);
    super::transform_commands::register(registry);
    super::arrange::register(registry);
    super::adjust::register(registry);
    super::guides::register(registry);
    super::pages::register(registry);
    super::artboards::register(registry);
}

/// A label with a `count` parameter.
pub(super) fn counted(code: &str, count: usize) -> Label {
    let mut label = Label::new(code);
    label.params.insert("count".to_owned(), Value::from(count));
    label
}

/// Every node, pages in order, each page's tree in back-to-front pre-order.
pub(crate) fn document_order(doc: &Document) -> Vec<NodeId> {
    doc.pages()
        .iter()
        .flat_map(|&page| page_order(doc, page))
        .collect()
}

/// Every node of `page`, its tree in back-to-front pre-order.
pub(super) fn page_order(doc: &Document, page: PageId) -> impl Iterator<Item = NodeId> {
    doc.children(ParentRef::Page(page))
        .iter()
        .flat_map(|&top| std::iter::once(top).chain(doc.descendants(top)))
}

/// The nodes a command acts on: `ids`, or the selection when absent (which
/// must then not be empty). Every ID must exist. A node whose ancestor is also
/// targeted is dropped; the result is in back-to-front document order.
pub(crate) fn targets(
    cx: &ResolveContext<'_>,
    ids: Option<&[NodeId]>,
) -> Result<Vec<NodeId>, EngineError> {
    let doc = cx.document;
    let ids = match ids {
        Some(ids) => ids,
        None if cx.selection.is_empty() => return Err(nothing_selected()),
        None => cx.selection,
    };
    if let Some(&missing) = ids.iter().find(|&&id| doc.node(id).is_none()) {
        return Err(node_error(OpErrorCode::NodeNotFound, missing));
    }
    let set: BTreeSet<NodeId> = ids.iter().copied().collect();
    let kept: BTreeSet<NodeId> = set
        .iter()
        .copied()
        .filter(|&id| !doc.ancestors(id).any(|ancestor| set.contains(&ancestor)))
        .collect();
    Ok(document_order(doc)
        .into_iter()
        .filter(|id| kept.contains(id))
        .collect())
}

/// The page transform of what a parent's children are placed in.
pub(super) fn parent_to_page(doc: &Document, parent: ParentRef) -> Affine {
    match parent {
        ParentRef::Page(_) => Affine::IDENTITY,
        ParentRef::Node(id) => doc.local_to_page(id).unwrap_or(Affine::IDENTITY),
    }
}

/// `InsertNode`: one `InsertSubtree` with a fresh ID; selects the new node.
struct InsertNode;

impl CommandResolver for InsertNode {
    fn resolve(
        &self,
        cx: &mut ResolveContext<'_>,
        command: &Command,
    ) -> Result<Resolution, EngineError> {
        let Command::InsertNode {
            node,
            parent,
            index,
        } = command
        else {
            return Err(wrong_command());
        };
        let doc = cx.document;
        let page = match *parent {
            ParentRef::Page(page) => doc.page(page).map(|_| page),
            ParentRef::Node(id) => doc.page_of(id),
        }
        .ok_or_else(|| match *parent {
            ParentRef::Page(page) => super::errors::page_error(OpErrorCode::ParentNotFound, page),
            ParentRef::Node(id) => node_error(OpErrorCode::ParentNotFound, id),
        })?;
        let id = NodeId::generate(cx.ids);
        let index = index.map_or(doc.children(*parent).len(), |index| index as usize);
        Ok(Resolution {
            ops: vec![Op::InsertSubtree {
                nodes: vec![new_node(node, id, *parent, numbered(doc, page, &node.name))],
                root: id,
                parent: *parent,
                index,
            }],
            label: Label::new(LABELS[0]),
            selection: Some(vec![id]),
            created: vec![id],
        })
    }
}

/// The node `spec` describes, with this ID, parent and name.
fn new_node(spec: &NewNode, id: NodeId, parent: ParentRef, name: String) -> Node {
    Node::new(id, parent, name, spec.kind.clone())
        .with_transform(spec.affine())
        .with_opacity(spec.opacity)
        .with_blend_mode(spec.blend_mode)
        .with_visible(spec.visible)
        .with_locked(spec.locked)
        .with_extensions(spec.extensions.clone())
}

/// `DeleteNodes`: one `RemoveNode` per subtree; clears the selection.
struct DeleteNodes;

impl CommandResolver for DeleteNodes {
    fn resolve(
        &self,
        cx: &mut ResolveContext<'_>,
        command: &Command,
    ) -> Result<Resolution, EngineError> {
        let Command::DeleteNodes { ids } = command else {
            return Err(wrong_command());
        };
        let targets = targets(cx, ids.as_deref())?;
        Ok(Resolution {
            label: counted(LABELS[1], targets.len()),
            ops: targets
                .into_iter()
                .map(|id| Op::RemoveNode { id })
                .collect(),
            selection: Some(Vec::new()),
            created: Vec::new(),
        })
    }
}

/// `SetProps`: one `SetProps` op per node, with the same patch.
struct SetProps;

impl CommandResolver for SetProps {
    fn resolve(
        &self,
        cx: &mut ResolveContext<'_>,
        command: &Command,
    ) -> Result<Resolution, EngineError> {
        let Command::SetProps { ids, patch } = command else {
            return Err(wrong_command());
        };
        let targets = targets(cx, ids.as_deref())?;
        Ok(Resolution {
            label: counted(LABELS[2], targets.len()),
            ops: targets
                .into_iter()
                .map(|id| Op::SetProps {
                    id,
                    patch: patch.clone(),
                })
                .collect(),
            selection: None,
            created: Vec::new(),
        })
    }
}

/// `EditText`: one `EditText` op, whose range must lie on grapheme boundaries
/// (SPEC-TYP-001 TR-6).
struct EditText;

impl CommandResolver for EditText {
    fn resolve(
        &self,
        cx: &mut ResolveContext<'_>,
        command: &Command,
    ) -> Result<Resolution, EngineError> {
        let Command::EditText { id, range, insert } = command else {
            return Err(wrong_command());
        };
        let node = cx
            .document
            .node(*id)
            .ok_or_else(|| node_error(OpErrorCode::NodeNotFound, *id))?;
        let NodeKind::Text(text) = node.kind() else {
            return Err(node_error(OpErrorCode::KindMismatch, *id));
        };
        let [start, end] = range.map(|offset| usize::try_from(offset).unwrap_or(usize::MAX));
        let content = text.content();
        check_offset(content, start)
            .and_then(|()| check_offset(content, end))
            .and_then(|()| {
                (start <= end)
                    .then_some(())
                    .ok_or(TextError::InvalidOffset {
                        offset: start,
                        len: content.len(),
                    })
            })
            .map_err(|error| font_error(&error))?;
        Ok(Resolution {
            ops: vec![Op::EditText {
                id: *id,
                range: start..end,
                insert: insert.clone(),
            }],
            label: Label::new(LABELS[8]),
            selection: None,
            created: Vec::new(),
        })
    }
}

/// The longest document name, in characters (SPEC-EDT-009 FR-13).
pub(crate) const MAX_DOCUMENT_NAME: usize = 200;

/// `name` trimmed, if it is a valid document name (FR-13).
///
/// # Errors
///
/// `document.invalid_name`.
pub(crate) fn document_name(name: &str) -> Result<&str, EngineError> {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed.chars().count() > MAX_DOCUMENT_NAME {
        return Err(EngineError::new(
            crate::protocol::codes::INVALID_DOCUMENT_NAME,
            crate::protocol::Severity::Warning,
        ));
    }
    Ok(trimmed)
}

/// `SetDocumentName`: one `SetDocumentProps` op, or none for the same name.
struct SetDocumentName;

impl CommandResolver for SetDocumentName {
    fn resolve(
        &self,
        cx: &mut ResolveContext<'_>,
        command: &Command,
    ) -> Result<Resolution, EngineError> {
        let Command::SetDocumentName { name } = command else {
            return Err(wrong_command());
        };
        let name = document_name(name)?;
        let ops = if name == cx.document.name() {
            Vec::new()
        } else {
            vec![Op::SetDocumentProps {
                patch: chromavel_core::DocumentPatch {
                    name: Some(name.to_owned()),
                    ..chromavel_core::DocumentPatch::default()
                },
            }]
        };
        Ok(Resolution {
            ops,
            label: Label::new(LABELS[16]),
            selection: None,
            created: Vec::new(),
        })
    }
}

/// `Reorder`: `MoveNode` ops that turn each affected child list into its new
/// order, moving only the targeted nodes, and `SetProps` of the transform for
/// a node that changes parent, so that it keeps its world transform.
struct Reorder;

impl CommandResolver for Reorder {
    fn resolve(
        &self,
        cx: &mut ResolveContext<'_>,
        command: &Command,
    ) -> Result<Resolution, EngineError> {
        let Command::Reorder { ids, to } = command else {
            return Err(wrong_command());
        };
        let doc = cx.document;
        let targets = targets(cx, ids.as_deref())?;
        let ops = match *to {
            ReorderTarget::Into { parent, index } => into(doc, &targets, parent, index as usize)?,
            relative => {
                let mut ops = Vec::new();
                for (parent, moved) in by_parent(doc, &targets) {
                    let current = doc.children(parent);
                    let order = relative_order(current, &moved, relative);
                    ops.extend(moves(parent, current, &order, &moved));
                }
                ops
            }
        };
        Ok(Resolution {
            label: counted(LABELS[3], targets.len()),
            ops,
            selection: None,
            created: Vec::new(),
        })
    }
}

/// `Into`: the targets, in order, at `index` of `parent`'s child list without
/// them.
fn into(
    doc: &Document,
    targets: &[NodeId],
    parent: ParentRef,
    index: usize,
) -> Result<Vec<Op>, EngineError> {
    let exists = match parent {
        ParentRef::Page(page) => doc.page(page).is_some(),
        ParentRef::Node(id) => doc.node(id).is_some(),
    };
    if !exists {
        return Err(match parent {
            ParentRef::Page(page) => super::errors::page_error(OpErrorCode::ParentNotFound, page),
            ParentRef::Node(id) => node_error(OpErrorCode::ParentNotFound, id),
        });
    }
    let moved: BTreeSet<NodeId> = targets.iter().copied().collect();
    let current = doc.children(parent);
    let mut order: Vec<NodeId> = current
        .iter()
        .copied()
        .filter(|id| !moved.contains(id))
        .collect();
    if index > order.len() {
        return Err(match parent {
            ParentRef::Page(page) => super::errors::page_error(OpErrorCode::IndexOutOfRange, page),
            ParentRef::Node(id) => node_error(OpErrorCode::IndexOutOfRange, id),
        });
    }
    order.splice(index..index, targets.iter().copied());
    let mut ops = moves(parent, current, &order, &moved);
    // Keep world transforms of nodes that change parent, computed in the
    // document before the command: no moved node is an ancestor of `parent`
    // (that would be a cycle, which the move rejects).
    let to_page = parent_to_page(doc, parent);
    for &id in targets {
        if doc.parent(id) == Some(parent) {
            continue;
        }
        let Some(page_transform) = doc.local_to_page(id) else {
            continue;
        };
        let local = to_page.inverse() * page_transform;
        let mut patch = chromavel_core::PropPatch::default();
        patch.common.transform = Some(local);
        ops.push(Op::SetProps { id, patch });
    }
    Ok(ops)
}

/// The targets grouped by parent, parents in the order of their first target.
fn by_parent(doc: &Document, targets: &[NodeId]) -> Vec<(ParentRef, BTreeSet<NodeId>)> {
    let mut groups: Vec<(ParentRef, BTreeSet<NodeId>)> = Vec::new();
    let mut index: BTreeMap<ParentRef, usize> = BTreeMap::new();
    for &id in targets {
        let Some(parent) = doc.parent(id) else {
            continue;
        };
        let slot = *index.entry(parent).or_insert_with(|| {
            groups.push((parent, BTreeSet::new()));
            groups.len() - 1
        });
        groups[slot].1.insert(id);
    }
    groups
}

/// The new order of a child list for a relative target.
fn relative_order(current: &[NodeId], moved: &BTreeSet<NodeId>, to: ReorderTarget) -> Vec<NodeId> {
    let mut order = current.to_vec();
    let is_moved = |id: &NodeId| moved.contains(id);
    match to {
        ReorderTarget::Forward => {
            for i in (0..order.len().saturating_sub(1)).rev() {
                if is_moved(&order[i]) && !is_moved(&order[i + 1]) {
                    order.swap(i, i + 1);
                }
            }
        }
        ReorderTarget::Backward => {
            for i in 1..order.len() {
                if is_moved(&order[i]) && !is_moved(&order[i - 1]) {
                    order.swap(i, i - 1);
                }
            }
        }
        ReorderTarget::Front | ReorderTarget::Back => {
            let (mut targets, rest): (Vec<NodeId>, Vec<NodeId>) =
                order.into_iter().partition(is_moved);
            order = if to == ReorderTarget::Front {
                rest.into_iter().chain(targets).collect()
            } else {
                targets.extend(rest);
                targets
            };
        }
        ReorderTarget::Into { .. } => {}
    }
    order
}

/// `MoveNode` ops that turn `parent`'s child list `current` into `order`,
/// moving only the nodes in `moved` (which may come from other parents), each
/// once and only when its position changes.
fn moves(
    parent: ParentRef,
    current: &[NodeId],
    order: &[NodeId],
    moved: &BTreeSet<NodeId>,
) -> Vec<Op> {
    let mut list = current.to_vec();
    let mut ops = Vec::new();
    for (position, &id) in order.iter().enumerate() {
        if !moved.contains(&id) {
            continue;
        }
        let was = list.iter().position(|&other| other == id);
        if let Some(was) = was {
            list.remove(was);
        }
        // After the node that precedes it in the new order, which is already
        // in place.
        let index = match position {
            0 => 0,
            _ => list
                .iter()
                .position(|&other| other == order[position - 1])
                .map_or(0, |before| before + 1),
        };
        list.insert(index, id);
        if was != Some(index) {
            ops.push(Op::MoveNode { id, parent, index });
        }
    }
    ops
}

/// The outcome of a resolution.
pub(crate) fn outcome(resolution: &Resolution) -> CommandOutcome {
    CommandOutcome {
        created: resolution.created.clone(),
        fonts: Vec::new(),
        report: None,
        exported: None,
    }
}
