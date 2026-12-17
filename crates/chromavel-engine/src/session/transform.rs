//! Transform math of the select tool (SPEC-EDT-002 M3.4, section 5): the
//! selection box of FR-22 and the single function that turns a page-space
//! gesture into property changes, [`Plan::ops`]. Pointer gestures, keyboard
//! nudges and numeric commands all go through it, so they cannot diverge.
//!
//! A gesture is a page-space affine `G`. A [`Plan`] is a snapshot of the
//! transformable nodes taken when the gesture begins, so that every preview is
//! computed from the state at begin. For a rigid `G` (moves, rotations, flips)
//! each node's transform becomes `P⁻¹ · G · P · M`, `P` being its parent's
//! local-to-page transform and `M` its own. For a scaling `G`, box-like nodes
//! take the scale into their `size` (FR-23); groups pass it on to their
//! members; text changes its wrap width or font size (FR-24). A member that
//! the scaling would shear becomes the closest rectangle to its sheared image,
//! by least squares over its corners (open question 1). All math is `f64`
//! in page space (TR-2).

use chromavel_core::{
    Affine, ArtboardPatch, CommonPatch, Document, ImagePatch, KindPatch, NodeId, NodeKind, Op,
    ParentRef, Point, PropPatch, Rect, ShapeGeometry, ShapePatch, Size, TextBoxMode, TextExtents,
    TextPatch, TextStyle, Vec2,
};

use super::selection;

/// Relative tolerance of the shape tests: rigid, proportional, shear-free.
const EPSILON: f64 = 1e-9;
/// Two rotations are the same within this many radians (FR-22).
const SAME_ROTATION: f64 = 1e-9;
/// The smallest and largest font size of a text node (SPEC-ENG-001 I-6).
const FONT_SIZE: (f64, f64) = (1.0, 2000.0);

/// A resize handle of the selection box (FR-21), named by its place on the
/// box in the box's own axes: `N` is the middle of the edge at `y = 0`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Handle {
    /// Middle of the top edge.
    N,
    /// Top right corner.
    NE,
    /// Middle of the right edge.
    E,
    /// Bottom right corner.
    SE,
    /// Middle of the bottom edge.
    S,
    /// Bottom left corner.
    SW,
    /// Middle of the left edge.
    W,
    /// Top left corner.
    NW,
}

impl Handle {
    /// Every handle, clockwise from the top.
    pub const ALL: [Self; 8] = [
        Self::N,
        Self::NE,
        Self::E,
        Self::SE,
        Self::S,
        Self::SW,
        Self::W,
        Self::NW,
    ];

    /// Where the handle sits as a fraction of the box: `(0, 0)` is the top
    /// left corner, `(1, 1)` the bottom right one.
    #[must_use]
    pub fn unit(self) -> Point {
        let (x, y) = match self {
            Self::N => (0.5, 0.0),
            Self::NE => (1.0, 0.0),
            Self::E => (1.0, 0.5),
            Self::SE => (1.0, 1.0),
            Self::S => (0.5, 1.0),
            Self::SW => (0.0, 1.0),
            Self::W => (0.0, 0.5),
            Self::NW => (0.0, 0.0),
        };
        Point::new(x, y)
    }

    /// The handle across the box: the fixed anchor of a resize.
    #[must_use]
    pub fn opposite(self) -> Self {
        match self {
            Self::N => Self::S,
            Self::NE => Self::SW,
            Self::E => Self::W,
            Self::SE => Self::NW,
            Self::S => Self::N,
            Self::SW => Self::NE,
            Self::W => Self::E,
            Self::NW => Self::SE,
        }
    }

    /// A corner handle, which resizes both axes.
    #[must_use]
    pub fn is_corner(self) -> bool {
        matches!(self, Self::NE | Self::SE | Self::SW | Self::NW)
    }

    /// Whether the handle changes the box's horizontal and vertical extent.
    #[must_use]
    pub fn axes(self) -> (bool, bool) {
        match self {
            Self::N | Self::S => (false, true),
            Self::E | Self::W => (true, false),
            Self::NE | Self::SE | Self::SW | Self::NW => (true, true),
        }
    }
}

/// A box in page space (FR-22): the rectangle `(0, 0) – size` of its own
/// space mapped to the page by `frame`, whose linear part has unit columns (a
/// rotation, possibly with a reflection). `size` is never negative.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OrientedBox {
    /// Box space to page space.
    pub frame: Affine,
    /// Width and height in page units.
    pub size: Size,
}

