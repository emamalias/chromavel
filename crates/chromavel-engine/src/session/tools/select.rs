//! The select tool (SPEC-EDT-002): clicks, double-clicks into groups,
//! select-behind, the marquee and the selection keys, with hover and selection
//! outlines in the overlay (M3.3); moving, the selection box's handles and
//! the cursors (M3.4). Every selection rule comes from `session::selection`,
//! which `Select` and `SelectAll` use as well, and every transform from
//! `session::transform`, which the transform commands use.

use std::collections::HashSet;
use std::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_2};

use chromavel_core::{
    Affine, Color, Document, HitScope, Label, NodeId, Op, ParentRef, Point, Rect, RectMode, Vec2,
};
use chromavel_render::{OverlayItem, OverlayList};

use super::{ReparentCache, SnapCache, Tool, ToolContext, ToolInput, ToolView};
use crate::protocol::{
    Command, Cursor, Modifiers, PointerButton, PointerType, Readout, ReadoutKind, SelectMode,
};
use crate::session::artboards::Root;
use crate::session::resolvers::{LABELS, counted};
use crate::session::selection;
use crate::session::snap::{self, Axes, Sides, Snap};
use crate::session::transform::{self, Handle, OrientedBox, Plan};
use crate::session::viewport::Viewport;

/// The edge length of a handle, CSS px (FR-34).
pub const HANDLE_SIZE: f64 = 8.0;
/// A handle is hit within this many CSS px of its center with a mouse, and
/// with touch or a pen (FR-34).
pub const HANDLE_HIT: (f64, f64) = (6.0, 12.0);
/// Below this length of the selection box along an axis, CSS px, the edge
/// handles that move that axis are hidden (FR-34).
pub const EDGE_HANDLES_MIN: f64 = 24.0;
/// Below this length along either axis, CSS px, only moving is offered (FR-34).
pub const HANDLES_MIN: f64 = 8.0;
/// The rotation zone's distance from a corner, outside the box, CSS px (FR-28).
pub const ROTATION_ZONE: (f64, f64) = (4.0, 20.0);
/// `Shift` snaps rotations to multiples of this many degrees (FR-28).
pub const ROTATION_STEP: f64 = 15.0;
/// The smallest extent a resize leaves along an axis it changes, page units
/// (FR-27).
pub const MIN_SIZE: f64 = 1.0;

/// Page units an arrow key nudges by, and with `Shift` (FR-29).
pub const NUDGE: (f64, f64) = (1.0, 10.0);
/// A nudge within this many milliseconds of the previous one extends its
/// undo step (FR-29).
pub const NUDGE_BURST_MS: f64 = 500.0;

/// Above this many selected nodes only the bounding box is outlined (FR-15).
pub const OUTLINE_LIMIT: usize = 200;

/// The accent of `apps/web/DESIGN.md`, `#b5179e`.
pub(in crate::session) fn accent() -> Color {
    Color::from_rgba8(0xb5, 0x17, 0x9e, 0xff)
}

/// The marquee's fill: the accent at 10 % alpha.
fn marquee_fill() -> Color {
    Color::from_rgba8(0xb5, 0x17, 0x9e, 0x1a)
}

/// What a click does at release (FR-8, FR-9).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OnClick {
    /// Nothing more: the press decided.
    Nothing,
    /// Reduce a multi-selection to this node.
    Reduce(NodeId),
    /// Remove this node (Shift-click on a selected node).
    Remove(NodeId),
    /// Clear the selection (a click on nothing).
    Clear,
    /// Select the node behind (`Alt`-click).
    Behind,
}

/// What a press on the selection box took hold of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Grab {
    /// A resize handle (FR-21).
    Handle(Handle),
    /// The rotation zone of a corner (FR-28).
    Rotate,
}

/// A press in progress.
#[derive(Clone, Debug, PartialEq)]
struct Pressed {
    /// What its release does.
    action: OnClick,
    /// Nothing selectable was hit: a drag draws a marquee (FR-10).
    empty: bool,
    /// The node a click there selects, if any.
    target: Option<NodeId>,
    /// A handle or the rotation zone, which a drag resizes or rotates with.
    grab: Option<Grab>,
    /// Shift was held: the marquee adds.
    shift: bool,
    /// The selection at the press.
    base: Vec<NodeId>,
}

/// A marquee being dragged (FR-10), in canvas CSS px.
#[derive(Clone, Debug, PartialEq)]
struct Marquee {
    start: Point,
    current: Point,
    /// The selection at the press.
    base: Vec<NodeId>,
    /// Adds to `base` (Shift at the press).
    add: bool,
}

/// What a transform gesture does.
#[derive(Clone, Debug, PartialEq)]
enum Kind {
    /// Moves (FR-20).
    Move,
    /// Resizes by a handle (FR-21).
    Resize {
        /// The selection box at the drag's start.
        bounds: OrientedBox,
        handle: Handle,
        /// The press's offset from the handle, in box units: kept, so that
        /// the box does not jump (FR-21).
        offset: Vec2,
        /// Proportional without `Shift` (FR-25).
        proportional: bool,
        /// Proportional whatever the modifiers: a text node's corner (FR-24).
        forced: bool,
        /// The smallest box (FR-27).
        min: (f64, f64),
    },
    /// Rotates about the box's center (FR-28).
    Rotate {
        /// The selection box's center, in page space.
        center: Point,
        /// The pointer's angle about the center at the press, radians.
        start_angle: f64,
        /// The box's rotation at the drag's start, radians.
        base: f64,
    },
}

/// A transform gesture in progress: moving, resizing or rotating.
#[derive(Clone, Debug, PartialEq)]
struct Transforming {
    kind: Kind,
    /// The transformed nodes at the drag's start: the copies with `Alt`.
    plan: Plan,
    /// The duplicate's ops, before the move's in every preview.
    prefix: Vec<Op>,
    /// The undo step's name.
    label: Label,
    /// The press, in canvas CSS px.
    start: Point,
    /// The pointer, in canvas CSS px.
    position: Point,
    /// The nodes the gesture changes, never snap candidates (SPEC-EDT-011
    /// FR-32): the copies with `Alt`.
    exclude: Vec<NodeId>,
    /// The union of the moved nodes' page bounds at the drag's start, for
    /// snapping a move (SPEC-EDT-011 FR-34).
    bounds: Option<Rect>,
    /// The moved top-level nodes, in document order: the copies with `Alt`.
    /// Empty when resizing or rotating (SPEC-EDT-012 FR-30, FR-35).
    roots: Vec<Root>,
    /// The parents `roots` can get.
    targets: ReparentCache,
    /// The artboards that moved nodes enter in the current preview
    /// (SPEC-EDT-012 FR-34).
    entered: Vec<NodeId>,
    /// The modifier keys of the last event.
    modifiers: Modifiers,
    /// The last event's preview applied.
    previewed: bool,
}

