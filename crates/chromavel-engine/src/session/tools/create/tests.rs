//! The shape tools through the session's input (SPEC-EDT-004 T-2 – T-6).

use chromavel_core::{Affine, Document, Node, NodeId, NodeKind, ParentRef, ShapeGeometry, Size};

use super::*;
use crate::protocol::{
    Command, Cursor, InputEvent, Modifiers, PointerButton, PointerType, ReadoutKind, SelectMode,
    SessionConfig,
};
use crate::render::Viewport;
use crate::session::{SequentialHost, Session};

const SELECT: &str = "chromavel.tool.select";

struct Fixture {
    session: Session,
    artboard: NodeId,
    time: f64,
}

fn fixture_with(read_only: bool) -> Fixture {
    let config = SessionConfig {
        read_only,
        ..SessionConfig::default()
    };
    let mut session = Session::new(config, Box::new(SequentialHost::new()));
    let artboard = session
        .dispatch(Command::NewDocument {
            name: "Creation".to_owned(),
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

fn fixture() -> Fixture {
    fixture_with(false)
}

fn mods(shift: bool, alt: bool) -> Modifiers {
    Modifiers {
        shift,
        alt,
        command: false,
    }
}

fn none() -> Modifiers {
    Modifiers::default()
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

impl Fixture {
    fn doc(&self) -> &Document {
        self.session.document().unwrap()
    }

    fn tool(&mut self, kind: CreationKind) {
        self.session
            .dispatch(Command::SetTool {
                tool: kind.tool_id().to_owned(),
            })
            .unwrap();
    }

    fn active(&self) -> String {
        self.session.tool_state().active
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

    /// Presses at `from`, moves through the midpoint to `to`, and releases.
    fn drag(&mut self, from: [f64; 2], to: [f64; 2], modifiers: Modifiers) {
        self.down(from, modifiers);
        self.move_to(
            [(from[0] + to[0]) / 2.0, (from[1] + to[1]) / 2.0],
            modifiers,
        );
        self.move_to(to, modifiers);
        self.up(to, modifiers);
    }

    fn click(&mut self, at: [f64; 2]) {
        self.down(at, none());
        self.up(at, none());
    }

    fn key(&mut self, key: &str, code: &str, modifiers: Modifiers) {
        self.input(InputEvent::KeyDown {
            key: key.to_owned(),
            code: code.to_owned(),
            modifiers,
            repeat: false,
        });
    }

    fn children(&self) -> Vec<NodeId> {
        self.doc().children(ParentRef::Node(self.artboard)).to_vec()
    }

    /// The single selected node, which must be a child of the artboard.
    fn created(&self) -> &Node {
        let selection = self.session.selection();
        assert_eq!(selection.len(), 1, "one node selected");
        let node = self.doc().node(selection[0]).unwrap();
        assert_eq!(node.parent(), ParentRef::Node(self.artboard));
        node
    }

    fn shape_of(&self, node: &Node) -> (Affine, Size, ShapeGeometry) {
        let NodeKind::Shape(shape) = node.kind() else {
            panic!("not a shape: {node:?}");
        };
        (node.transform(), shape.size(), shape.geometry())
    }

    fn shape(&self) -> (Affine, Size, ShapeGeometry) {
        self.shape_of(self.created())
    }

    fn undo_steps(&self) -> usize {
        self.session.history().undo_transactions().count()
    }
}

fn assert_box(f: &Fixture, origin: (f64, f64), size: (f64, f64)) {
    let (transform, actual, _) = f.shape();
    let expected = Affine::translate(origin);
    assert!(
        transform
            .as_coeffs()
            .into_iter()
            .zip(expected.as_coeffs())
            .all(|(a, b)| close(a, b)),
        "{transform:?} != {expected:?}"
    );
    assert!(
        close(actual.width, size.0) && close(actual.height, size.1),
        "{actual:?} != {size:?}"
    );
}

#[test]
fn creation_tools_are_registered_after_select_and_hand() {
    let f = fixture();
    assert_eq!(
        f.session.tool_state().tools,
        [
            SELECT,
            "chromavel.tool.hand",
            "chromavel.tool.rectangle",
            "chromavel.tool.ellipse",
            "chromavel.tool.line",
            "chromavel.tool.polygon",
            "chromavel.tool.star",
            "chromavel.tool.text",
            "chromavel.tool.artboard",
        ]
    );
}

#[test]
fn t2_each_shape_tool_draws_the_dragged_box_with_its_defaults() {
    let mut f = fixture();
    for kind in [
        CreationKind::Rectangle,
        CreationKind::Ellipse,
        CreationKind::Polygon,
        CreationKind::Star,
    ] {
        f.tool(kind);
        f.drag([100.0, 100.0], [300.0, 250.0], none());
        assert_box(&f, (100.0, 100.0), (200.0, 150.0));
        let node = f.created();
        assert_eq!(node.name(), format!("{} 1", kind.name()));
        let NodeKind::Shape(shape) = node.kind() else {
            unreachable!()
        };
        assert_eq!(
            shape,
            &creation::default_shape(kind.geometry().unwrap(), Size::new(200.0, 150.0))
        );
    }
    assert_eq!(f.children().len(), 4);
}

#[test]
fn t2_a_click_places_a_default_shape_centered_and_names_are_numbered() {
    let mut f = fixture();
    f.tool(CreationKind::Rectangle);
    f.click([500.0, 400.0]);
    assert_box(&f, (450.0, 350.0), (100.0, 100.0));
    assert_eq!(f.created().name(), "Rectangle 1");
    f.tool(CreationKind::Rectangle);
    f.click([200.0, 200.0]);
    assert_eq!(f.created().name(), "Rectangle 2");
}

#[test]
fn t2_drawing_where_no_artboard_is_puts_the_node_on_the_page() {
    let mut f = fixture();
    f.session
        .set_viewport(Viewport::new(Point::new(900.0, 0.0), 1.0));
    f.tool(CreationKind::Ellipse);
    f.drag([200.0, 100.0], [300.0, 200.0], none());
    let id = f.session.selection()[0];
    let node = f.doc().node(id).unwrap();
    assert!(matches!(node.parent(), ParentRef::Page(_)));
    assert_eq!(node.transform(), Affine::translate((1100.0, 100.0)));
}

#[test]
fn t3_shift_draws_squares_alt_draws_from_the_center() {
    let mut f = fixture();
    let cases = [
        // Shift: the larger side, toward the pointer, in each quadrant.
        (
            mods(true, false),
            [500.0, 350.0],
            (300.0, 300.0),
            (200.0, 200.0),
        ),
        (
            mods(true, false),
            [100.0, 250.0],
            (100.0, 100.0),
            (200.0, 200.0),
        ),
        (
            mods(true, false),
            [250.0, 100.0],
            (100.0, 100.0),
            (200.0, 200.0),
        ),
        (
            mods(true, false),
            [380.0, 100.0],
            (300.0, 100.0),
            (200.0, 200.0),
        ),
        // Alt: the press is the center.
        (
            mods(false, true),
            [400.0, 350.0],
            (200.0, 250.0),
            (200.0, 100.0),
        ),
        // Both.
        (
            mods(true, true),
            [400.0, 350.0],
            (200.0, 200.0),
            (200.0, 200.0),
        ),
    ];
    for (modifiers, to, origin, size) in cases {
        f.tool(CreationKind::Rectangle);
        f.drag([300.0, 300.0], to, modifiers);
        assert_box(&f, origin, size);
    }
}

#[test]
fn t3_modifiers_change_during_the_drag_and_sides_keep_a_minimum() {
    let mut f = fixture();
    f.tool(CreationKind::Rectangle);
    f.down([100.0, 100.0], none());
    f.move_to([200.0, 120.0], none());
    f.move_to([300.0, 150.0], none());
    // Shift pressed mid-drag: the preview becomes a square at once.
    f.key("Shift", "ShiftLeft", mods(true, false));
    let preview = f.doc().node(f.children()[0]).unwrap();
    assert_eq!(f.shape_of(preview).1, Size::new(200.0, 200.0));
    f.up([300.0, 150.0], mods(true, false));
    assert_box(&f, (100.0, 100.0), (200.0, 200.0));
    // A drag straight down keeps a width of 1.
    f.tool(CreationKind::Rectangle);
    f.drag([100.0, 100.0], [100.0, 300.0], none());
    assert_box(&f, (100.0, 100.0), (1.0, 200.0));
}

#[test]
fn t4_the_line_tool_draws_snaps_and_reports_its_length() {
    let mut f = fixture();
    f.tool(CreationKind::Line);
    f.down([100.0, 100.0], none());
    f.move_to([150.0, 100.0], none());
    f.move_to([200.0, 100.0], none());
    let readout = f.session.tool_state().readout.unwrap();
    assert_eq!(readout.kind, ReadoutKind::Length);
    assert!(close(readout.value[0], 100.0) && close(readout.value[1], 0.0));
    f.up([200.0, 100.0], none());
    assert!(f.session.tool_state().readout.is_none());
    assert_box(&f, (100.0, 100.0), (100.0, 0.0));
    let NodeKind::Shape(line) = f.created().kind() else {
        unreachable!()
    };
    assert!(line.fill().is_none() && line.stroke().is_some());

    // Shift: 42° snaps to 45°, keeping the length.
    f.tool(CreationKind::Line);
    f.drag([100.0, 100.0], [200.0, 190.0], mods(true, false));
    let (transform, size, _) = f.shape();
    let [a, b, ..] = transform.as_coeffs();
    assert!(close(b.atan2(a), std::f64::consts::FRAC_PI_4));
    assert!(close(size.width, 100.0f64.hypot(90.0)));

    // Alt: the press is the center.
    f.tool(CreationKind::Line);
    f.drag([100.0, 100.0], [150.0, 100.0], mods(false, true));
    assert_box(&f, (50.0, 100.0), (100.0, 0.0));

    // A click: 100 units long, horizontal, centered.
    f.tool(CreationKind::Line);
    f.click([500.0, 500.0]);
    assert_box(&f, (450.0, 500.0), (100.0, 0.0));
}

#[test]
fn t4_box_shapes_report_their_size_while_drawn() {
    let mut f = fixture();
    f.tool(CreationKind::Star);
    f.down([100.0, 100.0], none());
    f.move_to([200.0, 200.0], none());
    f.move_to([260.0, 180.0], none());
    let readout = f.session.tool_state().readout.unwrap();
    assert_eq!(readout.kind, ReadoutKind::Size);
    assert_eq!(readout.value, [160.0, 80.0]);
    assert_eq!(readout.at, [260.0, 180.0]);
}

#[test]
fn t5_each_creation_is_one_step_and_escape_or_cancel_records_nothing() {
    let mut f = fixture();
    let before = f.undo_steps();
    f.tool(CreationKind::Rectangle);
    f.drag([100.0, 100.0], [300.0, 300.0], none());
    assert_eq!(f.undo_steps(), before + 1);
    let first = f.session.selection().to_vec();

    // Escape mid-drag removes the preview; the tool stays.
    f.tool(CreationKind::Ellipse);
    f.down([400.0, 400.0], none());
    f.move_to([450.0, 450.0], none());
    f.move_to([500.0, 500.0], none());
    assert_eq!(f.children().len(), 2, "previewed");
    f.key("Escape", "Escape", none());
    assert_eq!(f.children().len(), 1);
    assert_eq!(f.undo_steps(), before + 1);
    assert_eq!(f.active(), CreationKind::Ellipse.tool_id());
    assert_eq!(f.session.selection(), first.as_slice());
    assert!(f.session.tool_state().readout.is_none());

    // A cancelled pointer does the same.
    f.down([400.0, 400.0], none());
    f.move_to([450.0, 450.0], none());
    f.move_to([500.0, 500.0], none());
    f.input(InputEvent::PointerCancel { pointer_id: 1 });
    assert_eq!(f.children().len(), 1);
    assert_eq!(f.undo_steps(), before + 1);

    // Undo restores the selection before the creation; redo the new node.
    f.click([600.0, 500.0]);
    assert_eq!(f.undo_steps(), before + 2);
    let second = f.session.selection().to_vec();
    assert_ne!(second, first);
    f.session.dispatch(Command::Undo).unwrap();
    assert_eq!(f.session.selection(), first.as_slice());
    assert_eq!(f.children().len(), 1);
    f.session.dispatch(Command::Redo).unwrap();
    assert_eq!(f.session.selection(), second.as_slice());
}

#[test]
fn t6_the_tool_returns_to_select_unless_locked() {
    let mut f = fixture();
    f.tool(CreationKind::Polygon);
    f.click([100.0, 100.0]);
    assert_eq!(f.active(), SELECT);
    assert!(!f.session.tool_state().locked);

    f.session
        .dispatch(Command::SetToolLock { locked: true })
        .unwrap();
    assert!(f.session.tool_state().locked);
    f.tool(CreationKind::Polygon);
    f.click([300.0, 100.0]);
    f.drag([100.0, 300.0], [200.0, 400.0], none());
    assert_eq!(f.active(), CreationKind::Polygon.tool_id());
    assert_eq!(f.children().len(), 3);

    // Escape with no gesture returns to select; the selection is kept.
    let selection = f.session.selection().to_vec();
    f.key("Escape", "Escape", none());
    assert_eq!(f.active(), SELECT);
    assert_eq!(f.session.selection(), selection.as_slice());
}

#[test]
fn t6_enter_places_at_the_canvas_center_above_the_selected_child() {
    let mut f = fixture();
    f.tool(CreationKind::Rectangle);
    f.click([100.0, 100.0]);
    let first = f.session.selection()[0];
    f.tool(CreationKind::Rectangle);
    f.click([700.0, 100.0]);
    f.session
        .dispatch(Command::Select {
            ids: vec![first],
            mode: SelectMode::Replace,
        })
        .unwrap();
    f.tool(CreationKind::Ellipse);
    f.key("Enter", "Enter", none());
    // The canvas is 800 × 600 at zoom 1 from the origin.
    assert_box(&f, (350.0, 250.0), (100.0, 100.0));
    let id = f.session.selection()[0];
    assert_eq!(f.children()[1], id, "directly above the selected node");
    assert_eq!(f.active(), SELECT);
}

#[test]
fn t6_creation_tools_ignore_nodes_under_the_pointer_and_show_a_crosshair() {
    let mut f = fixture();
    f.tool(CreationKind::Rectangle);
    f.click([100.0, 100.0]);
    let existing = f.session.selection()[0];
    f.tool(CreationKind::Ellipse);
    assert_eq!(f.session.tool_state().cursor, Cursor::Crosshair);
    f.input(InputEvent::PointerMove {
        pointer_id: 1,
        position: [100.0, 100.0],
        buttons: 0,
        modifiers: none(),
        pointer_type: PointerType::Mouse,
        pressure: None,
        coalesced: Vec::new(),
    });
    assert!(f.session.overlay().items.is_empty(), "no hover outline");
    // Pressing on the rectangle draws over it and leaves it in place.
    f.drag([100.0, 100.0], [150.0, 150.0], none());
    assert_ne!(f.session.selection()[0], existing);
    assert_eq!(
        f.doc().node(existing).unwrap().transform(),
        Affine::translate((50.0, 50.0))
    );
}

#[test]
fn t6_nothing_is_created_read_only_or_without_a_document() {
    let mut f = fixture_with(true);
    f.tool(CreationKind::Rectangle);
    f.click([100.0, 100.0]);
    f.drag([100.0, 100.0], [200.0, 200.0], none());
    f.key("Enter", "Enter", none());
    assert!(f.children().is_empty());
    assert_eq!(f.undo_steps(), 0);

    let mut session = Session::new(SessionConfig::default(), Box::new(SequentialHost::new()));
    session
        .dispatch(Command::SetTool {
            tool: CreationKind::Line.tool_id().to_owned(),
        })
        .unwrap();
    session.handle_input(InputEvent::KeyDown {
        key: "Enter".to_owned(),
        code: "Enter".to_owned(),
        modifiers: none(),
        repeat: false,
    });
    assert!(session.document().is_none());
}

fn text_of(f: &Fixture) -> (Affine, chromavel_core::TextData) {
    let node = f.created();
    let NodeKind::Text(text) = node.kind() else {
        panic!("not text: {node:?}");
    };
    (node.transform(), text.clone())
}

#[test]
fn t7_a_text_click_places_auto_width_text_at_the_click() {
    let mut f = fixture();
    f.tool(CreationKind::Text);
    assert_eq!(f.session.tool_state().cursor, Cursor::Text);
    f.click([120.0, 80.0]);
    let (transform, text) = text_of(&f);
    assert_eq!(transform, Affine::translate((120.0, 80.0)));
    assert_eq!(text.box_mode(), TextBoxMode::AutoWidth);
    assert_eq!(text, creation::default_text(TextBoxMode::AutoWidth));
    assert_eq!(text.content(), "");
    assert_eq!(text.style().size(), 32.0_f64);
    assert_eq!(text.style().weight(), 400);
    assert_eq!(text.align(), chromavel_core::TextAlign::Start);
    assert_eq!(f.created().name(), "Text 1");
    assert_eq!(f.active(), SELECT);
    // Edited at once; recorded with the first edit (SPEC-TYP-002 FR-6, FR-22).
    let id = f.created().id();
    assert_eq!(f.session.text_editing(), Some(id));
    assert_eq!(f.undo_steps(), 0);
    f.input(InputEvent::TextInput {
        text: "Hi".to_owned(),
    });
    f.session.dispatch(Command::EndTextEdit).unwrap();
    assert_eq!(f.undo_steps(), 1);
    assert_eq!(
        f.session.history().state().undo_label.map(|l| l.code),
        Some("command.insert_node".to_owned())
    );
}

#[test]
fn t7_a_text_drag_places_fixed_width_text_at_the_dragged_corner() {
    let mut f = fixture();
    f.tool(CreationKind::Text);
    // Dragged up and to the left, with modifiers that have no effect.
    f.drag([400.0, 300.0], [150.0, 250.0], mods(true, true));
    let (transform, text) = text_of(&f);
    assert_eq!(transform, Affine::translate((150.0, 250.0)));
    assert_eq!(text.box_mode(), TextBoxMode::FixedWidth { width: 250.0 });
    f.input(InputEvent::TextInput {
        text: "a".to_owned(),
    });
    // A vertical drag keeps a width of 1.
    f.tool(CreationKind::Text);
    f.drag([100.0, 100.0], [100.0, 300.0], none());
    assert_eq!(
        text_of(&f).1.box_mode(),
        TextBoxMode::FixedWidth { width: 1.0 }
    );
    f.input(InputEvent::TextInput {
        text: "b".to_owned(),
    });
    f.session.dispatch(Command::EndTextEdit).unwrap();
    assert_eq!(f.undo_steps(), 2);
}

#[test]
fn t7_enter_centers_a_text_box_at_the_canvas_center() {
    let mut f = fixture();
    f.tool(CreationKind::Text);
    f.key("Enter", "Enter", none());
    let id = f.session.selection()[0];
    let doc = f.doc();
    let extents = f.session.typesetter().extents(doc);
    let bounds = doc.geometry_bounds(id, &extents).unwrap();
    let center = doc.local_to_page(id).unwrap() * bounds.center();
    assert!(
        close(center.x, 400.0) && close(center.y, 300.0),
        "{center:?}"
    );
    assert_eq!(text_of(&f).1.box_mode(), TextBoxMode::AutoWidth);
}

// SPEC-EDT-006 T-9: the last-used style of each creation tool (FR-33 – FR-35).

fn param(name: &str) -> String {
    format!("chromavel.props.{name}")
}

const RED: [f32; 4] = [1.0, 0.0, 0.0, 1.0];
const BLUE: [f32; 4] = [0.0, 0.0, 1.0, 1.0];

impl Fixture {
    fn set(&mut self, name: &str, value: crate::protocol::ParamValue) {
        self.session
            .dispatch(Command::SetParam {
                ids: None,
                param: param(name),
                value,
                interaction: None,
            })
            .unwrap();
    }

    fn color(&mut self, name: &str, color: [f32; 4]) {
        self.set(name, crate::protocol::ParamValue::Color(color));
    }

    fn number(&mut self, name: &str, number: f64) {
        self.set(name, crate::protocol::ParamValue::Number(number));
    }

    fn data(&self) -> chromavel_core::ShapeData {
        match self.created().kind() {
            NodeKind::Shape(shape) => shape.clone(),
            other => panic!("not a shape: {other:?}"),
        }
    }

    fn draw(&mut self, kind: CreationKind, from: [f64; 2], to: [f64; 2]) {
        self.tool(kind);
        self.drag(from, to, none());
    }
}

fn solid(color: [f32; 4]) -> chromavel_core::Paint {
    chromavel_core::Paint::Solid(chromavel_core::Color::new(
        color[0], color[1], color[2], color[3],
    ))
}

/// The fill, the stroke's paint and width, and the corner radius of `shape`.
fn style_of(
    shape: &chromavel_core::ShapeData,
) -> (
    Option<chromavel_core::Paint>,
    Option<(chromavel_core::Paint, f64)>,
    ShapeGeometry,
) {
    (
        shape.fill().cloned(),
        shape
            .stroke()
            .map(|stroke| (stroke.paint().clone(), stroke.width())),
        shape.geometry(),
    )
}

#[test]
fn t9_a_rectangle_styled_in_the_panel_styles_the_next_rectangles_only() {
    let mut f = fixture();
    f.draw(CreationKind::Rectangle, [100.0, 100.0], [200.0, 180.0]);
    f.color("fill.color", RED);
    f.set("stroke.enabled", crate::protocol::ParamValue::Bool(true));
    f.number("stroke.width", 4.0);
    f.number("rectangle.cornerRadius", 12.0);
    let styled = style_of(&f.data());
    assert_eq!(styled.0, Some(solid(RED)));
    assert_eq!(styled.1.as_ref().map(|s| s.1), Some(4.0));
    // Drawn, placed by a click, placed by Enter: each has the style, at its own size.
    f.draw(CreationKind::Rectangle, [300.0, 100.0], [360.0, 140.0]);
    assert_eq!(style_of(&f.data()), styled);
    assert_box(&f, (300.0, 100.0), (60.0, 40.0));
    f.tool(CreationKind::Rectangle);
    f.click([500.0, 400.0]);
    assert_eq!(style_of(&f.data()), styled);
    f.tool(CreationKind::Rectangle);
    f.key("Enter", "Enter", none());
    assert_eq!(style_of(&f.data()), styled);
    // Another tool keeps its own defaults.
    f.draw(CreationKind::Ellipse, [100.0, 300.0], [200.0, 380.0]);
    assert_eq!(
        f.data(),
        creation::default_shape(ShapeGeometry::Ellipse, Size::new(100.0, 80.0))
    );
    // A line's stroke changed is the line tool's, not the rectangle's.
    f.draw(CreationKind::Line, [100.0, 500.0], [300.0, 500.0]);
    f.color("stroke.color", BLUE);
    f.draw(CreationKind::Rectangle, [600.0, 100.0], [700.0, 200.0]);
    assert_eq!(style_of(&f.data()), styled);
    f.draw(CreationKind::Line, [100.0, 600.0], [300.0, 600.0]);
    assert_eq!(style_of(&f.data()).1.map(|s| s.0), Some(solid(BLUE)));
}

#[test]
fn t9_a_fill_turned_off_gives_new_nodes_no_fill() {
    let mut f = fixture();
    f.draw(CreationKind::Polygon, [100.0, 100.0], [200.0, 200.0]);
    f.number("polygon.sides", 6.0);
    f.set("fill.enabled", crate::protocol::ParamValue::Bool(false));
    f.draw(CreationKind::Polygon, [300.0, 100.0], [400.0, 200.0]);
    let shape = f.data();
    assert_eq!(shape.fill(), None);
    assert_eq!(shape.geometry(), ShapeGeometry::Polygon { sides: 6 });
    // Still selected, as every new node is.
    assert_eq!(f.session.selection().len(), 1);
}

#[test]
fn t9_a_text_style_styles_the_next_text() {
    let mut f = fixture();
    f.tool(CreationKind::Text);
    f.click([100.0, 100.0]);
    f.input(InputEvent::TextInput {
        text: "Hi".to_owned(),
    });
    f.session.dispatch(Command::EndTextEdit).unwrap();
    f.number("text.size", 48.0);
    f.set(
        "text.align",
        crate::protocol::ParamValue::Text("center".to_owned()),
    );
    f.color("text.color", RED);
    f.tool(CreationKind::Text);
    f.click([100.0, 400.0]);
    let (_, text) = text_of(&f);
    assert_eq!(text.content(), "");
    assert_eq!(text.box_mode(), TextBoxMode::AutoWidth);
    assert_eq!(text.style().size(), 48.0_f64);
    assert_eq!(text.align(), chromavel_core::TextAlign::Center);
    assert_eq!(text.style().fill(), &solid(RED));
    // A rectangle drawn after keeps its defaults.
    f.session.dispatch(Command::EndTextEdit).unwrap();
    f.draw(CreationKind::Rectangle, [300.0, 300.0], [400.0, 400.0]);
    assert_eq!(
        f.data(),
        creation::default_shape(
            ShapeGeometry::Rectangle {
                corner_radii: [0.0; 4]
            },
            Size::new(100.0, 100.0)
        )
    );
}

#[test]
fn t9_only_recorded_edits_are_remembered_and_undo_forgets_nothing() {
    let mut f = fixture();
    let default = style_of(&creation::default_shape(
        ShapeGeometry::Rectangle {
            corner_radii: [0.0; 4],
        },
        Size::new(1.0, 1.0),
    ));
    f.draw(CreationKind::Rectangle, [100.0, 100.0], [200.0, 200.0]);
    // A cancelled interaction is not remembered.
    f.session
        .dispatch(Command::BeginInteraction { interaction: 7 })
        .unwrap();
    f.session
        .dispatch(Command::SetParam {
            ids: None,
            param: param("fill.color"),
            value: crate::protocol::ParamValue::Color(BLUE),
            interaction: Some(7),
        })
        .unwrap();
    f.session
        .dispatch(Command::CancelInteraction { interaction: 7 })
        .unwrap();
    f.draw(CreationKind::Rectangle, [300.0, 100.0], [400.0, 200.0]);
    assert_eq!(style_of(&f.data()), default);
    // A committed one is.
    f.session
        .dispatch(Command::BeginInteraction { interaction: 8 })
        .unwrap();
    f.session
        .dispatch(Command::SetParam {
            ids: None,
            param: param("fill.color"),
            value: crate::protocol::ParamValue::Color(BLUE),
            interaction: Some(8),
        })
        .unwrap();
    f.session
        .dispatch(Command::CommitInteraction { interaction: 8 })
        .unwrap();
    f.draw(CreationKind::Rectangle, [500.0, 100.0], [600.0, 200.0]);
    assert_eq!(style_of(&f.data()).0, Some(solid(BLUE)));
    // A recorded edit, then undone: still remembered; undo itself remembers nothing.
    f.color("fill.color", RED);
    f.session.dispatch(Command::Undo).unwrap();
    f.draw(CreationKind::Rectangle, [700.0, 100.0], [800.0, 200.0]);
    assert_eq!(style_of(&f.data()).0, Some(solid(RED)));
    // A style edit that changes nothing is not a history step and remembers nothing new.
    let steps = f.undo_steps();
    f.color("fill.color", RED);
    assert_eq!(f.undo_steps(), steps);
}

#[test]
fn t9_the_styles_survive_a_new_document() {
    let mut f = fixture();
    f.draw(CreationKind::Star, [100.0, 100.0], [200.0, 200.0]);
    f.color("fill.color", RED);
    let artboard = f
        .session
        .dispatch(Command::NewDocument {
            name: "Second".to_owned(),
            page_name: "Page 1".to_owned(),
            artboard_name: "Artboard".to_owned(),
            artboard_size: [1000.0, 1000.0],
            background: None,
        })
        .unwrap()
        .created[0];
    f.artboard = artboard;
    f.session.set_viewport(Viewport::new(Point::ORIGIN, 1.0));
    f.draw(CreationKind::Star, [100.0, 100.0], [200.0, 200.0]);
    assert_eq!(f.data().fill(), Some(&solid(RED)));
}
