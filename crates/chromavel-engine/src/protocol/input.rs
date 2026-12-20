//! Tool input on the wire (SPEC-EDT-003 sections 6 and 7): the parts of pointer
//! and key events, the cursor and the `Tool` view model.

use serde::{Deserialize, Serialize};

/// Modifier keys held during an input event. Absent fields are `false`.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Modifiers {
    /// Shift.
    #[serde(skip_serializing_if = "is_false")]
    #[cfg_attr(test, ts(as = "Option<bool>", optional))]
    pub shift: bool,
    /// Alt (Option on Apple platforms).
    #[serde(skip_serializing_if = "is_false")]
    #[cfg_attr(test, ts(as = "Option<bool>", optional))]
    pub alt: bool,
    /// The platform's command modifier: Ctrl, or Cmd on Apple platforms.
    #[serde(rename = "mod", skip_serializing_if = "is_false")]
    #[cfg_attr(test, ts(as = "Option<bool>", optional))]
    pub command: bool,
}

#[allow(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde's skip_serializing_if passes a reference"
)]
fn is_false(value: &bool) -> bool {
    !*value
}

/// The button a pointer event is about.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PointerButton {
    /// The main button: left mouse button, pen tip, touch contact.
    Primary,
    /// The middle button or wheel press.
    Middle,
    /// The secondary button: right mouse button, pen barrel button.
    Secondary,
    /// Any other button.
    Other,
}

/// The kind of device a pointer event comes from.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PointerType {
    /// A mouse or trackpad.
    Mouse,
    /// A pen or stylus.
    Pen,
    /// A touch contact.
    Touch,
}

/// The pointer's cursor over the canvas; serialized as the CSS cursor name.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Cursor {
    /// The arrow.
    #[default]
    Default,
    /// A pointing hand.
    Pointer,
    /// An open hand.
    Grab,
    /// A closed hand.
    Grabbing,
    /// A crosshair.
    Crosshair,
    /// Four arrows.
    Move,
    /// A text caret.
    Text,
    /// A forbidden sign.
    NotAllowed,
    /// A vertical double arrow (SPEC-EDT-002 FR-21).
    NsResize,
    /// A horizontal double arrow.
    EwResize,
    /// A double arrow from bottom left to top right.
    NeswResize,
    /// A double arrow from top left to bottom right.
    NwseResize,
    /// Rotation (SPEC-EDT-002 FR-28); not a CSS name: the UI draws it.
    Rotate,
}

/// The `Tool` view model (SPEC-EDT-003 section 6).
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolState {
    /// The registered tools' IDs, in registration order.
    pub tools: Vec<String>,
    /// The active tool.
    pub active: String,
    /// The tool in charge: the temporary tool while one applies, else `active`.
    pub current: String,
    /// The cursor over the canvas.
    pub cursor: Cursor,
    /// What a gesture in progress reports next to the pointer (SPEC-EDT-002
    /// FR-31); absent outside gestures.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub readout: Option<Readout>,
    /// The tool lock (SPEC-EDT-004 FR-7): creation tools stay active after
    /// creating.
    #[serde(default)]
    pub locked: bool,
    /// The text being edited, for the text-input proxy (SPEC-TYP-002 FR-26);
    /// absent outside editing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub text_input: Option<Box<TextInputState>>,
}

/// What the text-input proxy mirrors while a text node is edited
/// (SPEC-TYP-002 FR-26). Offsets are UTF-16 code units, as the DOM counts.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextInputState {
    /// The edited node.
    pub node: chromavel_core::NodeId,
    /// Its name, for the proxy's label.
    pub name: String,
    /// Its content.
    pub content: String,
    /// Where the selection started.
    pub anchor: u32,
    /// Where it ends: the caret.
    pub focus: u32,
    /// The input method's preedit text, `[start, end)`, while composing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub composition: Option<[u32; 2]>,
    /// The caret's bounds `[x, y, width, height]`, in canvas CSS px.
    pub caret: [f64; 4],
}

/// The unit of a text deletion (SPEC-TYP-002 FR-13).
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TextUnit {
    /// One grapheme cluster.
    Grapheme,
    /// To the word boundary.
    Word,
    /// To the edge of the visual line.
    Line,
}

/// The readout of a transform gesture (SPEC-EDT-002 FR-31), drawn by the UI.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Readout {
    /// What `value` holds.
    pub kind: ReadoutKind,
    /// `move`: the page-space delta; `size`: the selection box's width and
    /// height; `angle`: its rotation in degrees, clockwise, and 0; `length`:
    /// a drawn line's length and its angle in degrees, clockwise; `guide`: a
    /// dragged guide's position in page units, and 0.
    pub value: [f64; 2],
    /// The pointer, in canvas CSS pixels.
    pub at: [f64; 2],
}

/// What a [`Readout`] shows.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ReadoutKind {
    /// Moving.
    Move,
    /// Resizing.
    Size,
    /// Rotating.
    Angle,
    /// Drawing a line (SPEC-EDT-004 FR-12).
    Length,
    /// Dragging a guide (SPEC-EDT-011 FR-29).
    Guide,
}