/// A burst of nudges (FR-29): one interaction that later nudges extend.
#[derive(Clone, Debug, PartialEq)]
struct Nudge {
    plan: Plan,
    /// The burst's displacement so far, in page units.
    delta: Vec2,
    /// The undo step's name.
    label: Label,
    /// The time of the last nudge, on the host clock.
    last: Option<f64>,
}

/// The selection box on the canvas, with the handles it offers (FR-34).
#[derive(Clone, Debug, PartialEq)]
struct Frame {
    bounds: OrientedBox,
    handles: Vec<Handle>,
    rotate: bool,
}

/// Selects and transforms nodes by pointer and keyboard.
#[derive(Debug, Default)]
pub struct SelectTool {
    /// `Some` while pressed, until a drag starts.
    pressed: Option<Pressed>,
    marquee: Option<Marquee>,
    gesture: Option<Transforming>,
    /// The gesture's readout (FR-31).
    readout: Option<Readout>,
    /// The burst of nudges in progress.
    nudge: Option<Nudge>,
    /// The cursor for the hover position or the gesture.
    cursor: Cursor,
    /// Where the pointer hovers, with no gesture in progress.
    hover_at: Option<Point>,
    /// The node a click there would select (FR-14).
    hover: Option<NodeId>,
    /// The selection before the first press of the latest click sequence
    /// (SPEC-TYP-002 FR-4).
    before_clicks: Vec<NodeId>,
    /// The gesture's snap targets (SPEC-EDT-011).
    snap: SnapCache,
    /// The guide under the hover position (SPEC-EDT-011 FR-27).
    hover_guide: Option<chromavel_core::GuideId>,
}

impl SelectTool {
    /// The tool's ID.
    pub const ID: &'static str = "chromavel.tool.select";

    /// The node a click at `position` selects (FR-3, FR-6): the frontmost
    /// hit at the scope, unless that is an artboard's background.
    fn target(ctx: &ToolContext<'_>, position: Point, deep: bool) -> Option<NodeId> {
        let view = ctx.view();
        let doc = view.document?;
        let scope = selection::hit_scope(doc, view.selection, deep);
        let front = *ctx.hit(position, scope).first()?;
        (!selection::is_artboard(doc, front)).then_some(front)
    }

    /// FR-4: on a single selected group, its direct child under the pointer.
    fn enter(ctx: &ToolContext<'_>, position: Point) -> Option<NodeId> {
        let view = ctx.view();
        let doc = view.document?;
        let [group] = view.selection else {
            return None;
        };
        let group = *group;
        if !matches!(
            doc.node(group)?.kind(),
            chromavel_core::NodeKind::Group(_) | chromavel_core::NodeKind::Unknown(_)
        ) {
            return None;
        }
        ctx.hit(position, HitScope::Within(group))
            .into_iter()
            .find(|&id| doc.parent(id) == Some(ParentRef::Node(group)))
    }

    fn press(
        ctx: &mut ToolContext<'_>,
        position: Point,
        modifiers: Modifiers,
        clicks: u32,
        before_clicks: &[NodeId],
    ) -> OnClick {
        let plain = !modifiers.shift && !modifiers.alt && !modifiers.command;
        if plain && clicks >= 2 {
            // SPEC-TYP-002 FR-4: a double-click on the text node that was the
            // only one selected before the clicks edits it.
            if let [text] = *before_clicks
                && ctx.view().selection == [text]
                && Self::target(ctx, position, false) == Some(text)
                && ctx.text_editable(text)
                && ctx.begin_text_edit_at(text, position, clicks)
            {
                return OnClick::Nothing;
            }
            if let Some(child) = Self::enter(ctx, position) {
                ctx.select(&[child], SelectMode::Replace);
                return OnClick::Nothing;
            }
            if ctx.view().selection.len() == 1 {
                // A double-click inside a group that hits nothing in it keeps
                // the selection; elsewhere it is an ordinary press.
                let inside = Self::target(ctx, position, false);
                if inside.is_some_and(|id| ctx.view().selection.contains(&id)) {
                    return OnClick::Nothing;
                }
            }
        }
        let target = Self::target(ctx, position, modifiers.command);
        Self::press_on(ctx, target, modifiers)
    }

    /// FR-8, FR-9: a press on `target`, or on nothing selectable.
    fn press_on(
        ctx: &mut ToolContext<'_>,
        target: Option<NodeId>,
        modifiers: Modifiers,
    ) -> OnClick {
        if modifiers.alt {
            return OnClick::Behind;
        }
        let Some(target) = target else {
            return if modifiers.shift {
                OnClick::Nothing
            } else {
                OnClick::Clear
            };
        };
        let selected = ctx.view().selection.contains(&target);
        match (modifiers.shift, selected) {
            (false, false) => {
                ctx.select(&[target], SelectMode::Replace);
                OnClick::Nothing
            }
            (false, true) if ctx.view().selection.len() > 1 => OnClick::Reduce(target),
            (false, true) => OnClick::Nothing,
            (true, false) => {
                ctx.select(&[target], SelectMode::Add);
                OnClick::Nothing
            }
            (true, true) => OnClick::Remove(target),
        }
    }

    /// SPEC-EDT-012 FR-27: a press on the label of the artboard `id` is a
    /// press on that artboard. The artboard tool hands its label gestures over
    /// here (FR-28).
    pub(super) fn press_label(
        &mut self,
        ctx: &mut ToolContext<'_>,
        id: NodeId,
        modifiers: Modifiers,
    ) {
        self.hover = None;
        self.hover_at = None;
        let base = ctx.view().selection.to_vec();
        let action = Self::press_on(ctx, Some(id), modifiers);
        self.pressed = Some(Pressed {
            action,
            empty: false,
            target: Some(id),
            grab: None,
            shift: modifiers.shift,
            base,
        });
    }

