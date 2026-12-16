//! SPEC-ENG-005 T-1 – T-10 and T-13: point queries.

use std::f64::consts::FRAC_PI_4;

use proptest::prelude::*;

use super::*;
use crate::arb::cases;
use crate::asset::AssetHash;
use crate::bounds::NoTextExtents;
use crate::id::SequentialIds;
use crate::node::{ArtboardData, GroupData, ImageData, ParentRef, TextData, TextStyle};
use crate::paint::{Color, Paint, Stroke};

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

    fn node(&mut self, parent: Option<NodeId>, kind: NodeKind, transform: Affine) -> Node {
        let id = NodeId::generate(&mut self.ids);
        let parent = parent.map_or(ParentRef::Page(self.page), ParentRef::Node);
        Node::new(id, parent, "Node", kind).with_transform(transform)
    }

    fn push(&mut self, node: Node) -> NodeId {
        let id = node.id();
        self.doc.push_node(node);
        id
    }

    fn add(&mut self, parent: Option<NodeId>, kind: NodeKind, transform: Affine) -> NodeId {
        let node = self.node(parent, kind, transform);
        self.push(node)
    }

    fn group(&mut self, parent: Option<NodeId>, transform: Affine) -> NodeId {
        self.add(parent, NodeKind::Group(GroupData::new()), transform)
    }

    fn artboard(&mut self, size: f64, clip: bool, transform: Affine) -> NodeId {
        let data = ArtboardData::new(Size::new(size, size)).with_clip_content(clip);
        self.add(None, NodeKind::Artboard(data), transform)
    }

    /// A filled `w × h` rectangle at `(x, y)`.
    fn rect(&mut self, parent: Option<NodeId>, x: f64, y: f64, w: f64, h: f64) -> NodeId {
        self.add(
            parent,
            NodeKind::Shape(filled(rectangle(), w, h)),
            Affine::translate((x, y)),
        )
    }

    fn hits(&self, x: f64, y: f64, tolerance: f64, scope: HitScope) -> Vec<NodeId> {
        self.hits_with(x, y, tolerance, scope, &NoTextExtents)
    }

    fn hits_with(
        &self,
        x: f64,
        y: f64,
        tolerance: f64,
        scope: HitScope,
        text: &dyn TextExtents,
    ) -> Vec<NodeId> {
        self.doc.hit_point(
            self.page,
            Point::new(x, y),
            HitOptions::new(tolerance, scope),
            text,
        )
    }

    fn deep(&self, x: f64, y: f64, tolerance: f64) -> Vec<NodeId> {
        self.hits(x, y, tolerance, HitScope::Deep)
    }
}

fn rectangle() -> ShapeGeometry {
    ShapeGeometry::Rectangle {
        corner_radii: [0.0; 4],
    }
}

fn filled(geometry: ShapeGeometry, w: f64, h: f64) -> ShapeData {
    ShapeData::new(geometry, Size::new(w, h)).with_fill(Some(Paint::Solid(Color::BLACK)))
}

fn stroked(geometry: ShapeGeometry, w: f64, h: f64, width: f64) -> ShapeData {
    ShapeData::new(geometry, Size::new(w, h))
        .with_fill(None)
        .with_stroke(Some(Stroke::new(Paint::Solid(Color::BLACK), width)))
}

fn shape(b: &mut Builder, data: ShapeData) -> NodeId {
    b.add(None, NodeKind::Shape(data), Affine::IDENTITY)
}

// T-1: filled shapes, inside, outside and near the edge.
#[test]
fn t1_filled_rectangle_inside_outside_and_edge() {
    let mut b = Builder::new();
    let rect = b.rect(None, 10.0, 10.0, 100.0, 50.0);
    assert_eq!(b.deep(50.0, 30.0, 0.0), vec![rect]);
    assert_eq!(b.deep(10.0, 10.0, 0.0), vec![rect], "edge counts as inside");
    assert!(b.deep(5.0, 30.0, 0.0).is_empty());
    assert!(b.deep(7.0, 30.0, 2.0).is_empty());
    assert_eq!(b.deep(8.0, 30.0, 2.0), vec![rect]);
}

