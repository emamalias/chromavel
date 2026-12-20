//! Adjustment chains on the software adapter (SPEC-IMG-001 T-3 – T-6, T-12, the GPU
//! part of T-18, T-19). Plain `cargo test` skips them; `just test-golden` runs them.

#![expect(clippy::unwrap_used, reason = "test helpers: a failure fails the test")]

use std::sync::Arc;
use std::time::Instant;

use chromavel_core::{
    AdjustmentId, AdjustmentInstance, AdjustmentParams, Affine, AssetHash, AssetRef, CommonPatch,
    ImageData, ImagePatch, KindPatch, Node, NodeId, NodeKind, Op, ParentRef, Point, PropPatch,
    Size,
};
use serde_json::json;

use super::testing::Invert;
use super::{AdjustmentDef, AdjustmentParam, AdjustmentUnit, ShaderFn, WorkingSpace};
use crate::gpu_tests::{Builder, pixel, renderer};
use crate::image_tests::{chain, hash, image_at};
use crate::texture::{level_count, level_size};
use crate::{AssetImage, Image, RenderMode, RenderRequest, Renderer, Viewport};

const SCALE_PARAMS: [AdjustmentParam; 1] = [AdjustmentParam {
    name: "amount",
    min: -1.0,
    max: 1.0,
    default: 0.0,
    step: 0.01,
    precision: 2,
    unit: AdjustmentUnit::None,
}];

/// `test.scale`, in linear light: `c' = c × (1 + amount)`. It does not commute with
/// `invert`, and alternates working spaces with it.
struct Scale;

impl AdjustmentDef for Scale {
    fn id(&self) -> &str {
        "test.scale"
    }
    fn params(&self) -> &[AdjustmentParam] {
        &SCALE_PARAMS
    }
    fn working_space(&self) -> WorkingSpace {
        WorkingSpace::Linear
    }
    fn shader(&self) -> ShaderFn {
        ShaderFn {
            name: "adj_test_scale",
            source: "fn adj_test_scale(c: vec3<f32>, p: vec4<f32>) -> vec3<f32> {\n    \
                     return c * (1.0 + p.x);\n}\n",
        }
    }
}

/// A definition whose source does not compile (T-18).
struct Broken;

impl AdjustmentDef for Broken {
    fn id(&self) -> &str {
        "test.broken"
    }
    fn params(&self) -> &[AdjustmentParam] {
        &SCALE_PARAMS
    }
    fn working_space(&self) -> WorkingSpace {
        WorkingSpace::Gamma
    }
    fn shader(&self) -> ShaderFn {
        ShaderFn {
            name: "adj_test_broken",
            source: "fn adj_test_broken(c: vec3<f32>, p: vec4<f32>) -> vec3<f32> {\n    \
                     return undefined_name;\n}\n",
        }
    }
}

fn builder() -> Builder {
    let mut builder = Builder::new();
    builder.adjustments.register(Arc::new(Invert)).unwrap();
    builder.adjustments.register(Arc::new(Scale)).unwrap();
    builder
}

fn instance(id: &str, amount: f64) -> AdjustmentInstance {
    let params: AdjustmentParams = [("amount".to_owned(), json!(amount))].into();
    AdjustmentInstance::new(AdjustmentId::new(id).unwrap()).with_params(params)
}

fn invert(amount: f64) -> AdjustmentInstance {
    instance(Invert::ID, amount)
}

fn scale(amount: f64) -> AdjustmentInstance {
    instance("test.scale", amount)
}

/// Uploads `level0` (`width` × `height`, premultiplied) with its box-filtered chain.
fn upload(renderer: &mut Renderer, asset: AssetHash, [width, height]: [u32; 2], level0: Vec<u8>) {
    let (pixels, levels) = chain(level0, width, height);
    renderer
        .upload_image(
            asset,
            &AssetImage {
                width,
                height,
                levels,
                pixels: &pixels,
            },
        )
        .unwrap();
}

/// An image node of `asset`, `size` units, at `origin` inside `artboard`.
fn image(
    builder: &mut Builder,
    artboard: NodeId,
    asset: AssetHash,
    origin: Point,
    size: Size,
) -> NodeId {
    if builder.document.asset(asset).is_none() {
        builder.apply(Op::AddAsset {
            asset: AssetRef::new(asset, "image/png", 1),
        });
    }
    builder.insert(ParentRef::Node(artboard), |id, parent| {
        Node::new(
            id,
            parent,
            "Image",
            NodeKind::Image(ImageData::new(asset, size)),
        )
        .with_transform(Affine::translate(origin.to_vec2()))
    })
}

