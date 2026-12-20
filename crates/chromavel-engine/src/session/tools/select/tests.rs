//! The select tool's transforms through the session's input (SPEC-EDT-002
//! M3.4): moving (T-22), the handles' visibility and hit testing (FR-34), and
//! the cursors (section 8).

use chromavel_core::{
    Affine, BlendMode, Document, ExtensionMap, NodeId, NodeKind, ParentRef, Point, ShapeData,
    ShapeGeometry, Size, TextData, TextExtents, TextStyle,
};

use super::*;
use crate::protocol::{
    Command, InputEvent, Modifiers, NewNode, PointerButton, PointerType, SelectMode, SessionConfig,
};
use crate::render::Viewport;
use crate::session::{SequentialHost, Session};

struct Fixture {
    session: Session,
    artboard: NodeId,
    time: f64,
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
    session.set_viewport(Viewport::new(Point::ORIGIN, 1.0));
    Fixture {
        session,
        artboard,
        time: 0.0,
    }
}

fn mods(shift: bool, alt: bool) -> Modifiers {
    Modifiers {
        shift,
        alt,
        command: false,
    }
}

fn square(size: f64) -> NodeKind {
    NodeKind::Shape(ShapeData::new(
        ShapeGeometry::Rectangle {
            corner_radii: [0.0; 4],
        },
        Size::new(size, size),
    ))
}

impl Fixture {
    fn doc(&self) -> &Document {
        self.session.document().unwrap()
    }

    fn insert(&mut self, kind: NodeKind, transform: Affine, locked: bool) -> NodeId {
        self.session
            .dispatch(Command::InsertNode {
                node: NewNode {
                    name: "Node".to_owned(),
                    transform: transform.as_coeffs(),
                    opacity: 1.0,
                    blend_mode: BlendMode::Normal,
                    visible: true,
                    locked,
                    kind,
                    extensions: ExtensionMap::new(),
                },
                parent: ParentRef::Node(self.artboard),
                index: None,
            })
            .unwrap()
            .created[0]
    }

    /// A 100 × 100 rectangle at `(x, y)`.
    fn rect(&mut self, x: f64, y: f64) -> NodeId {
        self.insert(square(100.0), Affine::translate((x, y)), false)
    }

    fn sized(&mut self, x: f64, y: f64, size: Size) -> NodeId {
        let kind = NodeKind::Shape(ShapeData::new(
            ShapeGeometry::Rectangle {
                corner_radii: [0.0; 4],
            },
            size,
        ));
        self.insert(kind, Affine::translate((x, y)), false)
    }

    fn select(&mut self, ids: &[NodeId]) {
        self.session
            .dispatch(Command::Select {
                ids: ids.to_vec(),
                mode: SelectMode::Replace,
            })
            .unwrap();
    }

    fn selection(&self) -> Vec<NodeId> {
        self.session.selection().to_vec()
    }

    fn origin(&self, id: NodeId) -> Point {
        self.doc().node(id).unwrap().transform() * Point::ORIGIN
    }

    fn input(&mut self, event: InputEvent) {
        self.time += 16.0;
        self.session.handle_input_at(event, Some(self.time));
    }

    fn down(&mut self, at: [f64; 2], modifiers: Modifiers) {
        self.time += 1000.0;
        self.input(InputEvent::PointerDown {
            pointer_id: 1,
            position: at,
            button: PointerButton::Primary,
            buttons: 1,
            modifiers,
            pointer_type: PointerType::Mouse,
            pressure: None,
            ruler: None,
        });
    }

    fn move_to(&mut self, at: [f64; 2], modifiers: Modifiers, buttons: u16) {
        self.input(InputEvent::PointerMove {
            pointer_id: 1,
            position: at,
            buttons,
            modifiers,
            pointer_type: PointerType::Mouse,
            pressure: None,
            coalesced: Vec::new(),
        });
    }

    fn up(&mut self, at: [f64; 2], modifiers: Modifiers) {
        self.input(InputEvent::PointerUp {
            pointer_id: 1,
            position: at,
            button: PointerButton::Primary,
            buttons: 0,
            modifiers,
            pointer_type: PointerType::Mouse,
        });
    }

    /// Presses at `from`, drags through the midpoint to `to`, and releases
    /// unless `release` is false.
    fn drag(&mut self, from: [f64; 2], to: [f64; 2], modifiers: Modifiers, release: bool) {
        self.down(from, modifiers);
        let middle = [(from[0] + to[0]) / 2.0, (from[1] + to[1]) / 2.0];
        self.move_to(middle, modifiers, 1);
        self.move_to(to, modifiers, 1);
        if release {
            self.up(to, modifiers);
        }
    }

    fn hover(&mut self, at: [f64; 2]) -> Cursor {
        self.move_to(at, Modifiers::default(), 0);
        self.session.tool_state().cursor
    }