    /// FR-10: selects what the marquee covers.
    fn update_marquee(ctx: &mut ToolContext<'_>, marquee: &Marquee, modifiers: Modifiers) {
        let Some(doc) = ctx.view().document else {
            return;
        };
        let scope = selection::hit_scope(doc, &marquee.base, modifiers.command);
        let mode = if modifiers.alt {
            RectMode::Contain
        } else {
            RectMode::Intersect
        };
        let hits: Vec<NodeId> = ctx
            .query_rect(marquee.start, marquee.current, mode, scope)
            .into_iter()
            .filter(|&id| !selection::is_artboard(doc, id))
            .collect();
        if marquee.add {
            ctx.select(&marquee.base, SelectMode::Replace);
            ctx.select(&hits, SelectMode::Add);
        } else {
            ctx.select(&hits, SelectMode::Replace);
        }
    }

    /// FR-14: the node a click at the hover position would select, unless
    /// it is selected.
    fn update_hover(&mut self, ctx: &ToolContext<'_>, modifiers: Modifiers) {
        let target = self
            .hover_at
            .and_then(|position| Self::target(ctx, position, modifiers.command));
        self.hover = target.filter(|id| !ctx.view().selection.contains(id));
        self.cursor = self.hover_at.map_or(Cursor::Default, |position| {
            Self::cursor_at(ctx, position, modifiers)
        });
        // SPEC-EDT-011 FR-27: a guide under the pointer, where no handle is,
        // takes the press.
        self.hover_guide = self.hover_at.and_then(|position| {
            if grab(&ctx.view(), position, HANDLE_HIT.0).is_some() {
                return None;
            }
            ctx.guide_at(position, PointerType::Mouse)
        });
        if let Some(axis) = self.hover_guide.and_then(|id| guide_axis(&ctx.view(), id)) {
            self.hover = None;
            self.cursor = guide_cursor(axis);
        } else if let Some(label) = self
            .hover_at
            .filter(|&position| grab(&ctx.view(), position, HANDLE_HIT.0).is_none())
            .and_then(|position| ctx.artboard_label_at(position))
        {
            // SPEC-EDT-012 FR-29; `cursor_at` gave the arrow.
            self.hover = Some(label).filter(|id| !ctx.view().selection.contains(id));
        }
    }

    /// The cursor over the canvas point `position` with no gesture in
    /// progress (section 8).
    fn cursor_at(ctx: &ToolContext<'_>, position: Point, modifiers: Modifiers) -> Cursor {
        let target = Self::target(ctx, position, modifiers.command);
        let view = ctx.view();
        {
            match (grab(&view, position, HANDLE_HIT.0), frame(&view)) {
                (Some(Grab::Handle(handle)), Some(frame)) => handle_cursor(&frame.bounds, handle),
                (Some(Grab::Rotate), _) => Cursor::Rotate,
                // SPEC-EDT-012 FR-29: a label takes the press before a node.
                _ if ctx.artboard_label_at(position).is_some() => Cursor::Default,
                _ if !view.read_only
                    && target.is_some_and(|id| {
                        view.selection.contains(&id)
                            && view
                                .document
                                .is_some_and(|doc| selection::selectable(doc, id))
                    }) =>
                {
                    Cursor::Move
                }
                _ => Cursor::Default,
            }
        }
    }

    /// FR-20: begins moving the selection, or its copies with `Alt`. `None`
    /// when nothing can move: nothing transformable, or a read-only session.
    fn start_move(
        ctx: &mut ToolContext<'_>,
        pressed: &Pressed,
        start: Point,
        modifiers: Modifiers,
    ) -> Option<Transforming> {
        // An `Alt`-press leaves the selection to its release (FR-9): a drag
        // selects the pressed node first, as a press without `Alt` would.
        if let Some(target) = pressed.target
            && !ctx.view().selection.contains(&target)
        {
            let mode = if pressed.shift {
                SelectMode::Add
            } else {
                SelectMode::Replace
            };
            ctx.select(&[target], mode);
        }
        let view = ctx.view();
        if view.read_only {
            return None;
        }
        let doc = view.document?;
        let ids = transform::transformable(doc, view.selection);
        if ids.is_empty() {
            return None;
        }
        let extents = view.text.extents(doc);
        let plan = Plan::new(doc, &ids, &extents);
        let bounds = ids
            .iter()
            .filter_map(|&id| snap::page_bounds(doc, id, &extents))
            .reduce(|a, b| a.union(b));
        let mut roots: Vec<Root> = ids
            .iter()
            .filter_map(|&id| Root::new(doc, id, &extents))
            .collect();
        let (plan, prefix, label, copies) = if modifiers.alt {
            let resolution = ctx
                .resolve(&Command::Duplicate {
                    ids: Some(ids.clone()),
                })
                .ok()?;
            if resolution.created.len() != ids.len() {
                return None;
            }
            let pairs: Vec<(NodeId, NodeId)> = ids
                .iter()
                .copied()
                .zip(resolution.created.iter().copied())
                .collect();
            for root in &mut roots {
                if let Some((_, copy)) = pairs.iter().find(|(id, _)| *id == root.id) {
                    root.id = *copy;
                }
            }
            (
                plan.renamed(&pairs),
                resolution.ops,
                counted(LABELS[6], ids.len()),
                Some(resolution.created),
            )
        } else {
            (plan, Vec::new(), counted(LABELS[9], ids.len()), None)
        };
        ctx.begin_interaction().ok()?;
        let exclude = copies.clone().unwrap_or(ids);
        if let Some(copies) = copies {
            ctx.preview(prefix.clone(), label.clone()).ok()?;
            ctx.select(&copies, SelectMode::Replace);
        }
        Some(Transforming {
            kind: Kind::Move,
            plan,
            prefix,
            label,
            start,
            position: start,
            exclude,
            bounds,
            roots,
            targets: ReparentCache::default(),
            entered: Vec::new(),
            modifiers,
            previewed: false,
        })
    }

