//! Tools and the input pipeline (SPEC-EDT-003).
//!
//! Pointer and key input passes through the gesture recognizer
//! (`session::gestures`) and reaches the tool in charge as [`ToolInput`]: the
//! temporary tool while one applies (FR-15), otherwise the active tool. Tools
//! are registered instances; the session names none of them. A tool changes the
//! document only through its interaction, which the session cancels itself on
//! Escape and cancelled pointers (FR-17) and commits when a command interrupts
//! the gesture (FR-18).

mod create;
mod hand;
mod select;

use chromavel_core::{
    Document, GuideId, HitOptions, HitScope, Label, NodeId, Op, PageId, Point, Rect, RectMode,
    Vec2, tolerance_from_screen,
};

pub use create::{CreationKind, CreationTool};
pub use hand::HandTool;
pub(super) use select::accent;
pub use select::{OUTLINE_LIMIT, SelectTool};

use chromavel_render::OverlayList;

use super::Session;
use super::gestures::{Gesture, Gestures, Press};
use super::registry::Resolution;
use super::viewport::{Viewport, finite_point};
use crate::protocol::{
    Command, Cursor, EngineError, InputEvent, Modifiers, PointerButton, PointerType, Readout,
    SelectMode, Severity, ToolState, codes,
};

/// Hit-test tolerance of [`ToolContext::hit`], CSS px.
pub const HIT_TOLERANCE: f64 = 4.0;

/// A trigger that hands input to a tool temporarily (FR-15).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trigger {
    /// Space held.
    Space,
    /// A gesture with the middle button.
    MiddleButton,
}

/// Input for a tool (SPEC-EDT-003 section 6). Positions are canvas CSS px.
#[derive(Clone, Debug, PartialEq)]
pub enum ToolInput {
    /// The pointer moved with no gesture in progress.
    Hover {
        /// The pointer.
        position: Point,
        /// Modifier keys.
        modifiers: Modifiers,
    },
    /// The pointer left the canvas.
    Leave,
    /// A gesture began.
    Press {
        /// The pointer.
        position: Point,
        /// Primary or middle.
        button: PointerButton,
        /// Modifier keys.
        modifiers: Modifiers,
        /// The device.
        pointer_type: PointerType,
        /// 0 – 1.
        pressure: f64,
        /// 1 for a single press, 2 for the second of a series, …
        click_count: u32,
    },
    /// The pointer moved past the drag threshold.
    DragStart {
        /// The press position.
        start: Point,
        /// The pointer.
        position: Point,
        /// Modifier keys.
        modifiers: Modifiers,
    },
    /// The pointer moved while dragging.
    Drag {
        /// The press position.
        start: Point,
        /// The pointer.
        position: Point,
        /// Earlier positions since the previous `Drag`, oldest first.
        coalesced: Vec<Point>,
        /// Modifier keys.
        modifiers: Modifiers,
    },
    /// The button was released after a drag; the gesture ends.
    DragEnd {
        /// The press position.
        start: Point,
        /// The pointer.
        position: Point,
        /// Modifier keys.
        modifiers: Modifiers,
    },
    /// The button was released before the drag threshold; the gesture ends.
    Click {
        /// The pointer.
        position: Point,
        /// Modifier keys.
        modifiers: Modifiers,
        /// The press's click count.
        click_count: u32,
    },
    /// The modifier keys changed during a gesture or hover.
    Modifiers {
        /// Modifier keys now.
        modifiers: Modifiers,
    },
    /// A key the session does not handle itself.
    Key {
        /// `KeyboardEvent.key`.
        key: String,
        /// `KeyboardEvent.code`.
        code: String,
        /// Modifier keys.
        modifiers: Modifiers,
        /// An auto-repeat.
        repeat: bool,
        /// Pressed (`true`) or released.
        down: bool,
    },
}

/// An editing tool (SPEC-EDT-003 section 6).
pub trait Tool: std::fmt::Debug {
    /// Namespaced, stable ID, such as `chromavel.tool.hand`.
    fn id(&self) -> &str;

    /// The temporary triggers this tool answers (FR-15).
    fn triggers(&self) -> &[Trigger] {
        &[]
    }

