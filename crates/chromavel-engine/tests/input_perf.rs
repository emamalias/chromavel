//! SPEC-EDT-003 T-10 (TR-1): handling one input event takes under 1 ms on
//! average on a 1,000-node document in a release build, with the hand tool and
//! with a tool that previews a change on every move. SPEC-EDT-002 T-10 (TR-1):
//! a marquee move over the same 1,000 nodes, with the selection's view model and
//! overlay, takes under 2 ms. SPEC-EDT-002 T-28 (TR-1): dragging 20 selected
//! nodes of the same document with the select tool, previewing the move with
//! the view models and overlay, takes under 2 ms per move. SPEC-EDT-004 T-10
//! (TR-1): drawing a rectangle on the same document, previewing it on every
//! move, takes under 2 ms per move. SPEC-TYP-002 T-11 (TR-1): typing into a
//! 2,000-character text node, with layout, view models and overlay, takes
//! under 8 ms per `TextInput`. SPEC-EDT-007 T-13 (TR-1, TR-2): `Align` and
//! `Distribute` on the 999 shapes, with the view models, take at most 8 ms
//! each, and the arrange availability of the selection at most 0.5 ms. Run by
//! `just test-rust`.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions: a failure panics"
)]

use std::time::Instant;

use chromavel_engine::core::{
    Affine, BlendMode, ExtensionMap, Label, NodeId, NodeKind, Op, ParentRef, PropPatch, ShapeData,
    ShapeGeometry, Size,
};
use chromavel_engine::protocol::{
    Alignment, Command, Cursor, DistributeAxis, InputEvent, Modifiers, NewNode, PointerButton,
    PointerType, SelectMode, SessionConfig,
};
use chromavel_engine::session::{SequentialHost, Session, Tool, ToolContext, ToolInput};

/// Moves the selection's first node with the drag, previewing on every move.
#[derive(Debug, Default)]
struct PreviewTool {
    target: Option<(NodeId, Affine)>,
}

impl Tool for PreviewTool {
    fn id(&self) -> &str {
        "test.tool.preview"
    }

    fn on_input(&mut self, ctx: &mut ToolContext<'_>, input: &ToolInput) {
        match input {
            ToolInput::DragStart { .. } => {
                let view = ctx.view();
                self.target = view
                    .selection
                    .first()
                    .and_then(|&id| Some((id, view.document?.node(id)?.transform())));
                if ctx.begin_interaction().is_err() {
                    self.target = None;
                }
            }
            ToolInput::Drag {
                start, position, ..
            } => {
                if let Some((id, transform)) = self.target {
                    let mut patch = PropPatch::default();
                    patch.common.transform =
                        Some(Affine::translate(*position - *start) * transform);
                    ctx.preview(vec![Op::SetProps { id, patch }], Label::new("command.move"))
                        .unwrap();
                }
            }
            ToolInput::DragEnd { .. } => {
                ctx.commit_interaction();
                self.target = None;
            }
            _ => {}
        }
    }

    fn cursor(&self) -> Cursor {
        Cursor::Default
    }

    fn cancel(&mut self) {
        self.target = None;
    }
}

