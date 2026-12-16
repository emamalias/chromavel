//! Behavior every [`Rasterizer`] shares; each case runs on every adapter built.

use chromavel_core::{Affine, BezPath, Color, LineCap, LineJoin, Rect};
use kurbo::Shape;

use super::{
    FillRule, FillStyle, PathDraw, PixelBuffer, RasterRequest, Rasterizer, StrokeStyle, TexelRect,
    rasterizer,
};

fn rasterizers() -> Vec<(&'static str, Box<dyn Rasterizer>)> {
    #[allow(unused_mut, reason = "the spike feature adds the other candidate")]
    let mut all: Vec<(&'static str, Box<dyn Rasterizer>)> = vec![("default", rasterizer())];
    #[cfg(feature = "raster-spike")]
    all.push(("tiny-skia", Box::new(super::TinySkiaRasterizer)));
    all
}

fn fill(color: Color) -> Option<FillStyle> {
    Some(FillStyle {
        color,
        rule: FillRule::NonZero,
    })
}

fn stroke(color: Color, width: f64) -> Option<StrokeStyle> {
    Some(StrokeStyle {
        color,
        width,
        cap: LineCap::Butt,
        join: LineJoin::Miter,
        miter_limit: 4.0,
    })
}

fn pixel(buffer: &PixelBuffer, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * buffer.width() + x) * 4) as usize;
    buffer.data()[i..i + 4].try_into().unwrap()
}

