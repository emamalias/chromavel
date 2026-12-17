//! Transform math (SPEC-EDT-002 T-20, T-21, and the prototype of open
//! question 1): the selection box, and gestures applied through `Plan::ops`.

use chromavel_core::{
    Affine, BlendMode, CommonPatch, Document, ExtensionMap, NodeId, NodeKind, Op, ParentRef, Point,
    PropPatch, ShapeData, ShapeGeometry, Size, TextBoxMode, TextData, TextExtents, TextStyle, Vec2,
};
use proptest::prelude::*;

use super::*;
use crate::protocol::{Command, NewNode, SessionConfig};
use crate::session::{SequentialHost, Session};

/// Every text node is laid out at this size.
struct FixedText(Size);

impl TextExtents for FixedText {
    fn text_size(&self, _id: NodeId) -> Option<Size> {
        Some(self.0)
    }
}

const TEXT: FixedText = FixedText(Size::new(200.0, 40.0));

struct Fixture {
    session: Session,
    artboard: NodeId,
}

fn fixture() -> Fixture {
    let mut session = Session::new(SessionConfig::default(), Box::new(SequentialHost::new()));
    let artboard = session
        .dispatch(Command::NewDocument {
            name: "Transform".to_owned(),
            page_name: "Page 1".to_owned(),
            artboard_name: "Artboard".to_owned(),
            artboard_size: [1000.0, 1000.0],
            background: None,
        })
        .unwrap()
        .created[0];
    Fixture { session, artboard }
}

fn rectangle(size: Size) -> NodeKind {
    NodeKind::Shape(
        ShapeData::new(
            ShapeGeometry::Rectangle {
                corner_radii: [6.0; 4],
            },
            size,
        )
        .with_stroke(Some(chromavel_core::Stroke::new(
            chromavel_core::Paint::Solid(chromavel_core::Color::BLACK),
            3.0,
        ))),
    )
}

fn common(patch: CommonPatch) -> PropPatch {
    PropPatch {
        common: patch,
        ..PropPatch::default()
    }
}

impl Fixture {
    fn doc(&self) -> &Document {
        self.session.document().unwrap()
    }

    fn insert(&mut self, parent: ParentRef, kind: NodeKind, transform: Affine) -> NodeId {
        self.session
            .dispatch(Command::InsertNode {
                node: NewNode {
                    name: "Node".to_owned(),
                    transform: transform.as_coeffs(),
                    opacity: 1.0,
                    blend_mode: BlendMode::Normal,
                    visible: true,
                    locked: false,
                    kind,
                    extensions: ExtensionMap::new(),
                },
                parent,
                index: None,
            })
            .unwrap()
            .created[0]
    }

    fn rect(&mut self, transform: Affine, size: Size) -> NodeId {
        self.insert(ParentRef::Node(self.artboard), rectangle(size), transform)
    }

    fn group(&mut self, ids: Vec<NodeId>) -> NodeId {
        self.session
            .dispatch(Command::Group {
                ids: Some(ids),
                name: "Group".to_owned(),
            })
            .unwrap()
            .created[0]
    }

    fn set(&mut self, id: NodeId, patch: CommonPatch) {
        self.session
            .dispatch(Command::SetProps {
                ids: Some(vec![id]),
                patch: common(patch),
            })
            .unwrap();
    }

    /// Applies `gesture` to `ids` as the select tool does.
    fn apply(&mut self, ids: &[NodeId], gesture: Affine) {
        let ops = Plan::new(self.doc(), ids, &TEXT).ops(gesture);
        for op in ops {
            let Op::SetProps { id, patch } = op else {
                panic!("transforms only set properties");
            };
            self.session
                .dispatch(Command::SetProps {
                    ids: Some(vec![id]),
                    patch,
                })
                .unwrap();
        }
    }

    fn bounds(&self, id: NodeId) -> OrientedBox {
        node_box(self.doc(), id, &TEXT).unwrap()
    }

    fn shape(&self, id: NodeId) -> ShapeData {
        match self.doc().node(id).unwrap().kind() {
            NodeKind::Shape(shape) => shape.clone(),
            other => panic!("not a shape: {other:?}"),
        }
    }

