//! The `vello_cpu` adapter (ADR-024).

use chromavel_core::{Affine, BezPath, Color, LineCap, LineJoin};
use vello_cpu::kurbo::{self, Cap, Join, Stroke, StrokeOpts};
use vello_cpu::peniko::Fill;
use vello_cpu::{PixmapMut, RenderContext, Resources, color};

use super::{FillRule, PixelBuffer, RasterRequest, Rasterizer, to_clip};

/// [`Rasterizer`] on `vello_cpu`'s sparse strips, single-threaded, with the SIMD
/// level detected at run time.
pub struct VelloCpuRasterizer {
    context: Option<RenderContext>,
    resources: Resources,
}

impl Default for VelloCpuRasterizer {
    fn default() -> Self {
        Self {
            context: None,
            resources: Resources::new(),
        }
    }
}

impl std::fmt::Debug for VelloCpuRasterizer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VelloCpuRasterizer").finish_non_exhaustive()
    }
}

impl VelloCpuRasterizer {
    /// A rasterizer with no context yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// `context`, sized `width` × `height`, cleared.
    fn sized(context: &mut Option<RenderContext>, width: u16, height: u16) -> &mut RenderContext {
        let context = context.get_or_insert_with(|| RenderContext::new(width, height));
        if context.width() == width && context.height() == height {
            context.reset();
        } else {
            *context = RenderContext::new(width, height);
        }
        context
    }
}

impl Rasterizer for VelloCpuRasterizer {
    fn rasterize(&mut self, request: &RasterRequest<'_>, out: &mut PixelBuffer) {
        out.reset(request.clip.width, request.clip.height);
        let (Ok(width), Ok(height)) = (
            u16::try_from(request.clip.width),
            u16::try_from(request.clip.height),
        ) else {
            return;
        };
        if request.clip.is_empty() {
            return;
        }
        let to_clip = to_clip(request);
        let context = Self::sized(&mut self.context, width, height);
        for draw in request.draws {
            // Curves are flattened here, finer than `vello_cpu`'s quarter-texel
            // tolerance, which covers small circles up to 10% short (ADR-024).
            if let Some(fill) = draw.fill {
                context.set_fill_rule(match fill.rule {
                    FillRule::NonZero => Fill::NonZero,
                    FillRule::EvenOdd => Fill::EvenOdd,
                });
                context.set_paint(paint(fill.color));
                context.fill_path(&flatten(&(to_clip * draw.path)));
            }
            if let Some(stroke) = draw.stroke {
                let cap = match stroke.cap {
                    LineCap::Butt => Cap::Butt,
                    LineCap::Round => Cap::Round,
                    LineCap::Square => Cap::Square,
                };
                let style = Stroke::new(stroke.width)
                    .with_caps(cap)
                    .with_join(match stroke.join {
                        LineJoin::Miter => Join::Miter,
                        LineJoin::Round => Join::Round,
                        LineJoin::Bevel => Join::Bevel,
                    })
                    .with_miter_limit(stroke.miter_limit);
                // Widened in local units, so the outline follows any transform.
                let scale = max_scale(to_clip);
                let outline = kurbo::stroke(
                    draw.path.iter(),
                    &style,
                    &StrokeOpts::default(),
                    TOLERANCE / scale,
                );
                context.set_fill_rule(Fill::NonZero);
                context.set_paint(paint(stroke.color));
                context.fill_path(&flatten(&(to_clip * outline)));
            }
        }
        context.flush();
        if let Some(target) = PixmapMut::new(width, height, out.data_mut()) {
            context.render(target, &mut self.resources);
        }
    }
}

/// Flattening tolerance in texels.
const TOLERANCE: f64 = 0.01;

fn flatten(path: &BezPath) -> BezPath {
    let mut flat = BezPath::new();
    kurbo::flatten(path, TOLERANCE, |element| flat.push(element));
    flat
}

/// The largest factor by which `affine` stretches a length.
fn max_scale(affine: Affine) -> f64 {
    let [a, b, c, d, _, _] = affine.as_coeffs();
    a.hypot(b).max(c.hypot(d)).max(f64::MIN_POSITIVE)
}

fn paint(color: Color) -> color::AlphaColor<color::Srgb> {
    let [r, g, b, a] = color.components().map(|v| v.clamp(0.0, 1.0));
    color::AlphaColor::new([r, g, b, a])
}
