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
    ProduceContext, ProduceResult, Renderer, RendererConfig, ScaleBucket, Viewport,
};

use super::*;
use crate::protocol::NewNode;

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

    fn cache_key(&self, _node: &Node, _scale_bucket: ScaleBucket) -> ContentKey {
        ContentKey(0)
    }

    fn produce(
        &self,
        ctx: &mut ProduceContext<'_>,
        _node: &Node,
        _scale_bucket: ScaleBucket,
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