    fn text(&self, id: NodeId) -> TextData {
        match self.doc().node(id).unwrap().kind() {
            NodeKind::Text(text) => text.clone(),
            other => panic!("not text: {other:?}"),
        }
    }

    fn transform(&self, id: NodeId) -> Affine {
        self.doc().node(id).unwrap().transform()
    }
}

fn assert_close(a: Point, b: Point) {
    assert!((a - b).hypot() < 1e-6, "{a:?} != {b:?}");
}

fn assert_near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} != {b}");
}

/// The node's own axes keep unit length: no scale in its transform (FR-23).
fn assert_unscaled(transform: Affine) {
    let [a, b, c, d, ..] = transform.as_coeffs();
    assert_near(a.hypot(b), 1.0);
    assert_near(c.hypot(d), 1.0);
    assert_near(a * c + b * d, 0.0);
}

/// The three cases of T-20 in one tree: an axis-aligned rectangle, a rotated
/// one, and a rotated one inside a rotated, translated group.
fn three_nodes(fixture: &mut Fixture) -> [NodeId; 3] {
    let axis = fixture.rect(Affine::translate((100.0, 100.0)), Size::new(100.0, 50.0));
    let rotated = fixture.rect(
        Affine::translate((400.0, 100.0)) * Affine::rotate(30f64.to_radians()),
        Size::new(80.0, 40.0),
    );
    let inner = fixture.rect(
        Affine::translate((20.0, 10.0)) * Affine::rotate(-15f64.to_radians()),
        Size::new(60.0, 30.0),
    );
    let other = fixture.rect(Affine::translate((120.0, 80.0)), Size::new(10.0, 10.0));
    let group = fixture.group(vec![inner, other]);
    fixture.set(
        group,
        CommonPatch {
            transform: Some(Affine::translate((300.0, 500.0)) * Affine::rotate(45f64.to_radians())),
            ..CommonPatch::default()
        },
    );
    [axis, rotated, inner]
}

#[test]
fn t20_move_translates_and_keeps_size() {
    let mut fixture = fixture();
    let nodes = three_nodes(&mut fixture);
    for id in nodes {
        let before = fixture.bounds(id);
        let size = fixture.shape(id).size();
        fixture.apply(&[id], Affine::translate((12.5, -7.0)));
        let after = fixture.bounds(id);
        for (a, b) in before.corners().iter().zip(after.corners()) {
            assert_close(*a + Vec2::new(12.5, -7.0), b);
        }
        assert_eq!(fixture.shape(id).size(), size);
    }
}

#[test]
fn t20_each_handle_keeps_its_opposite_fixed_on_axis_aligned_rotated_and_nested_nodes() {
    for handle in Handle::ALL {
        let mut fixture = fixture();
        let nodes = three_nodes(&mut fixture);
        for id in nodes {
            let before = fixture.bounds(id);
            let stroke = fixture.shape(id).stroke().cloned();
            let geometry = fixture.shape(id).geometry();
            let (x, y) = handle.axes();
            let (sx, sy) = (if x { 1.5 } else { 1.0 }, if y { 0.75 } else { 1.0 });
            let anchor = handle.opposite().unit();
            let anchor_box =
                Point::new(anchor.x * before.size.width, anchor.y * before.size.height);
            fixture.apply(&[id], scale_about(&before, anchor_box, sx, sy));
            let after = fixture.bounds(id);
            assert_close(after.at(anchor), before.at(anchor));
            assert_near(after.size.width, before.size.width * sx);
            assert_near(after.size.height, before.size.height * sy);
            assert_near(after.rotation(), before.rotation());
            // FR-23: the size changes, not the scale; strokes and radii stay.
            assert_unscaled(fixture.transform(id));
            assert_eq!(fixture.shape(id).stroke().cloned(), stroke, "{handle:?}");
            assert_eq!(fixture.shape(id).geometry(), geometry, "{handle:?}");
        }
    }
}