    /// One gesture or key input.
    fn on_input(&mut self, ctx: &mut ToolContext<'_>, input: &ToolInput);

    /// The cursor for the tool's state and hover target.
    fn cursor(&self) -> Cursor;

    /// Overlay primitives in canvas CSS pixels (FR-20); none by default.
    fn overlay(&self, _view: &ToolView<'_>, _out: &mut OverlayList) {}

    /// What a gesture in progress reports next to the pointer (SPEC-EDT-002
    /// FR-31); none by default.
    fn readout(&self) -> Option<Readout> {
        None
    }

    /// A remote transaction left the gesture's preview impossible to apply, and
    /// it was reverted: previews the gesture again over the new state. `false`
    /// when that is impossible, and the session cancels the gesture; so by
    /// default (SPEC-EDT-012 FR-33).
    fn rebase(&mut self, _ctx: &mut ToolContext<'_>) -> bool {
        false
    }

    /// The gesture ended without the tool: cancelled (the session reverted the
    /// interaction) or interrupted (the session committed it). Drop gesture state.
    fn cancel(&mut self);
}

/// What a tool may read.
#[derive(Clone, Copy, Debug)]
pub struct ToolView<'a> {
    /// The document, if one is open.
    pub document: Option<&'a Document>,
    /// The page the canvas shows.
    pub page: Option<PageId>,
    /// The selection, in back-to-front document order.
    pub selection: &'a [NodeId],
    /// The view of the canvas.
    pub viewport: &'a Viewport,
    /// Text layouts, for the bounds of text nodes.
    pub text: &'a chromavel_render::chromavel_text::Typesetter,
    /// The session is read-only: the document cannot change.
    pub read_only: bool,
    /// The creation tools' last-used styles (SPEC-EDT-006 FR-33).
    pub styles: &'a super::creation::Styles,
    /// The view options (SPEC-EDT-011 FR-1).
    pub options: &'a crate::protocol::ViewOptions,
}

/// What a tool may do: lent to [`Tool::on_input`] for one input.
pub struct ToolContext<'a> {
    session: &'a mut Session,
}

impl std::fmt::Debug for ToolContext<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ToolContext")
            .finish_non_exhaustive()
    }
}

