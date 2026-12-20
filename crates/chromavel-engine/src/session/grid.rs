//! The layout grid and the pixel grid on the canvas (SPEC-EDT-011 FR-11 –
//! FR-14): lines in the overlay inside every visible, upright artboard of
//! the shown page, at the density of FR-12, from the same grid frames that
//! snapping matches against (`snap::grid_frames`).

use chromavel_core::{Color, Document, PageId, Point, Rect, TextExtents};
use chromavel_render::{OverlayItem, OverlayList};

use super::snap::{GridFrame, grid_frames};
use super::viewport::Viewport;
use crate::protocol::ViewOptions;

/// The layout grid's lines: `#4c6ef5` at 20 % (section 8).
#[must_use]
pub fn layout_color() -> Color {
    Color::from_rgba8(0x4c, 0x6e, 0xf5, 0x33)
}

/// The layout grid's major lines: `#4c6ef5` at 45 % (section 8).
#[must_use]
pub fn major_color() -> Color {
    Color::from_rgba8(0x4c, 0x6e, 0xf5, 0x73)
}

/// The pixel grid's lines: `#808080` at 25 % (section 8).
#[must_use]
pub fn pixel_color() -> Color {
    Color::from_rgba8(0x80, 0x80, 0x80, 0x40)
}

/// Page units within which a line counts as on a clip edge.
const EPSILON: f64 = 1e-9;

/// Appends the pixel grids, then the layout grids, of the visible, upright
/// artboards of `page` to `out`, in canvas CSS px (FR-14).
pub fn overlay(
    doc: &Document,
    page: PageId,
    options: &ViewOptions,
    viewport: &Viewport,
    text: &dyn TextExtents,
    out: &mut OverlayList,
) {
    if !options.grid && !options.pixel_grid {
        return;
    }
    let frames = grid_frames(doc, page, options, viewport, text);
    let visible = viewport.visible_page_rect();
    for frame in &frames {
        if let Some(step) = frame.pixel {
            lines(frame, step, visible, viewport, out, |_| pixel_color());
        }
    }
    for frame in &frames {
        if let Some(step) = frame.layout {
            let major = options.grid_major;
            // When only the major lines are drawn, every drawn line is one.
            let every = |drawn: f64, minor: f64| (drawn - minor).abs() <= EPSILON * minor.abs();
            let all_x = !every(step.0, frame.minor.0);
            let all_y = !every(step.1, frame.minor.1);
            lines(frame, step, visible, viewport, out, |(vertical, k)| {
                let all = if vertical { all_x } else { all_y };
                // `gridMajor` 1: no line is a major line.
                if major >= 2 && (all || k.rem_euclid(i64::from(major)) == 0) {
                    major_color()
                } else {
                    layout_color()
                }
            });
        }
    }
}

/// The lines of one grid of `frame`, `step` page units apart per axis from
/// its top left corner, clipped to the frame and the visible rectangle;
/// `color` gets the axis (`true` for vertical lines) and the line's index.
fn lines(
    frame: &GridFrame,
    step: (f64, f64),
    visible: Rect,
    viewport: &Viewport,
    out: &mut OverlayList,
    color: impl Fn((bool, i64)) -> Color,
) {
    let clip = frame.bounds.intersect(visible);
    if clip.width() < 0.0 || clip.height() < 0.0 {
        return;
    }
    let origin = Point::new(frame.bounds.x0, frame.bounds.y0);
    for k in indices(origin.x, step.0, clip.x0, clip.x1) {
        #[allow(
            clippy::cast_precision_loss,
            reason = "indices are bounded by the drawn lines"
        )]
        let x = origin.x + k as f64 * step.0;
        out.push(OverlayItem::Line {
            from: viewport.page_to_screen(Point::new(x, clip.y0)),
            to: viewport.page_to_screen(Point::new(x, clip.y1)),
            color: color((true, k)),
        });
    }
    for k in indices(origin.y, step.1, clip.y0, clip.y1) {
        #[allow(
            clippy::cast_precision_loss,
            reason = "indices are bounded by the drawn lines"
        )]
        let y = origin.y + k as f64 * step.1;
        out.push(OverlayItem::Line {
            from: viewport.page_to_screen(Point::new(clip.x0, y)),
            to: viewport.page_to_screen(Point::new(clip.x1, y)),
            color: color((false, k)),
        });
    }
}

/// The indices `k` with `origin + k × step` within `[low, high]`.
fn indices(origin: f64, step: f64, low: f64, high: f64) -> std::ops::RangeInclusive<i64> {
    if !step.is_finite() || step <= 0.0 {
        #[allow(clippy::reversed_empty_ranges, reason = "an empty range")]
        return 1..=0;
    }
    let first = ((low - origin) / step - EPSILON).ceil();
    let last = ((high - origin) / step + EPSILON).floor();
    #[allow(
        clippy::cast_possible_truncation,
        reason = "clamped to the range of i64 first"
    )]
    let index = |value: f64| value.clamp(-1e15, 1e15) as i64;
    index(first)..=index(last)
}

#[cfg(test)]
mod tests;
