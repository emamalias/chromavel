//! The gesture recognizer (SPEC-EDT-003 FR-7 – FR-12): pointer events in, tool
//! input out. It holds no session state and uses no clock of its own: times come
//! from the `input` messages (TR-6).

use chromavel_core::Point;

use super::tools::ToolInput;
use crate::protocol::{Modifiers, PointerButton, PointerType};

/// Distance a mouse or pen moves before a press becomes a drag, CSS px (FR-8).
pub const DRAG_THRESHOLD: f64 = 4.0;
/// The same for touch.
pub const TOUCH_DRAG_THRESHOLD: f64 = 8.0;
/// Longest time between presses of a click series, ms (FR-9).
pub const CLICK_INTERVAL_MS: f64 = 500.0;
/// Farthest distance between presses of a click series, CSS px (FR-9).
pub const CLICK_DISTANCE: f64 = 4.0;

/// What the recognizer reports.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Gesture {
    /// Input for the tool in charge. A `Press` starts a gesture; `DragEnd` and
    /// `Click` end it.
    Tool(ToolInput),
    /// The gesture's pointer was cancelled (FR-17).
    Cancelled,
}

/// The pointer driving the current gesture.
#[derive(Clone, Copy, Debug)]
struct Active {
    pointer_id: u32,
    pointer_type: PointerType,
    start: Point,
    dragging: bool,
    /// Cancelled or interrupted: the rest of the gesture is ignored.
    abandoned: bool,
}

/// The press that may continue into a click series.
#[derive(Clone, Copy, Debug)]
struct LastPress {
    position: Point,
    button: PointerButton,
    time: f64,
    count: u32,
}

/// One pointer press.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Press {
    pub(crate) pointer_id: u32,
    pub(crate) position: Point,
    pub(crate) button: PointerButton,
    pub(crate) modifiers: Modifiers,
    pub(crate) pointer_type: PointerType,
    pub(crate) pressure: f64,
    /// The message's time on the host clock.
    pub(crate) time: Option<f64>,
}

/// Recognizer state.
#[derive(Debug, Default)]
pub(crate) struct Gestures {
    active: Option<Active>,
    hovering: bool,
    modifiers: Modifiers,
    last_press: Option<LastPress>,
}

impl Gestures {
    /// Whether a gesture is in progress and not abandoned.
    pub(crate) fn in_gesture(&self) -> bool {
        self.active.is_some_and(|active| !active.abandoned)
    }

    /// Whether a pointer is down, its gesture abandoned or not.
    pub(crate) fn pointer_down(&self) -> bool {
        self.active.is_some()
    }

    /// Ignores the rest of the current gesture (FR-17, FR-18).
    pub(crate) fn abandon(&mut self) {
        if let Some(active) = &mut self.active {
            active.abandoned = true;
        }
    }

    /// A button pressed. Starts a gesture unless one is in progress or the
    /// button is not the primary or middle one (FR-7, FR-12).
    pub(crate) fn down(&mut self, press: Press) -> Vec<Gesture> {
        let Press {
            pointer_id,
            position,
            button,
            modifiers,
            pointer_type,
            pressure,
            time,
        } = press;
        self.modifiers = modifiers;
        if self.active.is_some()
            || !matches!(button, PointerButton::Primary | PointerButton::Middle)
        {
            return Vec::new();
        }
        let click_count = match (self.last_press, time) {
            (Some(last), Some(time))
                if last.button == button
                    && time >= last.time
                    && time - last.time <= CLICK_INTERVAL_MS
                    && (position - last.position).hypot() <= CLICK_DISTANCE =>
            {
                last.count.saturating_add(1)
            }
            _ => 1,
        };
        self.last_press = time.map(|time| LastPress {
            position,
            button,
            time,
            count: click_count,
        });
        self.active = Some(Active {
            pointer_id,
            pointer_type,
            start: position,
            dragging: false,
            abandoned: false,
        });
        self.hovering = false;
        vec![Gesture::Tool(ToolInput::Press {
            position,
            button,
            modifiers,
            pointer_type,
            pressure,
            click_count,
        })]
    }