/// Replaces the stack of `id` and tells the renderer.
fn set_stack(
    renderer: &mut Renderer,
    builder: &mut Builder,
    id: NodeId,
    stack: Vec<AdjustmentInstance>,
) {
    let changes = builder.set(
        id,
        PropPatch {
            kind: Some(KindPatch::Image(ImagePatch {
                adjustments: Some(stack),
                ..ImagePatch::default()
            })),
            ..PropPatch::default()
        },
    );
    renderer.apply_changes(&changes);
}

/// Opaque: red along x, green along y, blue constant.
fn gradient([width, height]: [u32; 2]) -> Vec<u8> {
    let mut out = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let r = u8::try_from(x * 255 / width.max(2).saturating_sub(1)).unwrap_or(255);
            let g = u8::try_from(y * 255 / height.max(2).saturating_sub(1)).unwrap_or(255);
            out.extend_from_slice(&[r, g, 64, 255]);
        }
    }
    out
}

fn close(a: [u8; 4], b: [u8; 4], tolerance: u8) -> bool {
    a.iter().zip(b).all(|(&x, y)| x.abs_diff(y) <= tolerance)
}

/// Every pixel of `image` in `[x0, y0, x1, y1)` against `expected`.
fn assert_region(
    image: &Image,
    [x0, y0, x1, y1]: [u32; 4],
    tolerance: u8,
    expected: impl Fn(u32, u32) -> [u8; 4],
) {
    for y in y0..y1 {
        for x in x0..x1 {
            let got = pixel(image, x, y);
            let want = expected(x, y);
            assert!(
                close(got, want, tolerance),
                "({x}, {y}): {got:?} != {want:?}"
            );
        }
    }
}

fn inverted([r, g, b, a]: [u8; 4]) -> [u8; 4] {
    [255 - r, 255 - g, 255 - b, a]
}

