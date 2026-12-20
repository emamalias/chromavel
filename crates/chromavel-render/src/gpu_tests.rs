//! Renderer tests on a GPU adapter (SPEC-RND-001 T-8 – T-11, T-14, T-15). They need the software
//! adapter, so plain `cargo test` skips them; `just test-golden` runs them.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test helpers: a failure fails the test"
)]

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use chromavel_core::{
    ActorId, Affine, ApplyMode, ArtboardData, ChangeSet, Color, CommonPatch, Document, GroupData,
    KindPatch, Label, Node, NodeId, NodeKind, Op, Origin, OriginKind, PageId, Paint, ParentRef,
    Point, PropPatch, Rect, Revision, SequentialIds, SessionId, ShapeData, ShapeGeometry,
    ShapePatch, Size, Transaction, TransactionId,
};

use chromavel_text::Typesetter;

use crate::{
    AdapterPreference, Content, ContentKey, ContentProducer, FrameOutcome, NodeKindTag,
    ProduceContext, ProduceRequest, ProduceResult, RenderMode, RenderRequest, Renderer,
    RendererConfig, Viewport,
};

/// Builds documents op by op.
pub(crate) struct Builder {
    pub(crate) document: Document,
    ids: SequentialIds,
    pub(crate) page: PageId,
    pub(crate) text: Typesetter,
    pub(crate) adjustments: crate::adjust::AdjustmentRegistry,
}

impl Builder {
    pub(crate) fn new() -> Self {
        let mut ids = SequentialIds::default();
        let document = Document::new(&mut ids, "Test", "Page 1");
        let page = document.pages()[0];
        Self {
            document,
            ids,
            page,
            text: Typesetter::default(),
            adjustments: crate::adjust::AdjustmentRegistry::new(),
        }
    }

    /// Applies `op` in a transaction of its own and returns its changes.
    pub(crate) fn apply(&mut self, op: Op) -> ChangeSet {
        let tx = Transaction {
            id: TransactionId::generate(&mut self.ids),
            origin: Origin {
                actor: ActorId::from_raw(1),
                session: SessionId::from_raw(2),
                kind: OriginKind::User,
            },
            base_revision: self.document.revision(),
            ops: vec![op],
            label: Label::new("test.op"),
            undoable: true,
        };
        self.document
            .apply_transaction(&tx, ApplyMode::Strict, &mut self.ids)
            .unwrap()
            .changes
    }

    /// Changes `id` by `patch`.
    pub(crate) fn set(&mut self, id: NodeId, patch: PropPatch) -> ChangeSet {
        self.apply(Op::SetProps { id, patch })
    }

    pub(crate) fn insert(
        &mut self,
        parent: ParentRef,
        build: impl FnOnce(NodeId, ParentRef) -> Node,
    ) -> NodeId {
        let id = NodeId::generate(&mut self.ids);
        let node = build(id, parent);
        let index = self.document.children(parent).len();
        self.apply(Op::InsertSubtree {
            nodes: vec![node],
            root: id,
            parent,
            index,
        });
        id
    }

    /// A white, clipping artboard of `width` × `height` at the page origin.
    pub(crate) fn wide_artboard(&mut self, width: f64, height: f64) -> NodeId {
        let page = ParentRef::Page(self.page);
        self.insert(page, |id, parent| {
            Node::new(
                id,
                parent,
                "Artboard",
                NodeKind::Artboard(ArtboardData::new(Size::new(width, height))),
            )
        })
    }

    /// A white, clipping artboard at the page origin.
    pub(crate) fn artboard(&mut self, size: f64) -> NodeId {
        let page = ParentRef::Page(self.page);
        self.insert(page, |id, parent| {
            Node::new(
                id,
                parent,
                "Artboard",
                NodeKind::Artboard(ArtboardData::new(Size::new(size, size))),
            )
        })
    }

    pub(crate) fn group(&mut self, parent: NodeId, opacity: f32) -> NodeId {
        self.insert(ParentRef::Node(parent), |id, parent| {
            Node::new(id, parent, "Group", NodeKind::Group(GroupData::new())).with_opacity(opacity)
        })
    }

