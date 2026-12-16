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
    let outline = shape.outline();
    let filled = shape.fill().is_some() && shape.geometry() != ShapeGeometry::Line;
    if filled && outline.winding(local.point) != 0 {
        return true;
    }
    let half_width = shape
        .stroke()
        .map(|stroke| stroke.width() / 2.0)
        .filter(|half| half.is_finite() && *half > 0.0)
        .unwrap_or(0.0);
    let band = half_width + reach;
    outline.segments().any(|segment| {
        let nearest = segment.nearest(local.point, NEAREST_ACCURACY).distance_sq;
        let distance_sq = if nearest.is_finite() {
            nearest
        } else {
            // A degenerate segment (a zero-size shape): its start point.
            (segment.start() - local.point).hypot2()
        };
        distance_sq <= band * band
    })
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
}

#[cfg(test)]
mod tests;
