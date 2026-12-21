//! Artboards (SPEC-EDT-012 FR-9, FR-17 – FR-35): the current artboard, the
//! free place of a new one, `AddArtboard`, `GoToArtboard`, the label zones
//! that the canvas shows and the select and artboard tools hit, and the
//! artboards that nodes moved by the pointer become children of.

use std::collections::{HashMap, HashSet};

use chromavel_core::{
    Affine, ArtboardData, Document, Label, Node, NodeId, NodeKind, Op, PageId, ParentRef, Point,
    Rect, Size, TextExtents, Vec2,
};

use super::Session;
use super::creation::invertible;
use super::naming::numbered;
use super::registry::{
    CommandKind, CommandResolver, Registry, Resolution, ResolveContext, wrong_command,
};
use super::resolvers::{self, LABELS};
use super::viewport::Viewport;
use super::{snap, transform};
use crate::protocol::{
    ArtboardLabel, ArtboardLabelsState, Command, CommandOutcome, Direction, EngineError, FitTarget,
    SelectMode, Severity, codes,
};

/// The height of a label zone, CSS px (FR-25).
pub const LABEL_HEIGHT: f64 = 20.0;
/// The narrowest artboard with a label zone and the widest zone, CSS px (FR-25).
pub const LABEL_WIDTH: (f64, f64) = (24.0, 240.0);
/// The gap between the right-most artboard and the free place, page units (FR-21).
pub const FREE_PLACE_GAP: f64 = 100.0;
/// The size of an artboard made by a click on a page without one (FR-19).
pub const DEFAULT_SIZE: Size = Size::new(1920.0, 1080.0);
/// The sides `AddArtboard` takes, page units (FR-20).
const SIDE: std::ops::RangeInclusive<f64> = 1.0..=16_384.0;

/// Registers `AddArtboard`.
pub(super) fn register(registry: &mut Registry) {
    registry.register(CommandKind::AddArtboard, Box::new(AddArtboard));
}

/// The artboards of `page`, in its child order.
pub(super) fn all(doc: &Document, page: PageId) -> impl DoubleEndedIterator<Item = NodeId> {
    doc.children(ParentRef::Page(page))
        .iter()
        .copied()
        .filter(|&id| data(doc, id).is_some())
}

/// The first artboard of `page` (section 3).
pub(super) fn first(doc: &Document, page: PageId) -> Option<NodeId> {
    all(doc, page).next()
}

/// The current artboard (FR-9): the selected one, or the one holding the
/// first selected node, else the first of `page`.
#[must_use]
pub fn current(doc: &Document, page: PageId, selection: &[NodeId]) -> Option<NodeId> {
    selection
        .first()
        .and_then(|&id| doc.artboard_of(id))
        .or_else(|| first(doc, page))
}

/// The artboard data of `id`, if it is an artboard.
fn data(doc: &Document, id: NodeId) -> Option<&ArtboardData> {
    match doc.node(id)?.kind() {
        NodeKind::Artboard(artboard) => Some(artboard),
        _ => None,
    }
}

/// The bounds of the artboard `id` (section 3): the axis-aligned page
/// rectangle around its own.
pub(super) fn bounds(doc: &Document, id: NodeId) -> Option<Rect> {
    let own = data(doc, id)?.size().to_rect();
    let bounds = doc.local_to_page(id)?.transform_rect_bbox(own);
    bounds.is_finite().then_some(bounds)
}

/// The size of the current artboard, else [`DEFAULT_SIZE`] (FR-19).
pub(super) fn default_size(doc: &Document, page: PageId, selection: &[NodeId]) -> Size {
    current(doc, page, selection)
        .and_then(|id| data(doc, id))
        .map_or(DEFAULT_SIZE, ArtboardData::size)
}

/// The free place (FR-21) after artboards whose right-most edge is `right`:
/// the top left corner of the next one, at `top`. Without artboards, the
/// page's origin.
pub(super) fn place_after(right: Option<f64>, top: f64) -> Point {
    right.map_or(Point::ORIGIN, |right| {
        Point::new(right + FREE_PLACE_GAP, top)
    })
}

/// The right-most edge of the bounds of `page`'s artboards, hidden ones
/// included.
pub(super) fn right_edge(doc: &Document, page: PageId) -> Option<f64> {
    all(doc, page)
        .filter_map(|id| bounds(doc, id))
        .map(|rect| rect.x1)
        .reduce(f64::max)
}

