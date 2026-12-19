//! Alignment and distribution (SPEC-EDT-007): pure functions over the
//! document and the selection, and the resolvers of `Align` and `Distribute`.
//!
//! A selected node takes part with the axis-aligned page bounds of its box
//! (FR-1). Movers are moved; anchors (locked, or inside a locked node) are
//! the reference and never move; hidden nodes and nodes without a box are
//! ignored (FR-2 – FR-4). Each mover is translated along one axis in page
//! space through [`Plan::ops`], the one gesture function of SPEC-EDT-002.

use chromavel_core::{Affine, Document, NodeId, Op, Rect, TextExtents, Vec2};

use super::registry::{
    CommandKind, CommandResolver, Registry, Resolution, ResolveContext, wrong_command,
};
use super::resolvers::{LABELS, counted};
use super::selection;
use super::transform::{self, Plan};
use crate::protocol::{
    Alignment, ArrangeState, Command, DistributeAxis, EngineError, Severity, codes,
};

/// FR-16: translations up to this many page units are not applied.
pub const TOLERANCE: f64 = 1e-6;

const ALIGN: usize = 13;
const DISTRIBUTE: usize = 14;

/// Registers the resolvers of `Align` and `Distribute`.
pub(super) fn register(registry: &mut Registry) {
    registry.register(CommandKind::Align, Box::new(Align));
    registry.register(CommandKind::Distribute, Box::new(Distribute));
}

/// FR-1: the axis-aligned page bounds of the node's box; `None` when it has
/// no box or the box is not finite.
#[must_use]
pub fn bounds(doc: &Document, id: NodeId, text: &dyn TextExtents) -> Option<Rect> {
    let node_box = transform::node_box(doc, id, text)?;
    let corners = node_box.corners();
    let rect = corners[1..]
        .iter()
        .fold(Rect::from_points(corners[0], corners[0]), |rect, &p| {
            rect.union_pt(p)
        });
    [rect.x0, rect.y0, rect.x1, rect.y1]
        .iter()
        .all(|value| value.is_finite())
        .then_some(rect)
}

/// A node that takes part in a command.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Participant {
    /// The node.
    pub id: NodeId,
    /// Its bounds (FR-1).
    pub bounds: Rect,
    /// Whether the command may move it (FR-2); else it is an anchor (FR-3).
    pub mover: bool,
}

/// FR-2 – FR-4: the selection's movers and anchors, in document order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Participants {
    /// Back to front.
    pub list: Vec<Participant>,
}

impl Participants {
    /// The movers.
    pub fn movers(&self) -> impl Iterator<Item = &Participant> {
        self.list.iter().filter(|p| p.mover)
    }

    /// The anchors.
    pub fn anchors(&self) -> impl Iterator<Item = &Participant> {
        self.list.iter().filter(|p| !p.mover)
    }
}

fn visible(doc: &Document, id: NodeId) -> bool {
    let shown = |id: NodeId| doc.node(id).is_some_and(chromavel_core::Node::visible);
    shown(id) && doc.ancestors(id).all(shown)
}

/// FR-2 – FR-5, FR-10: the participants of `selection`, which is in
/// back-to-front document order.
///
/// # Errors
///
/// `selection.empty` with nothing selected, `selection.mixed_pages` with
/// participants on several pages, `selection.locked` when none can move.
pub fn participants(
    doc: &Document,
    selection: &[NodeId],
    text: &dyn TextExtents,
) -> Result<Participants, EngineError> {
    if selection.is_empty() {
        return Err(EngineError::new(codes::SELECTION_EMPTY, Severity::Info));
    }
    let mut list = Vec::with_capacity(selection.len());
    let mut page = None;
    for &id in selection {
        if !visible(doc, id) {
            continue;
        }
        let Some(bounds) = bounds(doc, id, text) else {
            continue;
        };
        let Some(on) = doc.page_of(id) else {
            continue;
        };
        if *page.get_or_insert(on) != on {
            return Err(EngineError::new(
                codes::SELECTION_MIXED_PAGES,
                Severity::Warning,
            ));
        }
        list.push(Participant {
            id,
            bounds,
            mover: selection::selectable(doc, id),
        });
    }
    if !list.iter().any(|p| p.mover) {
        return Err(EngineError::new(codes::SELECTION_LOCKED, Severity::Warning));
    }
    Ok(Participants { list })
}