    /// FR-21 – FR-28: begins resizing by a handle or rotating. `None` when
    /// nothing can transform.
    fn start_grab(
        ctx: &mut ToolContext<'_>,
        grab: Grab,
        start: Point,
        modifiers: Modifiers,
    ) -> Option<Transforming> {
        let view = ctx.view();
        let frame = frame(&view)?;
        let doc = view.document?;
        let ids = transform::transformable(doc, view.selection);
        let plan = Plan::new(doc, &ids, &view.text.extents(doc));
        let bounds = frame.bounds;
        let page = view.viewport.screen_to_page(start);
        let (kind, label) = match grab {
            Grab::Handle(handle) => {
                let unit = handle.unit();
                let at = Point::new(unit.x * bounds.size.width, unit.y * bounds.size.height);
                let offset = bounds.to_box(page)? - at;
                let single_text = matches!(ids.as_slice(), [id] if doc.node(*id).is_some_and(
                    |node| matches!(node.kind(), chromavel_core::NodeKind::Text(_))
                ));
                let min_height = if transform::is_single_line(doc, &ids) {
                    0.0
                } else {
                    MIN_SIZE
                };
                (
                    Kind::Resize {
                        bounds,
                        handle,
                        offset,
                        proportional: transform::proportional_by_default(doc, &ids),
                        forced: single_text && handle.is_corner(),
                        min: (MIN_SIZE, min_height),
                    },
                    counted(LABELS[10], ids.len()),
                )
            }
            Grab::Rotate => {
                let center = bounds.center();
                let arm = page - center;
                (
                    Kind::Rotate {
                        center,
                        start_angle: arm.y.atan2(arm.x),
                        base: bounds.rotation(),
                    },
                    counted(LABELS[11], ids.len()),
                )
            }
        };
        ctx.begin_interaction().ok()?;
        Some(Transforming {
            kind,
            plan,
            prefix: Vec::new(),
            label,
            start,
            position: start,
            exclude: ids,
            bounds: None,
            roots: Vec::new(),
            targets: ReparentCache::default(),
            entered: Vec::new(),
            modifiers,
            previewed: false,
        })
    }

    /// Previews the gesture with the pointer at `position` and `modifiers`,
    /// snapped unless `Mod` is held (SPEC-EDT-011 FR-30), and returns its
    /// readout (FR-31).
    fn update_gesture(
        ctx: &mut ToolContext<'_>,
        cache: &mut SnapCache,
        moving: &mut Transforming,
        modifiers: Modifiers,
    ) -> Option<Readout> {
        moving.modifiers = modifiers;
        moving.previewed = false;
        let viewport = *ctx.view().viewport;
        let pointer = viewport.screen_to_page(moving.position);
        let snapping = !modifiers.command;
        let mut snapped = Snap::default();
        let (gesture, kind, value) = match &moving.kind {
            Kind::Move => {
                // FR-20, constrained with `Shift`.
                let mut delta = pointer - viewport.screen_to_page(moving.start);
                let mut axes = Axes::BOTH;
                if modifiers.shift {
                    delta = constrain(delta);
                    // SPEC-EDT-011 FR-34: only the constrained axis; a
                    // diagonal does not snap.
                    axes = match (delta.x == 0.0, delta.y == 0.0) {
                        (false, true) => Axes::X,
                        (true, false) => Axes::Y,
                        _ => Axes::NONE,
                    };
                }
                if snapping && let Some(bounds) = moving.bounds {
                    snapped = cache
                        .get(ctx, &moving.exclude)
                        .snap_box(bounds + delta, axes);
                    delta += snapped.delta;
                }
                (
                    Affine::translate(delta),
                    ReadoutKind::Move,
                    [delta.x, delta.y],
                )
            }
            Kind::Resize {
                bounds,
                handle,
                offset,
                proportional,
                forced,
                min,
            } => {
                let mut point = bounds.to_box(pointer)? - *offset;
                let proportional = *forced || (*proportional != modifiers.shift);
                if snapping && upright(bounds) {
                    let targets = cache.get(ctx, &moving.exclude);
                    let (snap, by) = snap_resize(
                        targets,
                        bounds,
                        *handle,
                        point,
                        proportional,
                        modifiers.alt,
                        *min,
                    );
                    point += by;
                    snapped = snap;
                }
                let (anchor, sx, sy) =
                    resize(bounds, *handle, point, proportional, modifiers.alt, *min);
                (
                    transform::scale_about(bounds, anchor, sx, sy),
                    ReadoutKind::Size,
                    [
                        (sx * bounds.size.width).abs(),
                        (sy * bounds.size.height).abs(),
                    ],
                )
            }
            Kind::Rotate {
                center,
                start_angle,
                base,
            } => {
                // FR-28, `Shift` snapping the box's rotation to 15° steps.
                let arm = pointer - *center;
                let mut angle = arm.y.atan2(arm.x) - start_angle;
                if modifiers.shift {
                    let step = ROTATION_STEP.to_radians();
                    angle = ((base + angle) / step).round() * step - base;
                }
                (
                    Affine::rotate_about(angle, *center),
                    ReadoutKind::Angle,
                    [degrees(base + angle), 0.0],
                )
            }
        };
        ctx.show_snap(snapped);
        // SPEC-EDT-012 FR-30, FR-31: from the snapped position.
        let reparented = if moving.roots.is_empty() {
            Vec::new()
        } else {
            moving
                .targets
                .get(ctx, &moving.exclude)
                .map(|targets| targets.reparent(&moving.roots, gesture.translation()))
                .unwrap_or_default()
        };
        let mut entered: Vec<NodeId> = reparented
            .iter()
            .filter_map(|node| match node.target {
                ParentRef::Node(artboard) => Some(artboard),
                ParentRef::Page(_) => None,
            })
            .collect();
        entered.sort_unstable();
        entered.dedup();
        let elsewhere: HashSet<NodeId> = reparented.iter().map(|node| node.id).collect();
        let mut ops = moving.prefix.clone();
        ops.extend(
            moving
                .plan
                .ops(gesture)
                .into_iter()
                .filter(|op| !matches!(op, Op::SetProps { id, .. } if elsewhere.contains(id))),
        );
        ops.extend(reparented.into_iter().flat_map(|node| node.ops));
        // A preview that fails keeps the previous one (SPEC-EDT-003 FR-16).
        if ctx.preview(ops, moving.label.clone()).is_ok() {
            moving.entered = entered;
            moving.previewed = true;
        }
        Some(Readout {
            kind,
            value,
            at: [moving.position.x, moving.position.y],
        })
    }