fn document() -> Session {
    let mut session = Session::new(SessionConfig::default(), Box::new(SequentialHost::new()));
    session
        .register_tool(Box::<PreviewTool>::default())
        .unwrap();
    let artboard = session
        .dispatch(Command::NewDocument {
            name: "Perf".to_owned(),
            page_name: "Page 1".to_owned(),
            artboard_name: "Artboard".to_owned(),
            artboard_size: [4000.0, 4000.0],
            background: None,
        })
        .unwrap()
        .created[0];
    let mut first = None;
    for index in 0..999_u32 {
        let x = f64::from(index % 32) * 120.0;
        let y = f64::from(index / 32) * 120.0;
        let created = session
            .dispatch(Command::InsertNode {
                node: NewNode {
                    name: format!("Shape {index}"),
                    transform: [1.0, 0.0, 0.0, 1.0, x, y],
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
        first.get_or_insert(created);
    }
    session
        .dispatch(Command::Select {
            ids: first.into_iter().collect(),
            mode: SelectMode::Replace,
        })
        .unwrap();
    session
        .dispatch(Command::SetCanvasSize {
            size: [1600.0, 1000.0],
            device_pixel_ratio: 1.0,
            pixel_size: [1600, 1000],
        })
        .unwrap();
    assert_eq!(session.document().unwrap().node_count(), 1_000);
    session.drain_events();
    session
}

fn pointer(kind: u8, x: f64) -> InputEvent {
    let position = [50.0 + x, 50.0];
    match kind {
        0 => InputEvent::PointerDown {
            pointer_id: 1,
            position,
            button: PointerButton::Primary,
            buttons: 1,
            modifiers: Modifiers::default(),
            pointer_type: PointerType::Mouse,
            pressure: None,
        },
        1 => InputEvent::PointerMove {
            pointer_id: 1,
            position,
            buttons: 1,
            modifiers: Modifiers::default(),
            pointer_type: PointerType::Mouse,
            pressure: None,
            coalesced: Vec::new(),
        },
        _ => InputEvent::PointerUp {
            pointer_id: 1,
            position,
            button: PointerButton::Primary,
            buttons: 0,
            modifiers: Modifiers::default(),
            pointer_type: PointerType::Mouse,
        },
    }
}

/// Mean milliseconds per event of a drag of `moves` moves.
fn mean_ms(session: &mut Session, moves: u32) -> f64 {
    let started = Instant::now();
    session.handle_input(pointer(0, 0.0));
    for index in 1..=moves {
        session.handle_input(pointer(1, f64::from(index % 200)));
        session.drain_events();
    }
    session.handle_input(pointer(2, 0.0));
    session.drain_events();
    started.elapsed().as_secs_f64() * 1_000.0 / f64::from(moves + 2)
}

#[test]
#[ignore = "release only; run by just test-rust"]
fn t10_input_takes_under_one_millisecond_per_event() {
    let mut session = document();
    session
        .dispatch(Command::SetTool {
            tool: "chromavel.tool.hand".to_owned(),
        })
        .unwrap();
    let hand = mean_ms(&mut session, 1_000);
    session
        .dispatch(Command::SetTool {
            tool: "test.tool.preview".to_owned(),
        })
        .unwrap();
    let preview = mean_ms(&mut session, 1_000);
    println!("mean per event: hand {hand:.4} ms, previewing tool {preview:.4} ms");
    assert!(hand < 1.0, "hand: {hand} ms per event");
    assert!(preview < 1.0, "previewing tool: {preview} ms per event");
}

#[test]
#[ignore = "release only; run by just test-rust"]
fn t10_a_marquee_over_1000_nodes_takes_under_two_milliseconds_per_move() {
    let mut session = document();
    session
        .dispatch(Command::Select {
            ids: Vec::new(),
            mode: SelectMode::Replace,
        })
        .unwrap();
    // The fitted view shows the whole 4,000-unit artboard; a press outside it
    // starts the marquee, and each move sweeps over the grid of shapes.
    let at = |x: f64, y: f64| [x, y];
    let moves = 500_u32;
    let started = Instant::now();
    session.handle_input(InputEvent::PointerDown {
        pointer_id: 1,
        position: at(1.0, 1.0),
        button: PointerButton::Primary,
        buttons: 1,
        modifiers: Modifiers::default(),
        pointer_type: PointerType::Mouse,
        pressure: None,
    });
    for index in 1..=moves {
        let reach = 10.0 + f64::from(index % 101) * 10.0;
        session.handle_input(InputEvent::PointerMove {
            pointer_id: 1,
            position: at(reach * 1.6, reach),
            buttons: 1,
            modifiers: Modifiers::default(),
            pointer_type: PointerType::Mouse,
            pressure: None,
            coalesced: Vec::new(),
        });
        session.drain_events();
    }
    let selected = session.selection().len();
    session.handle_input(InputEvent::PointerUp {
        pointer_id: 1,
        position: at(1.0, 1.0),
        button: PointerButton::Primary,
        buttons: 0,
        modifiers: Modifiers::default(),
        pointer_type: PointerType::Mouse,
    });
    let mean = started.elapsed().as_secs_f64() * 1_000.0 / f64::from(moves + 2);
    println!("mean per marquee move: {mean:.4} ms ({selected} nodes selected at the last move)");
    assert!(selected > 900, "the marquee covered the grid: {selected}");
    assert!(mean < 2.0, "marquee: {mean} ms per move");
}

#[test]
#[ignore = "release only; run by just test-rust"]
fn t28_dragging_20_nodes_takes_under_two_milliseconds_per_move() {
    let mut session = document();
    let doc = session.document().unwrap();
    let first = session.selection()[0];
    let parent = doc.parent(first).unwrap();
    let twenty: Vec<NodeId> = doc.children(parent).iter().copied().take(20).collect();
    let start = doc.node(first).unwrap().transform();
    session
        .dispatch(Command::Select {
            ids: twenty.clone(),
            mode: SelectMode::Replace,
        })
        .unwrap();
    // At 100 %, with the first node at the canvas's top left: a press at its
    // center drags all twenty.
    session.set_viewport(chromavel_engine::render::Viewport::new(
        chromavel_engine::core::Point::ORIGIN,
        1.0,
    ));
    session.drain_events();
    let steps = session.history().undo_transactions().count();
    let moves = 1_000_u32;
    let started = Instant::now();
    session.handle_input(pointer(0, 0.0));
    for index in 1..=moves {
        session.handle_input(pointer(1, f64::from(index % 200)));
        session.drain_events();
    }
    session.handle_input(pointer(2, 100.0));
    session.drain_events();
    let mean = started.elapsed().as_secs_f64() * 1_000.0 / f64::from(moves + 2);
    let moved = session.document().unwrap().node(first).unwrap().transform();
    println!("mean per event dragging 20 nodes: {mean:.4} ms");
    assert_eq!(
        moved,
        Affine::translate((100.0, 0.0)) * start,
        "released 100 to the right"
    );
    assert_eq!(session.selection(), twenty);
    assert_eq!(
        session.history().undo_transactions().count(),
        steps + 1,
        "one step"
    );
    assert!(mean < 2.0, "drag: {mean} ms per move");
}

#[test]
#[ignore = "release only; run by just test-rust"]
fn spec_edt_004_t10_drawing_a_shape_takes_under_two_milliseconds_per_move() {
    let mut session = document();
    session
        .dispatch(Command::SetTool {
            tool: "chromavel.tool.rectangle".to_owned(),
        })
        .unwrap();
    session.set_viewport(chromavel_engine::render::Viewport::new(
        chromavel_engine::core::Point::ORIGIN,
        1.0,
    ));
    session.drain_events();
    let steps = session.history().undo_transactions().count();
    let moves = 1_000_u32;
    let started = Instant::now();
    session.handle_input(pointer(0, 0.0));
    for index in 1..=moves {
        session.handle_input(pointer(1, f64::from(index % 200)));
        session.drain_events();
    }
    session.handle_input(pointer(2, 100.0));
    session.drain_events();
    let mean = started.elapsed().as_secs_f64() * 1_000.0 / f64::from(moves + 2);
    println!("mean per event drawing a rectangle: {mean:.4} ms");
    assert_eq!(
        session.document().unwrap().node_count(),
        1_001,
        "one node drawn"
    );
    assert_eq!(
        session.history().undo_transactions().count(),
        steps + 1,
        "one step"
    );
    assert!(mean < 2.0, "drawing: {mean} ms per move");
}

#[test]
#[ignore = "release only; run by just test-rust"]
fn spec_typ_002_t11_typing_into_2000_characters_takes_under_eight_milliseconds() {
    use chromavel_engine::core::{TextBoxMode, TextData, TextStyle};
    let mut session = Session::new(SessionConfig::default(), Box::new(SequentialHost::new()));
    let artboard = session
        .dispatch(Command::NewDocument {
            name: "Typing".to_owned(),
            page_name: "Page 1".to_owned(),
            artboard_name: "Artboard".to_owned(),
            artboard_size: [1000.0, 4000.0],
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
    let words = [
        "design", "photo", "layer", "text", "canvas", "colour", "shape",
    ];
    let mut content = String::new();
    for word in words.iter().cycle() {
        if content.len() >= 2_000 {
            break;
        }
        content.push_str(word);
        content.push(' ');
    }
    content.truncate(2_000);
    let id = session
        .dispatch(Command::InsertNode {
            node: NewNode {
                name: "Body".to_owned(),
                transform: [1.0, 0.0, 0.0, 1.0, 20.0, 20.0],
                opacity: 1.0,
                blend_mode: BlendMode::Normal,
                visible: true,
                locked: false,
                kind: NodeKind::Text(
                    TextData::new(content, TextStyle::new("Inter").with_size(16.0))
                        .with_box_mode(TextBoxMode::FixedWidth { width: 600.0 }),
                ),
                extensions: ExtensionMap::new(),
            },
            parent: ParentRef::Node(artboard),
            index: None,
        })
        .unwrap()
        .created[0];
    chromavel_engine::host::LocalHost::default().run(&mut session);
    session
        .dispatch(Command::BeginTextEdit {
            id,
            range: Some([1_000, 1_000]),
        })
        .unwrap();
    session.drain_events();
    let keys = 500_u32;
    let started = Instant::now();
    for index in 0..keys {
        let text = if index % 6 == 5 { " " } else { "a" };
        session.handle_input_at(
            InputEvent::TextInput {
                text: text.to_owned(),
            },
            Some(f64::from(index) * 80.0),
        );
        session.drain_events();
    }
    let mean = started.elapsed().as_secs_f64() * 1_000.0 / f64::from(keys);
    println!("mean per TextInput on 2,000 characters: {mean:.4} ms");
    let NodeKind::Text(text) = session.document().unwrap().node(id).unwrap().kind() else {
        unreachable!("a text node");
    };
    assert_eq!(text.content().len(), 2_500);
    assert!(mean < 8.0, "typing: {mean} ms per TextInput");
}

#[test]
#[ignore = "release only; run by just test-rust"]
fn spec_edt_007_t13_aligning_1000_nodes_takes_under_eight_milliseconds() {
    let mut session = document();
    let doc = session.document().unwrap();
    let first = session.selection()[0];
    let parent = doc.parent(first).unwrap();
    let all: Vec<NodeId> = doc.children(parent).to_vec();
    assert_eq!(all.len(), 999);
    session
        .dispatch(Command::Select {
            ids: all.clone(),
            mode: SelectMode::Replace,
        })
        .unwrap();
    session.drain_events();
    // Each command is timed with its view models, then undone untimed.
    let runs = 20_u32;
    let timed = |session: &mut Session, command: &Command| -> f64 {
        let mut total = 0.0;
        for _ in 0..runs {
            let started = Instant::now();
            session.dispatch(command.clone()).unwrap();
            session.drain_events();
            total += started.elapsed().as_secs_f64();
            let code = session.history().state().undo_label.unwrap().code;
            assert!(code == "command.align" || code == "command.distribute");
            session.dispatch(Command::Undo).unwrap();
            session.drain_events();
        }
        total * 1_000.0 / f64::from(runs)
    };
    let before = session.document().unwrap().node(first).unwrap().transform();
    let align = timed(
        &mut session,
        &Command::Align {
            alignment: Alignment::Bottom,
        },
    );
    let distribute = timed(
        &mut session,
        &Command::Distribute {
            axis: DistributeAxis::Horizontal,
        },
    );
    assert_eq!(
        session.document().unwrap().node(first).unwrap().transform(),
        before
    );

    let doc = session.document().unwrap();
    let extents = session.typesetter().extents(doc);
    let started = Instant::now();
    for _ in 0..runs {
        let state = chromavel_engine::session::arrange::availability(
            Some(doc),
            session.selection(),
            &extents,
            false,
        );
        assert_eq!(state.align, None);
    }
    let availability = started.elapsed().as_secs_f64() * 1_000.0 / f64::from(runs);
    println!(
        "999 nodes: align {align:.3} ms, distribute {distribute:.3} ms, availability {availability:.3} ms"
    );
    assert!(align <= 8.0, "align: {align} ms");
    assert!(distribute <= 8.0, "distribute: {distribute} ms");
    assert!(availability <= 0.5, "availability: {availability} ms");
}
