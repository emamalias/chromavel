//! The guide commands and the `Guides` view model (SPEC-EDT-011 FR-21 –
//! FR-24): `AddGuide`, `SetGuide`, `RemoveGuides` and `ClearGuides` as
//! registered resolvers, each one transaction of guide ops (ADR-028) on the
//! shown page.

use std::collections::BTreeSet;

use chromavel_core::{
    Color, Document, Guide, GuideAxis, GuideId, GuidePatch, Label, MAX_GUIDES_PER_PAGE, Op, PageId,
    Point, Vec2, guide::valid_position,
};
use chromavel_render::{OverlayItem, OverlayList};

use super::Session;
use super::errors::no_document;
use super::registry::{
    CommandKind, CommandResolver, Registry, Resolution, ResolveContext, wrong_command,
};
use super::resolvers::{LABELS, counted};
use super::snap::{Axes, Kinds, Snap};
use super::tools::{SnapCache, ToolInput};
use super::viewport::Viewport;
use crate::protocol::{
    Command, Cursor, EngineError, EngineEvent, ErrorParam, GuideInfo, GuidesState, Modifiers,
    PointerType, Readout, ReadoutKind, Severity, Unit, ViewOptionsPatch, codes,
};

const ADD: &str = LABELS[23];
const MOVE: &str = LABELS[24];
const REMOVE: &str = LABELS[25];
const CLEAR: &str = LABELS[26];

/// Registers the four guide commands.
pub(super) fn register(registry: &mut Registry) {
    registry.register(CommandKind::AddGuide, Box::new(AddGuide));
    registry.register(CommandKind::SetGuide, Box::new(SetGuide));
    registry.register(CommandKind::RemoveGuides, Box::new(RemoveGuides));
    registry.register(CommandKind::ClearGuides, Box::new(ClearGuides));
}

/// The page whose guides are shown and edited: the first (SPEC-EDT-001
/// shows one page).
pub(crate) fn shown_page(doc: &Document) -> Option<PageId> {
    doc.pages().first().copied()
}

/// The shown page's guides, in their order (FR-24).
pub(crate) fn guides(doc: &Document) -> &[Guide] {
    shown_page(doc)
        .and_then(|page| doc.page(page))
        .map_or(&[], |page| page.guides())
}

/// The `Guides` view model (FR-24); empty without a document.
pub(crate) fn state(doc: Option<&Document>) -> GuidesState {
    GuidesState {
        guides: doc
            .map(guides)
            .unwrap_or_default()
            .iter()
            .map(|guide| GuideInfo {
                id: guide.id(),
                axis: guide.axis(),
                position: guide.position(),
            })
            .collect(),
    }
}

/// The position of an `AddGuide` without one (FR-21): the center of the
/// visible page rectangle along the guide's axis of movement (y for a
/// horizontal guide, x for a vertical one), rounded to a whole `unit`.
pub(crate) fn default_position(view: &Viewport, axis: GuideAxis, unit: Unit, dpi: f64) -> f64 {
    let center = view.visible_page_rect().center();
    let value = match axis {
        GuideAxis::Horizontal => center.y,
        GuideAxis::Vertical => center.x,
    };
    let size = unit.size(dpi);
    (value / size).round() * size
}

fn error(code: &str) -> EngineError {
    EngineError::new(code, Severity::Error)
}

fn not_found(id: GuideId) -> EngineError {
    error(codes::GUIDE_NOT_FOUND).with_param("guide", ErrorParam::Text(id.to_string()))
}

/// The shown page, which a document always has.
fn page(doc: &Document) -> Result<PageId, EngineError> {
    shown_page(doc).ok_or_else(no_document)
}

fn resolution(ops: Vec<Op>, label: Label) -> Resolution {
    Resolution {
        ops,
        label,
        selection: None,
        created: Vec::new(),
    }
}

struct AddGuide;

