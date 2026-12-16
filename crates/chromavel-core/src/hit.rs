//! Hit testing (SPEC-ENG-005): which nodes of a page lie under a point.
//!
//! Queries are geometry over the document model, independent of the renderer.
//! Each node is tested in its own local space through the inverse of its
//! local-to-page transform (FR-11), against the same outlines the renderer
//! rasterizes (TR-3).

use kurbo::{ParamCurve, ParamCurveNearest, Shape};

use crate::bounds::TextExtents;
use crate::document::Document;
use crate::geometry::{Affine, Point, Rect, Size};
use crate::id::{NodeId, PageId};
use crate::node::{Node, NodeKind, ShapeData, ShapeGeometry};

/// Accuracy of the nearest-point search on curved segments, in local units.
const NEAREST_ACCURACY: f64 = 1e-6;

/// Which node a hit reports (FR-10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitScope {
    /// The outermost node below the page; inside an artboard, the artboard's
    /// direct child.
    Top,
    /// The direct child of this container that holds the hit; hits outside the
    /// container report as [`HitScope::Top`].
    Within(NodeId),
    /// The node whose geometry was hit.
    Deep,
}

/// Parameters of a point query.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HitOptions {
    /// Distance in document units within which geometry counts as hit; see
    /// [`tolerance_from_screen`]. Negative or non-finite values count as 0.
    pub tolerance: f64,
    /// Which node each hit reports.
    pub scope: HitScope,
}

impl HitOptions {
    /// Options with this tolerance and scope.
    #[must_use]
    pub fn new(tolerance: f64, scope: HitScope) -> Self {
        Self { tolerance, scope }
    }
}

/// A screen-pixel tolerance in document units at `zoom` screen pixels per
/// document unit (FR-2): 0 for invalid input.
#[must_use]
pub fn tolerance_from_screen(pixels: f64, zoom: f64) -> f64 {
    let tolerance = pixels / zoom;
    if pixels.is_finite() && zoom.is_finite() && zoom > 0.0 && tolerance.is_finite() {
        tolerance.max(0.0)
    } else {
        0.0
    }
}

/// `true` if `rect` contains `point`, edges included.
pub(crate) fn contains_inclusive(rect: Rect, point: Point) -> bool {
    point.x >= rect.x0 && point.x <= rect.x1 && point.y >= rect.y0 && point.y <= rect.y1
}

/// State of one point query.
struct PointQuery<'a> {
    doc: &'a Document,
    text: &'a dyn TextExtents,
    point: Point,
    tolerance: f64,
    scope: HitScope,
    /// Nodes still allowed to be visited, so that a child-list cycle ends.
    budget: usize,
    /// The path from the page's direct child down to the current node.
    path: Vec<NodeId>,
    hits: Vec<NodeId>,
}

impl PointQuery<'_> {
    /// Visits `node` and its subtree, front to back, under `parent_to_page`.
    fn visit(&mut self, node: &Node, parent_to_page: Affine) {
        let Some(budget) = self.budget.checked_sub(1) else {
            return;
        };
        self.budget = budget;
        // FR-8: hidden and locked nodes, with their subtrees, are transparent.
        if !node.visible() || node.locked() {
            return;
        }
        let to_page = parent_to_page * node.transform();
        let local = Local::new(to_page, self.point, self.tolerance);
        self.path.push(node.id());
        let enter_children = match node.kind() {
            // FR-9: a clipping artboard's content is only hit inside it.
            NodeKind::Artboard(artboard) if artboard.clip_content() => local
                .as_ref()
                .is_some_and(|local| contains_inclusive(artboard.size().to_rect(), local.point)),
            _ => true,
        };
        if enter_children {
            for &child in node.children().iter().rev() {
                if let Some(child) = self.doc.node(child) {
                    self.visit(child, to_page);
                }
            }
        }
        // A node's own geometry lies behind its children (FR-6).
        if local.is_some_and(|local| self.own_geometry_hit(node, &local)) {
            self.report();
        }
        self.path.pop();
    }

    fn own_geometry_hit(&self, node: &Node, local: &Local) -> bool {
        let boxed = |size: Size| {
            contains_inclusive(
                size.to_rect().inflate(local.tolerance, local.tolerance),
                local.point,
            )
        };
        match node.kind() {
            NodeKind::Shape(shape) => shape_hit(shape, local),
            NodeKind::Image(image) => boxed(image.size()),
            NodeKind::Text(_) => self.text.text_size(node.id()).is_some_and(boxed),
            NodeKind::Artboard(artboard) => boxed(artboard.size()),
            NodeKind::Group(_) | NodeKind::Unknown(_) => false,
        }
    }

    /// Records a hit on the node at the end of the path, mapped to the scope.
    fn report(&mut self) {
        let Some(reported) = scoped(self.doc, &self.path, self.scope) else {
            return;
        };
        if !self.hits.contains(&reported) {
            self.hits.push(reported);
        }
    }
}

