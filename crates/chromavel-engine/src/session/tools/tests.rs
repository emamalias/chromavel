//! The tool system through the session (SPEC-EDT-003 T-2 – T-7, T-15).

use std::cell::RefCell;
use std::rc::Rc;

use chromavel_core::{
    Affine, BlendMode, Document, ExtensionMap, History, HitScope, Label, NodeId, NodeKind, Op,
    ParentRef, Point, PropPatch, ShapeData, ShapeGeometry, Size, Vec2,
};

use super::{HandTool, SelectTool, Tool, ToolContext, ToolInput, ToolView};
use crate::protocol::{
    Command, Cursor, EngineEvent, InputEvent, Modifiers, NewNode, PointerButton, PointerType,
    Query, QueryResult, SelectMode, SessionConfig, ViewModelKind, ViewModelPatch, codes,
};
use crate::render::{OverlayItem, OverlayList};
use crate::session::{SequentialHost, Session};

const MOVE: &str = "test.tool.move";

/// What the test tool saw, shared with the test.
type Log = Rc<RefCell<Vec<String>>>;

/// Moves the selection by the drag, through an interaction; hovering a node
/// shows the pointer cursor.
#[derive(Debug)]
struct MoveTool {
    log: Log,
    /// Selected nodes' transforms at the drag's start.
    originals: Vec<(NodeId, Affine)>,
    dragging: bool,
    hovering: bool,
}

impl MoveTool {
    fn boxed(log: &Log) -> Box<dyn Tool> {
        Box::new(Self {
            log: Rc::clone(log),
            originals: Vec::new(),
            dragging: false,
            hovering: false,
        })
    }

    fn preview(&self, ctx: &mut ToolContext<'_>, start: Point, position: Point) {
        let zoom = ctx.view().viewport.zoom;
        let delta = (position - start) / zoom;
        let ops = self
            .originals
            .iter()
            .map(|&(id, transform)| {
                let mut patch = PropPatch::default();
                patch.common.transform = Some(Affine::translate(delta) * transform);
                Op::SetProps { id, patch }
            })
            .collect();
        ctx.preview(ops, Label::new("command.move"))
            .expect("the preview applies");
    }
}

impl Tool for MoveTool {
    fn id(&self) -> &str {
        MOVE
    }

    fn on_input(&mut self, ctx: &mut ToolContext<'_>, input: &ToolInput) {
        self.log.borrow_mut().push(format!("{input:?}"));
        match input {
            ToolInput::Hover { position, .. } => {
                // Artboards are hit behind their content (SPEC-ENG-005); only
                // other nodes count.
                let hits = ctx.hit(*position, HitScope::Deep);
                let doc = ctx.view().document;
                self.hovering = hits.iter().any(|&id| {
                    doc.and_then(|doc| doc.node(id))
                        .is_some_and(|node| !matches!(node.kind(), NodeKind::Artboard(_)))
                });
            }
            ToolInput::Leave => self.hovering = false,
            ToolInput::DragStart {
                start, position, ..
            } => {
                let view = ctx.view();
                let Some(doc) = view.document else { return };
                self.originals = view
                    .selection
                    .iter()
                    .filter_map(|&id| Some((id, doc.node(id)?.transform())))
                    .collect();
                if ctx.begin_interaction().is_ok() {
                    self.dragging = true;
                    self.preview(ctx, *start, *position);
                }
            }
            ToolInput::Drag {
                start, position, ..
            } if self.dragging => self.preview(ctx, *start, *position),
            ToolInput::DragEnd {
                start, position, ..
            } if self.dragging => {
                self.preview(ctx, *start, *position);
                ctx.commit_interaction();
                self.dragging = false;
            }
            _ => {}
        }
    }

    fn cursor(&self) -> Cursor {
        if self.dragging {
            Cursor::Move
        } else if self.hovering {
            Cursor::Pointer
        } else {
            Cursor::Crosshair
        }
    }

