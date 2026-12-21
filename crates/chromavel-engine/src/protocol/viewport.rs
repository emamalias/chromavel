//! Viewport messages on the wire (SPEC-EDT-001 sections 6 and 7): the parameters of
//! the viewport commands, the normalized input events (with the pointer and key events
//! of SPEC-EDT-003) and the `Viewport` view model.

use chromavel_core::NodeId;
use serde::{Deserialize, Serialize};

use super::ViewRect;
use super::input::{Modifiers, PointerButton, PointerType};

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
    /// An artboard of the active page; absent: the artboard holding the first
    /// selected node, else the first artboard.
    Artboard {
        /// The artboard.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        id: Option<NodeId>,
    },
    /// The selection's bounds, capped at 100% on the first invocation.
    Selection,
    /// Everything on the active page.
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

/// A normalized input event from the canvas host (SPEC-EDT-001 section 7,
/// SPEC-EDT-003 section 7). Positions are CSS pixels from the canvas's top-left
/// corner.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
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
    /// A two-finger touch pan's movement: the page moves by `delta`.
    Pan {
        /// The movement.
        delta: [f64; 2],
    },
    /// A pointer pressed a button (SPEC-EDT-003 FR-1).
    PointerDown {
        /// The browser's pointer ID.
        pointer_id: u32,
        /// The pointer.
        position: [f64; 2],
        /// The button pressed.
        button: PointerButton,
        /// The buttons held after the press, as the browser's bit mask.
        buttons: u16,
        /// Modifier keys.
        #[serde(default)]
        #[cfg_attr(test, ts(as = "Option<Modifiers>", optional))]
        modifiers: Modifiers,
        /// The device.
        pointer_type: PointerType,
        /// 0 – 1; absent: 0.5.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        pressure: Option<f64>,
        /// The press began on the ruler that creates guides of this axis
        /// (SPEC-EDT-011 FR-26); absent for presses on the canvas.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        ruler: Option<chromavel_core::GuideAxis>,
    },
    /// A pointer moved.
    PointerMove {
        /// The browser's pointer ID.
        pointer_id: u32,
        /// The pointer.
        position: [f64; 2],
        /// The buttons held, as the browser's bit mask.
        buttons: u16,
        /// Modifier keys.
        #[serde(default)]
        #[cfg_attr(test, ts(as = "Option<Modifiers>", optional))]
        modifiers: Modifiers,
        /// The device.
        pointer_type: PointerType,
        /// 0 – 1; absent: 0.5.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        pressure: Option<f64>,
        /// Earlier positions folded into this event, oldest first.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[cfg_attr(test, ts(as = "Option<Vec<[f64; 2]>>", optional))]
        coalesced: Vec<[f64; 2]>,
    },
    /// A pointer released a button.
    PointerUp {
        /// The browser's pointer ID.
        pointer_id: u32,
        /// The pointer.
        position: [f64; 2],
        /// The button released.
        button: PointerButton,
        /// The buttons still held, as the browser's bit mask.
        buttons: u16,
        /// Modifier keys.
        #[serde(default)]
        #[cfg_attr(test, ts(as = "Option<Modifiers>", optional))]
        modifiers: Modifiers,
        /// The device.
        pointer_type: PointerType,
    },
    /// The browser cancelled the pointer, or capture was lost while it was down.
    PointerCancel {
        /// The browser's pointer ID.
        pointer_id: u32,
    },
    /// A pointer with no button held left the canvas.
    PointerLeave {
        /// The browser's pointer ID.
        pointer_id: u32,
    },
    /// A key was pressed (SPEC-EDT-003 FR-4).
    KeyDown {
        /// `KeyboardEvent.key`.
        key: String,
        /// `KeyboardEvent.code`.
        code: String,
        /// Modifier keys, after the press.
        #[serde(default)]
        #[cfg_attr(test, ts(as = "Option<Modifiers>", optional))]
        modifiers: Modifiers,
        /// An auto-repeat of a held key.
        #[serde(default)]
        #[cfg_attr(test, ts(as = "Option<bool>", optional))]
        repeat: bool,
    },
    /// A key was released.
    KeyUp {
        /// `KeyboardEvent.key`.
        key: String,
        /// `KeyboardEvent.code`.
        code: String,
        /// Modifier keys, after the release.
        #[serde(default)]
        #[cfg_attr(test, ts(as = "Option<Modifiers>", optional))]
        modifiers: Modifiers,
    },
    /// The window lost focus: every held key counts as released (FR-5).
    Blur,
    /// Text typed or pasted into the text-input proxy (SPEC-TYP-002 FR-11):
    /// replaces the selection.
    TextInput {
        /// The text; `\n` is a line break.
        text: String,
    },
    /// A deletion from the text-input proxy (SPEC-TYP-002 FR-13).
    TextDelete {
        /// What to delete when the selection is empty.
        unit: crate::protocol::TextUnit,
        /// Toward the end of the text.
        forward: bool,
    },
    /// The input method's preedit text changed (SPEC-TYP-002 FR-19).
    Composition {
        /// The whole preedit text.
        text: String,
    },
    /// The input method committed or cancelled (empty `text`) its composition
    /// (SPEC-TYP-002 FR-20).
    CompositionEnd {
        /// The committed text.
        text: String,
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
