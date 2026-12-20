//! The layers panel's engine behavior (SPEC-EDT-005 section 5): locked nodes
//! through the session's input and commands (T-10), and grouping and
//! ungrouping keeping order and world transforms (T-11, the part without a
//! renderer; the exported images are compared in the CLI's golden tests).

use chromavel_core::{
    Affine, BlendMode, CommonPatch, Document, ExtensionMap, NodeId, NodeKind, ParentRef, Point,
    PropPatch, ShapeData, ShapeGeometry, Size, TextData, TextStyle,
};

use crate::protocol::{
    Command, InputEvent, Modifiers, NewNode, PointerButton, PointerType, ReorderTarget, SelectMode,
    SessionConfig, codes,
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
            name: "Layers".to_owned(),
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

fn square() -> NodeKind {
    NodeKind::Shape(ShapeData::new(
        ShapeGeometry::Rectangle {
            corner_radii: [0.0; 4],
        },
        Size::new(100.0, 100.0),
    ))
}

fn patch(common: CommonPatch) -> PropPatch {
    PropPatch {
        common,
        ..PropPatch::default()
    }
}

#[derive(Clone, Copy)]
enum Phase {
    Down,
    Move,
    Up,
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

    fn rect(&mut self, x: f64, y: f64, locked: bool) -> NodeId {
        self.insert(square(), Affine::translate((x, y)), locked)
    }

    fn ok(&mut self, command: Command) {
        self.session.dispatch(command).unwrap();
    }

    fn error(&mut self, command: Command) -> String {
        self.session.dispatch(command).unwrap_err().code
    }

    fn select(&mut self, ids: &[NodeId]) {
        self.ok(Command::Select {
            ids: ids.to_vec(),
            mode: SelectMode::Replace,
        });
    }

    fn selection(&self) -> Vec<NodeId> {
        self.session.selection().to_vec()
    }

    fn transform(&self, id: NodeId) -> Affine {
        self.doc().node(id).unwrap().transform()
    }

    fn input(&mut self, event: InputEvent) {
        self.time += 16.0;
        self.session.handle_input_at(event, Some(self.time));
    }

    fn pointer(&mut self, phase: Phase, at: [f64; 2]) {
        let modifiers = Modifiers::default();
        let event = match phase {
            Phase::Down => InputEvent::PointerDown {
                pointer_id: 1,
                position: at,
                button: PointerButton::Primary,
                buttons: 1,
                modifiers,
                pointer_type: PointerType::Mouse,
                pressure: None,
                ruler: None,
            },
            Phase::Move => InputEvent::PointerMove {
                pointer_id: 1,
                position: at,
                buttons: 1,
                modifiers,
                pointer_type: PointerType::Mouse,
                pressure: None,
                coalesced: Vec::new(),
            },
            Phase::Up => InputEvent::PointerUp {
                pointer_id: 1,
                position: at,
                button: PointerButton::Primary,
                buttons: 0,
                modifiers,
                pointer_type: PointerType::Mouse,
            },
        };
        self.input(event);
    }

    fn click(&mut self, at: [f64; 2]) {
        self.time += 1000.0;
        self.pointer(Phase::Down, at);
        self.pointer(Phase::Up, at);
    }

    fn drag(&mut self, from: [f64; 2], to: [f64; 2]) {
        self.time += 1000.0;
        self.pointer(Phase::Down, from);
        self.pointer(
            Phase::Move,
            [(from[0] + to[0]) / 2.0, (from[1] + to[1]) / 2.0],
        );
        self.pointer(Phase::Move, to);
        self.pointer(Phase::Up, to);
    }

    fn arrow(&mut self) {
        self.input(InputEvent::KeyDown {
            key: "ArrowRight".to_owned(),
            code: "ArrowRight".to_owned(),
            modifiers: Modifiers::default(),
            repeat: false,
        });
        self.input(InputEvent::KeyUp {
            key: "ArrowRight".to_owned(),
            code: "ArrowRight".to_owned(),
            modifiers: Modifiers::default(),
        });
    }
}

#[test]
fn t10_locked_nodes_are_not_hit_and_not_changed_from_the_canvas() {
    let mut f = fixture();
    let locked = f.rect(100.0, 100.0, true);
    let member = f.rect(400.0, 100.0, false);
    f.select(&[member]);
    f.ok(Command::Group {
        ids: None,
        name: "Group".to_owned(),
    });
    let group = f.selection()[0];
    f.ok(Command::SetProps {
        ids: Some(vec![group]),
        patch: patch(CommonPatch {
            locked: Some(true),
            ..CommonPatch::default()
        }),
    });
    let state = |f: &Fixture| (f.transform(locked), f.transform(member), f.transform(group));
    let before = state(&f);

    // Not hit by a click, or by a marquee around both.
    f.select(&[]);
    f.click([150.0, 150.0]);
    f.click([450.0, 150.0]);
    assert!(f.selection().is_empty(), "{:?}", f.selection());
    f.drag([50.0, 50.0], [600.0, 300.0]);
    assert!(f.selection().is_empty(), "{:?}", f.selection());
    // A drag that starts over them moves nothing.
    f.drag([150.0, 150.0], [250.0, 250.0]);
    f.drag([450.0, 150.0], [550.0, 250.0]);
    assert_eq!(state(&f), before);

    // Selected through `Select` (the panel): nudges, handles and `MoveBy` change nothing.
    for ids in [vec![locked], vec![member], vec![group]] {
        f.select(&ids);
        assert_eq!(f.selection(), ids);
        f.arrow();
        assert_eq!(
            f.error(Command::MoveBy { delta: [5.0, 0.0] }),
            codes::SELECTION_LOCKED
        );
        assert_eq!(f.selection(), ids);
        // The bottom right corner, where a handle would be.
        let corner = if ids == [locked] { 200.0 } else { 500.0 };
        f.drag([corner, 200.0], [corner + 60.0, 260.0]);
        assert_eq!(state(&f), before);
    }

    // Locked text cannot be edited.
    let text = f.insert(
        NodeKind::Text(TextData::new("Hello", TextStyle::new("Inter"))),
        Affine::translate((100.0, 600.0)),
        true,
    );
    assert_eq!(
        f.error(Command::BeginTextEdit {
            id: text,
            range: None
        }),
        codes::TEXT_NOT_EDITABLE
    );
}

#[test]
fn t10_panel_commands_act_on_locked_nodes_and_flags_keep_the_selection() {
    let mut f = fixture();
    let a = f.rect(100.0, 100.0, false);
    let locked = f.rect(300.0, 100.0, true);
    f.select(&[locked]);
    f.ok(Command::SetProps {
        ids: None,
        patch: patch(CommonPatch {
            name: Some("Kept".to_owned()),
            ..CommonPatch::default()
        }),
    });
    assert_eq!(f.doc().node(locked).unwrap().name(), "Kept");
    f.ok(Command::Reorder {
        ids: None,
        to: ReorderTarget::Back,
    });
    assert_eq!(
        f.doc().node(f.artboard).unwrap().children(),
        [locked, a].as_slice()
    );
    f.ok(Command::Duplicate { ids: None });
    let copy = f.selection()[0];
    assert_ne!(copy, locked);
    assert!(f.doc().node(copy).unwrap().locked());
    f.ok(Command::DeleteNodes { ids: None });
    assert!(f.doc().node(copy).is_none());

    // Hidden or locked while selected, a node stays selected (FR-36).
    let flags = |visible: bool, locked: bool| Command::SetProps {
        ids: None,
        patch: patch(CommonPatch {
            visible: Some(visible),
            locked: Some(locked),
            ..CommonPatch::default()
        }),
    };
    f.select(&[a]);
    f.ok(flags(false, false));
    assert_eq!(f.selection(), vec![a]);
    f.ok(flags(true, true));
    assert_eq!(f.selection(), vec![a]);
}

fn assert_affine_near(actual: Affine, expected: Affine) {
    for (x, y) in actual.as_coeffs().iter().zip(expected.as_coeffs()) {
        assert!((x - y).abs() <= 1e-9, "{actual:?} != {expected:?}");
    }
}

#[test]
fn t11_grouping_and_ungrouping_keep_order_and_world_transforms_in_one_step_each() {
    let mut f = fixture();
    let back = f.rect(0.0, 0.0, false);
    let a = f.insert(
        square(),
        Affine::translate((100.0, 100.0)) * Affine::rotate(0.3),
        false,
    );
    let b = f.rect(150.0, 120.0, false);
    let front = f.rect(500.0, 500.0, false);
    let world = |f: &Fixture, id| f.doc().local_to_page(id).unwrap();
    let worlds = [world(&f, a), world(&f, b)];
    let original = f.doc().clone();

    f.select(&[b, a]);
    f.ok(Command::Group {
        ids: None,
        name: "Group".to_owned(),
    });
    let group = f.selection()[0];
    assert_eq!(
        f.doc().node(f.artboard).unwrap().children(),
        [back, group, front].as_slice()
    );
    assert_eq!(f.doc().node(group).unwrap().children(), [a, b].as_slice());
    assert_affine_near(world(&f, a), worlds[0]);
    assert_affine_near(world(&f, b), worlds[1]);
    f.ok(Command::Undo);
    assert_eq!(f.doc(), &original, "one step, reversed exactly");
    f.ok(Command::Redo);

    // A rotated, scaled group: ungrouping keeps every child's world transform.
    f.ok(Command::SetProps {
        ids: Some(vec![group]),
        patch: patch(CommonPatch {
            transform: Some(
                Affine::translate((40.0, 30.0))
                    * Affine::rotate(0.7)
                    * Affine::scale_non_uniform(1.5, 0.75),
            ),
            ..CommonPatch::default()
        }),
    });
    let worlds = [world(&f, a), world(&f, b)];
    let grouped = f.doc().clone();
    f.select(&[group]);
    f.ok(Command::Ungroup { ids: None });
    assert_eq!(
        f.doc().node(f.artboard).unwrap().children(),
        [back, a, b, front].as_slice()
    );
    assert_affine_near(world(&f, a), worlds[0]);
    assert_affine_near(world(&f, b), worlds[1]);
    f.ok(Command::Undo);
    assert_eq!(f.doc(), &grouped, "one step, reversed exactly");
}
