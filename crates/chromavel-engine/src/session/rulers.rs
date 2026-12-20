//! The rulers' scale (SPEC-EDT-011 FR-5 – FR-8): the engine computes where
//! the ticks go and what they read; the interface draws them.

use chromavel_core::{Point, Rect};

use super::viewport::Viewport;
use crate::protocol::{RulerScale, RulersState, Unit};

/// The least CSS px between major ticks (FR-7).
pub const MIN_SPACING: f64 = 64.0;

/// Page units in one `unit` at resolution `dpi` (FR-6).
#[must_use]
pub fn unit_size(unit: Unit, dpi: f64) -> f64 {
    unit.size(dpi)
}

/// The step between major ticks, in the unit: `mantissa` × 10^`exponent`.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Step {
    mantissa: u32,
    exponent: i32,
}

impl Step {
    fn value(self) -> f64 {
        f64::from(self.mantissa) * 10f64.powi(self.exponent)
    }
}

/// The smallest step of 1, 2 or 5 × 10^k whose ticks are at least
/// [`MIN_SPACING`] apart at `px_per_unit` CSS px per unit; at least 1 in `px`.
fn step(px_per_unit: f64, unit: Unit) -> Step {
    let raw = MIN_SPACING / px_per_unit;
    // One decade below the estimate, so that rounding in log10 never skips
    // the right step.
    #[allow(
        clippy::cast_possible_truncation,
        reason = "a decade of the zoom range, well within i32"
    )]
    let mut exponent = raw.log10().floor() as i32 - 1;
    if unit == Unit::Px {
        exponent = exponent.max(0);
    }
    loop {
        for mantissa in [1, 2, 5] {
            let candidate = Step { mantissa, exponent };
            if candidate.value() * px_per_unit >= MIN_SPACING * (1.0 - 1e-12) {
                return candidate;
            }
        }
        exponent += 1;
    }
}

/// Minor divisions of a major interval (FR-7): 10, 4 or 5 by the leading
/// digit; in `px` reduced until minor ticks are at least 1 page unit apart.
fn divisions(step: Step, unit: Unit) -> u32 {
    let chain: &[u32] = match step.mantissa {
        1 => &[10, 5, 1],
        2 => &[4, 2, 1],
        _ => &[5, 1],
    };
    if unit != Unit::Px {
        return chain[0];
    }
    let value = step.value();
    chain
        .iter()
        .copied()
        .find(|&parts| value / f64::from(parts) >= 1.0 - 1e-12)
        .unwrap_or(1)
}

/// One ruler: `origin` is the page coordinate at the canvas's start along
/// the axis; `extent` the selection's page bounds along it.
fn ruler(
    origin: f64,
    zoom: f64,
    size: f64,
    step: Step,
    divisions: u32,
    extent: Option<(f64, f64)>,
) -> RulerScale {
    let value = step.value();
    let spacing = value * size * zoom;
    let start = origin / size;
    let mut n = (start / value).floor();
    let mut first = (n * value * size - origin) * zoom;
    // Rounding may put the first tick a hair after the start, or a whole
    // interval before it.
    if first > 0.0 {
        n -= 1.0;
        first -= spacing;
    } else if first + spacing <= 0.0 {
        n += 1.0;
        first += spacing;
    }
    RulerScale {
        first,
        spacing,
        first_value: n * value,
        step: value,
        divisions,
        selection: extent.map(|(low, high)| [(low - origin) * zoom, (high - origin) * zoom]),
    }
}

/// The `Rulers` view model (FR-7, FR-8) for `unit` at `dpi`, through `view`,
/// with the selection's page bounds.
#[must_use]
pub fn scale(unit: Unit, dpi: f64, view: &Viewport, selection: Option<Rect>) -> RulersState {
    let size = unit_size(unit, dpi);
    let step = step(size * view.zoom, unit);
    let divisions = divisions(step, unit);
    let Point { x, y } = view.origin;
    RulersState {
        unit,
        decimals: u32::try_from(-step.exponent).unwrap_or(0),
        horizontal: ruler(
            x,
            view.zoom,
            size,
            step,
            divisions,
            selection.map(|rect| (rect.x0, rect.x1)),
        ),
        vertical: ruler(
            y,
            view.zoom,
            size,
            step,
            divisions,
            selection.map(|rect| (rect.y0, rect.y1)),
        ),
    }
}

