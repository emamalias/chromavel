//! The session with a renderer (SPEC-RND-001 steps 11 – 12; T-10 through the
//! session). They need the software adapter, so plain `cargo test` skips
//! them; `just test-golden` runs them.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test helpers: a failure fails the test"
)]

use std::cell::Cell;
use std::rc::Rc;

use chromavel_core::{BlendMode, ExtensionMap, NodeKind, PropPatch, ShapeData, ShapeGeometry};
use chromavel_render::{
    AdapterPreference, Content, ContentKey, ContentProducer, FrameOutcome, NodeKindTag,
    OverlayItem, OverlayList, ProduceContext, ProduceRequest, ProduceResult, Renderer,
    RendererConfig, Viewport,
};

use super::*;
use crate::protocol::{DrawnFrame, InputEvent, NewNode};
use crate::session::ToolInput;

/// A sequential host that counts frame requests.
#[derive(Debug)]
struct FrameHost {
    ids: SequentialHost,
    frames: Rc<Cell<u32>>,
}

impl Host for FrameHost {
    fn random_u128(&mut self) -> u128 {
        self.ids.random_u128()
    }

    fn request_frame(&mut self) {
        self.frames.set(self.frames.get() + 1);
    }
}

fn session() -> (Session, Rc<Cell<u32>>, NodeId) {
    let frames = Rc::new(Cell::new(0));
    let mut session = Session::new(
        SessionConfig::default(),
        Box::new(FrameHost {
            ids: SequentialHost::new(),
            frames: Rc::clone(&frames),
        }),
    );
    let artboard = session
        .dispatch(Command::NewDocument {
            name: "Poster".to_owned(),
            page_name: "Page 1".to_owned(),
            artboard_name: "Artboard".to_owned(),
            artboard_size: [64.0, 64.0],
            background: None,
        })
        .unwrap()
        .created[0];
    (session, frames, artboard)
}

fn renderer() -> Renderer {
    let mut renderer = Renderer::headless(AdapterPreference::Software, RendererConfig::default())
        .expect("no software adapter; install Lavapipe");
    renderer.resize(64, 64, 1.0);
    renderer
}