impl OrientedBox {
    /// The page angle of the box's horizontal axis, radians.
    #[must_use]
    pub fn rotation(&self) -> f64 {
        let [a, b, ..] = self.frame.as_coeffs();
        b.atan2(a)
    }

    /// The page point at a fraction of the box (see [`Handle::unit`]).
    #[must_use]
    pub fn at(&self, unit: Point) -> Point {
        self.frame * Point::new(unit.x * self.size.width, unit.y * self.size.height)
    }

    /// The center, in page space.
    #[must_use]
    pub fn center(&self) -> Point {
        self.at(Point::new(0.5, 0.5))
    }

    /// The corners in page space, clockwise from the box's top left.
    #[must_use]
    pub fn corners(&self) -> [Point; 4] {
        [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)].map(|(x, y)| self.at(Point::new(x, y)))
    }

    /// A page point in box space; `None` if the frame is degenerate.
    #[must_use]
    pub fn to_box(&self, point: Point) -> Option<Point> {
        invertible(self.frame).then(|| self.frame.inverse() * point)
    }
}

/// Whether `affine` has finite coefficients and an inverse.
fn invertible(affine: Affine) -> bool {
    affine.as_coeffs().iter().all(|v| v.is_finite()) && affine.determinant().abs() > f64::EPSILON
}

/// The columns of an affine's linear part.
fn columns(affine: Affine) -> (Vec2, Vec2) {
    let [a, b, c, d, ..] = affine.as_coeffs();
    (Vec2::new(a, b), Vec2::new(c, d))
}

/// An affine from its linear columns and translation.
fn from_columns(x: Vec2, y: Vec2, translation: Vec2) -> Affine {
    Affine::new([x.x, x.y, y.x, y.y, translation.x, translation.y])
}

/// The transformable nodes of the selection (FR-33): visible and unlocked,
/// with visible and unlocked ancestors, that still exist.
#[must_use]
pub fn transformable(doc: &Document, selection: &[NodeId]) -> Vec<NodeId> {
    selection
        .iter()
        .copied()
        .filter(|&id| selection::selectable(doc, id))
        .collect()
}

/// The box of one node (FR-22): its geometry bounds in its own space, mapped
/// through its local-to-page transform, aligned with that transform.
#[must_use]
pub fn node_box(doc: &Document, id: NodeId, text: &dyn TextExtents) -> Option<OrientedBox> {
    let bounds = doc.geometry_bounds(id, text)?;
    let full = doc.local_to_page(id)? * Affine::translate(bounds.origin().to_vec2());
    let (x, y) = columns(full);
    let (lx, ly) = (x.hypot(), y.hypot());
    if !(lx > 0.0 && ly > 0.0 && lx.is_finite() && ly.is_finite()) {
        return None;
    }
    Some(OrientedBox {
        frame: from_columns(x / lx, y / ly, full.translation()),
        size: Size::new(bounds.width() * lx, bounds.height() * ly),
    })
}

/// The selection box of FR-22: for one node its own box; for several, the
/// box aligned with their common rotation when they share one, else the
/// axis-aligned box around them. `None` when nothing has bounds.
#[must_use]
pub fn selection_box(
    doc: &Document,
    ids: &[NodeId],
    text: &dyn TextExtents,
) -> Option<OrientedBox> {
    let boxes: Vec<OrientedBox> = ids
        .iter()
        .filter_map(|&id| node_box(doc, id, text))
        .collect();
    if let [single] = boxes.as_slice() {
        return Some(*single);
    }
    let first = boxes.first()?.rotation();
    let shared = boxes.iter().all(|b| {
        let delta = (b.rotation() - first).rem_euclid(std::f64::consts::TAU);
        delta < SAME_ROTATION || std::f64::consts::TAU - delta < SAME_ROTATION
    });
    let rotation = if shared { first } else { 0.0 };
    let from_page = Affine::rotate(-rotation);
    let bounds = boxes
        .iter()
        .flat_map(OrientedBox::corners)
        .map(|corner| from_page * corner)
        .fold(None::<Rect>, |acc, p| {
            Some(acc.map_or(Rect::from_points(p, p), |rect| rect.union_pt(p)))
        })?;
    Some(OrientedBox {
        frame: Affine::rotate(rotation) * Affine::translate(bounds.origin().to_vec2()),
        size: bounds.size(),
    })
}

