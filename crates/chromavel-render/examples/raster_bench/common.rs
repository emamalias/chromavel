//! Scenes and measurements of the OQ-02 rasterizer benchmark (T-0048, SPEC-VEC-001
//! T-11), shared by the native and the WebAssembly runner.

use chromavel_core::{Affine, BezPath, Color, LineCap, LineJoin};
use chromavel_render::raster::{
    FillRule, FillStyle, PathDraw, PixelBuffer, RasterRequest, Rasterizer, StrokeStyle, TexelRect,
    TinySkiaRasterizer, VelloCpuRasterizer,
};
use kurbo::{Circle, Ellipse, RoundedRect, Shape};

/// The candidates, by index.
pub const RASTERIZERS: [&str; 2] = ["tiny-skia", "vello_cpu"];

/// A new rasterizer of candidate `index`.
pub fn rasterizer(index: usize) -> Box<dyn Rasterizer> {
    match index {
        0 => Box::new(TinySkiaRasterizer),
        _ => Box::new(VelloCpuRasterizer::new()),
    }
}

/// The timed scenarios.
pub const SCENARIOS: [&str; 5] = [
    "fill, 500 shapes at 1×",
    "stroke, 500 shapes at 1×",
    "fill + stroke, 500 shapes at 2× (re-raster after zoom)",
    "one 2,048 px ellipse, fill + stroke",
    "500 shapes at 1×, 8 px each (icons)",
];

fn regular(w: f64, h: f64, count: u32, inner: Option<f64>) -> BezPath {
    let mut path = BezPath::new();
    for k in 0..count {
        let r = match inner {
            Some(ratio) if k % 2 == 1 => ratio,
            _ => 1.0,
        };
        let a = -std::f64::consts::FRAC_PI_2
            + 2.0 * std::f64::consts::PI * f64::from(k) / f64::from(count);
        let p = (
            w / 2.0 + w / 2.0 * r * a.cos(),
            h / 2.0 + h / 2.0 * r * a.sin(),
        );
        if k == 0 {
            path.move_to(p);
        } else {
            path.line_to(p);
        }
    }
    path.close_path();
    path
}

/// The four shape outlines the scenes cycle through, in a `w` × `h` box.
fn outlines(w: f64, h: f64) -> [BezPath; 4] {
    [
        RoundedRect::new(0.0, 0.0, w, h, w.min(h) * 0.15).to_path(0.1),
        Ellipse::new((w / 2.0, h / 2.0), (w / 2.0, h / 2.0), 0.0).to_path(0.1),
        regular(w, h, 10, Some(0.4)),
        regular(w, h, 6, None),
    ]
}

fn fill() -> FillStyle {
    FillStyle {
        color: Color::new(0.2, 0.4, 0.8, 1.0),
        rule: FillRule::NonZero,
    }
}

fn stroke(width: f64) -> StrokeStyle {
    StrokeStyle {
        color: Color::new(0.1, 0.1, 0.1, 0.9),
        width,
        cap: LineCap::Butt,
        join: LineJoin::Miter,
        miter_limit: 4.0,
    }
}

/// Rasterizes `count` shapes of `w` × `h` units, each into its own buffer as the
/// producer will (one request per node), at `scale` texels per unit.
fn shapes(
    rasterizer: &mut dyn Rasterizer,
    out: &mut PixelBuffer,
    count: usize,
    (w, h): (f64, f64),
    scale: f64,
    with_fill: bool,
    stroke_width: Option<f64>,
) -> u64 {
    let outlines = outlines(w, h);
    let pad = stroke_width.map_or(0.0, |width| width * 2.0) + 1.0;
    let mut checksum = 0_u64;
    for i in 0..count {
        let path = &outlines[i % outlines.len()];
        let draws = [PathDraw {
            path,
            fill: with_fill.then(fill),
            stroke: stroke_width.map(stroke),
        }];
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "small"
        )]
        let clip = TexelRect::new(
            0,
            0,
            ((w + 2.0 * pad) * scale).ceil() as u32,
            ((h + 2.0 * pad) * scale).ceil() as u32,
        );
        rasterizer.rasterize(
            &RasterRequest {
                draws: &draws,
                transform: Affine::scale(scale) * Affine::translate((pad, pad)),
                clip,
            },
            out,
        );
        checksum = checksum.wrapping_add(u64::from(out.data()[out.data().len() / 2 + 3]));
    }
    checksum
}

