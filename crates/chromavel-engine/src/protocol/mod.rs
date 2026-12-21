//! Bridge protocol: the messages a host exchanges with the engine (SPEC-ENG-003).
//!
//! The types here are the single definition of the wire format; TypeScript types
//! are generated from them. They are encoded with `serde`, so any host can carry
//! them: `chromavel-wasm` converts them to structured-clone-compatible JavaScript
//! values, native tests use JSON. [`Bridge`] answers them.
//!
//! M1.3 implemented the handshake, [`Query::GetEngineInfo`], `dispose` and the
//! panic test hook; M2.3 adds the session's commands and queries. A command or
//! query this build does not know is rejected with [`codes::UNKNOWN_COMMAND`].
//!
//! Document data (paints, IDs and, later, nodes and patches) is carried in its
//! op format encoding from `chromavel-core` (SPEC-ENG-003 section 5).

mod adjust;
mod aids;
mod bridge;
mod export;
mod host;
mod input;
mod pages;
mod params;
mod project;
mod view_model;
mod viewport;

use std::collections::BTreeMap;

use chromavel_core::{
    Affine, BlendMode, Color, ExtensionMap, Node, NodeId, NodeKind, Paint, ParentRef, PropPatch,
};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

pub use adjust::{AdjustmentInfo, AdjustmentRef};
pub use aids::{
    GuideInfo, GuidesState, RulerScale, RulersState, Unit, ViewOptions, ViewOptionsPatch,
    ViewOptionsState,
};
pub use bridge::Bridge;
pub use export::{ExportRequest, ExportTarget, Exported, ExporterInfo, TaskStage};
pub use host::{DecodedPixels, HostReply, HostRequest, HostRequestId, ImportedAsset, Job};
pub use input::{
    Cursor, Modifiers, PointerButton, PointerType, Readout, ReadoutKind, TextInputState, TextUnit,
    ToolState,
};
pub use pages::{ArtboardLabel, ArtboardLabelsState, Direction, PageRow, PagesState};
pub use params::{ParamKind, ParamSchema, ParamSpec, ParamUnit, ParamValue};
pub use project::{DocumentSummary, NewDocumentParams, RewriteParams};
pub use view_model::{
    ArrangeState, ArtboardInfo, DocumentInfo, HistoryView, LayerRow, NodeKindTag, PageInfo,
    SelectionState, ViewModelKind, ViewModelPatch, ViewRect,
};
pub use viewport::{DrawnFrame, FitTarget, InputEvent, ViewportState, WheelUnit, ZoomDirection};

/// Version of the protocol. Increases on any incompatible change to the envelope or
/// an existing message; additive variants and defaulted fields do not change it.
pub const PROTOCOL_VERSION: u32 = 1;

/// Correlates a request with its result. Chosen by the client, echoed by the engine.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RequestId(pub u32);

/// A message from the host to the engine.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ToEngine {
    /// First message: starts the session. Answered by [`FromEngine::Ready`], or by
    /// [`FromEngine::Fatal`] on a protocol mismatch.
    Init {
        /// The client's [`PROTOCOL_VERSION`].
        protocol: u32,
        /// Session settings.
        config: SessionConfig,
    },
    /// User intent; answered by exactly one [`FromEngine::Result`].
    Command {
        /// Correlation ID.
        id: RequestId,
        /// The command.
        command: Box<Command>,
    },
    /// A read-only question; answered by exactly one [`FromEngine::Result`].
    Query {
        /// Correlation ID.
        id: RequestId,
        /// The query.
        query: Query,
    },
    /// The host's answer to a [`FromEngine::HostRequest`].
    HostReply {
        /// The request's ID.
        id: HostRequestId,
        /// The answer.
        reply: HostReply,
    },
    /// A normalized input event from the canvas host (SPEC-EDT-001); no reply.
    Input {
        /// The event.
        event: InputEvent,
        /// The event's time on the host clock ([`crate::session::Host::now_ms`]),
        /// for latency statistics.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        time: Option<f64>,
    },
    /// Ends the session. Later requests are rejected with [`codes::SESSION_POISONED`].
    Dispose,
}

/// Session settings sent with [`ToEngine::Init`]. Missing fields take their defaults,
/// so fields can be added without changing [`PROTOCOL_VERSION`].
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SessionConfig {
    /// BCP 47 language tag, for engine-side formatting only; the engine never sends display text.
    pub locale: String,
    /// Development build: enables test hooks when they are compiled in.
    pub debug: bool,
    /// Every document-changing command fails with [`codes::READ_ONLY`] (FR-12).
    pub read_only: bool,
    /// The host runs on an Apple platform, whose text-editing keys differ
    /// (SPEC-TYP-002 FR-15). Absent: false.
    #[cfg_attr(test, ts(optional, as = "Option<bool>"))]
    pub apple_platform: bool,
}

impl Default for SessionConfig {
    fn default() -> Self {
        Self {
            locale: "en".to_owned(),
            debug: false,
            read_only: false,
            apple_platform: false,
        }
    }
}