fn frame_at(renderer: &mut Renderer, builder: &Builder, origin: Point, zoom: f64) -> Image {
    renderer
        .render_to_image(&RenderRequest {
            document: &builder.document,
            page: builder.page,
            text: &builder.text,
            adjustments: &builder.adjustments,
            mode: RenderMode::Screen {
                viewport: Viewport::new(origin, zoom),
            },
        })
        .unwrap()
        .wait()
        .unwrap()
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn t4_identities_are_byte_identical_and_run_no_pass() {
    // T-4: default values, a disabled instance and an unknown ID draw exactly the image
    // without a stack, with no adjustment pass.
    let mut renderer = renderer();
    let mut builder = builder();
    let artboard = builder.artboard(64.0);
    let node = image(
        &mut builder,
        artboard,
        hash(1),
        Point::ORIGIN,
        Size::new(32.0, 32.0),
    );
    upload(&mut renderer, hash(1), [32, 32], gradient([32, 32]));
    let bare = image_at(&mut renderer, &builder, 1.0);
    for stack in [
        vec![invert(0.0)],
        vec![invert(1.0).with_enabled(false)],
        vec![instance("org.example.later", 1.0)],
        vec![
            invert(0.0),
            instance("org.example.later", 1.0),
            invert(0.7).with_enabled(false),
            scale(0.0),
        ],
    ] {
        set_stack(&mut renderer, &mut builder, node, stack.clone());
        let frame = image_at(&mut renderer, &builder, 1.0);
        assert!(frame.rgba == bare.rgba, "{stack:?}");
        assert_eq!(renderer.stats().adjustment_passes, 0, "{stack:?}");
    }
    assert_eq!(renderer.stats().adjustment_pipelines, 0);
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn t3_invert_matches_the_cpu() {
    // T-3 (M4.1 part): `invert` on opaque, translucent and transparent texels against
    // values computed on the CPU, over the white artboard, within one code value.
    let texels: [[u8; 4]; 4] = [
        [200, 40, 10, 255],
        [60, 30, 0, 128],
        [0, 0, 0, 0],
        [255, 255, 255, 255],
    ];
    let level0: Vec<u8> = texels.repeat(4).concat();
    for amount in [0.25, 0.5, 1.0] {
        let mut renderer = renderer();
        let mut builder = builder();
        let artboard = builder.artboard(64.0);
        let node = image(
            &mut builder,
            artboard,
            hash(2),
            Point::ORIGIN,
            Size::new(4.0, 4.0),
        );
        upload(&mut renderer, hash(2), [4, 4], level0.clone());
        set_stack(&mut renderer, &mut builder, node, vec![invert(amount)]);
        let frame = image_at(&mut renderer, &builder, 1.0);
        assert_eq!(renderer.stats().adjustment_passes, 1);
        for (x, texel) in (0u32..).zip(texels) {
            let alpha = f64::from(texel[3]) / 255.0;
            let mut want = [255u8; 4];
            for (channel, value) in want.iter_mut().take(3).enumerate() {
                let straight = if alpha > 0.0 {
                    f64::from(texel[channel]) / 255.0 / alpha
                } else {
                    0.0
                };
                let adjusted = (straight + (1.0 - 2.0 * straight) * amount).clamp(0.0, 1.0);
                let over = adjusted * alpha + (1.0 - alpha);
                #[expect(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "0 – 255"
                )]
                let code = (over * 255.0).round() as u8;
                *value = code;
            }
            let got = pixel(&frame, x, 1);
            assert!(
                close(got, want, 1),
                "amount {amount}, texel {x}: {got:?} != {want:?}"
            );
        }
    }
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn t5_six_instances_are_one_pass() {
    // T-5: six active instances in alternating spaces are one pass; a parameter change
    // compiles nothing; another node with the same IDs shares the pipeline; order
    // matters.
    let mut renderer = renderer();
    let mut builder = builder();
    let artboard = builder.artboard(64.0);
    let node = image(
        &mut builder,
        artboard,
        hash(3),
        Point::ORIGIN,
        Size::new(16.0, 16.0),
    );
    upload(&mut renderer, hash(3), [16, 16], gradient([16, 16]));
    let six = |amount: f64| {
        vec![
            invert(amount),
            scale(-0.2),
            invert(amount),
            scale(0.3),
            invert(0.2),
            scale(0.1),
        ]
    };
    set_stack(&mut renderer, &mut builder, node, six(1.0));
    let first = image_at(&mut renderer, &builder, 1.0);
    let stats = renderer.stats();
    assert_eq!(
        (stats.adjustment_passes, stats.adjustment_pipelines),
        (1, 1)
    );

    set_stack(&mut renderer, &mut builder, node, six(0.8));
    let second = image_at(&mut renderer, &builder, 1.0);
    let stats = renderer.stats();
    assert_eq!(
        (
            stats.adjustment_passes,
            stats.adjustment_pipelines,
            stats.productions
        ),
        (1, 1, 1)
    );
    assert!(first.rgba != second.rgba);

    let other = image(
        &mut builder,
        artboard,
        hash(3),
        Point::new(32.0, 32.0),
        Size::new(16.0, 16.0),
    );
    set_stack(&mut renderer, &mut builder, other, six(0.3));
    image_at(&mut renderer, &builder, 1.0);
    let stats = renderer.stats();
    assert_eq!(
        (stats.adjustment_passes, stats.adjustment_pipelines),
        (1, 1)
    );

    set_stack(
        &mut renderer,
        &mut builder,
        node,
        vec![invert(1.0), scale(0.5)],
    );
    let forward = image_at(&mut renderer, &builder, 1.0);
    set_stack(
        &mut renderer,
        &mut builder,
        node,
        vec![scale(0.5), invert(1.0)],
    );
    let backward = image_at(&mut renderer, &builder, 1.0);
    assert!(forward.rgba != backward.rgba);
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn t6_levels_match_the_unadjusted_frame_inverted() {
    // T-6: at 100%, 50% and 25% the adjusted image (levels 0, 1 and 2) equals the
    // unadjusted frame at that zoom inverted on the CPU, within one code value.
    let mut renderer = renderer();
    let mut builder = builder();
    let artboard = builder.artboard(64.0);
    let node = image(
        &mut builder,
        artboard,
        hash(4),
        Point::ORIGIN,
        Size::new(64.0, 64.0),
    );
    upload(&mut renderer, hash(4), [64, 64], gradient([64, 64]));
    for (zoom, side) in [(1.0, 64), (0.5, 32), (0.25, 16)] {
        set_stack(&mut renderer, &mut builder, node, Vec::new());
        let bare = image_at(&mut renderer, &builder, zoom);
        set_stack(&mut renderer, &mut builder, node, vec![invert(1.0)]);
        let adjusted = image_at(&mut renderer, &builder, zoom);
        assert_eq!(renderer.stats().adjustment_passes, 1);
        assert_region(&adjusted, [0, 0, side, side], 1, |x, y| {
            inverted(pixel(&bare, x, y))
        });
    }
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn t19_results_are_cached_invalidated_and_recovered() {
    // T-19: a parameter change produces that node's result only, a change elsewhere
    // none; two nodes of one asset keep one asset texture and two results; dropped
    // results and a recovered device draw the same frame.
    let mut renderer = renderer();
    let mut builder = builder();
    let artboard = builder.artboard(64.0);
    let a = image(
        &mut builder,
        artboard,
        hash(5),
        Point::ORIGIN,
        Size::new(16.0, 16.0),
    );
    let b = image(
        &mut builder,
        artboard,
        hash(5),
        Point::new(32.0, 0.0),
        Size::new(16.0, 16.0),
    );
    upload(&mut renderer, hash(5), [16, 16], gradient([16, 16]));
    set_stack(&mut renderer, &mut builder, a, vec![invert(1.0)]);
    set_stack(&mut renderer, &mut builder, b, vec![invert(0.5)]);
    let first = image_at(&mut renderer, &builder, 1.0);
    assert_eq!(renderer.stats().adjustment_passes, 2);
    assert_eq!(renderer.memory_stats().assets, 1);

    set_stack(&mut renderer, &mut builder, a, vec![invert(0.9)]);
    image_at(&mut renderer, &builder, 1.0);
    assert_eq!(renderer.stats().adjustment_passes, 1);

    let changes = builder.set(
        artboard,
        PropPatch {
            common: CommonPatch {
                name: Some("Renamed".into()),
                ..CommonPatch::default()
            },
            ..PropPatch::default()
        },
    );
    renderer.apply_changes(&changes);
    image_at(&mut renderer, &builder, 1.0);
    assert_eq!(renderer.stats().adjustment_passes, 0);

    set_stack(&mut renderer, &mut builder, a, vec![invert(1.0)]);
    renderer.invalidate();
    assert!(image_at(&mut renderer, &builder, 1.0).rgba == first.rgba);
    assert_eq!(renderer.stats().adjustment_passes, 2);

    renderer.destroy_device();
    pollster::block_on(renderer.recover()).unwrap();
    upload(&mut renderer, hash(5), [16, 16], gradient([16, 16]));
    assert!(image_at(&mut renderer, &builder, 1.0).rgba == first.rgba);
    let stats = renderer.stats();
    assert_eq!(
        (stats.adjustment_passes, stats.adjustment_pipelines),
        (2, 1)
    );
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn t19_oversized_levels_are_produced_by_visible_region() {
    // FR-19: a level wider than 4,096 texels is produced by visible region on the
    // 256-texel grid, in the right place; a pan within the grid cell reuses it.
    const WIDE: u32 = 4352;
    let mut renderer = renderer();
    let mut builder = builder();
    let artboard = builder.wide_artboard(f64::from(WIDE), 64.0);
    let node = image(
        &mut builder,
        artboard,
        hash(6),
        Point::ORIGIN,
        Size::new(f64::from(WIDE), 64.0),
    );
    let mut level0 = Vec::with_capacity((WIDE * 64 * 4) as usize);
    for y in 0..64u32 {
        for x in 0..WIDE {
            level0.extend_from_slice(&[
                u8::try_from(x % 251).unwrap(),
                u8::try_from(y * 3).unwrap(),
                u8::try_from(x / 17 % 256).unwrap(),
                255,
            ]);
        }
    }
    upload(&mut renderer, hash(6), [WIDE, 64], level0);
    let origin = Point::new(3000.0, 0.0);
    let bare = frame_at(&mut renderer, &builder, origin, 1.0);
    set_stack(&mut renderer, &mut builder, node, vec![invert(1.0)]);
    let adjusted = frame_at(&mut renderer, &builder, origin, 1.0);
    assert_eq!(renderer.stats().adjustment_passes, 1);
    assert_region(&adjusted, [0, 0, 64, 64], 1, |x, y| {
        inverted(pixel(&bare, x, y))
    });
    // Columns 2,560 to 3,328: three cells of the grid around the visible 64.
    let content = renderer.memory_stats().content_bytes;
    assert!(content <= 2 * 4 * 768 * 64, "{content} bytes of content");
    frame_at(&mut renderer, &builder, Point::new(3005.0, 0.0), 1.0);
    assert_eq!(renderer.stats().adjustment_passes, 0);
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn t18_a_failing_chain_draws_unadjusted() {
    // T-18 (GPU part): a chain that fails to compile draws the image unadjusted and is
    // counted once, however many frames and values follow.
    let mut renderer = renderer();
    let mut builder = Builder::new();
    builder.adjustments.register_unchecked(Arc::new(Broken));
    let artboard = builder.artboard(64.0);
    let node = image(
        &mut builder,
        artboard,
        hash(7),
        Point::ORIGIN,
        Size::new(16.0, 16.0),
    );
    upload(&mut renderer, hash(7), [16, 16], gradient([16, 16]));
    let bare = image_at(&mut renderer, &builder, 1.0);
    for amount in [0.5, 0.6, 0.7] {
        set_stack(
            &mut renderer,
            &mut builder,
            node,
            vec![instance("test.broken", amount)],
        );
        assert!(image_at(&mut renderer, &builder, 1.0).rgba == bare.rgba);
        let stats = renderer.stats();
        assert_eq!((stats.adjustment_failures, stats.adjustment_passes), (1, 0));
    }
    assert_eq!(renderer.take_adjustment_failures(), 1);
    assert_eq!(renderer.take_adjustment_failures(), 0);
}

#[test]
#[ignore = "needs Lavapipe; run in release with just test-golden"]
fn perf_t12_parameter_to_frame_on_24_mp() {
    // T-12 (M4.1 part): from a parameter change to its frame on a 6,000 × 4,000 image
    // fitted into a 1,280 × 800 canvas with six active instances: p95 ≤ 33 ms. Asserted
    // in release; a debug build prints its time without the bound.
    const SIZE: [u32; 2] = [6000, 4000];
    let mut renderer = renderer();
    renderer.resize(1280, 800, 1.0);
    let mut builder = builder();
    let size = Size::new(f64::from(SIZE[0]), f64::from(SIZE[1]));
    let artboard = builder.wide_artboard(size.width, size.height);
    let node = image(&mut builder, artboard, hash(8), Point::ORIGIN, size);
    // Flat levels: the pass costs the same whatever the content.
    let levels = level_count(SIZE);
    let mut pixels = Vec::new();
    for level in 0..levels {
        let [w, h] = level_size(SIZE, level);
        pixels.extend([90u8, 140, 200, 255].repeat((w * h) as usize));
    }
    renderer
        .upload_image(
            hash(8),
            &AssetImage {
                width: SIZE[0],
                height: SIZE[1],
                levels,
                pixels: &pixels,
            },
        )
        .unwrap();
    let zoom = 1280.0 / size.width;
    let mut times = Vec::new();
    for step in 0..41u32 {
        let start = Instant::now();
        let amount = f64::from(step % 20 + 1) / 21.0;
        set_stack(
            &mut renderer,
            &mut builder,
            node,
            vec![
                invert(amount),
                scale(-0.2),
                invert(0.3),
                scale(0.1),
                invert(0.2),
                scale(0.05),
            ],
        );
        frame_at(&mut renderer, &builder, Point::ORIGIN, zoom);
        assert_eq!(renderer.stats().adjustment_passes, 1);
        if step > 0 {
            times.push(start.elapsed().as_secs_f64() * 1000.0);
        }
    }
    times.sort_by(f64::total_cmp);
    let p95 = times[times.len() * 95 / 100];
    let median = times[times.len() / 2];
    println!("SPEC-IMG-001 T-12: parameter to frame p95 {p95:.1} ms, median {median:.1} ms");
    if !cfg!(debug_assertions) {
        assert!(p95 <= 33.0, "p95 {p95:.1} ms");
    }
}