impl ToolContext<'_> {
    /// The document, selection and viewport.
    #[must_use]
    pub fn view(&self) -> ToolView<'_> {
        self.session.tool_view()
    }

    /// The nodes of the shown page under a canvas point, front to back, at
    /// `scope`, within [`HIT_TOLERANCE`] CSS px (SPEC-ENG-005).
    #[must_use]
    pub fn hit(&self, position: Point, scope: HitScope) -> Vec<NodeId> {
        let session = &*self.session;
        let Some((doc, page)) = session.document.as_ref().zip(session.active_page()) else {
            return Vec::new();
        };
        let view = session.navigation.view();
        let options = HitOptions::new(tolerance_from_screen(HIT_TOLERANCE, view.zoom), scope);
        let extents = session.typesetter.extents(doc);
        doc.hit_point(page, view.screen_to_page(position), options, &extents)
    }

    /// The candidate nodes of the shown page at `scope` that the rectangle
    /// between the canvas points `a` and `b` selects in `mode`, front to back
    /// (SPEC-ENG-005 FR-20 – FR-24).
    #[must_use]
    pub fn query_rect(&self, a: Point, b: Point, mode: RectMode, scope: HitScope) -> Vec<NodeId> {
        let session = &*self.session;
        let Some((doc, page)) = session.document.as_ref().zip(session.active_page()) else {
            return Vec::new();
        };
        let view = session.navigation.view();
        let rect = Rect::from_points(view.screen_to_page(a), view.screen_to_page(b));
        let extents = session.typesetter.extents(doc);
        doc.query_rect(page, rect, mode, scope, &extents)
    }

    /// What a gesture that moves, resizes or creates `exclude` snaps to
    /// (SPEC-EDT-011 FR-31, FR-32), from the shown page, the view options
    /// and the viewport now; none while `snapping` is off.
    #[must_use]
    pub fn snap_targets(&self, exclude: &[NodeId]) -> super::snap::Targets {
        self.session.snap_targets(exclude)
    }

    /// The guide a press at the canvas point `position` with `pointer_type`
    /// takes (SPEC-EDT-011 FR-27): the nearest within reach, while guides
    /// are shown and not locked and the session can change the document.
    #[must_use]
    pub fn guide_at(&self, position: Point, pointer_type: PointerType) -> Option<GuideId> {
        self.session.guide_at(position, pointer_type)
    }

    /// The unlocked artboard whose label zone holds the canvas point
    /// `position`, the frontmost one's (SPEC-EDT-012 FR-27).
    #[must_use]
    pub fn artboard_label_at(&self, position: Point) -> Option<NodeId> {
        self.session.artboard_label_at(position)
    }

    /// Fits the viewport to the artboard `id` unless it is entirely visible
    /// (SPEC-EDT-012 FR-20).
    pub fn reveal_artboard(&mut self, id: NodeId) {
        self.session.reveal_artboard(id);
    }

    /// What a gesture that moves `moved` can make them children of
    /// (SPEC-EDT-012 FR-30), from the shown page; `None` without a document.
    #[must_use]
    pub fn reparent_targets(&self, moved: &[NodeId]) -> Option<super::artboards::Targets> {
        let session = &*self.session;
        let (doc, page) = session.document.as_ref().zip(session.active_page())?;
        Some(super::artboards::Targets::collect(doc, page, moved))
    }

    /// Hands the gesture in progress to the session's guide drag of `id`
    /// (SPEC-EDT-011 FR-27): the tool receives no more of it. `false` when
    /// the guide cannot be taken.
    pub fn begin_guide_drag(&mut self, id: GuideId) -> bool {
        self.session.begin_guide_drag(id)
    }

    /// Shows the smart guides of `snap` above the tool's overlay until the
    /// gesture ends or another snap replaces it (SPEC-EDT-011 FR-39).
    pub fn show_snap(&mut self, snap: super::snap::Snap) {
        self.session.tools.snap = snap;
    }

    /// Changes the selection as `Select` does (SPEC-EDT-002 FR-2); unknown IDs
    /// are dropped.
    pub fn select(&mut self, ids: &[NodeId], mode: SelectMode) {
        self.session.change_selection(ids, mode);
    }

    /// Moves the page by `delta` CSS px, within the pan limit (SPEC-EDT-001 FR-8).
    pub fn pan_by(&mut self, delta: Vec2) {
        self.session.pan(delta);
    }

    /// Multiplies the zoom by `factor` about the canvas point `anchor`.
    pub fn zoom_about(&mut self, anchor: Point, factor: f64) {
        self.session.zoom_at(anchor, factor);
    }

    /// What the registered resolver of `command` would do, without doing it:
    /// the ops and the IDs they create, for a tool that builds on a command
    /// (the duplicate of SPEC-EDT-002 FR-20).
    ///
    /// # Errors
    ///
    /// The resolver's error; `session.no_document` without a document.
    pub fn resolve(&mut self, command: &Command) -> Result<Resolution, EngineError> {
        self.session.resolution(command)
    }

    /// The time of the input being delivered, in milliseconds on the host
    /// clock; `None` when the host gave none.
    #[must_use]
    pub fn time(&self) -> Option<f64> {
        self.session.tools.time
    }

    /// Whether the tool's interaction is still active: a command or the
    /// session may have committed it since the tool began it.
    #[must_use]
    pub fn interaction_active(&self) -> bool {
        self.session.tool_interaction_active()
    }

    /// Begins the tool's interaction, committing any active one.
    ///
    /// # Errors
    ///
    /// `session.no_document` without a document; `session.read_only` in a
    /// read-only session.
    pub fn begin_interaction(&mut self) -> Result<(), EngineError> {
        self.session.begin_tool_interaction()
    }

    /// Replaces the interaction's preview with `ops`, resolved against the
    /// state at begin.
    ///
    /// # Errors
    ///
    /// `session.no_interaction` if the tool has no interaction; the op error
    /// otherwise, with the previous preview still applied.
    pub fn preview(&mut self, ops: Vec<Op>, label: Label) -> Result<(), EngineError> {
        self.session.preview_tool_interaction(ops, label)
    }

    /// Ends a creation (SPEC-EDT-004 FR-6): selects the new node `id`,
    /// commits the interaction as one history entry, and activates the first
    /// registered tool unless the tool lock is on (FR-7).
    pub fn finish_creation(&mut self, id: NodeId) {
        self.session.change_selection(&[id], SelectMode::Replace);
        self.session.commit_tool_interaction();
        if !self.session.tools.locked {
            self.activate_default_tool();
        }
    }

    /// Ends a text creation (SPEC-TYP-002 FR-6): selects the new node `id`
    /// and starts editing it with the creation as the first burst, so that it
    /// is recorded with the first edit; activates the first registered tool
    /// unless the tool lock is on.
    pub fn finish_text_creation(&mut self, id: NodeId) {
        self.session.change_selection(&[id], SelectMode::Replace);
        if self.session.start_text_edit(id, 0, 0, true).is_err() {
            self.session.commit_tool_interaction();
        }
        if !self.session.tools.locked {
            self.activate_default_tool();
        }
    }

    /// Whether `id` is a text node that can be edited (SPEC-TYP-002 FR-3).
    #[must_use]
    pub fn text_editable(&self, id: NodeId) -> bool {
        !self.session.config.read_only
            && self
                .session
                .document
                .as_ref()
                .is_some_and(|doc| super::text_edit::editable(doc, id))
    }

    /// Starts editing the text node `id` with the UTF-8 offsets `anchor` to
    /// `focus` selected (SPEC-TYP-002 FR-5); `false` if it cannot be edited.
    pub fn begin_text_edit(&mut self, id: NodeId, anchor: usize, focus: usize) -> bool {
        self.session
            .start_text_edit(id, anchor, focus, false)
            .is_ok()
    }

    /// Starts editing the text node `id` as a press with `clicks` at the
    /// canvas point `position` inside it would (SPEC-TYP-002 FR-4, FR-7,
    /// FR-14); `false` if it cannot be edited.
    pub fn begin_text_edit_at(&mut self, id: NodeId, position: Point, clicks: u32) -> bool {
        self.session.begin_text_edit_at(id, position, clicks)
    }

    /// Activates the first registered tool (SPEC-EDT-004 FR-9); takes effect
    /// for the next input.
    pub fn activate_default_tool(&mut self) {
        self.session.tools.active = 0;
    }

    /// Commits the interaction as one history entry.
    pub fn commit_interaction(&mut self) {
        self.session.commit_tool_interaction();
    }

    /// Reverts the interaction; records nothing.
    pub fn cancel_interaction(&mut self) {
        self.session.cancel_tool_interaction();
    }
}