/// Commands (SPEC-ENG-003 section 7, "Initial commands").
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all_fields = "camelCase")]
#[non_exhaustive]
pub enum Command {
    /// Replaces the session's document with a new one: one page holding one
    /// artboard at the origin. Clears history.
    NewDocument {
        /// Document name.
        name: String,
        /// Name of the page.
        page_name: String,
        /// Base name of the artboard, numbered by the engine (FR-13).
        artboard_name: String,
        /// Width and height of the artboard; positive.
        artboard_size: [f64; 2],
        /// Background paint; `null` is transparent. Absent: white.
        #[serde(default = "white")]
        #[cfg_attr(test, ts(optional = nullable))]
        background: Option<Paint>,
    },
    /// Inserts a node with a fresh ID and selects it.
    InsertNode {
        /// The node; its `name` is a base name, numbered by the engine (FR-13).
        node: NewNode,
        /// Where to insert it.
        parent: ParentRef,
        /// Position in the parent's child list; absent: the front (the end).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        index: Option<u32>,
    },
    /// Removes the nodes with their subtrees and clears the selection.
    DeleteNodes {
        /// The nodes; absent: the selection.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        ids: Option<Vec<NodeId>>,
    },
    /// Applies the same patch to each node.
    SetProps {
        /// The nodes; absent: the selection.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        ids: Option<Vec<NodeId>>,
        /// The properties to set, in op format.
        patch: PropPatch,
    },
    /// Moves nodes in the tree.
    Reorder {
        /// The nodes; absent: the selection.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        ids: Option<Vec<NodeId>>,
        /// Where to.
        to: ReorderTarget,
    },
    /// Wraps the nodes in a new group, which becomes the selection.
    Group {
        /// The nodes; absent: the selection.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        ids: Option<Vec<NodeId>>,
        /// Base name of the group, numbered by the engine (FR-13).
        name: String,
    },
    /// Replaces each group by its children, which become the selection.
    Ungroup {
        /// The groups; absent: the selection.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        ids: Option<Vec<NodeId>>,
    },
    /// Copies each subtree with new IDs directly in front of its original; the
    /// copies become the selection.
    Duplicate {
        /// The nodes; absent: the selection.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        ids: Option<Vec<NodeId>>,
    },
    /// Moves the selection's transformable nodes by a page-space delta
    /// (SPEC-EDT-002 FR-30).
    MoveBy {
        /// `[x, y]` in page units; finite.
        delta: [f64; 2],
    },
    /// Resizes the selection box to `size` about `anchor` (FR-30).
    ResizeTo {
        /// `[width, height]` in page units; positive.
        size: [f64; 2],
        /// The point of the box that stays; absent: the top left corner.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        anchor: Option<BoxAnchor>,
    },
    /// Scales the selection box by `scale` about `anchor` (FR-30).
    ResizeBy {
        /// `[sx, sy]`; non-zero, a negative factor flips.
        scale: [f64; 2],
        /// The point of the box that stays; absent: the top left corner.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        anchor: Option<BoxAnchor>,
    },
    /// Rotates the selection (FR-30).
    RotateBy {
        /// Degrees, clockwise on screen.
        angle: f64,
        /// Page point; absent: the selection box's center.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        center: Option<[f64; 2]>,
    },
    /// Mirrors the selection in page space about the selection box's center
    /// (FR-30).
    Flip {
        /// Which way.
        axis: FlipAxis,
    },
    /// Aligns the selection's movers (SPEC-EDT-007 FR-7): one line of each
    /// mover's bounds meets the same line of the reference.
    Align {
        /// Which line.
        alignment: Alignment,
    },
    /// Spaces the selection's movers equally along an axis (SPEC-EDT-007
    /// FR-11).
    Distribute {
        /// Along which axis.
        axis: DistributeAxis,
    },
    /// Sets one node's box (FR-22, FR-30), for the properties panel. Each
    /// field is optional; rotation applies first, then size, then position.
    SetTransform {
        /// The node.
        id: NodeId,
        /// The page point of the box's top left corner.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        position: Option<[f64; 2]>,
        /// `[width, height]`; positive.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        size: Option<[f64; 2]>,
        /// Degrees, clockwise on screen.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        rotation: Option<f64>,
    },
    /// Gives every target the value of one parameter (SPEC-EDT-006 section
    /// 7): the nodes of `ids` (absent: the selection) that the parameter's set
    /// applies to. With `interaction`, replaces that client interaction's
    /// preview instead of recording a step.
    SetParam {
        /// The nodes; absent: the selection.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        ids: Option<Vec<NodeId>>,
        /// The parameter's ID.
        param: String,
        /// Its new value.
        value: ParamValue,
        /// The active client interaction whose preview this replaces.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        interaction: Option<u32>,
    },
    /// Inserts a new instance of the registered `adjustment` into each
    /// target image's stack (SPEC-IMG-001 section 7). Undoable.
    AddAdjustment {
        /// The nodes; absent: the selection.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        ids: Option<Vec<NodeId>>,
        /// The adjustment's ID.
        adjustment: String,
        /// The position, clamped to the stack's length; absent: the end.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        index: Option<u32>,
        /// Parameter values by name; absent parameters take their defaults.
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        #[cfg_attr(test, ts(as = "Option<BTreeMap<String, ParamValue>>", optional))]
        params: BTreeMap<String, ParamValue>,
        /// Whether it applies; absent: true.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        enabled: Option<bool>,
    },
    /// Removes the addressed instance from each target image's stack. Undoable.
    RemoveAdjustment {
        /// The nodes; absent: the selection.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        ids: Option<Vec<NodeId>>,
        /// The instance.
        at: AdjustmentRef,
    },
    /// Moves the instance at `from` to `to` (clamped) in each target image's
    /// stack. Undoable.
    ReorderAdjustment {
        /// The nodes; absent: the selection.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        ids: Option<Vec<NodeId>>,
        /// The instance's position.
        from: u32,
        /// Its new position.
        to: u32,
    },
    /// Sets parameters of the addressed instance and keeps its others; by
    /// ID, an image without such an instance gets one appended. With
    /// `interaction`, replaces that client interaction's preview instead of
    /// recording a step (SPEC-IMG-001 FR-13).
    SetAdjustmentParams {
        /// The nodes; absent: the selection.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        ids: Option<Vec<NodeId>>,
        /// The instance.
        at: AdjustmentRef,
        /// Parameter values by name.
        params: BTreeMap<String, ParamValue>,
        /// The active client interaction whose preview this replaces.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        interaction: Option<u32>,
    },
    /// Turns the addressed instance on or off. Undoable.
    SetAdjustmentEnabled {
        /// The nodes; absent: the selection.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        ids: Option<Vec<NodeId>>,
        /// The instance.
        at: AdjustmentRef,
        /// Whether it applies.
        enabled: bool,
    },
    /// Removes every instance of `adjustment`, or with it absent every
    /// instance of a registered ID, from each target image. Undoable.
    ResetAdjustments {
        /// The nodes; absent: the selection.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        ids: Option<Vec<NodeId>>,
        /// The adjustment's ID; absent: every registered one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        adjustment: Option<String>,
    },
    /// Changes the selection; not a document change and not undoable.
    Select {
        /// The nodes; each must exist.
        ids: Vec<NodeId>,
        /// How they combine with the current selection.
        mode: SelectMode,
    },
    /// Selects every visible, unlocked node at the selection's scope on the
    /// shown page (SPEC-EDT-002 FR-13); not a document change.
    SelectAll,
    /// Starts an interaction, first committing the active one.
    BeginInteraction {
        /// Chosen by the client.
        interaction: u32,
    },
    /// Replaces the interaction's preview with `SetProps` of `patch`, resolved
    /// against the state at begin.
    UpdateInteraction {
        /// The active interaction.
        interaction: u32,
        /// The nodes; absent: the selection.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        ids: Option<Vec<NodeId>>,
        /// The properties to set, in op format.
        patch: PropPatch,
    },
    /// Ends the interaction with one history step holding its last preview.
    CommitInteraction {
        /// The active interaction.
        interaction: u32,
    },
    /// Ends the interaction, reverting its preview.
    CancelInteraction {
        /// The active interaction.
        interaction: u32,
    },
    /// Reverts the last undo step.
    Undo,
    /// Imports an image file (SPEC-AST-001 FR-9): stores the asset, then inserts an
    /// image node of its pixel size, scaled down to fit the artboard, and selects it;
    /// one undo step. Answered when the import job finishes.
    ImportImage {
        /// The file's bytes.
        #[serde(with = "serde_bytes")]
        #[cfg_attr(test, ts(type = "Uint8Array"))]
        bytes: Vec<u8>,
        /// The file name; the node is named after it without its extension.
        name: String,
        /// An artboard or group to insert into, at its top; absent: with a
        /// point (`at` or `canvas`), the target of SPEC-EDT-004 FR-2 and FR-3 at
        /// that point; without one, the current artboard, else the active page.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        target: Option<NodeId>,
        /// Page point of the image's center; absent: `canvas`, else the target
        /// artboard's center.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        at: Option<[f64; 2]>,
        /// Canvas CSS point of the image's center, used when `at` is absent;
        /// converted to a page point when the command is submitted
        /// (SPEC-EDT-004 section 5).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        canvas: Option<[f64; 2]>,
    },
    /// Reapplies the last undone step.
    Redo,
    /// Replaces a byte range of a text node's content (SPEC-TYP-001 section 7);
    /// one undo step. Both ends must be grapheme boundaries
    /// (`text.invalid_offset`).
    EditText {
        /// The text node.
        id: NodeId,
        /// The UTF-8 byte range `[start, end)` to replace.
        range: [u32; 2],
        /// The text to put in its place.
        insert: String,
    },
    /// Sets the document's name (SPEC-EDT-009 FR-13): one `SetDocumentProps`
    /// op, one undo step. The name is trimmed; an empty one, or one over
    /// 200 characters, fails with `document.invalid_name`; the same name
    /// records nothing.
    SetDocumentName {
        /// The new name.
        name: String,
    },
    /// Replaces the session's document with one read from `document.json`
    /// (SPEC-ENG-004): migrated, validated, with out-of-range cosmetic values
    /// clamped. Clears history and selection; not undoable; allowed in
    /// read-only sessions. Answered with the load report in
    /// `CommandOutcome::report`, which is also sent as a `format.load_report`
    /// notice when it is not clean. Fails with the `format.*` codes.
    LoadDocument {
        /// The bytes of `document.json`.
        #[serde(with = "serde_bytes")]
        #[cfg_attr(test, ts(type = "Uint8Array"))]
        bytes: Vec<u8>,
        /// Their format version; absent: the current one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        format_version: Option<u32>,
    },
    /// Registers the fonts in a file (SPEC-TYP-001 FR-1): editor state, not
    /// undoable, allowed in read-only sessions. Answered with the faces in
    /// `CommandOutcome::fonts`; text that asked for the family is laid out again.
    RegisterFont {
        /// The font file's bytes (TrueType, OpenType or a collection).
        #[serde(with = "serde_bytes")]
        #[cfg_attr(test, ts(type = "Uint8Array"))]
        bytes: Vec<u8>,
    },
    /// The canvas's size and pixel ratio (SPEC-EDT-001 FR-10): editor state.
    /// Keeps the page point at the canvas center; the first non-zero size
    /// applies a pending initial fit (FR-9).
    SetCanvasSize {
        /// CSS pixels.
        size: [f64; 2],
        /// Device pixels per CSS pixel.
        device_pixel_ratio: f64,
        /// The backing size in device pixels (TR-4).
        pixel_size: [u32; 2],
    },
    /// Multiplies the zoom by `factor` about `anchor` (SPEC-EDT-001 FR-3).
    ZoomBy {
        /// Positive.
        factor: f64,
        /// Screen point; absent: the canvas center.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        anchor: Option<[f64; 2]>,
    },
    /// Sets the zoom, clamped to 2% – 25,600%, about `anchor`.
    ZoomTo {
        /// CSS pixels per page unit; positive.
        zoom: f64,
        /// Screen point; absent: the canvas center.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        anchor: Option<[f64; 2]>,
    },
    /// Zooms to the next stop in `direction` (SPEC-EDT-001 FR-6).
    ZoomStep {
        /// In or out.
        direction: ZoomDirection,
        /// Screen point; absent: the canvas center.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        anchor: Option<[f64; 2]>,
    },
    /// Frames `target` with 48 CSS px padding (SPEC-EDT-001 FR-7).
    ZoomToFit {
        /// What to frame.
        target: FitTarget,
    },
    /// Moves the page by `delta` CSS pixels, within the pan limit (FR-8).
    PanBy {
        /// Screen-space movement.
        delta: [f64; 2],
    },
    /// The pasteboard color of the UI theme (SPEC-EDT-001 section 5): editor
    /// state, kept for renderers attached later.
    SetPasteboard {
        /// The color around artboards on the canvas.
        color: Color,
    },
    /// Makes a registered tool active (SPEC-EDT-003 FR-14): editor state, not
    /// undoable, allowed in read-only sessions. Interrupts a gesture in progress.
    SetTool {
        /// The tool's ID, such as `chromavel.tool.hand`.
        tool: String,
    },
    /// Sets the tool lock (SPEC-EDT-004 FR-7): editor state, not undoable,
    /// allowed in read-only sessions. While it is on, creation tools stay
    /// active after creating.
    SetToolLock {
        /// On or off.
        locked: bool,
    },
    /// Hold to compare (SPEC-IMG-001 FR-22): with `show_original`, the image
    /// nodes among the targets are drawn without their adjustments, replacing
    /// any earlier set; without, no node is and `ids` is ignored. Editor state:
    /// no transaction, no history step, not saved; allowed in read-only
    /// sessions and during an interaction. Fails with `session.no_document`,
    /// `session.nothing_selected`, the op error of a missing node, and
    /// `adjust.not_applicable` when no target is an image.
    SetComparePreview {
        /// The target nodes; absent for the selection.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        ids: Option<Vec<NodeId>>,
        /// Whether the originals are shown.
        show_original: bool,
    },
    /// Starts editing a text node (SPEC-TYP-002 FR-8): ends any other
    /// editing, commits the active interaction, selects the node. Editor state,
    /// not undoable. Fails with `text.not_editable` for a node that is not
    /// text, or is locked or hidden, and in read-only sessions.
    BeginTextEdit {
        /// The text node.
        id: NodeId,
        /// The UTF-8 byte range `[anchor, focus]` to select, snapped to
        /// grapheme boundaries; absent: all the content.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        range: Option<[u32; 2]>,
    },
    /// Ends text editing (SPEC-TYP-002 FR-9, FR-10): an empty node is
    /// removed. Nothing when not editing.
    EndTextEdit,
    /// Inserts clipboard content (SPEC-EDT-008 FR-8): a fragment's nodes with
    /// new IDs, or plain text as a text node; one undo step. Answered when its
    /// asset check finishes, so it is passed to `Session::submit`.
    Paste {
        /// What to insert.
        content: PasteContent,
        /// Where (FR-12 – FR-17).
        placement: PastePlacement,
    },
    /// Exports an artboard as an image file (SPEC-EXP-001 FR-9 – FR-25): a
    /// task answered with [`Exported`] in [`CommandOutcome::exported`] when it
    /// ends, so it is passed to `Session::submit`. Changes nothing in the
    /// document; its request ID names the task in `Progress` and `CancelTask`.
    Export {
        /// What to export, how large, and in which format.
        request: ExportRequest,
    },
    /// Ends the export task whose `Export` had request ID `task` (SPEC-EXP-001
    /// FR-9); succeeds and does nothing when no such task runs.
    CancelTask {
        /// The request ID of the `Export`.
        task: u32,
    },
    /// Sets the view options its patch names (SPEC-EDT-011 FR-1, FR-2):
    /// editor state, not undoable, allowed in read-only sessions and without a
    /// document; does not commit an active interaction. Fails with
    /// `view.invalid_option` for a value out of range, changing nothing.
    SetViewOptions {
        /// The options to change.
        options: ViewOptionsPatch,
    },
    /// Makes a page of the document the active page (SPEC-EDT-012 FR-4): the
    /// canvas shows it with the viewport it was left at, and the tools, the
    /// layers panel and the guides are its own. Ends a text edit, interrupts a
    /// gesture, commits an active interaction and clears the selection; naming
    /// the active page does nothing. Editor state, not undoable, allowed in
    /// read-only sessions. Fails with `page.not_found`.
    SetActivePage {
        /// The page.
        page: chromavel_core::PageId,
    },
    /// Inserts a page directly after the active page and makes it active
    /// (SPEC-EDT-012 FR-10), with one artboard like the current artboard when
    /// there is one, answered in [`CommandOutcome::created`]. Undoable. Fails
    /// with `page.limit`.
    AddPage {
        /// The page's base name, numbered over the document's pages.
        name: String,
        /// The artboard's base name, numbered as new nodes are.
        artboard_name: String,
    },
    /// Inserts a copy of a page directly after it and makes it active, at its
    /// source's viewport (FR-11); the copies of its top-level nodes are
    /// answered in [`CommandOutcome::created`]. Undoable. Fails with
    /// `page.not_found`, `page.limit` and `op.limit_exceeded`.
    DuplicatePage {
        /// The page; absent: the active page.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        page: Option<chromavel_core::PageId>,
        /// The copy's name.
        name: String,
    },
    /// Names a page (FR-12), without leading and trailing white space.
    /// Undoable. Fails with `page.not_found` and `page.invalid_name`.
    RenamePage {
        /// The page; absent: the active page.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        page: Option<chromavel_core::PageId>,
        /// The new name.
        name: String,
    },
    /// Removes a page with its nodes and guides (FR-13). Undoable. Fails with
    /// `page.not_found` and `page.last`.
    DeletePage {
        /// The page; absent: the active page.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        page: Option<chromavel_core::PageId>,
    },
    /// Moves a page in the page list (FR-14). Undoable. Fails with
    /// `page.not_found`.
    ReorderPage {
        /// The page; absent: the active page.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        page: Option<chromavel_core::PageId>,
        /// Its index in the list counted without it; past the end: the end.
        index: u32,
    },
    /// Adds an artboard to the active page at the free place, in front of the
    /// page's children, selects it and fits the viewport to it unless it is
    /// entirely visible (SPEC-EDT-012 FR-20). Undoable. Fails with
    /// `artboard.invalid_size`.
    AddArtboard {
        /// The artboard's base name, numbered as new nodes are.
        name: String,
        /// Width and height, each from 1 to 16,384.
        size: [f64; 2],
    },
    /// Selects the next or the previous visible artboard of the active page,
    /// wrapping round, and fits the viewport to it (SPEC-EDT-012 FR-24);
    /// nothing without one. Interrupts a gesture. Editor state, not undoable,
    /// allowed in read-only sessions.
    GoToArtboard {
        /// Which way.
        direction: Direction,
    },
    /// Adds a guide to the shown page, after the others, and turns the option
    /// `guides` on (SPEC-EDT-011 FR-21). Undoable. Fails with `guide.limit` and
    /// `guide.invalid`.
    AddGuide {
        /// Which line.
        axis: chromavel_core::GuideAxis,
        /// Page units; absent: the center of the visible page rectangle along
        /// the guide's axis of movement, rounded to a whole unit.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        position: Option<f64>,
    },
    /// Moves a guide of the shown page (FR-22). Undoable. Fails with
    /// `guide.not_found` and `guide.invalid`.
    SetGuide {
        /// The guide.
        id: chromavel_core::GuideId,
        /// Its new position in page units.
        position: f64,
    },
    /// Removes guides of the shown page (FR-22). Undoable. Fails with
    /// `guide.not_found`.
    RemoveGuides {
        /// The guides.
        ids: Vec<chromavel_core::GuideId>,
    },
    /// Removes every guide of the shown page (FR-22). Undoable.
    ClearGuides,
    /// A command this build does not know. Rejected with [`codes::UNKNOWN_COMMAND`].
    #[serde(other)]
    #[cfg_attr(test, ts(skip))]
    Unregistered,
}