    /// A frame around each selected 100 × 100 shape, in canvas CSS pixels.
    fn overlay(&self, view: &ToolView<'_>, out: &mut OverlayList) {
        let Some(doc) = view.document else { return };
        for &id in view.selection {
            let Some(node) = doc.node(id) else { continue };
            let at = (node.transform().translation() - view.viewport.origin.to_vec2())
                * view.viewport.zoom;
            out.push(OverlayItem::Rect {
                rect: chromavel_core::Rect::from_origin_size(
                    at.to_point(),
                    (100.0 * view.viewport.zoom, 100.0 * view.viewport.zoom),
                ),
                fill: None,
                stroke: Some(chromavel_core::Color::new(0.0, 0.5, 1.0, 1.0)),
            });
        }
    }

    fn cancel(&mut self) {
        self.log.borrow_mut().push("cancel".to_owned());
        self.dragging = false;
    }
}

/// A session with the test tool registered after the built-in ones, a new
/// document holding a selected shape (not in read-only sessions, which cannot
/// insert one), an 800 × 600 canvas and the page's origin at its top-left at
/// 100%.
fn session_with(config: SessionConfig) -> (Session, Option<NodeId>, Log) {
    let mut session = Session::new(config, Box::new(SequentialHost::new()));
    let log = Log::default();
    session.register_tool(MoveTool::boxed(&log)).unwrap();
    session.dispatch(new_document()).unwrap();
    let shape = (!session.config().read_only).then(|| insert_shape(&mut session));
    session
        .dispatch(Command::SetCanvasSize {
            size: [800.0, 600.0],
            device_pixel_ratio: 1.0,
            pixel_size: [800, 600],
        })
        .unwrap();
    session.set_viewport(crate::render::Viewport::new(Point::ORIGIN, 1.0));
    session.drain_events();
    (session, shape, log)
}

fn new_document() -> Command {
    Command::NewDocument {
        name: "Poster".to_owned(),
        page_name: "Page 1".to_owned(),
        artboard_name: "Artboard".to_owned(),
        artboard_size: [1000.0, 1000.0],
        background: None,
    }
}

/// A 100 × 100 rectangle at (100, 100) on the artboard, selected.
fn insert_shape(session: &mut Session) -> NodeId {
    let artboard = session.document().unwrap().children(ParentRef::Page(
        *session.document().unwrap().pages().first().unwrap(),
    ))[0];
    let shape = session
        .dispatch(Command::InsertNode {
            node: NewNode {
                name: "Rectangle".to_owned(),
                transform: [1.0, 0.0, 0.0, 1.0, 100.0, 100.0],
                opacity: 1.0,
                blend_mode: BlendMode::Normal,
                visible: true,
                locked: false,
                kind: NodeKind::Shape(ShapeData::new(
                    ShapeGeometry::Rectangle {
                        corner_radii: [0.0; 4],
                    },
                    Size::new(100.0, 100.0),
                )),
                extensions: ExtensionMap::new(),
            },
            parent: ParentRef::Node(artboard),
            index: None,
        })
        .unwrap()
        .created[0];
    session
        .dispatch(Command::Select {
            ids: vec![shape],
            mode: SelectMode::Replace,
        })
        .unwrap();
    shape
}

fn session() -> (Session, NodeId, Log) {
    let (session, shape, log) = session_with(SessionConfig::default());
    (session, shape.unwrap(), log)
}

fn down(session: &mut Session, button: PointerButton, at: [f64; 2], time: f64) {
    session.handle_input_at(
        InputEvent::PointerDown {
            pointer_id: 1,
            position: at,
            button,
            buttons: 1,
            modifiers: Modifiers::default(),
            pointer_type: PointerType::Mouse,
            pressure: None,
            ruler: None,
        },
        Some(time),
    );
}