/// What collected snap targets were collected for.
#[derive(Clone, Copy, Debug, PartialEq)]
struct SnapKey {
    viewport: Viewport,
    options: crate::protocol::ViewOptions,
    remote: u64,
}

/// A gesture's snap targets (SPEC-EDT-011 FR-41, TR-1): collected at its
/// first pointer event and again only after the viewport, the view options
/// or a remote transaction changed them, or when the excluded nodes change.
#[derive(Debug, Default)]
pub struct SnapCache {
    key: Option<SnapKey>,
    exclude: Vec<NodeId>,
    targets: super::snap::Targets,
}

impl SnapCache {
    /// The targets of a gesture that moves, resizes or creates `exclude`.
    pub fn get(&mut self, ctx: &ToolContext<'_>, exclude: &[NodeId]) -> &super::snap::Targets {
        self.get_in(ctx.session, exclude)
    }

    /// [`SnapCache::get`] for the session's own gestures.
    pub(super) fn get_in(
        &mut self,
        session: &Session,
        exclude: &[NodeId],
    ) -> &super::snap::Targets {
        let key = session.snap_key();
        if self.key != Some(key) || self.exclude != exclude {
            self.targets = session.snap_targets(exclude);
            self.key = Some(key);
            self.exclude = exclude.to_vec();
        }
        &self.targets
    }

    /// Forgets the targets, at the end of a gesture.
    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

/// A gesture's reparenting targets (SPEC-EDT-012 TR-3): collected at its first
/// pointer event and again only after the viewport changed or a remote
/// transaction applied.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ReparentCache {
    key: Option<(Viewport, u64)>,
    targets: Option<super::artboards::Targets>,
}

impl ReparentCache {
    /// The targets of the gesture this cache belongs to, which moves `moved`.
    pub fn get(
        &mut self,
        ctx: &ToolContext<'_>,
        moved: &[NodeId],
    ) -> Option<&super::artboards::Targets> {
        let key = (*ctx.session.navigation.view(), ctx.session.tools.remote);
        if self.key != Some(key) {
            self.targets = ctx.reparent_targets(moved);
            self.key = Some(key);
        }
        self.targets.as_ref()
    }
}

