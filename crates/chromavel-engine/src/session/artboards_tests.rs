//! Artboards (SPEC-EDT-012 steps 6 – 8; T-7, T-8, T-9's label part and T-10's
//! session part).

use chromavel_core::{
    Affine, ArtboardPatch, KindPatch, PageId, Point, PropPatch, ShapeData, ShapeGeometry,
};

use super::artboards::{DEFAULT_SIZE, FREE_PLACE_GAP, LABEL_HEIGHT, label_zones};
use super::tools::CreationKind;
use super::viewport::Viewport;
use super::*;
use crate::protocol::{
    ArtboardLabelsState, Cursor, Direction, InputEvent, Modifiers, PointerButton, PointerType,
    ReorderTarget, ViewModelKind, ViewModelPatch, codes,
};

const SELECT: &str = "chromavel.tool.select";

/// An artboard `a` of 400 × 300 at the page's origin holding a 40 × 40
/// rectangle at (100, 100), on a canvas of 800 × 600 at zoom 1 with the page's
/// origin at (100, 100): its label zone is (100, 80) – (340, 100).
struct Fixture {
    session: Session,
    page: PageId,
    a: NodeId,
    rect: NodeId,
}

fn mods(shift: bool, alt: bool) -> Modifiers {
    Modifiers {
        shift,
        alt,
        command: false,
    }
}

const NONE: Modifiers = Modifiers {
    shift: false,
    alt: false,
    command: false,
};

fn insert_op(node: Node, index: usize) -> Op {
    Op::InsertSubtree {
        root: node.id(),
        parent: node.parent(),
        nodes: vec![node],
        index,
    }
}

impl Fixture {
    fn new() -> Self {
        let mut session = Session::new(SessionConfig::default(), Box::new(SequentialHost::new()));
        let a = session
            .dispatch(Command::NewDocument {
                name: "Boards".to_owned(),
                page_name: "Page 1".to_owned(),
                artboard_name: "Artboard".to_owned(),
                artboard_size: [400.0, 300.0],
                background: None,
            })
            .unwrap()
            .created[0];
        session
            .dispatch(Command::SetCanvasSize {
                size: [800.0, 600.0],
                device_pixel_ratio: 1.0,
                pixel_size: [800, 600],
            })
            .unwrap();
        // Clicks and drags land where they say.
        session
            .dispatch(Command::SetViewOptions {
                options: crate::protocol::ViewOptionsPatch {
                    snapping: Some(false),
                    ..Default::default()
                },
            })
            .unwrap();
        let page = session.active_page().unwrap();
        let rect = NodeId::from_raw(0xa1);
        let mut fixture = Self {
            session,
            page,
            a,
            rect,
        };
        fixture.insert_rect(rect, ParentRef::Node(a), [100.0, 100.0]);
        fixture.view(1.0, [-100.0, -100.0]);
        fixture.session.drain_events();
        fixture
    }

    fn insert_rect(&mut self, id: NodeId, parent: ParentRef, at: [f64; 2]) {
        let shape = ShapeData::new(
            ShapeGeometry::Rectangle {
                corner_radii: [0.0; 4],
            },
            Size::new(40.0, 40.0),
        );
        let node = Node::new(id, parent, "Rect", NodeKind::Shape(shape))
            .with_transform(Affine::translate((at[0], at[1])));
        let index = self.doc().children(parent).len();
        self.step(vec![insert_op(node, index)]);
    }

    /// Applies `ops` as one undoable step.
    fn step(&mut self, ops: Vec<Op>) {
        self.session
            .commit_user(ops, Label::new("test"), None)
            .unwrap();
        self.session.publish(false);
    }

    fn view(&mut self, zoom: f64, origin: [f64; 2]) {
        self.session.set_viewport(chromavel_render::Viewport::new(
            Point::new(origin[0], origin[1]),
            zoom,
        ));
        self.session.publish(false);
    }

    fn doc(&self) -> &Document {
        self.session.document().unwrap()
    }

    fn run(&mut self, command: Command) -> CommandOutcome {
        self.session.dispatch(command).unwrap()
    }

    fn fails(&mut self, command: Command, code: &str) {
        assert_eq!(self.session.dispatch(command).unwrap_err().code, code);
    }

    fn add(&mut self, size: [f64; 2]) -> NodeId {
        let outcome = self.run(Command::AddArtboard {
            name: "Artboard".to_owned(),
            size,
        });
        assert_eq!(outcome.created.len(), 1);
        outcome.created[0]
    }

    fn select(&mut self, ids: &[NodeId]) {
        self.run(Command::Select {
            ids: ids.to_vec(),
            mode: SelectMode::Replace,
        });
    }

