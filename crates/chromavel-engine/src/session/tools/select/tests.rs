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
