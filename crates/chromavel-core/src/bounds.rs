//! Transforms and bounds (SPEC-ENG-001 FR-8, FR-9 and the "Bounds" section).
//!
//! Geometry bounds are local and exclude stroke; visual bounds are a page-space
//! axis-aligned box around everything a node paints. Bounds are
//! `Option<Rect>`: `None` means the node has no extent (an empty group, a text
//! node that has not been laid out), which unions ignore.

use std::f64::consts::{FRAC_PI_2, PI};

use crate::document::Document;
use crate::geometry::{Affine, Point, Rect, Size};
use crate::id::NodeId;
use crate::node::{Node, NodeKind, ShapeData, ShapeGeometry};
use crate::paint::LineJoin;

/// Supplies the laid-out size of text nodes.
///
/// Text layout is derived data that `chromavel-core` neither computes nor stores
/// (SPEC-ENG-001 section 5); from M2.7 the engine implements this over its
/// layout cache.
pub trait TextExtents {
    /// Size of the laid-out text of the node, or `None` if it is not known.
    fn text_size(&self, id: NodeId) -> Option<Size>;
}

/// [`TextExtents`] that knows no text: text nodes have no bounds.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoTextExtents;

impl TextExtents for NoTextExtents {
    fn text_size(&self, _id: NodeId) -> Option<Size> {
        None
    }
}

/// Union of two optional rectangles, ignoring `None`.
fn union(a: Option<Rect>, b: Option<Rect>) -> Option<Rect> {
    match (a, b) {
        (Some(a), Some(b)) => Some(a.union(b)),
        (a, None) => a,
        (None, b) => b,
    }
}

/// Vertices of a polygon or star fitted to `size`, as in SPEC-VEC-001 section 6:
/// on the ellipse of the box, first vertex at the top center, clockwise.
pub(crate) fn shape_vertices(geometry: ShapeGeometry, size: Size) -> Vec<Point> {
    let (count, inner_ratio) = match geometry {
        ShapeGeometry::Polygon { sides } => (sides, None),
        ShapeGeometry::Star {
            points,
            inner_ratio,
        } => (points.saturating_mul(2), Some(inner_ratio)),
        ShapeGeometry::Rectangle { .. } | ShapeGeometry::Ellipse | ShapeGeometry::Line => {
            return Vec::new();
        }
    };
    let (rx, ry) = (size.width / 2.0, size.height / 2.0);
    let step = 2.0 * PI / f64::from(count);
    (0..count)
        .map(|k| {
            let radius = match inner_ratio {
                Some(ratio) if k % 2 == 1 => ratio,
                _ => 1.0,
            };
            let angle = -FRAC_PI_2 + step * f64::from(k);
            Point::new(
                rx + rx * radius * angle.cos(),
                ry + ry * radius * angle.sin(),
            )
        })
        .collect()
}

/// Local geometry bounds of a shape.
fn shape_geometry_bounds(shape: &ShapeData) -> Rect {
    let size = shape.size();
    let vertices = shape_vertices(shape.geometry(), size);
    match vertices.split_first() {
        Some((first, rest)) => rest
            .iter()
            .fold(Rect::from_points(*first, *first), |rect, p| {
                rect.union_pt(*p)
            }),
        None => size.to_rect(),
    }
}

/// Local visual bounds of a shape: geometry bounds expanded by the stroke.
pub(crate) fn shape_visual_bounds(shape: &ShapeData) -> Rect {
    let extent = stroke_extent(shape);
    shape_geometry_bounds(shape).inflate(extent, extent)
}

/// How far the stroke of a shape reaches beyond its geometry, in local units.
fn stroke_extent(shape: &ShapeData) -> f64 {
    let Some(stroke) = shape.stroke() else {
        return 0.0;
    };
    let half = stroke.width() / 2.0;
    let sharp_corners = matches!(
        shape.geometry(),
        ShapeGeometry::Polygon { .. } | ShapeGeometry::Star { .. }
    );
    if sharp_corners && stroke.join() == LineJoin::Miter {
        half * stroke.miter_limit()
    } else {
        half
    }
}

impl Document {
    /// Local-to-page transform of a node: the product of its own and all
    /// ancestor transforms. `None` for unknown IDs and nodes not on a page.
    #[must_use]
    pub fn local_to_page(&self, id: NodeId) -> Option<Affine> {
        self.page_of(id)?;
        let own = self.node(id)?.transform();
        Some(self.ancestors(id).fold(own, |transform, ancestor| {
            self.node(ancestor)
                .map_or(transform, |node| node.transform() * transform)
        }))
    }