/// The node that a hit on the last node of `path` reports at `scope` (FR-10).
fn scoped(doc: &Document, path: &[NodeId], scope: HitScope) -> Option<NodeId> {
    let leaf = path.last().copied()?;
    let within = match scope {
        HitScope::Deep => return Some(leaf),
        HitScope::Within(container) => path
            .iter()
            .position(|&id| id == container)
            .and_then(|index| path.get(index + 1)),
        HitScope::Top => None,
    };
    if let Some(&id) = within {
        return Some(id);
    }
    let top = *path.first()?;
    let is_artboard = doc
        .node(top)
        .is_some_and(|node| matches!(node.kind(), NodeKind::Artboard(_)));
    match path.get(1) {
        Some(&child) if is_artboard => Some(child),
        _ => Some(top),
    }
}

/// The query point and tolerance in a node's local space.
struct Local {
    point: Point,
    tolerance: f64,
}

impl Local {
    /// `None` for a non-invertible transform (FR-11).
    fn new(to_page: Affine, point: Point, tolerance: f64) -> Option<Self> {
        let det = to_page.determinant();
        if !det.is_finite() || det == 0.0 {
            return None;
        }
        let point = to_page.inverse() * point;
        let tolerance = tolerance / det.abs().sqrt();
        (point.is_finite() && tolerance.is_finite()).then_some(Self { point, tolerance })
    }
}

/// FR-3, FR-4: the fill by non-zero winding, and the band of half the stroke
/// width plus the tolerance around the outline.
fn shape_hit(shape: &ShapeData, local: &Local) -> bool {
    let reach = local.tolerance;
    // TR-4: cheap rejection by the visual bounds before building the outline.
    if !contains_inclusive(shape.visual_bounds().inflate(reach, reach), local.point) {
        return false;
    }
    let filled = shape.fill().is_some() && shape.geometry() != ShapeGeometry::Line;
    let half_width = shape
        .stroke()
        .map(|stroke| stroke.width() / 2.0)
        .filter(|half| half.is_finite() && *half > 0.0)
        .unwrap_or(0.0);
    let band = half_width + reach;
    let size = shape.size();
    let (w, h) = (size.width.max(0.0), size.height.max(0.0));
    // Exact shortcuts for the common geometries, which give the outline's
    // answer without building it (TR-1).
    match shape.geometry() {
        ShapeGeometry::Rectangle { corner_radii } => {
            if let Some(distance) = rounded_rect_distance(corner_radii, w, h, local.point) {
                return (filled && distance <= 0.0) || distance.abs() <= band;
            }
        }
        ShapeGeometry::Ellipse => {
            if let Some(hit) = ellipse_shortcut(w, h, filled, band, local.point) {
                return hit;
            }
        }
        ShapeGeometry::Line | ShapeGeometry::Polygon { .. } | ShapeGeometry::Star { .. } => {}
    }
    outline_hit(&shape.outline(), filled, band, local.point)
}

/// The general test on the outline: inside its fill by non-zero winding, or
/// within `band` of it.
fn outline_hit(outline: &kurbo::BezPath, filled: bool, band: f64, point: Point) -> bool {
    if filled && outline.winding(point) != 0 {
        return true;
    }
    outline.segments().any(|segment| {
        let nearest = segment.nearest(point, NEAREST_ACCURACY).distance_sq;
        let distance_sq = if nearest.is_finite() {
            nearest
        } else {
            // A degenerate segment (a zero-size shape): its start point.
            (segment.start() - point).hypot2()
        };
        distance_sq <= band * band
    })
}