fn union(rects: impl Iterator<Item = Rect>) -> Option<Rect> {
    rects.reduce(|a, b| a.union(b))
}

/// The artboard that contains `id`: its nearest ancestor that is one.
fn containing_artboard(doc: &Document, id: NodeId) -> Option<NodeId> {
    doc.ancestors(id)
        .take(doc.node_count())
        .find(|&ancestor| selection::is_artboard(doc, ancestor))
}

/// FR-8: the anchors' union; else, with two or more movers, theirs; else the
/// bounds of the artboard that contains the one mover.
///
/// # Errors
///
/// `selection.no_artboard` for one mover without anchors outside every
/// artboard.
pub fn reference(
    doc: &Document,
    participants: &Participants,
    text: &dyn TextExtents,
) -> Result<Rect, EngineError> {
    if let Some(rect) = union(participants.anchors().map(|p| p.bounds)) {
        return Ok(rect);
    }
    let no_artboard = || EngineError::new(codes::SELECTION_NO_ARTBOARD, Severity::Info);
    let mut movers = participants.movers();
    let Some(first) = movers.next() else {
        return Err(no_artboard());
    };
    if movers.next().is_some() {
        return union(participants.movers().map(|p| p.bounds)).ok_or_else(no_artboard);
    }
    containing_artboard(doc, first.id)
        .and_then(|artboard| bounds(doc, artboard, text))
        .ok_or_else(no_artboard)
}

/// A translation along x or y, or `None` when it is within the tolerance.
fn shift(delta: f64, horizontal: bool) -> Option<Vec2> {
    (delta.abs() > TOLERANCE && delta.is_finite()).then(|| {
        if horizontal {
            Vec2::new(delta, 0.0)
        } else {
            Vec2::new(0.0, delta)
        }
    })
}

/// FR-7, FR-9, FR-16: the page-space translation of each mover that moves.
#[must_use]
pub fn align(
    participants: &Participants,
    reference: Rect,
    alignment: Alignment,
) -> Vec<(NodeId, Vec2)> {
    let line = |rect: Rect| match alignment {
        Alignment::Left => rect.x0,
        Alignment::HorizontalCenter => (rect.x0 + rect.x1) / 2.0,
        Alignment::Right => rect.x1,
        Alignment::Top => rect.y0,
        Alignment::VerticalMiddle => (rect.y0 + rect.y1) / 2.0,
        Alignment::Bottom => rect.y1,
    };
    let horizontal = matches!(
        alignment,
        Alignment::Left | Alignment::HorizontalCenter | Alignment::Right
    );
    let target = line(reference);
    participants
        .movers()
        .filter_map(|p| Some((p.id, shift(target - line(p.bounds), horizontal)?)))
        .collect()
}

/// One participant along the axis of `Distribute`.
#[derive(Clone, Copy)]
struct Item {
    lead: f64,
    trail: f64,
    center: f64,
    /// Its place in document order.
    index: usize,
    mover: bool,
}

