//! The snapping service (SPEC-EDT-011 FR-30 – FR-41): pure functions over a
//! [`Targets`] collected once per gesture from the shown page, the view
//! options and the viewport. Matching is stateless: the same targets and
//! the same proposed geometry always give the same [`Snap`] (TR-4).

use std::cmp::Ordering;
use std::collections::BTreeSet;

use chromavel_core::{
    Color, Document, GuideAxis, NodeId, NodeKind, PageId, ParentRef, Point, Rect, TextExtents, Vec2,
};
use chromavel_render::{OverlayItem, OverlayList};

use super::viewport::Viewport;
use crate::protocol::ViewOptions;

/// The snapping threshold, CSS px (FR-33, TR-3).
pub const THRESHOLD: f64 = 6.0;
/// Page units within which a snap line lies on a target after a correction (FR-39).
pub const COINCIDENT: f64 = 1e-6;
/// The least CSS px between drawn layout-grid lines (FR-12, TR-3).
pub const GRID_MIN_SPACING: f64 = 8.0;
/// The least zoom at which the pixel grid is drawn (FR-13, TR-3).
pub const PIXEL_GRID_ZOOM: f64 = 8.0;
/// Smart guides and spacing markers (section 8, "Colors on the canvas").
#[must_use]
pub fn smart_guide() -> Color {
    Color::from_rgba8(0xff, 0x5c, 0x00, 0xff)
}
/// The length of a spacing marker's end ticks, CSS px (FR-39).
const TICK: f64 = 6.0;
/// The most smart-guide items a gesture draws (TR-5).
pub const MAX_OVERLAY_ITEMS: usize = 64;

/// What a target is, in the order that decides equally near pairs (FR-33).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TargetKind {
    /// A guide.
    Guide,
    /// An artboard's edge or center.
    Artboard,
    /// A node's edge or center.
    Node,
    /// An equal-spacing position (FR-35).
    Spacing,
    /// A drawn line of the layout grid.
    Grid,
    /// A drawn line of the pixel grid.
    PixelGrid,
}

/// Which snap line of the gesture, in the order that decides ties (FR-33).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Role {
    /// The left or top edge; a point's only line.
    Start,
    /// The center or middle.
    Center,
    /// The right or bottom edge.
    End,
}

/// An axis of page space.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    /// Along x: matched by vertical lines.
    X,
    /// Along y: matched by horizontal lines.
    Y,
}

/// The axes a gesture snaps on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Axes {
    /// Along x.
    pub x: bool,
    /// Along y.
    pub y: bool,
}

impl Axes {
    /// Both axes.
    pub const BOTH: Self = Self { x: true, y: true };
    /// Along x only.
    pub const X: Self = Self { x: true, y: false };
    /// Along y only.
    pub const Y: Self = Self { x: false, y: true };
    /// Neither.
    pub const NONE: Self = Self { x: false, y: false };
}

/// The sides of a box a resize moves (FR-36).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "one flag per side of the box"
)]
pub struct Sides {
    /// The left side.
    pub left: bool,
    /// The right side.
    pub right: bool,
    /// The top side.
    pub top: bool,
    /// The bottom side.
    pub bottom: bool,
}

/// The kinds of target a point snaps to (FR-28, FR-37).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kinds {
    /// Guides.
    pub guides: bool,
    /// Artboards and nodes.
    pub objects: bool,
    /// The drawn grids.
    pub grid: bool,
}

impl Kinds {
    /// Every kind.
    pub const ALL: Self = Self {
        guides: true,
        objects: true,
        grid: true,
    };
    /// What a dragged guide snaps to: never other guides (FR-28).
    pub const NOT_GUIDES: Self = Self {
        guides: false,
        objects: true,
        grid: true,
    };
}

/// An equal gap that a spacing target makes (FR-39): from `from` to `to`
/// along the match's axis, drawn at `at` along the other.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gap {
    /// Start along the axis.
    pub from: f64,
    /// End along the axis.
    pub to: f64,
    /// Where across it the marker is drawn.
    pub at: f64,
}