#[test]
fn t20_rotation_about_the_center_adds_the_angle() {
    let mut fixture = fixture();
    let nodes = three_nodes(&mut fixture);
    for id in nodes {
        let before = fixture.bounds(id);
        let angle = 20f64.to_radians();
        fixture.apply(&[id], Affine::rotate_about(angle, before.center()));
        let after = fixture.bounds(id);
        assert_close(after.center(), before.center());
        let turned =
            (after.rotation() - before.rotation() - angle).rem_euclid(std::f64::consts::TAU);
        assert!(turned < 1e-6 || std::f64::consts::TAU - turned < 1e-6);
        assert_near(after.size.width, before.size.width);
        assert_near(after.size.height, before.size.height);
    }
}

#[test]
fn t20_rotating_a_multi_selection_orbits_positions_and_adds_rotations() {
    let mut fixture = fixture();
    let a = fixture.rect(Affine::translate((100.0, 100.0)), Size::new(100.0, 100.0));
    let b = fixture.rect(Affine::translate((300.0, 100.0)), Size::new(100.0, 100.0));
    let bounds = selection_box(fixture.doc(), &[a, b], &TEXT).unwrap();
    assert_close(bounds.center(), Point::new(250.0, 150.0));
    fixture.apply(
        &[a, b],
        Affine::rotate_about(90f64.to_radians(), bounds.center()),
    );
    assert_close(fixture.bounds(a).center(), Point::new(250.0, 50.0));
    assert_close(fixture.bounds(b).center(), Point::new(250.0, 250.0));
    assert_near(fixture.bounds(a).rotation(), 90f64.to_radians());
}

#[test]
fn t20_flipping_gives_a_negative_scale_and_a_positive_size() {
    // FR-26: dragging past the anchor.
    let mut fixture = fixture();
    let id = fixture.rect(Affine::translate((100.0, 100.0)), Size::new(100.0, 50.0));
    let before = fixture.bounds(id);
    fixture.apply(&[id], scale_about(&before, Point::ORIGIN, -0.5, 1.0));
    assert!(fixture.transform(id).determinant() < 0.0);
    assert_eq!(fixture.shape(id).size(), Size::new(50.0, 50.0));
    let geometry = fixture
        .doc()
        .visual_bounds(id, &TEXT)
        .unwrap()
        .inflate(-1.5, -1.5);
    assert_close(geometry.origin(), Point::new(50.0, 100.0));
}

#[test]
fn t20_a_group_scales_its_members_positions_and_sizes() {
    let mut fixture = fixture();
    let a = fixture.rect(Affine::translate((100.0, 100.0)), Size::new(100.0, 100.0));
    let b = fixture.rect(Affine::translate((300.0, 300.0)), Size::new(100.0, 100.0));
    let group = fixture.group(vec![a, b]);
    let before = fixture.bounds(group);
    assert_eq!(before.size, Size::new(300.0, 300.0));
    fixture.apply(&[group], scale_about(&before, Point::ORIGIN, 2.0, 0.5));
    assert_eq!(fixture.transform(group), Affine::IDENTITY);
    assert_eq!(fixture.shape(a).size(), Size::new(200.0, 50.0));
    assert_eq!(fixture.shape(b).size(), Size::new(200.0, 50.0));
    assert_close(
        fixture.bounds(b).at(Point::ORIGIN),
        Point::new(500.0, 200.0),
    );
    assert_eq!(fixture.bounds(group).size, Size::new(600.0, 150.0));
}

#[test]
fn t20_rotated_members_under_non_uniform_scaling_stay_undistorted() {
    // Open question 1: the polar fit keeps the member a rectangle, centered
    // where the scaling puts its center.
    let mut fixture = fixture();
    let rotated = fixture.rect(
        Affine::translate((200.0, 200.0)) * Affine::rotate(30f64.to_radians()),
        Size::new(100.0, 40.0),
    );
    let plain = fixture.rect(Affine::translate((500.0, 500.0)), Size::new(50.0, 50.0));
    let ids = [rotated, plain];
    let bounds = selection_box(fixture.doc(), &ids, &TEXT).unwrap();
    assert_near(bounds.rotation(), 0.0);
    let gesture = scale_about(&bounds, Point::ORIGIN, 2.0, 1.0);
    let center = gesture * fixture.bounds(rotated).center();
    fixture.apply(&ids, gesture);
    assert_unscaled(fixture.transform(rotated));
    assert_close(fixture.bounds(rotated).center(), center);
    let size = fixture.shape(rotated).size();
    assert!(size.width > 100.0 && size.height > 40.0, "{size:?}");
    fixture.doc().validate().unwrap();
}

