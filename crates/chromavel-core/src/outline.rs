//! Outlines of parametric shapes (SPEC-VEC-001 section 6): the path every consumer
//! draws, hit-tests or measures, in local units within the box `(0, 0)–(w, h)`.

use kurbo::{BezPath, Ellipse, Rect, RoundedRect, RoundedRectRadii, Shape, Size};

use crate::bounds::shape_vertices;
use crate::node::{ShapeData, ShapeGeometry};

/// Accuracy of curve approximations in local units; `kurbo` emits cubic Béziers for
/// ellipses and rounded corners.
const TOLERANCE: f64 = 1e-3;

/// Corner radii `[tl, tr, br, bl]` clamped for a `size` box (FR-5): negative and
/// non-finite values become 0, and if two adjacent radii together exceed their side,
/// all four are scaled down by the same factor, as in CSS.
#[must_use]
pub fn clamp_corner_radii(radii: [f64; 4], size: Size) -> [f64; 4] {
    let radii = radii.map(|r| if r.is_finite() { r.max(0.0) } else { 0.0 });
    let [tl, tr, br, bl] = radii;
    let ratio = |side: f64, sum: f64| if sum > 0.0 { side / sum } else { f64::INFINITY };
    let factor = ratio(size.width, tl + tr)
        .min(ratio(size.width, bl + br))
        .min(ratio(size.height, tl + bl))
        .min(ratio(size.height, tr + br))
        .clamp(0.0, 1.0);
    radii.map(|r| r * factor)
}

impl ShapeGeometry {
    /// The outline for a box of `size` (FR-1): closed for every geometry except the
    /// line, which is the open segment `(0, 0)–(w, 0)`.
    #[must_use]
    pub fn outline(self, size: Size) -> BezPath {
        let (w, h) = (size.width.max(0.0), size.height.max(0.0));
        match self {
            Self::Rectangle { corner_radii } => {
                let radii = clamp_corner_radii(corner_radii, Size::new(w, h));
                let rect = Rect::new(0.0, 0.0, w, h);
                if radii.iter().all(|&r| r <= 0.0) {
                    rect.to_path(TOLERANCE)
                } else {
                    let [tl, tr, br, bl] = radii;
                    RoundedRect::from_rect(rect, RoundedRectRadii::new(tl, tr, br, bl))
                        .to_path(TOLERANCE)
                }
            }
            Self::Ellipse => {
                Ellipse::new((w / 2.0, h / 2.0), (w / 2.0, h / 2.0), 0.0).to_path(TOLERANCE)
            }
            Self::Line => {
                let mut path = BezPath::new();
                path.move_to((0.0, 0.0));
                path.line_to((w, 0.0));
                path
            }
            Self::Polygon { .. } | Self::Star { .. } => {
                let mut path = BezPath::new();
                let vertices = shape_vertices(self, Size::new(w, h));
                if let Some((first, rest)) = vertices.split_first() {
                    path.move_to(*first);
                    for vertex in rest {
                        path.line_to(*vertex);
                    }
                    path.close_path();
                }
                path
            }
        }
    }
}

impl ShapeData {
    /// The outline of the geometry at the shape's size.
    #[must_use]
    pub fn outline(&self) -> BezPath {
        self.geometry().outline(self.size())
    }

    /// Visual bounds in local units: geometry bounds expanded by the stroke, including
    /// miter extension (FR-11).
    #[must_use]
    pub fn visual_bounds(&self) -> Rect {
        crate::bounds::shape_visual_bounds(self)
    }
}

#[cfg(test)]
mod tests {
    use kurbo::{PathEl, Point};

    use super::*;

    fn points(path: &BezPath) -> Vec<Point> {
        path.elements()
            .iter()
            .filter_map(|el| match *el {
                PathEl::MoveTo(p)
                | PathEl::LineTo(p)
                | PathEl::CurveTo(_, _, p)
                | PathEl::QuadTo(_, p) => Some(p),
                PathEl::ClosePath => None,
            })
            .collect()
    }

    fn close(a: Point, b: Point) -> bool {
        (a - b).hypot() < 1e-9
    }

    #[test]
    fn t1_rectangle_without_radii_is_its_box() {
        let path = ShapeGeometry::Rectangle {
            corner_radii: [0.0; 4],
        }
        .outline(Size::new(40.0, 20.0));
        let pts = points(&path);
        for corner in [(0.0, 0.0), (40.0, 0.0), (40.0, 20.0), (0.0, 20.0)] {
            assert!(pts.iter().any(|p| close(*p, corner.into())), "{corner:?}");
        }
        assert!((path.area().abs() - 800.0).abs() < 1e-9);
    }

    #[test]
    fn t1_rounded_rectangle_meets_its_sides_at_the_radii() {
        let path = ShapeGeometry::Rectangle {
            corner_radii: [10.0, 0.0, 5.0, 0.0],
        }
        .outline(Size::new(100.0, 50.0));
        let pts = points(&path);
        for p in [
            (10.0, 0.0),
            (0.0, 10.0),
            (100.0, 0.0),
            (95.0, 50.0),
            (100.0, 45.0),
        ] {
            assert!(pts.iter().any(|q| close(*q, p.into())), "{p:?} in {pts:?}");
        }
        // Each rounded corner removes r² (1 − π/4).
        let area = 5000.0 - (100.0 + 25.0) * (1.0 - std::f64::consts::FRAC_PI_4);
        assert!((path.area().abs() - area).abs() < 0.01, "{}", path.area());
        let bbox = path.bounding_box();
        assert!((bbox.x1 - 100.0).abs() < 1e-9 && (bbox.y1 - 50.0).abs() < 1e-9);
    }

