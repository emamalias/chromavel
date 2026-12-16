//! Renderer tests on a GPU adapter (SPEC-RND-001 T-14, T-15). They need the software
//! adapter, so plain `cargo test` skips them; `just test-golden` runs them.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test helpers: a failure fails the test"
)]

use chromavel_core::{
    ActorId, Affine, ApplyMode, ArtboardData, Color, Document, GroupData, Label, Node, NodeId,
    NodeKind, Op, Origin, OriginKind, PageId, Paint, ParentRef, Point, Rect, Revision,
    SequentialIds, SessionId, ShapeData, ShapeGeometry, Size, Transaction, TransactionId,
};

use crate::{
    AdapterPreference, FrameOutcome, RenderMode, RenderRequest, Renderer, RendererConfig, Viewport,
};

/// Builds documents op by op.
pub(crate) struct Builder {
    pub(crate) document: Document,
    ids: SequentialIds,
    pub(crate) page: PageId,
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
        }
    }

    fn insert(
        &mut self,
        parent: ParentRef,
        build: impl FnOnce(NodeId, ParentRef) -> Node,
    ) -> NodeId {
        let id = NodeId::generate(&mut self.ids);
        let node = build(id, parent);
        let index = self.document.children(parent).len();
        let tx = Transaction {
            id: TransactionId::generate(&mut self.ids),
            origin: Origin {
                actor: ActorId::from_raw(1),
                session: SessionId::from_raw(2),
                kind: OriginKind::User,
            },
            base_revision: Revision(0),
            ops: vec![Op::InsertSubtree {
                nodes: vec![node],
                root: id,
                parent,
                index,
            }],
            label: Label::new("test.insert"),
            undoable: true,
        };
        self.document
            .apply_transaction(&tx, ApplyMode::Strict, &mut self.ids)
            .unwrap();
        id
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
    let productions = renderer.stats().productions;
    let image = render(&mut renderer, &invisible);
    assert_eq!(layers(&renderer), 1);
    assert_eq!(renderer.stats().productions, productions);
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