#[cfg(test)]
#[allow(
    clippy::float_cmp,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "exact steps and small decimal counts"
)]
mod tests {
    use proptest::prelude::*;

    use super::*;
    use crate::session::viewport::{MAX_ZOOM, MIN_ZOOM};

    const UNITS: [Unit; 5] = [Unit::Px, Unit::Mm, Unit::Cm, Unit::In, Unit::Pt];

    fn view(origin: Point, zoom: f64) -> Viewport {
        Viewport {
            origin,
            zoom,
            ..Viewport::default()
        }
    }

    /// Checks one ruler against FR-5 – FR-7.
    fn check(
        scale: &RulerScale,
        unit: Unit,
        dpi: f64,
        view: &Viewport,
        origin: f64,
        horizontal: bool,
    ) {
        let size = unit_size(unit, dpi);
        let leading = scale.step / 10f64.powf((scale.step.log10() + 1e-9).floor());
        let leading = leading.round();
        assert!([1.0, 2.0, 5.0].contains(&leading), "step {}", scale.step);
        assert!(scale.spacing >= MIN_SPACING * (1.0 - 1e-9), "{scale:?}");
        if unit == Unit::Px && scale.step == 1.0 {
            assert!(scale.spacing >= MIN_SPACING * (1.0 - 1e-9));
        } else {
            assert!(scale.spacing < 160.0 + 1e-9, "{unit:?} {scale:?}");
        }
        if unit == Unit::Px {
            assert!(scale.step >= 1.0);
            assert!(scale.step / f64::from(scale.divisions) >= 1.0 - 1e-12);
        }
        assert!(
            scale.first <= 0.0 && 0.0 < scale.first + scale.spacing,
            "{scale:?}"
        );
        // Labels are page coordinates through the viewport (FR-5).
        for k in [0.0, 1.0, 5.0] {
            let screen = scale.first + k * scale.spacing;
            let page = if horizontal {
                view.screen_to_page(Point::new(screen, 0.0)).x
            } else {
                view.screen_to_page(Point::new(0.0, screen)).y
            };
            let label = scale.first_value + k * scale.step;
            let tolerance = 1e-9 * (1.0 + label.abs() + origin.abs() / size);
            assert!(
                (page / size - label).abs() <= tolerance,
                "{unit:?} {label} vs {}",
                page / size
            );
        }
    }

    #[test]
    fn t8_steps_divisions_and_decimals() {
        // 1 px per unit at zoom 1: a step of 100 px, 10 divisions.
        let s = scale(Unit::Px, 96.0, &view(Point::ORIGIN, 1.0), None);
        assert_eq!(
            (s.horizontal.step, s.horizontal.divisions, s.decimals),
            (100.0, 10, 0)
        );
        assert_eq!((s.horizontal.first, s.horizontal.first_value), (0.0, 0.0));
        // Zoom 0.5: 64 / 0.5 = 128 → 200, divided in 4.
        let s = scale(Unit::Px, 96.0, &view(Point::ORIGIN, 0.5), None);
        assert_eq!((s.horizontal.step, s.horizontal.divisions), (200.0, 4));
        // Zoom 20: 3.2 → 5 px, 5 divisions of 1 px.
        let s = scale(Unit::Px, 96.0, &view(Point::ORIGIN, 20.0), None);
        assert_eq!((s.horizontal.step, s.horizontal.divisions), (5.0, 5));
        // Zoom 40: 1.6 → 2 px, reduced to 2 divisions of 1 px.
        let s = scale(Unit::Px, 96.0, &view(Point::ORIGIN, 40.0), None);
        assert_eq!((s.horizontal.step, s.horizontal.divisions), (2.0, 2));
        // Zoom 200: the px step stays at 1, without minor ticks.
        let s = scale(Unit::Px, 96.0, &view(Point::ORIGIN, 200.0), None);
        assert_eq!((s.horizontal.step, s.horizontal.divisions), (1.0, 1));
        assert!((s.horizontal.spacing - 200.0).abs() < 1e-12);
        // Millimeters at 96 dpi and zoom 16: 3.78 px per mm × 16 = 60.5 → 2 mm.
        let s = scale(Unit::Mm, 96.0, &view(Point::ORIGIN, 16.0), None);
        assert_eq!(
            (s.horizontal.step, s.horizontal.divisions, s.decimals),
            (2.0, 4, 0)
        );
        // Inches at 300 dpi and zoom 0.5: 150 px per inch → 0.5 in, 5 divisions.
        let s = scale(Unit::In, 300.0, &view(Point::ORIGIN, 0.5), None);
        assert_eq!(
            (s.horizontal.step, s.horizontal.divisions, s.decimals),
            (0.5, 5, 1)
        );
        // Inches at 96 dpi and zoom 4: 384 px per inch → 0.2 in, one decimal.
        let s = scale(Unit::In, 96.0, &view(Point::ORIGIN, 4.0), None);
        assert!((s.horizontal.step - 0.2).abs() < 1e-15);
        assert_eq!(s.decimals, 1);
        // Points at the most zoom: 256 × 96/72 px per pt → 0.2 pt.
        let s = scale(Unit::Pt, 96.0, &view(Point::ORIGIN, MAX_ZOOM), None);
        assert!((s.horizontal.step - 0.2).abs() < 1e-15);
    }