/// Signed distance from `point` to the rectangle `(0, 0)–(w, h)` with the
/// clamped corner radii of its outline: negative inside. `None` when a radius
/// exceeds half the shorter side, where the per-quadrant formula is not exact.
fn rounded_rect_distance(radii: [f64; 4], w: f64, h: f64, point: Point) -> Option<f64> {
    let [tl, tr, br, bl] = crate::outline::clamp_corner_radii(radii, Size::new(w, h));
    let (hw, hh) = (w / 2.0, h / 2.0);
    let (x, y) = (point.x - hw, point.y - hh);
    // Y points down: the top corners are at negative y.
    let radius = match (x >= 0.0, y >= 0.0) {
        (true, true) => br,
        (true, false) => tr,
        (false, true) => bl,
        (false, false) => tl,
    };
    if [tl, tr, br, bl].iter().any(|&r| r > hw.min(hh)) {
        return None;
    }
    let qx = x.abs() - hw + radius;
    let qy = y.abs() - hh + radius;
    let outside = qx.max(0.0).hypot(qy.max(0.0));
    Some(outside + qx.max(qy).min(0.0) - radius)
}

/// Exact decisions for an ellipse inscribed in `(0, 0)–(w, h)` that avoid the
/// outline: `None` when only the outline can tell. With `m` the shorter
/// semi-axis, every point inside the ellipse scaled by `1 − band / m` lies at
/// least `band` from the boundary, and every point within `band` of the
/// ellipse lies inside it scaled by `1 + band / m` (by support functions).
fn ellipse_shortcut(w: f64, h: f64, filled: bool, band: f64, point: Point) -> Option<bool> {
    let (a, b) = (w / 2.0, h / 2.0);
    let m = a.min(b);
    if m <= 0.0 {
        return None;
    }
    let (x, y) = ((point.x - a) / a, (point.y - b) / b);
    let radius = (x * x + y * y).sqrt();
    if radius > 1.0 + band / m {
        return Some(false);
    }
    let inner = 1.0 - band / m;
    if inner > 0.0 && radius < inner {
        return Some(filled);
    }
    None
}

impl Document {
    /// The nodes of `page` hit by `point`, front to back, reported at the
    /// options' scope without duplicates (SPEC-ENG-005 FR-1). Empty for an
    /// unknown page or a non-finite point.
    #[must_use]
    pub fn hit_point(
        &self,
        page: PageId,
        point: Point,
        options: HitOptions,
        text: &dyn TextExtents,
    ) -> Vec<NodeId> {
        let Some(page) = self.page(page) else {
            return Vec::new();
        };
        if !point.is_finite() {
            return Vec::new();
        }
        let tolerance = if options.tolerance.is_finite() {
            options.tolerance.max(0.0)
        } else {
            0.0
        };
        let mut query = PointQuery {
            doc: self,
            text,
            point,
            tolerance,
            scope: options.scope,
            budget: self.node_count(),
            path: Vec::new(),
            hits: Vec::new(),
        };
        for &child in page.children().iter().rev() {
            if let Some(node) = self.node(child) {
                query.visit(node, Affine::IDENTITY);
            }
        }
        query.hits
    }

    /// The candidate nodes of `page` at `scope` that `rect` selects in `mode`,
    /// front to back (SPEC-ENG-005 FR-20 – FR-24). Candidates are tested by
    /// their visual bounds clipped by clipping artboards. Empty for an unknown
    /// page or a non-finite rectangle.
    #[must_use]
    pub fn query_rect(
        &self,
        page: PageId,
        rect: Rect,
        mode: RectMode,
        scope: HitScope,
        text: &dyn TextExtents,
    ) -> Vec<NodeId> {
        let Some(page_data) = self.page(page) else {
            return Vec::new();
        };
        // Checked before normalizing, which would drop a NaN.
        if !rect.is_finite() {
            return Vec::new();
        }
        let rect = rect.abs();
        let container = match scope {
            HitScope::Within(container) if self.page_of(container) == Some(page) => Some(container),
            HitScope::Top | HitScope::Within(_) | HitScope::Deep => None,
        };
        let mut query = RectQuery {
            doc: self,
            text,
            rect,
            mode,
            deep: scope == HitScope::Deep,
            container,
            budget: self.node_count(),
            found: Vec::new(),
        };
        for &child in page_data.children().iter().rev() {
            if let Some(node) = self.node(child) {
                query.visit(node, None, 0, false);
            }
        }
        query.found
    }
}