fn move_to(session: &mut Session, at: [f64; 2]) {
    session.handle_input(InputEvent::PointerMove {
        pointer_id: 1,
        position: at,
        buttons: 1,
        modifiers: Modifiers::default(),
        pointer_type: PointerType::Mouse,
        pressure: None,
        coalesced: Vec::new(),
    });
}

fn up(session: &mut Session, button: PointerButton, at: [f64; 2]) {
    session.handle_input(InputEvent::PointerUp {
        pointer_id: 1,
        position: at,
        button,
        buttons: 0,
        modifiers: Modifiers::default(),
        pointer_type: PointerType::Mouse,
    });
}

fn key(session: &mut Session, code: &str, key_name: &str, pressed: bool) {
    let event = if pressed {
        InputEvent::KeyDown {
            key: key_name.to_owned(),
            code: code.to_owned(),
            modifiers: Modifiers::default(),
            repeat: false,
        }
    } else {
        InputEvent::KeyUp {
            key: key_name.to_owned(),
            code: code.to_owned(),
            modifiers: Modifiers::default(),
        }
    };
    session.handle_input(event);
}

fn set_tool(session: &mut Session, tool: &str) {
    session
        .dispatch(Command::SetTool {
            tool: tool.to_owned(),
        })
        .unwrap();
}

fn translation(session: &Session, id: NodeId) -> Vec2 {
    session
        .document()
        .unwrap()
        .node(id)
        .unwrap()
        .transform()
        .translation()
}

fn origin(session: &Session) -> Point {
    session.navigation.view().origin
}

fn snapshot(session: &Session) -> (Document, History<Vec<NodeId>>) {
    (
        session.document().unwrap().clone(),
        session.history().clone(),
    )
}

/// Presses at (150, 150) on the shape and drags to (170, 160), not released.
fn drag_shape(session: &mut Session) {
    down(session, PointerButton::Primary, [150.0, 150.0], 0.0);
    move_to(session, [160.0, 150.0]);
    move_to(session, [170.0, 160.0]);
}

#[test]
fn t2_a_drag_previews_and_commits_one_history_entry() {
    let (mut session, shape, _) = session();
    set_tool(&mut session, MOVE);
    let steps = session.history().state();
    drag_shape(&mut session);
    assert_eq!(translation(&session, shape), Vec2::new(120.0, 110.0));
    assert_eq!(session.tool_state().cursor, Cursor::Move);
    up(&mut session, PointerButton::Primary, [180.0, 160.0]);
    assert_eq!(translation(&session, shape), Vec2::new(130.0, 110.0));
    assert_eq!(
        session.history().state().undo_label,
        Some(Label::new("command.move"))
    );
    session.dispatch(Command::Undo).unwrap();
    assert_eq!(translation(&session, shape), Vec2::new(100.0, 100.0));
    // One step: the one before it is the insertion.
    assert_eq!(session.history().state().undo_label, steps.undo_label);
}

#[test]
fn t2_escape_mid_drag_restores_document_and_history() {
    let (mut session, shape, log) = session();
    set_tool(&mut session, MOVE);
    let before = snapshot(&session);
    drag_shape(&mut session);
    assert_ne!(snapshot(&session).0, before.0);
    key(&mut session, "Escape", "Escape", true);
    assert_eq!(snapshot(&session), before);
    assert_eq!(log.borrow().last().map(String::as_str), Some("cancel"));
    // The rest of the gesture is ignored.
    move_to(&mut session, [400.0, 400.0]);
    up(&mut session, PointerButton::Primary, [400.0, 400.0]);
    assert_eq!(snapshot(&session), before);
    assert_eq!(translation(&session, shape), Vec2::new(100.0, 100.0));
    assert_ne!(session.tool_state().cursor, Cursor::Move);
    // The next gesture works.
    drag_shape(&mut session);
    up(&mut session, PointerButton::Primary, [170.0, 160.0]);
    assert_eq!(translation(&session, shape), Vec2::new(120.0, 110.0));
}

