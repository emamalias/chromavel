//! The overlay of screen mode (SPEC-EDT-003 FR-20, TR-3, TR-4): rectangles, lines and
//! quads a tool draws over the document, in canvas CSS pixels, at device-pixel precision.
//! They are solid quads from the swatch atlas drawn last in the root layer, so the
//! WebGL2 path is the WebGPU path; export mode never draws them.

use chromavel_core::{Affine, Color, Point, Rect};

use crate::frame::{Item, unit_to};
use crate::pipeline::Instance;
use crate::renderer::Renderer;

/// What a tool draws over the document; empty by default.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OverlayList {
    /// Back to front.
    pub items: Vec<OverlayItem>,
}

impl OverlayList {
    /// Whether nothing is drawn.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Adds `item` in front of the others.
    pub fn push(&mut self, item: OverlayItem) {
        self.items.push(item);
    }
}

/// One overlay primitive, in canvas CSS pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OverlayItem {
    /// A rectangle whose edges round to the nearest device pixel; `stroke` is a
    /// 1-device-pixel border inside it.
    Rect {
        /// Where.
        rect: Rect,
        /// Fill color, if any.
        fill: Option<Color>,
        /// Border color, if any.
        stroke: Option<Color>,
    },
    /// A line 1 device pixel wide. A horizontal one at `y` covers the device-pixel row
    /// `⌊y × ratio⌋`, a vertical one at `x` the column `⌊x × ratio⌋`, from the rounded
    /// start to the rounded end.
    Line {
        /// Start.
        from: Point,
        /// End.
        to: Point,
        /// Color.
        color: Color,
    },
    /// A filled parallelogram through `corners[0]`, `corners[1]` and `corners[3]`
    /// (`corners[2]` completes it): the selection and caret of rotated text
    /// (SPEC-TYP-002 FR-24). An axis-aligned one rounds to device pixels like a
    /// rectangle.
    Quad {
        /// The corners, in order around the quad.
        corners: [Point; 4],
        /// Fill color.
        color: Color,
    },
}

impl Renderer {
    /// Sets the overlay of the next screen frames; a different one marks the frame
    /// dirty without invalidating content (TR-4).
    pub fn set_overlay(&mut self, overlay: OverlayList) {
        if self.overlay != overlay {
            self.overlay = overlay;
            self.dirty = true;
        }
    }

    /// The overlay of screen frames.
    #[must_use]
    pub fn overlay(&self) -> &OverlayList {
        &self.overlay
    }

    /// Appends the overlay to the root layer of a screen frame at `ratio` device pixels
    /// per CSS pixel, within the target `size`.
    pub(crate) fn push_overlay(&mut self, ratio: f64, size: [u32; 2]) {
        if self.overlay.is_empty() {
            return;
        }
        // A pixel of margin, so borders just outside the target stay whole.
        let target = Rect::new(
            -1.0,
            -1.0,
            f64::from(size[0]) + 1.0,
            f64::from(size[1]) + 1.0,
        );
        let mut quads = Vec::new();
        for item in &self.overlay.items {
            item_quads(item, ratio, target, &mut quads);
        }
        for (to_pixels, color) in quads {
            let swatch = self.swatch(color);
            self.frame.layer_mut(0).items.push(Item::Quad {
                texture: swatch.texture,
                instance: Instance {
                    to_pixels,
                    uv: swatch.uv,
                    opacity: 1.0,
                },
            });
        }
    }
}