/// A target that a snap line lies on after the correction (FR-39).
#[derive(Clone, Debug, PartialEq)]
pub struct Match {
    /// The axis it corrects.
    pub axis: Axis,
    /// What it is; for coinciding artboards and nodes, the first of them.
    pub kind: TargetKind,
    /// Its coordinate along `axis`.
    pub coord: f64,
    /// For an artboard or node: the extent along the other axis spanning the
    /// corrected geometry and every candidate matched at `coord`. `None` for
    /// a guide, drawn across the canvas, and for spacing.
    pub span: Option<(f64, f64)>,
    /// For spacing: the two equal gaps.
    pub gaps: Vec<Gap>,
}

/// The correction of a gesture and what it lies on (FR-33, FR-39).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snap {
    /// Added to the proposed geometry, page units; zero on an axis without a pair.
    pub delta: Vec2,
    /// The coincident targets of (a) – (c); none for a grid match.
    pub matches: Vec<Match>,
}
/// A coincident target: its coordinate, kind and span across the axis.
type Coincident = (f64, TargetKind, Option<(f64, f64)>);

/// A target on one axis.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Target {
    coord: f64,
    kind: TargetKind,
    /// A node's extent along the other axis; `None` for a guide.
    span: Option<(f64, f64)>,
}

/// A node whose bounds give targets (FR-31 b).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Candidate {
    bounds: Rect,
    artboard: bool,
}

/// The drawn grids of one visible, upright artboard (FR-11 – FR-13, FR-31 d).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct GridFrame {
    /// The artboard's page bounds; its top left corner is the grids' origin.
    pub(super) bounds: Rect,
    /// Page units between drawn layout-grid lines, per axis.
    pub(super) layout: Option<(f64, f64)>,
    /// Page units between pixel-grid lines, per axis.
    pub(super) pixel: Option<(f64, f64)>,
    /// Page units between the layout grid's lines when all are drawn, per
    /// axis: when `layout` is coarser, only major lines are drawn.
    pub(super) minor: (f64, f64),
}

/// What a gesture may snap to, collected once and reused until the
/// document or the viewport changes (FR-31, FR-32, FR-41).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Targets {
    /// Vertical lines, by coordinate.
    x: Vec<Target>,
    /// Horizontal lines, by coordinate.
    y: Vec<Target>,
    /// Candidates other than artboards, for equal spacing.
    row: Vec<Rect>,
    grids: Vec<GridFrame>,
    /// [`THRESHOLD`] in page units.
    threshold: f64,
    spacing: bool,
}

/// The page-space bounds of a node's box: its geometry bounds through its
/// transform, as an axis-aligned rectangle (rotated bounds, T-9); the
/// bounds `Align` and `Distribute` use (section 5).
pub fn page_bounds(doc: &Document, id: NodeId, text: &dyn TextExtents) -> Option<Rect> {
    super::arrange::bounds(doc, id, text)
}

/// The page units between drawn layout-grid lines at `zoom` for a grid of
/// `spacing` page units with a major line every `major` (FR-12); `None`
/// when no line is drawn.
#[must_use]
pub fn layout_step(spacing: f64, major: u32, zoom: f64) -> Option<f64> {
    let s = spacing * zoom;
    if s >= GRID_MIN_SPACING {
        Some(spacing)
    } else if major >= 2 && s * f64::from(major) >= GRID_MIN_SPACING {
        Some(spacing * f64::from(major))
    } else {
        None
    }
}

/// Whether two rectangles touch or overlap, edges included.
fn meets(a: Rect, b: Rect) -> bool {
    a.x0 <= b.x1 && b.x0 <= a.x1 && a.y0 <= b.y1 && b.y0 <= a.y1
}

fn range(rect: Rect, axis: Axis) -> (f64, f64) {
    match axis {
        Axis::X => (rect.x0, rect.x1),
        Axis::Y => (rect.y0, rect.y1),
    }
}

fn other(axis: Axis) -> Axis {
    match axis {
        Axis::X => Axis::Y,
        Axis::Y => Axis::X,
    }
}