#[test]
fn t2_cancelled_pointer_mid_drag_restores_document_and_history() {
    let (mut session, _, log) = session();
    set_tool(&mut session, MOVE);
    let before = snapshot(&session);
    drag_shape(&mut session);
    session.handle_input(InputEvent::PointerCancel { pointer_id: 1 });
    assert_eq!(snapshot(&session), before);
    assert_eq!(log.borrow().last().map(String::as_str), Some("cancel"));
    // Another pointer's cancel does nothing.
    drag_shape(&mut session);
    session.handle_input(InputEvent::PointerCancel { pointer_id: 9 });
    assert_ne!(snapshot(&session).0, before.0);
}

#[test]
fn t3_a_command_mid_drag_commits_and_ends_the_gesture() {
    let (mut session, shape, log) = session();
    set_tool(&mut session, MOVE);
    drag_shape(&mut session);
    let mut patch = PropPatch::default();
    patch.common.opacity = Some(0.5);
    session
        .dispatch(Command::SetProps {
            ids: Some(vec![shape]),
            patch,
        })
        .unwrap();
    assert_eq!(log.borrow().last().map(String::as_str), Some("cancel"));
    assert_eq!(translation(&session, shape), Vec2::new(120.0, 110.0));
    move_to(&mut session, [300.0, 300.0]);
    up(&mut session, PointerButton::Primary, [300.0, 300.0]);
    assert_eq!(translation(&session, shape), Vec2::new(120.0, 110.0));
    // Two steps: the opacity, then the move.
    session.dispatch(Command::Undo).unwrap();
    session.dispatch(Command::Undo).unwrap();
    assert_eq!(translation(&session, shape), Vec2::new(100.0, 100.0));
}

#[test]
fn t3_undo_mid_drag_commits_the_drag_and_undoes_it() {
    let (mut session, shape, _) = session();
    set_tool(&mut session, MOVE);
    drag_shape(&mut session);
    session.dispatch(Command::Undo).unwrap();
    assert_eq!(translation(&session, shape), Vec2::new(100.0, 100.0));
    assert!(session.history().state().can_redo);
    move_to(&mut session, [300.0, 300.0]);
    assert_eq!(translation(&session, shape), Vec2::new(100.0, 100.0));
}

#[test]
fn t3_set_tool_mid_drag_commits_and_switches() {
    let (mut session, shape, log) = session();
    set_tool(&mut session, MOVE);
    drag_shape(&mut session);
    set_tool(&mut session, HandTool::ID);
    assert_eq!(log.borrow().last().map(String::as_str), Some("cancel"));
    assert_eq!(session.tool_state().active, HandTool::ID);
    let at = origin(&session);
    move_to(&mut session, [300.0, 300.0]);
    up(&mut session, PointerButton::Primary, [300.0, 300.0]);
    assert_eq!(origin(&session), at, "the rest of the gesture is ignored");
    assert_eq!(translation(&session, shape), Vec2::new(120.0, 110.0));
    session.dispatch(Command::Undo).unwrap();
    assert_eq!(translation(&session, shape), Vec2::new(100.0, 100.0));
}

#[test]
fn t3_new_document_mid_drag_discards_the_gesture() {
    let (mut session, _, log) = session();
    set_tool(&mut session, MOVE);
    drag_shape(&mut session);
    session.dispatch(new_document()).unwrap();
    assert_eq!(log.borrow().last().map(String::as_str), Some("cancel"));
    assert!(!session.history().state().can_undo);
    // The active tool is kept (FR-14).
    assert_eq!(session.tool_state().active, MOVE);
}