/// FR-11 – FR-14, FR-16: the page-space translation of each mover that
/// moves, in document order.
///
/// # Errors
///
/// `selection.too_few` with fewer than three participants.
pub fn distribute(
    participants: &Participants,
    axis: DistributeAxis,
) -> Result<Vec<(NodeId, Vec2)>, EngineError> {
    if participants.list.len() < 3 {
        return Err(EngineError::new(codes::SELECTION_TOO_FEW, Severity::Info));
    }
    let horizontal = axis == DistributeAxis::Horizontal;
    let mut items: Vec<Item> = participants
        .list
        .iter()
        .enumerate()
        .map(|(index, p)| {
            let (lead, trail) = if horizontal {
                (p.bounds.x0, p.bounds.x1)
            } else {
                (p.bounds.y0, p.bounds.y1)
            };
            Item {
                lead,
                trail,
                center: f64::midpoint(lead, trail),
                index,
                mover: p.mover,
            }
        })
        .collect();
    items.sort_by(|a, b| a.center.total_cmp(&b.center).then(a.index.cmp(&b.index)));
    let last = items.len() - 1;
    let fixed: Vec<usize> = (0..items.len())
        .filter(|&i| i == 0 || i == last || !items[i].mover)
        .collect();
    let mut moves: Vec<(usize, Vec2)> = Vec::new();
    for pair in fixed.windows(2) {
        let (a, b) = (items[pair[0]], items[pair[1]]);
        let run = &items[pair[0] + 1..pair[1]];
        if run.is_empty() {
            continue;
        }
        #[allow(clippy::cast_precision_loss)]
        let slots = run.len() as f64 + 1.0;
        let extents: f64 = run.iter().map(|item| item.trail - item.lead).sum();
        let gap = (b.lead - a.trail - extents) / slots;
        let step = (b.center - a.center) / slots;
        let mut cursor = a.trail;
        for (k, item) in run.iter().enumerate() {
            let delta = if gap >= 0.0 {
                let lead = cursor + gap;
                cursor = lead + (item.trail - item.lead);
                lead - item.lead
            } else {
                #[allow(clippy::cast_precision_loss)]
                let place = (k + 1) as f64;
                a.center + step * place - item.center
            };
            if let Some(shift) = shift(delta, horizontal) {
                moves.push((item.index, shift));
            }
        }
    }
    moves.sort_by_key(|&(index, _)| index);
    Ok(moves
        .into_iter()
        .map(|(index, shift)| (participants.list[index].id, shift))
        .collect())
}

/// FR-20: what the two commands would answer, without computing any
/// movement.
#[must_use]
pub fn availability(
    doc: Option<&Document>,
    selection: &[NodeId],
    text: &dyn TextExtents,
    read_only: bool,
) -> ArrangeState {
    let both = |code: &str| ArrangeState {
        align: Some(code.to_owned()),
        distribute: Some(code.to_owned()),
    };
    if read_only {
        return both(codes::READ_ONLY);
    }
    let Some(doc) = doc else {
        return both(codes::SELECTION_EMPTY);
    };
    match participants(doc, selection, text) {
        Err(error) => both(&error.code),
        Ok(participants) => ArrangeState {
            align: reference(doc, &participants, text)
                .err()
                .map(|error| error.code),
            distribute: (participants.list.len() < 3).then(|| codes::SELECTION_TOO_FEW.to_owned()),
        },
    }
}

/// The ops translating each node by its page-space delta.
fn ops(cx: &ResolveContext<'_>, moves: &[(NodeId, Vec2)]) -> Vec<Op> {
    moves
        .iter()
        .flat_map(|&(id, delta)| {
            Plan::new(cx.document, &[id], cx.text).ops(transform::snap(Affine::translate(delta)))
        })
        .collect()
}

fn resolution(cx: &ResolveContext<'_>, moves: &[(NodeId, Vec2)], label: usize) -> Resolution {
    Resolution {
        ops: ops(cx, moves),
        label: counted(LABELS[label], moves.len()),
        selection: None,
        created: Vec::new(),
    }
}

/// `Align { alignment }` on the selection.
struct Align;

impl CommandResolver for Align {
    fn resolve(
        &self,
        cx: &mut ResolveContext<'_>,
        command: &Command,
    ) -> Result<Resolution, EngineError> {
        let Command::Align { alignment } = command else {
            return Err(wrong_command());
        };
        let participants = participants(cx.document, cx.selection, cx.text)?;
        let reference = reference(cx.document, &participants, cx.text)?;
        let moves = align(&participants, reference, *alignment);
        Ok(resolution(cx, &moves, ALIGN))
    }
}

/// `Distribute { axis }` on the selection.
struct Distribute;

impl CommandResolver for Distribute {
    fn resolve(
        &self,
        cx: &mut ResolveContext<'_>,
        command: &Command,
    ) -> Result<Resolution, EngineError> {
        let Command::Distribute { axis } = command else {
            return Err(wrong_command());
        };
        let participants = participants(cx.document, cx.selection, cx.text)?;
        let moves = distribute(&participants, *axis)?;
        Ok(resolution(cx, &moves, DISTRIBUTE))
    }
}

#[cfg(test)]
mod tests;
