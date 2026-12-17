//! Selection rules (SPEC-EDT-002 FR-2 – FR-13): pure functions over the
//! document and the selection. `Select`, `SelectAll` and the select tool's
//! clicks and keys all call them, so the pointer, keyboard and command paths
//! cannot diverge. The scope is derived from the selection (section 5), never
//! stored. Every function is total: unknown IDs and corrupt trees give empty
//! or partial results, never a panic (TR-6).

use std::collections::BTreeSet;

use chromavel_core::{Document, HitScope, NodeId, NodeKind, PageId, ParentRef};

/// Whether `id` is a group or a node of unknown kind: a container a scope can
/// be (FR-3).
fn is_group(doc: &Document, id: NodeId) -> bool {
    doc.node(id)
        .is_some_and(|node| matches!(node.kind(), NodeKind::Group(_) | NodeKind::Unknown(_)))
}

/// Whether `id` is an artboard.
#[must_use]
pub fn is_artboard(doc: &Document, id: NodeId) -> bool {
    doc.node(id)
        .is_some_and(|node| matches!(node.kind(), NodeKind::Artboard(_)))
}

/// Whether canvas selection may pick `id`: it and its ancestors are visible
/// and unlocked (FR-11).
#[must_use]
pub fn selectable(doc: &Document, id: NodeId) -> bool {
    let usable = |id: NodeId| {
        doc.node(id)
            .is_some_and(|node| node.visible() && !node.locked())
    };
    usable(id) && doc.ancestors(id).all(usable)
}

/// The scope (FR-3): the parent the selected nodes share when it is a group or
/// a node of unknown kind; `None` at the top level.
#[must_use]
pub fn scope(doc: &Document, selection: &[NodeId]) -> Option<NodeId> {
    let parent = doc.parent(*selection.first()?)?;
    if selection.iter().any(|&id| doc.parent(id) != Some(parent)) {
        return None;
    }
    match parent {
        ParentRef::Node(parent) if is_group(doc, parent) => Some(parent),
        ParentRef::Node(_) | ParentRef::Page(_) => None,
    }
}

/// The hit scope a click uses (FR-3): `Deep` with `Mod`, else `Within` the
/// scope, else `Top`.
#[must_use]
pub fn hit_scope(doc: &Document, selection: &[NodeId], deep: bool) -> HitScope {
    if deep {
        return HitScope::Deep;
    }
    scope(doc, selection).map_or(HitScope::Top, HitScope::Within)
}

/// FR-2: the union of `kept` and `named` without a node and its ancestor both
/// selected. Nodes of `named` win over those of `kept`; within each list the
/// ancestor wins. Unknown IDs are dropped. Unordered.
#[must_use]
pub fn normalize(doc: &Document, kept: &[NodeId], named: &[NodeId]) -> Vec<NodeId> {
    let named = without_descendants(doc, named);
    let named_set: BTreeSet<NodeId> = named.iter().copied().collect();
    // Every ancestor of a named node: a kept node among them loses.
    let above: BTreeSet<NodeId> = named.iter().flat_map(|&id| doc.ancestors(id)).collect();
    let kept: Vec<NodeId> = kept
        .iter()
        .copied()
        .filter(|&id| {
            !named_set.contains(&id)
                && !above.contains(&id)
                && !doc
                    .ancestors(id)
                    .any(|ancestor| named_set.contains(&ancestor))
        })
        .collect();
    let mut result = without_descendants(doc, &kept);
    result.extend(named);
    result
}

/// `ids` that exist, once each, without those that have an ancestor among them.
fn without_descendants(doc: &Document, ids: &[NodeId]) -> Vec<NodeId> {
    let set: BTreeSet<NodeId> = ids
        .iter()
        .copied()
        .filter(|&id| doc.node(id).is_some())
        .collect();
    set.iter()
        .copied()
        .filter(|&id| !doc.ancestors(id).any(|ancestor| set.contains(&ancestor)))
        .collect()
}

