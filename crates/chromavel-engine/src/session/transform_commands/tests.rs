//! The transform commands (SPEC-EDT-002 FR-30, step 14): each one undo step
//! through `Plan::ops`, with the errors of section 7.

use chromavel_core::{
    Affine, BlendMode, ExtensionMap, NodeId, NodeKind, ParentRef, Point, ShapeData, ShapeGeometry,
    Size,
};

use crate::protocol::{
    BoxAnchor, Command, FlipAxis, NewNode, SelectMode, SessionConfig, Severity, codes,
};
use crate::session::transform::{self, OrientedBox};
use crate::session::{SequentialHost, Session};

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

impl Fixture {
    fn insert(&mut self, transform: Affine, locked: bool) -> NodeId {
        self.session
            .dispatch(Command::InsertNode {
                node: NewNode {
                    name: "Rectangle".to_owned(),
                    transform: transform.as_coeffs(),
                    opacity: 1.0,
                    blend_mode: BlendMode::Normal,
                    visible: true,
                    locked,
                    kind: NodeKind::Shape(ShapeData::new(
                        ShapeGeometry::Rectangle {
                            corner_radii: [0.0; 4],
                        },
                        Size::new(100.0, 50.0),
                    )),
                    extensions: ExtensionMap::new(),
                },
                parent: ParentRef::Node(self.artboard),
                index: None,
            })
            .unwrap()
            .created[0]
    }

    /// A 100 × 50 rectangle at `(x, y)`.
    fn rect(&mut self, x: f64, y: f64) -> NodeId {
        self.insert(Affine::translate((x, y)), false)
    }

    fn select(&mut self, ids: &[NodeId]) {
        self.session
            .dispatch(Command::Select {
                ids: ids.to_vec(),
                mode: SelectMode::Replace,
            })
            .unwrap();
    }

    fn node_box(&self, id: NodeId) -> OrientedBox {
        let doc = self.session.document().unwrap();
        transform::node_box(doc, id, &self.session.typesetter().extents(doc)).unwrap()
    }

    fn corner(&self, id: NodeId) -> Point {
        self.node_box(id).at(Point::ORIGIN)
    }

    fn degrees(&self, id: NodeId) -> f64 {
        self.node_box(id).rotation().to_degrees()
    }

    fn undo_steps(&self) -> usize {
        self.session.history().undo_transactions().count()
    }

    fn undo_code(&self) -> Option<String> {
        self.session
            .history()
            .state()
            .undo_label
            .map(|label| label.code)
    }

    fn error(&mut self, command: Command) -> (String, Severity) {
        let error = self.session.dispatch(command).unwrap_err();
        (error.code, error.severity)
    }
}

fn assert_at(actual: Point, x: f64, y: f64) {
    assert!(
        (actual - Point::new(x, y)).hypot() < 1e-9,
        "{actual:?} != ({x}, {y})"
    );
}

fn assert_size(actual: Size, width: f64, height: f64) {
    assert!(
        (actual.width - width).abs() < 1e-9 && (actual.height - height).abs() < 1e-9,
        "{actual:?} != {width} × {height}"
    );
}

fn assert_near(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < 1e-9, "{actual} != {expected}");
}

#[test]
fn move_by_moves_the_selection_in_one_undo_step() {
    let mut f = fixture();
    let a = f.rect(100.0, 100.0);
    let b = f.rect(300.0, 100.0);
    f.select(&[a, b]);
    let steps = f.undo_steps();
    f.session
        .dispatch(Command::MoveBy {
            delta: [10.0, -20.0],
        })
        .unwrap();
    assert_at(f.corner(a), 110.0, 80.0);
    assert_at(f.corner(b), 310.0, 80.0);
    assert_eq!(f.undo_steps(), steps + 1);
    assert_eq!(f.undo_code().as_deref(), Some("command.move"));
    f.session.dispatch(Command::Undo).unwrap();
    assert_at(f.corner(a), 100.0, 100.0);
    assert_eq!(f.session.selection(), [a, b]);
}

#[test]
fn resize_to_and_by_keep_the_anchor() {
    let mut f = fixture();
    let a = f.rect(100.0, 100.0);
    f.select(&[a]);
    // The top left corner by default.
    f.session
        .dispatch(Command::ResizeTo {
            size: [200.0, 100.0],
            anchor: None,
        })
        .unwrap();
    assert_at(f.corner(a), 100.0, 100.0);
    assert_size(f.node_box(a).size, 200.0, 100.0);
    assert_eq!(f.undo_code().as_deref(), Some("command.resize"));
    // About the center: 100 × 50 centered on (200, 150).
    f.session
        .dispatch(Command::ResizeTo {
            size: [100.0, 50.0],
            anchor: Some(BoxAnchor::Center),
        })
        .unwrap();
    assert_at(f.corner(a), 150.0, 125.0);
    // About the bottom right corner, (250, 175).
    f.session
        .dispatch(Command::ResizeBy {
            scale: [2.0, 3.0],
            anchor: Some(BoxAnchor::BottomRight),
        })
        .unwrap();
    assert_size(f.node_box(a).size, 200.0, 150.0);
    assert_at(f.corner(a), 50.0, 25.0);
    // A negative factor flips about the anchor, here the left edge at 50.
    f.session
        .dispatch(Command::ResizeBy {
            scale: [-1.0, 1.0],
            anchor: Some(BoxAnchor::Left),
        })
        .unwrap();
    let flipped = f.node_box(a);
    assert!(flipped.frame.determinant() < 0.0, "mirrored");
    let xs = flipped.corners().map(|corner| corner.x);
    assert_near(xs.iter().copied().fold(f64::INFINITY, f64::min), -150.0);
    assert_near(xs.iter().copied().fold(f64::NEG_INFINITY, f64::max), 50.0);
}