/// The gesture that scales `bounds` by `(sx, sy)` along its own axes about
/// the box-space point `anchor` (FR-21).
#[must_use]
pub fn scale_about(bounds: &OrientedBox, anchor: Point, sx: f64, sy: f64) -> Affine {
    if !invertible(bounds.frame) {
        return Affine::IDENTITY;
    }
    bounds.frame
        * Affine::translate(anchor.to_vec2())
        * Affine::scale_non_uniform(sx, sy)
        * Affine::translate(-anchor.to_vec2())
        * bounds.frame.inverse()
}

/// The snapping hook of the gesture pipeline (section 5): adjusts a proposed
/// gesture before it applies. The identity until snapping (M3.13).
#[must_use]
pub fn snap(proposed: Affine) -> Affine {
    proposed
}

/// Whether the linear part of `affine` is a rotation, possibly with a
/// reflection: it moves nodes without changing their size.
#[must_use]
pub fn is_rigid(affine: Affine) -> bool {
    let (x, y) = columns(affine);
    (x.hypot() - 1.0).abs() < EPSILON
        && (y.hypot() - 1.0).abs() < EPSILON
        && x.dot(y).abs() < EPSILON
}

/// What a planned node is, as far as transforms care.
#[derive(Clone, Debug, PartialEq)]
enum Body {
    /// A shape, image or artboard: scaling changes its `size`.
    Sized {
        size: Size,
        kind: SizedKind,
        /// An artboard's children with their transforms: they keep their
        /// place on the page when the artboard is resized.
        children: Vec<(NodeId, Affine)>,
    },
    /// A text node: scaling changes its wrap width or font size (FR-24).
    Text {
        style: TextStyle,
        /// The laid-out size; `None` before layout.
        laid_out: Option<Size>,
        /// The fixed width, if the box has one.
        fixed: Option<f64>,
    },
    /// A group or unknown kind: scaling passes to its members.
    Container { members: Vec<Entry> },
}

/// The kinds whose size a scaling changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SizedKind {
    Shape,
    Image,
    Artboard,
}

/// One node of a plan, as it was when the gesture began.
#[derive(Clone, Debug, PartialEq)]
struct Entry {
    id: NodeId,
    /// The parent's local-to-page transform.
    parent: Affine,
    /// The node's own transform.
    transform: Affine,
    body: Body,
}

/// The transformable nodes of a gesture, captured when it begins; every
/// preview of the gesture is computed from it (SPEC-EDT-002 section 5).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    entries: Vec<Entry>,
}

impl Plan {
    /// The plan for `ids`; nodes that do not exist or are not on a page are
    /// left out.
    #[must_use]
    pub fn new(doc: &Document, ids: &[NodeId], text: &dyn TextExtents) -> Self {
        let mut budget = doc.node_count();
        Self {
            entries: ids
                .iter()
                .filter_map(|&id| entry(doc, id, text, &mut budget))
                .collect(),
        }
    }

    /// Whether the plan holds no node.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The same plan for copies of the planned nodes, given as `(original,
    /// copy)` pairs: the copies of an `Alt`-drag (FR-20). A copy's members
    /// keep the originals' IDs, so only plans for rigid gestures may be renamed.
    #[must_use]
    pub fn renamed(&self, copies: &[(NodeId, NodeId)]) -> Self {
        Self {
            entries: self
                .entries
                .iter()
                .filter_map(|entry| {
                    let (_, copy) = copies.iter().find(|(original, _)| *original == entry.id)?;
                    Some(Entry {
                        id: *copy,
                        ..entry.clone()
                    })
                })
                .collect(),
        }
    }

    /// The `SetProps` ops that apply the page-space gesture `gesture` to every
    /// planned node: `apply_gesture` of section 5. None for a degenerate
    /// gesture.
    #[must_use]
    pub fn ops(&self, gesture: Affine) -> Vec<Op> {
        let mut ops = Vec::new();
        if !invertible(gesture) {
            return ops;
        }
        let rigid = is_rigid(gesture);
        for entry in &self.entries {
            apply(entry, gesture, rigid, &mut ops);
        }
        ops
    }
}

