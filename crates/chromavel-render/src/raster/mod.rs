//! Vector rasterization (SPEC-VEC-001 section 6, ADR-004): filled and stroked paths
//! into premultiplied RGBA8 pixels on the CPU, behind the [`Rasterizer`] trait so the
//! library can be replaced in this module alone (US-3, TR-5).
//!
//! The implementation is [`VelloCpuRasterizer`] (ADR-024); `tiny-skia`'s adapter, the
//! other candidate of the OQ-02 spike, is built with the `raster-spike` feature only.

#[cfg(feature = "raster-spike")]
mod tiny_skia;
mod vello_cpu;

pub use chromavel_core::BezPath;
use chromavel_core::{Affine, Color, LineCap, LineJoin};

#[cfg(feature = "raster-spike")]
pub use self::tiny_skia::TinySkiaRasterizer;
pub use self::vello_cpu::VelloCpuRasterizer;

/// The rasterizer the renderer uses: the one place that names an implementation.
#[must_use]
pub fn rasterizer() -> Box<dyn Rasterizer> {
    Box::new(VelloCpuRasterizer::new())
}

/// Which points a fill covers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum FillRule {
    /// Points with a non-zero winding number (SPEC-VEC-001 FR-2).
    #[default]
    NonZero,
    /// Points with an odd winding number.
    EvenOdd,
}

/// How a path's interior is painted.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FillStyle {
    /// Gamma-encoded sRGB with straight alpha; never converted (SPEC-VEC-001 section 5).
    pub color: Color,
    /// Winding rule.
    pub rule: FillRule,
}

/// How a path's outline is painted: centered on the path (SPEC-VEC-001 FR-3).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StrokeStyle {
    /// Gamma-encoded sRGB with straight alpha.
    pub color: Color,
    /// Width in the path's units; positive.
    pub width: f64,
    /// Cap at open ends.
    pub cap: LineCap,
    /// Join between segments.
    pub join: LineJoin,
    /// Miter limit, as a multiple of the width; at least 1.
    pub miter_limit: f64,
}

/// One path with its fill and stroke; the stroke is drawn over the fill.
#[derive(Clone, Copy, Debug)]
pub struct PathDraw<'a> {
    /// Outline in local units.
    pub path: &'a BezPath,
    /// Fill, if any.
    pub fill: Option<FillStyle>,
    /// Stroke, if any.
    pub stroke: Option<StrokeStyle>,
}

/// A rectangle of whole texels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct TexelRect {
    /// Left edge.
    pub x: i32,
    /// Top edge.
    pub y: i32,
    /// Width; zero is empty.
    pub width: u32,
    /// Height; zero is empty.
    pub height: u32,
}

impl TexelRect {
    /// A rectangle from its top-left corner and size.
    #[must_use]
    pub const fn new(x: i32, y: i32, width: u32, height: u32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Whether it covers no texel.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.width == 0 || self.height == 0
    }
}

/// What to rasterize: `draws` in order, mapped by `transform` from local units to
/// texels, producing the texels of `clip`.
#[derive(Clone, Copy, Debug)]
pub struct RasterRequest<'a> {
    /// Paths, back to front.
    pub draws: &'a [PathDraw<'a>],
    /// Local units to texels.
    pub transform: Affine,
    /// The texels produced; texel `(clip.x, clip.y)` is the buffer's first pixel.
    pub clip: TexelRect,
}

/// Premultiplied RGBA8 pixels, rows top to bottom, reused between rasterizations.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PixelBuffer {
    width: u32,
    height: u32,
    data: Vec<u8>,
}

impl PixelBuffer {
    /// An empty buffer.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Makes the buffer `width` × `height` transparent pixels, keeping its allocation.
    pub fn reset(&mut self, width: u32, height: u32) {
        self.width = width;
        self.height = height;
        let len = usize::try_from(u64::from(width) * u64::from(height) * 4).unwrap_or(0);
        self.data.clear();
        self.data.resize(len, 0);
    }

    /// Width in pixels.
    #[must_use]
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Height in pixels.
    #[must_use]
    pub fn height(&self) -> u32 {
        self.height
    }

    /// The pixels, four bytes each.
    #[must_use]
    pub fn data(&self) -> &[u8] {
        &self.data
    }

    /// The pixels, writable.
    pub fn data_mut(&mut self) -> &mut [u8] {
        &mut self.data
    }
}

/// A CPU rasterizer (ADR-004). Implementations expose nothing of their library
/// (TR-5) and convert no colors: straight-alpha sRGB in, premultiplied sRGB out.
pub trait Rasterizer {
    /// Draws `request` into `out`, which becomes `request.clip`'s size, transparent
    /// where nothing is drawn. An empty clip leaves an empty buffer.
    fn rasterize(&mut self, request: &RasterRequest<'_>, out: &mut PixelBuffer);
}

/// The transform from local units to the pixels of `clip`.
pub(crate) fn to_clip(request: &RasterRequest<'_>) -> Affine {
    Affine::translate((-f64::from(request.clip.x), -f64::from(request.clip.y))) * request.transform
}

#[cfg(test)]
mod tests;