    fn key(&mut self, key: &str, code: &str, modifiers: Modifiers) {
        self.input(InputEvent::KeyDown {
            key: key.to_owned(),
            code: code.to_owned(),
            modifiers,
            repeat: false,
        });
    }

    fn undo_steps(&self) -> usize {
        self.session.history().undo_transactions().count()
    }

    fn handles(&self) -> usize {
        self.session
            .overlay()
            .items
            .iter()
            .filter(|item| {
                matches!(item, OverlayItem::Rect { fill: Some(fill), .. }
                    if *fill == Color::WHITE)
            })
            .count()
    }
}

fn assert_at(actual: Point, x: f64, y: f64) {
    assert!(
        (actual - Point::new(x, y)).hypot() < 1e-9,
        "{actual:?} != ({x}, {y})"
    );
}

// T-22: moving.

#[test]
fn t22_dragging_a_node_moves_it_by_the_page_delta_as_one_step() {
    let mut f = fixture();
    let a = f.rect(100.0, 100.0);
    f.select(&[]);
    let steps = f.undo_steps();
    f.drag([150.0, 150.0], [180.0, 170.0], Modifiers::default(), true);
    assert_eq!(f.selection(), vec![a], "the press selected it");
    assert_at(f.origin(a), 130.0, 120.0);
    assert_eq!(f.undo_steps(), steps + 1, "one undo step");
    // At 200 %, a screen delta is half as far on the page.
    f.session.set_viewport(Viewport::new(Point::ORIGIN, 2.0));
    f.drag([300.0, 300.0], [340.0, 300.0], Modifiers::default(), true);
    assert_at(f.origin(a), 150.0, 120.0);
    f.session.dispatch(Command::Undo).unwrap();
    assert_at(f.origin(a), 130.0, 120.0);
}

#[test]
fn t22_dragging_moves_the_whole_selection_and_shift_adds_first() {
    let mut f = fixture();
    let a = f.rect(100.0, 100.0);
    let b = f.rect(300.0, 100.0);
    let c = f.rect(500.0, 100.0);
    f.select(&[a, b]);
    f.drag([150.0, 150.0], [160.0, 160.0], Modifiers::default(), true);
    assert_at(f.origin(a), 110.0, 110.0);
    assert_at(f.origin(b), 310.0, 110.0);
    // Without Shift, a drag on an unselected node replaces the selection.
    f.drag([550.0, 150.0], [560.0, 150.0], Modifiers::default(), true);
    assert_eq!(f.selection(), vec![c]);
    assert_at(f.origin(c), 510.0, 100.0);
    assert_at(f.origin(a), 110.0, 110.0);
    // With Shift, it adds the node, and everything moves.
    f.drag([160.0, 160.0], [160.0, 260.0], mods(true, false), true);
    assert_eq!(f.selection(), vec![a, c]);
    assert_at(f.origin(a), 110.0, 210.0);
    assert_at(f.origin(c), 510.0, 200.0);
}

#[test]
fn t22_shift_constrains_to_horizontal_vertical_or_diagonal() {
    let mut f = fixture();
    let a = f.rect(100.0, 100.0);
    f.drag([150.0, 150.0], [180.0, 160.0], mods(true, false), true);
    assert_at(f.origin(a), 130.0, 100.0);
    f.drag([150.0, 150.0], [148.0, 190.0], mods(true, false), true);
    assert_at(f.origin(a), 130.0, 140.0);
    f.drag([150.0, 150.0], [170.0, 172.0], mods(true, false), true);
    assert_at(f.origin(a), 151.0, 161.0);
    // Shift pressed during the drag constrains from then on.
    f.drag([200.0, 200.0], [230.0, 205.0], Modifiers::default(), false);
    assert_at(f.origin(a), 181.0, 166.0);
    f.key("Shift", "ShiftLeft", mods(true, false));
    assert_at(f.origin(a), 181.0, 161.0);
    f.up([230.0, 205.0], mods(true, false));
    assert_at(f.origin(a), 181.0, 161.0);
}

#[test]
fn t22_alt_drag_moves_copies_and_leaves_the_originals() {
    let mut f = fixture();
    let a = f.rect(100.0, 100.0);
    let b = f.rect(300.0, 100.0);
    f.select(&[a, b]);
    let steps = f.undo_steps();
    let count = f.doc().node_count();
    f.drag([150.0, 150.0], [150.0, 250.0], mods(false, true), true);
    assert_eq!(f.doc().node_count(), count + 2);
    assert_at(f.origin(a), 100.0, 100.0);
    assert_at(f.origin(b), 300.0, 100.0);
    let copies = f.selection();
    assert_eq!(copies.len(), 2);
    assert!(!copies.contains(&a) && !copies.contains(&b));
    assert_at(f.origin(copies[0]), 100.0, 200.0);
    assert_at(f.origin(copies[1]), 300.0, 200.0);
    assert_eq!(f.undo_steps(), steps + 1, "duplicate and move: one step");
    f.session.dispatch(Command::Undo).unwrap();
    assert_eq!(f.doc().node_count(), count);
    assert_eq!(f.selection(), vec![a, b]);
}

