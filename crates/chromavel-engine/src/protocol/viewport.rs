//! Viewport messages on the wire (SPEC-EDT-001 sections 6 and 7): the parameters of
//! the viewport commands, the normalized input events and the `Viewport` view model.

use chromavel_core::NodeId;
use serde::{Deserialize, Serialize};

use super::ViewRect;

/// Direction of `ZoomStep`.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ZoomDirection {
    /// The next larger stop.
    In,
    /// The next smaller stop.
    Out,
}

/// What `ZoomToFit` frames (SPEC-EDT-001 FR-7).
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum FitTarget {
    /// An artboard of the first page; absent: the artboard holding the first
    /// selected node, else the first artboard.
    Artboard {
        /// The artboard.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        id: Option<NodeId>,
    },
    /// The selection's bounds, capped at 100% on the first invocation.
    Selection,
    /// Everything on the first page.
    All,
}

/// How a wheel delta is measured.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WheelUnit {
    /// CSS pixels (trackpads).
    Pixels,
    /// Lines (mouse-wheel notches are 3 lines).
    Lines,
}

/// A normalized input event from the canvas host (SPEC-EDT-001 section 7).
/// Positions are CSS pixels from the canvas's top-left corner.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all_fields = "camelCase")]
pub enum InputEvent {
    /// A wheel or two-finger scroll: zooms with `zoomModifier`, pans otherwise.
    Wheel {
        /// The scroll amount, positive right and down.
        delta: [f64; 2],
        /// The unit of `delta`.
        unit: WheelUnit,
        /// The pointer.
        position: [f64; 2],
        /// Ctrl, or Cmd on macOS, was held (or the browser reports a pinch as a wheel).
        zoom_modifier: bool,
        /// Shift was held: a vertical-only delta pans horizontally.
        shift: bool,
    },
    /// A pinch: zooms by `scale` relative to the previous event about `center`.
    Pinch {
        /// The zoom factor since the previous pinch event.
        scale: f64,
        /// The gesture's center.
        center: [f64; 2],
    },
    /// A pan drag's movement: the page moves by `delta`.
    Pan {
        /// The movement.
        delta: [f64; 2],
    },
}

/// The `Viewport` view model.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ViewportState {
    /// CSS pixels per page unit.
    pub zoom: f64,
    /// Page point at the canvas's top-left corner.
    pub origin: [f64; 2],
    /// The page rectangle the canvas shows.
    pub visible: ViewRect,
    /// CSS pixels; `[0, 0]` before the first `SetCanvasSize`.
    pub canvas_size: [f64; 2],
}

impl Default for ViewportState {
    fn default() -> Self {
        Self {
            zoom: 1.0,
            origin: [0.0, 0.0],
            visible: ViewRect {
                x: 0.0,
                y: 0.0,
                width: 0.0,
                height: 0.0,
            },
            canvas_size: [0.0, 0.0],
        }
    }
}

/// How a drawn frame ended ([`super::EngineEvent::FrameStats`]).
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DrawnFrame {
    /// Everything drawn with final content.
    Complete,
    /// Some content pending; another frame follows.
    Refining,
}
