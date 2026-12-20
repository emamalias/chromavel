//! Shapes on a GPU adapter after zooming (SPEC-VEC-001 T-8 – T-10, TR-2): settling, the
//! refinement budget and visible-region rasterization. They need the software adapter,
//! so plain `cargo test` skips them; `just test-golden` runs them.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test helpers: a failure fails the test"
)]

use chromavel_core::{
    Affine, Color, Node, NodeId, NodeKind, Paint, ParentRef, Point, ShapeData, ShapeGeometry, Size,
    Stroke,
};

use crate::gpu_tests::{Builder, pixel};
use crate::raster::{PathDraw, PixelBuffer, RasterRequest, TexelRect, rasterizer};
use crate::vector::paints;
use crate::{
    AdapterPreference, FrameOutcome, Image, RenderMode, RenderRequest, Renderer, RendererConfig,
    Viewport,
};

/// Side of the target in device pixels.
const SIDE: u32 = 256;
const RED: Color = Color::new(1.0, 0.0, 0.0, 1.0);
const BLUE: Color = Color::new(0.0, 0.2, 0.8, 1.0);

fn renderer_with(config: RendererConfig) -> Renderer {
    let mut renderer = Renderer::headless(AdapterPreference::Software, config)
        .expect("no software adapter; install Lavapipe");
    renderer.resize(SIDE, SIDE, 1.0);
    renderer
}

fn view(builder: &Builder, origin: Point, zoom: f64) -> RenderRequest<'_> {
    RenderRequest {
        document: &builder.document,
        page: builder.page,
        text: &builder.text,
        adjustments: &builder.adjustments,
        unadjusted: crate::NO_NODES,
        mode: RenderMode::Screen {
            viewport: Viewport::new(origin, zoom),
        },
    }
}

fn image(renderer: &mut Renderer, request: &RenderRequest<'_>) -> Image {
    renderer.render_to_image(request).unwrap().wait().unwrap()
}

/// Inserts `shape` into `parent` with its top-left at `origin`.
fn insert(builder: &mut Builder, parent: NodeId, origin: Point, shape: ShapeData) -> NodeId {
    builder.insert(ParentRef::Node(parent), |id, parent| {
        Node::new(id, parent, "Shape", NodeKind::Shape(shape))
            .with_transform(Affine::translate(origin.to_vec2()))
    })
}

/// A red ellipse of `size` with a blue stroke of `stroke` units.
fn ellipse(width: f64, height: f64, stroke: f64) -> ShapeData {
    ShapeData::new(ShapeGeometry::Ellipse, Size::new(width, height))
        .with_fill(Some(Paint::Solid(RED)))
        .with_stroke(Some(Stroke::new(Paint::Solid(BLUE), stroke)))
}

/// `shape` rasterized directly through `transform` into the target, over white.
fn direct(shape: &ShapeData, transform: Affine) -> Vec<u8> {
    let paints = paints(shape).unwrap();
    let outline = shape.outline();
    let draws = [PathDraw {
        path: &outline,
        fill: paints.fill,
        stroke: paints.stroke,
    }];
    let mut buffer = PixelBuffer::new();
    rasterizer().rasterize(
        &RasterRequest {
            draws: &draws,
            transform,
            clip: TexelRect::new(0, 0, SIDE, SIDE),
        },
        &mut buffer,
    );
    // Premultiplied over opaque white, as the compositor blends.
    buffer
        .data()
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|&[r, g, b, a]| {
            let white = 255 - a;
            [r + white, g + white, b + white, 255]
        })
        .collect()
}