    /// Commits a burst of nudges, if one is open (FR-29).
    fn end_nudge(&mut self, ctx: &mut ToolContext<'_>) {
        if self.nudge.take().is_some() && ctx.interaction_active() {
            ctx.commit_interaction();
        }
    }

    /// FR-29: an arrow key nudges the selection, extending the burst when it
    /// comes within [`NUDGE_BURST_MS`] of the previous nudge. `false` for
    /// other keys.
    fn nudge(&mut self, ctx: &mut ToolContext<'_>, key: &str, modifiers: Modifiers) -> bool {
        let direction = match key {
            "ArrowLeft" => Vec2::new(-1.0, 0.0),
            "ArrowRight" => Vec2::new(1.0, 0.0),
            "ArrowUp" => Vec2::new(0.0, -1.0),
            "ArrowDown" => Vec2::new(0.0, 1.0),
            _ => return false,
        };
        if modifiers.command {
            return false;
        }
        // Ignored during a pointer gesture.
        if self.pressed.is_some() || self.marquee.is_some() || self.gesture.is_some() {
            return true;
        }
        let time = ctx.time();
        let continues = ctx.interaction_active()
            && self.nudge.as_ref().is_some_and(|nudge| {
                matches!((nudge.last, time), (Some(last), Some(now)) if now - last <= NUDGE_BURST_MS)
            });
        if !continues {
            self.end_nudge(ctx);
            let view = ctx.view();
            let Some(doc) = view.document else {
                return true;
            };
            let ids = transform::transformable(doc, view.selection);
            if ids.is_empty() || view.read_only {
                return true;
            }
            let plan = Plan::new(doc, &ids, &view.text.extents(doc));
            let label = counted(LABELS[9], ids.len());
            if ctx.begin_interaction().is_err() {
                return true;
            }
            self.nudge = Some(Nudge {
                plan,
                delta: Vec2::ZERO,
                label,
                last: time,
            });
        }
        if let Some(nudge) = self.nudge.as_mut() {
            let step = if modifiers.shift { NUDGE.1 } else { NUDGE.0 };
            nudge.delta += direction * step;
            nudge.last = time;
            // Nudges never snap (SPEC-EDT-011 FR-38).
            let ops = nudge.plan.ops(Affine::translate(nudge.delta));
            let _ = ctx.preview(ops, nudge.label.clone());
        }
        true
    }

    fn click(ctx: &mut ToolContext<'_>, action: OnClick, position: Point, modifiers: Modifiers) {
        match action {
            OnClick::Nothing => {}
            OnClick::Reduce(id) => ctx.select(&[id], SelectMode::Replace),
            OnClick::Remove(id) => ctx.select(&[id], SelectMode::Remove),
            OnClick::Clear => ctx.select(&[], SelectMode::Replace),
            OnClick::Behind => {
                let view = ctx.view();
                let Some(doc) = view.document else {
                    return;
                };
                let scope = selection::hit_scope(doc, view.selection, modifiers.command);
                // SPEC-EDT-012 FR-27: an artboard's label is in front of what
                // lies under it.
                let hits: Vec<NodeId> = ctx
                    .artboard_label_at(position)
                    .into_iter()
                    .chain(
                        ctx.hit(position, scope)
                            .into_iter()
                            .filter(|&id| !selection::is_artboard(doc, id)),
                    )
                    .collect();
                let next = selection::behind(&hits, view.selection);
                ctx.select(&next.into_iter().collect::<Vec<_>>(), SelectMode::Replace);
            }
        }
    }

    /// FR-5 and FR-12: Escape, `Tab`, `Enter` and their Shift forms.
    fn key(ctx: &mut ToolContext<'_>, key: &str, modifiers: Modifiers) {
        let view = ctx.view();
        let Some(doc) = view.document else {
            return;
        };
        if view.selection.is_empty() {
            return;
        }
        let next = match key {
            "Escape" => selection::escape(doc, view.selection),
            "Tab" => selection::sibling(doc, view.selection, !modifiers.shift),
            "Enter" if modifiers.shift => selection::parents(doc, view.selection),
            // SPEC-TYP-002 FR-5: a single text node is edited, all selected.
            "Enter"
                if !modifiers.alt
                    && !modifiers.command
                    && matches!(view.selection, [id] if ctx.text_editable(*id)) =>
            {
                let id = view.selection[0];
                ctx.begin_text_edit(id, 0, usize::MAX);
                return;
            }
            "Enter" => selection::children(doc, view.selection),
            _ => return,
        };
        ctx.select(&next, SelectMode::Replace);
    }
}

impl Tool for SelectTool {
    fn id(&self) -> &str {
        Self::ID
    }