#[test]
fn t20_text_side_handles_change_the_wrap_width_and_corners_the_font_size() {
    // FR-24.
    let mut fixture = fixture();
    let style = TextStyle::new("Inter").with_size(20.0);
    let text = fixture.insert(
        ParentRef::Node(fixture.artboard),
        NodeKind::Text(TextData::new("Hello", style)),
        Affine::translate((100.0, 100.0)),
    );
    let before = fixture.bounds(text);
    fixture.apply(&[text], scale_about(&before, Point::ORIGIN, 1.5, 1.0));
    assert_eq!(
        fixture.text(text).box_mode(),
        TextBoxMode::FixedWidth { width: 300.0 }
    );
    assert_near(fixture.text(text).style().size(), 20.0);
    assert_close(
        fixture.transform(text) * Point::ORIGIN,
        Point::new(100.0, 100.0),
    );
    fixture.apply(&[text], scale_about(&before, Point::ORIGIN, 2.0, 2.0));
    assert_near(fixture.text(text).style().size(), 40.0);
    assert_eq!(
        fixture.text(text).box_mode(),
        TextBoxMode::FixedWidth { width: 600.0 }
    );
    assert_unscaled(fixture.transform(text));
}

#[test]
fn t20_auto_width_text_scaled_proportionally_stays_auto_width() {
    let mut fixture = fixture();
    let text = fixture.insert(
        ParentRef::Node(fixture.artboard),
        NodeKind::Text(TextData::new("Hello", TextStyle::new("Inter"))),
        Affine::IDENTITY,
    );
    let before = fixture.bounds(text);
    fixture.apply(&[text], scale_about(&before, Point::ORIGIN, 0.5, 0.5));
    assert_eq!(fixture.text(text).box_mode(), TextBoxMode::AutoWidth);
    assert_near(fixture.text(text).style().size(), 16.0);
}

#[test]
fn t20_resizing_an_artboard_keeps_its_children_on_the_page() {
    let mut fixture = fixture();
    let child = fixture.rect(Affine::translate((100.0, 100.0)), Size::new(10.0, 10.0));
    let before = fixture.bounds(child);
    let artboard = fixture.artboard;
    let bounds = fixture.bounds(artboard);
    // The west handle: anchored at the east edge.
    fixture.apply(
        &[artboard],
        scale_about(&bounds, Point::new(1000.0, 500.0), 1.2, 1.0),
    );
    match fixture.doc().node(artboard).unwrap().kind() {
        NodeKind::Artboard(data) => assert_eq!(data.size(), Size::new(1200.0, 1000.0)),
        other => panic!("not an artboard: {other:?}"),
    }
    assert_close(
        fixture.transform(artboard) * Point::ORIGIN,
        Point::new(-200.0, 0.0),
    );
    assert_close(
        fixture.bounds(child).at(Point::ORIGIN),
        before.at(Point::ORIGIN),
    );
}

#[test]
fn selection_box_is_aligned_with_a_shared_rotation_else_with_the_page() {
    // FR-22.
    let mut fixture = fixture();
    let turn = Affine::rotate(30f64.to_radians());
    let a = fixture.rect(
        Affine::translate((100.0, 100.0)) * turn,
        Size::new(50.0, 50.0),
    );
    let b = fixture.rect(
        Affine::translate((300.0, 100.0)) * turn,
        Size::new(50.0, 50.0),
    );
    let c = fixture.rect(Affine::translate((100.0, 400.0)), Size::new(50.0, 50.0));
    let doc = fixture.doc();
    let shared = selection_box(doc, &[a, b], &TEXT).unwrap();
    assert_near(shared.rotation(), 30f64.to_radians());
    for id in [a, b] {
        for corner in fixture.bounds(id).corners() {
            let inside = shared.to_box(corner).unwrap();
            assert!(inside.x > -1e-6 && inside.y > -1e-6);
            assert!(inside.x < shared.size.width + 1e-6 && inside.y < shared.size.height + 1e-6);
        }
    }
    let mixed = selection_box(doc, &[a, c], &TEXT).unwrap();
    assert_near(mixed.rotation(), 0.0);
    let single = selection_box(doc, &[c], &TEXT).unwrap();
    assert_eq!(single.size, Size::new(50.0, 50.0));
    assert_eq!(selection_box(doc, &[], &TEXT), None);
}