/// Mean and largest per-channel difference.
fn difference(a: &[u8], b: &[u8]) -> (f64, u8) {
    assert_eq!(a.len(), b.len());
    let mut sum = 0u64;
    let mut max = 0u8;
    for (a, b) in a.iter().zip(b) {
        let d = a.abs_diff(*b);
        sum += u64::from(d);
        max = max.max(d);
    }
    #[expect(clippy::cast_precision_loss, reason = "a test metric")]
    let mean = sum as f64 / a.len() as f64;
    (mean, max)
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn settled_shapes_match_direct_rasterization() {
    // T-8 (FR-7): after settling at 10%, 100%, 800% and 6,400%, the screen equals a
    // direct rasterization at that scale; the stale frame before it, magnified from a
    // quarter of the zoom, does not.
    for zoom in [0.1, 1.0, 8.0, 64.0] {
        let mut builder = Builder::new();
        let artboard = builder.artboard(f64::from(SIDE) / zoom);
        let origin = Point::new(48.0 / zoom, 40.0 / zoom);
        let shape = ellipse(160.0 / zoom, 120.0 / zoom, 6.0 / zoom);
        insert(&mut builder, artboard, origin, shape.clone());
        let mut renderer = renderer_with(RendererConfig::default());

        image(&mut renderer, &view(&builder, Point::ORIGIN, zoom / 4.0));
        assert_eq!(renderer.stats().productions, 1);
        let stale = image(&mut renderer, &view(&builder, Point::ORIGIN, zoom));
        assert_eq!(renderer.stats().productions, 0, "moving at {zoom}");
        let settled = image(&mut renderer, &view(&builder, Point::ORIGIN, zoom));
        assert_eq!(renderer.stats().productions, 1, "settled at {zoom}");

        let expected = direct(
            &shape,
            Affine::scale(zoom) * Affine::translate(origin.to_vec2()),
        );
        let (mean, max) = difference(&settled.rgba, &expected);
        let (stale_mean, _) = difference(&stale.rgba, &expected);
        println!("T-8 at {zoom}: settled mean {mean:.3}, max {max}; stale mean {stale_mean:.3}");
        // 100%, 800% and 6,400% are scale buckets, so the content maps texel to pixel;
        // 10% is drawn from the bucket above it, filtered.
        let (mean_limit, max_limit) = if zoom < 1.0 { (0.5, 64) } else { (0.05, 2) };
        assert!(
            mean <= mean_limit && max <= max_limit,
            "at {zoom}: mean {mean}, max {max}"
        );
        assert!(stale_mean > 4.0 * mean, "at {zoom}: stale {stale_mean}");
    }
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn zooming_rasterizes_nothing_until_settled() {
    // T-9 (FR-8, TR-2): frames at changing scales draw the previous content and refine
    // nothing; the first frame at an unchanged scale rasterizes each visible shape once.
    let mut builder = Builder::new();
    let artboard = builder.artboard(f64::from(SIDE));
    for index in 0..20_u32 {
        let (column, row) = (f64::from(index % 5), f64::from(index / 5));
        let origin = Point::new(column * 10.0, row * 10.0);
        insert(&mut builder, artboard, origin, ellipse(8.0, 8.0, 1.0));
    }
    let mut renderer = renderer_with(RendererConfig::default());
    let at = |zoom| view(&builder, Point::ORIGIN, zoom);
    assert_eq!(renderer.render(&at(1.0)).unwrap(), FrameOutcome::Complete);
    assert_eq!(renderer.stats().productions, 20);

    // A zoom gesture: each frame at another scale bucket.
    for zoom in [1.5, 2.25, 3.5, 5.0] {
        assert_eq!(renderer.render(&at(zoom)).unwrap(), FrameOutcome::Refining);
        assert_eq!(renderer.stats().productions, 0, "at {zoom}");
        assert!(renderer.stats().draw_calls > 0);
    }
    // Settled.
    assert!(renderer.needs_frame());
    assert_eq!(renderer.render(&at(5.0)).unwrap(), FrameOutcome::Complete);
    assert_eq!(renderer.stats().productions, 20);
    assert_eq!(renderer.render(&at(5.0)).unwrap(), FrameOutcome::Skipped);
    // Nothing stale is left: the same as a renderer that only saw 500%.
    let settled = image(&mut renderer, &at(5.0));
    let mut fresh = renderer_with(RendererConfig::default());
    assert_eq!(settled.rgba, image(&mut fresh, &at(5.0)).rgba);

    // Content a node never had is produced at once, also while moving.
    insert(
        &mut builder,
        artboard,
        Point::new(0.0, 40.0),
        ellipse(8.0, 8.0, 1.0),
    );
    let at = |zoom| view(&builder, Point::ORIGIN, zoom);
    assert_eq!(renderer.render(&at(3.5)).unwrap(), FrameOutcome::Refining);
    assert_eq!(renderer.stats().productions, 1);
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn refinement_is_spread_over_frames_by_the_texel_budget() {
    // TR-2: a settled frame rasterizes until the budget is spent, then shows the rest
    // stale and asks for another frame.
    const BUDGET: u64 = 5_000;
    let mut builder = Builder::new();
    let artboard = builder.artboard(f64::from(SIDE));
    for index in 0..20_u32 {
        let (column, row) = (f64::from(index % 5), f64::from(index / 5));
        let origin = Point::new(column * 10.0, row * 10.0);
        insert(&mut builder, artboard, origin, ellipse(8.0, 8.0, 1.0));
    }
    let mut renderer = renderer_with(RendererConfig {
        refine_texel_budget: BUDGET,
        ..RendererConfig::default()
    });
    let at = |zoom| view(&builder, Point::ORIGIN, zoom);
    // Content a node never had ignores the budget.
    assert_eq!(renderer.render(&at(1.0)).unwrap(), FrameOutcome::Complete);
    assert_eq!(renderer.stats().productions, 20);
    assert_eq!(renderer.render(&at(5.0)).unwrap(), FrameOutcome::Refining);
    // At 500% (bucket 5.66) each shape is 9 × 5.66 + 2 texels a side, about 2,700
    // texels: two per frame.
    let mut produced = 0;
    let mut frames = 0;
    loop {
        let outcome = renderer.render(&at(5.0)).unwrap();
        let productions = renderer.stats().productions;
        assert!((1..=2).contains(&productions), "{productions}");
        produced += productions;
        frames += 1;
        if outcome == FrameOutcome::Complete {
            break;
        }
        assert_eq!(outcome, FrameOutcome::Refining);
        assert!(frames < 20);
    }
    assert_eq!(produced, 20);
    assert_eq!(frames, 10);
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn oversized_shapes_rasterize_only_the_visible_region() {
    // T-10 (TR-3): a 1,000-unit square at 1,600% is 16,000 texels a side; only the
    // visible 256 texels, snapped to the 256-texel grid with a cell of margin, are
    // rasterized, and pans within that cell reuse them.
    let mut builder = Builder::new();
    let artboard = builder.artboard(1000.0);
    let square = ShapeData::new(
        ShapeGeometry::Rectangle {
            corner_radii: [0.0; 4],
        },
        Size::new(1000.0, 1000.0),
    )
    .with_fill(Some(Paint::Solid(RED)));
    insert(&mut builder, artboard, Point::ORIGIN, square);
    let mut renderer = renderer_with(RendererConfig::default());
    let at = |x: f64, y: f64| view(&builder, Point::new(x, y), 16.0);

    let image = self::image(&mut renderer, &at(500.0, 500.0));
    assert_eq!(renderer.stats().productions, 1);
    let content = renderer.memory_stats().content_bytes;
    assert!(content <= 1024 * 1024 * 4, "{content} bytes");
    for (x, y) in [
        (0, 0),
        (SIDE - 1, 0),
        (0, SIDE - 1),
        (SIDE - 1, SIDE - 1),
        (128, 128),
    ] {
        assert_eq!(pixel(&image, x, y), [255, 0, 0, 255], "at {x}, {y}");
    }

    // 4 pixels: the same region.
    renderer.render(&at(500.25, 500.25)).unwrap();
    assert_eq!(renderer.stats().productions, 0);
    // 300 pixels: the next region, with the target covered.
    let image = self::image(&mut renderer, &at(518.75, 518.75));
    assert_eq!(renderer.stats().productions, 1);
    for (x, y) in [(0, 0), (SIDE - 1, SIDE - 1)] {
        assert_eq!(pixel(&image, x, y), [255, 0, 0, 255], "at {x}, {y}");
    }
}

#[test]
#[ignore = "needs Lavapipe; run in release with just test-golden"]
fn perf_500_shapes_rerasterize_within_250_ms() {
    // TR-2: the wall time from the first settled frame after a zoom to the frame that
    // completes, 500 visible shapes, frames waited for on the GPU. Asserted in release;
    // a debug build prints its time without the bound.
    let mut renderer = Renderer::headless(AdapterPreference::Software, RendererConfig::default())
        .expect("no software adapter; install Lavapipe");
    renderer.resize(1920, 1080, 1.0);
    let mut builder = Builder::new();
    let artboard = builder.wide_artboard(960.0, 540.0);
    for index in 0..500_u32 {
        let (column, row) = (f64::from(index % 25), f64::from(index / 25));
        let shape = ellipse(32.0, 20.0, 2.0);
        insert(
            &mut builder,
            artboard,
            Point::new(column * 38.0, row * 26.0),
            shape,
        );
    }
    let at = |zoom| view(&builder, Point::ORIGIN, zoom);
    let wait = |renderer: &Renderer| {
        renderer
            .gpu
            .device
            .poll(wgpu::PollType::wait_indefinitely())
            .unwrap();
    };
    assert_eq!(renderer.render(&at(1.0)).unwrap(), FrameOutcome::Complete);
    assert_eq!(renderer.render(&at(2.0)).unwrap(), FrameOutcome::Refining);
    wait(&renderer);

    let start = std::time::Instant::now();
    let mut frames = 0;
    let mut produced = 0;
    loop {
        let outcome = renderer.render(&at(2.0)).unwrap();
        wait(&renderer);
        frames += 1;
        produced += renderer.stats().productions;
        if outcome == FrameOutcome::Complete {
            break;
        }
        assert!(frames < 100);
    }
    let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
    println!("TR-2: 500 shapes re-rasterized in {elapsed_ms:.1} ms over {frames} frames");
    assert_eq!(produced, 500);
    if !cfg!(debug_assertions) {
        assert!(elapsed_ms < 250.0, "{elapsed_ms:.1} ms");
    }
}