#[test]
fn t22_alt_drag_on_an_unselected_node_duplicates_that_node() {
    let mut f = fixture();
    let a = f.rect(100.0, 100.0);
    let b = f.rect(300.0, 100.0);
    f.select(&[b]);
    f.drag([150.0, 150.0], [150.0, 180.0], mods(false, true), true);
    let [copy] = f.selection()[..] else {
        panic!("one copy: {:?}", f.selection());
    };
    assert_at(f.origin(copy), 100.0, 130.0);
    assert_at(f.origin(a), 100.0, 100.0);
    assert_at(f.origin(b), 300.0, 100.0);
}

#[test]
fn t22_escape_and_pointer_cancel_revert_the_move() {
    let mut f = fixture();
    let a = f.rect(100.0, 100.0);
    f.select(&[a]);
    let steps = f.undo_steps();
    f.drag([150.0, 150.0], [250.0, 250.0], Modifiers::default(), false);
    assert_at(f.origin(a), 200.0, 200.0);
    f.key("Escape", "Escape", Modifiers::default());
    assert_at(f.origin(a), 100.0, 100.0);
    f.up([250.0, 250.0], Modifiers::default());
    assert_at(f.origin(a), 100.0, 100.0);
    let count = f.doc().node_count();
    f.drag([150.0, 150.0], [250.0, 250.0], mods(false, true), false);
    assert_eq!(f.doc().node_count(), count + 1);
    f.session
        .handle_input(InputEvent::PointerCancel { pointer_id: 1 });
    assert_eq!(f.doc().node_count(), count, "the copy is gone");
    assert_eq!(f.selection(), vec![a]);
    assert_eq!(f.undo_steps(), steps);
}

#[test]
fn t22_locked_nodes_and_read_only_sessions_do_not_move() {
    let mut f = fixture();
    let a = f.rect(100.0, 100.0);
    let locked = f.insert(square(50.0), Affine::translate((300.0, 100.0)), true);
    f.select(&[a, locked]);
    assert_eq!(f.handles(), 0, "no handles while a node cannot transform");
    f.drag([150.0, 150.0], [170.0, 150.0], Modifiers::default(), true);
    assert_at(f.origin(a), 120.0, 100.0);
    assert_at(f.origin(locked), 300.0, 100.0);
    f.session.config.read_only = true;
    f.select(&[a]);
    assert_eq!(f.handles(), 0);
    f.drag([150.0, 150.0], [190.0, 150.0], Modifiers::default(), true);
    assert_at(f.origin(a), 120.0, 100.0);
    assert_eq!(f.selection(), vec![a]);
}

// FR-34: handles.

#[test]
fn handles_hide_by_axis_on_small_selections_and_text() {
    let mut f = fixture();
    let a = f.sized(100.0, 100.0, Size::new(20.0, 40.0));
    f.select(&[a]);
    assert_eq!(f.handles(), 6, "too narrow for the side handles");
    f.session.set_viewport(Viewport::new(Point::ORIGIN, 2.0));
    assert_eq!(f.handles(), 8, "40 × 80 px at 200 %");
    f.session.set_viewport(Viewport::new(Point::ORIGIN, 0.25));
    assert_eq!(f.handles(), 0, "5 px wide: only moving");
    f.session.set_viewport(Viewport::new(Point::ORIGIN, 1.0));
    let text = f.insert(
        NodeKind::Text(TextData::new("Hello", TextStyle::new("Inter"))),
        Affine::translate((300.0, 300.0)),
        false,
    );
    f.select(&[text]);
    let laid_out = f
        .session
        .typesetter()
        .extents(f.doc())
        .text_size(text)
        .is_some_and(|size| size.width >= 24.0 && size.height >= 24.0);
    if laid_out {
        assert_eq!(f.handles(), 6, "text has no top and bottom handles");
    }
    let line = f.insert(
        NodeKind::Shape(ShapeData::new(ShapeGeometry::Line, Size::new(200.0, 0.0))),
        Affine::translate((100.0, 600.0)),
        false,
    );
    f.select(&[line]);
    assert_eq!(f.handles(), 2, "a level line keeps its end handles");
}