/// Runs scenario `index` once; returns a checksum so the work cannot be optimized away.
pub fn run(rasterizer: &mut dyn Rasterizer, out: &mut PixelBuffer, index: usize) -> u64 {
    match index {
        0 => shapes(rasterizer, out, 500, (120.0, 80.0), 1.0, true, None),
        1 => shapes(rasterizer, out, 500, (120.0, 80.0), 1.0, false, Some(4.0)),
        2 => shapes(rasterizer, out, 500, (120.0, 80.0), 2.0, true, Some(4.0)),
        3 => shapes(rasterizer, out, 1, (2048.0, 2048.0), 1.0, true, Some(8.0)),
        _ => shapes(rasterizer, out, 500, (8.0, 8.0), 1.0, true, Some(1.0)),
    }
}

/// Coverage error against an exact reference.
pub struct Quality {
    /// Mean absolute difference of alpha, in code values.
    pub mean: f64,
    /// Largest difference of alpha.
    pub max: f64,
    /// (rasterized − exact) / exact total coverage.
    pub area: f64,
}

/// Quality cases, against 16 × 16 supersampled exact inside tests.
pub const QUALITY_CASES: [&str; 3] = ["circle r = 10.3", "circle r = 2.7", "star, 5 points"];

fn star_points() -> Vec<(f64, f64)> {
    (0..10)
        .map(|k| {
            let r = if k % 2 == 0 { 30.0 } else { 12.0 };
            let a = -std::f64::consts::FRAC_PI_2 + std::f64::consts::PI * f64::from(k) / 5.0;
            (32.3 + r * a.cos(), 32.7 + r * a.sin())
        })
        .collect()
}

/// Non-zero winding.
fn inside_polygon(points: &[(f64, f64)], x: f64, y: f64) -> bool {
    let mut winding = 0;
    for i in 0..points.len() {
        let (x0, y0) = points[i];
        let (x1, y1) = points[(i + 1) % points.len()];
        let cross = (x1 - x0) * (y - y0) - (x - x0) * (y1 - y0);
        if y0 <= y && y1 > y && cross > 0.0 {
            winding += 1;
        } else if y1 <= y && y0 > y && cross < 0.0 {
            winding -= 1;
        }
    }
    winding != 0
}

/// Measures quality case `index` on `rasterizer`.
pub fn quality(rasterizer: &mut dyn Rasterizer, index: usize) -> Quality {
    let size = 64_u32;
    let (path, inside): (BezPath, Box<dyn Fn(f64, f64) -> bool>) = match index {
        0 | 1 => {
            let r = if index == 0 { 10.3 } else { 2.7 };
            let (cx, cy) = (32.4, 31.8);
            (
                Circle::new((cx, cy), r).to_path(0.001),
                Box::new(move |x: f64, y: f64| (x - cx).hypot(y - cy) <= r),
            )
        }
        _ => {
            let points = star_points();
            let mut path = BezPath::new();
            path.move_to(points[0]);
            for p in &points[1..] {
                path.line_to(*p);
            }
            path.close_path();
            (path, Box::new(move |x, y| inside_polygon(&points, x, y)))
        }
    };
    let draws = [PathDraw {
        path: &path,
        fill: Some(FillStyle {
            color: Color::BLACK,
            rule: FillRule::NonZero,
        }),
        stroke: None,
    }];
    let mut out = PixelBuffer::new();
    rasterizer.rasterize(
        &RasterRequest {
            draws: &draws,
            transform: Affine::IDENTITY,
            clip: TexelRect::new(0, 0, size, size),
        },
        &mut out,
    );
    let n = 16_u32;
    let (mut sum, mut max, mut covered, mut exact_total) = (0.0, 0.0_f64, 0.0, 0.0);
    for y in 0..size {
        for x in 0..size {
            let mut hits = 0_u32;
            for sy in 0..n {
                for sx in 0..n {
                    let px = f64::from(x) + (f64::from(sx) + 0.5) / f64::from(n);
                    let py = f64::from(y) + (f64::from(sy) + 0.5) / f64::from(n);
                    if inside(px, py) {
                        hits += 1;
                    }
                }
            }
            let exact = f64::from(hits) / f64::from(n * n) * 255.0;
            let got = f64::from(out.data()[((y * size + x) * 4 + 3) as usize]);
            let error = (got - exact).abs();
            sum += error;
            max = max.max(error);
            covered += got;
            exact_total += exact;
        }
    }
    Quality {
        mean: sum / f64::from(size * size),
        max,
        area: (covered - exact_total) / exact_total,
    }
}