    fn on_input(&mut self, ctx: &mut ToolContext<'_>, input: &ToolInput) {
        // Any input but a key or modifier change ends a burst of nudges
        // (FR-29); a key that does not nudge ends it below.
        if !matches!(input, ToolInput::Key { .. } | ToolInput::Modifiers { .. }) {
            self.end_nudge(ctx);
        }
        match input {
            ToolInput::Press {
                position,
                button: PointerButton::Primary,
                modifiers,
                click_count,
                pointer_type,
                ..
            } => {
                self.hover = None;
                self.hover_at = None;
                let base = ctx.view().selection.to_vec();
                if *click_count <= 1 {
                    self.before_clicks.clone_from(&base);
                }
                let tolerance = if *pointer_type == PointerType::Mouse {
                    HANDLE_HIT.0
                } else {
                    HANDLE_HIT.1
                };
                if let Some(grab) = grab(&ctx.view(), *position, tolerance) {
                    self.pressed = Some(Pressed {
                        action: OnClick::Nothing,
                        empty: false,
                        target: None,
                        grab: Some(grab),
                        shift: modifiers.shift,
                        base,
                    });
                    return;
                }
                // SPEC-EDT-011 FR-27: the session moves the guide.
                self.hover_guide = None;
                if let Some(id) = ctx.guide_at(*position, *pointer_type)
                    && ctx.begin_guide_drag(id)
                {
                    return;
                }
                if let Some(label) = ctx.artboard_label_at(*position) {
                    self.press_label(ctx, label, *modifiers);
                    return;
                }
                let target = Self::target(ctx, *position, modifiers.command);
                let action = Self::press(
                    ctx,
                    *position,
                    *modifiers,
                    *click_count,
                    &self.before_clicks,
                );
                self.pressed = Some(Pressed {
                    action,
                    empty: target.is_none(),
                    target,
                    grab: None,
                    shift: modifiers.shift,
                    base,
                });
            }
            ToolInput::Click {
                position,
                modifiers,
                ..
            } => {
                if let Some(pressed) = self.pressed.take() {
                    Self::click(ctx, pressed.action, *position, *modifiers);
                }
                self.cursor = Self::cursor_at(ctx, *position, *modifiers);
            }
            ToolInput::DragStart {
                start,
                position,
                modifiers,
            } => {
                let Some(pressed) = self.pressed.take() else {
                    return;
                };
                if pressed.empty {
                    let marquee = Marquee {
                        start: *start,
                        current: *position,
                        base: pressed.base,
                        add: pressed.shift,
                    };
                    Self::update_marquee(ctx, &marquee, *modifiers);
                    self.marquee = Some(marquee);
                } else {
                    self.gesture = match pressed.grab {
                        None => Self::start_move(ctx, &pressed, *start, *modifiers),
                        Some(grab) => Self::start_grab(ctx, grab, *start, *modifiers),
                    };
                    if let Some(moving) = self.gesture.as_mut() {
                        moving.position = *position;
                        self.readout =
                            Self::update_gesture(ctx, &mut self.snap, moving, *modifiers);
                        self.cursor = match &moving.kind {
                            Kind::Move => Cursor::Move,
                            Kind::Resize { bounds, handle, .. } => handle_cursor(bounds, *handle),
                            Kind::Rotate { .. } => Cursor::Rotate,
                        };
                    }
                }
            }
            ToolInput::Drag {
                position,
                modifiers,
                ..
            }
            | ToolInput::DragEnd {
                position,
                modifiers,
                ..
            } => {
                if let Some(marquee) = self.marquee.as_mut() {
                    marquee.current = *position;
                    Self::update_marquee(ctx, marquee, *modifiers);
                }
                if let Some(moving) = self.gesture.as_mut() {
                    moving.position = *position;
                    self.readout = Self::update_gesture(ctx, &mut self.snap, moving, *modifiers);
                }
                if matches!(input, ToolInput::DragEnd { .. }) {
                    self.marquee = None;
                    self.readout = None;
                    if self.gesture.take().is_some() {
                        ctx.commit_interaction();
                    }
                    self.snap.clear();
                    self.cursor = Self::cursor_at(ctx, *position, *modifiers);
                }
            }
            ToolInput::Modifiers { modifiers } => {
                if let Some(marquee) = &self.marquee {
                    Self::update_marquee(ctx, marquee, *modifiers);
                } else if let Some(moving) = self.gesture.as_mut() {
                    self.readout = Self::update_gesture(ctx, &mut self.snap, moving, *modifiers);
                } else {
                    self.update_hover(ctx, *modifiers);
                }
            }
            ToolInput::Hover {
                position,
                modifiers,
            } => {
                self.hover_at = Some(*position);
                self.update_hover(ctx, *modifiers);
            }
            ToolInput::Leave => {
                self.hover_at = None;
                self.hover = None;
                self.hover_guide = None;
                if self.gesture.is_none() {
                    self.cursor = Cursor::Default;
                }
            }
            ToolInput::Key {
                key,
                modifiers,
                down: true,
                ..
            } => {
                if !self.nudge(ctx, key, *modifiers) {
                    self.end_nudge(ctx);
                    // Selection keys wait for the gesture in progress to end.
                    if self.gesture.is_none() && self.marquee.is_none() {
                        Self::key(ctx, key, *modifiers);
                    }
                }
            }
            ToolInput::Press { .. } | ToolInput::Key { .. } => {}
        }
    }

    fn overlay(&self, view: &ToolView<'_>, out: &mut OverlayList) {
        let Some(doc) = view.document else {
            return;
        };
        let text = view.text.extents(doc);
        let outline = |id: NodeId, out: &mut OverlayList| {
            outline(doc, &text, view.viewport, id, out);
        };
        // SPEC-EDT-012 FR-34: the artboards that moved nodes enter.
        for &artboard in self.gesture.iter().flat_map(|moving| &moving.entered) {
            outline(artboard, out);
        }
        if let Some(hover) = self.hover
            && !view.selection.contains(&hover)
        {
            outline(hover, out);
        }
        if view.selection.len() <= OUTLINE_LIMIT {
            for &id in view.selection {
                outline(id, out);
            }
        }
        if view.selection.len() > 1
            && let Some(bounds) = transform::selection_box(doc, view.selection, &text)
        {
            polygon(
                bounds.corners().map(|p| view.viewport.page_to_screen(p)),
                out,
            );
        }
        if let Some(frame) = frame(view) {
            for handle in &frame.handles {
                let center = view.viewport.page_to_screen(frame.bounds.at(handle.unit()));
                let half = Vec2::new(HANDLE_SIZE / 2.0, HANDLE_SIZE / 2.0);
                out.push(OverlayItem::Rect {
                    rect: Rect::from_points(center - half, center + half),
                    fill: Some(Color::WHITE),
                    stroke: Some(accent()),
                });
            }
        }
        if let Some(marquee) = &self.marquee {
            out.push(OverlayItem::Rect {
                rect: Rect::from_points(marquee.start, marquee.current),
                fill: Some(marquee_fill()),
                stroke: Some(accent()),
            });
        }
        // SPEC-EDT-011 section 8: the hovered guide in the accent.
        if let Some(guide) = self.hover_guide.and_then(|id| {
            super::super::guides::guides(doc, view.page?)
                .iter()
                .find(|guide| guide.id() == id)
        }) && let Some((from, to)) =
            super::super::guides::line(guide.axis(), guide.position(), view.viewport)
        {
            out.push(OverlayItem::Line {
                from,
                to,
                color: accent(),
            });
        }
    }

    fn cursor(&self) -> Cursor {
        self.cursor
    }

    fn readout(&self) -> Option<Readout> {
        self.readout
    }