#[test]
fn t1_ellipse_excludes_its_box_corners() {
    let mut b = Builder::new();
    let ellipse = shape(&mut b, filled(ShapeGeometry::Ellipse, 100.0, 50.0));
    assert_eq!(b.deep(50.0, 25.0, 0.0), vec![ellipse]);
    assert_eq!(b.deep(99.0, 25.0, 0.0), vec![ellipse]);
    assert!(b.deep(3.0, 3.0, 0.0).is_empty(), "outside the ellipse");
    assert!(b.deep(97.0, 47.0, 1.0).is_empty());
}

#[test]
fn t1_polygon_and_star_use_their_outlines() {
    let mut b = Builder::new();
    // A diamond: vertices at the middles of the box's sides.
    let diamond = shape(
        &mut b,
        filled(ShapeGeometry::Polygon { sides: 4 }, 100.0, 100.0),
    );
    assert_eq!(b.deep(50.0, 50.0, 0.0), vec![diamond]);
    assert!(b.deep(10.0, 10.0, 0.0).is_empty());
    assert!(b.deep(10.0, 10.0, 5.0).is_empty());
    // (25, 25) lies on the edge from (50, 0) to (0, 50).
    assert_eq!(b.deep(24.0, 24.0, 2.0), vec![diamond]);

    let mut b = Builder::new();
    let star = shape(
        &mut b,
        filled(
            ShapeGeometry::Star {
                points: 5,
                inner_ratio: 0.4,
            },
            100.0,
            100.0,
        ),
    );
    assert_eq!(b.deep(50.0, 50.0, 0.0), vec![star]);
    assert_eq!(b.deep(50.0, 2.0, 0.0), vec![star], "top point");
    // Between the top point and the next, outside the inner radius of 20.
    assert!(b.deep(70.0, 20.0, 0.0).is_empty());
}

// T-2: stroke-only shapes, zero size, neither fill nor stroke.
#[test]
fn t2_stroke_only_shape_is_hit_on_its_stroke_not_inside() {
    let mut b = Builder::new();
    let ring = shape(&mut b, stroked(rectangle(), 100.0, 100.0, 4.0));
    assert!(b.deep(50.0, 50.0, 0.0).is_empty(), "empty interior");
    assert!(b.deep(50.0, 50.0, 10.0).is_empty());
    assert_eq!(b.deep(50.0, 1.0, 0.0), vec![ring], "inside the stroke");
    assert_eq!(
        b.deep(50.0, -2.0, 0.0),
        vec![ring],
        "outer edge of the stroke"
    );
    assert!(b.deep(50.0, -3.0, 0.0).is_empty());
    // One unit outside the stroke with a tolerance of 2.
    assert_eq!(b.deep(50.0, -3.0, 2.0), vec![ring]);
    assert!(b.deep(50.0, -5.0, 2.0).is_empty());
}

#[test]
fn t2_transparent_fill_and_zero_size_and_unpainted_shapes() {
    let mut b = Builder::new();
    let clear = shape(
        &mut b,
        ShapeData::new(rectangle(), Size::new(10.0, 10.0))
            .with_fill(Some(Paint::Solid(Color::new(0.0, 0.0, 0.0, 0.0)))),
    );
    assert_eq!(b.deep(5.0, 5.0, 0.0), vec![clear], "fill is geometry");

    let mut b = Builder::new();
    let dot = shape(&mut b, stroked(rectangle(), 0.0, 0.0, 4.0));
    assert_eq!(b.deep(1.5, 0.0, 0.0), vec![dot]);
    assert_eq!(b.deep(2.5, 0.0, 1.0), vec![dot]);
    assert!(b.deep(3.5, 0.0, 1.0).is_empty());

    let mut b = Builder::new();
    let bare = shape(
        &mut b,
        ShapeData::new(ShapeGeometry::Ellipse, Size::new(100.0, 100.0)).with_fill(None),
    );
    assert!(b.deep(50.0, 50.0, 2.0).is_empty());
    assert_eq!(b.deep(50.0, 1.0, 2.0), vec![bare], "near the outline");
    assert!(b.deep(50.0, 3.0, 2.0).is_empty());
}