    #[test]
    fn t8_first_tick_and_selection() {
        let view = view(Point::new(-37.0, 1_234.5), 2.0);
        let selection = Rect::new(10.0, 20.0, 110.0, 70.0);
        let s = scale(Unit::Px, 96.0, &view, Some(selection));
        // Step 50 at zoom 2: the tick before -37 is -50, 13 px before the start.
        assert_eq!(
            (s.horizontal.first_value, s.horizontal.first),
            (-50.0, -26.0)
        );
        assert_eq!((s.vertical.first_value, s.vertical.first), (1_200.0, -69.0));
        assert_eq!(s.horizontal.selection, Some([94.0, 294.0]));
        assert_eq!(s.vertical.selection, Some([-2_429.0, -2_329.0]));
        assert_eq!(
            scale(Unit::Px, 96.0, &view, None).horizontal.selection,
            None
        );
        // A tick exactly at the start is the first.
        let s = scale(
            Unit::Px,
            96.0,
            &self::view(Point::new(100.0, -200.0), 1.0),
            None,
        );
        assert_eq!((s.horizontal.first, s.horizontal.first_value), (0.0, 100.0));
        assert_eq!((s.vertical.first, s.vertical.first_value), (0.0, -200.0));
    }

    #[test]
    fn t8_unit_sizes() {
        assert_eq!(unit_size(Unit::Px, 300.0), 1.0);
        assert_eq!(unit_size(Unit::In, 300.0), 300.0);
        assert!((unit_size(Unit::Mm, 96.0) - 96.0 / 25.4).abs() < 1e-15);
        assert!((unit_size(Unit::Cm, 72.0) - 72.0 / 2.54).abs() < 1e-15);
        assert_eq!(unit_size(Unit::Pt, 72.0), 1.0);
    }

    proptest! {
        #[test]
        fn t8_scale_over_the_zoom_range(
            unit in 0..5usize,
            dpi in prop_oneof![Just(96.0), Just(72.0), Just(300.0), 1.0..2_400.0f64],
            zoom_exponent in MIN_ZOOM.log2()..=MAX_ZOOM.log2(),
            x in -1e6..1e6f64,
            y in -1e6..1e6f64,
        ) {
            let unit = UNITS[unit];
            let zoom = zoom_exponent.exp2().clamp(MIN_ZOOM, MAX_ZOOM);
            let view = view(Point::new(x, y), zoom);
            let s = scale(unit, dpi, &view, None);
            prop_assert_eq!(s.horizontal.step, s.vertical.step);
            prop_assert_eq!(s.horizontal.divisions, s.vertical.divisions);
            let decimals = if s.horizontal.step >= 1.0 {
                0
            } else {
                (-(s.horizontal.step.log10() + 1e-9).floor()) as u32
            };
            prop_assert_eq!(s.decimals, decimals);
            check(&s.horizontal, unit, dpi, &view, x, true);
            check(&s.vertical, unit, dpi, &view, y, false);
        }
    }
}