    pub(crate) fn rect(&mut self, parent: NodeId, rect: Rect, color: Color) -> NodeId {
        self.insert(ParentRef::Node(parent), |id, parent| {
            let shape = ShapeData::new(
                ShapeGeometry::Rectangle {
                    corner_radii: [0.0; 4],
                },
                rect.size(),
            )
            .with_fill(Some(Paint::Solid(color)));
            Node::new(id, parent, "Rectangle", NodeKind::Shape(shape))
                .with_transform(Affine::translate(rect.origin().to_vec2()))
        })
    }

    pub(crate) fn hidden_rect(&mut self, parent: NodeId, rect: Rect) -> NodeId {
        self.insert(ParentRef::Node(parent), |id, parent| {
            let shape = ShapeData::new(
                ShapeGeometry::Rectangle {
                    corner_radii: [0.0; 4],
                },
                rect.size(),
            );
            Node::new(id, parent, "Hidden", NodeKind::Shape(shape))
                .with_transform(Affine::translate(rect.origin().to_vec2()))
                .with_visible(false)
        })
    }
}

pub(crate) fn renderer() -> Renderer {
    let mut renderer = Renderer::headless(AdapterPreference::Software, RendererConfig::default())
        .expect("no software adapter; install Lavapipe");
    renderer.resize(64, 64, 1.0);
    renderer
}

pub(crate) fn render(renderer: &mut Renderer, builder: &Builder) -> crate::Image {
    renderer
        .render_to_image(&RenderRequest {
            document: &builder.document,
            page: builder.page,
            text: &builder.text,
            adjustments: &builder.adjustments,
            unadjusted: crate::NO_NODES,
            mode: RenderMode::Screen {
                viewport: Viewport::new(Point::ORIGIN, 1.0),
            },
        })
        .unwrap()
        .wait()
        .unwrap()
}

/// Number of layers that execute: the root and every isolated group.
fn layers(renderer: &Renderer) -> usize {
    renderer
        .frame
        .layers()
        .iter()
        .enumerate()
        .filter(|(index, layer)| *index == 0 || layer.size != [0, 0])
        .count()
}

/// A rectangle from its origin and size.
fn at(x: f64, y: f64, width: f64, height: f64) -> Rect {
    Rect::from_origin_size((x, y), (width, height))
}

