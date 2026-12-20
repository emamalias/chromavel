//! Image nodes and asset textures on a GPU adapter (SPEC-AST-001 steps 7 and 8, FR-10,
//! FR-11). They need the software adapter, so plain `cargo test` skips them;
//! `just test-golden` runs them.

#![expect(clippy::unwrap_used, reason = "test helpers: a failure fails the test")]

use chromavel_core::{
    Affine, AssetHash, AssetRef, ImageData, Node, NodeId, NodeKind, Op, ParentRef, Point, Size,
};

use crate::gpu_tests::{Builder, pixel, renderer, screen};
use crate::texture::{level_count, level_size};
use crate::{
    AdapterPreference, AssetImage, FrameOutcome, IMAGE_PLACEHOLDER, RenderError, RenderMode,
    RenderRequest, Renderer, RendererConfig, Viewport, premultiplied_rgba8,
};

/// A premultiplied RGBA8 mip chain of `level0` (`width` × `height`), 2 × 2 box filter.
pub(crate) fn chain(level0: Vec<u8>, width: u32, height: u32) -> (Vec<u8>, u32) {
    let levels = level_count([width, height]);
    let mut out = level0.clone();
    let mut previous = level0;
    for level in 1..levels {
        let [sw, sh] = level_size([width, height], level - 1);
        let [dw, dh] = level_size([width, height], level);
        let mut next = Vec::with_capacity((dw * dh * 4) as usize);
        for y in 0..dh {
            for x in 0..dw {
                for channel in 0..4 {
                    let mut sum = 0u32;
                    for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                        let sx = (x * 2 + dx).min(sw - 1);
                        let sy = (y * 2 + dy).min(sh - 1);
                        sum += u32::from(previous[((sy * sw + sx) * 4 + channel) as usize]);
                    }
                    next.push(u8::try_from((sum + 2) / 4).unwrap());
                }
            }
        }
        out.extend_from_slice(&next);
        previous = next;
    }
    (out, levels)
}

/// A one-texel black and white checkerboard of `side` × `side`.
fn checkerboard(side: u32) -> Vec<u8> {
    let mut pixels = Vec::with_capacity((side * side * 4) as usize);
    for y in 0..side {
        for x in 0..side {
            let value = if (x + y) % 2 == 0 { 0 } else { 255 };
            pixels.extend_from_slice(&[value, value, value, 255]);
        }
    }
    pixels
}

fn solid(side: u32, rgba: [u8; 4]) -> Vec<u8> {
    rgba.repeat((side * side) as usize)
}

fn upload(renderer: &mut Renderer, hash: AssetHash, side: u32, level0: Vec<u8>) {
    let (pixels, levels) = chain(level0, side, side);
    renderer
        .upload_image(
            hash,
            &AssetImage {
                width: side,
                height: side,
                levels,
                pixels: &pixels,
            },
        )
        .unwrap();
}

impl Builder {
    /// An image node of asset `hash` at `origin`, `size` units square, with its asset
    /// in the table.
    fn image(&mut self, parent: NodeId, hash: AssetHash, origin: Point, size: f64) -> NodeId {
        if self.document.asset(hash).is_none() {
            self.apply(Op::AddAsset {
                asset: AssetRef::new(hash, "image/png", 1),
            });
        }
        self.insert(ParentRef::Node(parent), |id, parent| {
            Node::new(
                id,
                parent,
                "Image",
                NodeKind::Image(ImageData::new(hash, Size::new(size, size))),
            )
            .with_transform(Affine::translate(origin.to_vec2()))
        })
    }
}

pub(crate) fn hash(byte: u8) -> AssetHash {
    AssetHash::from_bytes([byte; 32])
}

