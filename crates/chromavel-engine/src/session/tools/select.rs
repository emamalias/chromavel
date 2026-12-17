//! The select tool (SPEC-EDT-002, M3.3): clicks, double-clicks into groups,
//! select-behind and the selection keys. Every rule comes from
//! `session::selection`, which `Select` and `SelectAll` use as well.

use chromavel_core::{HitScope, NodeId, ParentRef, Point};

use super::{Tool, ToolContext, ToolInput};
use crate::protocol::{Cursor, Modifiers, PointerButton, SelectMode};
use crate::session::selection;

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

/// Selects nodes by pointer and keyboard.
#[derive(Debug, Default)]
pub struct SelectTool {
    /// What the release of the current press does; `Some` while pressed.
    pressed: Option<OnClick>,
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
            } => self.pressed = Some(Self::press(ctx, *position, *modifiers, *click_count)),
            ToolInput::Click {
                position,
                modifiers,
                ..
            } => {
                if let Some(action) = self.pressed.take() {
                    Self::click(ctx, action, *position, *modifiers);
                }
            }
            // Dragging moves the selection from M3.4; the press already chose.
            ToolInput::DragStart { .. } | ToolInput::DragEnd { .. } => self.pressed = None,
            ToolInput::Key {
                key,
                modifiers,
                down: true,
                ..
            } => Self::key(ctx, key, *modifiers),
            ToolInput::Press { .. }
            | ToolInput::Drag { .. }
            | ToolInput::Hover { .. }
            | ToolInput::Leave
            | ToolInput::Modifiers { .. }
            | ToolInput::Key { .. } => {}
        }
    }

    fn cursor(&self) -> Cursor {
        Cursor::Default
    }

    fn cancel(&mut self) {
        self.pressed = None;
    }
}