#[test]
fn pressing_a_handle_keeps_the_selection() {
    let mut f = fixture();
    let a = f.rect(100.0, 100.0);
    let b = f.rect(150.0, 150.0);
    f.select(&[a]);
    // The bottom right handle of a, over b.
    f.down([200.0, 200.0], Modifiers::default());
    f.up([200.0, 200.0], Modifiers::default());
    assert_eq!(f.selection(), vec![a]);
    // Further in, b is clicked as usual.
    f.down([210.0, 230.0], Modifiers::default());
    f.up([210.0, 230.0], Modifiers::default());
    assert_eq!(f.selection(), vec![b]);
}

// Section 8: cursors.

#[test]
fn cursors_follow_handles_rotation_zones_and_selected_nodes() {
    let mut f = fixture();
    let a = f.rect(100.0, 100.0);
    f.rect(400.0, 100.0);
    f.select(&[a]);
    assert_eq!(f.hover([150.0, 150.0]), Cursor::Move);
    assert_eq!(f.hover([450.0, 150.0]), Cursor::Default, "not selected");
    assert_eq!(f.hover([200.0, 150.0]), Cursor::EwResize);
    assert_eq!(f.hover([150.0, 100.0]), Cursor::NsResize);
    assert_eq!(f.hover([200.0, 200.0]), Cursor::NwseResize);
    assert_eq!(f.hover([100.0, 200.0]), Cursor::NeswResize);
    assert_eq!(f.hover([210.0, 210.0]), Cursor::Rotate);
    assert_eq!(f.hover([190.0, 190.0]), Cursor::Move, "inside the box");
    assert_eq!(f.hover([230.0, 230.0]), Cursor::Default, "beyond the zone");
    // Turned by 45°, the east handle points down and to the right.
    let turned = f.insert(
        square(100.0),
        Affine::translate((600.0, 500.0)) * Affine::rotate(45f64.to_radians()),
        false,
    );
    f.select(&[turned]);
    let east = transform::node_box(f.doc(), turned, &chromavel_core::NoTextExtents)
        .unwrap()
        .at(Point::new(1.0, 0.5));
    assert_eq!(f.hover([east.x, east.y]), Cursor::NwseResize);
    // The move cursor while moving.
    f.down([600.0, 540.0], Modifiers::default());
    f.move_to([620.0, 540.0], Modifiers::default(), 1);
    assert_eq!(f.session.tool_state().cursor, Cursor::Move);
}

#[test]
fn constrain_picks_the_nearest_direction() {
    assert_eq!(constrain(Vec2::new(10.0, 1.0)), Vec2::new(10.0, 0.0));
    assert_eq!(constrain(Vec2::new(-1.0, -10.0)), Vec2::new(0.0, -10.0));
    let diagonal = constrain(Vec2::new(10.0, -9.0));
    assert!((diagonal.x + diagonal.y).abs() < 1e-9 && (diagonal.x - 9.5).abs() < 1e-9);
}

// T-22: resizing and rotating.

impl Fixture {
    /// The node's oriented box, with the session's text extents.
    fn node_box(&self, id: NodeId) -> transform::OrientedBox {
        let doc = self.doc();
        transform::node_box(doc, id, &self.session.typesetter().extents(doc)).unwrap()
    }

    fn size(&self, id: NodeId) -> Size {
        self.node_box(id).size
    }

    /// The node's rotation in degrees.
    fn degrees(&self, id: NodeId) -> f64 {
        let [a, b, ..] = self.doc().node(id).unwrap().transform().as_coeffs();
        b.atan2(a).to_degrees()
    }

    fn text(&self, id: NodeId) -> TextData {
        match self.doc().node(id).unwrap().kind() {
            NodeKind::Text(text) => text.clone(),
            other => panic!("not text: {other:?}"),
        }
    }
}

fn assert_size(actual: Size, width: f64, height: f64) {
    assert!(
        (actual.width - width).abs() < 1e-9 && (actual.height - height).abs() < 1e-9,
        "{actual:?} != {width} × {height}"
    );
}

fn fixed_width(text: &TextData) -> f64 {
    match text.box_mode() {
        chromavel_core::TextBoxMode::FixedWidth { width } => width,
        other => panic!("not a fixed width: {other:?}"),
    }
}

fn assert_near(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < 1e-9, "{actual} != {expected}");
}