impl CommandResolver for AddGuide {
    fn resolve(
        &self,
        cx: &mut ResolveContext<'_>,
        command: &Command,
    ) -> Result<Resolution, EngineError> {
        let Command::AddGuide { axis, position } = command else {
            return Err(wrong_command());
        };
        // The session fills a missing position from the viewport.
        let position = position
            .ok_or_else(|| error(codes::GUIDE_INVALID).with_debug("AddGuide without a position"))?;
        let page = page(cx.document)?;
        let index = guides(cx.document).len();
        if index >= MAX_GUIDES_PER_PAGE {
            return Err(error(codes::GUIDE_LIMIT));
        }
        if !valid_position(position) {
            return Err(error(codes::GUIDE_INVALID));
        }
        let guide = Guide::new(GuideId::generate(cx.ids), *axis, position);
        Ok(resolution(
            vec![Op::InsertGuide { page, guide, index }],
            Label::new(ADD),
        ))
    }
}

struct SetGuide;

impl CommandResolver for SetGuide {
    fn resolve(
        &self,
        cx: &mut ResolveContext<'_>,
        command: &Command,
    ) -> Result<Resolution, EngineError> {
        let Command::SetGuide { id, position } = command else {
            return Err(wrong_command());
        };
        let page = page(cx.document)?;
        let guide = cx.document.guide(page, *id).ok_or_else(|| not_found(*id))?;
        if !valid_position(*position) {
            return Err(error(codes::GUIDE_INVALID));
        }
        let ops = if guide.position().to_bits() == position.to_bits() {
            Vec::new()
        } else {
            vec![Op::SetGuideProps {
                page,
                id: *id,
                patch: GuidePatch {
                    position: Some(*position),
                },
            }]
        };
        Ok(resolution(ops, Label::new(MOVE)))
    }
}

struct RemoveGuides;

impl CommandResolver for RemoveGuides {
    fn resolve(
        &self,
        cx: &mut ResolveContext<'_>,
        command: &Command,
    ) -> Result<Resolution, EngineError> {
        let Command::RemoveGuides { ids } = command else {
            return Err(wrong_command());
        };
        let page = page(cx.document)?;
        if let Some(&missing) = ids
            .iter()
            .find(|&&id| cx.document.guide(page, id).is_none())
        {
            return Err(not_found(missing));
        }
        let named: BTreeSet<GuideId> = ids.iter().copied().collect();
        let ops: Vec<Op> = guides(cx.document)
            .iter()
            .filter(|guide| named.contains(&guide.id()))
            .map(|guide| Op::RemoveGuide {
                page,
                id: guide.id(),
            })
            .collect();
        let count = ops.len();
        Ok(resolution(ops, counted(REMOVE, count)))
    }
}

struct ClearGuides;

impl CommandResolver for ClearGuides {
    fn resolve(
        &self,
        cx: &mut ResolveContext<'_>,
        command: &Command,
    ) -> Result<Resolution, EngineError> {
        let Command::ClearGuides = command else {
            return Err(wrong_command());
        };
        let page = page(cx.document)?;
        let ops: Vec<Op> = guides(cx.document)
            .iter()
            .map(|guide| Op::RemoveGuide {
                page,
                id: guide.id(),
            })
            .collect();
        let count = ops.len();
        Ok(resolution(ops, counted(CLEAR, count)))
    }
}

/// Guides on the canvas: `#00a3e0` (section 8).
#[must_use]
pub fn guide_color() -> Color {
    Color::from_rgba8(0x00, 0xa3, 0xe0, 0xff)
}

/// A press takes a guide within this many CSS px of it with a mouse, and
/// with touch or a pen (FR-27, TR-3).
pub const REACH: (f64, f64) = (4.0, 8.0);