// T-3: lines are hit along their segment only.
#[test]
fn t3_line_within_half_width_plus_tolerance() {
    let mut b = Builder::new();
    // A filled line: the fill does not count (FR-4).
    let data = filled(ShapeGeometry::Line, 100.0, 0.0)
        .with_stroke(Some(Stroke::new(Paint::Solid(Color::BLACK), 2.0)));
    let line = shape(&mut b, data);
    assert_eq!(b.deep(50.0, 1.0, 0.0), vec![line]);
    assert!(b.deep(50.0, 2.0, 0.0).is_empty());
    assert_eq!(b.deep(50.0, -3.0, 2.0), vec![line]);
    assert_eq!(b.deep(103.0, 0.0, 2.0), vec![line], "beyond the end by 3");
    assert!(b.deep(104.0, 0.0, 2.0).is_empty());
    assert!(b.deep(-4.0, 0.0, 2.0).is_empty());
}

// T-4: images and text by their box.
#[test]
fn t4_images_and_text_by_box() {
    struct Fixed(NodeId);
    impl TextExtents for Fixed {
        fn text_size(&self, id: NodeId) -> Option<Size> {
            (id == self.0).then_some(Size::new(80.0, 20.0))
        }
    }
    let mut b = Builder::new();
    let image = b.add(
        None,
        NodeKind::Image(ImageData::new(
            AssetHash::from_bytes([1; 32]),
            Size::new(40.0, 30.0),
        )),
        Affine::translate((200.0, 0.0)),
    );
    let text = b.add(
        None,
        NodeKind::Text(TextData::new("Hello", TextStyle::new("Inter"))),
        Affine::translate((0.0, 100.0)),
    );
    let fixed = Fixed(text);
    assert_eq!(
        b.hits_with(220.0, 15.0, 0.0, HitScope::Deep, &fixed),
        vec![image]
    );
    assert_eq!(
        b.hits_with(241.0, 15.0, 1.0, HitScope::Deep, &fixed),
        vec![image]
    );
    assert!(
        b.hits_with(242.0, 15.0, 1.0, HitScope::Deep, &fixed)
            .is_empty()
    );
    assert_eq!(
        b.hits_with(79.0, 119.0, 0.0, HitScope::Deep, &fixed),
        vec![text]
    );
    assert!(
        b.hits_with(81.0, 110.0, 0.0, HitScope::Deep, &fixed)
            .is_empty()
    );
    // Without a layout the text cannot be hit.
    assert!(b.deep(10.0, 110.0, 5.0).is_empty());
}

// T-5: transforms.
#[test]
fn t5_rotated_scaled_and_nested_nodes() {
    let mut b = Builder::new();
    let outer = b.group(
        None,
        Affine::translate((100.0, 100.0)) * Affine::rotate(FRAC_PI_4),
    );
    let inner = b.group(Some(outer), Affine::scale(2.0));
    // A 10 × 10 square that becomes a 20 × 20 diamond with its corner at (100, 100).
    let square = b.rect(Some(inner), 0.0, 0.0, 10.0, 10.0);
    let diagonal = 20.0 * std::f64::consts::SQRT_2;
    assert_eq!(b.deep(100.0, 100.0 + diagonal / 2.0, 0.0), vec![square]);
    // The corner of the axis-aligned box of the diamond is outside it.
    assert!(b.deep(100.0 + diagonal / 2.0 - 1.0, 101.0, 0.0).is_empty());
    // The tolerance is in page units: 2 page units are 1 local unit.
    assert!(b.deep(100.0, 98.5, 0.0).is_empty());
    assert_eq!(b.deep(100.0, 98.5, 2.0), vec![square]);
    assert!(b.deep(100.0, 97.5, 2.0).is_empty());
}