fn along(vector: Vec2, axis: Axis) -> f64 {
    match axis {
        Axis::X => vector.x,
        Axis::Y => vector.y,
    }
}

/// Visible, with visible ancestors (FR-32).
fn shown(doc: &Document, id: NodeId) -> bool {
    doc.node(id).is_some_and(chromavel_core::Node::visible)
        && doc.ancestors(id).all(|ancestor| {
            doc.node(ancestor)
                .is_some_and(chromavel_core::Node::visible)
        })
}

fn is_artboard(doc: &Document, id: NodeId) -> bool {
    matches!(
        doc.node(id).map(chromavel_core::Node::kind),
        Some(NodeKind::Artboard(_))
    )
}

/// The group that every node of `exclude` is a direct child of, if any (FR-31 b).
fn shared_group(doc: &Document, exclude: &[NodeId]) -> Option<NodeId> {
    let first = exclude.first().and_then(|&id| doc.parent(id))?;
    let ParentRef::Node(group) = first else {
        return None;
    };
    let all = exclude.iter().all(|&id| doc.parent(id) == Some(first));
    let is_group = matches!(
        doc.node(group).map(chromavel_core::Node::kind),
        Some(NodeKind::Group(_))
    );
    (all && is_group).then_some(group)
}

/// The candidates of FR-31 (b): every artboard, every other direct child of
/// the page, every direct child of an artboard and the children of the moved
/// nodes' shared group, in that order.
fn candidate_ids(doc: &Document, page: PageId, exclude: &[NodeId]) -> Vec<NodeId> {
    let mut ids = Vec::new();
    for &top in doc.children(ParentRef::Page(page)) {
        ids.push(top);
        if is_artboard(doc, top) {
            ids.extend_from_slice(doc.children(ParentRef::Node(top)));
        }
    }
    if let Some(group) = shared_group(doc, exclude) {
        // A group's children are never among the others: a group is not an artboard.
        ids.extend_from_slice(doc.children(ParentRef::Node(group)));
    }
    ids
}

/// The grids of an upright artboard (FR-11 – FR-13): its transform neither
/// turns nor flips it. Steps are in its own units, scaled to page units.
fn grid_frame(
    doc: &Document,
    id: NodeId,
    bounds: Rect,
    options: &ViewOptions,
    zoom: f64,
) -> Option<GridFrame> {
    let [a, b, c, d, _, _] = doc.local_to_page(id)?.as_coeffs();
    if b != 0.0 || c != 0.0 || a <= 0.0 || d <= 0.0 {
        return None;
    }
    let layout = options.grid.then(|| {
        let x = layout_step(options.grid_spacing * a, options.grid_major, zoom);
        let y = layout_step(options.grid_spacing * d, options.grid_major, zoom);
        x.zip(y)
    });
    let pixel = (options.pixel_grid && zoom >= PIXEL_GRID_ZOOM).then_some((a, d));
    let layout = layout.flatten();
    (layout.is_some() || pixel.is_some()).then_some(GridFrame {
        bounds,
        layout,
        pixel,
        minor: (options.grid_spacing * a, options.grid_spacing * d),
    })
}

/// The drawn grids of the visible, upright artboards of `page`, in page
/// order (FR-11 – FR-14).
pub(super) fn grid_frames(
    doc: &Document,
    page: PageId,
    options: &ViewOptions,
    viewport: &Viewport,
    text: &dyn TextExtents,
) -> Vec<GridFrame> {
    let visible = viewport.visible_page_rect();
    doc.children(ParentRef::Page(page))
        .iter()
        .filter(|&&id| is_artboard(doc, id) && shown(doc, id))
        .filter_map(|&id| {
            let bounds = page_bounds(doc, id, text).filter(|&bounds| meets(bounds, visible))?;
            grid_frame(doc, id, bounds, options, viewport.zoom)
        })
        .collect()
}

impl Targets {
    /// No targets: a gesture matched against them is not corrected.
    #[must_use]
    pub fn none() -> Self {
        Self::default()
    }