#[test]
fn t4_hand_drag_pans_by_the_pointer_movement_from_the_press() {
    let (mut session, _, _) = session();
    set_tool(&mut session, HandTool::ID);
    let start = origin(&session);
    down(&mut session, PointerButton::Primary, [100.0, 100.0], 0.0);
    move_to(&mut session, [103.0, 100.0]);
    assert_eq!(origin(&session), start, "within the threshold");
    move_to(&mut session, [110.0, 104.0]);
    assert_eq!(origin(&session), start - Vec2::new(10.0, 4.0));
    up(&mut session, PointerButton::Primary, [130.0, 114.0]);
    assert_eq!(origin(&session), start - Vec2::new(30.0, 14.0));
}

#[test]
fn t4_middle_button_pans_with_another_tool_active() {
    let (mut session, shape, _) = session();
    set_tool(&mut session, MOVE);
    let start = origin(&session);
    down(&mut session, PointerButton::Middle, [150.0, 150.0], 0.0);
    assert_eq!(session.tool_state().current, HandTool::ID);
    assert_eq!(session.tool_state().cursor, Cursor::Grabbing);
    move_to(&mut session, [170.0, 150.0]);
    up(&mut session, PointerButton::Middle, [170.0, 150.0]);
    assert_eq!(origin(&session), start - Vec2::new(20.0, 0.0));
    assert_eq!(translation(&session, shape), Vec2::new(100.0, 100.0));
    assert_eq!(session.tool_state().current, MOVE);
}

#[test]
fn t4_space_switches_to_the_hand_while_held() {
    let (mut session, shape, _) = session();
    set_tool(&mut session, MOVE);
    key(&mut session, "Space", " ", true);
    let state = session.tool_state();
    assert_eq!(
        (state.active.as_str(), state.current.as_str()),
        (MOVE, HandTool::ID)
    );
    assert_eq!(state.cursor, Cursor::Grab);
    let start = origin(&session);
    down(&mut session, PointerButton::Primary, [150.0, 150.0], 0.0);
    move_to(&mut session, [160.0, 150.0]);
    up(&mut session, PointerButton::Primary, [160.0, 150.0]);
    assert_eq!(origin(&session), start - Vec2::new(10.0, 0.0));
    assert_eq!(translation(&session, shape), Vec2::new(100.0, 100.0));
    key(&mut session, "Space", " ", false);
    assert_eq!(session.tool_state().current, MOVE);
}

#[test]
fn t4_space_during_another_tools_gesture_applies_after_it() {
    let (mut session, shape, _) = session();
    set_tool(&mut session, MOVE);
    drag_shape(&mut session);
    key(&mut session, "Space", " ", true);
    assert_eq!(session.tool_state().current, MOVE);
    move_to(&mut session, [180.0, 160.0]);
    up(&mut session, PointerButton::Primary, [180.0, 160.0]);
    assert_eq!(translation(&session, shape), Vec2::new(130.0, 110.0));
    assert_eq!(session.tool_state().current, HandTool::ID);
}

#[test]
fn t4_space_released_mid_hand_drag_keeps_the_hand_until_release() {
    let (mut session, shape, _) = session();
    set_tool(&mut session, MOVE);
    key(&mut session, "Space", " ", true);
    let start = origin(&session);
    down(&mut session, PointerButton::Primary, [150.0, 150.0], 0.0);
    move_to(&mut session, [160.0, 150.0]);
    key(&mut session, "Space", " ", false);
    assert_eq!(session.tool_state().current, HandTool::ID);
    move_to(&mut session, [170.0, 150.0]);
    up(&mut session, PointerButton::Primary, [170.0, 150.0]);
    assert_eq!(origin(&session), start - Vec2::new(20.0, 0.0));
    assert_eq!(translation(&session, shape), Vec2::new(100.0, 100.0));
    assert_eq!(session.tool_state().current, MOVE);
}

#[test]
fn t4_blur_releases_space() {
    let (mut session, _, _) = session();
    set_tool(&mut session, MOVE);
    key(&mut session, "Space", " ", true);
    assert_eq!(session.tool_state().current, HandTool::ID);
    session.handle_input(InputEvent::Blur);
    assert_eq!(session.tool_state().current, MOVE);
}