/// The registered tools and the state of the input pipeline.
#[derive(Debug, Default)]
pub(crate) struct Tools {
    /// In registration order; `None` while lent to its own call.
    entries: Vec<Option<Box<dyn Tool>>>,
    ids: Vec<String>,
    active: usize,
    gestures: Gestures,
    /// The tool driving the current gesture.
    gesture_tool: Option<usize>,
    /// The selection before the gesture's press, restored when the gesture is
    /// cancelled (SPEC-EDT-002 FR-10).
    selection_at_press: Option<Vec<NodeId>>,
    /// Space is held.
    space: bool,
    /// The overlay of the tool in charge, as last built.
    overlay: OverlayList,
    /// The time of the input being delivered, on the host clock.
    time: Option<f64>,
    /// The tool lock (SPEC-EDT-004 FR-7): creation tools stay active.
    pub(super) locked: bool,
    /// The smart guides of the gesture in progress (SPEC-EDT-011 FR-39).
    snap: super::snap::Snap,
    /// The press being recognized began on a ruler (SPEC-EDT-011 FR-26).
    ruler: Option<chromavel_core::GuideAxis>,
    /// Counts remote transactions, so that snap targets are collected again
    /// after one (SPEC-EDT-011 FR-41).
    remote: u64,
}

impl Tools {
    /// Shows the smart guides of `snap` until the gesture ends.
    pub(super) fn set_snap(&mut self, snap: super::snap::Snap) {
        self.snap = snap;
    }

    /// A remote transaction applied: snap targets are stale (SPEC-EDT-011 FR-41).
    pub(super) fn remote_changed(&mut self) {
        self.remote = self.remote.wrapping_add(1);
    }

    /// Whether Space is held: a press goes to the Space tool (FR-15).
    pub(super) fn space_held(&self) -> bool {
        self.space
    }

    /// The first registered tool declaring `trigger`.
    fn triggered(&self, trigger: Trigger) -> Option<usize> {
        self.entries.iter().position(|entry| {
            entry
                .as_ref()
                .is_some_and(|tool| tool.triggers().contains(&trigger))
        })
    }

    /// The tool in charge: the gesture's, else the Space tool while Space is
    /// held, else the active tool. `None` with no tool registered.
    fn current(&self) -> Option<usize> {
        if self.entries.is_empty() {
            return None;
        }
        self.gesture_tool
            .or_else(|| {
                (self.space && !self.gestures.pointer_down())
                    .then(|| self.triggered(Trigger::Space))
                    .flatten()
            })
            .or(Some(self.active))
    }

    /// The `Tool` view model.
    pub(crate) fn state(&self) -> ToolState {
        let id = |index: usize| self.ids.get(index).cloned().unwrap_or_default();
        let current = self.current();
        ToolState {
            tools: self.ids.clone(),
            active: id(self.active),
            current: current.map(id).unwrap_or_default(),
            cursor: current
                .and_then(|index| self.entries.get(index)?.as_ref())
                .map_or(Cursor::Default, |tool| tool.cursor()),
            readout: current
                .and_then(|index| self.entries.get(index)?.as_ref())
                .and_then(|tool| tool.readout()),
            locked: self.locked,
            text_input: None,
        }
    }
}

/// The built-in tools, in registration order.
pub(crate) fn register_builtin(tools: &mut Tools) {
    let mut builtin: Vec<Box<dyn Tool>> = vec![
        Box::new(SelectTool::default()),
        Box::new(HandTool::default()),
    ];
    builtin.extend(
        CreationKind::ALL
            .into_iter()
            .map(|kind| Box::new(CreationTool::new(kind)) as Box<dyn Tool>),
    );
    for tool in builtin {
        tools.ids.push(tool.id().to_owned());
        tools.entries.push(Some(tool));
    }
}

impl Session {
    /// Adds a tool after the registered ones (FR-13). The first registered tool
    /// is active at session start.
    ///
    /// # Errors
    ///
    /// `tool.duplicate` if a tool with the same ID is registered.
    pub fn register_tool(&mut self, tool: Box<dyn Tool>) -> Result<(), EngineError> {
        if self.tools.ids.iter().any(|id| id == tool.id()) {
            return Err(EngineError::new(codes::TOOL_DUPLICATE, Severity::Error));
        }
        self.tools.ids.push(tool.id().to_owned());
        self.tools.entries.push(Some(tool));
        self.publish(false);
        Ok(())
    }

