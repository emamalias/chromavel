//! Snapping in the gestures (SPEC-EDT-011 steps 9 – 11): moves (T-12),
//! resizes and creation (T-13), and targets that follow remote and viewport
//! changes (T-18), through the session's input.

use chromavel_core::{
    ActorId, Affine, BlendMode, Document, ExtensionMap, Guide, GuideAxis, GuideId, Label, NodeId,
    NodeKind, Op, Origin, OriginKind, ParentRef, Point, SessionId, ShapeData, ShapeGeometry, Size,
    Transaction, TransactionId,
};
use chromavel_render::OverlayItem;

use crate::protocol::{
    Command, InputEvent, Modifiers, NewNode, PointerButton, PointerType, SelectMode, SessionConfig,
    ViewOptionsPatch,
};
use crate::render::Viewport;
use crate::session::creation::DEFAULT_SIZE;
use crate::session::snap::smart_guide;
use crate::session::{SequentialHost, Session};

struct Fixture {
    session: Session,
    artboard: NodeId,
    time: f64,
}

/// A 1000 × 1000 artboard at the origin on an 800 × 600 canvas at zoom 1,
/// with the select tool.
fn fixture() -> Fixture {
    let mut session = Session::new(SessionConfig::default(), Box::new(SequentialHost::new()));
    let artboard = session
        .dispatch(Command::NewDocument {
            name: "Snapping".to_owned(),
            page_name: "Page 1".to_owned(),
            artboard_name: "Artboard".to_owned(),
            artboard_size: [1000.0, 1000.0],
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
    session.set_viewport(Viewport::new(Point::ORIGIN, 1.0));
    Fixture {
        session,
        artboard,
        time: 0.0,
    }
}

const NONE: Modifiers = Modifiers {
    shift: false,
    alt: false,
    command: false,
};
const SHIFT: Modifiers = Modifiers {
    shift: true,
    alt: false,
    command: false,
};
const ALT: Modifiers = Modifiers {
    shift: false,
    alt: true,
    command: false,
};
const MOD: Modifiers = Modifiers {
    shift: false,
    alt: false,
    command: true,
};

impl Fixture {
    fn doc(&self) -> &Document {
        self.session.document().unwrap()
    }

    fn insert(&mut self, size: Size, transform: Affine) -> NodeId {
        self.session
            .dispatch(Command::InsertNode {
                node: NewNode {
                    name: "Node".to_owned(),
                    transform: transform.as_coeffs(),
                    opacity: 1.0,
                    blend_mode: BlendMode::Normal,
                    visible: true,
                    locked: false,
                    kind: NodeKind::Shape(ShapeData::new(
                        ShapeGeometry::Rectangle {
                            corner_radii: [0.0; 4],
                        },
                        size,
                    )),
                    extensions: ExtensionMap::new(),
                },
                parent: ParentRef::Node(self.artboard),
                index: None,
            })
            .unwrap()
            .created[0]
    }

    /// A 100 × 100 rectangle at `(x, y)`, not selected.
    fn rect(&mut self, x: f64, y: f64) -> NodeId {
        let id = self.insert(Size::new(100.0, 100.0), Affine::translate((x, y)));
        self.select(&[]);
        id
    }

    fn select(&mut self, ids: &[NodeId]) {
        self.session
            .dispatch(Command::Select {
                ids: ids.to_vec(),
                mode: SelectMode::Replace,
            })
            .unwrap();
    }

    fn guide(&mut self, axis: GuideAxis, position: f64) {
        self.session
            .dispatch(Command::AddGuide {
                axis,
                position: Some(position),
            })
            .unwrap();
    }

    fn options(&mut self, patch: ViewOptionsPatch) {
        self.session
            .dispatch(Command::SetViewOptions { options: patch })
            .unwrap();
    }

    fn tool(&mut self, tool: &str) {
        self.session
            .dispatch(Command::SetTool {
                tool: tool.to_owned(),
            })
            .unwrap();
    }

    fn selected(&self) -> NodeId {
        let [id] = self.session.selection() else {
            panic!("one node selected: {:?}", self.session.selection());
        };
        *id
    }

    fn origin(&self, id: NodeId) -> Point {
        self.doc().node(id).unwrap().transform() * Point::ORIGIN
    }

    fn size(&self, id: NodeId) -> Size {
        match self.doc().node(id).unwrap().kind() {
            NodeKind::Shape(shape) => shape.size(),
            kind => panic!("not a shape: {kind:?}"),
        }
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

    /// A primary press on the ruler of `axis` at the canvas point `at`.
    fn ruler(&mut self, axis: GuideAxis, at: [f64; 2]) {
        self.time += 1000.0;
        self.input(InputEvent::PointerDown {
            pointer_id: 1,
            position: at,
            button: PointerButton::Primary,
            buttons: 1,
            modifiers: NONE,
            pointer_type: PointerType::Mouse,
            pressure: None,
            ruler: Some(axis),
        });
    }

    fn hover(&mut self, at: [f64; 2]) {
        self.input(InputEvent::PointerMove {
            pointer_id: 1,
            position: at,
            buttons: 0,
            modifiers: NONE,
            pointer_type: PointerType::Mouse,
            pressure: None,
            coalesced: Vec::new(),
        });
    }

    fn guides(&self) -> Vec<(GuideAxis, f64)> {
        crate::session::guides::guides(self.doc(), self.doc().pages()[0])
            .iter()
            .map(|guide| (guide.axis(), guide.position()))
            .collect()
    }

    fn undo_label(&self) -> Option<Label> {
        self.session.history().state().undo_label
    }

    fn move_to(&mut self, at: [f64; 2], modifiers: Modifiers) {
        self.input(InputEvent::PointerMove {
            pointer_id: 1,
            position: at,
            buttons: 1,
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

    /// Presses at `from` and drags past the threshold to `to`, not released.
    fn hold(&mut self, from: [f64; 2], to: [f64; 2], modifiers: Modifiers) {
        self.down(from, modifiers);
        let middle = [(from[0] + to[0]) / 2.0, (from[1] + to[1]) / 2.0];
        self.move_to(middle, modifiers);
        self.move_to(to, modifiers);
    }

    fn drag(&mut self, from: [f64; 2], to: [f64; 2], modifiers: Modifiers) {
        self.hold(from, to, modifiers);
        self.up(to, modifiers);
    }

    fn key(&mut self, key: &str, code: &str, modifiers: Modifiers, down: bool) {
        self.input(if down {
            InputEvent::KeyDown {
                key: key.to_owned(),
                code: code.to_owned(),
                modifiers,
                repeat: false,
            }
        } else {
            InputEvent::KeyUp {
                key: key.to_owned(),
                code: code.to_owned(),
                modifiers,
            }
        });
    }

    fn undo_steps(&self) -> usize {
        self.session.history().undo_transactions().count()
    }

    /// The smart-guide lines in the overlay.
    fn smart_guides(&self) -> usize {
        self.session
            .overlay()
            .items
            .iter()
            .filter(
                |item| matches!(item, OverlayItem::Line { color, .. } if *color == smart_guide()),
            )
            .count()
    }
}

fn assert_at(actual: Point, x: f64, y: f64) {
    assert!(
        (actual - Point::new(x, y)).hypot() < 1e-6,
        "{actual:?} != ({x}, {y})"
    );
}

fn assert_size(actual: Size, width: f64, height: f64) {
    assert!(
        (actual.width - width).abs() < 1e-6 && (actual.height - height).abs() < 1e-6,
        "{actual:?} != {width} × {height}"
    );
}

fn remote(ops: Vec<Op>) -> String {
    let tx = Transaction {
        id: TransactionId::from_raw(0xfeed),
        origin: Origin {
            actor: ActorId::from_raw(0xa),
            session: SessionId::from_raw(0xb),
            kind: OriginKind::Remote,
        },
        base_revision: chromavel_core::Revision(0),
        ops,
        label: Label::new("remote"),
        undoable: true,
    };
    serde_json::to_string(&tx).unwrap()
}

// T-12: moves.

#[test]
fn t12_a_move_snaps_its_center_to_the_artboard_center_with_smart_guides() {
    let mut f = fixture();
    let a = f.rect(100.0, 100.0);
    let steps = f.undo_steps();
    // Proposed at (448, 447): its center (498, 497) is 2 and 3 px from 500.
    f.hold([150.0, 150.0], [498.0, 497.0], NONE);
    assert_at(f.origin(a), 450.0, 450.0);
    assert!(f.smart_guides() >= 2, "a guide per axis while corrected");
    f.up([498.0, 497.0], NONE);
    assert_at(f.origin(a), 450.0, 450.0);
    assert_eq!(f.smart_guides(), 0, "gone when the gesture ends");
    assert_eq!(f.undo_steps(), steps + 1, "one undo step");
    f.session.dispatch(Command::Undo).unwrap();
    assert_at(f.origin(a), 100.0, 100.0);
}

#[test]
fn t12_a_move_snaps_to_an_edge_and_to_a_guide() {
    let mut f = fixture();
    let a = f.rect(100.0, 100.0);
    f.rect(400.0, 300.0);
    f.guide(GuideAxis::Horizontal, 152.0);
    // Proposed at (404, 104): along x the right edge 504 is 4 from the
    // artboard's center and the left edge 4 from the other node's, and the
    // artboard wins the tie; along y the middle 154 is 2 from the guide.
    // Pressed away from the guide, which would take the press (FR-27).
    f.drag([130.0, 130.0], [434.0, 134.0], NONE);
    assert_at(f.origin(a), 400.0, 102.0);
}

#[test]
fn t12_mod_held_or_snapping_off_moves_without_snapping() {
    let mut f = fixture();
    let a = f.rect(100.0, 100.0);
    f.drag([150.0, 150.0], [498.0, 497.0], MOD);
    assert_at(f.origin(a), 448.0, 447.0);
    f.options(ViewOptionsPatch {
        snapping: Some(false),
        ..ViewOptionsPatch::default()
    });
    f.drag([498.0, 497.0], [500.0, 501.0], NONE);
    assert_at(f.origin(a), 450.0, 451.0);
}

#[test]
fn t12_pressing_and_releasing_mod_during_the_drag_takes_effect_at_once() {
    let mut f = fixture();
    let a = f.rect(100.0, 100.0);
    f.hold([150.0, 150.0], [498.0, 497.0], NONE);
    assert_at(f.origin(a), 450.0, 450.0);
    f.key("Control", "ControlLeft", MOD, true);
    assert_at(f.origin(a), 448.0, 447.0);
    assert_eq!(f.smart_guides(), 0);
    f.key("Control", "ControlLeft", NONE, false);
    assert_at(f.origin(a), 450.0, 450.0);
    f.up([498.0, 497.0], NONE);
    assert_at(f.origin(a), 450.0, 450.0);
}

#[test]
fn t12_shift_snaps_only_the_constrained_axis_and_a_diagonal_not_at_all() {
    let mut f = fixture();
    let a = f.rect(100.0, 100.0);
    // Along x: the center 498 snaps to 500; y stays.
    f.drag([150.0, 150.0], [498.0, 153.0], SHIFT);
    assert_at(f.origin(a), 450.0, 100.0);
    // Along the anti-diagonal (250, -250): the top 152 would be 2 from
    // `a`'s middle, but a diagonal does not snap.
    let b = f.rect(100.0, 402.0);
    f.drag([150.0, 452.0], [498.0, 300.0], SHIFT);
    assert_at(f.origin(b), 350.0, 152.0);
}

#[test]
fn t12_an_alt_drag_snaps_the_copy_to_its_original() {
    let mut f = fixture();
    let a = f.rect(100.0, 100.0);
    // The copy's left edge 203 is 3 from the original's right edge 200; its
    // top 102 is 2 from the original's top.
    f.drag([150.0, 150.0], [253.0, 152.0], ALT);
    assert_at(f.origin(a), 100.0, 100.0);
    let copy = f.selected();
    assert_ne!(copy, a);
    assert_at(f.origin(copy), 200.0, 100.0);
}

#[test]
fn t12_escape_reverts_a_snapped_move() {
    let mut f = fixture();
    let a = f.rect(100.0, 100.0);
    let steps = f.undo_steps();
    f.hold([150.0, 150.0], [498.0, 497.0], NONE);
    f.key("Escape", "Escape", NONE, true);
    assert_at(f.origin(a), 100.0, 100.0);
    assert_eq!(f.smart_guides(), 0);
    assert_eq!(f.undo_steps(), steps);
}

#[test]
fn t12_nudges_and_the_transform_commands_never_snap() {
    let mut f = fixture();
    let a = f.rect(397.0, 100.0);
    f.select(&[a]);
    f.key("ArrowRight", "ArrowRight", NONE, true);
    assert_at(f.origin(a), 398.0, 100.0);
    f.session
        .dispatch(Command::MoveBy { delta: [1.0, 0.0] })
        .unwrap();
    assert_at(f.origin(a), 399.0, 100.0);
}

// T-13: resizes.

#[test]
fn t13_an_edge_resize_snaps_the_dragged_side() {
    let mut f = fixture();
    let a = f.rect(100.0, 100.0);
    f.guide(GuideAxis::Vertical, 300.0);
    f.select(&[a]);
    // The east handle at (200, 150), dragged to 297.
    f.drag([200.0, 150.0], [297.0, 150.0], NONE);
    assert_at(f.origin(a), 100.0, 100.0);
    assert_size(f.size(a), 200.0, 100.0);
}

#[test]
fn t13_a_corner_resize_snaps_each_side_and_proportions_follow_the_deciding_axis() {
    let mut f = fixture();
    let a = f.rect(100.0, 100.0);
    f.guide(GuideAxis::Vertical, 300.0);
    f.guide(GuideAxis::Horizontal, 362.0);
    f.select(&[a]);
    // Free: the right side 296 → 300; the bottom 258 is out of reach.
    f.drag([200.0, 200.0], [296.0, 258.0], NONE);
    assert_size(f.size(a), 200.0, 158.0);
    f.session.dispatch(Command::Undo).unwrap();
    f.select(&[a]);
    // With Shift the factors are 1.96 and 2.6, so y decides: 360 → 362.
    f.drag([200.0, 200.0], [296.0, 360.0], SHIFT);
    assert_size(f.size(a), 262.0, 262.0);
}

#[test]
fn t13_a_resize_from_the_center_mirrors_the_snapped_side() {
    let mut f = fixture();
    let a = f.rect(100.0, 100.0);
    f.guide(GuideAxis::Vertical, 250.0);
    f.select(&[a]);
    f.drag([200.0, 150.0], [247.0, 150.0], ALT);
    assert_at(f.origin(a), 50.0, 100.0);
    assert_size(f.size(a), 200.0, 100.0);
}

#[test]
fn t13_a_box_turned_by_90_degrees_snaps_and_a_rotated_one_does_not() {
    let mut f = fixture();
    // Turned by 90°: box x runs down the page; the east handle is at page
    // (250, 200) and its side is the bottom.
    let turned = Affine::translate((300.0, 100.0)) * Affine::rotate(90f64.to_radians());
    let a = f.insert(Size::new(100.0, 100.0), turned);
    f.guide(GuideAxis::Horizontal, 300.0);
    f.select(&[a]);
    f.drag([250.0, 200.0], [250.0, 297.0], NONE);
    assert_size(f.size(a), 200.0, 100.0);
    // Turned by 30°: no snap.
    let rotation = Affine::translate((300.0, 300.0)) * Affine::rotate(30f64.to_radians());
    let b = f.insert(Size::new(100.0, 100.0), rotation);
    f.select(&[b]);
    let east = rotation * Point::new(100.0, 50.0);
    let to = rotation * Point::new(120.0, 50.0);
    f.guide(GuideAxis::Vertical, to.x + 2.0);
    f.drag([east.x, east.y], [to.x, to.y], NONE);
    assert_size(f.size(b), 120.0, 100.0);
}

// T-13: creation.

#[test]
fn t13_a_rectangle_is_drawn_from_a_snapped_press_to_a_snapped_pointer() {
    let mut f = fixture();
    f.guide(GuideAxis::Vertical, 100.0);
    f.guide(GuideAxis::Horizontal, 100.0);
    f.guide(GuideAxis::Vertical, 300.0);
    f.guide(GuideAxis::Horizontal, 300.0);
    f.tool("chromavel.tool.rectangle");
    f.hold([97.0, 103.0], [298.0, 302.0], NONE);
    assert!(f.smart_guides() >= 2);
    f.up([298.0, 302.0], NONE);
    let id = f.selected();
    assert_at(f.origin(id), 100.0, 100.0);
    assert_size(f.size(id), 200.0, 200.0);
    assert_eq!(f.smart_guides(), 0);
}

#[test]
fn t13_a_rectangle_snaps_to_the_grid_when_nothing_else_is_in_reach() {
    let mut f = fixture();
    f.options(ViewOptionsPatch {
        grid: Some(true),
        ..ViewOptionsPatch::default()
    });
    f.tool("chromavel.tool.rectangle");
    f.drag([13.0, 27.0], [54.0, 78.0], NONE);
    let id = f.selected();
    assert_at(f.origin(id), 10.0, 30.0);
    assert_size(f.size(id), 40.0, 50.0);
}

#[test]
fn t13_a_square_with_shift_snaps_only_the_larger_extent() {
    let mut f = fixture();
    f.guide(GuideAxis::Vertical, 300.0);
    f.guide(GuideAxis::Horizontal, 253.0);
    f.tool("chromavel.tool.rectangle");
    f.drag([110.0, 110.0], [297.0, 250.0], SHIFT);
    let id = f.selected();
    assert_at(f.origin(id), 110.0, 110.0);
    assert_size(f.size(id), 190.0, 190.0);
}

#[test]
fn t13_a_line_end_snaps_and_a_constrained_line_does_not() {
    let mut f = fixture();
    f.guide(GuideAxis::Vertical, 300.0);
    f.tool("chromavel.tool.line");
    f.drag([110.0, 120.0], [297.0, 120.0], NONE);
    assert!((f.size(f.selected()).width - 190.0).abs() < 1e-6);
    f.tool("chromavel.tool.line");
    f.drag([110.0, 220.0], [297.0, 220.0], SHIFT);
    assert!((f.size(f.selected()).width - 187.0).abs() < 1e-6);
}

#[test]
fn t13_a_click_places_at_the_snapped_point() {
    let mut f = fixture();
    f.guide(GuideAxis::Vertical, 300.0);
    f.guide(GuideAxis::Horizontal, 300.0);
    f.tool("chromavel.tool.rectangle");
    f.down([302.0, 298.0], NONE);
    f.up([302.0, 298.0], NONE);
    let half = DEFAULT_SIZE / 2.0;
    assert_at(f.origin(f.selected()), 300.0 - half, 300.0 - half);
}

// T-18: targets follow the document and the viewport.

#[test]
fn t18_a_remote_guide_during_a_move_is_a_target_from_the_next_event() {
    let mut f = fixture();
    let a = f.rect(100.0, 100.0);
    f.hold([150.0, 150.0], [250.0, 150.0], NONE);
    assert_at(f.origin(a), 200.0, 100.0);
    let page = f.doc().pages()[0];
    f.session.apply_remote(&remote(vec![Op::InsertGuide {
        page,
        guide: Guide::new(GuideId::from_raw(7), GuideAxis::Vertical, 205.0),
        index: 0,
    }]));
    f.move_to([252.0, 150.0], NONE);
    assert_at(f.origin(a), 205.0, 100.0);
    f.up([252.0, 150.0], NONE);
    assert_at(f.origin(a), 205.0, 100.0);
}

#[test]
fn t18_a_viewport_change_during_a_move_changes_the_candidates() {
    let mut f = fixture();
    let a = f.rect(100.0, 100.0);
    // Below the canvas at first: y 700 – 800 is past 600.
    f.rect(700.0, 700.0);
    f.hold([150.0, 150.0], [150.0, 746.0], NONE);
    assert_at(f.origin(a), 100.0, 696.0);
    // Scrolled so that the node is in view: its top is a target.
    f.session
        .set_viewport(Viewport::new(Point::new(0.0, 300.0), 1.0));
    f.move_to([150.0, 747.0], NONE);
    assert_at(f.origin(a), 100.0, 700.0);
    f.up([150.0, 747.0], NONE);
    assert_at(f.origin(a), 100.0, 700.0);
}

// T-14: guides by the pointer (FR-26 – FR-29).

use crate::protocol::{Cursor, ReadoutKind};
use crate::session::guides::guide_color;
use crate::session::tools::accent;

fn accent_lines(f: &Fixture) -> usize {
    f.session
        .overlay()
        .items
        .iter()
        .filter(|item| matches!(item, OverlayItem::Line { color, .. } if *color == accent()))
        .count()
}

fn guide_lines(f: &Fixture) -> usize {
    f.session
        .overlay()
        .items
        .iter()
        .filter(|item| matches!(item, OverlayItem::Line { color, .. } if *color == guide_color()))
        .count()
}

#[test]
fn t14_a_drag_from_each_ruler_adds_a_guide_as_one_step_and_shows_guides() {
    let mut f = fixture();
    f.options(ViewOptionsPatch {
        guides: Some(false),
        ..ViewOptionsPatch::default()
    });
    let steps = f.undo_steps();
    f.ruler(GuideAxis::Horizontal, [300.0, -10.0]);
    f.move_to([300.0, 100.0], NONE);
    f.move_to([300.0, 200.4], NONE);
    // The preview follows the pointer, rounded to a whole unit (FR-28).
    assert_eq!(f.guides(), [(GuideAxis::Horizontal, 200.0)]);
    let tool = f.session.tool_state();
    assert_eq!(tool.cursor, Cursor::NsResize);
    let readout = tool.readout.unwrap();
    assert_eq!(readout.kind, ReadoutKind::Guide);
    assert_eq!(readout.value, [200.0, 0.0]);
    assert_eq!(accent_lines(&f), 1, "the dragged guide in the accent");
    f.up([300.0, 200.4], NONE);
    assert_eq!(f.guides(), [(GuideAxis::Horizontal, 200.0)]);
    assert_eq!(f.undo_steps(), steps + 1);
    assert_eq!(f.undo_label(), Some(Label::new("command.add_guide")));
    assert!(f.session.view_options().guides, "guides are turned on");
    assert!(f.session.tool_state().readout.is_none());
    assert_eq!(guide_lines(&f), 1);

    f.ruler(GuideAxis::Vertical, [-10.0, 300.0]);
    f.move_to([100.0, 300.0], NONE);
    f.move_to([350.2, 300.0], NONE);
    assert_eq!(f.session.tool_state().cursor, Cursor::EwResize);
    f.up([350.2, 300.0], NONE);
    assert_eq!(
        f.guides(),
        [(GuideAxis::Horizontal, 200.0), (GuideAxis::Vertical, 350.0)]
    );
    assert_eq!(f.undo_steps(), steps + 2);
    f.session.dispatch(Command::Undo).unwrap();
    assert_eq!(f.guides(), [(GuideAxis::Horizontal, 200.0)]);
}

#[test]
fn t14_released_outside_or_cancelled_or_clicked_adds_nothing() {
    let mut f = fixture();
    let steps = f.undo_steps();
    // Released above the canvas, outside along the axis of movement.
    f.ruler(GuideAxis::Horizontal, [300.0, -10.0]);
    f.move_to([300.0, 100.0], NONE);
    assert_eq!(f.guides().len(), 1, "previewed over the canvas");
    f.move_to([300.0, -5.0], NONE);
    assert!(f.guides().is_empty(), "not over the canvas");
    f.up([300.0, -5.0], NONE);
    // Escape.
    f.ruler(GuideAxis::Horizontal, [300.0, -10.0]);
    f.move_to([300.0, 100.0], NONE);
    f.key("Escape", "Escape", NONE, true);
    assert!(f.guides().is_empty());
    f.up([300.0, 100.0], NONE);
    // A press without a drag.
    f.ruler(GuideAxis::Vertical, [-10.0, 300.0]);
    f.up([-10.0, 300.0], NONE);
    assert!(f.guides().is_empty());
    assert_eq!(f.undo_steps(), steps);
}

#[test]
fn t14_any_tool_drags_from_a_ruler_and_a_read_only_session_adds_nothing() {
    let mut f = fixture();
    f.tool("chromavel.tool.rectangle");
    f.ruler(GuideAxis::Horizontal, [300.0, -10.0]);
    f.move_to([300.0, 100.0], NONE);
    f.move_to([300.0, 250.0], NONE);
    f.up([300.0, 250.0], NONE);
    assert_eq!(f.guides(), [(GuideAxis::Horizontal, 250.0)]);
    assert_eq!(f.doc().node_count(), 1, "no rectangle was drawn");

    let config = SessionConfig {
        read_only: true,
        ..SessionConfig::default()
    };
    let mut session = Session::new(config, Box::new(SequentialHost::new()));
    session
        .dispatch(Command::SetCanvasSize {
            size: [800.0, 600.0],
            device_pixel_ratio: 1.0,
            pixel_size: [800, 600],
        })
        .unwrap();
    let mut f = Fixture {
        session,
        artboard: f.artboard,
        time: 0.0,
    };
    f.ruler(GuideAxis::Horizontal, [300.0, -10.0]);
    f.move_to([300.0, 100.0], NONE);
    f.move_to([300.0, 250.0], NONE);
    assert!(f.session.tool_state().readout.is_none());
    f.up([300.0, 250.0], NONE);
    assert!(f.session.document().is_none());
}

#[test]
fn t14_the_select_tool_moves_a_guide_and_removes_it_by_dragging_out() {
    let mut f = fixture();
    f.guide(GuideAxis::Horizontal, 300.0);
    f.guide(GuideAxis::Vertical, 600.0);
    let steps = f.undo_steps();
    // The hover: cursor and accent (FR-29).
    f.hover([100.0, 303.0]);
    assert_eq!(f.session.tool_state().cursor, Cursor::NsResize);
    assert_eq!(accent_lines(&f), 1);
    f.hover([597.0, 100.0]);
    assert_eq!(f.session.tool_state().cursor, Cursor::EwResize);
    f.hover([100.0, 100.0]);
    assert_eq!(f.session.tool_state().cursor, Cursor::Default);
    assert_eq!(accent_lines(&f), 0);
    // Taken within reach of 4 px; the position is the pointer's (FR-28).
    f.drag([100.0, 303.0], [100.0, 407.3], NONE);
    assert_eq!(
        f.guides(),
        [(GuideAxis::Horizontal, 407.0), (GuideAxis::Vertical, 600.0)]
    );
    assert_eq!(f.undo_steps(), steps + 1);
    assert_eq!(f.undo_label(), Some(Label::new("command.move_guide")));
    assert!(
        f.session.selection().is_empty(),
        "no marquee selected anything"
    );
    // Removed by dragging out of the canvas, right of it.
    f.drag([600.0, 100.0], [900.0, 100.0], NONE);
    assert_eq!(f.guides(), [(GuideAxis::Horizontal, 407.0)]);
    assert_eq!(f.undo_steps(), steps + 2);
    assert_eq!(
        f.undo_label().map(|label| label.code),
        Some("command.remove_guide".to_owned())
    );
    // Undone exactly, in its place.
    f.session.dispatch(Command::Undo).unwrap();
    assert_eq!(
        f.guides(),
        [(GuideAxis::Horizontal, 407.0), (GuideAxis::Vertical, 600.0)]
    );
}

#[test]
fn t14_a_guide_wins_over_a_node_but_not_over_a_handle() {
    let mut f = fixture();
    let a = f.rect(100.0, 100.0);
    f.guide(GuideAxis::Horizontal, 150.0);
    // A click on the guide over the node changes nothing, the selection
    // included.
    f.down([150.0, 151.0], NONE);
    f.up([150.0, 151.0], NONE);
    assert!(f.session.selection().is_empty());
    // A drag moves the guide, not the node.
    f.drag([150.0, 151.0], [150.0, 180.0], NONE);
    assert_eq!(f.guides(), [(GuideAxis::Horizontal, 180.0)]);
    assert_at(f.origin(a), 100.0, 100.0);
    // A handle comes first: the bottom right one, 2 px from the guide.
    f.session
        .dispatch(Command::SetGuide {
            id: crate::session::guides::guides(f.doc(), f.doc().pages()[0])[0].id(),
            position: 202.0,
        })
        .unwrap();
    f.select(&[a]);
    f.hover([200.0, 200.0]);
    assert_ne!(f.session.tool_state().cursor, Cursor::NsResize);
    f.drag([200.0, 200.0], [250.0, 260.0], MOD);
    assert_eq!(f.guides(), [(GuideAxis::Horizontal, 202.0)]);
    assert_size(f.size(a), 150.0, 160.0);
}

#[test]
fn t14_locked_or_hidden_guides_and_other_tools_are_not_hit() {
    let mut f = fixture();
    f.guide(GuideAxis::Horizontal, 300.0);
    for patch in [
        ViewOptionsPatch {
            guides_locked: Some(true),
            ..ViewOptionsPatch::default()
        },
        ViewOptionsPatch {
            guides: Some(false),
            guides_locked: Some(false),
            ..ViewOptionsPatch::default()
        },
    ] {
        f.options(patch);
        f.hover([100.0, 301.0]);
        assert_eq!(f.session.tool_state().cursor, Cursor::Default);
        f.drag([100.0, 301.0], [100.0, 400.0], NONE);
        assert_eq!(f.guides(), [(GuideAxis::Horizontal, 300.0)]);
    }
    f.options(ViewOptionsPatch {
        guides: Some(true),
        ..ViewOptionsPatch::default()
    });
    f.tool("chromavel.tool.rectangle");
    f.drag([100.0, 301.0], [200.0, 400.0], MOD);
    assert_eq!(f.guides(), [(GuideAxis::Horizontal, 300.0)]);
    assert_eq!(f.doc().node_count(), 2, "the rectangle tool drew");
}

#[test]
fn t14_the_position_snaps_to_nodes_not_guides_and_mod_keeps_it_exact() {
    let mut f = fixture();
    f.rect(100.0, 100.0);
    f.guide(GuideAxis::Horizontal, 400.0);
    // 203 is 3 px from the node's bottom edge.
    f.ruler(GuideAxis::Horizontal, [300.0, -10.0]);
    f.move_to([300.0, 100.0], NONE);
    f.move_to([300.0, 203.0], NONE);
    assert!(f.smart_guides() >= 1, "the matched edge is shown");
    f.up([300.0, 203.0], NONE);
    assert_eq!(f.guides()[1], (GuideAxis::Horizontal, 200.0));
    // 402 is 2 px from the other guide: not snapped, rounded.
    f.ruler(GuideAxis::Horizontal, [300.0, -10.0]);
    f.move_to([300.0, 300.0], NONE);
    f.move_to([300.0, 402.4], NONE);
    f.up([300.0, 402.4], NONE);
    assert_eq!(f.guides()[2], (GuideAxis::Horizontal, 402.0));
    // Mod: neither snapped nor rounded.
    f.ruler(GuideAxis::Horizontal, [300.0, -10.0]);
    f.move_to([300.0, 100.0], MOD);
    f.move_to([300.0, 203.4], MOD);
    f.up([300.0, 203.4], MOD);
    assert_eq!(f.guides()[3], (GuideAxis::Horizontal, 203.4));
}

#[test]
fn t14_a_guide_removed_remotely_mid_drag_ends_the_drag_cleanly() {
    let mut f = fixture();
    f.guide(GuideAxis::Horizontal, 300.0);
    let id = crate::session::guides::guides(f.doc(), f.doc().pages()[0])[0].id();
    let page = f.doc().pages()[0];
    let steps = f.undo_steps();
    f.hold([100.0, 301.0], [100.0, 350.0], NONE);
    f.session
        .apply_remote(&remote(vec![Op::RemoveGuide { page, id }]));
    f.move_to([100.0, 380.0], NONE);
    f.up([100.0, 380.0], NONE);
    assert!(f.guides().is_empty());
    assert_eq!(f.undo_steps(), steps, "nothing recorded");
}

#[test]
fn t14_at_the_limit_a_ruler_drag_shows_no_guide_and_reports_it_once() {
    let mut f = fixture();
    for k in 0..chromavel_core::MAX_GUIDES_PER_PAGE {
        #[allow(clippy::cast_precision_loss, reason = "small counts")]
        f.guide(GuideAxis::Vertical, k as f64);
    }
    f.session.drain_events();
    let steps = f.undo_steps();
    f.ruler(GuideAxis::Horizontal, [300.0, -10.0]);
    f.move_to([300.0, 100.0], NONE);
    f.move_to([300.0, 200.0], NONE);
    f.move_to([300.0, 300.0], NONE);
    f.up([300.0, 300.0], NONE);
    assert_eq!(f.guides().len(), chromavel_core::MAX_GUIDES_PER_PAGE);
    assert_eq!(f.undo_steps(), steps);
    let notices = f
        .session
        .drain_events()
        .into_iter()
        .filter(|event| {
            matches!(event, crate::protocol::EngineEvent::Notice { notice } if notice.code == "guide.limit")
        })
        .count();
    assert_eq!(notices, 1);
}