    fn rebase(&mut self, ctx: &mut ToolContext<'_>) -> bool {
        let Some(moving) = self.gesture.as_mut() else {
            return false;
        };
        let modifiers = moving.modifiers;
        self.readout = Self::update_gesture(ctx, &mut self.snap, moving, modifiers);
        moving.previewed
    }

    fn cancel(&mut self) {
        self.pressed = None;
        self.marquee = None;
        self.gesture = None;
        self.readout = None;
        self.nudge = None;
        self.snap.clear();
        self.hover_guide = None;
        self.cursor = Cursor::Default;
    }
}

/// The axis of the shown page's guide `id`.
fn guide_axis(
    view: &ToolView<'_>,
    id: chromavel_core::GuideId,
) -> Option<chromavel_core::GuideAxis> {
    super::super::guides::guides(view.document?, view.page?)
        .iter()
        .find(|guide| guide.id() == id)
        .map(chromavel_core::Guide::axis)
}

/// The cursor over a guide of `axis` (SPEC-EDT-011 section 8).
fn guide_cursor(axis: chromavel_core::GuideAxis) -> Cursor {
    match axis {
        chromavel_core::GuideAxis::Horizontal => Cursor::NsResize,
        chromavel_core::GuideAxis::Vertical => Cursor::EwResize,
    }
}

/// FR-15: the node's geometry bounds in its own space, through its
/// local-to-page transform and the viewport, as four lines.
pub(super) fn outline(
    doc: &Document,
    text: &dyn chromavel_core::TextExtents,
    viewport: &Viewport,
    id: NodeId,
    out: &mut OverlayList,
) {
    let (Some(bounds), Some(to_page)) = (doc.geometry_bounds(id, text), doc.local_to_page(id))
    else {
        return;
    };
    let corners = [
        Point::new(bounds.x0, bounds.y0),
        Point::new(bounds.x1, bounds.y0),
        Point::new(bounds.x1, bounds.y1),
        Point::new(bounds.x0, bounds.y1),
    ]
    .map(|corner| viewport.page_to_screen(to_page * corner));
    polygon(corners, out);
}

/// A closed outline through `corners`, in canvas CSS px.
fn polygon(corners: [Point; 4], out: &mut OverlayList) {
    for (index, &from) in corners.iter().enumerate() {
        let to = corners[(index + 1) % corners.len()];
        out.push(OverlayItem::Line {
            from,
            to,
            color: accent(),
        });
    }
}

/// The selection box with the handles it offers (FR-34): only when every
/// selected node is transformable (FR-33) and the session can change.
fn frame(view: &ToolView<'_>) -> Option<Frame> {
    let doc = view.document?;
    if view.read_only || view.selection.is_empty() {
        return None;
    }
    if transform::transformable(doc, view.selection).len() != view.selection.len() {
        return None;
    }
    let bounds = transform::selection_box(doc, view.selection, &view.text.extents(doc))?;
    let zoom = view.viewport.zoom;
    let (width, height) = (bounds.size.width * zoom, bounds.size.height * zoom);
    let single_text = matches!(view.selection, [id] if doc.node(*id).is_some_and(|node| {
        matches!(node.kind(), chromavel_core::NodeKind::Text(_))
    }));
    let edges = |handle: Handle| match handle.axes() {
        (true, false) => width >= EDGE_HANDLES_MIN,
        (false, true) => height >= EDGE_HANDLES_MIN && !single_text,
        _ => true,
    };
    let handles: Vec<Handle> = if width >= HANDLES_MIN && height >= HANDLES_MIN {
        Handle::ALL.into_iter().filter(|&h| edges(h)).collect()
    } else if transform::is_single_line(doc, view.selection)
        && (width >= HANDLES_MIN || height >= HANDLES_MIN)
    {
        // A line along an axis keeps the edge handles along its length.
        let along = (width >= HANDLES_MIN, height >= HANDLES_MIN);
        Handle::ALL
            .into_iter()
            .filter(|h| !h.is_corner() && h.axes() == along)
            .collect()
    } else {
        Vec::new()
    };
    let rotate = width >= HANDLES_MIN && height >= HANDLES_MIN;
    Some(Frame {
        bounds,
        handles,
        rotate,
    })
}

/// What a press at the canvas point `position` takes hold of on the
/// selection box: the nearest handle within `tolerance` CSS px, else a
/// corner's rotation zone (FR-28, FR-34).
fn grab(view: &ToolView<'_>, position: Point, tolerance: f64) -> Option<Grab> {
    let frame = frame(view)?;
    let screen = |unit: Point| view.viewport.page_to_screen(frame.bounds.at(unit));
    let nearest = frame
        .handles
        .iter()
        .map(|&handle| (handle, (screen(handle.unit()) - position).hypot()))
        .filter(|&(_, distance)| distance <= tolerance)
        .min_by(|a, b| a.1.total_cmp(&b.1));
    if let Some((handle, _)) = nearest {
        return Some(Grab::Handle(handle));
    }
    if !frame.rotate {
        return None;
    }
    let inside = frame
        .bounds
        .to_box(view.viewport.screen_to_page(position))
        .is_some_and(|p| {
            (0.0..=frame.bounds.size.width).contains(&p.x)
                && (0.0..=frame.bounds.size.height).contains(&p.y)
        });
    let near_corner = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]
        .into_iter()
        .any(|(x, y)| {
            let distance = (screen(Point::new(x, y)) - position).hypot();
            (ROTATION_ZONE.0..=ROTATION_ZONE.1).contains(&distance)
        });
    (!inside && near_corner).then_some(Grab::Rotate)
}

/// The resize cursor nearest to `handle`'s direction from the box's center on
/// screen, in 45° steps (section 8).
fn handle_cursor(bounds: &OrientedBox, handle: Handle) -> Cursor {
    let unit = handle.unit();
    let [a, b, c, d, ..] = bounds.frame.as_coeffs();
    let (u, v) = (2.0 * unit.x - 1.0, 2.0 * unit.y - 1.0);
    let direction = Vec2::new(a * u + c * v, b * u + d * v);
    let degrees = direction
        .y
        .atan2(direction.x)
        .to_degrees()
        .rem_euclid(180.0);
    match degrees {
        d if !(22.5..157.5).contains(&d) => Cursor::EwResize,
        d if d < 67.5 => Cursor::NwseResize,
        d if d < 112.5 => Cursor::NsResize,
        _ => Cursor::NeswResize,
    }
}