    /// The `Tool` view model's state, with the text being edited
    /// (SPEC-TYP-002 FR-25, FR-26).
    #[must_use]
    pub fn tool_state(&self) -> ToolState {
        let mut state = self.tools.state();
        if let Some(cursor) = self.text_cursor() {
            state.cursor = cursor;
        }
        if let Some((cursor, readout)) = self.guide_tool_state() {
            state.cursor = cursor;
            state.readout = readout;
        }
        state.text_input = self.text_input_state().map(Box::new);
        state
    }

    /// The overlay of the tool in charge (FR-20), as drawn on the next frame.
    #[must_use]
    pub fn overlay(&self) -> &OverlayList {
        &self.tools.overlay
    }

    /// Rebuilds the overlay of the tool in charge after an input, a command or
    /// a viewport change, and hands it to the attached renderer when it
    /// changed. Kept as it is while the tool is lent to its own call.
    pub(super) fn refresh_overlay(&mut self) {
        let mut overlay = OverlayList::default();
        // Back to front: the grids and the guides, which do not depend on
        // the tool, then the tool's overlay (SPEC-EDT-011 section 5).
        self.aids_overlay(&mut overlay);
        if self.text_edit.is_some() {
            // The editor's overlay replaces the tool's (SPEC-TYP-002 FR-24, FR-25).
            self.text_overlay(&mut overlay);
        } else {
            let Some(index) = self.tools.current() else {
                return;
            };
            let Some(Some(tool)) = self.tools.entries.get(index) else {
                return;
            };
            tool.overlay(&self.tool_view(), &mut overlay);
        }
        // Smart guides above the tool's overlay (SPEC-EDT-011 section 5).
        super::snap::overlay(&self.tools.snap, self.navigation.view(), &mut overlay);
        if overlay != self.tools.overlay {
            self.tools.overlay = overlay;
            self.overlay_changed();
        }
    }

    /// What snap targets depend on besides the excluded nodes: the viewport,
    /// the view options and the remote transactions applied (SPEC-EDT-011
    /// FR-41).
    fn snap_key(&self) -> SnapKey {
        SnapKey {
            viewport: *self.navigation.view(),
            options: self.view_options,
            remote: self.tools.remote,
        }
    }

    /// The snap targets of a gesture that moves, resizes or creates
    /// `exclude` (SPEC-EDT-011 FR-31, FR-32), from the shown page, the view
    /// options and the viewport now; none while `snapping` is off.
    pub(super) fn snap_targets(&self, exclude: &[NodeId]) -> super::snap::Targets {
        let Some((doc, page)) = self.document.as_ref().zip(self.active_page()) else {
            return super::snap::Targets::none();
        };
        let extents = self.typesetter.extents(doc);
        super::snap::Targets::collect(
            doc,
            page,
            exclude,
            &self.view_options,
            self.navigation.view(),
            &extents,
        )
    }