/// The plan entry of `id`; `budget` bounds the nodes visited, so that a
/// corrupt tree cannot recurse forever (TR-6).
fn entry(doc: &Document, id: NodeId, text: &dyn TextExtents, budget: &mut usize) -> Option<Entry> {
    *budget = budget.checked_sub(1)?;
    let node = doc.node(id)?;
    let parent = match node.parent() {
        ParentRef::Page(_) => {
            doc.page_of(id)?;
            Affine::IDENTITY
        }
        ParentRef::Node(parent) => doc.local_to_page(parent)?,
    };
    let sized = |size: Size, kind: SizedKind| Body::Sized {
        size,
        kind,
        children: Vec::new(),
    };
    let body = match node.kind() {
        NodeKind::Shape(shape) => sized(shape.size(), SizedKind::Shape),
        NodeKind::Image(image) => sized(image.size(), SizedKind::Image),
        NodeKind::Artboard(artboard) => Body::Sized {
            size: artboard.size(),
            kind: SizedKind::Artboard,
            children: artboard
                .children()
                .iter()
                .filter_map(|&child| Some((child, doc.node(child)?.transform())))
                .collect(),
        },
        NodeKind::Text(data) => Body::Text {
            style: data.style().clone(),
            laid_out: text.text_size(id),
            fixed: match data.box_mode() {
                TextBoxMode::FixedWidth { width } => Some(width),
                TextBoxMode::AutoWidth => None,
            },
        },
        NodeKind::Group(_) | NodeKind::Unknown(_) => Body::Container {
            members: node
                .children()
                .iter()
                .filter_map(|&child| entry(doc, child, text, budget))
                .collect(),
        },
    };
    Some(Entry {
        id,
        parent,
        transform: node.transform(),
        body,
    })
}

/// A `SetProps` op with `transform` and an optional kind patch.
fn set(id: NodeId, transform: Affine, kind: Option<KindPatch>) -> Op {
    Op::SetProps {
        id,
        patch: PropPatch {
            common: CommonPatch {
                transform: Some(transform),
                ..CommonPatch::default()
            },
            kind,
            extensions: Vec::new(),
        },
    }
}

/// A scaling fitted to a node without distortion.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Fit {
    /// The node's new transform, for its scaled size.
    pub(crate) transform: Affine,
    /// Scale along the node's horizontal and vertical axes; positive.
    pub(crate) factors: (f64, f64),
}

/// FR-23: fits `moved` (the node's transform `original` with the gesture
/// applied) to an undistorted transform with the original's column lengths
/// and a scaled size. `size` is the extent of the node's own space at
/// `(0, 0) – size`; the fitted node's center stays where `moved` puts it.
/// When `moved` is shear-free this is exact; otherwise the node becomes the
/// rectangle closest to its sheared image by least squares over the corners
/// (open question 1).
pub(crate) fn fit(original: Affine, moved: Affine, size: Size) -> Option<Fit> {
    let (ox, oy) = columns(original);
    let (lx, ly) = (ox.hypot(), oy.hypot());
    if !(lx > 0.0 && ly > 0.0) {
        return None;
    }
    let (x, y) = columns(moved);
    // The gesture's effect on unit columns: N = A' · diag(1/lx, 1/ly).
    let (nx, ny) = (x / lx, y / ly);
    let sheared = nx.dot(ny).abs() > EPSILON * nx.hypot() * ny.hypot();
    let (ux, uy, (fx, fy)) = if sheared {
        // The rectangle closest to the sheared box, by least squares over
        // its edges B = N · diag(w, h) (and so over its corners, the center
        // being fixed): for axes rx, ry and sizes D, minimize |B − R · D|.
        // For the best D, that maximizes (rx · bx)² + (ry · by)² = uᵀ M u,
        // with u = rx, M = p pᵀ + q qᵀ, p = bx and q = bx turned back a
        // quarter turn: u is M's principal eigenvector.
        let (bx, by) = if size.width > 0.0 && size.height > 0.0 {
            (nx * size.width, ny * size.height)
        } else {
            (nx, ny)
        };
        let (p, q) = (bx, Vec2::new(by.y, -by.x));
        let (m11, m12, m22) = (
            p.x * p.x + q.x * q.x,
            p.x * p.y + q.x * q.y,
            p.y * p.y + q.y * q.y,
        );
        let (sin, cos) = (0.5 * (2.0 * m12).atan2(m11 - m22)).sin_cos();
        let mut rx = Vec2::new(cos, sin);
        if rx.dot(bx) < 0.0 {
            rx = -rx;
        }
        // A rotation (ry · by = q · rx) unless the reflection fits better.
        let ry = if q.dot(rx) >= 0.0 {
            Vec2::new(-rx.y, rx.x)
        } else {
            Vec2::new(rx.y, -rx.x)
        };
        (rx, ry, (rx.dot(nx), ry.dot(ny)))
    } else {
        let (fx, fy) = (nx.hypot(), ny.hypot());
        (nx / fx, ny / fy, (fx, fy))
    };
    if !(fx > 0.0 && fy > 0.0 && fx.is_finite() && fy.is_finite()) {
        return None;
    }
    let (linear_x, linear_y) = (ux * lx, uy * ly);
    let center = Point::new(size.width / 2.0, size.height / 2.0);
    let target = moved * center;
    let placed = linear_x * (center.x * fx) + linear_y * (center.y * fy);
    Some(Fit {
        transform: from_columns(linear_x, linear_y, target.to_vec2() - placed),
        factors: (fx, fy),
    })
}