#[test]
fn t22_each_handle_resizes_from_the_opposite_one() {
    let mut f = fixture();
    let a = f.rect(100.0, 100.0);
    f.select(&[a]);
    let steps = f.undo_steps();
    // The bottom right corner.
    f.drag([200.0, 200.0], [250.0, 220.0], Modifiers::default(), true);
    assert_at(f.origin(a), 100.0, 100.0);
    assert_size(f.size(a), 150.0, 120.0);
    assert_eq!(f.undo_steps(), steps + 1, "one undo step");
    // The top left corner moves the origin.
    f.drag([100.0, 100.0], [80.0, 90.0], Modifiers::default(), true);
    assert_at(f.origin(a), 80.0, 90.0);
    assert_size(f.size(a), 170.0, 130.0);
    // An edge changes one axis, wherever the pointer is along the other.
    f.drag([250.0, 155.0], [300.0, 400.0], Modifiers::default(), true);
    assert_at(f.origin(a), 80.0, 90.0);
    assert_size(f.size(a), 220.0, 130.0);
    f.drag([190.0, 90.0], [0.0, 60.0], Modifiers::default(), true);
    assert_at(f.origin(a), 80.0, 60.0);
    assert_size(f.size(a), 220.0, 160.0);
    // Undo steps back one resize at a time.
    f.session.dispatch(Command::Undo).unwrap();
    assert_size(f.size(a), 220.0, 130.0);
}

#[test]
fn t22_shift_is_proportional_and_alt_resizes_from_the_center() {
    let mut f = fixture();
    let a = f.rect(100.0, 100.0);
    f.select(&[a]);
    // Shift: the larger factor on both axes.
    f.drag([200.0, 200.0], [300.0, 220.0], mods(true, false), true);
    assert_at(f.origin(a), 100.0, 100.0);
    assert_size(f.size(a), 200.0, 200.0);
    // Shift on an edge: the other axis follows, about its center line.
    f.drag([300.0, 200.0], [200.0, 200.0], mods(true, false), true);
    assert_at(f.origin(a), 100.0, 150.0);
    assert_size(f.size(a), 100.0, 100.0);
    // Alt: about the center.
    let b = f.rect(500.0, 500.0);
    f.select(&[b]);
    f.drag([600.0, 600.0], [620.0, 610.0], mods(false, true), true);
    assert_at(f.origin(b), 480.0, 490.0);
    assert_size(f.size(b), 140.0, 120.0);
    // Both: proportional about the center.
    let c = f.rect(100.0, 600.0);
    f.select(&[c]);
    f.drag([200.0, 700.0], [220.0, 710.0], mods(true, true), true);
    assert_at(f.origin(c), 80.0, 580.0);
    assert_size(f.size(c), 140.0, 140.0);
}

#[test]
fn t22_dragging_past_the_anchor_flips_and_sizes_stay_at_least_one_unit() {
    let mut f = fixture();
    let a = f.rect(100.0, 100.0);
    f.select(&[a]);
    // The east edge dragged past the west one: flipped, 50 wide.
    f.drag([200.0, 150.0], [50.0, 150.0], Modifiers::default(), true);
    let flipped = f.node_box(a);
    assert_size(flipped.size, 50.0, 100.0);
    assert!(flipped.frame.determinant() < 0.0, "mirrored");
    let xs = flipped.corners().map(|corner| corner.x);
    assert_near(xs.iter().copied().fold(f64::INFINITY, f64::min), 50.0);
    assert_near(xs.iter().copied().fold(f64::NEG_INFINITY, f64::max), 100.0);
    // Onto the anchor: one unit, not zero.
    let b = f.rect(500.0, 100.0);
    f.select(&[b]);
    f.drag([600.0, 150.0], [500.0, 150.0], Modifiers::default(), true);
    assert_size(f.size(b), 1.0, 100.0);
    // A corner onto the opposite one: one unit along both axes.
    let c = f.rect(100.0, 700.0);
    f.select(&[c]);
    f.drag([200.0, 800.0], [100.0, 700.0], Modifiers::default(), true);
    assert_size(f.size(c), 1.0, 1.0);
    // A level line keeps its zero height.
    let line = f.insert(
        NodeKind::Shape(ShapeData::new(ShapeGeometry::Line, Size::new(200.0, 0.0))),
        Affine::translate((100.0, 500.0)),
        false,
    );
    f.select(&[line]);
    f.drag([300.0, 500.0], [400.0, 500.0], mods(true, false), true);
    assert_size(f.size(line), 300.0, 0.0);
}

#[test]
fn t22_dragging_the_rotation_zone_rotates_about_the_center() {
    let mut f = fixture();
    let a = f.rect(100.0, 100.0);
    f.select(&[a]);
    let steps = f.undo_steps();
    // From 45° (the bottom right zone) to 90°: a quarter of a half turn.
    let r = 80.0;
    let at = |degrees: f64| {
        let angle = f64::to_radians(degrees);
        [150.0 + r * angle.cos(), 150.0 + r * angle.sin()]
    };
    f.drag([210.0, 210.0], at(90.0), Modifiers::default(), true);
    assert_near(f.degrees(a), 45.0);
    assert_at(f.node_box(a).center(), 150.0, 150.0);
    assert_size(f.size(a), 100.0, 100.0);
    assert_eq!(f.undo_steps(), steps + 1, "one undo step");
    // With Shift, the result snaps to 15° steps: 45 + 52 = 97 → 90.
    let start = f.node_box(a).at(Point::new(1.0, 1.0));
    let corner = [start.x, start.y + 10.0];
    let from = corner[1] - 150.0;
    let from = from.atan2(corner[0] - 150.0).to_degrees();
    f.drag(corner, at(from + 52.0), mods(true, false), true);
    assert_near(f.degrees(a), 90.0);
    assert_at(f.node_box(a).center(), 150.0, 150.0);
}

