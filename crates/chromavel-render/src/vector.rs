//! The shape producer (SPEC-VEC-001 section 7): a shape's outline filled and stroked by
//! the [`Rasterizer`](crate::raster::Rasterizer) at the scale bucket, padded for the
//! stroke and anti-aliasing, and uploaded as the node's content.

use std::cell::RefCell;
use std::hash::{Hash, Hasher};

use chromavel_core::{Affine, Node, NodeKind, Paint, Rect, ShapeData, ShapeGeometry};

use crate::content::{
    Content, ContentKey, ContentProducer, NodeKindTag, ProduceContext, ProduceRequest,
    ProduceResult,
};
use crate::raster::{
    FillRule, FillStyle, PathDraw, PixelBuffer, RasterRequest, Rasterizer, StrokeStyle, TexelRect,
    rasterizer,
};

/// Largest content texture side before a shape is rasterized by region (TR-3).
pub(crate) const MAX_CONTENT_TEXELS: u32 = 4096;
/// Grid that visible regions snap to, and their margin (TR-3).
pub(crate) const REGION_GRID_TEXELS: u32 = 256;

/// Draws shape nodes (SPEC-VEC-001); its rasterizer also serves text (SPEC-TYP-001).
pub struct VectorProducer {
    rasterizer: RefCell<Box<dyn Rasterizer>>,
    buffer: RefCell<PixelBuffer>,
}

impl std::fmt::Debug for VectorProducer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VectorProducer").finish_non_exhaustive()
    }
}

impl Default for VectorProducer {
    fn default() -> Self {
        Self::new()
    }
}

impl VectorProducer {
    /// A producer with the default rasterizer (ADR-024).
    #[must_use]
    pub fn new() -> Self {
        Self {
            rasterizer: RefCell::new(rasterizer()),
            buffer: RefCell::new(PixelBuffer::new()),
        }
    }
}

/// The paint of a shape that draws something.
pub(crate) struct Paints {
    pub(crate) fill: Option<FillStyle>,
    pub(crate) stroke: Option<StrokeStyle>,
}

pub(crate) fn paints(shape: &ShapeData) -> Option<Paints> {
    // A line is never filled (section 6).
    let fill = match (shape.geometry(), shape.fill()) {
        (ShapeGeometry::Line, _) | (_, None) => None,
        (_, Some(Paint::Solid(color))) => (color.a() > 0.0).then_some(FillStyle {
            color: *color,
            rule: FillRule::NonZero,
        }),
    };
    let stroke = shape.stroke().and_then(|stroke| {
        let Paint::Solid(color) = stroke.paint();
        (color.a() > 0.0 && stroke.width() > 0.0 && stroke.width().is_finite()).then_some(
            StrokeStyle {
                color: *color,
                width: stroke.width(),
                cap: stroke.cap(),
                join: stroke.join(),
                miter_limit: stroke.miter_limit().max(1.0),
            },
        )
    });
    (fill.is_some() || stroke.is_some()).then_some(Paints { fill, stroke })
}

/// Feeds every value of a shape that changes its pixels, as exact bits, to `state`.
fn hash_shape(shape: &ShapeData, state: &mut impl Hasher) {
    match shape.geometry() {
        ShapeGeometry::Rectangle { corner_radii } => {
            state.write_u8(0);
            for radius in corner_radii {
                state.write_u64(radius.to_bits());
            }
        }
        ShapeGeometry::Ellipse => state.write_u8(1),
        ShapeGeometry::Line => state.write_u8(2),
        ShapeGeometry::Polygon { sides } => {
            state.write_u8(3);
            state.write_u32(sides);
        }
        ShapeGeometry::Star {
            points,
            inner_ratio,
        } => {
            state.write_u8(4);
            state.write_u32(points);
            state.write_u64(inner_ratio.to_bits());
        }
    }
    state.write_u64(shape.size().width.to_bits());
    state.write_u64(shape.size().height.to_bits());
    let mut color = |paint: &Paint| {
        let Paint::Solid(color) = paint;
        for component in color.components() {
            state.write_u32(component.to_bits());
        }
    };
    if let Some(fill) = shape.fill() {
        color(fill);
    }
    if let Some(stroke) = shape.stroke() {
        color(stroke.paint());
        state.write_u64(stroke.width().to_bits());
        state.write_u8(stroke.cap() as u8);
        state.write_u8(stroke.join() as u8);
        state.write_u64(stroke.miter_limit().to_bits());
    }
    state.write_u8(u8::from(shape.fill().is_some()) | u8::from(shape.stroke().is_some()) << 1);
}