    /// A pointer moved: hover, the start of a drag past the threshold, or a drag.
    pub(crate) fn moved(
        &mut self,
        pointer_id: u32,
        position: Point,
        modifiers: Modifiers,
        coalesced: Vec<Point>,
    ) -> Vec<Gesture> {
        self.modifiers = modifiers;
        let Some(active) = &mut self.active else {
            self.hovering = true;
            return vec![Gesture::Tool(ToolInput::Hover {
                position,
                modifiers,
            })];
        };
        if active.pointer_id != pointer_id || active.abandoned {
            return Vec::new();
        }
        let start = active.start;
        if active.dragging {
            return vec![Gesture::Tool(ToolInput::Drag {
                start,
                position,
                coalesced,
                modifiers,
            })];
        }
        let threshold = match active.pointer_type {
            PointerType::Touch => TOUCH_DRAG_THRESHOLD,
            PointerType::Mouse | PointerType::Pen => DRAG_THRESHOLD,
        };
        if (position - start).hypot() <= threshold {
            return Vec::new();
        }
        active.dragging = true;
        vec![Gesture::Tool(ToolInput::DragStart {
            start,
            position,
            modifiers,
        })]
    }

    /// A button released: ends the gesture with `DragEnd` or `Click`.
    pub(crate) fn up(
        &mut self,
        pointer_id: u32,
        position: Point,
        modifiers: Modifiers,
    ) -> Vec<Gesture> {
        self.modifiers = modifiers;
        let Some(active) = self.active.filter(|active| active.pointer_id == pointer_id) else {
            return Vec::new();
        };
        self.active = None;
        if active.abandoned {
            return Vec::new();
        }
        let input = if active.dragging {
            ToolInput::DragEnd {
                start: active.start,
                position,
                modifiers,
            }
        } else {
            ToolInput::Click {
                position,
                modifiers,
                click_count: self.last_press.map_or(1, |last| last.count),
            }
        };
        vec![Gesture::Tool(input)]
    }

    /// The browser cancelled a pointer: ends its gesture as cancelled.
    pub(crate) fn cancel(&mut self, pointer_id: u32) -> Vec<Gesture> {
        let Some(active) = self.active.filter(|active| active.pointer_id == pointer_id) else {
            return Vec::new();
        };
        self.active = None;
        self.last_press = None;
        if active.abandoned {
            Vec::new()
        } else {
            vec![Gesture::Cancelled]
        }
    }

    /// The pointer left the canvas: ends hover (FR-10).
    pub(crate) fn leave(&mut self) -> Vec<Gesture> {
        if self.active.is_none() && std::mem::take(&mut self.hovering) {
            vec![Gesture::Tool(ToolInput::Leave)]
        } else {
            Vec::new()
        }
    }

