//! The text editor (SPEC-TYP-002): editing one text node on the canvas.
//!
//! Editing is session state, not a registered tool (section 5): while a node
//! is edited, the session hands text input, keys and presses inside the node
//! to the editor before the tool in charge. Edits are `EditText` ops grouped
//! into bursts, each the session's one active interaction, owned by the
//! editor (FR-21); the selection is editor state and never in the document.

use std::ops::Range;
use std::rc::Rc;

use chromavel_core::{
    Color, Document, Label, NodeId, NodeKind, Op, Point, Rect, TextData, Transaction, Vec2,
    tolerance_from_screen,
};
use chromavel_render::chromavel_text::{Affinity, TextLayout, edit};
use chromavel_render::{OverlayItem, OverlayList};

use super::Session;
use super::errors::{no_document, node_error, read_only};
use super::interactions::Owner;
use super::tools::{HIT_TOLERANCE, ToolInput, accent};
use crate::protocol::{
    CommandOutcome, Cursor, EngineError, InputEvent, Modifiers, PointerButton, Severity,
    TextInputState, TextUnit, codes,
};

/// The most UTF-8 bytes one text input may carry (TR-4).
pub const MAX_TEXT_INPUT: usize = 1_000_000;

/// An edit more than this many milliseconds after the previous one starts a
/// new burst (FR-21).
pub const BURST_PAUSE_MS: f64 = 1_000.0;

/// The selection highlight: the accent at 25 % alpha (FR-24).
fn highlight() -> Color {
    Color::from_rgba8(0xb5, 0x17, 0x9e, 0x40)
}

/// What a burst does (FR-21).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BurstKind {
    Insert,
    Delete,
}

/// The open burst: the ops its interaction previews.
#[derive(Debug)]
struct Burst {
    /// `None` while a creation has had no edit yet (FR-22).
    kind: Option<BurstKind>,
    ops: Vec<Op>,
    label: Label,
    /// The time of the last edit, on the host clock.
    last: Option<f64>,
    /// It holds the node's creation (FR-6, FR-10, FR-22).
    creation: bool,
}

/// What a press inside the node selects as the pointer moves (FR-14).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Granularity {
    Grapheme,
    Word,
    Paragraph,
}

/// A press inside the node, until its release.
#[derive(Clone, Debug)]
struct PointerSelect {
    granularity: Granularity,
    /// The unit pressed on, which the selection always covers.
    origin: Range<usize>,
}

/// The editing state (FR-1).
#[derive(Debug)]
pub(crate) struct TextEdit {
    node: NodeId,
    /// UTF-8 bytes, on grapheme boundaries.
    anchor: usize,
    focus: usize,
    affinity: Affinity,
    /// FR-17, in local units.
    goal_x: Option<f64>,
    composition: Option<Range<usize>>,
    burst: Option<Burst>,
    pointer: Option<PointerSelect>,
    /// The pointer is over the node's box (FR-25).
    hover_inside: bool,
}

impl TextEdit {
    fn range(&self) -> Range<usize> {
        self.anchor.min(self.focus)..self.anchor.max(self.focus)
    }
}

/// The text data of `id`, if it is a text node.
fn text_data(doc: &Document, id: NodeId) -> Option<&TextData> {
    match doc.node(id)?.kind() {
        NodeKind::Text(data) => Some(data),
        _ => None,
    }
}

/// FR-3: a text node that is visible and unlocked, as are its ancestors.
pub(super) fn editable(doc: &Document, id: NodeId) -> bool {
    text_data(doc, id).is_some()
        && std::iter::once(id)
            .chain(doc.ancestors(id))
            .all(|node| doc.node(node).is_some_and(|n| n.visible() && !n.locked()))
}

/// FR-11: line breaks normalized, control characters but `\n` and `\t` dropped.
pub(super) fn normalize(text: &str) -> String {
    text.replace("\r\n", "\n")
        .replace('\r', "\n")
        .chars()
        .filter(|&c| !c.is_control() || c == '\n' || c == '\t')
        .collect()
}