    /// The targets of a gesture on `page` that moves, resizes or creates
    /// `exclude` (FR-31, FR-32); none while `snapping` is off.
    #[must_use]
    pub fn collect(
        doc: &Document,
        page: PageId,
        exclude: &[NodeId],
        options: &ViewOptions,
        viewport: &Viewport,
        text: &dyn TextExtents,
    ) -> Self {
        let mut targets = Self {
            threshold: THRESHOLD / viewport.zoom,
            spacing: options.snap_objects,
            ..Self::default()
        };
        let Some(page_data) = doc.page(page) else {
            return targets;
        };
        if !options.snapping {
            return targets;
        }
        if options.snap_guides && options.guides {
            for guide in page_data.guides() {
                let target = Target {
                    coord: guide.position(),
                    kind: TargetKind::Guide,
                    span: None,
                };
                match guide.axis() {
                    GuideAxis::Vertical => targets.x.push(target),
                    GuideAxis::Horizontal => targets.y.push(target),
                }
            }
        }
        let excluded: BTreeSet<NodeId> = exclude.iter().copied().collect();
        // A group holding a moved node: its bounds follow that node.
        let holds: BTreeSet<NodeId> = exclude
            .iter()
            .flat_map(|&id| doc.ancestors(id))
            .filter(|&ancestor| !is_artboard(doc, ancestor))
            .collect();
        let visible = viewport.visible_page_rect();
        if options.snap_objects || options.snap_grid {
            for id in candidate_ids(doc, page, exclude) {
                if excluded.contains(&id)
                    || doc
                        .ancestors(id)
                        .any(|ancestor| excluded.contains(&ancestor))
                    || holds.contains(&id)
                    || !shown(doc, id)
                {
                    continue;
                }
                let Some(bounds) = page_bounds(doc, id, text) else {
                    continue;
                };
                if !meets(bounds, visible) {
                    continue;
                }
                let candidate = Candidate {
                    bounds,
                    artboard: is_artboard(doc, id),
                };
                if options.snap_objects {
                    targets.push_candidate(candidate);
                }
                if options.snap_grid
                    && candidate.artboard
                    && let Some(frame) = grid_frame(doc, id, bounds, options, viewport.zoom)
                {
                    targets.grids.push(frame);
                }
            }
        }
        let order = |a: &Target, b: &Target| a.coord.total_cmp(&b.coord).then(a.kind.cmp(&b.kind));
        targets.x.sort_by(order);
        targets.y.sort_by(order);
        targets
    }

    fn push_candidate(&mut self, candidate: Candidate) {
        let Candidate { bounds, artboard } = candidate;
        let kind = if artboard {
            TargetKind::Artboard
        } else {
            TargetKind::Node
        };
        let center = bounds.center();
        for coord in [bounds.x0, center.x, bounds.x1] {
            self.x.push(Target {
                coord,
                kind,
                span: Some((bounds.y0, bounds.y1)),
            });
        }
        for coord in [bounds.y0, center.y, bounds.y1] {
            self.y.push(Target {
                coord,
                kind,
                span: Some((bounds.x0, bounds.x1)),
            });
        }
        if !artboard {
            self.row.push(bounds);
        }
    }