/// The free place of `page` for a new artboard (FR-21), at the top of the
/// current one.
#[must_use]
pub fn free_place(doc: &Document, page: PageId, selection: &[NodeId]) -> Point {
    let top = current(doc, page, selection)
        .and_then(|id| bounds(doc, id))
        .map_or(0.0, |rect| rect.y0);
    place_after(right_edge(doc, page), top)
}

/// The label zones of the visible artboards of `page` (FR-25), front to
/// back, in canvas CSS px.
#[must_use]
pub fn label_zones(doc: &Document, page: PageId, viewport: &Viewport) -> Vec<(NodeId, Rect)> {
    all(doc, page)
        .rev()
        .filter(|&id| doc.node(id).is_some_and(Node::visible))
        .filter_map(|id| {
            let rect = bounds(doc, id)?;
            let corner = viewport.page_to_screen(rect.origin());
            let width = rect.width() * viewport.zoom;
            (width >= LABEL_WIDTH.0).then(|| {
                let size = Size::new(width.min(LABEL_WIDTH.1), LABEL_HEIGHT);
                let origin = Point::new(corner.x, corner.y - LABEL_HEIGHT);
                (id, Rect::from_origin_size(origin, size))
            })
        })
        .collect()
}

/// The unlocked artboard whose label zone a press at the canvas point
/// `position` takes: the frontmost one's (FR-27).
pub(super) fn label_at(
    doc: &Document,
    page: PageId,
    viewport: &Viewport,
    position: Point,
) -> Option<NodeId> {
    label_zones(doc, page, viewport)
        .into_iter()
        .find(|&(id, zone)| {
            zone.contains(position) && doc.node(id).is_some_and(|node| !node.locked())
        })
        .map(|(id, _)| id)
}

/// The `ArtboardLabels` view model (FR-26): the zones that intersect the
/// canvas.
pub(super) fn labels(
    shown: Option<(&Document, PageId)>,
    selection: &[NodeId],
    viewport: &Viewport,
) -> ArtboardLabelsState {
    let Some((doc, page)) = shown else {
        return ArtboardLabelsState::default();
    };
    let canvas = viewport.canvas_size.to_rect();
    let labels = label_zones(doc, page, viewport)
        .into_iter()
        .filter(|(_, zone)| {
            let seen = zone.intersect(canvas);
            seen.width() > 0.0 && seen.height() > 0.0
        })
        .filter_map(|(id, zone)| {
            let node = doc.node(id)?;
            Some(ArtboardLabel {
                id,
                name: node.name().to_owned(),
                zone: [zone.x0, zone.y0, zone.width(), zone.height()],
                selected: selection.contains(&id),
                locked: node.locked(),
            })
        })
        .collect();
    ArtboardLabelsState { labels }
}

/// The visible artboard `direction` steps to from the current one, in the
/// child order of `page` and wrapping round (FR-24).
fn step(
    doc: &Document,
    page: PageId,
    selection: &[NodeId],
    direction: Direction,
) -> Option<NodeId> {
    let order: Vec<NodeId> = all(doc, page).collect();
    let from = current(doc, page, selection)
        .and_then(|id| order.iter().position(|&other| other == id))
        .unwrap_or(0);
    let count = order.len();
    // From the neighbor round to the current one itself.
    (1..=count)
        .map(|distance| match direction {
            Direction::Next => (from + distance) % count,
            Direction::Previous => (from + count - distance) % count,
        })
        .map(|index| order[index])
        .find(|&id| doc.node(id).is_some_and(Node::visible))
}

/// A visible, unlocked artboard: one that nodes can be created on or dragged
/// into.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Board {
    id: NodeId,
    to_page: Affine,
    /// The inverse of `to_page`.
    to_local: Affine,
    size: Size,
}

impl Board {
    /// `id`, if it is such an artboard.
    pub(super) fn new(doc: &Document, id: NodeId) -> Option<Self> {
        let size = data(doc, id)?.size();
        let node = doc.node(id)?;
        if !node.visible() || node.locked() {
            return None;
        }
        let to_page = doc.local_to_page(id).filter(invertible)?;
        Some(Self {
            id,
            to_page,
            to_local: to_page.inverse(),
            size,
        })
    }