    #[test]
    fn t1_ellipse_is_inscribed() {
        let path = ShapeGeometry::Ellipse.outline(Size::new(80.0, 40.0));
        let bbox = path.bounding_box();
        assert!(bbox.x0.abs() < 1e-9 && (bbox.x1 - 80.0).abs() < 1e-9);
        assert!(bbox.y0.abs() < 1e-9 && (bbox.y1 - 40.0).abs() < 1e-9);
        let area = std::f64::consts::PI * 40.0 * 20.0;
        assert!((path.area().abs() - area).abs() / area < 1e-4);
    }

    #[test]
    fn t1_line_is_an_open_segment_along_the_width() {
        let path = ShapeGeometry::Line.outline(Size::new(120.0, 0.0));
        assert_eq!(
            path.elements(),
            &[
                PathEl::MoveTo(Point::ORIGIN),
                PathEl::LineTo(Point::new(120.0, 0.0))
            ]
        );
    }

    #[test]
    fn t1_polygon_starts_at_the_top_center_and_runs_clockwise() {
        let path = ShapeGeometry::Polygon { sides: 4 }.outline(Size::new(100.0, 100.0));
        let pts = points(&path);
        let expected = [(50.0, 0.0), (100.0, 50.0), (50.0, 100.0), (0.0, 50.0)];
        assert_eq!(pts.len(), 4);
        for (p, e) in pts.iter().zip(expected) {
            assert!(close(*p, e.into()), "{p:?} vs {e:?}");
        }
        assert!(matches!(path.elements().last(), Some(PathEl::ClosePath)));
        // Clockwise on screen, with Y down: kurbo's signed area is positive.
        assert!(path.area() > 0.0);
    }

    #[test]
    fn t1_star_alternates_outer_and_inner_vertices_in_a_stretched_box() {
        let path = ShapeGeometry::Star {
            points: 5,
            inner_ratio: 0.5,
        }
        .outline(Size::new(200.0, 100.0));
        let pts = points(&path);
        assert_eq!(pts.len(), 10);
        assert!(close(pts[0], Point::new(100.0, 0.0)));
        // The second vertex is inner: on the ellipse scaled by 0.5, 36° on.
        let a = -std::f64::consts::FRAC_PI_2 + std::f64::consts::PI / 5.0;
        let inner = Point::new(100.0 + 50.0 * a.cos(), 50.0 + 25.0 * a.sin());
        assert!(close(pts[1], inner), "{:?}", pts[1]);
    }

    #[test]
    fn t2_radii_within_their_sides_are_kept() {
        let radii = clamp_corner_radii([10.0, 20.0, 30.0, 40.0], Size::new(100.0, 100.0));
        assert_eq!(radii, [10.0, 20.0, 30.0, 40.0]);
    }

    #[test]
    fn t2_radii_scale_down_proportionally_like_css() {
        // Top side 100 with 80 + 80: the factor 100 / 160 applies to all four.
        let radii = clamp_corner_radii([80.0, 80.0, 10.0, 10.0], Size::new(100.0, 200.0));
        let f = 100.0 / 160.0;
        assert_eq!(radii, [80.0 * f, 80.0 * f, 10.0 * f, 10.0 * f]);
    }

    #[test]
    fn t2_square_with_maximal_radii_is_a_circle() {
        let radii = clamp_corner_radii([1000.0; 4], Size::new(50.0, 50.0));
        assert_eq!(radii, [25.0; 4]);
        let path = ShapeGeometry::Rectangle {
            corner_radii: [1000.0; 4],
        }
        .outline(Size::new(50.0, 50.0));
        let area = std::f64::consts::PI * 625.0;
        assert!((path.area().abs() - area).abs() / area < 1e-4);
    }

    #[test]
    fn t2_invalid_radii_become_zero_and_zero_sides_clamp_to_zero() {
        assert_eq!(
            clamp_corner_radii([-5.0, f64::NAN, f64::INFINITY, 3.0], Size::new(10.0, 10.0)),
            [0.0, 0.0, 0.0, 3.0]
        );
        assert_eq!(clamp_corner_radii([5.0; 4], Size::new(0.0, 10.0)), [0.0; 4]);
    }

    #[test]
    fn t3_visual_bounds_include_the_stroke_and_miter_extension() {
        use crate::paint::{Color, LineJoin, Paint, Stroke};
        let stroke = Stroke::new(Paint::Solid(Color::BLACK), 4.0);
        let rect = ShapeData::new(
            ShapeGeometry::Rectangle {
                corner_radii: [0.0; 4],
            },
            Size::new(100.0, 50.0),
        )
        .with_stroke(Some(stroke.clone()));
        assert_eq!(rect.visual_bounds(), Rect::new(-2.0, -2.0, 102.0, 52.0));
        let star = ShapeData::new(
            ShapeGeometry::Star {
                points: 5,
                inner_ratio: 0.4,
            },
            Size::new(100.0, 100.0),
        );
        let geometry = star.visual_bounds();
        let mitered = star.clone().with_stroke(Some(stroke.clone()));
        // Half the width times the miter limit, 2 × 4.
        assert_eq!(mitered.visual_bounds(), geometry.inflate(8.0, 8.0));
        let beveled = star.with_stroke(Some(stroke.with_join(LineJoin::Bevel)));
        assert_eq!(beveled.visual_bounds(), geometry.inflate(2.0, 2.0));
    }
}