const RED: Color = Color::new(1.0, 0.0, 0.0, 1.0);
const GREEN: Color = Color::new(0.0, 1.0, 0.0, 1.0);

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn isolation_needs_opacity_below_one_and_two_drawables() {
    // T-14.
    let mut renderer = renderer();

    // A single drawable descendant: its opacity is multiplied in.
    let mut single = Builder::new();
    let artboard = single.artboard(64.0);
    let group = single.group(artboard, 0.5);
    single.rect(group, at(0.0, 0.0, 32.0, 32.0), RED);
    render(&mut renderer, &single);
    assert_eq!(layers(&renderer), 1);

    // Opacity 1 with two children: drawn straight into the parent.
    let mut opaque = Builder::new();
    let artboard = opaque.artboard(64.0);
    let group = opaque.group(artboard, 1.0);
    opaque.rect(group, at(0.0, 0.0, 32.0, 32.0), RED);
    opaque.rect(group, at(16.0, 16.0, 32.0, 32.0), GREEN);
    render(&mut renderer, &opaque);
    assert_eq!(layers(&renderer), 1);

    // Opacity 0: nothing drawn, nothing isolated, nothing produced.
    let mut invisible = Builder::new();
    let artboard = invisible.artboard(64.0);
    let group = invisible.group(artboard, 0.0);
    invisible.rect(group, at(0.0, 0.0, 32.0, 32.0), RED);
    invisible.rect(group, at(16.0, 16.0, 32.0, 32.0), GREEN);
    let image = render(&mut renderer, &invisible);
    assert_eq!(layers(&renderer), 1);
    assert_eq!(renderer.stats().productions, 0);
    assert_eq!(&image.rgba[..4], [255, 255, 255, 255]);

    // Nested semi-transparent groups with two drawables each: nested isolation.
    let mut nested = Builder::new();
    let artboard = nested.artboard(64.0);
    let outer = nested.group(artboard, 0.5);
    nested.rect(outer, at(0.0, 0.0, 32.0, 32.0), RED);
    let inner = nested.group(outer, 0.5);
    nested.rect(inner, at(16.0, 16.0, 32.0, 32.0), GREEN);
    nested.rect(inner, at(24.0, 24.0, 32.0, 32.0), RED);
    render(&mut renderer, &nested);
    assert_eq!(layers(&renderer), 3);
    // Pooled targets are reused on the next frame.
    let targets = renderer.memory_stats().targets;
    render(&mut renderer, &nested);
    assert_eq!(renderer.memory_stats().targets, targets);
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn hidden_and_culled_nodes_are_not_produced() {
    // T-15.
    let mut renderer = renderer();
    let mut builder = Builder::new();
    let artboard = builder.artboard(64.0);
    builder.hidden_rect(artboard, at(0.0, 0.0, 32.0, 32.0));
    let hidden_group = builder.group(artboard, 1.0);
    builder.rect(hidden_group, at(0.0, 0.0, 8.0, 8.0), RED);
    builder.rect(artboard, at(10_000.0, 10_000.0, 32.0, 32.0), GREEN);
    // Hide the group after building it.
    let tx = Transaction {
        id: TransactionId::from_raw(99),
        origin: Origin {
            actor: ActorId::from_raw(1),
            session: SessionId::from_raw(2),
            kind: OriginKind::User,
        },
        base_revision: Revision(0),
        ops: vec![Op::SetProps {
            id: hidden_group,
            patch: chromavel_core::PropPatch {
                common: chromavel_core::CommonPatch {
                    visible: Some(false),
                    ..chromavel_core::CommonPatch::default()
                },
                ..chromavel_core::PropPatch::default()
            },
        }],
        label: Label::new("test.hide"),
        undoable: true,
    };
    builder
        .document
        .apply_transaction(&tx, ApplyMode::Strict, &mut SequentialIds::default())
        .unwrap();

    let image = render(&mut renderer, &builder);
    assert_eq!(renderer.stats().productions, 0, "hidden or culled");
    assert_eq!(&image.rgba[..4], [255, 255, 255, 255]);

    // Zero-size target: skipped, and resumed after a resize.
    renderer.resize(0, 0, 1.0);
    let request = RenderRequest {
        document: &builder.document,
        page: builder.page,
        text: &builder.text,
        adjustments: &builder.adjustments,
        unadjusted: crate::NO_NODES,
        mode: RenderMode::Screen {
            viewport: Viewport::new(Point::ORIGIN, 1.0),
        },
    };
    assert_eq!(renderer.render(&request).unwrap(), FrameOutcome::Skipped);
    assert_eq!(
        renderer
            .render_to_image(&request)
            .err()
            .map(|error| error.code()),
        Some("render.target_too_large")
    );
    renderer.resize(64, 64, 1.0);
    assert_eq!(render(&mut renderer, &builder).width, 64);
}

/// Shapes as 64 × 64 textures under a key that never changes, counting productions: what
/// is produced again was dropped by invalidation or eviction, not by a new key.
struct CountingProducer {
    productions: Arc<AtomicU32>,
}

/// Bytes of one [`CountingProducer`] texture.
const COUNTED_BYTES: u64 = 64 * 64 * 4;

impl ContentProducer for CountingProducer {
    fn kind(&self) -> NodeKindTag {
        NodeKindTag::Shape
    }

    fn cache_key(&self, _node: &Node, _request: &ProduceRequest<'_>) -> ContentKey {
        ContentKey(0)
    }

    fn produce(
        &self,
        ctx: &mut ProduceContext<'_>,
        node: &Node,
        _request: &ProduceRequest<'_>,
    ) -> ProduceResult {
        self.productions.fetch_add(1, Ordering::Relaxed);
        let NodeKind::Shape(shape) = node.kind() else {
            return ProduceResult::Empty;
        };
        let texture = ctx.upload(64, 64, &[255; 64 * 64 * 4]).unwrap();
        ProduceResult::Ready(Content {
            texture,
            local_rect: Rect::from_origin_size(Point::ORIGIN, shape.size()),
            uv: Rect::new(0.0, 0.0, 1.0, 1.0),
            scale: 1.0,
        })
    }
}

fn counting(renderer: &mut Renderer) -> Arc<AtomicU32> {
    let productions = Arc::new(AtomicU32::new(0));
    renderer.register_producer(Box::new(CountingProducer {
        productions: Arc::clone(&productions),
    }));
    productions
}

pub(crate) fn screen(builder: &Builder, origin: Point) -> RenderRequest<'_> {
    RenderRequest {
        document: &builder.document,
        page: builder.page,
        text: &builder.text,
        adjustments: &builder.adjustments,
        unadjusted: crate::NO_NODES,
        mode: RenderMode::Screen {
            viewport: Viewport::new(origin, 1.0),
        },
    }
}