/// The guide of `guides` nearest to the canvas point `at` within `reach`
/// CSS px; of equally near ones the later in the page's order (FR-27).
#[must_use]
pub fn guide_at(guides: &[Guide], viewport: &Viewport, at: Point, reach: f64) -> Option<GuideId> {
    let page = viewport.screen_to_page(at);
    let mut best: Option<(f64, GuideId)> = None;
    for guide in guides {
        let along = match guide.axis() {
            GuideAxis::Horizontal => page.y,
            GuideAxis::Vertical => page.x,
        };
        let distance = (along - guide.position()).abs() * viewport.zoom;
        if distance <= reach && best.is_none_or(|(nearest, _)| distance <= nearest) {
            best = Some((distance, guide.id()));
        }
    }
    best.map(|(_, id)| id)
}

/// The line of a guide at `position` across the canvas, in canvas CSS px;
/// `None` when it lies outside the canvas.
#[must_use]
pub fn line(axis: GuideAxis, position: f64, viewport: &Viewport) -> Option<(Point, Point)> {
    let size = viewport.canvas_size;
    match axis {
        GuideAxis::Horizontal => {
            let y = viewport.page_to_screen(Point::new(0.0, position)).y;
            (0.0..=size.height)
                .contains(&y)
                .then(|| (Point::new(0.0, y), Point::new(size.width, y)))
        }
        GuideAxis::Vertical => {
            let x = viewport.page_to_screen(Point::new(position, 0.0)).x;
            (0.0..=size.width)
                .contains(&x)
                .then(|| (Point::new(x, 0.0), Point::new(x, size.height)))
        }
    }
}

/// Every guide as a line across the canvas, `hot` in the accent (FR-25,
/// FR-29).
pub fn overlay(guides: &[Guide], hot: Option<GuideId>, viewport: &Viewport, out: &mut OverlayList) {
    for guide in guides {
        if let Some((from, to)) = line(guide.axis(), guide.position(), viewport) {
            let color = if Some(guide.id()) == hot {
                super::tools::accent()
            } else {
                guide_color()
            };
            out.push(OverlayItem::Line { from, to, color });
        }
    }
}

/// A guide drag in progress (FR-26 – FR-29): one tool-owned interaction
/// that the session drives whatever tool is active.
#[derive(Debug)]
pub(super) struct GuideDrag {
    axis: GuideAxis,
    /// The dragged guide and its position at the press; `None` for a new
    /// guide dragged from a ruler.
    existing: Option<(GuideId, f64)>,
    /// The new guide's ID, drawn when its drag starts.
    created: Option<GuideId>,
    /// The interaction began: the drag passed the threshold.
    begun: bool,
    /// Nothing happens: the session cannot change the document.
    inert: bool,
    /// `guide.limit` was reported for this drag.
    limit_reported: bool,
    /// The page's guides when the drag began, before any preview.
    count: usize,
    /// The previewed position; `None` outside the canvas.
    position: Option<f64>,
    /// The pointer, in canvas CSS px.
    at: Point,
    targets: SnapCache,
}

impl GuideDrag {
    fn new(axis: GuideAxis, existing: Option<(GuideId, f64)>, inert: bool) -> Self {
        Self {
            axis,
            existing,
            created: None,
            begun: false,
            inert,
            limit_reported: false,
            count: 0,
            position: None,
            at: Point::ORIGIN,
            targets: SnapCache::default(),
        }
    }
}

impl Session {
    /// FR-27: the guide a press at the canvas point `at` takes.
    pub(super) fn guide_at(&self, at: Point, pointer_type: PointerType) -> Option<GuideId> {
        let options = &self.view_options;
        if !options.guides || options.guides_locked || self.config.read_only {
            return None;
        }
        let doc = self.document.as_ref()?;
        let reach = if pointer_type == PointerType::Mouse {
            REACH.0
        } else {
            REACH.1
        };
        guide_at(guides(doc), self.navigation.view(), at, reach)
    }

    /// FR-27: the session takes over the gesture to move the guide `id`.
    pub(super) fn begin_guide_drag(&mut self, id: GuideId) -> bool {
        let options = &self.view_options;
        if !options.guides || options.guides_locked || self.config.read_only {
            return false;
        }
        let Some(guide) = self
            .document
            .as_ref()
            .and_then(|doc| guides(doc).iter().find(|guide| guide.id() == id).cloned())
        else {
            return false;
        };
        self.guide_drag = Some(GuideDrag::new(
            guide.axis(),
            Some((id, guide.position())),
            false,
        ));
        true
    }