/// The device-pixel quads of `item`, as transforms of the unit square, with their
/// colors. Items with coordinates that are not finite draw nothing.
fn item_quads(item: &OverlayItem, ratio: f64, target: Rect, out: &mut Vec<(Affine, Color)>) {
    match *item {
        OverlayItem::Quad { corners, color } => quad_quads(corners, color, ratio, target, out),
        OverlayItem::Rect { rect, fill, stroke } => {
            if !finite(rect.origin()) || !finite(Point::new(rect.x1, rect.y1)) {
                return;
            }
            let rect = rect.abs();
            let px = Rect::new(
                (rect.x0 * ratio).round(),
                (rect.y0 * ratio).round(),
                (rect.x1 * ratio).round(),
                (rect.y1 * ratio).round(),
            );
            if px.width() <= 0.0 || px.height() <= 0.0 {
                return;
            }
            if let Some(color) = fill {
                push_rect(px, target, color, out);
            }
            if let Some(color) = stroke {
                let Rect { x0, y0, x1, y1 } = px;
                if px.width() <= 2.0 || px.height() <= 2.0 {
                    push_rect(px, target, color, out);
                } else {
                    // Four edges that do not overlap, so a translucent border is even.
                    for edge in [
                        Rect::new(x0, y0, x1, y0 + 1.0),
                        Rect::new(x0, y1 - 1.0, x1, y1),
                        Rect::new(x0, y0 + 1.0, x0 + 1.0, y1 - 1.0),
                        Rect::new(x1 - 1.0, y0 + 1.0, x1, y1 - 1.0),
                    ] {
                        push_rect(edge, target, color, out);
                    }
                }
            }
        }
        OverlayItem::Line { from, to, color } => {
            if !finite(from) || !finite(to) {
                return;
            }
            let (a, b) = (from.to_vec2() * ratio, to.to_vec2() * ratio);
            #[expect(
                clippy::float_cmp,
                reason = "exactly axis-aligned lines follow the device-pixel rule of TR-3"
            )]
            let (horizontal, vertical) = (from.y == to.y, from.x == to.x);
            if horizontal {
                let row = a.y.floor();
                let (start, end) = (a.x.min(b.x).round(), a.x.max(b.x).round());
                push_rect(Rect::new(start, row, end, row + 1.0), target, color, out);
            } else if vertical {
                let column = a.x.floor();
                let (start, end) = (a.y.min(b.y).round(), a.y.max(b.y).round());
                push_rect(
                    Rect::new(column, start, column + 1.0, end),
                    target,
                    color,
                    out,
                );
            } else {
                let delta = b - a;
                let to_pixels = Affine::translate(a)
                    * Affine::rotate(delta.atan2())
                    * Affine::translate((0.0, -0.5))
                    * Affine::scale_non_uniform(delta.hypot(), 1.0);
                out.push((to_pixels, color));
            }
        }
    }
}

/// The quads of an [`OverlayItem::Quad`].
fn quad_quads(
    corners: [Point; 4],
    color: Color,
    ratio: f64,
    target: Rect,
    out: &mut Vec<(Affine, Color)>,
) {
    if !corners.iter().all(|&corner| finite(corner)) {
        return;
    }
    let [a, b, _, d] = corners.map(|corner| corner.to_vec2() * ratio);
    let (x_axis, y_axis) = (b - a, d - a);
    if x_axis.y.abs() < 1e-9 && y_axis.x.abs() < 1e-9 {
        let rect = Rect::from_points(a.to_point(), (a + x_axis + y_axis).to_point());
        let px = Rect::new(
            rect.x0.round(),
            rect.y0.round(),
            rect.x1.round(),
            rect.y1.round(),
        );
        push_rect(px, target, color, out);
        return;
    }
    if x_axis.cross(y_axis).abs() < 1e-12 {
        return;
    }
    out.push((
        Affine::new([x_axis.x, x_axis.y, y_axis.x, y_axis.y, a.x, a.y]),
        color,
    ));
}

/// A device-pixel rectangle, clipped to `target`; nothing when empty.
fn push_rect(rect: Rect, target: Rect, color: Color, out: &mut Vec<(Affine, Color)>) {
    let rect = rect.intersect(target);
    if rect.width() > 0.0 && rect.height() > 0.0 {
        out.push((unit_to(rect, Affine::IDENTITY), color));
    }
}