    fn set(&mut self, id: NodeId, change: impl FnOnce(&mut PropPatch)) {
        let mut patch = PropPatch::default();
        change(&mut patch);
        self.run(Command::SetProps {
            ids: Some(vec![id]),
            patch,
        });
    }

    fn hide(&mut self, id: NodeId) {
        self.set(id, |patch| patch.common.visible = Some(false));
    }

    fn lock(&mut self, id: NodeId) {
        self.set(id, |patch| patch.common.locked = Some(true));
    }

    fn top(&self) -> Vec<NodeId> {
        self.doc().children(ParentRef::Page(self.page)).to_vec()
    }

    /// The origin and size of an upright artboard.
    fn frame(&self, id: NodeId) -> [f64; 4] {
        let node = self.doc().node(id).unwrap();
        let NodeKind::Artboard(artboard) = node.kind() else {
            panic!("not an artboard: {node:?}");
        };
        let [a, b, c, d, x, y] = node.transform().as_coeffs();
        assert_eq!([a, b, c, d], [1.0, 0.0, 0.0, 1.0], "upright");
        [x, y, artboard.size().width, artboard.size().height]
    }

    fn undo_steps(&self) -> usize {
        self.session.history().undo_transactions().count()
    }

    fn undo_label(&self) -> String {
        let label = self.session.history().state().undo_label;
        label.unwrap().code
    }

    fn labels(&self) -> ArtboardLabelsState {
        let query = Query::GetViewModel {
            model: ViewModelKind::ArtboardLabels,
        };
        match self.session.query(&query).unwrap() {
            QueryResult::ViewModel {
                patch: ViewModelPatch::ArtboardLabels { state, .. },
            } => state,
            other => panic!("the labels, got {other:?}"),
        }
    }

    /// How many `ArtboardLabels` patches were sent since the last drain.
    fn label_patches(&mut self) -> usize {
        self.session
            .drain_events()
            .iter()
            .filter(|event| {
                matches!(
                    event,
                    EngineEvent::ViewModel {
                        patch: ViewModelPatch::ArtboardLabels { .. }
                    }
                )
            })
            .count()
    }

    fn tool(&mut self, id: &str) {
        self.run(Command::SetTool {
            tool: id.to_owned(),
        });
    }

    fn artboard_tool(&mut self) {
        self.tool(CreationKind::Artboard.tool_id());
    }

    fn active_tool(&self) -> String {
        self.session.tool_state().active
    }

    fn cursor(&self) -> Cursor {
        self.session.tool_state().cursor
    }