/// Applies `gesture` to `entry`, appending its ops.
fn apply(entry: &Entry, gesture: Affine, rigid: bool, ops: &mut Vec<Op>) {
    if !invertible(entry.parent) {
        return;
    }
    let moved = entry.parent.inverse() * gesture * entry.parent * entry.transform;
    if rigid {
        ops.push(set(entry.id, moved, None));
        return;
    }
    match &entry.body {
        Body::Container { members } => {
            for member in members {
                apply(member, gesture, rigid, ops);
            }
        }
        Body::Sized {
            size,
            kind,
            children,
        } => {
            let Some(Fit {
                transform,
                factors: (fx, fy),
            }) = fit(entry.transform, moved, *size)
            else {
                return;
            };
            let size = Some(Size::new(size.width * fx, size.height * fy));
            let patch = match kind {
                SizedKind::Shape => KindPatch::Shape(ShapePatch {
                    size,
                    ..ShapePatch::default()
                }),
                SizedKind::Image => KindPatch::Image(ImagePatch {
                    size,
                    ..ImagePatch::default()
                }),
                SizedKind::Artboard => KindPatch::Artboard(ArtboardPatch {
                    size,
                    ..ArtboardPatch::default()
                }),
            };
            ops.push(set(entry.id, transform, Some(patch)));
            // An artboard's children keep their page transform:
            // M_c' = M'⁻¹ · M · M_c.
            if !children.is_empty() && invertible(transform) {
                let keep = transform.inverse() * entry.transform;
                for (child, child_transform) in children {
                    ops.push(set(*child, keep * *child_transform, None));
                }
            }
        }
        Body::Text {
            style,
            laid_out,
            fixed,
        } => {
            let size = laid_out.unwrap_or(Size::ZERO);
            let Some(Fit {
                transform,
                factors: (fx, fy),
            }) = fit(entry.transform, moved, size)
            else {
                return;
            };
            let width = fixed.or(laid_out.map(|size| size.width));
            let scaled_width = width
                .map(|width| width * fx)
                .filter(|width| *width > 0.0 && width.is_finite())
                .map(|width| TextBoxMode::FixedWidth { width });
            let proportional = (fx - fy).abs() <= EPSILON * fx.max(fy);
            let patch = if proportional {
                // Corner handles: the font size scales, and a fixed width with it.
                TextPatch {
                    style: Some(
                        style
                            .clone()
                            .with_size((style.size() * fx).clamp(FONT_SIZE.0, FONT_SIZE.1)),
                    ),
                    box_mode: fixed.and(scaled_width),
                    ..TextPatch::default()
                }
            } else {
                // Side handles: the wrap width; an auto width becomes fixed.
                TextPatch {
                    box_mode: scaled_width,
                    ..TextPatch::default()
                }
            };
            ops.push(set(entry.id, transform, Some(KindPatch::Text(patch))));
        }
    }
}

/// Whether the selection is a single line, whose height may reach 0 (FR-27).
#[must_use]
pub fn is_single_line(doc: &Document, ids: &[NodeId]) -> bool {
    matches!(ids, [id] if doc.node(*id).is_some_and(|node| matches!(
        node.kind(),
        NodeKind::Shape(shape) if shape.geometry() == ShapeGeometry::Line
    )))
}

/// Whether the selection resizes proportionally by default (FR-25): every
/// node is an image.
#[must_use]
pub fn proportional_by_default(doc: &Document, ids: &[NodeId]) -> bool {
    !ids.is_empty()
        && ids.iter().all(|&id| {
            doc.node(id)
                .is_some_and(|node| matches!(node.kind(), NodeKind::Image(_)))
        })
}

#[cfg(test)]
mod tests;