#[test]
fn t5_flip_and_non_invertible_transforms() {
    let mut b = Builder::new();
    let flipped = b.add(
        None,
        NodeKind::Shape(filled(rectangle(), 10.0, 10.0)),
        Affine::translate((100.0, 0.0)) * Affine::scale_non_uniform(-1.0, 1.0),
    );
    assert_eq!(b.deep(95.0, 5.0, 0.0), vec![flipped]);
    assert!(b.deep(105.0, 5.0, 0.0).is_empty());

    let mut b = Builder::new();
    let flat = b.add(
        None,
        NodeKind::Shape(filled(rectangle(), 10.0, 10.0)),
        Affine::scale_non_uniform(1.0, 0.0),
    );
    assert!(
        b.deep(5.0, 0.0, 5.0).is_empty(),
        "{flat:?} is not invertible"
    );
}

// T-6: hidden and locked nodes are transparent, with their subtrees.
#[test]
fn t6_hidden_and_locked_nodes_pass_hits_through() {
    let mut b = Builder::new();
    let below = b.rect(None, 0.0, 0.0, 100.0, 100.0);
    let hidden = b.node(
        None,
        NodeKind::Shape(filled(rectangle(), 100.0, 100.0)),
        Affine::IDENTITY,
    );
    b.push(hidden.with_visible(false));
    let locked = b.node(
        None,
        NodeKind::Shape(filled(rectangle(), 100.0, 100.0)),
        Affine::IDENTITY,
    );
    b.push(locked.with_locked(true));
    assert_eq!(b.deep(50.0, 50.0, 0.0), vec![below]);

    let locked_group = b.node(None, NodeKind::Group(GroupData::new()), Affine::IDENTITY);
    let locked_group = b.push(locked_group.with_locked(true));
    let hidden_group = b.node(None, NodeKind::Group(GroupData::new()), Affine::IDENTITY);
    let hidden_group = b.push(hidden_group.with_visible(false));
    b.rect(Some(locked_group), 0.0, 0.0, 100.0, 100.0);
    b.rect(Some(hidden_group), 0.0, 0.0, 100.0, 100.0);
    assert_eq!(b.deep(50.0, 50.0, 0.0), vec![below]);
    assert_eq!(b.hits(50.0, 50.0, 0.0, HitScope::Top), vec![below]);
}

// T-7: artboards and clipping.
#[test]
fn t7_clipping_artboard_hides_content_outside_it() {
    let mut b = Builder::new();
    let clipping = b.artboard(100.0, true, Affine::IDENTITY);
    let inside = b.rect(Some(clipping), 80.0, 80.0, 50.0, 50.0);
    assert_eq!(b.deep(90.0, 90.0, 0.0), vec![inside, clipping]);
    assert!(b.deep(110.0, 110.0, 0.0).is_empty());
    // The tolerance reaches the artboard, but does not extend the clip.
    assert_eq!(b.deep(101.0, 90.0, 2.0), vec![clipping]);
}

#[test]
fn t7_non_clipping_artboard_leaves_content_hittable() {
    let mut b = Builder::new();
    let open = b.artboard(100.0, false, Affine::translate((500.0, 0.0)));
    let child = b.rect(Some(open), 80.0, 80.0, 50.0, 50.0);
    assert_eq!(b.deep(620.0, 120.0, 0.0), vec![child]);
    assert_eq!(b.deep(590.0, 90.0, 0.0), vec![child, open]);
    assert_eq!(b.deep(550.0, 50.0, 0.0), vec![open]);
}