/// TR-4.
fn check_length(text: &str) -> Result<(), EngineError> {
    if text.len() > MAX_TEXT_INPUT {
        return Err(EngineError::new(codes::TEXT_TOO_LONG, Severity::Error));
    }
    Ok(())
}

/// UTF-16 code units before the byte `offset` of `content`.
fn utf16(content: &str, offset: usize) -> u32 {
    let count = content
        .get(..offset.min(content.len()))
        .map_or(0, |before| before.encode_utf16().count());
    u32::try_from(count).unwrap_or(u32::MAX)
}

/// The visual line of `offset`: at a wrap, an upstream caret belongs to the
/// line before.
fn line_index(layout: &TextLayout, offset: usize, affinity: Affinity) -> usize {
    let index = layout.line_of(offset);
    if affinity == Affinity::Upstream
        && index > 0
        && layout
            .lines
            .get(index)
            .is_some_and(|line| line.range.start == offset)
    {
        index - 1
    } else {
        index
    }
}

/// The start of the visual line holding `offset`.
fn line_start(layout: &TextLayout, offset: usize, affinity: Affinity) -> usize {
    layout
        .lines
        .get(line_index(layout, offset, affinity))
        .map_or(0, |line| line.range.start)
}

/// The end of the visual line holding `offset`, before its line break, and
/// the affinity that keeps the caret on that line at a wrap.
fn line_end(
    layout: &TextLayout,
    content: &str,
    offset: usize,
    affinity: Affinity,
) -> (usize, Affinity) {
    let Some(line) = layout.lines.get(line_index(layout, offset, affinity)) else {
        return (content.len(), Affinity::Downstream);
    };
    let end = line.range.end.min(content.len());
    if content.get(..end).is_some_and(|text| text.ends_with('\n')) {
        (end - 1, Affinity::Downstream)
    } else if end < content.len() {
        (end, Affinity::Upstream)
    } else {
        (end, Affinity::Downstream)
    }
}

/// The four corners of `rect` through `map`.
fn corners(rect: Rect, map: &impl Fn(Point) -> Point) -> [Point; 4] {
    [
        Point::new(rect.x0, rect.y0),
        Point::new(rect.x1, rect.y0),
        Point::new(rect.x1, rect.y1),
        Point::new(rect.x0, rect.y1),
    ]
    .map(map)
}

/// The caret as a quad 1 CSS px wide and as tall as its line (FR-24).
fn caret_quad(caret: Rect, map: &impl Fn(Point) -> Point) -> [Point; 4] {
    let top = map(Point::new(caret.x0, caret.y0));
    let bottom = map(Point::new(caret.x0, caret.y1));
    let across = map(Point::new(caret.x0 + 1.0, caret.y0)) - top;
    let length = across.hypot();
    let across = if length > 0.0 && length.is_finite() {
        across / length
    } else {
        Vec2::new(1.0, 0.0)
    };
    [top, top + across, bottom + across, bottom]
}

impl Session {
    /// The text node being edited, if any.
    #[must_use]
    pub fn text_editing(&self) -> Option<NodeId> {
        self.text_edit.as_ref().map(|edit| edit.node)
    }

    /// The edited node's content and layout.
    fn edited(&self, id: NodeId) -> Option<(String, Rc<TextLayout>)> {
        let doc = self.document.as_ref()?;
        let data = text_data(doc, id)?;
        Some((data.content().to_owned(), self.typesetter.layout(id, data)))
    }