/// Where a shape's content lies in texels of its scale bucket: the whole padded raster,
/// or for oversized content the visible part on the region grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Plan {
    pub(crate) clip: TexelRect,
    /// Whether `clip` is a region of a larger raster.
    region: bool,
}

/// Plans the content of something whose ink lies within `bounds`, in local units.
pub(crate) fn plan(bounds: Rect, scale: f64, visible: Rect) -> Option<Plan> {
    if ![bounds.x0, bounds.y0, bounds.x1, bounds.y1]
        .iter()
        .all(|v| v.is_finite())
    {
        return None;
    }
    // One texel of anti-aliasing margin on each side.
    let texels = Rect::new(
        (bounds.x0 * scale).floor() - 1.0,
        (bounds.y0 * scale).floor() - 1.0,
        (bounds.x1 * scale).ceil() + 1.0,
        (bounds.y1 * scale).ceil() + 1.0,
    );
    let max = f64::from(MAX_CONTENT_TEXELS);
    if texels.width() <= max && texels.height() <= max {
        return Some(Plan {
            clip: texel_rect(texels)?,
            region: false,
        });
    }
    let grid = f64::from(REGION_GRID_TEXELS);
    let seen = Rect::new(
        (visible.x0 * scale / grid).floor() * grid - grid,
        (visible.y0 * scale / grid).floor() * grid - grid,
        (visible.x1 * scale / grid).ceil() * grid + grid,
        (visible.y1 * scale / grid).ceil() * grid + grid,
    )
    .intersect(texels);
    if !(seen.width() > 0.0 && seen.height() > 0.0) {
        return None;
    }
    // A region beyond the limit (a target larger than it) keeps its top-left part.
    let seen = Rect::new(
        seen.x0,
        seen.y0,
        seen.x1.min(seen.x0 + max),
        seen.y1.min(seen.y0 + max),
    );
    Some(Plan {
        clip: texel_rect(seen)?,
        region: true,
    })
}

/// `rect`, whose edges are whole numbers, as at least one texel; `None` beyond `i32`.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "range checked first"
)]
fn texel_rect(rect: Rect) -> Option<TexelRect> {
    let limit = f64::from(i32::MAX);
    if !(rect.x0 > -limit && rect.y0 > -limit && rect.x1 < limit && rect.y1 < limit) {
        return None;
    }
    let width = rect.width().max(1.0) as u32;
    let height = rect.height().max(1.0) as u32;
    Some(TexelRect::new(
        rect.x0 as i32,
        rect.y0 as i32,
        width,
        height,
    ))
}

impl ContentProducer for VectorProducer {
    fn kind(&self) -> NodeKindTag {
        NodeKindTag::Shape
    }

    fn cache_key(&self, node: &Node, request: &ProduceRequest<'_>) -> ContentKey {
        let NodeKind::Shape(shape) = node.kind() else {
            return ContentKey(0);
        };
        let plan = plan(
            shape.visual_bounds(),
            request.scale_bucket.scale(),
            request.visible,
        );
        let mut state = std::hash::DefaultHasher::new();
        hash_shape(shape, &mut state);
        (request.scale_bucket, plan).hash(&mut state);
        ContentKey(state.finish())
    }

    fn produce(
        &self,
        ctx: &mut ProduceContext<'_>,
        node: &Node,
        request: &ProduceRequest<'_>,
    ) -> ProduceResult {
        let NodeKind::Shape(shape) = node.kind() else {
            return ProduceResult::Empty;
        };
        let Some(paints) = paints(shape) else {
            return ProduceResult::Empty;
        };
        let scale = request.scale_bucket.scale();
        let Some(plan) = plan(shape.visual_bounds(), scale, request.visible) else {
            return ProduceResult::Empty;
        };
        let outline = shape.outline();
        let draws = [PathDraw {
            path: &outline,
            fill: paints.fill,
            stroke: paints.stroke,
        }];
        self.rasterize(ctx, &draws, scale, plan)
    }
}