    /// Geometry bounds of a node in its own coordinate space, excluding stroke.
    #[must_use]
    pub fn geometry_bounds(&self, id: NodeId, text: &dyn TextExtents) -> Option<Rect> {
        let mut budget = self.node_count();
        self.geometry_bounds_within(id, text, &mut budget)
    }

    /// Visual bounds of a node in page space, including stroke: the axis-aligned
    /// box around its transformed outline.
    #[must_use]
    pub fn visual_bounds(&self, id: NodeId, text: &dyn TextExtents) -> Option<Rect> {
        let to_page = self.local_to_page(id)?;
        let mut budget = self.node_count();
        self.visual_bounds_within(id, to_page, text, &mut budget)
    }

    /// `budget` counts the nodes still allowed to be visited, so that a corrupt
    /// tree whose child lists form a cycle cannot recurse forever.
    fn geometry_bounds_within(
        &self,
        id: NodeId,
        text: &dyn TextExtents,
        budget: &mut usize,
    ) -> Option<Rect> {
        *budget = budget.checked_sub(1)?;
        let node = self.node(id)?;
        match node.kind() {
            NodeKind::Shape(shape) => Some(shape_geometry_bounds(shape)),
            NodeKind::Image(image) => Some(image.size().to_rect()),
            NodeKind::Text(_) => text.text_size(id).map(Size::to_rect),
            NodeKind::Artboard(artboard) => Some(artboard.size().to_rect()),
            NodeKind::Group(_) | NodeKind::Unknown(_) => {
                self.visible_children(node).fold(None, |acc, child| {
                    let bounds = self
                        .geometry_bounds_within(child.id(), text, budget)
                        .map(|rect| child.transform().transform_rect_bbox(rect));
                    union(acc, bounds)
                })
            }
        }
    }

    /// Visual bounds of `id`, whose local-to-page transform is `to_page`.
    fn visual_bounds_within(
        &self,
        id: NodeId,
        to_page: Affine,
        text: &dyn TextExtents,
        budget: &mut usize,
    ) -> Option<Rect> {
        *budget = budget.checked_sub(1)?;
        let node = self.node(id)?;
        let children = |budget: &mut usize| {
            self.visible_children(node).fold(None, |acc, child| {
                let bounds = self.visual_bounds_within(
                    child.id(),
                    to_page * child.transform(),
                    text,
                    budget,
                );
                union(acc, bounds)
            })
        };
        match node.kind() {
            NodeKind::Shape(shape) => Some(to_page.transform_rect_bbox(shape_visual_bounds(shape))),
            NodeKind::Image(image) => Some(to_page.transform_rect_bbox(image.size().to_rect())),
            NodeKind::Text(_) => text
                .text_size(id)
                .map(|size| to_page.transform_rect_bbox(size.to_rect())),
            NodeKind::Artboard(artboard) => {
                let own = Some(to_page.transform_rect_bbox(artboard.size().to_rect()));
                if artboard.clip_content() {
                    own
                } else {
                    union(own, children(budget))
                }
            }
            NodeKind::Group(_) | NodeKind::Unknown(_) => children(budget),
        }
    }

    /// Visible children of a node that exist in the document, back to front.
    fn visible_children<'a>(&'a self, node: &'a Node) -> impl Iterator<Item = &'a Node> + 'a {
        node.children()
            .iter()
            .filter_map(|&child| self.node(child))
            .filter(|child| child.visible())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::AssetHash;
    use crate::id::{PageId, SequentialIds};
    use crate::node::{ArtboardData, GroupData, ImageData, ParentRef, TextData, TextStyle};
    use crate::paint::{Color, LineCap, Paint, Stroke};

    const EPS: f64 = 1e-9;

    fn assert_rect(actual: Option<Rect>, expected: (f64, f64, f64, f64)) {
        let rect = actual.expect("bounds");
        let got = (rect.x0, rect.y0, rect.x1, rect.y1);
        let close = [
            (got.0, expected.0),
            (got.1, expected.1),
            (got.2, expected.2),
            (got.3, expected.3),
        ]
        .iter()
        .all(|(a, b)| (a - b).abs() < 1e-3);
        assert!(close, "got {got:?}, expected {expected:?}");
    }

    struct Builder {
        ids: SequentialIds,
        doc: Document,
        page: PageId,
    }

    impl Builder {
        fn new() -> Self {
            let mut ids = SequentialIds::new();
            let doc = Document::new(&mut ids, "Doc", "Page 1");
            let page = doc.pages()[0];
            Self { ids, doc, page }
        }

