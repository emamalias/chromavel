//! Size probe of the OQ-02 benchmark (T-0048): a WebAssembly module that rasterizes
//! one path with `vello_cpu` only.
#![allow(unsafe_code, reason = "a raw WebAssembly export")]

use chromavel_core::{Affine, BezPath, Color, LineCap, LineJoin};
use chromavel_render::raster::{
    FillRule, FillStyle, PathDraw, PixelBuffer, RasterRequest, StrokeStyle, TexelRect,
};

/// Rasterizes a triangle with fill and stroke into a `size` square; returns a texel.
#[unsafe(no_mangle)]
pub extern "C" fn run(size: u32) -> u32 {
    let mut path = BezPath::new();
    path.move_to((1.0, 1.0));
    path.curve_to((10.0, 0.0), (20.0, 5.0), (f64::from(size) - 1.0, 2.0));
    path.line_to((2.0, f64::from(size) - 1.0));
    path.close_path();
    let draws = [PathDraw {
        path: &path,
        fill: Some(FillStyle {
            color: Color::BLACK,
            rule: FillRule::NonZero,
        }),
        stroke: Some(StrokeStyle {
            color: Color::WHITE,
            width: 2.0,
            cap: LineCap::Round,
            join: LineJoin::Round,
            miter_limit: 4.0,
        }),
    }];
    let request = RasterRequest {
        draws: &draws,
        transform: Affine::IDENTITY,
        clip: TexelRect::new(0, 0, size, size),
    };
    let mut out = PixelBuffer::new();
    chromavel_render::raster::Rasterizer::rasterize(
        &mut chromavel_render::raster::VelloCpuRasterizer::new(),
        &request,
        &mut out,
    );
    out.data()
        .get(out.data().len() / 2)
        .copied()
        .map_or(0, u32::from)
}