/// What `Paste` inserts (SPEC-EDT-008 section 6).
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum PasteContent {
    /// A fragment's bytes, as `SerializeSelection` answered them; untrusted.
    Fragment {
        /// UTF-8 JSON.
        #[serde(with = "serde_bytes")]
        #[cfg_attr(test, ts(type = "Uint8Array"))]
        bytes: Vec<u8>,
    },
    /// Plain text from another application: one text node (FR-19).
    Text {
        /// The text.
        text: String,
    },
}

/// Where `Paste` puts its content (SPEC-EDT-008 FR-12 – FR-17).
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum PastePlacement {
    /// Back into the roots' own parents, offset for each repeat; else at the
    /// canvas's center (FR-14, FR-15).
    Auto,
    /// At the exact page positions of the copy (FR-16).
    InPlace,
    /// Centered at a canvas point (FR-17).
    At {
        /// CSS pixels from the canvas's top left corner, converted when the
        /// command is submitted.
        canvas: [f64; 2],
    },
}

/// How `Select` combines its nodes with the current selection.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SelectMode {
    /// The nodes become the selection.
    Replace,
    /// The nodes are added.
    Add,
    /// Each node is added if unselected, removed if selected.
    Toggle,
    /// The nodes are removed.
    Remove,
}

/// A point of the selection box that a resize keeps in place (SPEC-EDT-002
/// section 7).
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BoxAnchor {
    /// The top left corner.
    #[default]
    TopLeft,
    /// The middle of the top edge.
    Top,
    /// The top right corner.
    TopRight,
    /// The middle of the left edge.
    Left,
    /// The center.
    Center,
    /// The middle of the right edge.
    Right,
    /// The bottom left corner.
    BottomLeft,
    /// The middle of the bottom edge.
    Bottom,
    /// The bottom right corner.
    BottomRight,
}