#[test]
fn t5_registry_order_default_tool_and_errors() {
    let (mut session, _, log) = session();
    let state = session.tool_state();
    // The select tool is registered first, so it is the default (SPEC-EDT-002 FR-17).
    // The creation tools follow the hand (SPEC-EDT-004 FR-1).
    let mut expected = vec![SelectTool::ID, HandTool::ID];
    expected.extend(super::CreationKind::ALL.map(super::CreationKind::tool_id));
    expected.push(MOVE);
    assert_eq!(state.tools, expected);
    assert_eq!(state.active, SelectTool::ID);
    let error = session.register_tool(MoveTool::boxed(&log)).unwrap_err();
    assert_eq!(error.code, codes::TOOL_DUPLICATE);
    let error = session
        .dispatch(Command::SetTool {
            tool: "test.tool.missing".to_owned(),
        })
        .unwrap_err();
    assert_eq!(error.code, codes::TOOL_NOT_FOUND);
    assert_eq!(session.tool_state().active, SelectTool::ID);
}

#[test]
fn t5_the_tool_view_model_follows_changes() {
    let (mut session, _, _) = session();
    session.drain_events();
    set_tool(&mut session, MOVE);
    let patches: Vec<_> = session
        .drain_events()
        .into_iter()
        .filter_map(|event| match event {
            EngineEvent::ViewModel {
                patch: ViewModelPatch::Tool { state, .. },
            } => Some(state),
            _ => None,
        })
        .collect();
    assert_eq!(patches.len(), 1);
    assert_eq!(patches[0].active, MOVE);
    assert_eq!(patches[0].cursor, Cursor::Crosshair);
    // Unchanged: no patch.
    set_tool(&mut session, MOVE);
    assert!(!session.drain_events().iter().any(|event| matches!(
        event,
        EngineEvent::ViewModel {
            patch: ViewModelPatch::Tool { .. }
        }
    )));
    let QueryResult::ViewModel {
        patch: ViewModelPatch::Tool { state, .. },
    } = session
        .query(&Query::GetViewModel {
            model: ViewModelKind::Tool,
        })
        .unwrap()
    else {
        panic!("not the tool model");
    };
    assert_eq!(state.active, MOVE);
}

#[test]
fn t5_read_only_sessions_switch_tools_and_pan_but_do_not_edit() {
    let (mut session, _, log) = session_with(SessionConfig {
        read_only: true,
        ..SessionConfig::default()
    });
    set_tool(&mut session, MOVE);
    let before = snapshot(&session);
    down(&mut session, PointerButton::Primary, [150.0, 150.0], 0.0);
    move_to(&mut session, [180.0, 150.0]);
    up(&mut session, PointerButton::Primary, [180.0, 150.0]);
    assert_eq!(snapshot(&session), before);
    assert!(
        log.borrow()
            .iter()
            .any(|entry| entry.starts_with("DragStart"))
    );
    set_tool(&mut session, HandTool::ID);
    let start = origin(&session);
    down(
        &mut session,
        PointerButton::Primary,
        [150.0, 150.0],
        1_000.0,
    );
    move_to(&mut session, [180.0, 150.0]);
    assert_eq!(origin(&session), start - Vec2::new(30.0, 0.0));
}

#[test]
fn t6_cursor_follows_the_tool_and_the_hover_target() {
    let (mut session, _, _) = session();
    assert_eq!(session.tool_state().cursor, Cursor::Default);
    set_tool(&mut session, HandTool::ID);
    assert_eq!(session.tool_state().cursor, Cursor::Grab);
    down(&mut session, PointerButton::Primary, [10.0, 10.0], 0.0);
    assert_eq!(session.tool_state().cursor, Cursor::Grabbing);
    up(&mut session, PointerButton::Primary, [10.0, 10.0]);
    assert_eq!(session.tool_state().cursor, Cursor::Grab);

    set_tool(&mut session, MOVE);
    move_to(&mut session, [150.0, 150.0]);
    assert_eq!(session.tool_state().cursor, Cursor::Pointer);
    move_to(&mut session, [50.0, 50.0]);
    assert_eq!(session.tool_state().cursor, Cursor::Crosshair);
    move_to(&mut session, [199.0, 199.0]);
    assert_eq!(session.tool_state().cursor, Cursor::Pointer);
    session.handle_input(InputEvent::PointerLeave { pointer_id: 1 });
    assert_eq!(session.tool_state().cursor, Cursor::Crosshair);
}