    /// What a tool may read.
    fn tool_view(&self) -> ToolView<'_> {
        ToolView {
            document: self.document.as_ref(),
            page: self.active_page(),
            selection: &self.selection,
            viewport: self.navigation.view(),
            text: &self.typesetter,
            read_only: self.config.read_only,
            styles: &self.styles,
            options: &self.view_options,
        }
    }

    /// `SetTool` (FR-14): interrupts a gesture, then activates the tool.
    pub(super) fn set_tool(&mut self, id: &str) -> Result<(), EngineError> {
        let index = self
            .tools
            .ids
            .iter()
            .position(|known| known == id)
            .ok_or_else(|| EngineError::new(codes::TOOL_NOT_FOUND, Severity::Error))?;
        self.interrupt_gesture();
        // Before committing, so that an empty new text is reverted (SPEC-TYP-002 FR-9, FR-10).
        self.end_text_edit();
        self.commit_active();
        self.tools.active = index;
        Ok(())
    }

    /// Ends a gesture in progress without its tool (FR-18): the rest of the
    /// gesture is ignored and the tool drops its state. The interaction is left
    /// to the caller, which commits or discards it.
    pub(super) fn interrupt_gesture(&mut self) {
        if !self.tools.gestures.in_gesture() {
            return;
        }
        self.tools.gestures.abandon();
        self.tools.selection_at_press = None;
        self.tools.snap = super::snap::Snap::default();
        self.guide_drag = None;
        if let Some(index) = self.tools.gesture_tool.take()
            && let Some(Some(tool)) = self.tools.entries.get_mut(index)
        {
            tool.cancel();
        }
    }

    /// Cancels a gesture in progress, if there is one: its page was removed
    /// (SPEC-EDT-012 FR-6).
    pub(super) fn cancel_gesture_in_progress(&mut self) {
        if self.tools.gestures.in_gesture() {
            self.cancel_gesture();
        }
    }

    /// Cancels a gesture in progress (FR-17): reverts the tool's interaction
    /// and tells the tool.
    fn cancel_gesture(&mut self) {
        self.tools.gestures.abandon();
        self.tools.snap = super::snap::Snap::default();
        self.guide_drag = None;
        self.text_gesture_cancelled();
        self.cancel_tool_interaction();
        if let Some(selection) = self.tools.selection_at_press.take() {
            self.selection = selection;
            self.filter_selection();
        }
        if let Some(index) = self.tools.gesture_tool.take()
            && let Some(Some(tool)) = self.tools.entries.get_mut(index)
        {
            tool.cancel();
        }
    }

    /// Pointer, key and focus input (SPEC-EDT-003 FR-1 – FR-12).
    pub(super) fn tool_event(
        &mut self,
        event: InputEvent,
        time: Option<f64>,
    ) -> Result<(), EngineError> {
        self.tools.time = time;
        let gestures = match event {
            InputEvent::PointerDown {
                pointer_id,
                position,
                button,
                modifiers,
                pointer_type,
                pressure,
                ruler,
                ..
            } => {
                // Only a primary press on a ruler drags a guide (SPEC-EDT-011 FR-26).
                self.tools.ruler = ruler.filter(|_| button == PointerButton::Primary);
                let position = finite_point(position, "position")?;
                let pressure = pressure
                    .filter(|pressure| pressure.is_finite())
                    .map_or(0.5, |pressure| pressure.clamp(0.0, 1.0));
                self.tools.gestures.down(Press {
                    pointer_id,
                    position,
                    button,
                    modifiers,
                    pointer_type,
                    pressure,
                    time,
                })
            }
            InputEvent::PointerMove {
                pointer_id,
                position,
                modifiers,
                coalesced,
                ..
            } => {
                let position = finite_point(position, "position")?;
                let coalesced = coalesced
                    .into_iter()
                    .map(|point| finite_point(point, "coalesced"))
                    .collect::<Result<Vec<_>, _>>()?;
                self.tools
                    .gestures
                    .moved(pointer_id, position, modifiers, coalesced)
            }
            InputEvent::PointerUp {
                pointer_id,
                position,
                modifiers,
                ..
            } => {
                let position = finite_point(position, "position")?;
                self.tools.gestures.up(pointer_id, position, modifiers)
            }
            InputEvent::PointerCancel { pointer_id } => self.tools.gestures.cancel(pointer_id),
            InputEvent::PointerLeave { .. } => self.tools.gestures.leave(),
            InputEvent::KeyDown {
                key,
                code,
                modifiers,
                repeat,
            } => {
                let mut gestures = self.tools.gestures.set_modifiers(modifiers);
                if self.text_edit.is_some() && code != "Space" {
                    // Keys while editing are the editor's and reach no tool
                    // (SPEC-TYP-002 FR-15).
                    self.run_gestures(gestures);
                    self.text_key(&key, modifiers);
                    return Ok(());
                }
                if key == "Escape" && self.tools.gestures.in_gesture() {
                    self.run_gestures(gestures);
                    self.cancel_gesture();
                    return Ok(());
                }
                if code == "Space" {
                    if !repeat {
                        self.tools.space = true;
                    }
                } else {
                    gestures.push(Gesture::Tool(ToolInput::Key {
                        key,
                        code,
                        modifiers,
                        repeat,
                        down: true,
                    }));
                }
                gestures
            }
            InputEvent::KeyUp {
                key,
                code,
                modifiers,
            } => {
                let mut gestures = self.tools.gestures.set_modifiers(modifiers);
                if self.text_edit.is_some() && code != "Space" {
                    self.run_gestures(gestures);
                    return Ok(());
                }
                if code == "Space" {
                    self.tools.space = false;
                } else {
                    gestures.push(Gesture::Tool(ToolInput::Key {
                        key,
                        code,
                        modifiers,
                        repeat: false,
                        down: false,
                    }));
                }
                gestures
            }
            InputEvent::Blur => {
                self.tools.space = false;
                self.tools.gestures.set_modifiers(Modifiers::default())
            }
            InputEvent::Wheel { .. } | InputEvent::Pinch { .. } | InputEvent::Pan { .. } => {
                Vec::new()
            }
            event @ (InputEvent::TextInput { .. }
            | InputEvent::TextDelete { .. }
            | InputEvent::Composition { .. }
            | InputEvent::CompositionEnd { .. }) => return self.text_event(event, time),
        };
        self.run_gestures(gestures);
        Ok(())
    }

    /// Delivers recognized gestures to the tool in charge.
    fn run_gestures(&mut self, gestures: Vec<Gesture>) {
        for gesture in gestures {
            match gesture {
                Gesture::Cancelled => self.cancel_gesture(),
                Gesture::Tool(input) => {
                    let ends = matches!(input, ToolInput::DragEnd { .. } | ToolInput::Click { .. });
                    if let ToolInput::Press { .. } = &input
                        && let Some(axis) = self.tools.ruler.take()
                    {
                        // A press on a ruler ends a text edit as one on the
                        // empty canvas does, and drags a guide with any tool.
                        self.end_text_edit();
                        self.start_ruler_drag(axis);
                        self.tools.selection_at_press = Some(self.selection.clone());
                    }
                    if self.guide_drag.is_some() {
                        self.guide_input(&input);
                        if ends {
                            self.guide_drag = None;
                            self.tools.gesture_tool = None;
                            self.tools.selection_at_press = None;
                            self.tools.snap = super::snap::Snap::default();
                        }
                        continue;
                    }
                    if self.text_edit.is_some() && self.text_pointer(&input) {
                        // The editor took it; a gesture that a tool began, such
                        // as the press of a double-click that started editing,
                        // still ends here (SPEC-TYP-002 FR-14).
                        if ends {
                            self.tools.gesture_tool = None;
                            self.tools.selection_at_press = None;
                        }
                        continue;
                    }
                    if let ToolInput::Press { button, .. } = &input {
                        let trigger = if *button == PointerButton::Middle {
                            self.tools.triggered(Trigger::MiddleButton)
                        } else if self.tools.space {
                            self.tools.triggered(Trigger::Space)
                        } else {
                            None
                        };
                        self.tools.gesture_tool = trigger.or_else(|| self.tools.current());
                        self.tools.selection_at_press = Some(self.selection.clone());
                    }
                    if let Some(index) = self.tools.current() {
                        self.deliver(index, &input);
                    }
                    if ends {
                        self.tools.gesture_tool = None;
                        self.tools.selection_at_press = None;
                        self.tools.snap = super::snap::Snap::default();
                    }
                }
            }
        }
    }

    /// Delivers one input to tool `index`.
    fn deliver(&mut self, index: usize, input: &ToolInput) {
        self.lend(index, |tool, ctx| tool.on_input(ctx, input));
    }

    /// Asks the tool whose gesture is in progress to preview it again after a
    /// remote transaction ([`Tool::rebase`]).
    pub(super) fn rebase_gesture(&mut self) -> bool {
        self.tools
            .gesture_tool
            .and_then(|index| self.lend(index, |tool, ctx| tool.rebase(ctx)))
            .unwrap_or(false)
    }

    /// Lends the session to tool `index` for one call; `None` without that
    /// tool.
    fn lend<R>(
        &mut self,
        index: usize,
        call: impl FnOnce(&mut dyn Tool, &mut ToolContext<'_>) -> R,
    ) -> Option<R> {
        let mut tool = self.tools.entries.get_mut(index).and_then(Option::take)?;
        let result = call(tool.as_mut(), &mut ToolContext { session: self });
        if let Some(slot) = self.tools.entries.get_mut(index) {
            *slot = Some(tool);
        }
        Some(result)
    }
}

#[cfg(test)]
mod snapping_tests;
#[cfg(test)]
mod tests;