impl VectorProducer {
    /// Rasterizes `draws` at `scale` into the texels of `plan` and uploads them as
    /// content; shared by the shape and text producers.
    pub(crate) fn rasterize(
        &self,
        ctx: &mut ProduceContext<'_>,
        draws: &[PathDraw<'_>],
        scale: f64,
        plan: Plan,
    ) -> ProduceResult {
        let mut buffer = self.buffer.borrow_mut();
        self.rasterizer.borrow_mut().rasterize(
            &RasterRequest {
                draws,
                transform: Affine::scale(scale),
                clip: plan.clip,
            },
            &mut buffer,
        );
        ctx.rasterized_texels += u64::from(plan.clip.width) * u64::from(plan.clip.height);
        let Ok((texture, uv)) = ctx.upload_content(buffer.width(), buffer.height(), buffer.data())
        else {
            return ProduceResult::Empty;
        };
        let x0 = f64::from(plan.clip.x) / scale;
        let y0 = f64::from(plan.clip.y) / scale;
        ProduceResult::Ready(Content {
            texture,
            local_rect: Rect::new(
                x0,
                y0,
                x0 + f64::from(plan.clip.width) / scale,
                y0 + f64::from(plan.clip.height) / scale,
            ),
            uv,
            scale,
        })
    }
}

#[cfg(test)]
mod tests {
    use chromavel_core::{Color, Size, Stroke};

    use super::*;
    use crate::content::ScaleBucket;

    fn rect(w: f64, h: f64) -> ShapeData {
        ShapeData::new(
            ShapeGeometry::Rectangle {
                corner_radii: [0.0; 4],
            },
            Size::new(w, h),
        )
    }

    #[test]
    fn small_content_covers_the_padded_visual_bounds() {
        let shape = rect(10.0, 5.0).with_stroke(Some(Stroke::new(Paint::Solid(Color::BLACK), 2.0)));
        let plan = plan(shape.visual_bounds(), 2.0, Rect::ZERO).unwrap();
        // Visual bounds -1 – 11 × -1 – 6, at 2 texels per unit, plus one texel.
        assert_eq!(plan.clip, TexelRect::new(-3, -3, 26, 16));
        assert!(!plan.region);
    }

    #[test]
    fn sub_texel_content_is_at_least_one_texel() {
        let plan = plan(rect(0.0, 0.0).visual_bounds(), 1.0, Rect::ZERO).unwrap();
        assert!(plan.clip.width >= 1 && plan.clip.height >= 1);
    }

    #[test]
    fn oversized_content_keeps_the_visible_region_on_the_grid() {
        let shape = rect(1000.0, 1000.0);
        // 32 texels per unit: 32,000 texels across.
        let scale = ScaleBucket(10).scale();
        let visible = Rect::new(100.0, 200.0, 140.0, 230.0);
        let plan = plan(shape.visual_bounds(), scale, visible).unwrap();
        assert!(plan.region);
        let grid = REGION_GRID_TEXELS.cast_signed();
        assert_eq!(plan.clip.x % grid, 0);
        assert_eq!(plan.clip.y % grid, 0);
        assert!(plan.clip.x <= 3200 - grid && plan.clip.y <= 6400 - grid);
        assert!(plan.clip.x + plan.clip.width.cast_signed() >= 4480 + grid);
        assert!(plan.clip.width <= MAX_CONTENT_TEXELS);
        // A small pan inside the same grid cell keeps the same region.
        let panned = Rect::new(101.0, 201.0, 141.0, 231.0);
        assert_eq!(
            super::plan(shape.visual_bounds(), scale, panned).unwrap(),
            plan
        );
    }

    #[test]
    fn shapes_without_visible_paint_draw_nothing() {
        let unfilled = rect(10.0, 10.0).with_fill(None);
        assert!(paints(&unfilled).is_none());
        let transparent =
            rect(10.0, 10.0).with_fill(Some(Paint::Solid(Color::new(1.0, 0.0, 0.0, 0.0))));
        assert!(paints(&transparent).is_none());
        let line = ShapeData::new(ShapeGeometry::Line, Size::new(10.0, 0.0))
            .with_fill(Some(Paint::Solid(Color::BLACK)));
        let line_paints = paints(&line).unwrap();
        assert!(line_paints.fill.is_none() && line_paints.stroke.is_some());
    }
}