fn common(patch: CommonPatch) -> PropPatch {
    PropPatch {
        common: patch,
        ..PropPatch::default()
    }
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn changes_drop_or_keep_content_by_the_table() {
    // T-8 on the renderer: what is produced again after each kind of change.
    let mut renderer = renderer();
    let productions = counting(&mut renderer);
    let mut builder = Builder::new();
    let artboard = builder.artboard(64.0);
    let rect = builder.rect(artboard, at(0.0, 0.0, 16.0, 16.0), RED);
    let produced = |renderer: &mut Renderer, builder: &Builder| {
        let before = productions.load(Ordering::Relaxed);
        renderer.render(&screen(builder, Point::ORIGIN)).unwrap();
        productions.load(Ordering::Relaxed) - before
    };
    assert_eq!(produced(&mut renderer, &builder), 1);

    // Transform, opacity, visibility: drawn again from the cache.
    for patch in [
        CommonPatch {
            transform: Some(Affine::translate((8.0, 8.0))),
            ..CommonPatch::default()
        },
        CommonPatch {
            opacity: Some(0.5),
            ..CommonPatch::default()
        },
    ] {
        let changes = builder.set(rect, common(patch));
        renderer.apply_changes(&changes);
        assert_eq!(produced(&mut renderer, &builder), 0);
    }

    // Paint and geometry: produced again.
    for shape in [
        ShapePatch {
            fill: Some(Some(Paint::Solid(GREEN))),
            ..ShapePatch::default()
        },
        ShapePatch {
            size: Some(Size::new(24.0, 24.0)),
            ..ShapePatch::default()
        },
    ] {
        let changes = builder.set(
            rect,
            PropPatch {
                kind: Some(KindPatch::Shape(shape)),
                ..PropPatch::default()
            },
        );
        renderer.apply_changes(&changes);
        assert_eq!(produced(&mut renderer, &builder), 1);
    }

    // Name: nothing to draw.
    let frame = renderer.stats().frame;
    let changes = builder.set(
        rect,
        common(CommonPatch {
            name: Some("Renamed".to_owned()),
            ..CommonPatch::default()
        }),
    );
    renderer.apply_changes(&changes);
    assert_eq!(
        renderer.render(&screen(&builder, Point::ORIGIN)).unwrap(),
        FrameOutcome::Skipped
    );
    assert_eq!(renderer.stats().frame, frame);

    // Removed: its content is dropped at once.
    assert_eq!(renderer.memory_stats().content_entries, 1);
    let changes = builder.apply(Op::RemoveNode { id: rect });
    renderer.apply_changes(&changes);
    assert_eq!(renderer.memory_stats().content_entries, 0);
    assert_eq!(renderer.memory_stats().content_bytes, 0);
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn idle_frames_issue_no_gpu_work() {
    // T-9.
    let mut renderer = renderer();
    let mut builder = Builder::new();
    let artboard = builder.artboard(64.0);
    let rect = builder.rect(artboard, at(0.0, 0.0, 16.0, 16.0), RED);
    let request = screen(&builder, Point::ORIGIN);
    assert_eq!(renderer.render(&request).unwrap(), FrameOutcome::Complete);
    assert!(renderer.stats().draw_calls > 0);
    let frame = renderer.stats().frame;
    for _ in 0..3 {
        assert_eq!(renderer.render(&request).unwrap(), FrameOutcome::Skipped);
        assert_eq!(renderer.stats().frame, frame, "no frame encoded");
        assert_eq!(renderer.stats().draw_calls, 0);
    }

    // A viewport change, a resize and a drawn change each draw one frame.
    let moved = screen(&builder, Point::new(4.0, 4.0));
    assert_eq!(renderer.render(&moved).unwrap(), FrameOutcome::Complete);
    assert_eq!(renderer.render(&moved).unwrap(), FrameOutcome::Skipped);
    renderer.resize(32, 32, 1.0);
    assert_eq!(renderer.render(&moved).unwrap(), FrameOutcome::Complete);
    assert_eq!(renderer.render(&moved).unwrap(), FrameOutcome::Skipped);
    let changes = builder.set(
        rect,
        common(CommonPatch {
            opacity: Some(0.5),
            ..CommonPatch::default()
        }),
    );
    renderer.apply_changes(&changes);
    let request = screen(&builder, Point::new(4.0, 4.0));
    assert_eq!(renderer.render(&request).unwrap(), FrameOutcome::Complete);
    assert_eq!(renderer.render(&request).unwrap(), FrameOutcome::Skipped);
    assert_eq!(renderer.stats().frame, frame + 3);
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn cache_stays_within_budget_with_5000_contents() {
    // T-11: 5,000 shapes of 16 KiB content each, seen about 32 at a time, under a budget
    // of 64 contents.
    const SHAPES: u32 = 5_000;
    const BUDGET: u64 = 64 * COUNTED_BYTES;
    let mut renderer = Renderer::headless(
        AdapterPreference::Software,
        RendererConfig {
            cache_budget_bytes: BUDGET,
            ..RendererConfig::default()
        },
    )
    .unwrap();
    renderer.resize(640, 16, 1.0);
    let productions = counting(&mut renderer);
    let mut builder = Builder::new();
    let width = f64::from(SHAPES) * 20.0;
    let artboard = builder.wide_artboard(width, 16.0);
    for index in 0..SHAPES {
        builder.rect(artboard, at(f64::from(index) * 20.0, 0.0, 10.0, 10.0), RED);
    }
    let mut evictions = 0;
    let mut x = 0.0;
    while x < width {
        let outcome = renderer
            .render(&screen(&builder, Point::new(x, 0.0)))
            .unwrap();
        assert_eq!(outcome, FrameOutcome::Complete);
        let stats = renderer.stats();
        let memory = renderer.memory_stats();
        assert!(!stats.over_budget, "at {x}");
        assert!(
            memory.content_bytes + memory.target_bytes <= BUDGET,
            "{memory:?} at {x}"
        );
        evictions += stats.evictions;
        x += 640.0;
    }
    assert!(productions.load(Ordering::Relaxed) >= SHAPES);
    assert!(evictions >= SHAPES - 64, "{evictions}");

    // One frame that needs more than the budget is drawn anyway, and says so.
    let mut small = Renderer::headless(
        AdapterPreference::Software,
        RendererConfig {
            cache_budget_bytes: 4 * COUNTED_BYTES,
            ..RendererConfig::default()
        },
    )
    .unwrap();
    small.resize(640, 16, 1.0);
    counting(&mut small);
    let outcome = small.render(&screen(&builder, Point::ORIGIN)).unwrap();
    assert_eq!(outcome, FrameOutcome::Complete);
    assert!(small.stats().over_budget);
    assert!(small.stats().draw_calls > 0);
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn recovers_from_device_loss() {
    // T-10: a lost device fails the frame; after recovery the same frame is complete
    // and correct.
    let mut renderer = renderer();
    let productions = counting(&mut renderer);
    let mut builder = Builder::new();
    let artboard = builder.artboard(64.0);
    builder.rect(artboard, at(0.0, 0.0, 16.0, 16.0), RED);
    let request = screen(&builder, Point::ORIGIN);
    assert_eq!(renderer.render(&request).unwrap(), FrameOutcome::Complete);
    assert_eq!(productions.load(Ordering::Relaxed), 1);

    renderer.destroy_device();
    // Reported until recovery, also when nothing changed.
    for _ in 0..2 {
        assert_eq!(
            renderer.render(&request).err().map(|error| error.code()),
            Some("gpu.device_lost")
        );
    }
    pollster::block_on(renderer.recover()).unwrap();
    assert_eq!(renderer.memory_stats().content_entries, 0);
    assert!(renderer.needs_frame());
    assert_eq!(renderer.render(&request).unwrap(), FrameOutcome::Complete);
    // The registered producer survived recovery, and drew again.
    assert_eq!(productions.load(Ordering::Relaxed), 2);
    // The default producer draws again too.
    let mut recovered = self::renderer();
    recovered.destroy_device();
    pollster::block_on(recovered.recover()).unwrap();
    let image = render(&mut recovered, &builder);
    assert_eq!(pixel(&image, 4, 4), [255, 0, 0, 255]);
    assert_eq!(pixel(&image, 40, 40), [255, 255, 255, 255]);
}

pub(crate) fn pixel(image: &crate::Image, x: u32, y: u32) -> [u8; 4] {
    let at = ((y * image.width + x) * 4) as usize;
    let mut rgba = [0; 4];
    rgba.copy_from_slice(&image.rgba[at..at + 4]);
    rgba
}

#[test]
#[ignore = "needs a hardware GPU; run in release with --ignored perf_"]
fn perf_1000_rectangles_composite_in_under_4_ms() {
    // T-12 (TR-2): mean time from `render` to the GPU's completion, over frames that each
    // draw 1,000 cached rectangles at 1920 × 1080. Measured on a hardware adapter; a
    // software adapter prints its time without the bound.
    const FRAMES: u32 = 100;
    let mut renderer =
        Renderer::headless(AdapterPreference::Any, RendererConfig::default()).unwrap();
    renderer.resize(1920, 1080, 1.0);
    let mut builder = Builder::new();
    let artboard = builder.wide_artboard(1900.0, 1060.0);
    for index in 0..1_000_u32 {
        let (column, row) = (f64::from(index % 40), f64::from(index / 40));
        let color = Color::new(
            f32::from(u8::try_from(index % 256).unwrap()) / 255.0,
            0.5,
            0.25,
            0.8,
        );
        builder.rect(artboard, at(column * 47.0, row * 42.0, 40.0, 36.0), color);
    }
    let frame = |renderer: &mut Renderer, x: f64| {
        // A new viewport each frame, so that nothing is skipped as idle.
        let outcome = renderer
            .render(&screen(&builder, Point::new(x, 0.0)))
            .unwrap();
        assert_eq!(outcome, FrameOutcome::Complete);
        renderer
            .gpu
            .device
            .poll(wgpu::PollType::wait_indefinitely())
            .unwrap();
    };
    for warm_up in 0..10 {
        frame(&mut renderer, f64::from(warm_up));
    }
    let start = std::time::Instant::now();
    for index in 0..FRAMES {
        frame(&mut renderer, f64::from(index % 2));
    }
    let mean_ms = start.elapsed().as_secs_f64() * 1000.0 / f64::from(FRAMES);
    let info = renderer.info();
    println!(
        "T-12: 1,000 rectangles in {mean_ms:.2} ms per frame on {} ({:?}), {} draw calls, {} productions",
        info.adapter,
        info.backend,
        renderer.stats().draw_calls,
        renderer.stats().productions
    );
    let software = ["llvmpipe", "lavapipe", "swiftshader"]
        .iter()
        .any(|name| info.adapter.to_lowercase().contains(name));
    if !software {
        assert!(mean_ms < 4.0, "{mean_ms:.2} ms");
    }
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn overlay_lands_on_device_pixels_and_is_never_exported() {
    // SPEC-EDT-003 T-9 (FR-20, TR-3, TR-4).
    use crate::{ExportArea, OverlayItem, OverlayList};
    const BLUE: Color = Color::new(0.0, 0.0, 1.0, 1.0);
    let half_green = Color::from_rgba8(0, 255, 0, 128);
    let mut builder = Builder::new();
    let artboard = builder.artboard(64.0);
    let overlay = OverlayList {
        items: vec![
            OverlayItem::Rect {
                rect: Rect::new(2.2, 2.6, 12.4, 10.5),
                fill: None,
                stroke: Some(BLUE),
            },
            OverlayItem::Line {
                from: Point::new(20.0, 30.7),
                to: Point::new(30.0, 30.7),
                color: RED,
            },
            OverlayItem::Line {
                from: Point::new(40.5, 4.0),
                to: Point::new(40.5, 12.0),
                color: RED,
            },
            OverlayItem::Rect {
                rect: Rect::new(4.0, 40.0, 8.0, 44.0),
                fill: Some(half_green),
                stroke: None,
            },
        ],
    };
    for (ratio, size) in [(1.0, 64), (2.0, 128)] {
        let mut renderer = renderer();
        renderer.resize(size, size, ratio);
        let productions = counting(&mut renderer);
        let request = screen(&builder, Point::ORIGIN);
        assert_eq!(renderer.render(&request).unwrap(), FrameOutcome::Complete);
        let produced = productions.load(Ordering::Relaxed);
        renderer.set_overlay(overlay.clone());
        assert!(renderer.needs_frame(), "a new overlay redraws");
        assert_eq!(renderer.render(&request).unwrap(), FrameOutcome::Complete);
        assert_eq!(
            productions.load(Ordering::Relaxed),
            produced,
            "without producing content"
        );
        // The same overlay again changes nothing.
        renderer.set_overlay(overlay.clone());
        assert_eq!(renderer.render(&request).unwrap(), FrameOutcome::Skipped);

        let image = render(&mut renderer, &builder);
        let px = |x: f64, y: f64| {
            #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            pixel(&image, (x * ratio) as u32, (y * ratio) as u32)
        };
        let white = [255, 255, 255, 255];
        let (blue, red) = ([0, 0, 255, 255], [255, 0, 0, 255]);
        // The rectangle's border: edges rounded to device pixels, 1 device pixel wide.
        let (x0, y0) = ((2.2 * ratio).round(), (2.6 * ratio).round());
        let (x1, y1) = ((12.4 * ratio).round(), (10.5 * ratio).round());
        let at = |x: f64, y: f64| {
            #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            pixel(&image, x as u32, y as u32)
        };
        assert_eq!(at(x0, y0), blue);
        assert_eq!(at(x1 - 1.0, y1 - 1.0), blue);
        assert_eq!(at(x0 - 1.0, y0), white);
        assert_eq!(at(x0, y0 - 1.0), white);
        assert_eq!(at(x1, y1 - 1.0), white);
        assert_eq!(at(x0 + 1.0, y0 + 1.0), white, "hollow");
        // The horizontal line covers row ⌊30.7 × ratio⌋ only.
        let row = (30.7 * ratio).floor();
        assert_eq!(at(25.0 * ratio, row), red);
        assert_eq!(at(25.0 * ratio, row - 1.0), white);
        assert_eq!(at(25.0 * ratio, row + 1.0), white);
        assert_eq!(at(20.0 * ratio - 1.0, row), white);
        // The vertical line covers column ⌊40.5 × ratio⌋ only.
        let column = (40.5 * ratio).floor();
        assert_eq!(at(column, 8.0 * ratio), red);
        assert_eq!(at(column - 1.0, 8.0 * ratio), white);
        assert_eq!(at(column + 1.0, 8.0 * ratio), white);
        // A translucent fill blends with the document by its alpha only.
        let blended = px(6.0, 42.0);
        assert_eq!(blended[1], 255);
        for channel in [blended[0], blended[2]] {
            assert!((126..=128).contains(&channel), "{blended:?}");
        }

        // Export mode draws none of it.
        let export = renderer
            .render_to_image(&RenderRequest {
                document: &builder.document,
                page: builder.page,
                text: &builder.text,
                adjustments: &builder.adjustments,
                unadjusted: crate::NO_NODES,
                mode: RenderMode::Export {
                    area: ExportArea::Artboard(artboard),
                    scale: 1.0,
                    background: None,
                    omit_artboard_background: false,
                    tile: None,
                },
            })
            .unwrap()
            .wait()
            .unwrap();
        assert_eq!(pixel(&export, 2, 3), white);
        assert_eq!(pixel(&export, 25, 30), white);
    }
}
