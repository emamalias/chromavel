//! The `tiny-skia` adapter: the other OQ-02 candidate, built for the benchmark only
//! (`raster-spike`, ADR-024).

use chromavel_core::{Affine, BezPath, Color, LineCap, LineJoin, PathEl};
use tiny_skia as sk;

use super::{FillRule, PathDraw, PixelBuffer, RasterRequest, Rasterizer, to_clip};

/// [`Rasterizer`] on `tiny-skia`: analytic anti-aliasing on the CPU, in `f32`.
#[derive(Clone, Copy, Debug, Default)]
pub struct TinySkiaRasterizer;

impl TinySkiaRasterizer {
    fn draw(pixmap: &mut sk::PixmapMut<'_>, draw: &PathDraw<'_>, to_clip: Affine) {
        let prepared = Prepared::new(draw, to_clip);
        let Some(path) = path(&prepared.path) else {
            return;
        };
        let transform = transform(prepared.transform);
        if let Some(fill) = draw.fill {
            let rule = match fill.rule {
                FillRule::NonZero => sk::FillRule::Winding,
                FillRule::EvenOdd => sk::FillRule::EvenOdd,
            };
            pixmap.fill_path(&path, &paint(fill.color), rule, transform, None);
        }
        if let Some(stroke) = draw.stroke {
            #[expect(clippy::cast_possible_truncation, reason = "f32 is tiny-skia's unit")]
            let style = sk::Stroke {
                width: prepared.stroke_width as f32,
                miter_limit: stroke.miter_limit as f32,
                line_cap: match stroke.cap {
                    LineCap::Butt => sk::LineCap::Butt,
                    LineCap::Round => sk::LineCap::Round,
                    LineCap::Square => sk::LineCap::Square,
                },
                line_join: match stroke.join {
                    LineJoin::Miter => sk::LineJoin::Miter,
                    LineJoin::Round => sk::LineJoin::Round,
                    LineJoin::Bevel => sk::LineJoin::Bevel,
                },
                dash: None,
            };
            pixmap.stroke_path(&path, &paint(stroke.color), &style, transform, None);
        }
    }
}

impl Rasterizer for TinySkiaRasterizer {
    fn rasterize(&mut self, request: &RasterRequest<'_>, out: &mut PixelBuffer) {
        out.reset(request.clip.width, request.clip.height);
        if request.clip.is_empty() {
            return;
        }
        let to_clip = to_clip(request);
        let Some(mut pixmap) =
            sk::PixmapMut::from_bytes(out.data_mut(), request.clip.width, request.clip.height)
        else {
            return;
        };
        for draw in request.draws {
            Self::draw(&mut pixmap, draw, to_clip);
        }
    }
}

#[expect(clippy::cast_possible_truncation, reason = "f32 is tiny-skia's unit")]
fn path(path: &BezPath) -> Option<sk::Path> {
    let mut builder = sk::PathBuilder::new();
    let f = |value: f64| value as f32;
    for element in path.elements() {
        match *element {
            PathEl::MoveTo(p) => builder.move_to(f(p.x), f(p.y)),
            PathEl::LineTo(p) => builder.line_to(f(p.x), f(p.y)),
            PathEl::QuadTo(a, p) => builder.quad_to(f(a.x), f(a.y), f(p.x), f(p.y)),
            PathEl::CurveTo(a, b, p) => {
                builder.cubic_to(f(a.x), f(a.y), f(b.x), f(b.y), f(p.x), f(p.y));
            }
            PathEl::ClosePath => builder.close(),
        }
    }
    builder.finish()
}

#[expect(clippy::cast_possible_truncation, reason = "f32 is tiny-skia's unit")]
fn transform(affine: Affine) -> sk::Transform {
    let [a, b, c, d, e, f] = affine.as_coeffs().map(|v| v as f32);
    sk::Transform::from_row(a, b, c, d, e, f)
}

fn paint(color: Color) -> sk::Paint<'static> {
    let mut paint = sk::Paint::default();
    paint.set_color(
        sk::Color::from_rgba(
            color.r().clamp(0.0, 1.0),
            color.g().clamp(0.0, 1.0),
            color.b().clamp(0.0, 1.0),
            color.a().clamp(0.0, 1.0),
        )
        .unwrap_or(sk::Color::TRANSPARENT),
    );
    paint.anti_alias = true;
    paint
}

/// A path prepared for a library that computes in `f32`: transformed to clip pixels in
/// `f64` where that keeps the result exact, so that far-off clips of huge rasters
/// (TR-3) lose no precision.
struct Prepared {
    /// The path, in clip pixels if `transform` is the identity.
    path: BezPath,
    /// What remains to apply: the identity, or the whole transform when a stroke must
    /// be widened in local units (non-uniform scale or skew).
    transform: Affine,
    /// Stroke width in the units of `path`.
    stroke_width: f64,
}

impl Prepared {
    /// Prepares `draw` for clip pixels through `to_clip`.
    fn new(draw: &PathDraw<'_>, to_clip: Affine) -> Self {
        let width = draw.stroke.map_or(0.0, |stroke| stroke.width);
        match (draw.stroke, uniform_scale(to_clip)) {
            (Some(_), None) => Self {
                path: draw.path.clone(),
                transform: to_clip,
                stroke_width: width,
            },
            (_, scale) => Self {
                path: to_clip * draw.path,
                transform: Affine::IDENTITY,
                stroke_width: width * scale.unwrap_or(1.0),
            },
        }
    }
}

/// The scale factor of `affine` if its linear part is a uniform scale with rotation or
/// reflection, so that a stroke widened after transforming equals one transformed after
/// widening.
fn uniform_scale(affine: Affine) -> Option<f64> {
    let [a, b, c, d, _, _] = affine.as_coeffs();
    let (x, y) = (a.hypot(b), c.hypot(d));
    let tolerance = 1e-9 * x.max(y);
    let orthogonal = (a * c + b * d).abs() <= tolerance * x.max(y);
    ((x - y).abs() <= tolerance && orthogonal && x > 0.0).then_some(x)
}