#[test]
fn locked_and_hidden_nodes_are_not_transformable() {
    // FR-33.
    let mut fixture = fixture();
    let a = fixture.rect(Affine::IDENTITY, Size::new(10.0, 10.0));
    let b = fixture.rect(Affine::IDENTITY, Size::new(10.0, 10.0));
    let c = fixture.rect(Affine::IDENTITY, Size::new(10.0, 10.0));
    fixture.set(
        b,
        CommonPatch {
            locked: Some(true),
            ..CommonPatch::default()
        },
    );
    fixture.set(
        c,
        CommonPatch {
            visible: Some(false),
            ..CommonPatch::default()
        },
    );
    let missing = NodeId::from_raw(999_999);
    assert_eq!(transformable(fixture.doc(), &[a, b, c, missing]), vec![a]);
}

#[test]
fn degenerate_gestures_and_unknown_ids_change_nothing() {
    let mut fixture = fixture();
    let a = fixture.rect(Affine::IDENTITY, Size::new(10.0, 10.0));
    let plan = Plan::new(fixture.doc(), &[a, NodeId::from_raw(999_999)], &TEXT);
    assert!(plan.ops(Affine::scale_non_uniform(0.0, 1.0)).is_empty());
    assert!(plan.ops(Affine::translate((f64::NAN, 0.0))).is_empty());
    assert_eq!(plan.ops(Affine::translate((1.0, 0.0))).len(), 1);
}

// T-21.

/// A random rectangle: its transform, its size, and the transform of a
/// rotated and scaled group around it, if any.
fn arbitrary_node() -> impl Strategy<Value = (Affine, Size, Option<Affine>)> {
    let angle = -std::f64::consts::PI..std::f64::consts::PI;
    let position = (-500.0..500.0_f64, -500.0..500.0_f64);
    let size = (1.0..400.0_f64, 1.0..400.0_f64);
    let group = proptest::option::of((
        -std::f64::consts::PI..std::f64::consts::PI,
        0.25..4.0_f64,
        (-200.0..200.0_f64, -200.0..200.0_f64),
    ));
    (angle, position, size, group).prop_map(|(angle, (x, y), (w, h), group)| {
        (
            Affine::translate((x, y)) * Affine::rotate(angle),
            Size::new(w, h),
            group.map(|(angle, scale, (x, y))| {
                Affine::translate((x, y)) * Affine::rotate(angle) * Affine::scale(scale)
            }),
        )
    })
}

fn build(
    fixture: &mut Fixture,
    (transform, size, group): (Affine, Size, Option<Affine>),
) -> NodeId {
    let id = fixture.rect(transform, size);
    if let Some(group_transform) = group {
        let group = fixture.group(vec![id]);
        fixture.set(
            group,
            CommonPatch {
                transform: Some(group_transform),
                ..CommonPatch::default()
            },
        );
    }
    id
}

