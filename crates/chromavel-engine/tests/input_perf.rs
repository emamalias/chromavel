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
//! each, and the arrange availability of the selection at most 0.5 ms.
//! SPEC-EDT-008 T-11 (TR-1, TR-2): copying 500 selected nodes takes at most
//! 20 ms, and pasting them at most 30 ms. SPEC-EDT-009 T-30 (TR-2):
//! `SerializeDocument` of a 500-node document takes at most 5 ms.
//! SPEC-EDT-011 T-17 (TR-1, TR-2): collecting the snap targets of 20 moved
//! nodes among 1,000 visible candidates takes at most 2 ms, snapping their
//! box with the smart-guide overlay at most 0.3 ms per event, and the same
//! drag of them with snapping on takes at most 0.3 ms more per event than
//! with it off. SPEC-EDT-012 T-14 (TR-3, TR-4): deciding the parents of 20
//! nodes dragged across 10 artboards adds at most 0.2 ms per event, and
//! `SetActivePage` between two pages of 1,000 nodes takes at most 5 ms. Run by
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
            ruler: None,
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
        ruler: None,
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

/// SPEC-EDT-008 T-11 (TR-1, TR-2): `SerializeSelection` on 500 selected
/// nodes (shapes, texts, images and groups) takes at most 20 ms on average,
/// and `Paste` of that fragment into the same document, with its view-model
/// update, at most 30 ms.
#[test]
#[ignore = "release only; run by just test-rust"]
fn spec_edt_008_t11_copying_and_pasting_500_nodes() {
    use chromavel_engine::core::{TextData, TextStyle};
    use chromavel_engine::protocol::{PasteContent, PastePlacement, Query, QueryResult};
    let mut session = Session::new(SessionConfig::default(), Box::new(SequentialHost::new()));
    let mut host = chromavel_engine::host::LocalHost::default();
    let artboard = session
        .dispatch(Command::NewDocument {
            name: "Clipboard".to_owned(),
            page_name: "Page 1".to_owned(),
            artboard_name: "Artboard".to_owned(),
            artboard_size: [4000.0, 4000.0],
            background: None,
        })
        .unwrap()
        .created[0];
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbaImage::from_pixel(64, 64, image::Rgba([200, 40, 40, 255]))
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    assert!(
        session
            .submit(
                1,
                Command::ImportImage {
                    bytes: png.into_inner(),
                    name: "photo.png".to_owned(),
                    target: None,
                    at: None,
                    canvas: None,
                },
            )
            .is_none()
    );
    host.run(&mut session);
    let image = session.take_completed().remove(0).1.unwrap().created[0];
    let node = |name: &str, kind: NodeKind, x: f64| NewNode {
        name: name.to_owned(),
        transform: [1.0, 0.0, 0.0, 1.0, x, 300.0],
        opacity: 1.0,
        blend_mode: BlendMode::Normal,
        visible: true,
        locked: false,
        kind,
        extensions: ExtensionMap::new(),
    };
    let shape = || {
        NodeKind::Shape(ShapeData::new(
            ShapeGeometry::Rectangle {
                corner_radii: [0.0; 4],
            },
            Size::new(80.0, 60.0),
        ))
    };
    let text = || NodeKind::Text(TextData::new("Caption", TextStyle::new("Inter")));
    let insert = |session: &mut Session, node: NewNode| {
        session
            .dispatch(Command::InsertNode {
                node,
                parent: ParentRef::Node(artboard),
                index: None,
            })
            .unwrap()
            .created[0]
    };
    let rect = insert(&mut session, node("Shape", shape(), 200.0));
    let label = insert(&mut session, node("Text", text(), 400.0));
    let inner = insert(&mut session, node("Inner", shape(), 600.0));
    let caption = insert(&mut session, node("Caption", text(), 700.0));
    let group = session
        .dispatch(Command::Group {
            ids: Some(vec![inner, caption]),
            name: "Group".to_owned(),
        })
        .unwrap()
        .created[0];
    session
        .dispatch(Command::Select {
            ids: vec![image, rect, label, group],
            mode: SelectMode::Replace,
        })
        .unwrap();
    // 125 sets of four roots.
    for _ in 0..124 {
        session.dispatch(Command::Duplicate { ids: None }).unwrap();
    }
    host.run(&mut session);
    let roots = session
        .document()
        .unwrap()
        .children(ParentRef::Node(artboard))
        .to_vec();
    assert_eq!(roots.len(), 500);
    session
        .dispatch(Command::Select {
            ids: roots,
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
    session.drain_events();

    let runs = 20_u32;
    let started = Instant::now();
    let mut bytes = Vec::new();
    for _ in 0..runs {
        let Ok(QueryResult::Fragment { bytes: copied, .. }) =
            session.query(&Query::SerializeSelection)
        else {
            panic!("no fragment");
        };
        bytes = copied;
    }
    let copy = started.elapsed().as_secs_f64() * 1_000.0 / f64::from(runs);

    let mut total = 0.0;
    for run in 0..runs {
        let started = Instant::now();
        let outcome = session
            .submit(
                run,
                Command::Paste {
                    content: PasteContent::Fragment {
                        bytes: bytes.clone(),
                    },
                    placement: PastePlacement::Auto,
                },
            )
            .expect("answered at once")
            .unwrap();
        session.drain_events();
        total += started.elapsed().as_secs_f64();
        assert_eq!(outcome.created.len(), 500);
        session.dispatch(Command::Undo).unwrap();
        session.drain_events();
    }
    let paste = total * 1_000.0 / f64::from(runs);
    println!(
        "500 selected nodes ({} bytes): copy {copy:.3} ms, paste {paste:.3} ms",
        bytes.len()
    );
    assert!(copy <= 20.0, "SerializeSelection: {copy} ms");
    assert!(paste <= 30.0, "Paste: {paste} ms");
}

/// SPEC-EDT-009 T-30 (TR-2): `SerializeDocument` of a 500-node document
/// (shapes and texts, the artboard included) takes at most 5 ms on average:
/// the part of an autosave that runs on the engine's thread.
#[test]
#[ignore = "release only; run by just test-rust"]
fn spec_edt_009_t30_serializing_500_nodes_takes_at_most_five_milliseconds() {
    use chromavel_engine::core::{TextData, TextStyle};
    use chromavel_engine::protocol::{Query, QueryResult};
    let mut session = Session::new(SessionConfig::default(), Box::new(SequentialHost::new()));
    let artboard = session
        .dispatch(Command::NewDocument {
            name: "Autosave".to_owned(),
            page_name: "Page 1".to_owned(),
            artboard_name: "Artboard".to_owned(),
            artboard_size: [4000.0, 4000.0],
            background: None,
        })
        .unwrap()
        .created[0];
    for index in 0..499_u32 {
        let x = f64::from(index % 25) * 150.0;
        let y = f64::from(index / 25) * 150.0;
        let kind = if index % 5 == 0 {
            NodeKind::Text(TextData::new(
                format!("Caption {index}"),
                TextStyle::new("Inter"),
            ))
        } else {
            NodeKind::Shape(ShapeData::new(
                ShapeGeometry::Rectangle {
                    corner_radii: [0.0; 4],
                },
                Size::new(100.0, 100.0),
            ))
        };
        session
            .dispatch(Command::InsertNode {
                node: NewNode {
                    name: format!("Node {index}"),
                    transform: [1.0, 0.0, 0.0, 1.0, x, y],
                    opacity: 1.0,
                    blend_mode: BlendMode::Normal,
                    visible: true,
                    locked: false,
                    kind,
                    extensions: ExtensionMap::new(),
                },
                parent: ParentRef::Node(artboard),
                index: None,
            })
            .unwrap();
    }
    assert_eq!(session.document().unwrap().node_count(), 500);
    session.drain_events();

    let runs = 50_u32;
    let mut length = 0;
    let started = Instant::now();
    for _ in 0..runs {
        let Ok(QueryResult::Document { bytes, .. }) = session.query(&Query::SerializeDocument)
        else {
            panic!("no document");
        };
        length = bytes.len();
    }
    let mean = started.elapsed().as_secs_f64() * 1_000.0 / f64::from(runs);
    println!("SerializeDocument of 500 nodes ({length} bytes): {mean:.3} ms");
    assert!(mean <= 5.0, "SerializeDocument: {mean} ms");
}

#[test]
#[ignore = "release only; run by just test-rust"]
fn spec_edt_011_t17_snapping_among_1000_candidates() {
    use chromavel_engine::core::{Point, Vec2};
    use chromavel_engine::protocol::ViewOptions;
    use chromavel_engine::render::OverlayList;
    use chromavel_engine::session::snap::{self, Axes, Targets};

    let mut session = document();
    // Every shape in view: 1,000 visible candidates.
    session.set_viewport(chromavel_engine::render::Viewport::new(Point::ORIGIN, 0.25));
    let doc = session.document().unwrap();
    let page = doc.pages()[0];
    let first = session.selection()[0];
    let parent = doc.parent(first).unwrap();
    let twenty: Vec<NodeId> = doc.children(parent).iter().copied().take(20).collect();
    let extents = session.typesetter().extents(doc);
    let view = *session.viewport();
    let options = ViewOptions::default();

    let rounds = 200_u32;
    let started = Instant::now();
    let mut targets = Targets::none();
    for _ in 0..rounds {
        targets = Targets::collect(doc, page, &twenty, &options, &view, &extents);
    }
    let collect = started.elapsed().as_secs_f64() * 1_000.0 / f64::from(rounds);
    assert!(!targets.is_empty());

    let bounds = twenty
        .iter()
        .filter_map(|&id| snap::page_bounds(doc, id, &extents))
        .reduce(|a, b| a.union(b))
        .unwrap();
    let moves = 5_000_u32;
    let mut snapped = 0_u32;
    let started = Instant::now();
    for index in 0..moves {
        let offset = Vec2::new(f64::from(index % 997) * 0.37, f64::from(index % 211) * 0.53);
        let result = targets.snap_box(bounds + offset, Axes::BOTH);
        let mut out = OverlayList::default();
        snap::overlay(&result, &view, &mut out);
        snapped += u32::from(!result.matches.is_empty());
        std::hint::black_box(&out);
    }
    let per_event = started.elapsed().as_secs_f64() * 1_000.0 / f64::from(moves);
    println!(
        "snap targets: {collect:.4} ms to collect; {per_event:.4} ms per event ({snapped} of {moves} snapped)"
    );
    assert!(snapped > 0);
    assert!(collect <= 2.0, "collect: {collect} ms");
    assert!(per_event <= 0.3, "per event: {per_event} ms");
}

#[test]
#[ignore = "release only; run by just test-rust"]
fn spec_edt_011_t17_dragging_20_nodes_with_snapping_on_against_off() {
    use chromavel_engine::core::Point;
    use chromavel_engine::protocol::ViewOptionsPatch;

    // The mean per event of the same drag of 20 nodes among 1,000 visible
    // candidates, the smart-guide overlay included; the best of two runs.
    let mean = |snapping: bool| {
        let mut session = document();
        let doc = session.document().unwrap();
        let first = session.selection()[0];
        let parent = doc.parent(first).unwrap();
        let twenty: Vec<NodeId> = doc.children(parent).iter().copied().take(20).collect();
        session
            .dispatch(Command::Select {
                ids: twenty,
                mode: SelectMode::Replace,
            })
            .unwrap();
        // At 25 %, the press at (50, 50) is the first node's center, and
        // the whole artboard is in view.
        session.set_viewport(chromavel_engine::render::Viewport::new(
            Point::new(-150.0, -150.0),
            0.25,
        ));
        session
            .dispatch(Command::SetViewOptions {
                options: ViewOptionsPatch {
                    snapping: Some(snapping),
                    ..ViewOptionsPatch::default()
                },
            })
            .unwrap();
        session.drain_events();
        mean_ms(&mut session, 200);
        mean_ms(&mut session, 1_000).min(mean_ms(&mut session, 1_000))
    };
    let off = mean(false);
    let on = mean(true);
    let added = on - off;
    println!("dragging 20 nodes: {off:.4} ms off, {on:.4} ms on, {added:.4} ms added per event");
    assert!(added <= 0.3, "snapping adds {added} ms per event");
}

/// Puts nine more artboards in a row right of the first one of [`document`]
/// and spreads the shapes over the ten.
fn ten_artboards(session: &mut Session) -> Vec<NodeId> {
    use chromavel_engine::protocol::ReorderTarget;
    let page = session.document().unwrap().pages()[0];
    let first = session
        .document()
        .unwrap()
        .children(ParentRef::Page(page))
        .to_vec();
    let shapes = session
        .document()
        .unwrap()
        .children(ParentRef::Node(first[0]))
        .to_vec();
    let mut artboards = first;
    for _ in 1..10 {
        let created = session
            .dispatch(Command::AddArtboard {
                name: "Artboard".to_owned(),
                size: [4000.0, 4000.0],
            })
            .unwrap()
            .created;
        artboards.extend(created);
    }
    for (chunk, &artboard) in shapes.chunks(100).zip(&artboards).skip(1) {
        session
            .dispatch(Command::Reorder {
                ids: Some(chunk.to_vec()),
                to: ReorderTarget::Into {
                    parent: ParentRef::Node(artboard),
                    index: 0,
                },
            })
            .unwrap();
    }
    artboards
}

#[test]
#[ignore = "release only; run by just test-rust"]
fn spec_edt_012_t14_reparenting_20_nodes_across_10_artboards() {
    use chromavel_engine::core::Point;
    use chromavel_engine::protocol::ViewOptionsPatch;

    // The same drag of 20 nodes from artboard to artboard, the best of four
    // runs; inside a group they keep their parent.
    let mean = |reparenting: bool| {
        let mut session = document();
        let artboards = ten_artboards(&mut session);
        session
            .dispatch(Command::SetViewOptions {
                options: ViewOptionsPatch {
                    snapping: Some(false),
                    ..ViewOptionsPatch::default()
                },
            })
            .unwrap();
        let twenty: Vec<NodeId> = {
            let doc = session.document().unwrap();
            let children = doc.children(ParentRef::Node(artboards[0]));
            children.iter().copied().take(20).collect()
        };
        if !reparenting {
            session
                .dispatch(Command::Group {
                    ids: Some(twenty.clone()),
                    name: "Group".to_owned(),
                })
                .unwrap();
        }
        session
            .dispatch(Command::Select {
                ids: twenty.clone(),
                mode: SelectMode::Replace,
            })
            .unwrap();
        // At 6 %, the first node's center is at the press at (50, 50), and a
        // drag of 1,400 CSS px crosses six artboards.
        let zoom = 0.06;
        session.set_viewport(chromavel_engine::render::Viewport::new(
            Point::new(50.0 - 50.0 / zoom, 50.0 - 50.0 / zoom),
            zoom,
        ));
        session.drain_events();
        session.handle_input(pointer(0, 0.0));
        session.handle_input(pointer(1, 200.0));
        session.handle_input(pointer(1, 400.0));
        let parent = session.document().unwrap().parent(twenty[0]).unwrap();
        assert_eq!(
            matches!(parent, ParentRef::Node(id) if artboards[1..].contains(&id)),
            reparenting
        );
        session.handle_input(pointer(2, 0.0));
        let drag = |session: &mut Session| {
            let moves = 1_000_u32;
            let started = Instant::now();
            session.handle_input(pointer(0, 0.0));
            for index in 1..=moves {
                session.handle_input(pointer(1, f64::from(index * 7 % 1_400)));
                session.drain_events();
            }
            session.handle_input(pointer(2, 0.0));
            session.drain_events();
            started.elapsed().as_secs_f64() * 1_000.0 / f64::from(moves + 2)
        };
        (0..4)
            .map(|_| drag(&mut session))
            .fold(f64::INFINITY, f64::min)
    };
    let without = mean(false);
    let with = mean(true);
    let added = with - without;
    println!(
        "dragging 20 nodes across 10 artboards: {with:.4} ms per event, {without:.4} ms inside a group, {added:.4} ms added"
    );
    assert!(added <= 0.2, "reparenting adds {added} ms per event");
}

#[test]
#[ignore = "release only; run by just test-rust"]
fn spec_edt_012_t14_switching_between_pages_of_1000_nodes() {
    let mut session = document();
    session
        .dispatch(Command::DuplicatePage {
            page: None,
            name: "Copy".to_owned(),
        })
        .unwrap();
    session.drain_events();
    let pages = session.document().unwrap().pages().to_vec();
    assert_eq!(session.document().unwrap().node_count(), 2_000);
    let switches = 100_u32;
    let started = Instant::now();
    for index in 0..switches {
        let page = pages[index as usize % 2];
        session.dispatch(Command::SetActivePage { page }).unwrap();
        session.drain_events();
    }
    let mean = started.elapsed().as_secs_f64() * 1_000.0 / f64::from(switches);
    println!("SetActivePage between two pages of 1,000 nodes: {mean:.3} ms");
    assert!(mean <= 5.0, "SetActivePage: {mean} ms");
}