#[test]
fn t7_modifier_keys_reach_the_tool_during_a_drag() {
    let (mut session, _, log) = session();
    set_tool(&mut session, MOVE);
    drag_shape(&mut session);
    session.handle_input(InputEvent::KeyDown {
        key: "Shift".to_owned(),
        code: "ShiftLeft".to_owned(),
        modifiers: Modifiers {
            shift: true,
            ..Modifiers::default()
        },
        repeat: false,
    });
    let log = log.borrow();
    let tail: Vec<&str> = log.iter().rev().take(2).map(String::as_str).collect();
    assert!(tail[1].starts_with("Modifiers"), "{tail:?}");
    assert!(tail[0].starts_with("Key"), "{tail:?}");
}

#[test]
fn t7_escape_with_no_gesture_reaches_the_tool() {
    let (mut session, _, log) = session();
    set_tool(&mut session, MOVE);
    key(&mut session, "Escape", "Escape", true);
    assert!(log.borrow().last().unwrap().starts_with("Key"));
}

#[test]
fn t15_malformed_pointer_input_is_a_notice_and_changes_nothing() {
    let (mut session, _, log) = session();
    set_tool(&mut session, MOVE);
    let before = snapshot(&session);
    session.handle_input(InputEvent::PointerDown {
        pointer_id: 1,
        position: [f64::NAN, 0.0],
        button: PointerButton::Primary,
        buttons: 1,
        modifiers: Modifiers::default(),
        pointer_type: PointerType::Mouse,
        pressure: None,
        ruler: None,
    });
    session.handle_input(InputEvent::PointerMove {
        pointer_id: 1,
        position: [1.0, 1.0],
        buttons: 1,
        modifiers: Modifiers::default(),
        pointer_type: PointerType::Mouse,
        pressure: None,
        coalesced: vec![[f64::INFINITY, 0.0]],
    });
    let notices = session
        .drain_events()
        .into_iter()
        .filter(|event| {
            matches!(event, EngineEvent::Notice { notice } if notice.code == codes::MALFORMED_MESSAGE)
        })
        .count();
    assert_eq!(notices, 2);
    assert_eq!(snapshot(&session), before);
    assert!(log.borrow().is_empty());
}

/// The screen rectangles of the overlay.
fn overlay_rects(session: &Session) -> Vec<chromavel_core::Rect> {
    session
        .overlay()
        .items
        .iter()
        .map(|item| match item {
            OverlayItem::Rect { rect, .. } => *rect,
            OverlayItem::Line { .. } | OverlayItem::Quad { .. } => {
                panic!("the test tool draws rectangles")
            }
        })
        .collect()
}