    /// Whether its own, possibly rotated, rectangle contains the page point
    /// `at`, edges included.
    pub(super) fn contains(&self, at: Point) -> bool {
        let local = self.to_local * at;
        (0.0..=self.size.width).contains(&local.x) && (0.0..=self.size.height).contains(&local.y)
    }

    /// The local transform that gives a child the page transform `page`.
    fn local(&self, page: Affine) -> Affine {
        let local = self.to_local * page;
        // What rounding moved it by, far from the origin.
        let error = page.translation() - (self.to_page * local).translation();
        let [a, b, c, d, ..] = self.to_local.as_coeffs();
        let back = Affine::new([a, b, c, d, 0.0, 0.0]) * error.to_point();
        local.with_translation(local.translation() + back.to_vec2())
    }
}

/// A top-level node moved by a gesture (FR-30), as it was when the gesture
/// began.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Root {
    /// The node.
    pub id: NodeId,
    /// The page or artboard it was a child of.
    pub parent: ParentRef,
    /// Its local-to-page transform.
    pub to_page: Affine,
    /// The center of its page bounds.
    pub center: Point,
}

impl Root {
    /// The node `id` as a root; `None` for an artboard, a node inside a group
    /// (FR-32) or one without bounds.
    #[must_use]
    pub fn new(doc: &Document, id: NodeId, text: &dyn TextExtents) -> Option<Self> {
        let parent = doc.parent(id)?;
        let top_level = match parent {
            ParentRef::Page(_) => data(doc, id).is_none(),
            ParentRef::Node(parent) => data(doc, parent).is_some(),
        };
        if !top_level {
            return None;
        }
        Some(Self {
            id,
            parent,
            to_page: doc.local_to_page(id)?,
            center: snap::page_bounds(doc, id, text)?.center(),
        })
    }
}

/// What a moved node becomes a child of (FR-31).
#[derive(Clone, Debug, PartialEq)]
pub struct Reparented {
    /// The node.
    pub id: NodeId,
    /// Its new parent.
    pub target: ParentRef,
    /// The ops that put it there, where the move leaves it on the page.
    pub ops: [Op; 2],
}

/// The parents that the nodes moved by a gesture can get (FR-30): the page
/// and its visible, unlocked artboards that the gesture does not move.
#[derive(Clone, Debug, PartialEq)]
pub struct Targets {
    page: ParentRef,
    /// Front to back.
    boards: Vec<Board>,
    /// How many children of the page and of each artboard are not moved roots.
    others: HashMap<ParentRef, usize>,
}

impl Targets {
    /// The targets on `page` of a gesture that moves `moved`. They are the
    /// same before and during the gesture's previews.
    #[must_use]
    pub fn collect(doc: &Document, page: PageId, moved: &[NodeId]) -> Self {
        let moved: HashSet<NodeId> = moved.iter().copied().collect();
        let page = ParentRef::Page(page);
        let others = |parent: ParentRef| {
            let count = doc
                .children(parent)
                .iter()
                .filter(|&&id| !moved.contains(&id) || data(doc, id).is_some())
                .count();
            (parent, count)
        };
        let artboards = doc
            .children(page)
            .iter()
            .rev()
            .copied()
            .filter(|&id| data(doc, id).is_some());
        Self {
            page,
            boards: artboards
                .clone()
                .filter(|id| !moved.contains(id))
                .filter_map(|id| Board::new(doc, id))
                .collect(),
            others: std::iter::once(page)
                .chain(artboards.map(ParentRef::Node))
                .map(others)
                .collect(),
        }
    }

    fn board_at(&self, center: Point) -> Option<&Board> {
        self.boards.iter().find(|board| board.contains(center))
    }

    /// The parent of a node whose bounds have their center at the page point
    /// `center`: the frontmost artboard containing it, else the page (FR-30).
    #[must_use]
    pub fn parent_at(&self, center: Point) -> ParentRef {
        self.board_at(center)
            .map_or(self.page, |board| ParentRef::Node(board.id))
    }