        fn add(&mut self, parent: Option<NodeId>, kind: NodeKind, transform: Affine) -> NodeId {
            let id = NodeId::generate(&mut self.ids);
            let parent = parent.map_or(ParentRef::Page(self.page), ParentRef::Node);
            self.doc
                .push_node(Node::new(id, parent, "Node", kind).with_transform(transform));
            id
        }

        fn add_node(&mut self, node: Node) -> NodeId {
            let id = node.id();
            self.doc.push_node(node);
            id
        }

        fn shape(
            &mut self,
            geometry: ShapeGeometry,
            w: f64,
            h: f64,
            stroke: Option<Stroke>,
        ) -> NodeId {
            let data = ShapeData::new(geometry, Size::new(w, h)).with_stroke(stroke);
            self.add(None, NodeKind::Shape(data), Affine::IDENTITY)
        }
    }

    fn black(width: f64) -> Stroke {
        Stroke::new(Paint::Solid(Color::BLACK), width)
    }

    // T-1: bounds of each shape geometry, with and without stroke.
    #[test]
    fn t1_rectangle_and_ellipse() {
        let mut b = Builder::new();
        let rect = ShapeGeometry::Rectangle {
            corner_radii: [5.0; 4],
        };
        let plain = b.shape(rect, 100.0, 50.0, None);
        let stroked = b.shape(ShapeGeometry::Ellipse, 100.0, 50.0, Some(black(10.0)));
        let t = &NoTextExtents;
        assert_rect(b.doc.geometry_bounds(plain, t), (0.0, 0.0, 100.0, 50.0));
        assert_rect(b.doc.visual_bounds(plain, t), (0.0, 0.0, 100.0, 50.0));
        assert_rect(b.doc.geometry_bounds(stroked, t), (0.0, 0.0, 100.0, 50.0));
        assert_rect(b.doc.visual_bounds(stroked, t), (-5.0, -5.0, 105.0, 55.0));
    }

    #[test]
    fn t1_line_extends_by_half_the_width_on_both_axes() {
        let mut b = Builder::new();
        let line = b.shape(
            ShapeGeometry::Line,
            100.0,
            0.0,
            Some(black(2.0).with_cap(LineCap::Butt)),
        );
        assert_rect(
            b.doc.geometry_bounds(line, &NoTextExtents),
            (0.0, 0.0, 100.0, 0.0),
        );
        assert_rect(
            b.doc.visual_bounds(line, &NoTextExtents),
            (-1.0, -1.0, 101.0, 1.0),
        );
    }

    #[test]
    fn t1_polygon_and_star_use_their_vertices() {
        let mut b = Builder::new();
        let square = b.shape(ShapeGeometry::Polygon { sides: 4 }, 100.0, 100.0, None);
        let triangle = b.shape(ShapeGeometry::Polygon { sides: 3 }, 100.0, 100.0, None);
        let star = b.shape(
            ShapeGeometry::Star {
                points: 5,
                inner_ratio: 0.5,
            },
            100.0,
            100.0,
            None,
        );
        let t = &NoTextExtents;
        assert_rect(b.doc.geometry_bounds(square, t), (0.0, 0.0, 100.0, 100.0));
        // Vertices at -90°, 30° and 150° on a circle of radius 50 around (50, 50).
        let half_side = 50.0 * (PI / 6.0).cos();
        assert_rect(
            b.doc.geometry_bounds(triangle, t),
            (50.0 - half_side, 0.0, 50.0 + half_side, 75.0),
        );
        // Outer vertices at -90°, -18°, 54°, 126°, 198°; inner ones (radius 25) do not reach further.
        let dx = 50.0 * (PI / 10.0).cos();
        let bottom = 50.0 + 50.0 * (0.3 * PI).sin();
        assert_rect(
            b.doc.geometry_bounds(star, t),
            (50.0 - dx, 0.0, 50.0 + dx, bottom),
        );
    }

    #[test]
    fn t1_miter_joins_on_polygons_extend_by_the_miter_limit() {
        let mut b = Builder::new();
        let square = ShapeGeometry::Polygon { sides: 4 };
        let miter = b.shape(square, 100.0, 100.0, Some(black(2.0)));
        let round = b.shape(
            square,
            100.0,
            100.0,
            Some(black(2.0).with_join(LineJoin::Round)),
        );
        let rect_miter = b.shape(
            ShapeGeometry::Rectangle {
                corner_radii: [0.0; 4],
            },
            100.0,
            100.0,
            Some(black(2.0)),
        );
        let t = &NoTextExtents;
        // Half width 1 times miter limit 4.
        assert_rect(b.doc.visual_bounds(miter, t), (-4.0, -4.0, 104.0, 104.0));
        assert_rect(b.doc.visual_bounds(round, t), (-1.0, -1.0, 101.0, 101.0));
        // Right-angled rectangle corners stay within half the width.
        assert_rect(
            b.doc.visual_bounds(rect_miter, t),
            (-1.0, -1.0, 101.0, 101.0),
        );
    }