#[test]
fn t9_the_overlay_follows_input_commands_and_the_viewport() {
    // FR-20: rebuilt after each input, command and viewport change.
    let rect = |x, y, size| chromavel_core::Rect::from_origin_size((x, y), (size, size));
    let (mut session, _shape, _log) = session();
    set_tool(&mut session, MOVE);
    assert_eq!(overlay_rects(&session), [rect(100.0, 100.0, 100.0)]);
    // Input: the drag's preview moves it.
    drag_shape(&mut session);
    assert_eq!(overlay_rects(&session), [rect(120.0, 110.0, 100.0)]);
    // Escape reverts the preview and the overlay.
    key(&mut session, "Escape", "Escape", true);
    assert_eq!(overlay_rects(&session), [rect(100.0, 100.0, 100.0)]);
    // A viewport change.
    session
        .dispatch(Command::ZoomTo {
            zoom: 2.0,
            anchor: Some([0.0, 0.0]),
        })
        .unwrap();
    assert_eq!(overlay_rects(&session), [rect(200.0, 200.0, 200.0)]);
    // A command: an empty selection draws nothing.
    session
        .dispatch(Command::Select {
            ids: Vec::new(),
            mode: SelectMode::Replace,
        })
        .unwrap();
    assert!(session.overlay().is_empty());
    // Another tool in charge draws its own overlay: the hand draws none.
    let (mut session, _shape, _log) = self::session();
    set_tool(&mut session, MOVE);
    assert!(!session.overlay().is_empty());
    key(&mut session, "Space", " ", true);
    assert!(session.overlay().is_empty());
    key(&mut session, "Space", " ", false);
    assert!(!session.overlay().is_empty());
}

#[test]
fn t8_the_same_input_gives_the_same_overlays() {
    // FR-23: overlays are part of the deterministic replay.
    let run = || {
        let (mut session, _shape, _log) = session();
        set_tool(&mut session, MOVE);
        let mut overlays = vec![session.overlay().clone()];
        down(&mut session, PointerButton::Primary, [150.0, 150.0], 0.0);
        for step in 1..=8 {
            let step = f64::from(step);
            move_to(&mut session, [150.0 + 3.0 * step, 150.0 + 2.0 * step]);
            overlays.push(session.overlay().clone());
        }
        up(&mut session, PointerButton::Primary, [180.0, 170.0]);
        overlays.push(session.overlay().clone());
        overlays
    };
    let first = run();
    assert_eq!(first, run());
    assert_ne!(first.first(), first.last(), "the drag moved the overlay");
}

/// A transaction from another replica, encoded for `apply_remote`.
fn remote(ops: Vec<Op>) -> String {
    use chromavel_core::{ActorId, Origin, OriginKind, SessionId, Transaction, TransactionId};
    serde_json::to_string(&Transaction {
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
    })
    .unwrap()
}

#[test]
fn a_remote_transaction_mid_drag_keeps_the_preview_or_ends_the_gesture() {
    // SPEC-COL-001 T-7 (FR-12) with a tool's interaction.
    let (mut session, shape, log) = session();
    set_tool(&mut session, MOVE);
    drag_shape(&mut session);
    let mut patch = PropPatch::default();
    patch.common.name = Some("Renamed elsewhere".to_owned());
    session.apply_remote(&remote(vec![Op::SetProps { id: shape, patch }]));
    let node = session.document().unwrap().node(shape).unwrap();
    assert_eq!(node.name(), "Renamed elsewhere");
    assert_eq!(translation(&session, shape), Vec2::new(120.0, 110.0));
    up(&mut session, PointerButton::Primary, [170.0, 160.0]);
    session.dispatch(Command::Undo).unwrap();
    assert_eq!(translation(&session, shape), Vec2::new(100.0, 100.0));
    let node = session.document().unwrap().node(shape).unwrap();
    assert_eq!(node.name(), "Renamed elsewhere");

    // The dragged node deleted elsewhere: the gesture ends, nothing stays.
    let history = session.history().clone();
    drag_shape(&mut session);
    log.borrow_mut().clear();
    session.apply_remote(&remote(vec![Op::RemoveNode { id: shape }]));
    assert_eq!(*log.borrow(), ["cancel"]);
    move_to(&mut session, [200.0, 200.0]);
    up(&mut session, PointerButton::Primary, [200.0, 200.0]);
    assert_eq!(
        *log.borrow(),
        ["cancel"],
        "the rest of the gesture is ignored"
    );
    assert!(session.document().unwrap().node(shape).is_none());
    assert_eq!(session.history(), &history);
}