    /// Node-local points to canvas CSS px.
    fn local_to_screen(&self, id: NodeId) -> Option<impl Fn(Point) -> Point + '_> {
        let to_page = self.document.as_ref()?.local_to_page(id)?;
        let view = self.navigation.view();
        Some(move |p: Point| view.page_to_screen(to_page * p))
    }

    /// Whether the active interaction is the editor's open burst.
    fn text_burst_open(&self) -> bool {
        self.interaction
            .as_ref()
            .is_some_and(|active| active.owner() == Owner::TextEdit)
    }

    /// `BeginTextEdit` (FR-8).
    pub(super) fn begin_text_edit_command(
        &mut self,
        id: NodeId,
        range: Option<[u32; 2]>,
    ) -> Result<CommandOutcome, EngineError> {
        let (anchor, focus) = match range {
            Some([anchor, focus]) => (anchor as usize, focus as usize),
            None => (0, usize::MAX),
        };
        self.start_text_edit(id, anchor, focus, false)?;
        Ok(CommandOutcome::default())
    }

    /// Starts editing `id` with `anchor` and `focus` selected (clamped and
    /// snapped, TR-3). With `creation`, the active tool interaction that
    /// inserted the node becomes the first burst (FR-6, FR-22); otherwise the
    /// active interaction is committed.
    pub(super) fn start_text_edit(
        &mut self,
        id: NodeId,
        anchor: usize,
        focus: usize,
        creation: bool,
    ) -> Result<(), EngineError> {
        if self.config.read_only {
            return Err(read_only());
        }
        let doc = self.document.as_ref().ok_or_else(no_document)?;
        if doc.node(id).is_none() {
            return Err(node_error(chromavel_core::OpErrorCode::NodeNotFound, id));
        }
        if !editable(doc, id) {
            return Err(EngineError::new(codes::TEXT_NOT_EDITABLE, Severity::Error));
        }
        let hover_inside = self
            .text_edit
            .as_ref()
            .is_some_and(|edit| edit.hover_inside);
        if self.text_editing().is_some_and(|editing| editing != id) {
            self.end_text_edit();
        }
        let adopted = creation
            && match self.interaction.as_mut() {
                Some(active) if active.tool_owned() => {
                    active.set_owner(Owner::TextEdit);
                    true
                }
                _ => false,
            };
        if !adopted {
            self.commit_active();
        }
        let burst = adopted.then(|| Burst {
            kind: None,
            ops: self.creation_ops(id),
            label: Label::new("command.insert_node"),
            last: None,
            creation: true,
        });
        let content = self
            .document
            .as_ref()
            .and_then(|doc| text_data(doc, id))
            .map(|data| data.content().to_owned())
            .unwrap_or_default();
        self.selection = vec![id];
        self.text_edit = Some(TextEdit {
            node: id,
            anchor: edit::snap(&content, anchor),
            focus: edit::snap(&content, focus),
            affinity: Affinity::Downstream,
            goal_x: None,
            composition: None,
            burst,
            pointer: None,
            hover_inside,
        });
        Ok(())
    }

    /// Starts editing `id` with the selection a press with `clicks` at the
    /// canvas point `position` makes (FR-4, FR-7, FR-14); the press goes on
    /// selecting until its release.
    pub(super) fn begin_text_edit_at(&mut self, id: NodeId, position: Point, clicks: u32) -> bool {
        if self.start_text_edit(id, 0, 0, false).is_err() {
            return false;
        }
        let local = self
            .text_hit(position)
            .or_else(|| self.screen_to_local(id, position));
        if let Some(local) = local {
            self.text_press(local, false, clicks);
        }
        true
    }

    /// A canvas point in `id`'s local space.
    fn screen_to_local(&self, id: NodeId, position: Point) -> Option<Point> {
        let to_page = self
            .document
            .as_ref()?
            .local_to_page(id)
            .filter(|to_page| to_page.determinant().abs() >= 1e-12)?;
        Some(to_page.inverse() * self.navigation.view().screen_to_page(position))
    }

    /// The op that inserts `id` as it is now: what a creation's burst
    /// previews before its first edit (FR-22).
    fn creation_ops(&self, id: NodeId) -> Vec<Op> {
        let Some(doc) = self.document.as_ref() else {
            return Vec::new();
        };
        let (Some(node), Some(parent)) = (doc.node(id), doc.parent(id)) else {
            return Vec::new();
        };
        let index = doc
            .children(parent)
            .iter()
            .position(|&child| child == id)
            .unwrap_or(0);
        vec![Op::InsertSubtree {
            nodes: vec![node.clone()],
            root: id,
            parent,
            index,
        }]
    }

    /// Ends editing (FR-9) and removes the node if it is empty (FR-10).
    pub(super) fn end_text_edit(&mut self) {
        let Some(edit) = self.text_edit.take() else {
            return;
        };
        let open = edit.burst.is_some() && self.text_burst_open();
        let empty = self
            .document
            .as_ref()
            .and_then(|doc| text_data(doc, edit.node))
            .is_some_and(|data| data.content().is_empty());
        if empty && open && edit.burst.as_ref().is_some_and(|burst| burst.creation) {
            // The creation was never recorded: revert it.
            if let (Some(active), Some(doc)) = (self.interaction.take(), self.document.as_mut()) {
                let before = active.selection_before().to_vec();
                let changes = active.cancel(doc, &mut self.ids);
                self.render_changes(&changes);
                self.selection = before;
                self.filter_selection();
            }
            return;
        }
        if open {
            self.commit_active();
        }
        if empty {
            let after: Vec<NodeId> = self
                .selection
                .iter()
                .copied()
                .filter(|&id| id != edit.node)
                .collect();
            if let Err(error) = self.commit_user(
                vec![Op::RemoveNode { id: edit.node }],
                super::resolvers::counted("command.delete_nodes", 1),
                Some(after),
            ) {
                self.events
                    .push(crate::protocol::EngineEvent::Notice { notice: error });
            }
        }
    }

    /// Before publishing: ends editing that no longer applies (FR-2, FR-9)
    /// and keeps the selection on the content (FR-18).
    pub(super) fn sync_text_edit(&mut self) {
        let open = self.text_burst_open();
        let Some(edit) = self.text_edit.as_mut() else {
            return;
        };
        if !open {
            edit.burst = None;
        }
        let node = edit.node;
        let Some(doc) = self.document.as_ref() else {
            self.text_edit = None;
            return;
        };
        let Some(data) = text_data(doc, node) else {
            // Removed: nothing is left to remove.
            self.text_edit = None;
            return;
        };
        if !editable(doc, node) || self.selection != [node] {
            self.end_text_edit();
            return;
        }
        let content = data.content();
        edit.anchor = edit::snap(content, edit.anchor);
        edit.focus = edit::snap(content, edit.focus);
        if let Some(composition) = edit.composition.as_mut() {
            composition.end = composition.end.min(content.len());
            composition.start = composition.start.min(composition.end);
        }
    }

    /// After `Undo` or `Redo` while editing (FR-18, FR-23): the caret goes to
    /// the end of the range the step restored, and the node stays selected.
    pub(super) fn text_after_step(&mut self, transaction: &Transaction) {
        let Some(edit) = self.text_edit.as_mut() else {
            return;
        };
        edit.burst = None;
        edit.composition = None;
        let node = edit.node;
        let restored = transaction.ops.iter().rev().find_map(|op| match op {
            Op::EditText { id, range, insert } if *id == node => Some(range.start + insert.len()),
            _ => None,
        });
        if let Some(caret) = restored {
            edit.anchor = caret;
            edit.focus = caret;
            edit.goal_x = None;
        }
        if self
            .document
            .as_ref()
            .is_some_and(|doc| editable(doc, node))
        {
            self.selection = vec![node];
        }
    }

    /// Text input from the proxy (FR-11 – FR-13, FR-19, FR-20); ignored when
    /// not editing.
    pub(super) fn text_event(
        &mut self,
        event: InputEvent,
        time: Option<f64>,
    ) -> Result<(), EngineError> {
        let Some(edit) = self.text_edit.as_ref() else {
            return Ok(());
        };
        let composing = edit.composition.clone();
        let selection = edit.range();
        match event {
            InputEvent::TextInput { text } => {
                check_length(&text)?;
                let text = normalize(&text);
                let range = composing.clone().unwrap_or(selection);
                if text.is_empty() && range.is_empty() {
                    return Ok(());
                }
                self.text_replace(range, &text, BurstKind::Insert, time, composing.is_some())?;
                if let Some(edit) = self.text_edit.as_mut() {
                    edit.composition = None;
                }
                if text.contains('\n') {
                    self.end_burst();
                }
            }
            InputEvent::TextDelete { unit, forward } => {
                if composing.is_some() {
                    return Ok(());
                }
                let range = if selection.is_empty() {
                    let Some((content, layout)) = self.edited(edit.node) else {
                        return Ok(());
                    };
                    let caret = edit.focus;
                    let target = match (unit, forward) {
                        (TextUnit::Grapheme, false) => edit::prev_grapheme(&content, caret),
                        (TextUnit::Grapheme, true) => edit::next_grapheme(&content, caret),
                        (TextUnit::Word, false) => edit::prev_word_start(&content, caret),
                        (TextUnit::Word, true) => edit::next_word_end(&content, caret),
                        (TextUnit::Line, false) => line_start(&layout, caret, edit.affinity),
                        (TextUnit::Line, true) => {
                            line_end(&layout, &content, caret, edit.affinity).0
                        }
                    };
                    caret.min(target)..caret.max(target)
                } else {
                    selection
                };
                if range.is_empty() {
                    return Ok(());
                }
                self.text_replace(range, "", BurstKind::Delete, time, false)?;
            }
            InputEvent::Composition { text } => {
                check_length(&text)?;
                let text = normalize(&text);
                let range = composing.clone().unwrap_or(selection);
                let start = range.start;
                self.text_replace(range, &text, BurstKind::Insert, time, composing.is_some())?;
                if let Some(edit) = self.text_edit.as_mut() {
                    edit.composition = Some(start..start + text.len());
                }
            }
            InputEvent::CompositionEnd { text } => {
                check_length(&text)?;
                let text = normalize(&text);
                let range = composing.clone().unwrap_or(selection);
                if !(text.is_empty() && range.is_empty()) {
                    self.text_replace(range, &text, BurstKind::Insert, time, composing.is_some())?;
                }
                if let Some(edit) = self.text_edit.as_mut() {
                    edit.composition = None;
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Replaces `range` of the edited node's content with `insert` as part of
    /// a burst (FR-21) and puts a caret after it.
    fn text_replace(
        &mut self,
        range: Range<usize>,
        insert: &str,
        kind: BurstKind,
        time: Option<f64>,
        force_continue: bool,
    ) -> Result<(), EngineError> {
        let open = self.text_burst_open();
        let Some(mut edit) = self.text_edit.take() else {
            return Ok(());
        };
        if !open {
            edit.burst = None;
        }
        let continues = edit.burst.as_ref().is_some_and(|burst| {
            force_continue
                || match burst.kind {
                    None => true,
                    Some(previous) => {
                        previous == kind
                            && matches!(
                                (burst.last, time),
                                (Some(last), Some(now)) if now - last <= BURST_PAUSE_MS
                            )
                    }
                }
        });
        if !continues {
            if edit.burst.take().is_some() {
                self.commit_active();
            }
            if let Err(error) = self.begin_owned_interaction(Owner::TextEdit) {
                self.text_edit = Some(edit);
                return Err(error);
            }
            edit.burst = Some(Burst {
                kind: Some(kind),
                ops: Vec::new(),
                label: Label::new("command.edit_text"),
                last: None,
                creation: false,
            });
        }
        let mut result = Ok(());
        if let Some(burst) = edit.burst.as_mut() {
            burst.kind.get_or_insert(kind);
            burst.last = time;
            burst.ops.push(Op::EditText {
                id: edit.node,
                range: range.clone(),
                insert: insert.to_owned(),
            });
            result = self.preview_owned_interaction(
                Owner::TextEdit,
                burst.ops.clone(),
                burst.label.clone(),
            );
            if result.is_err() {
                burst.ops.pop();
            }
        }
        if result.is_ok() {
            let caret = range.start + insert.len();
            edit.anchor = caret;
            edit.focus = caret;
            edit.affinity = Affinity::Downstream;
            edit.goal_x = None;
        }
        self.text_edit = Some(edit);
        result
    }

    /// Commits the open burst (FR-21).
    fn end_burst(&mut self) {
        let open = self.text_burst_open();
        if let Some(edit) = self.text_edit.as_mut()
            && edit.burst.take().is_some()
            && open
        {
            self.commit_active();
        }
    }

    /// Moves the selection; a change ends the open burst (FR-21).
    fn text_select(&mut self, anchor: usize, focus: usize, affinity: Affinity) {
        let Some(edit) = self.text_edit.as_mut() else {
            return;
        };
        let changed = (edit.anchor, edit.focus) != (anchor, focus);
        edit.anchor = anchor;
        edit.focus = focus;
        edit.affinity = affinity;
        if changed {
            self.end_burst();
        }
    }

    /// A key while editing (FR-15, FR-17); Escape ends editing (FR-9).
    pub(super) fn text_key(&mut self, key: &str, modifiers: Modifiers) {
        let Some(edit) = self.text_edit.as_ref() else {
            return;
        };
        if edit.composition.is_some() {
            return;
        }
        if key == "Escape" {
            self.end_text_edit();
            return;
        }
        let Some((content, layout)) = self.edited(edit.node) else {
            return;
        };
        let apple = self.config.apple_platform;
        let by_word = if apple {
            modifiers.alt
        } else {
            modifiers.command
        };
        let command = modifiers.command;
        let (focus, affinity, selection) = (edit.focus, edit.affinity, edit.range());
        let collapse = !modifiers.shift && !selection.is_empty();
        let mut goal_x = None;
        let (target, target_affinity) = match key {
            "a" | "A" if command && !modifiers.alt => {
                self.text_select(0, content.len(), Affinity::Downstream);
                if let Some(edit) = self.text_edit.as_mut() {
                    edit.goal_x = None;
                }
                return;
            }
            "ArrowLeft" if by_word => {
                (edit::prev_word_start(&content, focus), Affinity::Downstream)
            }
            "ArrowLeft" if apple && command => {
                (line_start(&layout, focus, affinity), Affinity::Downstream)
            }
            "ArrowLeft" if collapse => (selection.start, Affinity::Downstream),
            "ArrowLeft" => (edit::prev_grapheme(&content, focus), Affinity::Downstream),
            "ArrowRight" if by_word => (edit::next_word_end(&content, focus), Affinity::Downstream),
            "ArrowRight" if apple && command => line_end(&layout, &content, focus, affinity),
            "ArrowRight" if collapse => (selection.end, Affinity::Downstream),
            "ArrowRight" => (edit::next_grapheme(&content, focus), Affinity::Downstream),
            "ArrowUp" if apple && command => (0, Affinity::Downstream),
            "ArrowDown" if apple && command => (content.len(), Affinity::Downstream),
            "ArrowUp" | "ArrowDown" => {
                let down = key == "ArrowDown";
                let x = edit.goal_x.unwrap_or_else(|| {
                    layout
                        .caret_rect(focus, affinity)
                        .map_or(0.0, |caret| caret.x0)
                });
                goal_x = Some(x);
                let line = line_index(&layout, focus, affinity);
                let target = if down {
                    line.checked_add(1)
                        .filter(|&next| next < layout.lines.len())
                } else {
                    line.checked_sub(1)
                };
                match target.and_then(|index| layout.lines.get(index)) {
                    Some(target) => {
                        let (offset, affinity) = layout
                            .offset_at(Point::new(x, f64::midpoint(target.top, target.bottom)));
                        (edit::snap(&content, offset), affinity)
                    }
                    None if down => (content.len(), Affinity::Downstream),
                    None => (0, Affinity::Downstream),
                }
            }
            "Home" if !apple && command => (0, Affinity::Downstream),
            "End" if !apple && command => (content.len(), Affinity::Downstream),
            "Home" => (line_start(&layout, focus, affinity), Affinity::Downstream),
            "End" => line_end(&layout, &content, focus, affinity),
            _ => return,
        };
        let anchor = if modifiers.shift { edit.anchor } else { target };
        self.text_select(anchor, target, target_affinity);
        if let Some(edit) = self.text_edit.as_mut() {
            edit.goal_x = goal_x;
        }
    }

    /// The node-local point under a canvas point, if it is inside the edited
    /// node's box widened by the hit tolerance (FR-14).
    fn text_hit(&self, position: Point) -> Option<Point> {
        let edit = self.text_edit.as_ref()?;
        let doc = self.document.as_ref()?;
        let to_page = doc.local_to_page(edit.node)?;
        if to_page.determinant().abs() < 1e-12 {
            return None;
        }
        let view = self.navigation.view();
        let local = to_page.inverse() * view.screen_to_page(position);
        let bounds = doc.geometry_bounds(edit.node, &self.typesetter.extents(doc))?;
        let scale = to_page.determinant().abs().sqrt();
        let tolerance = tolerance_from_screen(HIT_TOLERANCE, view.zoom) / scale;
        bounds
            .inflate(tolerance, tolerance)
            .contains(local)
            .then_some(local)
    }

    /// A gesture input while editing (FR-14, FR-20, FR-25). `true` when the
    /// editor took it; otherwise it goes on to the tool in charge, and a
    /// press outside the node has ended editing first (FR-9).
    pub(super) fn text_pointer(&mut self, input: &ToolInput) -> bool {
        let Some(edit) = self.text_edit.as_ref() else {
            return false;
        };
        let pressed = edit.pointer.is_some();
        match input {
            ToolInput::Hover { position, .. } => {
                let inside = self.text_hit(*position).is_some();
                if let Some(edit) = self.text_edit.as_mut() {
                    edit.hover_inside = inside;
                }
                false
            }
            ToolInput::Leave => {
                if let Some(edit) = self.text_edit.as_mut() {
                    edit.hover_inside = false;
                }
                false
            }
            ToolInput::Press {
                position,
                button,
                modifiers,
                click_count,
                ..
            } => {
                if *button != PointerButton::Primary || self.tools.space_held() {
                    return false;
                }
                if edit.composition.is_some() {
                    // The input method owns the pointer while composing (FR-20).
                    return true;
                }
                let Some(local) = self.text_hit(*position) else {
                    self.end_text_edit();
                    return false;
                };
                self.text_press(local, modifiers.shift, *click_count);
                true
            }
            ToolInput::DragStart { position, .. } | ToolInput::Drag { position, .. } => {
                if pressed {
                    self.text_drag(*position);
                }
                pressed
            }
            ToolInput::DragEnd { position, .. } => {
                if pressed {
                    self.text_drag(*position);
                    self.text_gesture_cancelled();
                }
                pressed
            }
            ToolInput::Click { .. } => {
                if pressed {
                    self.text_gesture_cancelled();
                }
                pressed
            }
            ToolInput::Modifiers { .. } | ToolInput::Key { .. } => false,
        }
    }

    /// FR-14: a press inside the node.
    fn text_press(&mut self, local: Point, shift: bool, clicks: u32) {
        let Some(edit) = self.text_edit.as_ref() else {
            return;
        };
        let Some((content, layout)) = self.edited(edit.node) else {
            return;
        };
        let previous_anchor = edit.anchor;
        let (offset, affinity) = layout.offset_at(local);
        let offset = edit::snap(&content, offset);
        let (granularity, unit) = match clicks {
            0 | 1 => (Granularity::Grapheme, offset..offset),
            2 => (Granularity::Word, edit::word_at(&content, offset)),
            _ => (Granularity::Paragraph, edit::paragraph_at(&content, offset)),
        };
        let extend = shift && granularity == Granularity::Grapheme;
        let (anchor, focus, origin) = if extend {
            (previous_anchor, offset, previous_anchor..previous_anchor)
        } else {
            (unit.start, unit.end, unit)
        };
        self.text_select(anchor, focus, affinity);
        if let Some(edit) = self.text_edit.as_mut() {
            edit.goal_x = None;
            edit.pointer = Some(PointerSelect {
                granularity,
                origin,
            });
        }
    }

    /// FR-14: dragging extends the selection from the press.
    fn text_drag(&mut self, position: Point) {
        let Some(edit) = self.text_edit.as_ref() else {
            return;
        };
        let Some(pointer) = edit.pointer.clone() else {
            return;
        };
        let Some((content, layout)) = self.edited(edit.node) else {
            return;
        };
        let Some(to_page) = self
            .document
            .as_ref()
            .and_then(|doc| doc.local_to_page(edit.node))
            .filter(|to_page| to_page.determinant().abs() >= 1e-12)
        else {
            return;
        };
        let local = to_page.inverse() * self.navigation.view().screen_to_page(position);
        let (offset, affinity) = layout.offset_at(local);
        let offset = edit::snap(&content, offset);
        let unit = match pointer.granularity {
            Granularity::Grapheme => offset..offset,
            Granularity::Word => edit::word_at(&content, offset),
            Granularity::Paragraph => edit::paragraph_at(&content, offset),
        };
        let origin = pointer.origin;
        let (anchor, focus) = if unit.start < origin.start {
            (origin.end, unit.start)
        } else {
            (origin.start, unit.end.max(origin.end))
        };
        self.text_select(anchor, focus, affinity);
    }

    /// The cursor while editing (FR-25): `text` over the node.
    pub(super) fn text_cursor(&self) -> Option<Cursor> {
        let edit = self.text_edit.as_ref()?;
        (edit.hover_inside || edit.pointer.is_some()).then_some(Cursor::Text)
    }

    /// The editor's overlay (FR-24): the selection, the box, the
    /// composition's underline and the caret, following the node's transform.
    pub(super) fn text_overlay(&self, out: &mut OverlayList) {
        let Some(edit) = self.text_edit.as_ref() else {
            return;
        };
        let (Some(doc), Some(map)) = (self.document.as_ref(), self.local_to_screen(edit.node))
        else {
            return;
        };
        let Some((_, layout)) = self.edited(edit.node) else {
            return;
        };
        let selection = edit.range();
        if !selection.is_empty()
            && let Ok(rects) = layout.selection_rects(selection.clone())
        {
            for rect in rects {
                out.push(OverlayItem::Quad {
                    corners: corners(rect, &map),
                    color: highlight(),
                });
            }
        }
        if let Some(bounds) = doc.geometry_bounds(edit.node, &self.typesetter.extents(doc)) {
            let box_corners = corners(bounds, &map);
            for (index, &from) in box_corners.iter().enumerate() {
                out.push(OverlayItem::Line {
                    from,
                    to: box_corners[(index + 1) % box_corners.len()],
                    color: accent(),
                });
            }
        }
        if let Some(composition) = &edit.composition
            && !composition.is_empty()
            && let Ok(rects) = layout.selection_rects(composition.clone())
        {
            for rect in rects {
                out.push(OverlayItem::Line {
                    from: map(Point::new(rect.x0, rect.y1)),
                    to: map(Point::new(rect.x1, rect.y1)),
                    color: accent(),
                });
            }
        }
        if selection.is_empty()
            && let Ok(caret) = layout.caret_rect(edit.focus, edit.affinity)
        {
            out.push(OverlayItem::Quad {
                corners: caret_quad(caret, &map),
                color: accent(),
            });
        }
    }

    /// The `Tool` view model's `textInput` (FR-26).
    pub(super) fn text_input_state(&self) -> Option<TextInputState> {
        let edit = self.text_edit.as_ref()?;
        let doc = self.document.as_ref()?;
        let node = doc.node(edit.node)?;
        let (content, layout) = self.edited(edit.node)?;
        let map = self.local_to_screen(edit.node)?;
        let caret = layout
            .caret_rect(edit.focus, edit.affinity)
            .map(|caret| {
                let quad = caret_quad(caret, &map);
                let bounds = quad
                    .iter()
                    .fold(Rect::from_points(quad[0], quad[0]), |bounds, &p| {
                        bounds.union_pt(p)
                    });
                [bounds.x0, bounds.y0, bounds.width(), bounds.height()]
            })
            .unwrap_or_default();
        Some(TextInputState {
            node: edit.node,
            name: node.name().to_owned(),
            anchor: utf16(&content, edit.anchor),
            focus: utf16(&content, edit.focus),
            composition: edit
                .composition
                .as_ref()
                .map(|range| [utf16(&content, range.start), utf16(&content, range.end)]),
            caret,
            content,
        })
    }

    /// Ends a pointer selection: its gesture ended or was cancelled.
    pub(super) fn text_gesture_cancelled(&mut self) {
        if let Some(edit) = self.text_edit.as_mut() {
            edit.pointer = None;
        }
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;