fn assert_same_geometry(fixture: &Fixture, id: NodeId, transform: Affine, size: Size) {
    let after = fixture.transform(id).as_coeffs();
    for (a, b) in after.iter().zip(transform.as_coeffs()) {
        assert_near(*a, b);
    }
    let now = fixture.shape(id).size();
    assert_near(now.width, size.width);
    assert_near(now.height, size.height);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn t21_resize_then_inverse_resize_restores_the_geometry(
        node in arbitrary_node(),
        handle in proptest::sample::select(Handle::ALL.to_vec()),
        factors in (0.1..5.0_f64, 0.1..5.0_f64),
        flip in (any::<bool>(), any::<bool>()),
    ) {
        let mut fixture = fixture();
        let id = build(&mut fixture, node);
        let (transform, size) = (fixture.transform(id), fixture.shape(id).size());
        let bounds = fixture.bounds(id);
        let (x, y) = handle.axes();
        let sign = |flip: bool| if flip { -1.0 } else { 1.0 };
        let sx = if x { factors.0 * sign(flip.0) } else { 1.0 };
        let sy = if y { factors.1 * sign(flip.1) } else { 1.0 };
        let anchor = handle.opposite().unit();
        let anchor = Point::new(anchor.x * bounds.size.width, anchor.y * bounds.size.height);
        let gesture = scale_about(&bounds, anchor, sx, sy);
        fixture.apply(&[id], gesture);
        fixture.apply(&[id], gesture.inverse());
        assert_same_geometry(&fixture, id, transform, size);
    }

    #[test]
    fn t21_rotate_then_rotate_back_restores_the_geometry(
        node in arbitrary_node(),
        angle in -std::f64::consts::PI..std::f64::consts::PI,
    ) {
        let mut fixture = fixture();
        let id = build(&mut fixture, node);
        let (transform, size) = (fixture.transform(id), fixture.shape(id).size());
        let center = fixture.bounds(id).center();
        fixture.apply(&[id], Affine::rotate_about(angle, center));
        fixture.apply(&[id], Affine::rotate_about(-angle, center));
        assert_same_geometry(&fixture, id, transform, size);
    }
}

// Open question 1: the prototype that chose the polar fit.

/// The other common approach: keep the direction of the node's transformed
/// horizontal axis and make the vertical one perpendicular to it
/// (Gram–Schmidt), sizing by the projections.
fn keep_axis(original: Affine, moved: Affine, size: Size) -> Option<Fit> {
    let [a, b, c, d, ..] = original.as_coeffs();
    let (lx, ly) = (a.hypot(b), c.hypot(d));
    let [a, b, c, d, ..] = moved.as_coeffs();
    let (nx, ny) = (Vec2::new(a, b) / lx, Vec2::new(c, d) / ly);
    let fx = nx.hypot();
    let ux = nx / fx;
    let sign = if a * d - b * c >= 0.0 { 1.0 } else { -1.0 };
    let uy = Vec2::new(-ux.y, ux.x) * sign;
    let fy = uy.dot(ny);
    let center = Point::new(size.width / 2.0, size.height / 2.0);
    let target = moved * center;
    let (linear_x, linear_y) = (ux * lx, uy * ly);
    let placed = linear_x * (center.x * fx) + linear_y * (center.y * fy);
    (fy > 0.0).then(|| Fit {
        transform: Affine::new([
            linear_x.x,
            linear_x.y,
            linear_y.x,
            linear_y.y,
            target.x - placed.x,
            target.y - placed.y,
        ]),
        factors: (fx, fy),
    })
}

/// The second common approach: the polar decomposition of the node's new
/// linear part N = R · S, keeping R and sizing by the diagonal of S.
fn polar(original: Affine, moved: Affine, size: Size) -> Option<Fit> {
    let [a, b, c, d, ..] = original.as_coeffs();
    let (lx, ly) = (a.hypot(b), c.hypot(d));
    let [a, b, c, d, ..] = moved.as_coeffs();
    let (nx, ny) = (Vec2::new(a, b) / lx, Vec2::new(c, d) / ly);
    let (a, b, c, d) = (nx.x, nx.y, ny.x, ny.y);
    let (rx, ry) = if a * d - b * c >= 0.0 {
        let (sin, cos) = (b - c).atan2(a + d).sin_cos();
        (Vec2::new(cos, sin), Vec2::new(-sin, cos))
    } else {
        let (sin, cos) = (b + c).atan2(a - d).sin_cos();
        (Vec2::new(cos, sin), Vec2::new(sin, -cos))
    };
    let (fx, fy) = (rx.dot(nx), ry.dot(ny));
    let center = Point::new(size.width / 2.0, size.height / 2.0);
    let target = moved * center;
    let (linear_x, linear_y) = (rx * lx, ry * ly);
    let placed = linear_x * (center.x * fx) + linear_y * (center.y * fy);
    (fx > 0.0 && fy > 0.0).then(|| Fit {
        transform: Affine::new([
            linear_x.x,
            linear_x.y,
            linear_y.x,
            linear_y.y,
            target.x - placed.x,
            target.y - placed.y,
        ]),
        factors: (fx, fy),
    })
}