/// How a rectangle query selects candidates (FR-23).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RectMode {
    /// Query bounds that overlap or touch the rectangle.
    Intersect,
    /// Query bounds entirely inside the rectangle, edges included.
    Contain,
}

/// State of one rectangle query.
struct RectQuery<'a> {
    doc: &'a Document,
    text: &'a dyn TextExtents,
    rect: Rect,
    mode: RectMode,
    deep: bool,
    /// The `Within` container on the page, if any.
    container: Option<NodeId>,
    /// Nodes still allowed to be visited, so that a child-list cycle ends.
    budget: usize,
    found: Vec<NodeId>,
}

impl RectQuery<'_> {
    /// Visits `node` and its subtree front to back. `clip` is the page-space
    /// clip of the clipping artboard above it, `depth` its depth below the
    /// page, and `in_container` whether its parent is the `Within` container.
    fn visit(&mut self, node: &Node, clip: Option<Rect>, depth: usize, in_container: bool) {
        let Some(budget) = self.budget.checked_sub(1) else {
            return;
        };
        self.budget = budget;
        // FR-21: hidden and locked candidates and subtrees are left out.
        if !node.visible() || node.locked() {
            return;
        }
        let is_artboard = matches!(node.kind(), NodeKind::Artboard(_));
        let candidate = if self.deep {
            !matches!(node.kind(), NodeKind::Group(_) | NodeKind::Unknown(_))
        } else if self.container.is_some() {
            in_container
        } else {
            // Top descends only into the page's artboards, so every node it
            // visits is a candidate: a direct child of the page or of an artboard.
            depth <= 1
        };
        let child_clip = match node.kind() {
            NodeKind::Artboard(artboard) if artboard.clip_content() => self
                .doc
                .local_to_page(node.id())
                .map(|to_page| to_page.transform_rect_bbox(artboard.size().to_rect()))
                .or(clip),
            _ => clip,
        };
        // Only Deep and Within look below the Top candidates.
        let descend = self.deep || self.container.is_some() || depth == 0 && is_artboard;
        if descend {
            let enters_container = self.container == Some(node.id());
            for &child in node.children().iter().rev() {
                if let Some(child) = self.doc.node(child) {
                    self.visit(child, child_clip, depth + 1, enters_container);
                }
            }
        }
        if candidate && self.selects(node.id(), clip) {
            self.found.push(node.id());
        }
    }

    fn selects(&self, id: NodeId, clip: Option<Rect>) -> bool {
        let Some(bounds) = query_bounds(self.doc, id, clip, self.text) else {
            return false;
        };
        rect_selects(self.rect, self.mode, bounds)
    }
}

/// Query bounds (FR-22): visual bounds, or an artboard's own rectangle,
/// intersected with `clip`; `None` when they don't overlap or there are no
/// bounds.
pub(crate) fn query_bounds(
    doc: &Document,
    id: NodeId,
    clip: Option<Rect>,
    text: &dyn TextExtents,
) -> Option<Rect> {
    let bounds = match doc.node(id)?.kind() {
        // An artboard's own rectangle: its content are separate candidates.
        NodeKind::Artboard(artboard) => doc
            .local_to_page(id)?
            .transform_rect_bbox(artboard.size().to_rect()),
        _ => doc.visual_bounds(id, text)?,
    };
    match clip {
        None => Some(bounds),
        Some(clip) => {
            let clipped = Rect::new(
                bounds.x0.max(clip.x0),
                bounds.y0.max(clip.y0),
                bounds.x1.min(clip.x1),
                bounds.y1.min(clip.y1),
            );
            (clipped.x0 <= clipped.x1 && clipped.y0 <= clipped.y1).then_some(clipped)
        }
    }
}

/// FR-23 for a normalized `rect`.
pub(crate) fn rect_selects(rect: Rect, mode: RectMode, bounds: Rect) -> bool {
    match mode {
        RectMode::Intersect => {
            bounds.x0 <= rect.x1
                && bounds.x1 >= rect.x0
                && bounds.y0 <= rect.y1
                && bounds.y1 >= rect.y0
        }
        RectMode::Contain => {
            bounds.x0 >= rect.x0
                && bounds.x1 <= rect.x1
                && bounds.y0 >= rect.y0
                && bounds.y1 <= rect.y1
        }
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod rect_tests;