fn rectangle() -> NewNode {
    NewNode {
        name: "Rectangle".to_owned(),
        transform: [1.0, 0.0, 0.0, 1.0, 8.0, 8.0],
        opacity: 1.0,
        blend_mode: BlendMode::Normal,
        visible: true,
        locked: false,
        kind: NodeKind::Shape(
            ShapeData::new(
                ShapeGeometry::Rectangle {
                    corner_radii: [0.0; 4],
                },
                Size::new(16.0, 16.0),
            )
            .with_fill(Some(Paint::Solid(chromavel_core::Color::new(
                1.0, 0.0, 0.0, 1.0,
            )))),
        ),
        extensions: ExtensionMap::new(),
    }
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn changes_request_frames_and_idle_frames_draw_nothing() {
    // Step 11: frame scheduling through the host.
    let (mut session, frames, artboard) = session();
    assert_eq!(frames.get(), 0, "no renderer, no frames");
    session.attach_renderer(renderer());
    assert_eq!(frames.get(), 1);
    assert_eq!(session.render_frame(), Some(Ok(FrameOutcome::Complete)));
    assert_eq!(session.render_frame(), Some(Ok(FrameOutcome::Skipped)));

    // A drawn change asks for a frame; a name change does not.
    let rect = session
        .dispatch(Command::InsertNode {
            node: rectangle(),
            parent: ParentRef::Node(artboard),
            index: None,
        })
        .unwrap()
        .created[0];
    assert_eq!(frames.get(), 2);
    assert_eq!(session.render_frame(), Some(Ok(FrameOutcome::Complete)));
    session
        .dispatch(Command::SetProps {
            ids: Some(vec![rect]),
            patch: PropPatch {
                common: chromavel_core::CommonPatch {
                    name: Some("Renamed".to_owned()),
                    ..chromavel_core::CommonPatch::default()
                },
                ..PropPatch::default()
            },
        })
        .unwrap();
    assert_eq!(frames.get(), 2);
    assert_eq!(session.render_frame(), Some(Ok(FrameOutcome::Skipped)));

    // Undo, a viewport and another document each ask for one.
    session.dispatch(Command::Undo).unwrap();
    session.dispatch(Command::Undo).unwrap();
    assert_eq!(frames.get(), 3, "undoing the name draws nothing");
    assert_eq!(session.render_frame(), Some(Ok(FrameOutcome::Complete)));
    session.set_viewport(Viewport::new(chromavel_core::Point::new(4.0, 4.0), 2.0));
    assert_eq!(frames.get(), 4);
    assert_eq!(session.render_frame(), Some(Ok(FrameOutcome::Complete)));
    session
        .dispatch(Command::NewDocument {
            name: "Other".to_owned(),
            page_name: "Page 1".to_owned(),
            artboard_name: "Artboard".to_owned(),
            artboard_size: [32.0, 32.0],
            background: None,
        })
        .unwrap();
    assert_eq!(frames.get(), 5);
    assert_eq!(session.render_frame(), Some(Ok(FrameOutcome::Complete)));
    assert_eq!(session.render_frame(), Some(Ok(FrameOutcome::Skipped)));
}

/// Shapes whose content is pending on the first request.
struct SlowProducer {
    calls: Cell<u32>,
}

impl ContentProducer for SlowProducer {
    fn kind(&self) -> NodeKindTag {
        NodeKindTag::Shape
    }

    fn cache_key(&self, _node: &Node, _request: &ProduceRequest<'_>) -> ContentKey {
        ContentKey(0)
    }

    fn produce(
        &self,
        ctx: &mut ProduceContext<'_>,
        _node: &Node,
        _request: &ProduceRequest<'_>,
    ) -> ProduceResult {
        self.calls.set(self.calls.get() + 1);
        let content: Content = ctx.swatch(chromavel_core::Color::new(0.0, 0.0, 1.0, 1.0));
        if self.calls.get() == 1 {
            ProduceResult::Pending {
                placeholder: Some(content),
            }
        } else {
            ProduceResult::Ready(content)
        }
    }
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn pending_content_refines_on_another_frame() {
    // Edge case "content pending": placeholder, `Refining`, another frame.
    let (mut session, frames, artboard) = session();
    let mut renderer = renderer();
    renderer.register_producer(Box::new(SlowProducer {
        calls: Cell::new(0),
    }));
    session.attach_renderer(renderer);
    session
        .dispatch(Command::InsertNode {
            node: rectangle(),
            parent: ParentRef::Node(artboard),
            index: None,
        })
        .unwrap();
    let requested = frames.get();
    assert_eq!(session.render_frame(), Some(Ok(FrameOutcome::Refining)));
    assert_eq!(frames.get(), requested + 1);
    assert_eq!(session.render_frame(), Some(Ok(FrameOutcome::Complete)));
    assert_eq!(frames.get(), requested + 1);
    assert_eq!(session.render_frame(), Some(Ok(FrameOutcome::Skipped)));
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn device_loss_is_reported_and_recovered() {
    // T-10 through the session; without a renderer or document there is no frame.
    let mut bare = Session::new(SessionConfig::default(), Box::new(SequentialHost::new()));
    assert_eq!(bare.render_frame(), None);
    assert!(pollster::block_on(bare.recover_renderer()).is_none());
    bare.attach_renderer(renderer());
    assert_eq!(bare.render_frame(), None);

    let (mut session, frames, _) = session();
    let renderer = renderer();
    renderer.destroy_device();
    session.attach_renderer(renderer);
    assert_eq!(
        session
            .render_frame()
            .and_then(Result::err)
            .map(|error| error.code()),
        Some("gpu.device_lost")
    );
    let requested = frames.get();
    assert_eq!(pollster::block_on(session.recover_renderer()), Some(Ok(())));
    assert_eq!(frames.get(), requested + 1);
    assert_eq!(session.render_frame(), Some(Ok(FrameOutcome::Complete)));
}

/// The pixel at (`x`, `y`) of the session's first page at zoom 1.
fn pixel_at(session: &mut Session, x: u32, y: u32) -> [u8; 4] {
    let document = session.document.as_ref().unwrap();
    let page = document.pages()[0];
    let image = session
        .renderer
        .renderer
        .as_mut()
        .unwrap()
        .render_to_image(&chromavel_render::RenderRequest {
            document,
            page,
            mode: chromavel_render::RenderMode::Screen {
                viewport: Viewport::new(chromavel_core::Point::ORIGIN, 1.0),
            },
            text: &session.typesetter,
            adjustments: &session.adjustments,
            unadjusted: chromavel_render::NO_NODES,
        })
        .unwrap()
        .wait()
        .unwrap();
    let at = ((y * image.width + x) * 4) as usize;
    let mut rgba = [0; 4];
    rgba.copy_from_slice(&image.rgba[at..at + 4]);
    rgba
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn t8_image_shows_a_placeholder_while_its_decode_is_withheld() {
    // SPEC-AST-001 T-8 (FR-10): an image imported before the renderer was
    // attached has no texture; its decode is held, the placeholder fills its
    // bounds, and releasing the decode shows the image.
    use std::io::Cursor;

    use image::{ImageFormat, Rgba, RgbaImage};

    let (mut session, frames, _) = session();
    let mut host = crate::host::LocalHost::default();
    let mut png = Cursor::new(Vec::new());
    RgbaImage::from_pixel(32, 32, Rgba([200, 30, 30, 255]))
        .write_to(&mut png, ImageFormat::Png)
        .unwrap();
    assert!(
        session
            .submit(
                1,
                Command::ImportImage {
                    bytes: png.into_inner(),
                    name: "red.png".to_owned(),
                    target: None,
                    at: None,
                    canvas: None,
                },
            )
            .is_none()
    );
    host.run(&mut session);
    assert!(session.take_completed()[0].1.is_ok());

    session.attach_renderer(renderer());
    host.hold_decodes(true);
    assert_eq!(session.render_frame(), Some(Ok(FrameOutcome::Complete)));
    host.run(&mut session);
    // Waiting for the decode asks for no further frames.
    let requested = frames.get();
    assert_eq!(session.render_frame(), Some(Ok(FrameOutcome::Skipped)));
    assert_eq!(frames.get(), requested);
    let placeholder = chromavel_render::premultiplied_rgba8(chromavel_render::IMAGE_PLACEHOLDER);
    assert_eq!(pixel_at(&mut session, 32, 32), placeholder);
    assert_eq!(pixel_at(&mut session, 20, 20), placeholder);
    assert_ne!(pixel_at(&mut session, 8, 8), placeholder);

    host.release(&mut session);
    assert_eq!(frames.get(), requested + 1);
    assert_eq!(session.render_frame(), Some(Ok(FrameOutcome::Complete)));
    assert_eq!(pixel_at(&mut session, 32, 32), [200, 30, 30, 255]);
    assert_eq!(pixel_at(&mut session, 20, 20), [200, 30, 30, 255]);
    // TR-4: the session keeps no pixels; the renderer holds the texture.
    let memory = session.renderer_mut().unwrap().memory_stats();
    assert_eq!(memory.assets, 1);
}

/// Clears the selection, whose handles (SPEC-EDT-002 FR-34) would cover pixels
/// the tests sample.
fn deselect(session: &mut Session) {
    session
        .dispatch(Command::Select {
            ids: Vec::new(),
            mode: crate::protocol::SelectMode::Replace,
        })
        .unwrap();
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn shape_changes_redraw_and_undo() {
    // SPEC-VEC-001 acceptance: changing a shape's parameters updates the canvas, and
    // undo and redo restore each state.
    const RED: [u8; 4] = [255, 0, 0, 255];
    const BLUE: [u8; 4] = [0, 0, 255, 255];
    let (mut session, _, artboard) = session();
    session.attach_renderer(renderer());
    let rect = session
        .dispatch(Command::InsertNode {
            node: rectangle(),
            parent: ParentRef::Node(artboard),
            index: None,
        })
        .unwrap()
        .created[0];
    deselect(&mut session);
    assert_eq!(session.render_frame(), Some(Ok(FrameOutcome::Complete)));
    // The rectangle covers 8 – 24; (9, 9) is inside its corner, outside an ellipse.
    assert_eq!(pixel_at(&mut session, 16, 16), RED);
    assert_eq!(pixel_at(&mut session, 9, 9), RED);

    session
        .dispatch(Command::SetProps {
            ids: Some(vec![rect]),
            patch: PropPatch {
                kind: Some(chromavel_core::KindPatch::Shape(
                    chromavel_core::ShapePatch {
                        geometry: Some(ShapeGeometry::Ellipse),
                        fill: Some(Some(Paint::Solid(chromavel_core::Color::new(
                            0.0, 0.0, 1.0, 1.0,
                        )))),
                        ..chromavel_core::ShapePatch::default()
                    },
                )),
                ..PropPatch::default()
            },
        })
        .unwrap();
    assert_eq!(session.render_frame(), Some(Ok(FrameOutcome::Complete)));
    let ellipse = (pixel_at(&mut session, 16, 16), pixel_at(&mut session, 9, 9));
    assert_eq!(ellipse.0, BLUE);
    assert_ne!(ellipse.1, BLUE);
    assert_ne!(ellipse.1, RED);

    session.dispatch(Command::Undo).unwrap();
    assert_eq!(session.render_frame(), Some(Ok(FrameOutcome::Complete)));
    assert_eq!(pixel_at(&mut session, 16, 16), RED);
    assert_eq!(pixel_at(&mut session, 9, 9), RED);

    session.dispatch(Command::Redo).unwrap();
    assert_eq!(session.render_frame(), Some(Ok(FrameOutcome::Complete)));
    assert_eq!(
        (pixel_at(&mut session, 16, 16), pixel_at(&mut session, 9, 9)),
        ellipse
    );
}

/// The top-left pixel and the size of the first page drawn with its origin at
/// (-32, -32), so that the pixel shows the pasteboard beyond the artboard's shadow.
fn pasteboard_pixel(session: &mut Session) -> ([u8; 4], (u32, u32)) {
    let document = session.document().unwrap().clone();
    let page = document.pages()[0];
    let image = session
        .renderer_mut()
        .unwrap()
        .render_to_image(&chromavel_render::RenderRequest {
            document: &document,
            page,
            mode: chromavel_render::RenderMode::Screen {
                viewport: Viewport::new(chromavel_core::Point::new(-32.0, -32.0), 1.0),
            },
            text: &chromavel_render::chromavel_text::Typesetter::default(),
            adjustments: &chromavel_render::adjust::AdjustmentRegistry::new(),
            unadjusted: chromavel_render::NO_NODES,
        })
        .unwrap()
        .wait()
        .unwrap();
    let mut rgba = [0; 4];
    rgba.copy_from_slice(&image.rgba[..4]);
    (rgba, (image.width, image.height))
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn canvas_size_and_pasteboard_reach_the_renderer() {
    // SPEC-EDT-001 FR-10, TR-4 and section 5 (T-0172): the backing size follows
    // `SetCanvasSize`, a canvas without area draws nothing, and the theme's
    // pasteboard applies now and to a renderer attached later.
    let (mut session, frames, _) = session();
    session.attach_renderer(renderer());
    assert_eq!(session.render_frame(), Some(Ok(FrameOutcome::Complete)));

    let requested = frames.get();
    session
        .dispatch(Command::SetPasteboard {
            color: chromavel_core::Color::new(0.0, 0.0, 1.0, 1.0),
        })
        .unwrap();
    assert_eq!(frames.get(), requested + 1, "a new pasteboard draws");
    assert_eq!(session.render_frame(), Some(Ok(FrameOutcome::Complete)));
    assert_eq!(pasteboard_pixel(&mut session).0, [0, 0, 255, 255]);

    session
        .dispatch(Command::SetCanvasSize {
            size: [0.0, 0.0],
            device_pixel_ratio: 1.0,
            pixel_size: [0, 0],
        })
        .unwrap();
    assert_eq!(session.render_frame(), None, "no area, no frame");
    let requested = frames.get();
    session
        .dispatch(Command::SetCanvasSize {
            size: [40.0, 20.0],
            device_pixel_ratio: 2.0,
            pixel_size: [80, 40],
        })
        .unwrap();
    assert!(
        frames.get() > requested,
        "a size with area asks for a frame"
    );
    assert_eq!(session.render_frame(), Some(Ok(FrameOutcome::Complete)));
    assert_eq!(pasteboard_pixel(&mut session).1, (80, 40));

    // A detached renderer draws nothing; one attached later gets the pasteboard.
    assert!(session.detach_renderer().is_some());
    assert_eq!(session.render_frame(), None);
    session.attach_renderer(renderer());
    assert_eq!(session.render_frame(), Some(Ok(FrameOutcome::Complete)));
    assert_eq!(pasteboard_pixel(&mut session), ([0, 0, 255, 255], (80, 40)));
}

/// A sequential host with a clock the test sets.
#[derive(Debug)]
struct ClockHost {
    ids: SequentialHost,
    now: Rc<Cell<f64>>,
}

impl Host for ClockHost {
    fn random_u128(&mut self) -> u128 {
        self.ids.random_u128()
    }

    fn now_ms(&self) -> Option<f64> {
        Some(self.now.get())
    }
}

fn frame_stats(events: Vec<EngineEvent>) -> Vec<EngineEvent> {
    events
        .into_iter()
        .filter(|event| matches!(event, EngineEvent::FrameStats { .. }))
        .collect()
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn t10_debug_sessions_report_the_latency_of_drawn_input() {
    // SPEC-EDT-001 section 6 (T-0023): after a drawn frame, a debug session
    // reports the time from the oldest input it drew to the frame; skipped
    // frames and sessions without `debug` report nothing.
    let now = Rc::new(Cell::new(1_000.0));
    let config = SessionConfig {
        debug: true,
        ..SessionConfig::default()
    };
    let mut session = Session::new(
        config,
        Box::new(ClockHost {
            ids: SequentialHost::new(),
            now: Rc::clone(&now),
        }),
    );
    session
        .dispatch(Command::NewDocument {
            name: "Poster".to_owned(),
            page_name: "Page 1".to_owned(),
            artboard_name: "Artboard".to_owned(),
            artboard_size: [64.0, 64.0],
            background: None,
        })
        .unwrap();
    session
        .dispatch(Command::SetCanvasSize {
            size: [64.0, 64.0],
            device_pixel_ratio: 1.0,
            pixel_size: [64, 64],
        })
        .unwrap();
    session.attach_renderer(renderer());
    assert_eq!(session.render_frame(), Some(Ok(FrameOutcome::Complete)));
    let first = frame_stats(session.drain_events());
    assert!(
        matches!(
            first.as_slice(),
            [EngineEvent::FrameStats {
                outcome: DrawnFrame::Complete,
                latency_ms: None,
                draw_calls: 1..,
                ..
            }]
        ),
        "a frame without input has no latency: {first:?}"
    );

    // Two pans before one frame: the latency counts from the older.
    session.handle_input_at(InputEvent::Pan { delta: [4.0, 0.0] }, Some(990.0));
    session.handle_input_at(InputEvent::Pan { delta: [4.0, 0.0] }, Some(995.0));
    now.set(1_012.5);
    assert_eq!(session.render_frame(), Some(Ok(FrameOutcome::Complete)));
    let stats = frame_stats(session.drain_events());
    assert!(
        matches!(
            stats.as_slice(),
            [EngineEvent::FrameStats { latency_ms: Some(latency), .. }] if (*latency - 22.5).abs() < 1e-9
        ),
        "{stats:?}"
    );

    // An idle frame is skipped and reports nothing; the input it consumed is gone.
    session.handle_input_at(InputEvent::Pan { delta: [0.0, 0.0] }, Some(1_013.0));
    assert_eq!(session.render_frame(), Some(Ok(FrameOutcome::Skipped)));
    assert!(frame_stats(session.drain_events()).is_empty());
    session.handle_input(InputEvent::Pan { delta: [4.0, 0.0] });
    assert_eq!(session.render_frame(), Some(Ok(FrameOutcome::Complete)));
    assert!(matches!(
        frame_stats(session.drain_events()).as_slice(),
        [EngineEvent::FrameStats {
            latency_ms: None,
            ..
        }]
    ));

    // Without `debug`, no statistics.
    let (mut plain, _, _) = session_with_input();
    assert!(frame_stats(plain.drain_events()).is_empty());
}

/// A session without `debug` that drew a frame after a timed input.
fn session_with_input() -> (Session, Rc<Cell<u32>>, NodeId) {
    let (mut session, frames, artboard) = session();
    session
        .dispatch(Command::SetCanvasSize {
            size: [64.0, 64.0],
            device_pixel_ratio: 1.0,
            pixel_size: [64, 64],
        })
        .unwrap();
    session.attach_renderer(renderer());
    session.handle_input_at(InputEvent::Pan { delta: [4.0, 0.0] }, Some(1.0));
    assert_eq!(session.render_frame(), Some(Ok(FrameOutcome::Complete)));
    (session, frames, artboard)
}

/// Draws a fixed line after every other input, as the tool in charge.
#[derive(Debug)]
struct LineTool {
    shown: Rc<Cell<bool>>,
}

impl crate::session::Tool for LineTool {
    fn id(&self) -> &str {
        "test.tool.line"
    }

    fn on_input(&mut self, _ctx: &mut crate::session::ToolContext<'_>, _input: &ToolInput) {
        self.shown.set(!self.shown.get());
    }

    fn cursor(&self) -> crate::protocol::Cursor {
        crate::protocol::Cursor::Crosshair
    }

    fn overlay(&self, _view: &crate::session::ToolView<'_>, out: &mut OverlayList) {
        if self.shown.get() {
            out.push(OverlayItem::Line {
                from: chromavel_core::Point::new(0.0, 40.5),
                to: chromavel_core::Point::new(64.0, 40.5),
                color: chromavel_core::Color::new(0.0, 0.0, 1.0, 1.0),
            });
        }
    }

    fn cancel(&mut self) {}
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn the_tools_overlay_reaches_the_renderer_and_asks_for_a_frame() {
    // SPEC-EDT-003 FR-20 and TR-4 through the session.
    let (mut session, frames, _artboard) = session();
    let shown = Rc::new(Cell::new(false));
    session
        .register_tool(Box::new(LineTool {
            shown: Rc::clone(&shown),
        }))
        .unwrap();
    session
        .dispatch(Command::SetTool {
            tool: "test.tool.line".to_owned(),
        })
        .unwrap();
    session.attach_renderer(renderer());
    assert_eq!(session.render_frame(), Some(Ok(FrameOutcome::Complete)));
    let before = frames.get();
    let hover = InputEvent::PointerMove {
        pointer_id: 1,
        position: [10.0, 10.0],
        buttons: 0,
        modifiers: crate::protocol::Modifiers::default(),
        pointer_type: crate::protocol::PointerType::Mouse,
        pressure: None,
        coalesced: Vec::new(),
    };
    session.handle_input(hover.clone());
    assert!(shown.get());
    assert_eq!(frames.get(), before + 1, "a new overlay asks for a frame");
    assert_eq!(session.render_frame(), Some(Ok(FrameOutcome::Complete)));
    let expected = session.overlay().clone();
    assert!(!expected.is_empty());
    assert_eq!(
        session.renderer_mut().unwrap().overlay(),
        &expected,
        "the renderer draws the session's overlay"
    );
    // Hidden again: one more frame, which draws without it.
    session.handle_input(hover);
    assert_eq!(frames.get(), before + 2);
    assert_eq!(session.render_frame(), Some(Ok(FrameOutcome::Complete)));
    assert!(session.overlay().is_empty());
    assert_eq!(session.render_frame(), Some(Ok(FrameOutcome::Skipped)));
}

#[cfg(feature = "test-hooks")]
#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn a_capture_sets_the_exact_view_and_reads_back_the_settled_frame() {
    // T-0177: the browser goldens read the session's frame back through this hook.
    use crate::session::Capture;
    let (mut session, _frames, artboard) = session();
    session
        .dispatch(Command::InsertNode {
            node: rectangle(),
            parent: ParentRef::Node(artboard),
            index: None,
        })
        .unwrap();
    // The selection's handles would cover the sampled pixels.
    deselect(&mut session);
    assert!(matches!(
        session.debug_capture(Capture::Export { scale: 1.0 }),
        Err(chromavel_render::RenderError::InvalidRequest(_))
    ));
    session.attach_renderer(renderer());
    let pixel = |image: &chromavel_render::Image, x: u32, y: u32| {
        let at = ((y * image.width + x) * 4) as usize;
        image.rgba[at..at + 4].to_vec()
    };
    // At 2× zoom from (4, 4), the rectangle at (8, 8) – (24, 24) covers
    // (8, 8) – (40, 40) on a 48 × 32 canvas at ratio 2: 96 × 64 device pixels.
    let image = session
        .debug_capture(Capture::Screen {
            size: [48.0, 32.0],
            device_pixel_ratio: 2.0,
            origin: [4.0, 4.0],
            zoom: 2.0,
        })
        .unwrap()
        .expect("nothing is pending")
        .wait()
        .unwrap();
    assert_eq!((image.width, image.height), (96, 64));
    assert_eq!(pixel(&image, 20, 20), [255, 0, 0, 255]);
    assert_ne!(pixel(&image, 12, 12), [255, 0, 0, 255]);
    assert_eq!(session.viewport().zoom, 2.0);
    assert_eq!(session.viewport().pixel_size, (96, 64));
    // The export is the artboard alone, transparent where it has no background.
    let export = session
        .debug_capture(Capture::Export { scale: 1.0 })
        .unwrap()
        .expect("nothing is pending")
        .wait()
        .unwrap();
    assert_eq!((export.width, export.height), (64, 64));
    assert_eq!(pixel(&export, 0, 0), [0, 0, 0, 0]);
    assert_eq!(pixel(&export, 16, 16), [255, 0, 0, 255]);
    assert!(matches!(
        session.debug_capture(Capture::Screen {
            size: [48.0, 32.0],
            device_pixel_ratio: 1.0,
            origin: [0.0, 0.0],
            zoom: 0.0,
        }),
        Err(chromavel_render::RenderError::InvalidRequest(_))
    ));
}

/// A session with a renderer and one 32 × 32 red image filling 16 – 48.
#[cfg(feature = "test-hooks")]
fn with_red_image() -> (Session, NodeId) {
    use std::io::Cursor;

    use image::{ImageFormat, Rgba, RgbaImage};

    let (mut session, _, _) = session();
    session.attach_renderer(renderer());
    let mut host = crate::host::LocalHost::default();
    let mut png = Cursor::new(Vec::new());
    RgbaImage::from_pixel(32, 32, Rgba([200, 30, 30, 255]))
        .write_to(&mut png, ImageFormat::Png)
        .unwrap();
    assert!(
        session
            .submit(
                1,
                Command::ImportImage {
                    bytes: png.into_inner(),
                    name: "red.png".to_owned(),
                    target: None,
                    at: None,
                    canvas: None,
                },
            )
            .is_none()
    );
    host.run(&mut session);
    let image = session.take_completed()[0].1.as_ref().unwrap().created[0];
    deselect(&mut session);
    (session, image)
}

#[cfg(feature = "test-hooks")]
#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn spec_img_001_t9_a_frame_between_previews_shows_the_preview() {
    use crate::protocol::{AdjustmentRef, ParamValue};

    let (mut session, image) = with_red_image();
    assert_eq!(pixel_at(&mut session, 32, 32), [200, 30, 30, 255]);
    session
        .dispatch(Command::BeginInteraction { interaction: 1 })
        .unwrap();
    let preview = |session: &mut Session, amount: f64| {
        session
            .dispatch(Command::SetAdjustmentParams {
                ids: Some(vec![image]),
                at: AdjustmentRef::Id {
                    id: "chromavel.test.invert".to_owned(),
                },
                params: [("amount".to_owned(), ParamValue::Number(amount))].into(),
                interaction: Some(1),
            })
            .unwrap();
    };
    preview(&mut session, 1.0);
    assert_eq!(pixel_at(&mut session, 32, 32), [55, 225, 225, 255]);
    preview(&mut session, 0.0);
    assert_eq!(pixel_at(&mut session, 32, 32), [200, 30, 30, 255]);
    preview(&mut session, 1.0);
    session
        .dispatch(Command::CommitInteraction { interaction: 1 })
        .unwrap();
    assert_eq!(pixel_at(&mut session, 32, 32), [55, 225, 225, 255]);
    session.dispatch(Command::Undo).unwrap();
    assert_eq!(pixel_at(&mut session, 32, 32), [200, 30, 30, 255]);
}

#[cfg(feature = "test-hooks")]
#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn spec_img_001_t18_a_failing_chain_is_drawn_unadjusted_with_one_notice() {
    use std::sync::Arc;

    use chromavel_core::{AdjustmentId, AdjustmentInstance, ImagePatch, KindPatch};
    use chromavel_render::adjust::{
        AdjustmentDef, AdjustmentParam, AdjustmentUnit, ShaderFn, WorkingSpace,
    };

    struct Broken;
    const PARAMS: [AdjustmentParam; 1] = [AdjustmentParam {
        name: "amount",
        min: 0.0,
        max: 1.0,
        default: 0.0,
        step: 0.1,
        precision: 1,
        unit: AdjustmentUnit::None,
    }];
    impl AdjustmentDef for Broken {
        fn id(&self) -> &str {
            "test.broken"
        }
        fn params(&self) -> &[AdjustmentParam] {
            &PARAMS
        }
        fn working_space(&self) -> WorkingSpace {
            WorkingSpace::Gamma
        }
        fn shader(&self) -> ShaderFn {
            ShaderFn {
                name: "adj_test_broken",
                source: "fn adj_test_broken(c: vec3<f32>, p: vec4<f32>) -> vec3<f32> {\n    \
                         return missing;\n}\n",
            }
        }
    }

    let (mut session, image) = with_red_image();
    session.adjustments.register_unchecked(Arc::new(Broken));
    session.drain_events();
    for amount in [0.5, 0.7, 0.9] {
        let instance = AdjustmentInstance::new(AdjustmentId::new("test.broken").unwrap())
            .with_params([("amount".to_owned(), serde_json::json!(amount))].into());
        session
            .dispatch(Command::SetProps {
                ids: Some(vec![image]),
                patch: PropPatch {
                    kind: Some(KindPatch::Image(ImagePatch {
                        adjustments: Some(vec![instance]),
                        ..ImagePatch::default()
                    })),
                    ..PropPatch::default()
                },
            })
            .unwrap();
        deselect(&mut session);
        assert!(session.render_frame().unwrap().is_ok());
        assert_eq!(pixel_at(&mut session, 32, 32), [200, 30, 30, 255]);
    }
    let notices: Vec<_> = session
        .drain_events()
        .into_iter()
        .filter_map(|event| match event {
            EngineEvent::Notice { notice }
                if notice.code == crate::protocol::codes::ADJUST_SHADER_FAILED =>
            {
                Some(notice)
            }
            _ => None,
        })
        .collect();
    assert_eq!(notices.len(), 1, "once per session");
}

/// Reads the screen through the capture hook of the test-hooks build.
#[cfg(feature = "test-hooks")]
#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn spec_img_001_t23_the_compare_preview_draws_the_originals_on_screen_only() {
    use crate::protocol::ParamValue;
    use crate::session::Capture;

    let (mut session, image) = with_red_image();
    let artboard = {
        let document = session.document().unwrap();
        document.children(ParentRef::Page(document.pages()[0]))[0]
    };
    // A shape beside the image is drawn the same either way.
    session
        .dispatch(Command::InsertNode {
            node: rectangle(),
            parent: ParentRef::Node(artboard),
            index: None,
        })
        .unwrap();
    deselect(&mut session);
    let screen = |session: &mut Session| {
        session
            .debug_capture(Capture::Screen {
                size: [64.0, 64.0],
                device_pixel_ratio: 1.0,
                origin: [0.0, 0.0],
                zoom: 1.0,
            })
            .unwrap()
            .expect("nothing is pending")
            .wait()
            .unwrap()
            .rgba
    };
    let export = |session: &mut Session| {
        session
            .debug_capture(Capture::Export { scale: 1.0 })
            .unwrap()
            .expect("nothing is pending")
            .wait()
            .unwrap()
            .rgba
    };
    let original = screen(&mut session);
    session
        .dispatch(Command::SetParam {
            ids: Some(vec![image]),
            param: "chromavel.adjust.exposure.stops".to_owned(),
            value: ParamValue::Number(1.0),
            interaction: None,
        })
        .unwrap();
    deselect(&mut session);
    let adjusted = screen(&mut session);
    assert_ne!(adjusted, original);
    let adjusted_export = export(&mut session);
    let thumbnail = session.render_thumbnail(64).unwrap().wait().unwrap().rgba;
    let compiled = session
        .renderer
        .renderer
        .as_ref()
        .unwrap()
        .stats()
        .adjustment_pipelines;

    session
        .dispatch(Command::SetComparePreview {
            ids: Some(vec![image]),
            show_original: true,
        })
        .unwrap();
    assert_eq!(
        screen(&mut session),
        original,
        "the original, byte for byte"
    );
    assert_eq!(
        session
            .renderer
            .renderer
            .as_ref()
            .unwrap()
            .stats()
            .adjustment_passes,
        0,
        "no adjustment pass"
    );
    // Export mode, the thumbnail and the selection's picture are adjusted.
    assert_eq!(export(&mut session), adjusted_export);
    assert_eq!(
        session.render_thumbnail(64).unwrap().wait().unwrap().rgba,
        thumbnail
    );
    session
        .dispatch(Command::Select {
            ids: vec![image],
            mode: crate::protocol::SelectMode::Replace,
        })
        .unwrap();
    let picture = session.render_selection(64).unwrap().wait().unwrap().rgba;
    session
        .dispatch(Command::SetComparePreview {
            ids: None,
            show_original: false,
        })
        .unwrap();
    assert_eq!(
        session.render_selection(64).unwrap().wait().unwrap().rgba,
        picture
    );
    deselect(&mut session);
    assert_eq!(screen(&mut session), adjusted, "the adjusted frame again");
    assert_eq!(
        session
            .renderer
            .renderer
            .as_ref()
            .unwrap()
            .stats()
            .adjustment_pipelines,
        compiled,
        "no pipeline compiled"
    );
}

#[cfg(feature = "test-hooks")]
#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn the_frame_and_the_capture_show_the_active_page() {
    // SPEC-EDT-012 T-1 (FR-2), T-2 (FR-50) and TR-4 with a renderer: the first
    // page's artboard is empty, the second page holds a red rectangle.
    use crate::session::Capture;
    let (mut session, frames, _) = session();
    let first = session.active_page().unwrap();
    let second = chromavel_core::PageId::from_raw(0xb0);
    session
        .commit_user(
            vec![Op::InsertPage {
                page: chromavel_core::Page::new(second, "Second"),
                nodes: Vec::new(),
                index: 1,
            }],
            Label::new("test"),
            None,
        )
        .unwrap();
    session
        .dispatch(Command::InsertNode {
            node: rectangle(),
            parent: ParentRef::Page(second),
            index: None,
        })
        .unwrap();
    session.attach_renderer(renderer());
    let screen = |session: &mut Session| loop {
        // `None` while content is still being produced.
        let captured = session
            .debug_capture(Capture::Screen {
                size: [64.0, 64.0],
                device_pixel_ratio: 1.0,
                origin: [0.0, 0.0],
                zoom: 1.0,
            })
            .unwrap();
        if let Some(readback) = captured {
            break readback.wait().unwrap().rgba;
        }
    };
    let red = |rgba: &[u8]| {
        let at = (16 * 64 + 16) * 4;
        rgba[at..at + 4] == [255, 0, 0, 255]
    };
    assert!(!red(&screen(&mut session)));
    let thumbnail = session.render_thumbnail(64).unwrap().wait().unwrap().rgba;

    let before = frames.get();
    let turn = |session: &mut Session, page| {
        session.dispatch(Command::SetActivePage { page }).unwrap();
    };
    turn(&mut session, second);
    assert!(frames.get() > before, "another page asks for a frame");
    assert!(red(&screen(&mut session)));
    assert!(matches!(
        session.debug_capture(Capture::Export { scale: 1.0 }),
        Err(chromavel_render::RenderError::InvalidRequest(_))
    ));
    assert_eq!(
        session.render_thumbnail(64).unwrap().wait().unwrap().rgba,
        thumbnail,
        "still the first page's"
    );

    // Back and forth: the page's content is still cached.
    turn(&mut session, first);
    assert!(!red(&screen(&mut session)));
    turn(&mut session, second);
    assert_eq!(session.render_frame(), Some(Ok(FrameOutcome::Complete)));
    let productions = session.renderer_mut().unwrap().stats().productions;
    assert_eq!(productions, 0, "produced once");
}