    /// Modifiers changed by a key or focus loss: reported at once during a
    /// gesture or hover (FR-11).
    pub(crate) fn set_modifiers(&mut self, modifiers: Modifiers) -> Vec<Gesture> {
        if modifiers == self.modifiers {
            return Vec::new();
        }
        self.modifiers = modifiers;
        if self.in_gesture() || self.hovering {
            vec![Gesture::Tool(ToolInput::Modifiers { modifiers })]
        } else {
            Vec::new()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHIFT: Modifiers = Modifiers {
        shift: true,
        alt: false,
        command: false,
    };

    fn none() -> Modifiers {
        Modifiers::default()
    }

    fn press_with(
        g: &mut Gestures,
        id: u32,
        x: f64,
        button: PointerButton,
        kind: PointerType,
        time: Option<f64>,
    ) -> Vec<Gesture> {
        g.down(Press {
            pointer_id: id,
            position: Point::new(x, 0.0),
            button,
            modifiers: none(),
            pointer_type: kind,
            pressure: 0.5,
            time,
        })
    }

    fn press(g: &mut Gestures, id: u32, x: f64, kind: PointerType, time: f64) -> Vec<Gesture> {
        press_with(g, id, x, PointerButton::Primary, kind, Some(time))
    }

    fn kinds(events: &[Gesture]) -> Vec<&'static str> {
        events
            .iter()
            .map(|event| match event {
                Gesture::Cancelled => "Cancelled",
                Gesture::Tool(input) => match input {
                    ToolInput::Hover { .. } => "Hover",
                    ToolInput::Leave => "Leave",
                    ToolInput::Press { .. } => "Press",
                    ToolInput::DragStart { .. } => "DragStart",
                    ToolInput::Drag { .. } => "Drag",
                    ToolInput::DragEnd { .. } => "DragEnd",
                    ToolInput::Click { .. } => "Click",
                    ToolInput::Modifiers { .. } => "Modifiers",
                    ToolInput::Key { .. } => "Key",
                },
            })
            .collect()
    }

    fn count(events: &[Gesture]) -> u32 {
        match events {
            [Gesture::Tool(ToolInput::Press { click_count, .. })] => *click_count,
            _ => 0,
        }
    }

    #[test]
    fn t1_mouse_and_pen_drag_past_four_pixels() {
        for kind in [PointerType::Mouse, PointerType::Pen] {
            let mut g = Gestures::default();
            assert_eq!(kinds(&press(&mut g, 1, 0.0, kind, 0.0)), ["Press"]);
            assert!(g.moved(1, Point::new(4.0, 0.0), none(), vec![]).is_empty());
            let start = g.moved(1, Point::new(4.1, 0.0), none(), vec![]);
            assert_eq!(
                start,
                [Gesture::Tool(ToolInput::DragStart {
                    start: Point::ORIGIN,
                    position: Point::new(4.1, 0.0),
                    modifiers: none(),
                })]
            );
            assert_eq!(
                kinds(&g.moved(1, Point::new(1.0, 0.0), none(), vec![])),
                ["Drag"]
            );
            assert_eq!(kinds(&g.up(1, Point::new(1.0, 0.0), none())), ["DragEnd"]);
            assert!(!g.in_gesture());
        }
    }

    #[test]
    fn t1_touch_drags_past_eight_pixels() {
        let mut g = Gestures::default();
        press(&mut g, 1, 0.0, PointerType::Touch, 0.0);
        assert!(g.moved(1, Point::new(0.0, 8.0), none(), vec![]).is_empty());
        assert_eq!(
            kinds(&g.moved(1, Point::new(0.0, 8.5), none(), vec![])),
            ["DragStart"]
        );
    }

    #[test]
    fn t1_release_before_the_threshold_is_a_click() {
        let mut g = Gestures::default();
        press(&mut g, 1, 0.0, PointerType::Mouse, 0.0);
        g.moved(1, Point::new(3.0, 0.0), none(), vec![]);
        assert_eq!(
            g.up(1, Point::new(3.0, 0.0), none()),
            [Gesture::Tool(ToolInput::Click {
                position: Point::new(3.0, 0.0),
                modifiers: none(),
                click_count: 1,
            })]
        );
    }

    #[test]
    fn t1_click_series_by_time_distance_and_button() {
        let mut g = Gestures::default();
        assert_eq!(
            count(&press(&mut g, 1, 0.0, PointerType::Mouse, 1_000.0)),
            1
        );
        g.up(1, Point::ORIGIN, none());
        assert_eq!(
            count(&press(&mut g, 1, 3.0, PointerType::Mouse, 1_400.0)),
            2
        );
        let click = g.up(1, Point::new(3.0, 0.0), none());
        assert!(matches!(
            click.as_slice(),
            [Gesture::Tool(ToolInput::Click { click_count: 2, .. })]
        ));
        assert_eq!(
            count(&press(&mut g, 1, 3.0, PointerType::Mouse, 1_900.0)),
            3
        );
        g.up(1, Point::ORIGIN, none());
        // Too late.
        assert_eq!(
            count(&press(&mut g, 1, 3.0, PointerType::Mouse, 2_401.0)),
            1
        );
        g.up(1, Point::ORIGIN, none());
        // Too far.
        assert_eq!(
            count(&press(&mut g, 1, 7.1, PointerType::Mouse, 2_500.0)),
            1
        );
        g.up(1, Point::ORIGIN, none());
        // Another button.
        let middle = press_with(
            &mut g,
            1,
            7.1,
            PointerButton::Middle,
            PointerType::Mouse,
            Some(2_600.0),
        );
        assert_eq!(count(&middle), 1);
        g.up(1, Point::ORIGIN, none());
        // No time: never a series.
        let untimed = press_with(
            &mut g,
            1,
            7.1,
            PointerButton::Middle,
            PointerType::Mouse,
            None,
        );
        assert_eq!(count(&untimed), 1);
    }

    #[test]
    fn t1_one_gesture_pointer_at_a_time() {
        let mut g = Gestures::default();
        press(&mut g, 1, 0.0, PointerType::Mouse, 0.0);
        assert!(press(&mut g, 2, 50.0, PointerType::Pen, 1.0).is_empty());
        assert!(g.moved(2, Point::new(90.0, 0.0), none(), vec![]).is_empty());
        assert!(g.up(2, Point::new(90.0, 0.0), none()).is_empty());
        assert!(g.cancel(2).is_empty());
        assert!(g.in_gesture());
        assert_eq!(kinds(&g.up(1, Point::ORIGIN, none())), ["Click"]);
    }

    #[test]
    fn t1_secondary_and_other_buttons_start_no_gesture() {
        let mut g = Gestures::default();
        for button in [PointerButton::Secondary, PointerButton::Other] {
            let events = press_with(&mut g, 1, 0.0, button, PointerType::Mouse, Some(0.0));
            assert!(events.is_empty());
            assert!(!g.in_gesture());
            // Its moves are hover.
            assert_eq!(
                kinds(&g.moved(1, Point::new(9.0, 0.0), none(), vec![])),
                ["Hover"]
            );
        }
    }

    #[test]
    fn t1_hover_and_leave() {
        let mut g = Gestures::default();
        assert!(g.leave().is_empty());
        assert_eq!(
            kinds(&g.moved(1, Point::new(1.0, 1.0), none(), vec![])),
            ["Hover"]
        );
        assert_eq!(kinds(&g.leave()), ["Leave"]);
        assert!(g.leave().is_empty());
    }

    #[test]
    fn t1_cancel_and_abandon_end_the_gesture() {
        let mut g = Gestures::default();
        press(&mut g, 1, 0.0, PointerType::Mouse, 0.0);
        assert_eq!(g.cancel(1), [Gesture::Cancelled]);
        assert!(!g.in_gesture());

        press(&mut g, 1, 0.0, PointerType::Mouse, 10.0);
        g.abandon();
        assert!(!g.in_gesture());
        assert!(g.pointer_down());
        assert!(g.moved(1, Point::new(40.0, 0.0), none(), vec![]).is_empty());
        assert!(g.up(1, Point::new(40.0, 0.0), none()).is_empty());
        assert!(!g.pointer_down());
        assert_eq!(
            kinds(&press(&mut g, 1, 0.0, PointerType::Mouse, 2_000.0)),
            ["Press"]
        );
    }

    #[test]
    fn t7_modifier_changes_reach_the_tool_during_gestures_and_hover() {
        let mut g = Gestures::default();
        // Neither gesture nor hover: tracked only.
        assert!(g.set_modifiers(SHIFT).is_empty());
        assert!(g.set_modifiers(none()).is_empty());
        g.moved(1, Point::ORIGIN, none(), vec![]);
        assert_eq!(
            g.set_modifiers(SHIFT),
            [Gesture::Tool(ToolInput::Modifiers { modifiers: SHIFT })]
        );
        assert!(g.set_modifiers(SHIFT).is_empty());
        // A press reports its own modifiers (none here).
        press(&mut g, 1, 0.0, PointerType::Mouse, 0.0);
        assert_eq!(kinds(&g.set_modifiers(SHIFT)), ["Modifiers"]);
    }

    #[test]
    fn t1_drag_carries_coalesced_positions() {
        let mut g = Gestures::default();
        press(&mut g, 1, 0.0, PointerType::Mouse, 0.0);
        g.moved(1, Point::new(10.0, 0.0), none(), vec![]);
        let events = g.moved(1, Point::new(12.0, 0.0), SHIFT, vec![Point::new(11.0, 0.0)]);
        assert_eq!(
            events,
            [Gesture::Tool(ToolInput::Drag {
                start: Point::ORIGIN,
                position: Point::new(12.0, 0.0),
                coalesced: vec![Point::new(11.0, 0.0)],
                modifiers: SHIFT,
            })]
        );
    }
}