    /// FR-26: a primary press on the ruler of `axis` drags a new guide.
    pub(super) fn start_ruler_drag(&mut self, axis: GuideAxis) {
        let inert = self.config.read_only || self.document.is_none();
        self.guide_drag = Some(GuideDrag::new(axis, None, inert));
    }

    /// One input of the guide drag's gesture.
    pub(super) fn guide_input(&mut self, input: &ToolInput) {
        match input {
            ToolInput::DragStart {
                position,
                modifiers,
                ..
            }
            | ToolInput::Drag {
                position,
                modifiers,
                ..
            } => self.guide_update(*position, *modifiers),
            ToolInput::Modifiers { modifiers } => {
                if let Some(at) = self.guide_drag.as_ref().map(|drag| drag.at) {
                    self.guide_update(at, *modifiers);
                }
            }
            ToolInput::DragEnd {
                position,
                modifiers,
                ..
            } => {
                self.guide_update(*position, *modifiers);
                self.guide_finish();
            }
            // A press without a drag changes nothing (FR-26, FR-27).
            ToolInput::Click { .. }
            | ToolInput::Press { .. }
            | ToolInput::Hover { .. }
            | ToolInput::Leave
            | ToolInput::Key { .. } => {}
        }
    }

    /// Previews the guide at the pointer `at` (FR-28).
    fn guide_update(&mut self, at: Point, modifiers: Modifiers) {
        let Some(mut drag) = self.guide_drag.take() else {
            return;
        };
        drag.at = at;
        if !drag.inert {
            self.guide_preview(&mut drag, at, modifiers);
        }
        // A preview may have ended the drag (a remote change, a failure).
        if self.tool_interaction_active() || !drag.begun {
            self.guide_drag = Some(drag);
        }
    }

    fn guide_preview(&mut self, drag: &mut GuideDrag, at: Point, modifiers: Modifiers) {
        let Some(doc) = self.document.as_ref() else {
            return;
        };
        let Some(page) = shown_page(doc) else {
            return;
        };
        let viewport = *self.navigation.view();
        if !drag.begun {
            drag.count = guides(doc).len();
            if self.begin_tool_interaction().is_err() {
                drag.inert = true;
                return;
            }
            drag.begun = true;
            if drag.existing.is_none() {
                drag.created = Some(GuideId::generate(&mut self.ids));
            }
        }
        // Inside the canvas along the axis of movement (FR-26, FR-27).
        let (along, extent) = match drag.axis {
            GuideAxis::Horizontal => (at.y, viewport.canvas_size.height),
            GuideAxis::Vertical => (at.x, viewport.canvas_size.width),
        };
        let inside = (0.0..=extent).contains(&along);
        let mut snap = Snap::default();
        let position = inside.then(|| {
            let page_point = viewport.screen_to_page(at);
            let raw = match drag.axis {
                GuideAxis::Horizontal => page_point.y,
                GuideAxis::Vertical => page_point.x,
            };
            if modifiers.command {
                return raw;
            }
            let axes = match drag.axis {
                GuideAxis::Horizontal => Axes::Y,
                GuideAxis::Vertical => Axes::X,
            };
            snap = drag
                .targets
                .get_in(self, &[])
                .snap_point(page_point, axes, Kinds::NOT_GUIDES);
            let delta = match drag.axis {
                GuideAxis::Horizontal => snap.delta.y,
                GuideAxis::Vertical => snap.delta.x,
            };
            if delta == 0.0 && snap.matches.is_empty() {
                // Nothing within reach: a whole page unit.
                raw.round()
            } else {
                raw + delta
            }
        });
        let position = position.filter(|&position| valid_position(position));
        drag.position = position;
        let (ops, label) = match (drag.existing, position) {
            (Some((id, from)), Some(to)) => {
                let ops = if from.to_bits() == to.to_bits() {
                    Vec::new()
                } else {
                    vec![Op::SetGuideProps {
                        page,
                        id,
                        patch: GuidePatch { position: Some(to) },
                    }]
                };
                (ops, Label::new(MOVE))
            }
            // Dragged out of the canvas: removed on release (FR-27).
            (Some((id, _)), None) => (vec![Op::RemoveGuide { page, id }], counted(REMOVE, 1)),
            (None, Some(to)) => {
                if drag.count >= MAX_GUIDES_PER_PAGE {
                    if !drag.limit_reported {
                        drag.limit_reported = true;
                        self.events.push(EngineEvent::Notice {
                            notice: EngineError::new(codes::GUIDE_LIMIT, Severity::Warning),
                        });
                    }
                    (Vec::new(), Label::new(ADD))
                } else {
                    let id = drag
                        .created
                        .unwrap_or_else(|| GuideId::generate(&mut self.ids));
                    drag.created = Some(id);
                    let guide = Guide::new(id, drag.axis, to);
                    (
                        vec![Op::InsertGuide {
                            page,
                            guide,
                            index: drag.count,
                        }],
                        Label::new(ADD),
                    )
                }
            }
            (None, None) => (Vec::new(), Label::new(ADD)),
        };
        let _ = self.preview_tool_interaction(ops, label);
        self.tools.set_snap(Snap {
            delta: Vec2::ZERO,
            matches: snap.matches,
        });
    }