impl BoxAnchor {
    /// The anchor in unit box coordinates, `(0, 0)` top left to `(1, 1)`.
    #[must_use]
    pub fn unit(self) -> [f64; 2] {
        match self {
            Self::TopLeft => [0.0, 0.0],
            Self::Top => [0.5, 0.0],
            Self::TopRight => [1.0, 0.0],
            Self::Left => [0.0, 0.5],
            Self::Center => [0.5, 0.5],
            Self::Right => [1.0, 0.5],
            Self::BottomLeft => [0.0, 1.0],
            Self::Bottom => [0.5, 1.0],
            Self::BottomRight => [1.0, 1.0],
        }
    }
}

/// Which way `Flip` mirrors.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FlipAxis {
    /// Left and right swap.
    Horizontal,
    /// Top and bottom swap.
    Vertical,
}

/// The line `Align` brings together (SPEC-EDT-007 FR-7).
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Alignment {
    /// The left edges.
    Left,
    /// The centers along x.
    HorizontalCenter,
    /// The right edges.
    Right,
    /// The top edges.
    Top,
    /// The centers along y.
    VerticalMiddle,
    /// The bottom edges.
    Bottom,
}

/// The axis `Distribute` spaces along (SPEC-EDT-007 FR-11).
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DistributeAxis {
    /// Along x.
    Horizontal,
    /// Along y.
    Vertical,
}

/// Where `Reorder` moves nodes (SPEC-ENG-003 section 7, `ReorderTarget`).
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ReorderTarget {
    /// To consecutive positions in `parent` from `index`, counted in the child
    /// list without the moved nodes; world transforms are kept.
    Into {
        /// The new parent.
        parent: ParentRef,
        /// The first position.
        index: u32,
    },
    /// One step in front of the nearest sibling that is not moved.
    Forward,
    /// One step behind the nearest sibling that is not moved.
    Backward,
    /// To the front of the parent.
    Front,
    /// To the back of the parent.
    Back,
}

/// The node of `InsertNode`: a node in op format without `id` and `parent`,
/// which the engine supplies. A container is inserted empty.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NewNode {
    /// Base name (FR-13).
    pub name: String,
    /// Local-to-parent transform `[a, b, c, d, e, f]`; absent: identity.
    #[serde(default = "identity", skip_serializing_if = "is_identity")]
    #[cfg_attr(test, ts(as = "Option<[f64; 6]>", optional))]
    pub transform: [f64; 6],
    /// Opacity in `0.0..=1.0`; absent: 1.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    #[cfg_attr(test, ts(as = "Option<f32>", optional))]
    pub opacity: f32,
    /// Blend mode; absent: normal.
    #[serde(default, skip_serializing_if = "is_normal")]
    #[cfg_attr(test, ts(as = "Option<BlendMode>", optional))]
    pub blend_mode: BlendMode,
    /// Visible flag; absent: visible.
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    #[cfg_attr(test, ts(as = "Option<bool>", optional))]
    pub visible: bool,
    /// Locked flag; absent: unlocked.
    #[serde(default, skip_serializing_if = "is_false")]
    #[cfg_attr(test, ts(as = "Option<bool>", optional))]
    pub locked: bool,
    /// The kind with its data.
    #[serde(flatten)]
    pub kind: NodeKind,
    /// Extension data.
    #[serde(default, skip_serializing_if = "ExtensionMap::is_empty")]
    #[cfg_attr(test, ts(as = "Option<ExtensionMap>", optional))]
    pub extensions: ExtensionMap,
}