/// The root mean square distance between a fitted rectangle's corners and
/// the exact, sheared image of the original rectangle's corners.
fn corner_error(moved: Affine, size: Size, fitted: &Fit) -> f64 {
    let scaled = Size::new(
        size.width * fitted.factors.0,
        size.height * fitted.factors.1,
    );
    let squares: f64 = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]
        .iter()
        .map(|&(u, v)| {
            let exact = moved * Point::new(u * size.width, v * size.height);
            let fit = fitted.transform * Point::new(u * scaled.width, v * scaled.height);
            (exact - fit).hypot2()
        })
        .sum();
    (squares / 4.0).sqrt()
}

/// The page corners of a fitted rectangle, as a set: independent of which
/// corner the node's own space calls its origin.
fn page_corners(fitted: &Fit, size: Size) -> Vec<(i64, i64)> {
    let scaled = Size::new(
        size.width * fitted.factors.0,
        size.height * fitted.factors.1,
    );
    let mut corners: Vec<(i64, i64)> = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]
        .iter()
        .map(|&(u, v)| {
            let p = fitted.transform * Point::new(u * scaled.width, v * scaled.height);
            #[expect(clippy::cast_possible_truncation, reason = "test rounding")]
            ((p.x * 1e6).round() as i64, (p.y * 1e6).round() as i64)
        })
        .collect();
    corners.sort_unstable();
    corners
}

#[test]
fn oq1_the_least_squares_fit_beats_polar_decomposition_and_keeping_the_axis() {
    // Rotated members of a multi-selection under the non-uniform scalings of
    // side and corner handles. Measure 1: the root mean square distance of
    // the fitted corners from where the exact (sheared) scaling puts them.
    let size = Size::new(100.0, 40.0);
    let (mut chosen, mut by_polar, mut by_axis) = (Vec::new(), Vec::new(), Vec::new());
    for degrees in (5..90).step_by(5) {
        let original = Affine::rotate(f64::from(degrees).to_radians());
        for (sx, sy) in [(2.0, 1.0), (1.0, 3.0), (0.5, 1.0), (3.0, 1.5), (1.0, 0.25)] {
            let moved = Affine::scale_non_uniform(sx, sy) * original;
            let best = corner_error(moved, size, &fit(original, moved, size).unwrap());
            let p = corner_error(moved, size, &polar(original, moved, size).unwrap());
            let k = corner_error(moved, size, &keep_axis(original, moved, size).unwrap());
            assert!(
                best <= p + 1e-9 && best <= k + 1e-9,
                "{degrees}° ({sx}, {sy})"
            );
            chosen.push(best);
            by_polar.push(p);
            by_axis.push(k);
        }
    }
    let mean = |errors: &[f64]| {
        errors.iter().sum::<f64>() / f64::from(u32::try_from(errors.len()).unwrap())
    };
    eprintln!(
        "oq1: RMS corner error, mean of 85 cases (100 × 40 box, page units): \
         least squares {:.2}, polar decomposition {:.2}, keep axis {:.2}",
        mean(&chosen),
        mean(&by_polar),
        mean(&by_axis),
    );
    // Measure 2: the same rectangle described by other axes (40 × 100 turned a
    // further 90°) must end the same. The least-squares fit does; keeping the
    // horizontal axis does not.
    let original = Affine::rotate(30f64.to_radians());
    let turned = original * Affine::translate((100.0, 0.0)) * Affine::rotate(90f64.to_radians());
    let tall = Size::new(40.0, 100.0);
    let scaling = Affine::scale_non_uniform(2.0, 1.0);
    let wide_fit = fit(original, scaling * original, size).unwrap();
    let tall_fit = fit(turned, scaling * turned, tall).unwrap();
    assert_eq!(page_corners(&wide_fit, size), page_corners(&tall_fit, tall));
    let wide_axis = keep_axis(original, scaling * original, size).unwrap();
    let tall_axis = keep_axis(turned, scaling * turned, tall).unwrap();
    assert_ne!(
        page_corners(&wide_axis, size),
        page_corners(&tall_axis, tall)
    );
}