// T-8: ordering front to back and deduplication.
#[test]
fn t8_results_are_ordered_front_to_back() {
    let mut b = Builder::new();
    let artboard = b.artboard(1000.0, true, Affine::IDENTITY);
    let back = b.rect(Some(artboard), 0.0, 0.0, 100.0, 100.0);
    let group = b.group(Some(artboard), Affine::IDENTITY);
    let group_back = b.rect(Some(group), 10.0, 10.0, 100.0, 100.0);
    let group_front = b.rect(Some(group), 20.0, 20.0, 100.0, 100.0);
    let front = b.rect(Some(artboard), 30.0, 30.0, 100.0, 100.0);
    let above = b.rect(None, 40.0, 40.0, 100.0, 100.0);
    assert_eq!(
        b.deep(50.0, 50.0, 0.0),
        vec![above, front, group_front, group_back, back, artboard]
    );
    assert_eq!(
        b.hits(50.0, 50.0, 0.0, HitScope::Top),
        vec![above, front, group, back, artboard],
        "the group is reported once, where its frontmost hit is"
    );
}

// T-9: scopes.
#[test]
fn t9_scopes_top_within_and_deep() {
    let mut b = Builder::new();
    let artboard = b.artboard(1000.0, true, Affine::IDENTITY);
    let outer = b.group(Some(artboard), Affine::IDENTITY);
    let inner = b.group(Some(outer), Affine::IDENTITY);
    let leaf = b.rect(Some(inner), 0.0, 0.0, 10.0, 10.0);
    let loose = b.group(None, Affine::translate((2000.0, 0.0)));
    let loose_leaf = b.rect(Some(loose), 0.0, 0.0, 10.0, 10.0);
    let sibling = b.rect(Some(artboard), 500.0, 500.0, 10.0, 10.0);

    assert_eq!(b.hits(5.0, 5.0, 0.0, HitScope::Top), vec![outer, artboard]);
    assert_eq!(b.hits(2005.0, 5.0, 0.0, HitScope::Top), vec![loose]);
    assert_eq!(b.hits(5.0, 5.0, 0.0, HitScope::Deep), vec![leaf, artboard]);
    assert_eq!(
        b.hits(5.0, 5.0, 0.0, HitScope::Within(outer)),
        vec![inner, artboard]
    );
    assert_eq!(
        b.hits(5.0, 5.0, 0.0, HitScope::Within(inner)),
        vec![leaf, artboard]
    );
    // Outside the container, as Top.
    assert_eq!(
        b.hits(505.0, 505.0, 0.0, HitScope::Within(inner)),
        vec![sibling, artboard]
    );
    assert_eq!(
        b.hits(2005.0, 5.0, 0.0, HitScope::Within(inner)),
        vec![loose]
    );
    assert_eq!(
        b.hits(2005.0, 5.0, 0.0, HitScope::Within(loose)),
        vec![loose_leaf]
    );
    // A missing container behaves as Top.
    assert_eq!(
        b.hits(5.0, 5.0, 0.0, HitScope::Within(NodeId::from_raw(9999))),
        vec![outer, artboard]
    );
    // Within the artboard: its direct children.
    assert_eq!(
        b.hits(5.0, 5.0, 0.0, HitScope::Within(artboard)),
        vec![outer, artboard]
    );
}

#[test]
fn t9_empty_and_all_hidden_groups_are_never_hit() {
    let mut b = Builder::new();
    b.group(None, Affine::IDENTITY);
    let all_hidden = b.group(None, Affine::IDENTITY);
    let child = b.node(
        Some(all_hidden),
        NodeKind::Shape(filled(rectangle(), 10.0, 10.0)),
        Affine::IDENTITY,
    );
    b.push(child.with_visible(false));
    assert!(b.hits(0.0, 0.0, 100.0, HitScope::Top).is_empty());
}

// T-10: screen tolerance.
#[test]
fn t10_tolerance_from_screen() {
    assert!((tolerance_from_screen(4.0, 1.0) - 4.0).abs() < 1e-12);
    assert!((tolerance_from_screen(4.0, 2.0) - 2.0).abs() < 1e-12);
    assert!((tolerance_from_screen(4.0, 0.1) - 40.0).abs() < 1e-9);
    for (pixels, zoom) in [
        (4.0, 0.0),
        (4.0, -1.0),
        (4.0, f64::NAN),
        (4.0, f64::INFINITY),
        (f64::NAN, 1.0),
        (f64::INFINITY, 1.0),
        (-4.0, 1.0),
        (4.0, f64::MIN_POSITIVE),
    ] {
        assert_eq!(
            tolerance_from_screen(pixels, zoom),
            0.0,
            "{pixels} / {zoom}"
        );
    }
}