    /// Those of `roots`, given in document order, whose parent changes when
    /// they move by `delta` page units (FR-31): each goes in front of its
    /// target's other children, and those that enter the same target keep
    /// their order. The ops apply in order to the state at the gesture's start.
    #[must_use]
    pub fn reparent(&self, roots: &[Root], delta: Vec2) -> Vec<Reparented> {
        let mut children = self.others.clone();
        for root in roots {
            *children.entry(root.parent).or_default() += 1;
        }
        roots
            .iter()
            .filter_map(|root| {
                let board = self.board_at(root.center + delta);
                let target = board.map_or(self.page, |board| ParentRef::Node(board.id));
                if target == root.parent {
                    return None;
                }
                if let Some(count) = children.get_mut(&root.parent) {
                    *count = count.saturating_sub(1);
                }
                let count = children.entry(target).or_default();
                let index = *count;
                *count += 1;
                let to_page = Affine::translate(delta) * root.to_page;
                let local = board.map_or(to_page, |board| board.local(to_page));
                Some(Reparented {
                    id: root.id,
                    target,
                    ops: [
                        Op::MoveNode {
                            id: root.id,
                            parent: target,
                            index,
                        },
                        transform::set(root.id, local, None),
                    ],
                })
            })
            .collect()
    }
}

/// `AddArtboard` (FR-20).
struct AddArtboard;

impl CommandResolver for AddArtboard {
    fn resolve(
        &self,
        cx: &mut ResolveContext<'_>,
        command: &Command,
    ) -> Result<Resolution, EngineError> {
        let Command::AddArtboard { name, size } = command else {
            return Err(wrong_command());
        };
        // Not a number is in no range.
        if !size.iter().all(|side| SIDE.contains(side)) {
            return Err(EngineError::new(
                codes::ARTBOARD_INVALID_SIZE,
                Severity::Error,
            ));
        }
        let doc = cx.document;
        let parent = ParentRef::Page(cx.page);
        let id = NodeId::generate(cx.ids);
        let place = free_place(doc, cx.page, cx.selection);
        let node = Node::new(
            id,
            parent,
            numbered(doc, cx.page, name),
            NodeKind::Artboard(ArtboardData::new(Size::new(size[0], size[1]))),
        )
        .with_transform(Affine::translate(place.to_vec2()));
        Ok(Resolution {
            ops: vec![Op::InsertSubtree {
                nodes: vec![node],
                root: id,
                parent,
                index: doc.children(parent).len(),
            }],
            label: Label::new(LABELS[32]),
            selection: Some(vec![id]),
            created: vec![id],
        })
    }
}

impl Session {
    /// `AddArtboard` (FR-20): one step, then the new artboard in view.
    pub(super) fn add_artboard(
        &mut self,
        command: &Command,
    ) -> Result<CommandOutcome, EngineError> {
        let resolution = self.resolution(command)?;
        let outcome = resolvers::outcome(&resolution);
        self.commit_user(resolution.ops, resolution.label, resolution.selection)?;
        if let [id] = *outcome.created {
            self.reveal_artboard(id);
        }
        Ok(outcome)
    }

    /// Fits the viewport to the artboard `id` of the active page unless its
    /// bounds are entirely visible (FR-20).
    pub(super) fn reveal_artboard(&mut self, id: NodeId) {
        let visible = self.viewport().visible_page_rect();
        let rect = self.document.as_ref().and_then(|doc| bounds(doc, id));
        if rect.is_some_and(|rect| visible.union(rect) != visible) {
            // The artboard is on the active page: the fit cannot fail.
            let _ = self.zoom_to_fit(FitTarget::Artboard { id: Some(id) });
        }
    }

    /// `GoToArtboard` (FR-24). Without a visible artboard it does nothing,
    /// not even end a gesture.
    pub(super) fn go_to_artboard(
        &mut self,
        direction: Direction,
    ) -> Result<CommandOutcome, EngineError> {
        let target = |session: &Self| {
            let (doc, page) = session.document.as_ref().zip(session.active_page())?;
            step(doc, page, &session.selection, direction)
        };
        if target(self).is_none() {
            return Ok(CommandOutcome::default());
        }
        self.interrupt_gesture();
        self.end_text_edit();
        self.commit_active();
        // The committed gesture may have changed what is selected.
        let Some(id) = target(self) else {
            return Ok(CommandOutcome::default());
        };
        self.change_selection(&[id], SelectMode::Replace);
        self.zoom_to_fit(FitTarget::Artboard { id: Some(id) })
    }

    /// The unlocked artboard whose label a press at the canvas point
    /// `position` takes (FR-27).
    pub(super) fn artboard_label_at(&self, position: Point) -> Option<NodeId> {
        let doc = self.document.as_ref()?;
        label_at(doc, self.active_page()?, self.viewport(), position)
    }
}