#[test]
fn t22_escape_reverts_a_resize_and_a_rotation() {
    let mut f = fixture();
    let a = f.rect(100.0, 100.0);
    f.select(&[a]);
    let steps = f.undo_steps();
    f.drag([200.0, 200.0], [300.0, 300.0], Modifiers::default(), false);
    assert_size(f.size(a), 200.0, 200.0);
    f.key("Escape", "Escape", Modifiers::default());
    f.up([300.0, 300.0], Modifiers::default());
    assert_size(f.size(a), 100.0, 100.0);
    f.drag([210.0, 210.0], [150.0, 260.0], Modifiers::default(), false);
    assert!(f.degrees(a).abs() > 1.0);
    f.key("Escape", "Escape", Modifiers::default());
    f.up([150.0, 260.0], Modifiers::default());
    assert_near(f.degrees(a), 0.0);
    assert_eq!(f.undo_steps(), steps, "nothing recorded");
    assert_eq!(f.selection(), vec![a]);
}

#[test]
fn t22_resizing_a_multi_selection_scales_each_member() {
    let mut f = fixture();
    let a = f.rect(100.0, 100.0);
    let b = f.rect(300.0, 100.0);
    f.select(&[a, b]);
    // The box spans 100 – 400 by 100 – 200; doubled from the top left.
    f.drag([400.0, 200.0], [700.0, 300.0], Modifiers::default(), true);
    assert_at(f.origin(a), 100.0, 100.0);
    assert_size(f.size(a), 200.0, 200.0);
    assert_at(f.origin(b), 500.0, 100.0);
    assert_size(f.size(b), 200.0, 200.0);
}

// T-23: text and images.

#[test]
fn t23_text_side_handles_set_a_fixed_width_and_corners_scale_the_font() {
    let mut f = fixture();
    let style = TextStyle::new("Inter").with_size(20.0);
    let text = f.insert(
        NodeKind::Text(TextData::new("Hello", style)),
        Affine::translate((100.0, 100.0)),
        false,
    );
    crate::host::LocalHost::default().run(&mut f.session);
    f.select(&[text]);
    let before = f.size(text);
    // The east handle: a fixed width, the same font size.
    let east = f.node_box(text).at(Point::new(1.0, 0.5));
    f.drag(
        [east.x, east.y],
        [east.x + 50.0, east.y],
        Modifiers::default(),
        true,
    );
    let data = f.text(text);
    assert_near(fixed_width(&data), before.width + 50.0);
    assert_near(data.style().size(), 20.0);
    // The bottom right corner: proportional, the font size scaled.
    let wide = f.size(text);
    let corner = f.node_box(text).at(Point::new(1.0, 1.0));
    f.drag(
        [corner.x, corner.y],
        [100.0 + 2.0 * wide.width, corner.y + 5.0],
        Modifiers::default(),
        true,
    );
    let data = f.text(text);
    assert_near(data.style().size(), 40.0);
    assert_near(fixed_width(&data), 2.0 * wide.width);
    assert_at(f.origin(text), 100.0, 100.0);
}

#[test]
fn t23_images_resize_proportionally_unless_shift_is_held() {
    use image::{ImageFormat, Rgba, RgbaImage};
    let mut f = fixture();
    let mut png = std::io::Cursor::new(Vec::new());
    RgbaImage::from_pixel(100, 50, Rgba([200, 30, 30, 255]))
        .write_to(&mut png, ImageFormat::Png)
        .unwrap();
    let command = Command::ImportImage {
        bytes: png.into_inner(),
        name: "photo.png".to_owned(),
        target: None,
        at: None,
        canvas: None,
    };
    assert!(f.session.submit(1, command).is_none(), "answered later");
    crate::host::LocalHost::default().run(&mut f.session);
    let image = f.session.take_completed().remove(0).1.unwrap().created[0];
    f.select(&[image]);
    let before = f.size(image);
    // Wider than tall: the corner follows the larger factor on both axes.
    let corner = f.node_box(image).at(Point::new(1.0, 1.0));
    let origin = f.node_box(image).at(Point::ORIGIN);
    f.drag(
        [corner.x, corner.y],
        [origin.x + 2.0 * before.width, corner.y + 1.0],
        Modifiers::default(),
        true,
    );
    assert_size(f.size(image), 2.0 * before.width, 2.0 * before.height);
    // Shift resizes freely.
    let corner = f.node_box(image).at(Point::new(1.0, 1.0));
    f.drag(
        [corner.x, corner.y],
        [corner.x + 10.0, corner.y - 20.0],
        mods(true, false),
        true,
    );
    assert_size(
        f.size(image),
        2.0 * before.width + 10.0,
        2.0 * before.height - 20.0,
    );
}