fn finite(point: Point) -> bool {
    point.x.is_finite() && point.y.is_finite()
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: Color = Color::new(1.0, 0.0, 0.0, 1.0);

    fn rects(item: OverlayItem, ratio: f64) -> Vec<Rect> {
        let mut out = Vec::new();
        item_quads(&item, ratio, Rect::new(-1.0, -1.0, 1e6, 1e6), &mut out);
        out.into_iter()
            .map(|(affine, _)| affine.transform_rect_bbox(Rect::new(0.0, 0.0, 1.0, 1.0)))
            .collect()
    }

    #[test]
    fn lines_cover_the_device_pixel_row_or_column() {
        // TR-3.
        let line = |from: (f64, f64), to: (f64, f64)| OverlayItem::Line {
            from: from.into(),
            to: to.into(),
            color: RED,
        };
        assert_eq!(
            rects(line((2.0, 3.7), (10.0, 3.7)), 1.0),
            [Rect::new(2.0, 3.0, 10.0, 4.0)]
        );
        assert_eq!(
            rects(line((10.0, 3.7), (2.0, 3.7)), 2.0),
            [Rect::new(4.0, 7.0, 20.0, 8.0)]
        );
        assert_eq!(
            rects(line((5.5, 1.0), (5.5, 4.0)), 2.0),
            [Rect::new(11.0, 2.0, 12.0, 8.0)]
        );
        assert!(rects(line((f64::NAN, 1.0), (5.5, 4.0)), 1.0).is_empty());
    }

    #[test]
    fn quads_are_parallelograms_and_round_when_axis_aligned() {
        // SPEC-TYP-002 T-8.
        let quad = |corners: [(f64, f64); 4]| OverlayItem::Quad {
            corners: corners.map(Point::from),
            color: RED,
        };
        assert_eq!(
            rects(quad([(1.2, 1.6), (9.4, 1.6), (9.4, 7.5), (1.2, 7.5)]), 2.0),
            [Rect::new(2.0, 3.0, 19.0, 15.0)]
        );
        let mut out = Vec::new();
        let rotated = quad([(10.0, 0.0), (20.0, 10.0), (10.0, 20.0), (0.0, 10.0)]);
        item_quads(&rotated, 1.0, Rect::new(-1.0, -1.0, 1e6, 1e6), &mut out);
        assert_eq!(out.len(), 1);
        let (affine, _) = out[0];
        assert_eq!(affine * Point::new(0.0, 0.0), Point::new(10.0, 0.0));
        assert_eq!(affine * Point::new(1.0, 0.0), Point::new(20.0, 10.0));
        assert_eq!(affine * Point::new(0.0, 1.0), Point::new(0.0, 10.0));
        assert_eq!(affine * Point::new(1.0, 1.0), Point::new(10.0, 20.0));
        // Degenerate and not finite: nothing.
        assert!(
            rects(
                quad([(0.0, 0.0), (5.0, 5.0), (10.0, 10.0), (5.0, 5.0)]),
                1.0
            )
            .is_empty()
        );
        assert!(
            rects(
                quad([(f64::NAN, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]),
                1.0
            )
            .is_empty()
        );
    }

    #[test]
    fn rectangles_round_their_edges_and_stroke_inside() {
        // TR-3.
        let rect = OverlayItem::Rect {
            rect: Rect::new(1.2, 1.6, 9.4, 7.5),
            fill: Some(RED),
            stroke: Some(RED),
        };
        let quads = rects(rect, 1.0);
        assert_eq!(quads[0], Rect::new(1.0, 2.0, 9.0, 8.0));
        assert_eq!(
            &quads[1..],
            [
                Rect::new(1.0, 2.0, 9.0, 3.0),
                Rect::new(1.0, 7.0, 9.0, 8.0),
                Rect::new(1.0, 3.0, 2.0, 7.0),
                Rect::new(8.0, 3.0, 9.0, 7.0),
            ]
        );
        // Too small for a hollow border: filled.
        let thin = OverlayItem::Rect {
            rect: Rect::new(0.0, 0.0, 2.0, 10.0),
            fill: None,
            stroke: Some(RED),
        };
        assert_eq!(rects(thin, 1.0), [Rect::new(0.0, 0.0, 2.0, 10.0)]);
        // Clipped to the target.
        let mut out = Vec::new();
        item_quads(&thin, 1.0, Rect::new(-1.0, -1.0, 5.0, 5.0), &mut out);
        assert_eq!(out.len(), 1);
    }
}