/// FR-13: every selectable node at the scope: the scope's children, or at the
/// top level the page's direct children that are not artboards and the direct
/// children of its artboards.
#[must_use]
pub fn select_all(doc: &Document, page: PageId, selection: &[NodeId]) -> Vec<NodeId> {
    let selectable_children = |parent: ParentRef| {
        doc.children(parent)
            .iter()
            .copied()
            .filter(|&id| selectable(doc, id))
            .collect::<Vec<_>>()
    };
    if let Some(scope) = scope(doc, selection) {
        return selectable_children(ParentRef::Node(scope));
    }
    let mut all = Vec::new();
    for &id in doc.children(ParentRef::Page(page)) {
        if is_artboard(doc, id) {
            all.extend(selectable_children(ParentRef::Node(id)));
        } else if selectable(doc, id) {
            all.push(id);
        }
    }
    all
}

/// FR-12, `Tab` (`forward`) and `Shift`+`Tab`: the next or previous selectable
/// sibling of the frontmost or backmost selected node, wrapping round; that
/// node itself when it has none. Empty for an empty selection.
#[must_use]
pub fn sibling(doc: &Document, selection: &[NodeId], forward: bool) -> Vec<NodeId> {
    let anchor = if forward {
        selection.last()
    } else {
        selection.first()
    };
    let Some(&anchor) = anchor else {
        return Vec::new();
    };
    let Some(parent) = doc.parent(anchor) else {
        return Vec::new();
    };
    let siblings = doc.children(parent);
    let Some(index) = siblings.iter().position(|&id| id == anchor) else {
        return vec![anchor];
    };
    let count = siblings.len();
    (1..count)
        .map(|step| {
            if forward {
                (index + step) % count
            } else {
                (index + count - step) % count
            }
        })
        .filter_map(|i| siblings.get(i).copied())
        .find(|&id| selectable(doc, id))
        .map_or_else(|| vec![anchor], |id| vec![id])
}

/// FR-12, `Enter`: each selected container replaced by its selectable
/// children; other nodes, and containers without such children, stay.
#[must_use]
pub fn children(doc: &Document, selection: &[NodeId]) -> Vec<NodeId> {
    let mut result = Vec::new();
    for &id in selection {
        let container = doc.node(id).is_some_and(|node| node.kind().is_container());
        let inner: Vec<NodeId> = if container {
            doc.children(ParentRef::Node(id))
                .iter()
                .copied()
                .filter(|&child| selectable(doc, child))
                .collect()
        } else {
            Vec::new()
        };
        if inner.is_empty() {
            result.push(id);
        } else {
            result.extend(inner);
        }
    }
    normalize(doc, &[], &result)
}

/// FR-12, `Shift`+`Enter`: each selected node replaced by its parent, unless
/// the parent is a page.
#[must_use]
pub fn parents(doc: &Document, selection: &[NodeId]) -> Vec<NodeId> {
    let lifted: Vec<NodeId> = selection
        .iter()
        .map(|&id| match doc.parent(id) {
            Some(ParentRef::Node(parent)) => parent,
            Some(ParentRef::Page(_)) | None => id,
        })
        .collect();
    normalize(doc, &[], &lifted)
}

/// FR-5, Escape: the scope group, or nothing at the top level.
#[must_use]
pub fn escape(doc: &Document, selection: &[NodeId]) -> Vec<NodeId> {
    scope(doc, selection).into_iter().collect()
}

/// FR-9, select-behind: among `hits` (front to back), the one after the
/// frontmost selected one, wrapping round; the front one when none is
/// selected. `None` without hits.
#[must_use]
pub fn behind(hits: &[NodeId], selection: &[NodeId]) -> Option<NodeId> {
    let front = *hits.first()?;
    let Some(index) = hits.iter().position(|id| selection.contains(id)) else {
        return Some(front);
    };
    hits.get((index + 1) % hits.len()).copied()
}

#[cfg(test)]
mod tests;