impl NewNode {
    /// The transform as an [`Affine`].
    #[must_use]
    pub fn affine(&self) -> Affine {
        Affine::new(self.transform)
    }
}

const IDENTITY: [f64; 6] = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

fn identity() -> [f64; 6] {
    IDENTITY
}

#[allow(clippy::float_cmp, reason = "exactly the default value is omitted")]
fn is_identity(transform: &[f64; 6]) -> bool {
    *transform == IDENTITY
}

fn one() -> f32 {
    1.0
}

#[allow(clippy::float_cmp, reason = "exactly the default value is omitted")]
#[allow(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde passes a reference"
)]
fn is_one(value: &f32) -> bool {
    *value == 1.0
}

#[allow(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde passes a reference"
)]
fn is_normal(mode: &BlendMode) -> bool {
    *mode == BlendMode::Normal
}

fn yes() -> bool {
    true
}

#[allow(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde passes a reference"
)]
fn is_true(value: &bool) -> bool {
    *value
}

#[allow(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde passes a reference"
)]
fn is_false(value: &bool) -> bool {
    !*value
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "serde's `default` needs a function returning the field type"
)]
fn white() -> Option<Paint> {
    Some(Paint::Solid(Color::WHITE))
}

/// The answer to a successful command.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename = "CommandOutcome")]
pub struct CommandOutcome {
    /// Nodes the command created, in back-to-front document order (the
    /// copies of `Duplicate` in the order of their originals); usually empty.
    pub created: Vec<NodeId>,
    /// Faces `RegisterFont` registered; absent for other commands.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(test, ts(as = "Option<Vec<FontFace>>", optional))]
    pub fonts: Vec<FontFace>,
    /// What `LoadDocument` noticed; absent for other commands.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub report: Option<LoadReport>,
    /// The file `Export` made (SPEC-EXP-001 FR-25); absent for other commands.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub exported: Option<Exported>,
}

/// What loading a document noticed (SPEC-ENG-004 section 7, `LoadReport`),
/// for the notice shown once after opening (section 8).
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadReport {
    /// The format version of the bytes.
    pub source_version: u32,
    /// The versions migrated from, in order.
    pub migrations: Vec<u32>,
    /// Node kinds this build does not know, each once, in name order; shown as placeholders.
    pub unknown_kinds: Vec<String>,
    /// How many members this build does not know were kept for saving.
    pub unknown_members: u32,
    /// How many out-of-range values were clamped.
    pub clamped: u32,
    /// Font families the document uses that are neither registered nor bundled.
    pub missing_fonts: Vec<String>,
    /// Adjustment IDs this build does not know, each once, in ID order; kept
    /// and not drawn (SPEC-IMG-001 FR-11).
    pub unknown_adjustments: Vec<String>,
}

impl LoadReport {
    /// Whether there is nothing to tell the user.
    #[must_use]
    pub fn is_clean(&self) -> bool {
        self.migrations.is_empty()
            && self.unknown_kinds.is_empty()
            && self.unknown_members == 0
            && self.clamped == 0
            && self.missing_fonts.is_empty()
            && self.unknown_adjustments.is_empty()
    }
}

/// A registered font face (SPEC-TYP-001 section 7).
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FontFace {
    /// Family name, as the font declares it.
    pub family: String,
    /// Weights the face covers: one value, or a range for a variable font.
    pub weight: [u16; 2],
    /// Whether the face is italic.
    pub italic: bool,
}

/// A family the font picker offers (SPEC-TYP-001 section 8).
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FontFamily {
    /// Family name.
    pub name: String,
    /// Its registered faces; empty for a bundled family that loads at first use.
    pub faces: Vec<FontFace>,
    /// Whether the family is one of the bundled set.
    pub bundled: bool,
}

/// Queries.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
#[non_exhaustive]
pub enum Query {
    /// Version and build information; answered with [`QueryResult::EngineInfo`].
    GetEngineInfo,
    /// A full snapshot of one view model; answered with
    /// [`QueryResult::ViewModel`].
    GetViewModel {
        /// Which.
        model: ViewModelKind,
    },
    /// Every property of a node in op format; answered with
    /// [`QueryResult::NodeProps`].
    GetNodeProps {
        /// The node.
        id: NodeId,
    },
    /// Memory use; answered with [`QueryResult::MemoryStats`].
    GetMemoryStats,
    /// The document as `document.json` (SPEC-ENG-004), at the current format
    /// version; answered with [`QueryResult::Document`].
    SerializeDocument,
    /// Font families for the font picker: the registered ones and the bundled
    /// ones that load at first use, in name order; answered with
    /// [`QueryResult::Fonts`].
    ListFonts,
    /// The schema of every registered parameter set, in registration order
    /// (SPEC-EDT-006); answered with [`QueryResult::ParamSchemas`].
    GetParamSchemas,
    /// The selection as a clipboard fragment (SPEC-EDT-008 FR-1); answered
    /// with [`QueryResult::Fragment`]. Allowed in read-only sessions.
    SerializeSelection,
    /// What a context click selects and where its menu opens (SPEC-EDT-008
    /// FR-46); answered with [`QueryResult::ContextTarget`].
    GetContextTarget {
        /// The canvas point in CSS pixels; absent: opened from the keyboard.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        canvas: Option<[f64; 2]>,
    },
    /// Every registered exporter in registration order (SPEC-EXP-001
    /// FR-17); answered with [`QueryResult::Exporters`]. Allowed without a
    /// document.
    ListExporters,
    /// Every registered adjustment in registration order (SPEC-IMG-001
    /// section 7); answered with [`QueryResult::Adjustments`]. Allowed
    /// without a document.
    ListAdjustments,
    /// The output size, validity, largest scale and a rough file size of an
    /// export request, without rendering (SPEC-EXP-001 FR-18); answered with
    /// [`QueryResult::ExportEstimate`]. An invalid request is not an error:
    /// the failure is the answer's `error`.
    EstimateExport {
        /// The request.
        request: ExportRequest,
    },
    /// Test hook: panics on purpose. Exists only with the `test-hooks` feature and
    /// is honoured only when [`SessionConfig::debug`] is set.
    #[cfg(feature = "test-hooks")]
    DebugPanic,
    /// A query this build does not know. Rejected with [`codes::UNKNOWN_COMMAND`].
    #[serde(other)]
    #[cfg_attr(test, ts(skip))]
    Unregistered,
}