// T-24: nudges.

impl Fixture {
    fn arrow(&mut self, key: &str, shift: bool) {
        self.key(key, key, mods(shift, false));
    }
}

#[test]
fn t24_arrows_nudge_and_a_burst_is_one_undo_step() {
    let mut f = fixture();
    let a = f.rect(100.0, 100.0);
    f.select(&[a]);
    let steps = f.undo_steps();
    // Keys 16 ms apart: one burst.
    f.arrow("ArrowRight", false);
    f.arrow("ArrowRight", false);
    f.arrow("ArrowDown", true);
    f.arrow("ArrowLeft", false);
    assert_at(f.origin(a), 101.0, 110.0);
    // Other input ends the burst as one step.
    f.hover([900.0, 900.0]);
    assert_eq!(f.undo_steps(), steps + 1);
    assert_eq!(
        f.session
            .history()
            .state()
            .undo_label
            .map(|label| label.code),
        Some("command.move".to_owned())
    );
    // After a pause, the next nudge starts another step.
    f.arrow("ArrowUp", true);
    f.time += 600.0;
    f.arrow("ArrowUp", false);
    f.hover([900.0, 900.0]);
    assert_at(f.origin(a), 101.0, 99.0);
    assert_eq!(f.undo_steps(), steps + 3);
    f.session.dispatch(Command::Undo).unwrap();
    assert_at(f.origin(a), 101.0, 100.0);
}

#[test]
fn t24_a_command_ends_a_burst_and_the_next_nudge_starts_anew() {
    let mut f = fixture();
    let a = f.rect(100.0, 100.0);
    f.select(&[a]);
    let steps = f.undo_steps();
    f.arrow("ArrowRight", true);
    f.arrow("ArrowRight", true);
    // Undo commits the burst first, then undoes it.
    f.session.dispatch(Command::Undo).unwrap();
    assert_at(f.origin(a), 100.0, 100.0);
    assert_eq!(f.undo_steps(), steps);
    f.arrow("ArrowDown", false);
    f.key("Tab", "Tab", Modifiers::default());
    assert_at(f.origin(a), 100.0, 101.0);
    assert_eq!(f.undo_steps(), steps + 1);
}

#[test]
fn t24_nudges_need_a_transformable_selection_and_no_pointer_gesture() {
    let mut f = fixture();
    let a = f.rect(100.0, 100.0);
    let locked = f.insert(square(100.0), Affine::translate((300.0, 100.0)), true);
    f.select(&[]);
    let steps = f.undo_steps();
    f.arrow("ArrowRight", false);
    f.select(&[locked]);
    f.arrow("ArrowRight", false);
    f.hover([900.0, 900.0]);
    assert_eq!(f.undo_steps(), steps);
    assert_at(f.origin(locked), 300.0, 100.0);
    // During a drag the keys do nothing.
    f.select(&[a]);
    f.drag([150.0, 150.0], [160.0, 150.0], Modifiers::default(), false);
    f.arrow("ArrowDown", true);
    f.up([160.0, 150.0], Modifiers::default());
    assert_at(f.origin(a), 110.0, 100.0);
    assert_eq!(f.undo_steps(), steps + 1);
}

// FR-31: the readout.

#[test]
fn the_readout_follows_moving_resizing_and_rotating() {
    let mut f = fixture();
    let a = f.rect(100.0, 100.0);
    f.select(&[a]);
    let readout = |f: &Fixture| f.session.tool_state().readout;
    assert_eq!(readout(&f), None);
    f.drag([150.0, 150.0], [180.0, 170.0], Modifiers::default(), false);
    assert_eq!(
        readout(&f),
        Some(Readout {
            kind: ReadoutKind::Move,
            value: [30.0, 20.0],
            at: [180.0, 170.0],
        })
    );
    f.up([180.0, 170.0], Modifiers::default());
    assert_eq!(readout(&f), None, "only during a gesture");
    // The box is now at (130, 120).
    f.drag([230.0, 220.0], [280.0, 240.0], Modifiers::default(), false);
    let size = readout(&f).unwrap();
    assert_eq!(size.kind, ReadoutKind::Size);
    assert_near(size.value[0], 150.0);
    assert_near(size.value[1], 120.0);
    f.key("Escape", "Escape", Modifiers::default());
    assert_eq!(readout(&f), None, "cancelled");
    f.up([280.0, 240.0], Modifiers::default());
    // A quarter turn from the bottom right zone, about (180, 170).
    f.drag([240.0, 230.0], [120.0, 230.0], Modifiers::default(), false);
    let angle = readout(&f).unwrap();
    assert_eq!(angle.kind, ReadoutKind::Angle);
    assert_near(angle.value[0], 90.0);
    f.up([120.0, 230.0], Modifiers::default());
}

