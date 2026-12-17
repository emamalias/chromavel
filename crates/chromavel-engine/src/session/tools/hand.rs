//! The hand tool (SPEC-EDT-003 FR-21): pans by dragging, and answers Space and
//! the middle button as a temporary tool.

use chromavel_core::Point;

use super::{Tool, ToolContext, ToolInput, Trigger};
use crate::protocol::Cursor;

/// Pans the canvas by the pointer's movement.
#[derive(Debug, Default)]
pub struct HandTool {
    /// Where the pointer was at the last pan; `Some` while pressed.
    last: Option<Point>,
}

impl HandTool {
    /// The tool's ID.
    pub const ID: &'static str = "chromavel.tool.hand";

    /// Pans by the movement since the last position.
    fn follow(&mut self, ctx: &mut ToolContext<'_>, position: Point) {
        if let Some(last) = self.last.replace(position) {
            ctx.pan_by(position - last);
        }
    }
}

impl Tool for HandTool {
    fn id(&self) -> &str {
        Self::ID
    }

    fn triggers(&self) -> &[Trigger] {
        &[Trigger::Space, Trigger::MiddleButton]
    }

    fn on_input(&mut self, ctx: &mut ToolContext<'_>, input: &ToolInput) {
        match input {
            ToolInput::Press { position, .. } => self.last = Some(*position),
            ToolInput::DragStart { position, .. } | ToolInput::Drag { position, .. } => {
                self.follow(ctx, *position);
            }
            ToolInput::DragEnd { position, .. } => {
                self.follow(ctx, *position);
                self.last = None;
            }
            ToolInput::Click { .. } => self.last = None,
            ToolInput::Hover { .. }
            | ToolInput::Leave
            | ToolInput::Modifiers { .. }
            | ToolInput::Key { .. } => {}
        }
    }

    fn cursor(&self) -> Cursor {
        if self.last.is_some() {
            Cursor::Grabbing
        } else {
            Cursor::Grab
        }
    }

    fn cancel(&mut self) {
        self.last = None;
    }
}