fn run(
    rasterizer: &mut dyn Rasterizer,
    draws: &[PathDraw<'_>],
    transform: Affine,
    clip: TexelRect,
) -> PixelBuffer {
    let mut out = PixelBuffer::new();
    rasterizer.rasterize(
        &RasterRequest {
            draws,
            transform,
            clip,
        },
        &mut out,
    );
    out
}

#[test]
fn pixel_aligned_fill_covers_exactly_its_pixels() {
    let path = Rect::new(2.0, 2.0, 6.0, 6.0).to_path(0.1);
    for (name, mut rasterizer) in rasterizers() {
        let draws = [PathDraw {
            path: &path,
            fill: fill(Color::new(1.0, 0.0, 0.0, 1.0)),
            stroke: None,
        }];
        let out = run(
            rasterizer.as_mut(),
            &draws,
            Affine::IDENTITY,
            TexelRect::new(0, 0, 8, 8),
        );
        assert_eq!((out.width(), out.height()), (8, 8), "{name}");
        assert_eq!(pixel(&out, 3, 3), [255, 0, 0, 255], "{name}");
        assert_eq!(pixel(&out, 1, 3), [0, 0, 0, 0], "{name}");
        assert_eq!(pixel(&out, 6, 6), [0, 0, 0, 0], "{name}");
    }
}

#[test]
fn output_is_premultiplied() {
    let path = Rect::new(0.0, 0.0, 4.0, 4.0).to_path(0.1);
    for (name, mut rasterizer) in rasterizers() {
        let draws = [PathDraw {
            path: &path,
            fill: fill(Color::new(1.0, 1.0, 1.0, 0.5)),
            stroke: None,
        }];
        let out = run(
            rasterizer.as_mut(),
            &draws,
            Affine::IDENTITY,
            TexelRect::new(0, 0, 4, 4),
        );
        let [r, g, b, a] = pixel(&out, 1, 1);
        assert!(a.abs_diff(128) <= 1, "{name}: alpha {a}");
        assert!(r == a && g == a && b == a, "{name}: {r} {g} {b} {a}");
    }
}

#[test]
fn edges_are_anti_aliased() {
    // A half-texel offset leaves half coverage on the edge column (FR-6).
    let path = Rect::new(2.5, 0.0, 6.0, 4.0).to_path(0.1);
    for (name, mut rasterizer) in rasterizers() {
        let draws = [PathDraw {
            path: &path,
            fill: fill(Color::BLACK),
            stroke: None,
        }];
        let out = run(
            rasterizer.as_mut(),
            &draws,
            Affine::IDENTITY,
            TexelRect::new(0, 0, 8, 4),
        );
        let alpha = pixel(&out, 2, 1)[3];
        assert!(alpha.abs_diff(128) <= 8, "{name}: edge alpha {alpha}");
    }
}

#[test]
fn clip_selects_the_texels_produced() {
    let path = Rect::new(0.0, 0.0, 10.0, 10.0).to_path(0.1);
    for (name, mut rasterizer) in rasterizers() {
        let draws = [PathDraw {
            path: &path,
            fill: fill(Color::BLACK),
            stroke: None,
        }];
        // Scale 100: the square spans texels 0 – 1,000; produce 990 – 1,010.
        let out = run(
            rasterizer.as_mut(),
            &draws,
            Affine::scale(100.0),
            TexelRect::new(990, 990, 20, 20),
        );
        assert_eq!(pixel(&out, 5, 5)[3], 255, "{name}");
        assert_eq!(pixel(&out, 15, 15)[3], 0, "{name}");
        assert_eq!(pixel(&out, 15, 5)[3], 0, "{name}");
    }
}

#[test]
fn far_off_clips_keep_their_precision() {
    // Texel 1,000,500 at a scale of 1,000: an f32 transform would misplace the edge.
    let path = Rect::new(0.0, 0.0, 1000.5, 10.0).to_path(0.1);
    for (name, mut rasterizer) in rasterizers() {
        let draws = [PathDraw {
            path: &path,
            fill: fill(Color::BLACK),
            stroke: None,
        }];
        let out = run(
            rasterizer.as_mut(),
            &draws,
            Affine::scale(1000.0),
            TexelRect::new(1_000_400, 0, 200, 4),
        );
        assert_eq!(pixel(&out, 99, 1)[3], 255, "{name}");
        assert_eq!(pixel(&out, 100, 1)[3], 0, "{name}");
    }
}

#[test]
fn stroke_is_centered_and_drawn_over_the_fill() {
    let path = Rect::new(4.0, 4.0, 12.0, 12.0).to_path(0.1);
    for (name, mut rasterizer) in rasterizers() {
        let draws = [PathDraw {
            path: &path,
            fill: fill(Color::new(1.0, 0.0, 0.0, 1.0)),
            stroke: stroke(Color::new(0.0, 0.0, 1.0, 1.0), 2.0),
        }];
        let out = run(
            rasterizer.as_mut(),
            &draws,
            Affine::IDENTITY,
            TexelRect::new(0, 0, 16, 16),
        );
        // The stroke covers 3 – 5 across the left edge at x = 4.
        assert_eq!(pixel(&out, 3, 8), [0, 0, 255, 255], "{name}");
        assert_eq!(pixel(&out, 4, 8), [0, 0, 255, 255], "{name}");
        assert_eq!(pixel(&out, 2, 8), [0, 0, 0, 0], "{name}");
        assert_eq!(pixel(&out, 8, 8), [255, 0, 0, 255], "{name}");
    }
}

#[test]
fn strokes_follow_non_uniform_transforms() {
    // Scaled 4 × 1, a vertical line's stroke is four times as wide as a horizontal
    // one's is tall (edge case "non-uniform scale").
    let mut path = BezPath::new();
    path.move_to((2.0, 1.0));
    path.line_to((2.0, 7.0));
    path.move_to((0.0, 4.0));
    path.line_to((8.0, 4.0));
    for (name, mut rasterizer) in rasterizers() {
        let draws = [PathDraw {
            path: &path,
            fill: None,
            stroke: stroke(Color::BLACK, 1.0),
        }];
        let out = run(
            rasterizer.as_mut(),
            &draws,
            Affine::scale_non_uniform(4.0, 1.0),
            TexelRect::new(0, 0, 32, 8),
        );
        // Vertical line at x = 8, width 4: texels 6 – 9.
        assert_eq!(pixel(&out, 6, 2)[3], 255, "{name}");
        assert_eq!(pixel(&out, 9, 2)[3], 255, "{name}");
        assert_eq!(pixel(&out, 5, 2)[3], 0, "{name}");
        // Horizontal line at y = 4, height 1: covers half of rows 3 and 4.
        let row = pixel(&out, 20, 3)[3];
        assert!(row.abs_diff(128) <= 8, "{name}: {row}");
    }
}

#[test]
fn empty_clip_and_empty_path_draw_nothing() {
    let path = BezPath::new();
    for (name, mut rasterizer) in rasterizers() {
        let draws = [PathDraw {
            path: &path,
            fill: fill(Color::BLACK),
            stroke: stroke(Color::BLACK, 2.0),
        }];
        let out = run(
            rasterizer.as_mut(),
            &draws,
            Affine::IDENTITY,
            TexelRect::new(0, 0, 0, 5),
        );
        assert!(out.data().is_empty(), "{name}");
        let out = run(
            rasterizer.as_mut(),
            &draws,
            Affine::IDENTITY,
            TexelRect::new(0, 0, 4, 4),
        );
        assert!(out.data().iter().all(|&v| v == 0), "{name}");
    }
}

#[test]
fn circle_coverage_matches_the_exact_area() {
    // Quality (OQ-02, ADR-024): total coverage of an anti-aliased circle equals its
    // area; `vello_cpu`'s own quarter-texel flattening covered 2.9% less.
    let path = kurbo::Circle::new((16.0, 16.0), 10.3).to_path(0.01);
    for (name, mut rasterizer) in rasterizers() {
        let draws = [PathDraw {
            path: &path,
            fill: fill(Color::BLACK),
            stroke: None,
        }];
        let out = run(
            rasterizer.as_mut(),
            &draws,
            Affine::IDENTITY,
            TexelRect::new(0, 0, 32, 32),
        );
        let covered: f64 = out
            .data()
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| f64::from(p[3]) / 255.0)
            .sum();
        let area = std::f64::consts::PI * 10.3 * 10.3;
        assert!(
            (covered - area).abs() / area < 0.01,
            "{name}: {covered} vs {area}"
        );
    }
}