/// A message from the engine to the host.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FromEngine {
    /// Answer to a successful [`ToEngine::Init`].
    Ready {
        /// The engine's [`PROTOCOL_VERSION`].
        protocol: u32,
        /// Version and build information.
        info: EngineInfo,
        /// Optional features of this build and session.
        capabilities: Capabilities,
    },
    /// Answer to a command or query: `{ kind, id, ok: true, value }` or
    /// `{ kind, id, ok: false, error }`.
    Result {
        /// The request's correlation ID.
        id: RequestId,
        /// Success or error.
        #[serde(flatten)]
        outcome: Outcome,
    },
    /// Something happened that is not the answer to a request.
    Event {
        /// The event.
        event: EngineEvent,
    },
    /// Work for the host, answered by [`ToEngine::HostReply`] (ADR-023).
    HostRequest {
        /// Echoed in the reply.
        id: HostRequestId,
        /// The work.
        request: HostRequest,
    },
    /// The session failed and accepts no further messages.
    Fatal {
        /// Why; severity [`Severity::Fatal`].
        error: EngineError,
    },
}

impl FromEngine {
    /// A successful result.
    #[must_use]
    pub fn ok(id: RequestId, value: impl Into<ResultValue>) -> Self {
        let value = value.into();
        Self::Result {
            id,
            outcome: Outcome::Ok { ok: Bool, value },
        }
    }

    /// A failed result.
    #[must_use]
    pub fn err(id: RequestId, error: EngineError) -> Self {
        Self::Result {
            id,
            outcome: Outcome::Err { ok: Bool, error },
        }
    }

    /// An [`EngineEvent::Notice`] event.
    #[must_use]
    pub fn notice(notice: EngineError) -> Self {
        Self::Event {
            event: EngineEvent::Notice { notice },
        }
    }
}

/// The body of a [`FromEngine::Result`], discriminated by its `ok` field.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Outcome {
    /// The request succeeded.
    Ok {
        /// Always `true` on the wire.
        #[cfg_attr(test, ts(type = "true"))]
        ok: Bool<true>,
        /// The answer.
        value: ResultValue,
    },
    /// The request failed and changed nothing.
    Err {
        /// Always `false` on the wire.
        #[cfg_attr(test, ts(type = "false"))]
        ok: Bool<false>,
        /// Why.
        error: EngineError,
    },
}

/// A boolean that can only hold `B`: it serializes as `B` and refuses to decode
/// anything else. Lets [`Outcome`] be discriminated by a literal `ok` field.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Bool<const B: bool>;

impl<const B: bool> Serialize for Bool<B> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_bool(B)
    }
}

impl<'de, const B: bool> Deserialize<'de> for Bool<B> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        if bool::deserialize(deserializer)? == B {
            Ok(Self)
        } else {
            Err(serde::de::Error::custom(format_args!("expected `{B}`")))
        }
    }
}

/// The value of a successful result: a command's or a query's answer, told
/// apart by their `type`.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ResultValue {
    /// Answer to a command.
    Command(CommandOutcome),
    /// Answer to a query.
    Query(QueryResult),
}

impl From<CommandOutcome> for ResultValue {
    fn from(outcome: CommandOutcome) -> Self {
        Self::Command(outcome)
    }
}

impl From<QueryResult> for ResultValue {
    fn from(result: QueryResult) -> Self {
        Self::Query(result)
    }
}

/// Successful answers to queries.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
#[non_exhaustive]
pub enum QueryResult {
    /// Answer to [`Query::GetEngineInfo`].
    EngineInfo(EngineInfo),
    /// Answer to [`Query::GetViewModel`].
    ViewModel {
        /// The snapshot.
        patch: ViewModelPatch,
    },
    /// Answer to [`Query::GetNodeProps`].
    NodeProps {
        /// The node in op format.
        node: Box<Node>,
    },
    /// Answer to [`Query::GetMemoryStats`]. Cache bytes arrive with the
    /// caches (M2.4).
    #[serde(rename_all = "camelCase")]
    MemoryStats {
        /// Memory held by the history (TR-3).
        #[cfg_attr(test, ts(type = "number"))]
        history_bytes: u64,
        /// The history's memory budget.
        #[cfg_attr(test, ts(type = "number"))]
        history_budget: u64,
        /// Nodes in the document; 0 without one.
        #[cfg_attr(test, ts(type = "number"))]
        node_count: u64,
        /// Size of WebAssembly linear memory; `null` natively.
        #[cfg_attr(test, ts(type = "number | null"))]
        heap_bytes: Option<u64>,
    },
    /// Answer to [`Query::SerializeDocument`].
    #[serde(rename_all = "camelCase")]
    Document {
        /// The bytes of `document.json`.
        #[serde(with = "serde_bytes")]
        #[cfg_attr(test, ts(type = "Uint8Array"))]
        bytes: Vec<u8>,
        /// Their format version.
        format_version: u32,
    },
    /// Answer to [`Query::ListFonts`].
    Fonts {
        /// The families.
        families: Vec<FontFamily>,
    },
    /// Answer to [`Query::GetParamSchemas`].
    ParamSchemas {
        /// The schemas, in registration order.
        schemas: Vec<ParamSchema>,
    },
    /// Answer to [`Query::ListExporters`] (SPEC-EXP-001 FR-17).
    Exporters {
        /// The exporters, in registration order.
        exporters: Vec<ExporterInfo>,
    },
    /// Answer to [`Query::ListAdjustments`] (SPEC-IMG-001 section 7).
    Adjustments {
        /// The adjustments, in registration order.
        adjustments: Vec<AdjustmentInfo>,
    },
    /// Answer to [`Query::EstimateExport`] (SPEC-EXP-001 FR-18).
    ExportEstimate {
        /// The output's size in pixels (FR-2); `null` without a valid target
        /// or scale.
        size: Option<[u32; 2]>,
        /// A rough size of the file in bytes; `null` when the request is
        /// invalid.
        #[cfg_attr(test, ts(type = "number | null"))]
        bytes: Option<u64>,
        /// The largest scale, to two decimals rounded down, at which the
        /// artboard stays within the limits and FR-1; `null` without a valid
        /// target or when no scale fits.
        max_scale: Option<f64>,
        /// What `Export` would fail with at once.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        error: Option<EngineError>,
    },
    /// Answer to [`Query::SerializeSelection`] (SPEC-EDT-008 FR-1 – FR-5).
    Fragment {
        /// The fragment's bytes (UTF-8 JSON).
        #[serde(with = "serde_bytes")]
        #[cfg_attr(test, ts(type = "Uint8Array"))]
        bytes: Vec<u8>,
        /// The roots, in the fragment's order.
        ids: Vec<NodeId>,
        /// The fragment's plain text (FR-5).
        text: String,
    },
    /// Answer to [`Query::GetContextTarget`] (FR-46).
    ContextTarget {
        /// The selection the context click makes; absent when it stays.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        select: Option<Vec<NodeId>>,
        /// Where the menu opens: a canvas point in CSS pixels.
        anchor: [f64; 2],
    },
}

/// Version and build information.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineInfo {
    /// Version of `chromavel-engine`, for example `0.1.0`.
    pub version: String,
    /// Git commit of the build; `unknown` when the build did not set `CHROMAVEL_BUILD_HASH`.
    pub build_hash: String,
    /// The engine's [`PROTOCOL_VERSION`].
    pub protocol: u32,
    /// The graphics backend in use.
    pub graphics_backend: GraphicsBackend,
}

impl EngineInfo {
    /// Information about this build.
    #[must_use]
    pub fn current() -> Self {
        Self {
            version: env!("CARGO_PKG_VERSION").to_owned(),
            build_hash: option_env!("CHROMAVEL_BUILD_HASH")
                .unwrap_or("unknown")
                .to_owned(),
            protocol: PROTOCOL_VERSION,
            // No renderer before M1.4.
            graphics_backend: GraphicsBackend::None,
        }
    }
}