    fn down(&mut self, at: [f64; 2], modifiers: Modifiers) {
        self.session.handle_input(InputEvent::PointerDown {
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

    fn moved(&mut self, at: [f64; 2], buttons: u32, modifiers: Modifiers) {
        self.session.handle_input(InputEvent::PointerMove {
            pointer_id: 1,
            position: at,
            buttons: buttons.try_into().unwrap(),
            modifiers,
            pointer_type: PointerType::Mouse,
            pressure: None,
            coalesced: Vec::new(),
        });
    }

    fn up(&mut self, at: [f64; 2], modifiers: Modifiers) {
        self.session.handle_input(InputEvent::PointerUp {
            pointer_id: 1,
            position: at,
            button: PointerButton::Primary,
            buttons: 0,
            modifiers,
            pointer_type: PointerType::Mouse,
        });
    }

    fn click(&mut self, at: [f64; 2], modifiers: Modifiers) {
        self.down(at, modifiers);
        self.up(at, modifiers);
    }

    /// Presses at `from` and moves to `to` through the midpoint.
    fn hold(&mut self, from: [f64; 2], to: [f64; 2], modifiers: Modifiers) {
        self.down(from, modifiers);
        let middle = [(from[0] + to[0]) / 2.0, (from[1] + to[1]) / 2.0];
        self.moved(middle, 1, modifiers);
        self.moved(to, 1, modifiers);
    }

    fn drag(&mut self, from: [f64; 2], to: [f64; 2], modifiers: Modifiers) {
        self.hold(from, to, modifiers);
        self.up(to, modifiers);
    }

    fn key(&mut self, key: &str) {
        self.session.handle_input(InputEvent::KeyDown {
            key: key.to_owned(),
            code: key.to_owned(),
            modifiers: NONE,
            repeat: false,
        });
    }
}

// T-7: `AddArtboard`.

#[test]
fn t7_add_artboard_goes_to_the_free_place_and_is_selected() {
    let mut f = Fixture::new();
    let steps = f.undo_steps();
    let b = f.add([200.0, 100.0]);
    assert_eq!(f.frame(b), [500.0, 0.0, 200.0, 100.0]);
    assert_eq!(f.top(), [f.a, b], "in front");
    assert_eq!(f.session.selection(), [b]);
    assert_eq!(f.undo_steps(), steps + 1);
    assert_eq!(f.undo_label(), "command.add_artboard");
    let node = f.doc().node(b).unwrap();
    assert_eq!(node.name(), "Artboard 2");
    assert_eq!(
        node.kind(),
        &NodeKind::Artboard(ArtboardData::new(Size::new(200.0, 100.0))),
        "white and clipping"
    );

    // Right of the right-most one, a hidden one too, at the top of the current.
    let far = f.add([100.0, 100.0]);
    f.set(far, |patch| {
        patch.common.transform = Some(Affine::translate((2000.0, 700.0)));
    });
    f.hide(far);
    f.set(b, |patch| {
        patch.common.transform = Some(Affine::translate((500.0, -50.0)));
    });
    f.select(&[b]);
    let c = f.add([50.0, 60.0]);
    assert_eq!(f.frame(c), [2100.0 + FREE_PLACE_GAP, -50.0, 50.0, 60.0]);

    f.run(Command::Undo);
    assert_eq!(f.top(), [f.a, b, far]);
}

#[test]
fn t7_the_free_place_uses_the_bounds_of_rotated_artboards() {
    let mut f = Fixture::new();
    // 400 × 300 turned by 90° about the origin covers x −300 – 0, y 0 – 400.
    let turn = Affine::new([0.0, 1.0, -1.0, 0.0, 0.0, 0.0]);
    let a = f.a;
    f.set(a, |patch| patch.common.transform = Some(turn));
    let b = f.add([10.0, 10.0]);
    assert_eq!(f.frame(b), [100.0, 0.0, 10.0, 10.0]);
}

#[test]
fn t7_add_artboard_on_a_page_without_artboards_is_at_the_origin() {
    let mut f = Fixture::new();
    f.run(Command::DeleteNodes {
        ids: Some(vec![f.a]),
    });
    let loose = NodeId::from_raw(0xb0);
    f.insert_rect(loose, ParentRef::Page(f.page), [300.0, 300.0]);
    let b = f.add([200.0, 100.0]);
    assert_eq!(f.frame(b), [0.0, 0.0, 200.0, 100.0]);
    assert_eq!(f.top(), [loose, b]);
}

#[test]
fn t7_the_viewport_is_fitted_only_when_the_artboard_is_not_entirely_visible() {
    let mut f = Fixture::new();
    // Visible: x −100 – 700.
    let before = *f.session.viewport();
    f.add([200.0, 100.0]);
    assert_eq!(*f.session.viewport(), before, "ends at 700, still visible");
    let c = f.add([200.0, 100.0]);
    let after = *f.session.viewport();
    assert_ne!(after, before);
    let bounds = super::artboards::bounds(f.doc(), c).unwrap();
    assert_eq!(
        after.visible_page_rect().union(bounds),
        after.visible_page_rect()
    );
    assert!((after.visible_page_rect().center() - bounds.center()).hypot() < 1e-9);
}

#[test]
fn t7_add_artboard_refuses_sizes_out_of_range() {
    let mut f = Fixture::new();
    let steps = f.undo_steps();
    for bad in [0.0, 0.99, -5.0, 16_384.5, f64::NAN, f64::INFINITY] {
        for size in [[bad, 100.0], [100.0, bad]] {
            let name = "Artboard".to_owned();
            f.fails(
                Command::AddArtboard { name, size },
                codes::ARTBOARD_INVALID_SIZE,
            );
        }
    }
    assert_eq!(f.undo_steps(), steps);
    f.add([1.0, 16_384.0]);
}

#[test]
fn t7_add_artboard_beyond_the_page_limits_changes_nothing() {
    let mut f = Fixture::new();
    let a = f.a;
    f.set(a, |patch| {
        patch.common.transform = Some(Affine::translate((1e9 - 10.0, 0.0)));
    });
    let steps = f.undo_steps();
    f.fails(
        Command::AddArtboard {
            name: "Artboard".to_owned(),
            size: [100.0, 100.0],
        },
        "op.invalid_value",
    );
    assert_eq!((f.top(), f.undo_steps()), (vec![f.a], steps));
}

#[test]
fn t7_artboard_commands_without_a_document_or_read_only() {
    let mut session = Session::new(SessionConfig::default(), Box::new(SequentialHost::new()));
    let add = Command::AddArtboard {
        name: "Artboard".to_owned(),
        size: [100.0, 100.0],
    };
    let error = session.dispatch(add).unwrap_err();
    assert_eq!(error.code, "session.no_document");
    let go = Command::GoToArtboard {
        direction: Direction::Next,
    };
    assert_eq!(session.dispatch(go).unwrap(), CommandOutcome::default());
}

// T-7: `Duplicate`.

#[test]
fn t7_copies_of_artboards_go_beside_the_page_s_artboards() {
    let mut f = Fixture::new();
    let b = f.add([200.0, 100.0]);
    f.set(b, |patch| {
        patch.common.transform = Some(Affine::translate((500.0, 40.0)));
    });
    let front = NodeId::from_raw(0xb0);
    f.insert_rect(front, ParentRef::Page(f.page), [0.0, 500.0]);
    let steps = f.undo_steps();
    let copies = f
        .run(Command::Duplicate {
            ids: Some(vec![b, f.a]),
        })
        .created;
    let [copy_a, copy_b] = copies[..] else {
        panic!("two copies, got {copies:?}");
    };
    // In the originals' order, each at its original's top.
    assert_eq!(f.frame(copy_a), [800.0, 0.0, 400.0, 300.0]);
    assert_eq!(f.frame(copy_b), [1300.0, 40.0, 200.0, 100.0]);
    assert_eq!(f.top(), [f.a, b, front, copy_a, copy_b]);
    assert_eq!(f.session.selection(), [copy_a, copy_b]);
    assert_eq!(f.undo_steps(), steps + 1);
    // The content comes along, where it was in the artboard.
    let [inside] = f.doc().children(ParentRef::Node(copy_a)) else {
        panic!("one child");
    };
    assert_eq!(
        f.doc().node(*inside).unwrap().transform(),
        Affine::translate((100.0, 100.0))
    );
}

#[test]
fn t7_other_nodes_are_duplicated_in_place_beside_artboards() {
    let mut f = Fixture::new();
    let loose = NodeId::from_raw(0xb0);
    f.insert_rect(loose, ParentRef::Page(f.page), [600.0, 0.0]);
    let created = f
        .run(Command::Duplicate {
            ids: Some(vec![f.a, loose]),
        })
        .created;
    let [copy_a, copy_loose] = created[..] else {
        panic!("two copies, got {created:?}");
    };
    assert_eq!(f.top(), [f.a, loose, copy_loose, copy_a]);
    assert_eq!(f.frame(copy_a)[0], 500.0);
    assert_eq!(
        f.doc().node(copy_loose).unwrap().transform(),
        Affine::translate((600.0, 0.0))
    );
    assert_eq!(f.session.selection(), [copy_loose, copy_a]);
}

// T-7: `GoToArtboard`.

#[test]
fn t7_go_to_artboard_steps_wraps_and_skips_hidden_ones() {
    let mut f = Fixture::new();
    let b = f.add([200.0, 100.0]);
    let hidden = f.add([200.0, 100.0]);
    let d = f.add([200.0, 100.0]);
    f.hide(hidden);
    f.lock(d);
    f.select(&[f.rect]);
    let steps = f.undo_steps();
    let a = f.a;
    let mut go = |direction| {
        f.run(Command::GoToArtboard { direction });
        let bounds = super::artboards::bounds(f.doc(), f.session.selection()[0]).unwrap();
        let view = f.session.viewport().visible_page_rect();
        assert!((view.center() - bounds.center()).hypot() < 1e-9, "fitted");
        f.session.selection().to_vec()
    };
    // From the artboard that holds the selected node.
    assert_eq!(go(Direction::Next), [b]);
    assert_eq!(
        go(Direction::Next),
        [d],
        "past the hidden one, to a locked one"
    );
    assert_eq!(go(Direction::Next), [a]);
    assert_eq!(go(Direction::Previous), [d]);
    assert_eq!(go(Direction::Previous), [b]);
    assert_eq!(f.undo_steps(), steps, "editor state");
}

#[test]
fn t7_go_to_artboard_with_one_and_with_none() {
    let mut f = Fixture::new();
    let next = Command::GoToArtboard {
        direction: Direction::Next,
    };
    f.run(next.clone());
    assert_eq!(f.session.selection(), [f.a]);
    f.hide(f.a);
    f.select(&[]);
    let view = *f.session.viewport();
    f.run(next);
    assert!(f.session.selection().is_empty());
    assert_eq!(*f.session.viewport(), view);
}

#[test]
fn t7_go_to_artboard_commits_a_gesture_in_progress() {
    let mut f = Fixture::new();
    let b = f.add([200.0, 100.0]);
    f.view(1.0, [-100.0, -100.0]);
    f.select(&[]);
    let steps = f.undo_steps();
    f.hold([220.0, 220.0], [240.0, 230.0], NONE);
    f.run(Command::GoToArtboard {
        direction: Direction::Next,
    });
    assert_eq!(f.undo_steps(), steps + 1, "the move is kept");
    assert_eq!(f.session.selection(), [b]);
    f.moved([400.0, 400.0], 1, NONE);
    f.up([400.0, 400.0], NONE);
    assert_eq!(f.undo_steps(), steps + 1, "the rest is ignored");
}

// T-8: what holds for one artboard holds for each of several.

#[test]
fn t8_each_of_three_artboards_can_be_edited() {
    let mut f = Fixture::new();
    let b = f.add([200.0, 100.0]);
    let c = f.add([200.0, 100.0]);
    let inside = [f.rect, NodeId::from_raw(0xb1), NodeId::from_raw(0xc1)];
    f.insert_rect(inside[1], ParentRef::Node(b), [10.0, 10.0]);
    f.insert_rect(inside[2], ParentRef::Node(c), [10.0, 10.0]);
    for (id, child) in [f.a, b, c].into_iter().zip(inside) {
        let on_page = |f: &Fixture| f.doc().local_to_page(child).unwrap().translation();
        let [x, y, ..] = f.frame(id);
        let before = on_page(&f);
        f.select(&[id]);
        f.run(Command::MoveBy { delta: [5.0, 7.0] });
        assert_eq!(f.frame(id)[..2], [x + 5.0, y + 7.0]);
        let moved = on_page(&f);
        assert_eq!(moved - before, chromavel_core::Vec2::new(5.0, 7.0));
        f.run(Command::ResizeTo {
            size: [150.0, 80.0],
            anchor: None,
        });
        assert_eq!(f.frame(id)[2..], [150.0, 80.0]);
        assert!((on_page(&f) - moved).hypot() < 1e-9, "the child stays");
        f.set(id, |patch| patch.common.name = Some("Cover".to_owned()));
        assert_eq!(f.doc().node(id).unwrap().name(), "Cover");
        f.run(Command::Reorder {
            ids: Some(vec![id]),
            to: ReorderTarget::Back,
        });
        assert_eq!(f.top()[0], id);
        f.hide(id);
        assert!(!f.doc().node(id).unwrap().visible());
        f.lock(id);
        assert!(f.doc().node(id).unwrap().locked());
    }
    for id in [f.a, b, c] {
        f.run(Command::DeleteNodes {
            ids: Some(vec![id]),
        });
        assert!(f.doc().node(id).is_none());
    }
    assert!(f.top().is_empty(), "the last one too");
}

#[test]
fn t8_an_artboard_is_only_ever_a_child_of_a_page() {
    let mut f = Fixture::new();
    let b = f.add([200.0, 100.0]);
    let steps = f.undo_steps();
    let ops = vec![Op::MoveNode {
        id: b,
        parent: ParentRef::Node(f.a),
        index: 0,
    }];
    let refused = f.session.commit_user(ops, Label::new("test"), None);
    assert!(refused.is_err());
    assert!(
        f.session
            .dispatch(Command::Group {
                ids: Some(vec![f.a, b]),
                name: "Group".to_owned(),
            })
            .is_err()
    );
    assert_eq!((f.top(), f.undo_steps()), (vec![f.a, b], steps));
}

// T-9: label zones.

#[test]
fn t9_label_zones_sit_on_the_bounds_at_every_zoom() {
    let mut f = Fixture::new();
    let zone = |f: &Fixture, zoom: f64| {
        let mut viewport = Viewport {
            zoom,
            ..*f.session.viewport()
        };
        viewport.origin = Point::ORIGIN;
        label_zones(f.doc(), f.page, &viewport)
            .into_iter()
            .map(|(_, zone)| [zone.x0, zone.y0, zone.width(), zone.height()])
            .collect::<Vec<_>>()
    };
    // 400 page units wide: 40, 400 and 3200 CSS px.
    assert_eq!(zone(&f, 0.1), [[0.0, -20.0, 40.0, LABEL_HEIGHT]]);
    assert_eq!(zone(&f, 1.0), [[0.0, -20.0, 240.0, LABEL_HEIGHT]]);
    assert_eq!(zone(&f, 8.0), [[0.0, -20.0, 240.0, LABEL_HEIGHT]]);
    // Narrower than 24 CSS px: none.
    assert_eq!(zone(&f, 0.0625).len(), 1);
    assert!(zone(&f, 0.0599).is_empty());
    // On the bounds of a rotated one: x −300 – 0, y 0 – 400.
    let a = f.a;
    f.set(a, |patch| {
        patch.common.transform = Some(Affine::new([0.0, 1.0, -1.0, 0.0, 0.0, 0.0]));
    });
    assert_eq!(zone(&f, 1.0), [[-300.0, -20.0, 240.0, LABEL_HEIGHT]]);
    f.lock(a);
    assert_eq!(zone(&f, 1.0).len(), 1, "a locked one has a zone");
    f.hide(a);
    assert!(zone(&f, 1.0).is_empty());
}

#[test]
fn t9_the_view_model_lists_the_labels_on_the_canvas_front_to_back() {
    let mut f = Fixture::new();
    let b = f.add([200.0, 100.0]);
    f.lock(f.a);
    f.view(1.0, [-100.0, -100.0]);
    let labels = f.labels().labels;
    assert_eq!(labels.len(), 2);
    assert_eq!(
        (labels[0].id, labels[0].name.as_str(), labels[0].zone),
        (b, "Artboard 2", [600.0, 80.0, 200.0, 20.0])
    );
    assert_eq!((labels[0].selected, labels[0].locked), (true, false));
    assert_eq!(
        (labels[1].id, labels[1].zone),
        (f.a, [100.0, 80.0, 240.0, 20.0])
    );
    assert_eq!((labels[1].selected, labels[1].locked), (false, true));
    // Partly off the canvas: reported; entirely, touching the edge: not.
    f.view(1.0, [0.0, 10.0]);
    assert_eq!(f.labels().labels.len(), 0, "above the canvas");
    f.view(1.0, [0.0, -10.0]);
    assert_eq!(f.labels().labels.len(), 2, "cut by its top");
    f.view(1.0, [240.0, -100.0]);
    let ids: Vec<NodeId> = f.labels().labels.iter().map(|label| label.id).collect();
    assert_eq!(ids, [b], "left of the canvas");
}

#[test]
fn t9_the_labels_are_sent_only_when_they_change() {
    let mut f = Fixture::new();
    f.session.drain_events();
    f.set(f.rect, |patch| patch.common.opacity = Some(0.5));
    f.select(&[f.rect]);
    assert_eq!(f.label_patches(), 0);
    f.select(&[f.a]);
    assert_eq!(f.label_patches(), 1, "selected");
    f.set(f.a, |patch| patch.common.name = Some("Cover".to_owned()));
    assert_eq!(f.label_patches(), 1, "renamed");
    f.run(Command::PanBy { delta: [3.0, 0.0] });
    assert_eq!(f.label_patches(), 1, "panned");
    // Another page has its own.
    f.run(Command::AddPage {
        name: "Page".to_owned(),
        artboard_name: "Board".to_owned(),
    });
    assert_eq!(f.label_patches(), 1);
    assert_eq!(f.labels().labels[0].name, "Board 1");
}

// T-10: the artboard tool.

#[test]
fn t10_a_drag_draws_an_artboard_on_the_page_whatever_lies_under_it() {
    let mut f = Fixture::new();
    // From inside `a` to outside it: page (150, 150) to (450, 350).
    for (modifiers, expected) in [
        (NONE, [150.0, 150.0, 300.0, 200.0]),
        (mods(true, false), [150.0, 150.0, 300.0, 300.0]),
        (mods(false, true), [-150.0, -50.0, 600.0, 400.0]),
    ] {
        f.artboard_tool();
        assert_eq!(f.cursor(), Cursor::Crosshair);
        let steps = f.undo_steps();
        f.drag([250.0, 250.0], [550.0, 450.0], modifiers);
        let [id] = *f.session.selection() else {
            panic!("one selected");
        };
        assert_eq!(f.frame(id), expected);
        assert_eq!(f.top(), [f.a, id]);
        assert_eq!(f.doc().parent(f.rect), Some(ParentRef::Node(f.a)));
        assert_eq!(f.undo_steps(), steps + 1);
        assert_eq!(f.undo_label(), "command.insert_node");
        assert_eq!(f.active_tool(), SELECT);
        let node = f.doc().node(id).unwrap();
        assert_eq!(node.name(), "Artboard 2");
        let NodeKind::Artboard(data) = node.kind() else {
            unreachable!()
        };
        assert_eq!(data, &ArtboardData::new(data.size()), "white, clipping");
        f.run(Command::Undo);
    }
}

#[test]
fn t10_a_click_places_the_current_artboard_s_size_by_its_corner() {
    let mut f = Fixture::new();
    f.artboard_tool();
    f.click([600.0, 500.0], NONE);
    let id = f.session.selection()[0];
    assert_eq!(f.frame(id), [500.0, 400.0, 400.0, 300.0]);
    // Without an artboard, the default size.
    f.run(Command::DeleteNodes {
        ids: Some(vec![f.a, id]),
    });
    f.artboard_tool();
    f.click([100.0, 100.0], NONE);
    let id = f.session.selection()[0];
    let size = [DEFAULT_SIZE.width, DEFAULT_SIZE.height];
    assert_eq!(f.frame(id), [0.0, 0.0, size[0], size[1]]);
}

#[test]
fn t10_enter_places_an_artboard_at_the_free_place_in_view() {
    let mut f = Fixture::new();
    f.artboard_tool();
    f.key("Enter");
    let id = f.session.selection()[0];
    assert_eq!(f.frame(id), [500.0, 0.0, 400.0, 300.0]);
    assert_eq!(f.undo_label(), "command.insert_node");
    let bounds = super::artboards::bounds(f.doc(), id).unwrap();
    let visible = f.session.viewport().visible_page_rect();
    assert_eq!(visible.union(bounds), visible, "in view");
}

#[test]
fn t10_escape_reverts_the_drawing_and_the_lock_keeps_the_tool() {
    let mut f = Fixture::new();
    f.artboard_tool();
    let steps = f.undo_steps();
    f.hold([550.0, 450.0], [650.0, 500.0], NONE);
    assert_eq!(f.top().len(), 2, "previewed");
    f.key("Escape");
    f.up([650.0, 500.0], NONE);
    assert_eq!((f.top(), f.undo_steps()), (vec![f.a], steps));

    f.run(Command::SetToolLock { locked: true });
    f.drag([550.0, 450.0], [650.0, 500.0], NONE);
    f.drag([150.0, 450.0], [250.0, 500.0], NONE);
    assert_eq!(f.undo_steps(), steps + 2);
    assert_eq!(f.active_tool(), CreationKind::Artboard.tool_id());
}

#[test]
fn t10_a_drawn_artboard_snaps_to_a_guide() {
    let mut f = Fixture::new();
    f.run(Command::SetViewOptions {
        options: crate::protocol::ViewOptionsPatch {
            snapping: Some(true),
            guides: Some(true),
            ..Default::default()
        },
    });
    f.run(Command::AddGuide {
        axis: chromavel_core::GuideAxis::Vertical,
        position: Some(600.0),
    });
    f.artboard_tool();
    f.drag([550.0, 453.0], [697.0, 517.0], NONE);
    let id = f.session.selection()[0];
    let [x, _, width, _] = f.frame(id);
    assert!((x + width - 600.0).abs() < 1e-9, "{x} + {width}");
}

// T-10: labels with the select tool.

#[test]
fn t10_a_click_on_a_label_selects_and_shift_toggles() {
    let mut f = Fixture::new();
    let b = f.add([200.0, 100.0]);
    f.view(1.0, [-100.0, -100.0]);
    f.select(&[f.rect]);
    f.click([250.0, 90.0], NONE);
    assert_eq!(f.session.selection(), [f.a]);
    f.click([650.0, 90.0], mods(true, false));
    assert_eq!(f.session.selection(), [f.a, b]);
    f.click([250.0, 90.0], mods(true, false));
    assert_eq!(f.session.selection(), [b]);
    // Twice is as once.
    f.click([250.0, 90.0], NONE);
    f.click([250.0, 90.0], NONE);
    assert_eq!(f.session.selection(), [f.a]);
    // The background still clears.
    f.click([450.0, 350.0], NONE);
    assert!(f.session.selection().is_empty());
}

#[test]
fn t10_a_drag_on_a_label_moves_the_artboard_with_its_content() {
    let mut f = Fixture::new();
    let steps = f.undo_steps();
    f.hold([250.0, 90.0], [280.0, 130.0], NONE);
    assert_eq!(f.cursor(), Cursor::Move);
    f.up([280.0, 130.0], NONE);
    assert_eq!(f.session.selection(), [f.a]);
    assert_eq!(f.frame(f.a)[..2], [30.0, 40.0]);
    assert_eq!(
        f.doc().local_to_page(f.rect).unwrap().translation(),
        chromavel_core::Vec2::new(130.0, 140.0)
    );
    assert_eq!(f.undo_steps(), steps + 1);
    assert_eq!(f.undo_label(), "command.move");
}

#[test]
fn t10_an_alt_drag_on_a_label_leaves_the_copy_where_it_is_dropped() {
    let mut f = Fixture::new();
    let steps = f.undo_steps();
    f.drag([250.0, 90.0], [280.0, 130.0], mods(false, true));
    let [copy] = *f.session.selection() else {
        panic!("one selected");
    };
    assert_eq!(f.top(), [f.a, copy]);
    assert_eq!(f.frame(copy), [30.0, 40.0, 400.0, 300.0]);
    assert_eq!(f.frame(f.a)[..2], [0.0, 0.0]);
    assert_eq!(f.undo_steps(), steps + 1);
}

#[test]
fn t10_labels_come_after_handles_and_before_nodes() {
    let mut f = Fixture::new();
    // A rectangle of the page under the label.
    let under = NodeId::from_raw(0xb0);
    f.insert_rect(under, ParentRef::Page(f.page), [200.0, -30.0]);
    f.click([310.0, 90.0], NONE);
    assert_eq!(f.session.selection(), [f.a], "the label first");
    // `Alt` selects what is behind the selected artboard.
    f.click([310.0, 90.0], mods(false, true));
    assert_eq!(f.session.selection(), [under]);
    // Its right handle, at (340, 90), lies on the edge of the label.
    f.drag([339.0, 90.0], [359.0, 90.0], NONE);
    assert_eq!(f.session.selection(), [under]);
    let NodeKind::Shape(shape) = f.doc().node(under).unwrap().kind() else {
        unreachable!()
    };
    assert_eq!(shape.size(), Size::new(60.0, 40.0), "resized by the handle");
    // A locked artboard's label passes the press on.
    f.lock(f.a);
    f.select(&[]);
    f.click([310.0, 90.0], NONE);
    assert_eq!(f.session.selection(), [under]);
    f.click([150.0, 90.0], NONE);
    assert!(f.session.selection().is_empty());
}

#[test]
fn t10_the_frontmost_of_overlapping_labels_wins() {
    let mut f = Fixture::new();
    let b = f.add([200.0, 100.0]);
    f.set(b, |patch| {
        patch.common.transform = Some(Affine::translate((50.0, 5.0)));
    });
    f.view(1.0, [-100.0, -100.0]);
    f.select(&[]);
    f.click([200.0, 95.0], NONE);
    assert_eq!(f.session.selection(), [b]);
    f.lock(b);
    f.click([200.0, 95.0], NONE);
    assert_eq!(f.session.selection(), [f.a], "a locked one passes it on");
}

#[test]
fn t10_hovering_a_label_outlines_the_artboard_with_the_arrow() {
    let mut f = Fixture::new();
    for tool in [SELECT, CreationKind::Artboard.tool_id()] {
        f.tool(tool);
        f.select(&[]);
        f.moved([250.0, 90.0], 0, NONE);
        assert_eq!(f.cursor(), Cursor::Default, "{tool}");
        assert_eq!(f.session.overlay().items.len(), 4, "four lines, {tool}");
        f.moved([450.0, 550.0], 0, NONE);
        assert!(f.session.overlay().items.is_empty(), "{tool}");
    }
    // Over the label of a selected one the arrow, not the move cursor.
    f.tool(SELECT);
    f.select(&[f.a]);
    f.moved([250.0, 90.0], 0, NONE);
    assert_eq!(f.cursor(), Cursor::Default);
}

#[test]
fn t10_the_artboard_tool_selects_and_moves_by_labels_and_stays_active() {
    let mut f = Fixture::new();
    f.artboard_tool();
    f.click([250.0, 90.0], NONE);
    assert_eq!(f.session.selection(), [f.a]);
    assert_eq!(f.top(), [f.a], "nothing drawn");
    f.hold([250.0, 90.0], [280.0, 130.0], NONE);
    assert_eq!(f.cursor(), Cursor::Move);
    f.key("Enter");
    f.up([280.0, 130.0], NONE);
    assert_eq!(f.top(), [f.a], "Enter waits for the gesture");
    assert_eq!(f.frame(f.a)[..2], [30.0, 40.0]);
    assert_eq!(f.active_tool(), CreationKind::Artboard.tool_id());
    // `Escape` reverts a move and leaves the tool ready to draw.
    f.hold([280.0, 130.0], [300.0, 200.0], NONE);
    f.key("Escape");
    f.up([300.0, 200.0], NONE);
    assert_eq!(f.frame(f.a)[..2], [30.0, 40.0]);
    f.drag([600.0, 500.0], [700.0, 550.0], NONE);
    assert_eq!(f.top().len(), 2);
}

#[test]
fn t10_a_read_only_session_selects_by_labels_and_draws_nothing() {
    let mut f = Fixture::new();
    f.session.config.read_only = true;
    f.drag([250.0, 90.0], [280.0, 130.0], NONE);
    assert_eq!(f.session.selection(), [f.a]);
    assert_eq!(f.frame(f.a)[..2], [0.0, 0.0]);
    f.artboard_tool();
    f.drag([600.0, 500.0], [700.0, 550.0], NONE);
    f.key("Enter");
    assert_eq!(f.top(), [f.a]);
}

#[test]
fn t9_a_zone_follows_its_artboard_s_width() {
    let mut f = Fixture::new();
    let a = f.a;
    f.set(a, |patch| {
        patch.kind = Some(KindPatch::Artboard(ArtboardPatch {
            size: Some(Size::new(90.0, 300.0)),
            ..ArtboardPatch::default()
        }));
    });
    assert_eq!(f.labels().labels[0].zone, [100.0, 80.0, 90.0, 20.0]);
}