    /// Whether there is nothing to snap to.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.x.is_empty() && self.y.is_empty() && self.grids.is_empty()
    }

    /// The threshold in page units.
    #[must_use]
    pub fn threshold(&self) -> f64 {
        self.threshold
    }

    fn axis(&self, axis: Axis) -> &[Target] {
        match axis {
            Axis::X => &self.x,
            Axis::Y => &self.y,
        }
    }

    /// The targets of `axis` within the threshold of `line`.
    fn near(&self, axis: Axis, line: f64) -> &[Target] {
        let targets = self.axis(axis);
        let low = targets.partition_point(|target| target.coord < line - self.threshold);
        let high = targets.partition_point(|target| target.coord <= line + self.threshold);
        &targets[low..high.max(low)]
    }

    /// Moves `bounds`, the union of the moved nodes' bounds at the proposed
    /// position, by its edges and center on `axes` (FR-33 – FR-35).
    #[must_use]
    pub fn snap_box(&self, bounds: Rect, axes: Axes) -> Snap {
        let center = bounds.center();
        let lines = |axis: Axis| match axis {
            Axis::X => vec![
                (bounds.x0, Role::Start),
                (center.x, Role::Center),
                (bounds.x1, Role::End),
            ],
            Axis::Y => vec![
                (bounds.y0, Role::Start),
                (center.y, Role::Center),
                (bounds.y1, Role::End),
            ],
        };
        let mut delta = Vec2::ZERO;
        let mut picked = [false, false];
        // The equal-spacing targets each axis was corrected with. The matches are
        // reported against those of the moved box and, besides, against these:
        // moving on the other axis can end the overlap with a neighbour that made
        // the spacing the correction snapped to.
        let mut spacings: [Vec<SpacingTarget>; 2] = [Vec::new(), Vec::new()];
        for (index, axis) in [Axis::X, Axis::Y].into_iter().enumerate() {
            if !axis_on(axes, axis) {
                continue;
            }
            let spacing = self.spacing_targets(bounds, axis);
            if let Some(correction) = self.pick(axis, &lines(axis), &spacing, Kinds::ALL, bounds) {
                set(&mut delta, axis, correction.delta);
                picked[index] = correction.objects;
            }
            spacings[index] = spacing;
        }
        let moved = bounds + delta;
        let mut matches = Vec::new();
        for (index, axis) in [Axis::X, Axis::Y].into_iter().enumerate() {
            if picked[index] {
                let mut spacing = self.spacing_targets(moved, axis);
                for target in std::mem::take(&mut spacings[index]) {
                    let known = spacing.iter().any(|other| {
                        other.role == target.role
                            && (other.coord - target.coord).abs() <= COINCIDENT
                    });
                    if !known {
                        spacing.push(target);
                    }
                }
                self.coincident(
                    axis,
                    &shift(&lines(axis), along(delta, axis)),
                    &spacing,
                    moved,
                    Kinds::ALL,
                    &mut matches,
                );
            }
        }
        Snap { delta, matches }
    }

    /// Moves the sides of `bounds` that a resize drags (FR-36): page-space
    /// lines, no center and no equal spacing.
    #[must_use]
    pub fn snap_sides(&self, bounds: Rect, sides: Sides) -> Snap {
        let lines = |axis: Axis| {
            let (start, end, low, high) = match axis {
                Axis::X => (sides.left, sides.right, bounds.x0, bounds.x1),
                Axis::Y => (sides.top, sides.bottom, bounds.y0, bounds.y1),
            };
            let mut lines = Vec::new();
            if start {
                lines.push((low, Role::Start));
            }
            if end {
                lines.push((high, Role::End));
            }
            lines
        };
        let mut delta = Vec2::ZERO;
        let mut picked = [false, false];
        for (index, axis) in [Axis::X, Axis::Y].into_iter().enumerate() {
            let lines = lines(axis);
            if lines.is_empty() {
                continue;
            }
            if let Some(correction) = self.pick(axis, &lines, &[], Kinds::ALL, bounds) {
                set(&mut delta, axis, correction.delta);
                picked[index] = correction.objects;
            }
        }
        let mut moved = bounds;
        if sides.left {
            moved.x0 += delta.x;
        }
        if sides.right {
            moved.x1 += delta.x;
        }
        if sides.top {
            moved.y0 += delta.y;
        }
        if sides.bottom {
            moved.y1 += delta.y;
        }
        let moved = moved.abs();
        let mut matches = Vec::new();
        for (index, axis) in [Axis::X, Axis::Y].into_iter().enumerate() {
            if picked[index] {
                let lines = shift(&lines(axis), along(delta, axis));
                self.coincident(axis, &lines, &[], moved, Kinds::ALL, &mut matches);
            }
        }
        Snap { delta, matches }
    }

    /// Moves `point` on `axes` to targets of `kinds` (FR-28, FR-37): one snap
    /// line per axis, which counts as an edge.
    #[must_use]
    pub fn snap_point(&self, point: Point, axes: Axes, kinds: Kinds) -> Snap {
        let bounds = Rect::from_points(point, point);
        let mut delta = Vec2::ZERO;
        let mut picked = [false, false];
        for (index, axis) in [Axis::X, Axis::Y].into_iter().enumerate() {
            if !axis_on(axes, axis) {
                continue;
            }
            let line = [(coordinate(point, axis), Role::Start)];
            if let Some(correction) = self.pick(axis, &line, &[], kinds, bounds) {
                set(&mut delta, axis, correction.delta);
                picked[index] = correction.objects;
            }
        }
        let moved = bounds + delta;
        let mut matches = Vec::new();
        for (index, axis) in [Axis::X, Axis::Y].into_iter().enumerate() {
            if picked[index] {
                let line = [(coordinate(point, axis) + along(delta, axis), Role::Start)];
                self.coincident(axis, &line, &[], moved, kinds, &mut matches);
            }
        }
        Snap { delta, matches }
    }

    /// The nearest pair of a snap line and a target on `axis` (FR-33): the
    /// targets of (a) – (c) first, the grid's only when none is in reach.
    fn pick(
        &self,
        axis: Axis,
        lines: &[(f64, Role)],
        spacing: &[SpacingTarget],
        kinds: Kinds,
        bounds: Rect,
    ) -> Option<Correction> {
        let threshold = self.threshold;
        let mut best: Option<Pair> = None;
        let consider = |best: &mut Option<Pair>, pair: Pair| {
            if pair.distance <= threshold && best.is_none_or(|current| pair.before(&current)) {
                *best = Some(pair);
            }
        };
        for &(line, role) in lines {
            for target in self.near(axis, line) {
                let allowed = match target.kind {
                    TargetKind::Guide => kinds.guides,
                    _ => kinds.objects,
                };
                if allowed {
                    consider(&mut best, Pair::new(line, role, target.coord, target.kind));
                }
            }
            for target in spacing.iter().filter(|target| target.role == role) {
                consider(
                    &mut best,
                    Pair::new(line, role, target.coord, TargetKind::Spacing),
                );
            }
        }
        if let Some(pair) = best {
            return Some(Correction {
                delta: pair.target - pair.line,
                objects: true,
            });
        }
        if !kinds.grid {
            return None;
        }
        let reach = bounds.inflate(self.threshold, self.threshold);
        for frame in self.grids.iter().filter(|frame| meets(frame.bounds, reach)) {
            let (low, high) = range(frame.bounds, axis);
            let steps = [
                (frame.layout, TargetKind::Grid),
                (frame.pixel, TargetKind::PixelGrid),
            ];
            for (step, kind) in steps {
                let Some(step) = step.map(|(x, y)| if axis == Axis::X { x } else { y }) else {
                    continue;
                };
                let last = ((high - low) / step + 1e-9).floor();
                for &(line, role) in lines.iter().filter(|(_, role)| *role != Role::Center) {
                    let k = ((line - low) / step).round().clamp(0.0, last);
                    consider(&mut best, Pair::new(line, role, low + k * step, kind));
                }
            }
        }
        best.map(|pair| Correction {
            delta: pair.target - pair.line,
            objects: false,
        })
    }

    /// Every target of (a) – (c) that a corrected snap line lies on (FR-39).
    fn coincident(
        &self,
        axis: Axis,
        lines: &[(f64, Role)],
        spacing: &[SpacingTarget],
        moved: Rect,
        kinds: Kinds,
        out: &mut Vec<Match>,
    ) {
        let across = range(moved, other(axis));
        let mut coords: Vec<Coincident> = Vec::new();
        for &(line, role) in lines {
            for target in self.near(axis, line) {
                if (target.coord - line).abs() > COINCIDENT {
                    continue;
                }
                let allowed = match target.kind {
                    TargetKind::Guide => kinds.guides,
                    _ => kinds.objects,
                };
                if !allowed {
                    continue;
                }
                let existing = coords.iter_mut().find(|(coord, kind, _)| {
                    (*coord - target.coord).abs() <= COINCIDENT
                        && (*kind == TargetKind::Guide) == (target.kind == TargetKind::Guide)
                });
                match (existing, target.span) {
                    (Some((_, kind, span)), Some((low, high))) => {
                        *kind = (*kind).min(target.kind);
                        if let Some(span) = span {
                            *span = (span.0.min(low), span.1.max(high));
                        }
                    }
                    (Some(_), None) => {}
                    (None, span) => coords.push((
                        target.coord,
                        target.kind,
                        span.map(|(low, high)| (low.min(across.0), high.max(across.1))),
                    )),
                }
            }
            for target in spacing.iter().filter(|target| target.role == role) {
                if (target.coord - line).abs() <= COINCIDENT {
                    out.push(Match {
                        axis,
                        kind: TargetKind::Spacing,
                        coord: target.coord,
                        span: None,
                        gaps: target.gaps.to_vec(),
                    });
                }
            }
        }
        out.extend(coords.into_iter().map(|(coord, kind, span)| Match {
            axis,
            kind,
            coord,
            span,
            gaps: Vec::new(),
        }));
    }

    /// The equal-spacing targets of `moved` on `axis` (FR-35).
    fn spacing_targets(&self, moved: Rect, axis: Axis) -> Vec<SpacingTarget> {
        if !self.spacing {
            return Vec::new();
        }
        let (left, right) = range(moved, axis);
        let width = right - left;
        let across = range(moved, other(axis));
        let row: Vec<(f64, f64, (f64, f64))> = self
            .row
            .iter()
            .filter_map(|&bounds| {
                let cross = range(bounds, other(axis));
                (cross.1.min(across.1) - cross.0.max(across.0) > 0.0).then(|| {
                    let (start, end) = range(bounds, axis);
                    (start, end, cross)
                })
            })
            .collect();
        let t = self.threshold;
        let before = |limit: f64| {
            row.iter()
                .copied()
                .filter(|&(_, end, _)| end <= limit)
                .max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.total_cmp(&a.0)))
        };
        let after = |limit: f64| {
            row.iter()
                .copied()
                .filter(|&(start, _, _)| start >= limit)
                .min_by(|a, b| a.0.total_cmp(&b.0).then(b.1.total_cmp(&a.1)))
        };
        // Where a marker goes: the middle of the overlap of two extents.
        let middle = |a: (f64, f64), b: (f64, f64)| (a.0.max(b.0) + a.1.min(b.1)) / 2.0;
        let a = before(left + t);
        let b = after(right - t);
        let mut out = Vec::new();
        if let (Some(a), Some(b)) = (a, b)
            && b.0 - a.1 >= width
        {
            let coord = (a.1 + b.0 - width) / 2.0;
            out.push(SpacingTarget {
                coord,
                role: Role::Start,
                gaps: [
                    Gap {
                        from: a.1,
                        to: coord,
                        at: middle(a.2, across),
                    },
                    Gap {
                        from: coord + width,
                        to: b.0,
                        at: middle(across, b.2),
                    },
                ],
            });
        }
        if let Some(a) = a
            && let Some(a2) = before(a.0)
            && a.0 - a2.1 > 0.0
        {
            let coord = a.1 + (a.0 - a2.1);
            out.push(SpacingTarget {
                coord,
                role: Role::Start,
                gaps: [
                    Gap {
                        from: a2.1,
                        to: a.0,
                        at: middle(a2.2, a.2),
                    },
                    Gap {
                        from: a.1,
                        to: coord,
                        at: middle(a.2, across),
                    },
                ],
            });
        }
        if let Some(b) = b
            && let Some(b2) = after(b.1)
            && b2.0 - b.1 > 0.0
        {
            let coord = b.0 - (b2.0 - b.1);
            out.push(SpacingTarget {
                coord,
                role: Role::End,
                gaps: [
                    Gap {
                        from: coord,
                        to: b.0,
                        at: middle(across, b.2),
                    },
                    Gap {
                        from: b.1,
                        to: b2.0,
                        at: middle(b.2, b2.2),
                    },
                ],
            });
        }
        out
    }
}