/// The graphics backend in use.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GraphicsBackend {
    /// WebGPU.
    WebGpu,
    /// WebGL2.
    WebGl2,
    /// A CPU software adapter.
    Software,
    /// No renderer.
    None,
}

/// Optional features of this build and session.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Capabilities {
    /// Test hooks such as `DebugPanic` are available: the build has the
    /// `test-hooks` feature and the session was started with [`SessionConfig::debug`].
    pub test_hooks: bool,
}

/// Events.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
#[non_exhaustive]
pub enum EngineEvent {
    /// A change to a view model.
    ViewModel {
        /// The change.
        patch: ViewModelPatch,
    },
    /// A non-fatal problem not tied to a request.
    Notice {
        /// What happened.
        notice: EngineError,
    },
    /// A drawn frame, in debug sessions only (SPEC-EDT-001 section 6).
    #[serde(rename_all = "camelCase")]
    FrameStats {
        /// The renderer's frame number.
        #[cfg_attr(test, ts(type = "number"))]
        frame: u64,
        /// How it ended.
        outcome: DrawnFrame,
        /// From the oldest `input` time drawn by this frame to its submission, on
        /// the host clock; absent when it drew no timed input or the host has no clock.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        latency_ms: Option<f64>,
        /// Draw calls of the frame.
        draw_calls: u32,
    },
    /// The document's content changed while the session handled a message
    /// (SPEC-EDT-009 FR-12): the signal for autosave. Sent after the
    /// message's view-model patches, at most once per message; never for
    /// `NewDocument` and `LoadDocument`.
    DocumentDirty {
        /// The document's revision, as `DocumentInfo.revision` gives it.
        revision: String,
    },
    /// How far a long-running task has come (SPEC-EXP-001 FR-9): one event
    /// when a stage begins and one per tile read back.
    Progress {
        /// The request ID of the command that started the task.
        task: u32,
        /// From 0 to 1, never decreasing.
        fraction: f64,
        /// What the task is doing.
        stage: TaskStage,
    },
}

/// An error or notice. The engine sends codes and parameters, never display text;
/// the UI maps `code` to a localized message.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EngineError {
    /// Stable, namespaced code from [`codes`], for example `bridge.unknown_command`.
    pub code: String,
    /// Values for the localized message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub params: Option<BTreeMap<String, ErrorParam>>,
    /// How serious it is.
    pub severity: Severity,
    /// Developer detail, never shown to users as-is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub debug: Option<String>,
}

impl EngineError {
    /// An error with the given code and severity and no parameters.
    #[must_use]
    pub fn new(code: &str, severity: Severity) -> Self {
        Self {
            code: code.to_owned(),
            params: None,
            severity,
            debug: None,
        }
    }

    /// Adds developer detail.
    #[must_use]
    pub fn with_debug(mut self, debug: impl Into<String>) -> Self {
        self.debug = Some(debug.into());
        self
    }

    /// Adds a parameter.
    #[must_use]
    pub fn with_param(mut self, name: &str, value: ErrorParam) -> Self {
        self.params
            .get_or_insert_with(BTreeMap::new)
            .insert(name.to_owned(), value);
        self
    }
}

/// A parameter value of an [`EngineError`].
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ErrorParam {
    /// A boolean.
    Bool(bool),
    /// A number.
    Number(f64),
    /// A string that is data (a name, an identifier), not display text.
    Text(String),
}

/// How serious an [`EngineError`] is.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    /// Informational.
    Info,
    /// Something may not be as the user expects.
    Warning,
    /// The request failed.
    Error,
    /// The session is unusable.
    Fatal,
}