// SPEC-EDT-006 T-4: during a gesture the panel's size and rotation are the readout's.

/// The selection's common value of the layout parameter `name`.
fn layout(f: &Fixture, name: &str) -> f64 {
    use crate::protocol::{ParamValue, Query, QueryResult, ViewModelKind, ViewModelPatch};
    let state = match f
        .session
        .query(&Query::GetViewModel {
            model: ViewModelKind::Selection,
        })
        .unwrap()
    {
        QueryResult::ViewModel {
            patch: ViewModelPatch::Selection { state, .. },
        } => state,
        other => panic!("unexpected {other:?}"),
    };
    match state.common.get(&format!("chromavel.props.layout.{name}")) {
        Some(ParamValue::Number(number)) => *number,
        other => panic!("{name}: {other:?}"),
    }
}

#[test]
fn t4_the_panel_s_size_and_rotation_equal_the_readout_during_a_gesture() {
    let mut f = fixture();
    let a = f.rect(100.0, 100.0);
    f.select(&[a]);
    // Resizing from the bottom right handle of the box at (100, 100).
    f.drag([200.0, 200.0], [250.0, 220.0], Modifiers::default(), false);
    let size = f.session.tool_state().readout.unwrap();
    assert_eq!(size.kind, ReadoutKind::Size);
    assert_near(layout(&f, "width"), (size.value[0] * 100.0).round() / 100.0);
    assert_near(
        layout(&f, "height"),
        (size.value[1] * 100.0).round() / 100.0,
    );
    f.up([250.0, 220.0], Modifiers::default());
    // A quarter turn from the bottom right rotation zone, about the box's center.
    f.drag([260.0, 230.0], [140.0, 230.0], Modifiers::default(), false);
    let angle = f.session.tool_state().readout.unwrap();
    assert_eq!(angle.kind, ReadoutKind::Angle);
    // The panel shows the parameter's precision, two decimals.
    assert_near(
        layout(&f, "rotation"),
        (angle.value[0] * 100.0).round() / 100.0,
    );
    f.up([140.0, 230.0], Modifiers::default());
}

// Acceptance (M3.4): the same transform by keys, pointer and command.

#[test]
fn keyboard_pointer_and_numeric_transforms_of_the_same_amount_give_identical_documents() {
    let setup = || {
        let mut f = fixture();
        let a = f.rect(100.0, 100.0);
        f.select(&[a]);
        (f, a)
    };
    // Moving 10 units right.
    let (mut keys, a) = setup();
    for _ in 0..10 {
        keys.arrow("ArrowRight", false);
    }
    keys.hover([900.0, 900.0]);
    let (mut pointer, _) = setup();
    pointer.drag([150.0, 150.0], [160.0, 150.0], Modifiers::default(), true);
    let (mut numeric, _) = setup();
    numeric
        .session
        .dispatch(Command::MoveBy { delta: [10.0, 0.0] })
        .unwrap();
    assert_eq!(keys.doc(), numeric.doc());
    assert_eq!(pointer.doc(), numeric.doc());
    assert_eq!(keys.undo_steps(), numeric.undo_steps());
    assert_eq!(pointer.undo_steps(), numeric.undo_steps());
    // Resizing by 1.5 × 1.2 from the top left corner.
    pointer.drag([210.0, 200.0], [260.0, 220.0], Modifiers::default(), true);
    numeric
        .session
        .dispatch(Command::ResizeBy {
            scale: [1.5, 1.2],
            anchor: None,
        })
        .unwrap();
    assert_eq!(pointer.doc(), numeric.doc());
    // A quarter turn clockwise: snapped by the pointer, or the Arrange command.
    let center = pointer.node_box(a).center();
    let corner = pointer.node_box(a).at(Point::new(1.0, 1.0));
    let arm = corner - center;
    let from = [corner.x + 10.0, corner.y + 10.0];
    let to = [center.x - arm.y * 1.1, center.y + arm.x * 1.1];
    pointer.drag(from, to, mods(true, false), true);
    numeric
        .session
        .dispatch(Command::RotateBy {
            angle: 90.0,
            center: None,
        })
        .unwrap();
    let (turned, expected) = (pointer.node_box(a), numeric.node_box(a));
    for (p, q) in turned.corners().iter().zip(expected.corners()) {
        assert!((*p - q).hypot() < 1e-9, "{p:?} != {q:?}");
    }
    assert_size(turned.size, expected.size.width, expected.size.height);
}