/// An equal-spacing target for one snap line (FR-35).
#[derive(Clone, Copy, Debug, PartialEq)]
struct SpacingTarget {
    coord: f64,
    role: Role,
    gaps: [Gap; 2],
}

/// A snap line and a target, ordered as FR-33 decides.
#[derive(Clone, Copy, Debug)]
struct Pair {
    distance: f64,
    kind: TargetKind,
    role: Role,
    target: f64,
    line: f64,
}

impl Pair {
    fn new(line: f64, role: Role, target: f64, kind: TargetKind) -> Self {
        Self {
            distance: (target - line).abs(),
            kind,
            role,
            target,
            line,
        }
    }

    fn before(&self, other: &Self) -> bool {
        self.distance
            .total_cmp(&other.distance)
            .then(self.kind.cmp(&other.kind))
            .then(self.role.cmp(&other.role))
            .then(self.target.total_cmp(&other.target))
            == Ordering::Less
    }
}

/// An axis's correction, and whether it came from targets of (a) – (c).
struct Correction {
    delta: f64,
    objects: bool,
}

fn axis_on(axes: Axes, axis: Axis) -> bool {
    match axis {
        Axis::X => axes.x,
        Axis::Y => axes.y,
    }
}

fn set(delta: &mut Vec2, axis: Axis, value: f64) {
    match axis {
        Axis::X => delta.x = value,
        Axis::Y => delta.y = value,
    }
}