#[test]
fn t10_invalid_tolerances_count_as_zero() {
    let mut b = Builder::new();
    let rect = b.rect(None, 0.0, 0.0, 10.0, 10.0);
    for tolerance in [-5.0, f64::NAN, f64::INFINITY] {
        assert!(b.deep(11.0, 5.0, tolerance).is_empty(), "{tolerance}");
        assert_eq!(b.deep(5.0, 5.0, tolerance), vec![rect], "{tolerance}");
    }
}

// T-13: invalid input and corrupt trees.
#[test]
fn t13_unknown_page_and_non_finite_points_give_nothing() {
    let mut b = Builder::new();
    b.rect(None, 0.0, 0.0, 10.0, 10.0);
    let options = HitOptions::new(1.0, HitScope::Deep);
    let mut ids = SequentialIds::new();
    let other = PageId::generate(&mut ids);
    assert!(
        b.doc
            .hit_point(other, Point::new(5.0, 5.0), options, &NoTextExtents)
            .is_empty()
    );
    for point in [
        Point::new(f64::NAN, 5.0),
        Point::new(5.0, f64::INFINITY),
        Point::new(f64::NEG_INFINITY, f64::NAN),
    ] {
        assert!(
            b.doc
                .hit_point(b.page, point, options, &NoTextExtents)
                .is_empty()
        );
    }
}

#[test]
fn t13_child_list_cycle_terminates() {
    let mut b = Builder::new();
    let a = b.group(None, Affine::IDENTITY);
    let c = b.add(
        Some(a),
        NodeKind::Group(GroupData::new().with_children(vec![a])),
        Affine::IDENTITY,
    );
    let leaf = b.rect(Some(c), 0.0, 0.0, 10.0, 10.0);
    // `a` lists `c`, and `c` lists `a` and the leaf: the query still returns.
    let hits = b.deep(5.0, 5.0, 0.0);
    assert!(hits.len() <= 1);
    assert!(hits.iter().all(|&id| id == leaf));
}

/// The distance from `point` to the outline, by the general path.
fn outline_distance(outline: &kurbo::BezPath, point: Point) -> f64 {
    outline
        .segments()
        .map(|segment| {
            let d = segment.nearest(point, 1e-9).distance_sq;
            if d.is_finite() {
                d.sqrt()
            } else {
                (segment.start() - point).hypot()
            }
        })
        .fold(f64::INFINITY, f64::min)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(cases(512)))]

    // T-1, T-2: the exact shortcuts for rectangles and ellipses give the
    // outline's answer, away from the outline's curve tolerance of 1e-3.
    #[test]
    fn t1_shortcuts_agree_with_the_outline(
        kind in 0usize..3,
        w in 0.0..300.0f64,
        h in 0.0..300.0f64,
        radii in prop::array::uniform4(0.0..200.0f64),
        filled in any::<bool>(),
        band in 0.0..20.0f64,
        fx in -0.3..1.3f64,
        fy in -0.3..1.3f64,
    ) {
        let geometry = match kind {
            0 => ShapeGeometry::Rectangle { corner_radii: [0.0; 4] },
            1 => ShapeGeometry::Rectangle { corner_radii: radii },
            _ => ShapeGeometry::Ellipse,
        };
        let mut data = ShapeData::new(geometry, Size::new(w, h));
        data = data.with_fill(filled.then_some(Paint::Solid(Color::BLACK)));
        let point = Point::new(fx * w, fy * h);
        let outline = data.outline();
        let distance = outline_distance(&outline, point);
        prop_assume!((distance - band).abs() > 1e-2 && distance > 1e-2);
        let local = Local { point, tolerance: band };
        prop_assert_eq!(shape_hit(&data, &local), outline_hit(&outline, filled, band, point));
    }
}