/// Error codes used by the protocol (SPEC-ENG-003, section 7, "Errors").
pub mod codes {
    /// Client and engine protocol versions differ.
    pub const PROTOCOL_MISMATCH: &str = "bridge.protocol_mismatch";
    /// A message failed to decode, or arrived when it is not allowed.
    pub const MALFORMED_MESSAGE: &str = "bridge.malformed_message";
    /// The command or query is not registered in this build.
    pub const UNKNOWN_COMMAND: &str = "bridge.unknown_command";
    /// A message arrived after a fatal error or after `dispose`.
    pub const SESSION_POISONED: &str = "bridge.session_poisoned";
    /// The engine panicked; the panic message is in `debug`.
    pub const ENGINE_PANIC: &str = "engine.panic";
    /// The command needs a document and none is open.
    pub const NO_DOCUMENT: &str = "session.no_document";
    /// The export's target is not an artboard of the document (SPEC-EXP-001).
    pub const EXPORT_TARGET_NOT_FOUND: &str = "export.target_not_found";
    /// The output exceeds the export limits (SPEC-EXP-001 FR-15); params
    /// `width`, `height`, `maxSide`, `maxPixels` and `maxScale`.
    pub const EXPORT_TOO_LARGE: &str = "export.too_large";
    /// An option or the scale fails the exporter's schema (SPEC-EXP-001
    /// FR-16); param `option`.
    pub const EXPORT_INVALID_OPTIONS: &str = "export.invalid_options";
    /// No exporter of that ID is registered.
    pub const EXPORT_UNKNOWN_FORMAT: &str = "export.unknown_format";
    /// An export task is already running (SPEC-EXP-001 FR-19).
    pub const EXPORT_BUSY: &str = "export.busy";
    /// The export was cancelled (SPEC-EXP-001 FR-9); never shown as an error.
    pub const EXPORT_CANCELLED: &str = "export.cancelled";
    /// The GPU device was lost during the export (SPEC-EXP-001 FR-24).
    pub const EXPORT_DEVICE_LOST: &str = "export.device_lost";
    /// The encoder or its worker failed.
    pub const EXPORT_ENCODE_FAILED: &str = "export.encode_failed";
    /// The output's buffer or the encoder's could not be reserved.
    pub const EXPORT_OUT_OF_MEMORY: &str = "export.out_of_memory";
    /// Images exported as placeholders (SPEC-EXP-001 FR-21); param `count`.
    pub const EXPORT_MISSING_ASSETS: &str = "export.missing_assets";
    /// Texts exported with a substitute font (SPEC-EXP-001 FR-21); param
    /// `count`.
    pub const EXPORT_MISSING_FONTS: &str = "export.missing_fonts";
    /// The command defaults to the selection, which is empty.
    pub const NOTHING_SELECTED: &str = "session.nothing_selected";
    /// An interaction command names an interaction that is not active.
    pub const NO_INTERACTION: &str = "session.no_interaction";
    /// A document-changing command in a read-only session (FR-12).
    pub const READ_ONLY: &str = "session.read_only";
    /// A document name that is empty after trimming or longer than 200
    /// characters (SPEC-EDT-009 FR-13).
    pub const INVALID_DOCUMENT_NAME: &str = "document.invalid_name";
    /// A project file would exceed, or exceeds, the browser's 1 GiB bound
    /// (SPEC-EDT-009 FR-18, FR-19).
    pub const PROJECT_TOO_LARGE: &str = "project.too_large";
    /// `SetTool` names a tool that is not registered (SPEC-EDT-003).
    pub const TOOL_NOT_FOUND: &str = "tool.not_found";
    /// A tool is registered under an ID already registered (SPEC-EDT-003).
    pub const TOOL_DUPLICATE: &str = "tool.duplicate";
    /// A transform command with nothing selected (SPEC-EDT-002 section 7):
    /// not applicable rather than a failure.
    pub const SELECTION_EMPTY: &str = "selection.empty";
    /// A transform command whose nodes are all locked or hidden (FR-33).
    pub const SELECTION_LOCKED: &str = "selection.locked";
    /// A transform command's values are not finite, a size is not positive,
    /// a scale is zero, or `SetTransform` names a node that does not exist.
    pub const SELECTION_INVALID: &str = "selection.invalid";
    /// `Align` with one movable node, no locked node, and no artboard around
    /// it (SPEC-EDT-007 FR-8).
    pub const SELECTION_NO_ARTBOARD: &str = "selection.no_artboard";
    /// `Distribute` with fewer than three nodes (SPEC-EDT-007 FR-11).
    pub const SELECTION_TOO_FEW: &str = "selection.too_few";
    /// `Align` or `Distribute` on nodes of more than one page (SPEC-EDT-007
    /// FR-5).
    pub const SELECTION_MIXED_PAGES: &str = "selection.mixed_pages";
    /// `SetParam` names a parameter no registered set has (SPEC-EDT-006).
    pub const PARAM_UNKNOWN: &str = "param.unknown";
    /// A parameter value of the wrong type, not finite, out of range or not
    /// one of the choices.
    pub const PARAM_INVALID: &str = "param.invalid";
    /// The parameter's set applies to none of the targets.
    pub const PARAM_NOT_APPLICABLE: &str = "param.not_applicable";
    /// A parameter set or parameter ID is already registered.
    pub const PARAM_DUPLICATE: &str = "param.duplicate";
    /// A definition of an adjustment ID already registered, or one the registry
    /// refuses (SPEC-IMG-001 section 7); never sent over the bridge.
    pub const ADJUST_DUPLICATE: &str = "adjust.duplicate";
    /// An adjustment ID that is not registered, added or given parameters
    /// (SPEC-IMG-001 section 7).
    pub const ADJUST_UNKNOWN: &str = "adjust.unknown";
    /// A parameter the definition does not declare, or a value that is not a
    /// finite number within its range; param `param`.
    pub const ADJUST_INVALID_PARAMS: &str = "adjust.invalid_params";
    /// No target of an adjustment command is an image.
    pub const ADJUST_NOT_APPLICABLE: &str = "adjust.not_applicable";
    /// `at` or `from` addresses no instance.
    pub const ADJUST_NOT_FOUND: &str = "adjust.not_found";
    /// A target would hold more than 64 instances.
    pub const ADJUST_STACK_FULL: &str = "adjust.stack_full";
    /// A chain that could not be compiled is drawn unadjusted (FR-18); a
    /// notice, once per session.
    pub const ADJUST_SHADER_FAILED: &str = "adjust.shader_failed";
    /// `Group` of nodes on different pages.
    pub const MIXED_PAGES: &str = "command.mixed_pages";
    /// `Ungroup` of a node that is not a group.
    pub const NOT_A_GROUP: &str = "command.not_a_group";
    /// `ImportImage` into a node that is not an artboard or group.
    pub const NOT_A_CONTAINER: &str = "command.not_a_container";
    /// A command answered later (`ImportImage`) passed to `Session::dispatch`
    /// instead of `Session::submit`.
    pub const DEFERRED_COMMAND: &str = "session.deferred_command";
    /// The content is not a supported image type (SPEC-AST-001).
    pub const ASSET_UNSUPPORTED_FORMAT: &str = "asset.unsupported_format";
    /// File size or declared dimensions exceed the limits.
    pub const ASSET_TOO_LARGE: &str = "asset.too_large";
    /// Corrupt or truncated image data.
    pub const ASSET_DECODE_FAILED: &str = "asset.decode_failed";
    /// Bytes for a referenced hash are unavailable.
    pub const ASSET_MISSING: &str = "asset.missing";
    /// The asset store could not be written.
    pub const ASSET_STORAGE_FAILED: &str = "asset.storage_failed";
    /// Notice: an image is shown from a downscaled working copy.
    pub const ASSET_DOWNSCALED: &str = "asset.downscaled";
    /// Notice: only the first frame of an animation is used.
    pub const ASSET_ANIMATION_UNSUPPORTED: &str = "asset.animation_unsupported";
    /// Notice: an embedded color profile is ignored.
    pub const ASSET_COLOR_PROFILE_IGNORED: &str = "asset.color_profile_ignored";
    /// Notice: a CMYK JPEG was converted to RGB.
    pub const ASSET_CMYK_CONVERTED: &str = "asset.cmyk_converted";
    /// Bytes are not a parseable font (SPEC-TYP-001).
    pub const FONT_INVALID: &str = "font.invalid";
    /// A font file exceeds the size limit.
    pub const FONT_TOO_LARGE: &str = "font.too_large";
    /// The host could not load a bundled font file.
    pub const FONT_UNAVAILABLE: &str = "font.unavailable";
    /// A text offset is not on a grapheme boundary or is out of range.
    pub const TEXT_INVALID_OFFSET: &str = "text.invalid_offset";
    /// A node cannot be edited as text: not text, locked or hidden (SPEC-TYP-002).
    pub const TEXT_NOT_EDITABLE: &str = "text.not_editable";
    /// A text input is over the limit (SPEC-TYP-002 TR-4).
    pub const TEXT_TOO_LONG: &str = "text.too_long";
    /// A loaded document's report is not clean (notice; SPEC-ENG-004 section 8).
    pub const FORMAT_LOAD_REPORT: &str = "format.load_report";
    /// `Paste`: the bytes are not a fragment, or its document is rejected
    /// (SPEC-EDT-008 section 7).
    pub const CLIPBOARD_UNREADABLE: &str = "clipboard.unreadable";
    /// `Paste`: the fragment's envelope or format version is newer than this
    /// build reads.
    pub const CLIPBOARD_TOO_NEW: &str = "clipboard.too_new";
    /// `SerializeSelection` or `Paste`: the fragment exceeds 16 MiB.
    pub const CLIPBOARD_TOO_LARGE: &str = "clipboard.too_large";
    /// `Paste`: a fragment without roots, or empty or white-space text.
    pub const CLIPBOARD_EMPTY: &str = "clipboard.empty";
    /// `Paste`: image nodes were left out because the store lacks their
    /// files; an error when nothing remained, else a notice with `count`.
    pub const CLIPBOARD_ASSETS_MISSING: &str = "clipboard.assets_missing";
    /// A page command names a page the document does not hold (SPEC-EDT-012).
    pub const PAGE_NOT_FOUND: &str = "page.not_found";
    /// `DeletePage` on the document's only page.
    pub const PAGE_LAST: &str = "page.last";
    /// `RenamePage` with a name that is empty after trimming or longer than
    /// 255 characters.
    pub const PAGE_INVALID_NAME: &str = "page.invalid_name";
    /// `AddPage` or `DuplicatePage` on a document that holds 1,000 pages.
    pub const PAGE_LIMIT: &str = "page.limit";
    /// `AddArtboard` with a side that is not a finite number from 1 to 16,384.
    pub const ARTBOARD_INVALID_SIZE: &str = "artboard.invalid_size";
    /// `SetViewOptions` with a value out of range or not finite (SPEC-EDT-011).
    pub const VIEW_INVALID_OPTION: &str = "view.invalid_option";
    /// A guide command names an ID that is not a guide of the shown page.
    pub const GUIDE_NOT_FOUND: &str = "guide.not_found";
    /// The shown page holds 1,000 guides.
    pub const GUIDE_LIMIT: &str = "guide.limit";
    /// A guide position that is not finite or beyond 1e9 in magnitude.
    pub const GUIDE_INVALID: &str = "guide.invalid";
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod typescript;
