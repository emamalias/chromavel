//! The select tool (SPEC-EDT-002, M3.3): clicks, double-clicks into groups,
//! select-behind, the marquee and the selection keys, with hover and selection
//! outlines in the overlay. Every rule comes from `session::selection`, which
//! `Select` and `SelectAll` use as well.

use chromavel_core::{Color, Document, HitScope, NodeId, ParentRef, Point, Rect, RectMode};
use chromavel_render::{OverlayItem, OverlayList};

use super::{Tool, ToolContext, ToolInput, ToolView};
use crate::protocol::{Cursor, Modifiers, PointerButton, SelectMode};
use crate::session::selection;

/// Above this many selected nodes only the bounding box is outlined (FR-15).
pub const OUTLINE_LIMIT: usize = 200;

/// The accent of `apps/web/DESIGN.md`, `#b5179e`.
fn accent() -> Color {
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

/// A press in progress.
#[derive(Clone, Debug, PartialEq)]
struct Pressed {
    /// What its release does.
    action: OnClick,
    /// Nothing selectable was hit: a drag draws a marquee (FR-10).
    empty: bool,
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

/// Selects nodes by pointer and keyboard.
#[derive(Debug, Default)]
pub struct SelectTool {
    /// `Some` while pressed, until a drag starts.
    pressed: Option<Pressed>,
    marquee: Option<Marquee>,
    /// Where the pointer hovers, with no gesture in progress.
    hover_at: Option<Point>,
    /// The node a click there would select (FR-14).
    hover: Option<NodeId>,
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
    ) -> OnClick {
        let plain = !modifiers.shift && !modifiers.alt && !modifiers.command;
        if plain && clicks >= 2 {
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
        if modifiers.alt {
            return OnClick::Behind;
        }
        let Some(target) = Self::target(ctx, position, modifiers.command) else {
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
        self.hover = self.hover_at.and_then(|position| {
            Self::target(ctx, position, modifiers.command)
                .filter(|id| !ctx.view().selection.contains(id))
        });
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
                let hits: Vec<NodeId> = ctx
                    .hit(position, scope)
                    .into_iter()
                    .filter(|&id| !selection::is_artboard(doc, id))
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
        match input {
            ToolInput::Press {
                position,
                button: PointerButton::Primary,
                modifiers,
                click_count,
                ..
            } => {
                self.hover = None;
                self.hover_at = None;
                let base = ctx.view().selection.to_vec();
                let empty = Self::target(ctx, *position, modifiers.command).is_none();
                let action = Self::press(ctx, *position, *modifiers, *click_count);
                self.pressed = Some(Pressed {
                    action,
                    empty,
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
            }
            ToolInput::DragStart {
                start,
                position,
                modifiers,
            } => {
                // Dragging a node moves the selection from M3.4; the press chose.
                if let Some(pressed) = self.pressed.take()
                    && pressed.empty
                {
                    let marquee = Marquee {
                        start: *start,
                        current: *position,
                        base: pressed.base,
                        add: pressed.shift,
                    };
                    Self::update_marquee(ctx, &marquee, *modifiers);
                    self.marquee = Some(marquee);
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
                if matches!(input, ToolInput::DragEnd { .. }) {
                    self.marquee = None;
                }
            }
            ToolInput::Modifiers { modifiers } => {
                if let Some(marquee) = &self.marquee {
                    Self::update_marquee(ctx, marquee, *modifiers);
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
            }
            ToolInput::Key {
                key,
                modifiers,
                down: true,
                ..
            } => Self::key(ctx, key, *modifiers),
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
            && let Some(bounds) = view
                .selection
                .iter()
                .filter_map(|&id| doc.visual_bounds(id, &text))
                .reduce(|a, b| a.union(b))
        {
            out.push(OverlayItem::Rect {
                rect: Rect::from_points(
                    view.viewport.page_to_screen(bounds.origin()),
                    view.viewport
                        .page_to_screen(Point::new(bounds.x1, bounds.y1)),
                ),
                fill: None,
                stroke: Some(accent()),
            });
        }
        if let Some(marquee) = &self.marquee {
            out.push(OverlayItem::Rect {
                rect: Rect::from_points(marquee.start, marquee.current),
                fill: Some(marquee_fill()),
                stroke: Some(accent()),
            });
        }
    }

    fn cursor(&self) -> Cursor {
        Cursor::Default
    }

    fn cancel(&mut self) {
        self.pressed = None;
        self.marquee = None;
    }
}

/// FR-15: the node's geometry bounds in its own space, through its
/// local-to-page transform and the viewport, as four lines.
fn outline(
    doc: &Document,
    text: &dyn chromavel_core::TextExtents,
    viewport: &crate::session::viewport::Viewport,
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
    for (index, &from) in corners.iter().enumerate() {
        let to = corners[(index + 1) % corners.len()];
        out.push(OverlayItem::Line {
            from,
            to,
            color: accent(),
        });
    }
}