#[test]
fn rotate_by_turns_clockwise_about_the_center_or_a_point() {
    let mut f = fixture();
    let a = f.rect(100.0, 100.0);
    f.select(&[a]);
    f.session
        .dispatch(Command::RotateBy {
            angle: 90.0,
            center: None,
        })
        .unwrap();
    assert_near(f.degrees(a), 90.0);
    assert_at(f.node_box(a).center(), 150.0, 125.0);
    assert_eq!(f.undo_code().as_deref(), Some("command.rotate"));
    // Clockwise on screen: the top left corner moves to the top right.
    assert_at(f.corner(a), 175.0, 75.0);
    f.session
        .dispatch(Command::RotateBy {
            angle: -90.0,
            center: Some([0.0, 0.0]),
        })
        .unwrap();
    assert_near(f.degrees(a), 0.0);
    assert_at(f.node_box(a).center(), 125.0, -150.0);
}

#[test]
fn flip_mirrors_about_the_selection_box_center() {
    let mut f = fixture();
    let a = f.rect(100.0, 100.0);
    let b = f.rect(300.0, 200.0);
    f.select(&[a, b]);
    // The box spans 100 – 400 by 100 – 250.
    f.session
        .dispatch(Command::Flip {
            axis: FlipAxis::Horizontal,
        })
        .unwrap();
    assert_at(f.node_box(a).center(), 350.0, 125.0);
    assert_at(f.node_box(b).center(), 150.0, 225.0);
    assert!(f.node_box(a).frame.determinant() < 0.0);
    assert_eq!(f.undo_code().as_deref(), Some("command.flip"));
    f.session
        .dispatch(Command::Flip {
            axis: FlipAxis::Vertical,
        })
        .unwrap();
    assert_at(f.node_box(a).center(), 350.0, 225.0);
    // Flipped both ways: a half turn, not a mirror.
    assert!(f.node_box(a).frame.determinant() > 0.0);
    assert_size(f.node_box(a).size, 100.0, 50.0);
}

#[test]
fn set_transform_turns_resizes_then_places_one_node() {
    let mut f = fixture();
    let a = f.rect(100.0, 100.0);
    let other = f.rect(500.0, 500.0);
    // It works on any node, selected or not.
    f.select(&[other]);
    let steps = f.undo_steps();
    f.session
        .dispatch(Command::SetTransform {
            id: a,
            position: Some([10.0, 20.0]),
            size: Some([40.0, 30.0]),
            rotation: Some(30.0),
        })
        .unwrap();
    let after = f.node_box(a);
    assert_near(f.degrees(a), 30.0);
    assert_size(after.size, 40.0, 30.0);
    assert_at(after.at(Point::ORIGIN), 10.0, 20.0);
    assert_eq!(f.undo_steps(), steps + 1);
    assert_eq!(f.undo_code().as_deref(), Some("command.rotate"));
    // Fields left out stay.
    f.session
        .dispatch(Command::SetTransform {
            id: a,
            position: None,
            size: Some([80.0, 30.0]),
            rotation: None,
        })
        .unwrap();
    assert_near(f.degrees(a), 30.0);
    assert_at(f.node_box(a).at(Point::ORIGIN), 10.0, 20.0);
    assert_size(f.node_box(a).size, 80.0, 30.0);
    assert_eq!(f.session.selection(), [other]);
}

#[test]
fn errors_name_an_empty_selection_locked_nodes_and_invalid_values() {
    let mut f = fixture();
    let a = f.rect(100.0, 100.0);
    let locked = f.insert(Affine::translate((300.0, 100.0)), true);
    f.select(&[]);
    assert_eq!(
        f.error(Command::MoveBy { delta: [1.0, 0.0] }),
        (codes::SELECTION_EMPTY.to_owned(), Severity::Info)
    );
    f.select(&[locked]);
    assert_eq!(
        f.error(Command::Flip {
            axis: FlipAxis::Vertical
        }),
        (codes::SELECTION_LOCKED.to_owned(), Severity::Warning)
    );
    assert_eq!(
        f.error(Command::SetTransform {
            id: locked,
            position: Some([0.0, 0.0]),
            size: None,
            rotation: None,
        })
        .0,
        codes::SELECTION_LOCKED
    );
    // With an unlocked node beside it, only that one moves.
    f.select(&[a, locked]);
    f.session
        .dispatch(Command::MoveBy { delta: [5.0, 0.0] })
        .unwrap();
    assert_at(f.corner(a), 105.0, 100.0);
    assert_at(f.corner(locked), 300.0, 100.0);
    let invalid = [
        Command::MoveBy {
            delta: [f64::NAN, 0.0],
        },
        Command::ResizeTo {
            size: [0.0, 10.0],
            anchor: None,
        },
        Command::ResizeBy {
            scale: [1.0, 0.0],
            anchor: None,
        },
        Command::RotateBy {
            angle: f64::INFINITY,
            center: None,
        },
        Command::SetTransform {
            id: NodeId::from_raw(42),
            position: None,
            size: None,
            rotation: None,
        },
        Command::SetTransform {
            id: a,
            position: None,
            size: Some([-1.0, 1.0]),
            rotation: None,
        },
    ];
    let steps = f.undo_steps();
    for command in invalid {
        let name = format!("{command:?}");
        assert_eq!(f.error(command).0, codes::SELECTION_INVALID, "{name}");
    }
    assert_eq!(f.undo_steps(), steps, "nothing changed");
}