    /// Ends the drag at release: commits the move, the removal or the new
    /// guide, which turns guides on (FR-26); a new guide released outside
    /// the canvas records nothing.
    fn guide_finish(&mut self) {
        let Some(drag) = self.guide_drag.take() else {
            return;
        };
        if !drag.begun || !self.tool_interaction_active() {
            return;
        }
        if drag.existing.is_none() && drag.position.is_none() {
            self.cancel_tool_interaction();
            return;
        }
        self.commit_tool_interaction();
        if drag.existing.is_none() && !self.view_options.guides {
            let _ = self.set_view_options(&ViewOptionsPatch {
                guides: Some(true),
                ..ViewOptionsPatch::default()
            });
        }
    }

    /// The guide drag's cursor and readout for the `Tool` view model
    /// (FR-29); `None` without a drag.
    pub(super) fn guide_tool_state(&self) -> Option<(Cursor, Option<Readout>)> {
        let drag = self.guide_drag.as_ref().filter(|drag| !drag.inert)?;
        let cursor = match drag.axis {
            GuideAxis::Horizontal => Cursor::NsResize,
            GuideAxis::Vertical => Cursor::EwResize,
        };
        let readout = drag
            .position
            .filter(|_| drag.begun)
            .map(|position| Readout {
                kind: ReadoutKind::Guide,
                value: [position, 0.0],
                at: [drag.at.x, drag.at.y],
            });
        Some((cursor, readout))
    }

    /// The grids and the guides, below the tool's overlay (FR-14, FR-25).
    pub(super) fn aids_overlay(&self, out: &mut OverlayList) {
        let Some(doc) = self.document.as_ref() else {
            return;
        };
        let Some(page) = shown_page(doc) else {
            return;
        };
        let view = self.navigation.view();
        let text = self.typesetter.extents(doc);
        super::grid::overlay(doc, page, &self.view_options, view, &text, out);
        let hot = self
            .guide_drag
            .as_ref()
            .and_then(|drag| drag.existing.map(|(id, _)| id).or(drag.created));
        if self.view_options.guides {
            overlay(guides(doc), hot, view, out);
        } else if let Some(hot) = hot {
            // A guide dragged from a ruler shows while guides are hidden
            // (FR-26).
            let dragged: Vec<Guide> = guides(doc)
                .iter()
                .filter(|guide| guide.id() == hot)
                .cloned()
                .collect();
            overlay(&dragged, Some(hot), view, out);
        }
    }
}