    #[test]
    fn t1_zero_size_shape_with_stroke_has_degenerate_but_present_bounds() {
        let mut b = Builder::new();
        let dot = b.shape(
            ShapeGeometry::Rectangle {
                corner_radii: [0.0; 4],
            },
            0.0,
            0.0,
            Some(black(4.0)),
        );
        assert_rect(
            b.doc.geometry_bounds(dot, &NoTextExtents),
            (0.0, 0.0, 0.0, 0.0),
        );
        assert_rect(
            b.doc.visual_bounds(dot, &NoTextExtents),
            (-2.0, -2.0, 2.0, 2.0),
        );
    }

    // T-2: local_to_page and visual bounds through nested rotated, scaled and flipped groups.
    #[test]
    fn t2_nested_rotation_scale_and_translation() {
        let mut b = Builder::new();
        let outer = b.add(
            None,
            NodeKind::Group(GroupData::new()),
            Affine::translate((10.0, 20.0)) * Affine::rotate(FRAC_PI_2),
        );
        let inner = b.add(
            Some(outer),
            NodeKind::Group(GroupData::new()),
            Affine::scale(2.0),
        );
        let rect = b.add(
            Some(inner),
            NodeKind::Shape(ShapeData::new(
                ShapeGeometry::Rectangle {
                    corner_radii: [0.0; 4],
                },
                Size::new(10.0, 20.0),
            )),
            Affine::IDENTITY,
        );
        let expected =
            Affine::translate((10.0, 20.0)) * Affine::rotate(FRAC_PI_2) * Affine::scale(2.0);
        let actual = b.doc.local_to_page(rect).expect("on a page");
        for (a, e) in actual.as_coeffs().iter().zip(expected.as_coeffs()) {
            assert!((a - e).abs() < EPS, "{actual:?} != {expected:?}");
        }
        // (0, 0, 10, 20) scaled to (0, 0, 20, 40), rotated to (-40, 0, 0, 20), translated.
        assert_rect(
            b.doc.visual_bounds(rect, &NoTextExtents),
            (-30.0, 20.0, 10.0, 40.0),
        );
        assert_rect(
            b.doc.visual_bounds(outer, &NoTextExtents),
            (-30.0, 20.0, 10.0, 40.0),
        );
        // In its own space the outer group contains the inner group's scaled box.
        assert_rect(
            b.doc.geometry_bounds(outer, &NoTextExtents),
            (0.0, 0.0, 20.0, 40.0),
        );
    }

    #[test]
    fn t2_flip_keeps_size_positive_and_bounds_correct() {
        let mut b = Builder::new();
        let flipped = b.add(
            None,
            NodeKind::Image(ImageData::new(
                AssetHash::from_bytes([1; 32]),
                Size::new(10.0, 10.0),
            )),
            Affine::translate((100.0, 0.0)) * Affine::scale_non_uniform(-1.0, 1.0),
        );
        assert_rect(
            b.doc.visual_bounds(flipped, &NoTextExtents),
            (90.0, 0.0, 100.0, 10.0),
        );
        assert_rect(
            b.doc.geometry_bounds(flipped, &NoTextExtents),
            (0.0, 0.0, 10.0, 10.0),
        );
    }

    // T-3: group bounds with hidden children and with no children; artboards; text.
    #[test]
    fn t3_group_bounds_skip_hidden_children() {
        let mut b = Builder::new();
        let group = b.add(None, NodeKind::Group(GroupData::new()), Affine::IDENTITY);
        let image = |size| NodeKind::Image(ImageData::new(AssetHash::from_bytes([1; 32]), size));
        b.add(
            Some(group),
            image(Size::new(10.0, 10.0)),
            Affine::translate((5.0, 5.0)),
        );
        let hidden = NodeId::generate(&mut b.ids);
        b.add_node(
            Node::new(
                hidden,
                ParentRef::Node(group),
                "Hidden",
                image(Size::new(500.0, 500.0)),
            )
            .with_visible(false),
        );
        assert_rect(
            b.doc.visual_bounds(group, &NoTextExtents),
            (5.0, 5.0, 15.0, 15.0),
        );
        assert_rect(
            b.doc.geometry_bounds(group, &NoTextExtents),
            (5.0, 5.0, 15.0, 15.0),
        );
        // A hidden node still has its own bounds.
        assert_rect(
            b.doc.visual_bounds(hidden, &NoTextExtents),
            (0.0, 0.0, 500.0, 500.0),
        );
    }