fn coordinate(point: Point, axis: Axis) -> f64 {
    match axis {
        Axis::X => point.x,
        Axis::Y => point.y,
    }
}

fn shift(lines: &[(f64, Role)], by: f64) -> Vec<(f64, Role)> {
    lines
        .iter()
        .map(|&(line, role)| (line + by, role))
        .collect()
}

/// The smart guides of `snap` (FR-39), in canvas CSS px: at most
/// [`MAX_OVERLAY_ITEMS`] lines.
pub fn overlay(snap: &Snap, viewport: &Viewport, out: &mut OverlayList) {
    let mut items = Vec::new();
    let line = |from: Point, to: Point| OverlayItem::Line {
        from,
        to,
        color: smart_guide(),
    };
    // A page point on screen, from its coordinate along `axis` and across it.
    let screen = |axis: Axis, along: f64, across: f64| {
        let page = match axis {
            Axis::X => Point::new(along, across),
            Axis::Y => Point::new(across, along),
        };
        viewport.page_to_screen(page)
    };
    for m in &snap.matches {
        match m.kind {
            TargetKind::Guide => {
                let size = viewport.canvas_size;
                let at = viewport.page_to_screen(Point::new(m.coord, m.coord));
                items.push(match m.axis {
                    Axis::X => line(Point::new(at.x, 0.0), Point::new(at.x, size.height)),
                    Axis::Y => line(Point::new(0.0, at.y), Point::new(size.width, at.y)),
                });
            }
            TargetKind::Artboard | TargetKind::Node => {
                if let Some((low, high)) = m.span {
                    items.push(line(
                        screen(m.axis, m.coord, low),
                        screen(m.axis, m.coord, high),
                    ));
                }
            }
            TargetKind::Spacing => {
                for gap in &m.gaps {
                    let from = screen(m.axis, gap.from, gap.at);
                    let to = screen(m.axis, gap.to, gap.at);
                    items.push(line(from, to));
                    let half = TICK / 2.0;
                    for end in [from, to] {
                        items.push(match m.axis {
                            Axis::X => line(
                                Point::new(end.x, end.y - half),
                                Point::new(end.x, end.y + half),
                            ),
                            Axis::Y => line(
                                Point::new(end.x - half, end.y),
                                Point::new(end.x + half, end.y),
                            ),
                        });
                    }
                }
            }
            TargetKind::Grid | TargetKind::PixelGrid => {}
        }
    }
    items.truncate(MAX_OVERLAY_ITEMS);
    for item in items {
        out.push(item);
    }
}

#[cfg(test)]
#[allow(
    clippy::float_cmp,
    reason = "the tests compare exact snapped coordinates"
)]
mod tests;