/// Whether `bounds` is upright on the page: its frame turns it by a
/// multiple of 90° (SPEC-EDT-011 FR-36).
fn upright(bounds: &OrientedBox) -> bool {
    let quarter = bounds.rotation() / FRAC_PI_2;
    (quarter - quarter.round()).abs() < 1e-9
}

/// SPEC-EDT-011 FR-36: snaps the sides of the upright `bounds` that a resize
/// by `handle` to the box-space point `point` drags, and returns the snap with
/// the correction of `point`, in box units. With proportions kept only the
/// axis that decides the size is matched.
fn snap_resize(
    targets: &snap::Targets,
    bounds: &OrientedBox,
    handle: Handle,
    point: Point,
    proportional: bool,
    from_center: bool,
    min: (f64, f64),
) -> (Snap, Vec2) {
    let (anchor, sx, sy) = resize(bounds, handle, point, proportional, from_center, min);
    let (moves_x, moves_y) = handle.axes();
    let (use_x, use_y) = if proportional && handle.is_corner() {
        // The axis with the larger free factor decides the size.
        let (_, fx, fy) = resize(bounds, handle, point, false, from_center, min);
        (fx.abs() >= fy.abs(), fx.abs() < fy.abs())
    } else if proportional {
        (moves_x, !moves_x && moves_y)
    } else {
        (moves_x, moves_y)
    };
    let gesture = transform::scale_about(bounds, anchor, sx, sy);
    let Some(rect) = bounds
        .corners()
        .map(|corner| gesture * corner)
        .into_iter()
        .map(|p| Rect::from_points(p, p))
        .reduce(|a, b| a.union(b))
    else {
        return (Snap::default(), Vec2::ZERO);
    };
    let dragged = gesture * bounds.at(handle.unit());
    let [a, b, c, d, ..] = bounds.frame.as_coeffs();
    let (column_x, column_y) = (Vec2::new(a, b), Vec2::new(c, d));
    let mut sides = Sides::default();
    // The page side that a box axis's dragged side lies on.
    let mut side = |column: Vec2| {
        if column.x.abs() > column.y.abs() {
            if (dragged.x - rect.x1).abs() < (dragged.x - rect.x0).abs() {
                sides.right = true;
            } else {
                sides.left = true;
            }
        } else if (dragged.y - rect.y1).abs() < (dragged.y - rect.y0).abs() {
            sides.bottom = true;
        } else {
            sides.top = true;
        }
    };
    if use_x {
        side(column_x);
    }
    if use_y {
        side(column_y);
    }
    let snap = targets.snap_sides(rect, sides);
    // The frame's columns are orthonormal: its inverse is its transpose.
    let by = Vec2::new(
        if use_x { snap.delta.dot(column_x) } else { 0.0 },
        if use_y { snap.delta.dot(column_y) } else { 0.0 },
    );
    (snap, by)
}

/// FR-20, `Shift`: `delta` along the nearest of the horizontal, vertical and
/// 45° directions.
fn constrain(delta: Vec2) -> Vec2 {
    const DIRECTIONS: [(f64, f64); 4] = [
        (1.0, 0.0),
        (FRAC_1_SQRT_2, FRAC_1_SQRT_2),
        (0.0, 1.0),
        (-FRAC_1_SQRT_2, FRAC_1_SQRT_2),
    ];
    DIRECTIONS
        .iter()
        .map(|&(x, y)| {
            let direction = Vec2::new(x, y);
            direction * delta.dot(direction)
        })
        .min_by(|a, b| (delta - *a).hypot2().total_cmp(&(delta - *b).hypot2()))
        .unwrap_or(delta)
}

/// `radians` in degrees within (−180, 180].
fn degrees(radians: f64) -> f64 {
    let degrees = radians.to_degrees().rem_euclid(360.0);
    if degrees > 180.0 {
        degrees - 360.0
    } else {
        degrees
    }
}

/// FR-21, FR-25 – FR-27: the anchor (box space) and factors that resize
/// `bounds` by `handle` to the box-space point `point`.
fn resize(
    bounds: &OrientedBox,
    handle: Handle,
    point: Point,
    proportional: bool,
    from_center: bool,
    min: (f64, f64),
) -> (Point, f64, f64) {
    let size = bounds.size;
    let unit = handle.unit();
    let opposite = handle.opposite().unit();
    let (moves_x, moves_y) = handle.axes();
    // The opposite handle's coordinate along a moved axis, else the center line.
    let anchor = |moves: bool, opposite: f64, extent: f64| {
        if from_center || !moves {
            0.5 * extent
        } else {
            opposite * extent
        }
    };
    let ax = anchor(moves_x, opposite.x, size.width);
    let ay = anchor(moves_y, opposite.y, size.height);
    let factor = |moves: bool, to: f64, anchor: f64, handle: f64| {
        let span = handle - anchor;
        if moves && span.abs() > f64::EPSILON {
            (to - anchor) / span
        } else {
            1.0
        }
    };
    let mut sx = factor(moves_x, point.x, ax, unit.x * size.width);
    let mut sy = factor(moves_y, point.y, ay, unit.y * size.height);
    if proportional {
        if handle.is_corner() {
            let largest = sx.abs().max(sy.abs());
            sx = largest.copysign(sx);
            sy = largest.copysign(sy);
        } else if moves_x {
            sy = sx.abs();
        } else {
            sx = sy.abs();
        }
    }
    // FR-27: at least the minimum along a changed axis, keeping the side
    // of the anchor the pointer is on, so that the box flips once past it.
    let clamp = |factor: f64, extent: f64, min: f64| {
        if extent > 0.0 && (factor * extent).abs() < min {
            (min / extent).copysign(factor)
        } else {
            factor
        }
    };
    let sx = if moves_x || proportional {
        clamp(sx, size.width, min.0)
    } else {
        sx
    };
    let sy = if moves_y || proportional {
        clamp(sy, size.height, min.1)
    } else {
        sy
    };
    (Point::new(ax, ay), sx, sy)
}

#[cfg(test)]
mod tests;