    #[test]
    fn t3_empty_and_all_hidden_groups_have_no_bounds() {
        let mut b = Builder::new();
        let empty = b.add(
            None,
            NodeKind::Group(GroupData::new()),
            Affine::translate((3.0, 4.0)),
        );
        let all_hidden = b.add(None, NodeKind::Group(GroupData::new()), Affine::IDENTITY);
        let child = NodeId::generate(&mut b.ids);
        b.add_node(
            Node::new(
                child,
                ParentRef::Node(all_hidden),
                "Hidden",
                NodeKind::Image(ImageData::new(
                    AssetHash::from_bytes([1; 32]),
                    Size::new(1.0, 1.0),
                )),
            )
            .with_visible(false),
        );
        for group in [empty, all_hidden] {
            assert_eq!(b.doc.geometry_bounds(group, &NoTextExtents), None);
            assert_eq!(b.doc.visual_bounds(group, &NoTextExtents), None);
        }
    }

    #[test]
    fn t3_artboard_bounds_with_and_without_clipping() {
        let mut b = Builder::new();
        let artboard = |clip| {
            NodeKind::Artboard(ArtboardData::new(Size::new(100.0, 100.0)).with_clip_content(clip))
        };
        let outside = |b: &mut Builder, parent| {
            b.add(
                Some(parent),
                NodeKind::Image(ImageData::new(
                    AssetHash::from_bytes([1; 32]),
                    Size::new(50.0, 50.0),
                )),
                Affine::translate((80.0, -20.0)),
            );
        };
        let clipped = b.add(None, artboard(true), Affine::translate((1000.0, 0.0)));
        outside(&mut b, clipped);
        let open = b.add(None, artboard(false), Affine::IDENTITY);
        outside(&mut b, open);
        assert_rect(
            b.doc.visual_bounds(clipped, &NoTextExtents),
            (1000.0, 0.0, 1100.0, 100.0),
        );
        assert_rect(
            b.doc.visual_bounds(open, &NoTextExtents),
            (0.0, -20.0, 130.0, 100.0),
        );
        assert_rect(
            b.doc.geometry_bounds(open, &NoTextExtents),
            (0.0, 0.0, 100.0, 100.0),
        );
    }

    #[test]
    fn t3_text_bounds_come_from_text_extents() {
        struct Fixed(NodeId);
        impl TextExtents for Fixed {
            fn text_size(&self, id: NodeId) -> Option<Size> {
                (id == self.0).then_some(Size::new(120.0, 40.0))
            }
        }
        let mut b = Builder::new();
        let text = b.add(
            None,
            NodeKind::Text(TextData::new("Hello", TextStyle::new("Inter"))),
            Affine::translate((10.0, 10.0)),
        );
        assert_eq!(b.doc.visual_bounds(text, &NoTextExtents), None);
        assert_rect(
            b.doc.geometry_bounds(text, &Fixed(text)),
            (0.0, 0.0, 120.0, 40.0),
        );
        assert_rect(
            b.doc.visual_bounds(text, &Fixed(text)),
            (10.0, 10.0, 130.0, 50.0),
        );
    }

    #[test]
    fn unknown_ids_and_corrupt_trees_give_no_bounds() {
        let mut b = Builder::new();
        assert_eq!(b.doc.local_to_page(NodeId::from_raw(999)), None);
        assert_eq!(
            b.doc.visual_bounds(NodeId::from_raw(999), &NoTextExtents),
            None
        );
        assert_eq!(
            b.doc.geometry_bounds(NodeId::from_raw(999), &NoTextExtents),
            None
        );

        // a and b are each other's parent and child.
        let a = b.add(None, NodeKind::Group(GroupData::new()), Affine::IDENTITY);
        let c = b.add(Some(a), NodeKind::Group(GroupData::new()), Affine::IDENTITY);
        let a_under_c = b
            .doc
            .node(a)
            .cloned()
            .expect("a")
            .with_parent(ParentRef::Node(c));
        b.add_node(a_under_c);
        assert_eq!(b.doc.local_to_page(a), None);
        assert_eq!(b.doc.visual_bounds(a, &NoTextExtents), None);
        assert_eq!(b.doc.geometry_bounds(a, &NoTextExtents), None);
    }
}