pub(crate) fn image_at(renderer: &mut Renderer, builder: &Builder, zoom: f64) -> crate::Image {
    renderer
        .render_to_image(&RenderRequest {
            document: &builder.document,
            page: builder.page,
            text: &builder.text,
            adjustments: &builder.adjustments,
            unadjusted: crate::NO_NODES,
            mode: RenderMode::Screen {
                viewport: Viewport::new(Point::ORIGIN, zoom),
            },
        })
        .unwrap()
        .wait()
        .unwrap()
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn image_nodes_show_a_placeholder_until_their_texture_arrives() {
    // FR-10: without a texture the node's bounds show the placeholder, the asset is
    // wanted, and the frame waits for the upload instead of refining.
    let mut renderer = renderer();
    let mut builder = Builder::new();
    let artboard = builder.artboard(64.0);
    builder.image(artboard, hash(1), Point::new(16.0, 16.0), 32.0);

    let outcome = renderer.render(&screen(&builder, Point::ORIGIN)).unwrap();
    assert_eq!(outcome, FrameOutcome::Complete);
    assert_eq!(renderer.take_wanted_assets(), vec![hash(1)]);
    assert!(!renderer.needs_frame());
    assert_eq!(
        renderer.render(&screen(&builder, Point::ORIGIN)).unwrap(),
        FrameOutcome::Skipped
    );
    let image = image_at(&mut renderer, &builder, 1.0);
    assert_eq!(
        pixel(&image, 32, 32),
        premultiplied_rgba8(IMAGE_PLACEHOLDER)
    );
    assert_eq!(pixel(&image, 8, 8), [255, 255, 255, 255]);

    upload(&mut renderer, hash(1), 4, solid(4, [0, 0, 255, 255]));
    assert!(renderer.needs_frame());
    assert!(renderer.has_asset(hash(1)));
    assert_eq!(
        renderer.render(&screen(&builder, Point::ORIGIN)).unwrap(),
        FrameOutcome::Complete
    );
    assert!(renderer.take_wanted_assets().is_empty());
    let image = image_at(&mut renderer, &builder, 1.0);
    assert_eq!(pixel(&image, 32, 32), [0, 0, 255, 255]);
    assert_eq!(pixel(&image, 17, 17), [0, 0, 255, 255]);
    assert_eq!(pixel(&image, 8, 8), [255, 255, 255, 255]);

    let memory = renderer.memory_stats();
    assert_eq!(memory.assets, 1);
    // 4 × 4, 2 × 2 and 1 × 1 texels of four bytes.
    assert_eq!(memory.asset_bytes, (16 + 4 + 1) * 4);
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn minified_images_sample_their_mip_chain() {
    // FR-11: a one-texel checkerboard drawn at a quarter of its size averages to gray
    // instead of aliasing to black or white.
    let mut renderer = renderer();
    let mut builder = Builder::new();
    let artboard = builder.artboard(256.0);
    builder.image(artboard, hash(2), Point::ORIGIN, 256.0);
    upload(&mut renderer, hash(2), 256, checkerboard(256));
    let image = image_at(&mut renderer, &builder, 0.25);
    for y in 4..60 {
        for x in 4..60 {
            let [r, g, b, a] = pixel(&image, x, y);
            assert!((120..=135).contains(&r), "{x}, {y}: {r}");
            assert_eq!((r, a), (g, 255));
            assert_eq!(g, b);
        }
    }
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn asset_textures_are_evicted_least_recently_used_above_their_budget() {
    // Section 5: two 64 × 64 assets under a budget of one; the asset out of view is
    // evicted, its content dropped, and it is wanted again when it is seen.
    let one = level_count([64, 64]);
    let bytes: u64 = (0..one)
        .map(|level| {
            let [w, h] = level_size([64, 64], level);
            u64::from(w * h * 4)
        })
        .sum();
    let mut renderer = Renderer::headless(
        AdapterPreference::Software,
        RendererConfig {
            asset_budget_bytes: bytes,
            ..RendererConfig::default()
        },
    )
    .unwrap();
    renderer.resize(64, 64, 1.0);
    let mut builder = Builder::new();
    let artboard = builder.wide_artboard(256.0, 64.0);
    builder.image(artboard, hash(3), Point::ORIGIN, 64.0);
    builder.image(artboard, hash(4), Point::new(128.0, 0.0), 64.0);
    upload(&mut renderer, hash(3), 64, solid(64, [255, 0, 0, 255]));
    renderer.render(&screen(&builder, Point::ORIGIN)).unwrap();
    assert!(renderer.take_wanted_assets().is_empty());

    upload(&mut renderer, hash(4), 64, solid(64, [0, 255, 0, 255]));
    renderer
        .render(&screen(&builder, Point::new(128.0, 0.0)))
        .unwrap();
    assert_eq!(renderer.stats().asset_evictions, 1);
    assert!(!renderer.has_asset(hash(3)));
    assert!(renderer.has_asset(hash(4)));
    assert_eq!(renderer.memory_stats().asset_bytes, bytes);

    let outcome = renderer.render(&screen(&builder, Point::ORIGIN)).unwrap();
    assert_eq!(outcome, FrameOutcome::Complete);
    assert_eq!(renderer.take_wanted_assets(), vec![hash(3)]);
    let image = image_at(&mut renderer, &builder, 1.0);
    assert_eq!(
        pixel(&image, 32, 32),
        premultiplied_rgba8(IMAGE_PLACEHOLDER)
    );
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn uploads_of_the_wrong_shape_are_refused() {
    let mut renderer = renderer();
    let refuse = |renderer: &mut Renderer, width, height, levels, length| {
        renderer.upload_image(
            hash(5),
            &AssetImage {
                width,
                height,
                levels,
                pixels: &vec![0; length],
            },
        )
    };
    assert!(matches!(
        refuse(&mut renderer, 0, 4, 1, 0),
        Err(RenderError::TargetTooLarge(_))
    ));
    let max = renderer.info().max_texture_dimension_2d;
    assert!(matches!(
        refuse(&mut renderer, max + 1, 1, 1, 0),
        Err(RenderError::TargetTooLarge(_))
    ));
    // 4 × 4 has three levels, 84 bytes.
    assert!(matches!(
        refuse(&mut renderer, 4, 4, 1, 64),
        Err(RenderError::InvalidRequest(_))
    ));
    assert!(matches!(
        refuse(&mut renderer, 4, 4, 3, 80),
        Err(RenderError::InvalidRequest(_))
    ));
    assert!(refuse(&mut renderer, 4, 4, 3, 84).is_ok());
    assert!(renderer.has_asset(hash(5)));
}
