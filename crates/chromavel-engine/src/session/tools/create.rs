//! The shape tools (SPEC-EDT-004 FR-1, FR-5 – FR-16): rectangle, ellipse,
//! line, polygon and star, one implementation parameterized by the shape.
//!
//! A drag begins the tool's interaction at `DragStart` and previews one
//! `InsertSubtree` per move, so the new node keeps the ID and numbered name
//! the `InsertNode` resolver gave it at the start; the release commits. A click
//! or `Enter` places a node of the default size in one step. Where the node
//! goes is `session::creation`'s rule, shared with `ImportImage`.

use chromavel_core::{
    Affine, BlendMode, ExtensionMap, Label, NodeId, NodeKind, Op, ParentRef, Point, ShapeGeometry,
    Size, Vec2,
};

use super::{Tool, ToolContext, ToolInput};
use crate::protocol::{Command, Cursor, Modifiers, NewNode, Readout, ReadoutKind};
use crate::session::creation::{self, DEFAULT_SIZE, MIN_SIZE};

/// The shape a [`ShapeTool`] draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShapeKind {
    /// `chromavel.tool.rectangle`.
    Rectangle,
    /// `chromavel.tool.ellipse`.
    Ellipse,
    /// `chromavel.tool.line`.
    Line,
    /// `chromavel.tool.polygon`.
    Polygon,
    /// `chromavel.tool.star`.
    Star,
}

impl ShapeKind {
    /// The five shapes, in registration order (FR-1).
    pub const ALL: [Self; 5] = [
        Self::Rectangle,
        Self::Ellipse,
        Self::Line,
        Self::Polygon,
        Self::Star,
    ];

    /// The tool's ID.
    #[must_use]
    pub const fn tool_id(self) -> &'static str {
        match self {
            Self::Rectangle => "chromavel.tool.rectangle",
            Self::Ellipse => "chromavel.tool.ellipse",
            Self::Line => "chromavel.tool.line",
            Self::Polygon => "chromavel.tool.polygon",
            Self::Star => "chromavel.tool.star",
        }
    }

    /// The base name of new nodes (FR-16).
    const fn name(self) -> &'static str {
        match self {
            Self::Rectangle => "Rectangle",
            Self::Ellipse => "Ellipse",
            Self::Line => "Line",
            Self::Polygon => "Polygon",
            Self::Star => "Star",
        }
    }

    /// The geometry of new nodes (FR-16).
    const fn geometry(self) -> ShapeGeometry {
        match self {
            Self::Rectangle => ShapeGeometry::Rectangle {
                corner_radii: [0.0; 4],
            },
            Self::Ellipse => ShapeGeometry::Ellipse,
            Self::Line => ShapeGeometry::Line,
            Self::Polygon => ShapeGeometry::Polygon { sides: 3 },
            Self::Star => ShapeGeometry::Star {
                points: 5,
                inner_ratio: 0.382,
            },
        }
    }
}

/// A node's box on the page: placed by `frame`, of `size`.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Placed {
    frame: Affine,
    size: Size,
}

/// What the `InsertNode` resolver fixed for one creation.
#[derive(Clone, Debug)]
struct Planned {
    id: NodeId,
    name: String,
    parent: ParentRef,
    index: usize,
    label: Label,
}

/// A press that may become a drag.
#[derive(Clone, Debug)]
struct Pressed {
    /// The press, in canvas CSS px.
    start: Point,
    /// Set once the drag started and the interaction began.
    planned: Option<Planned>,
    /// The pointer and modifiers of the last drag input.
    position: Point,
    modifiers: Modifiers,
}

/// Draws one kind of shape (SPEC-EDT-004 FR-13 – FR-16).
#[derive(Debug)]
pub struct ShapeTool {
    kind: ShapeKind,
    pressed: Option<Pressed>,
    readout: Option<Readout>,
}

impl ShapeTool {
    /// The tool for `kind`.
    #[must_use]
    pub const fn new(kind: ShapeKind) -> Self {
        Self {
            kind,
            pressed: None,
            readout: None,
        }
    }

    /// The box a drag from the page point `a` to `b` draws (FR-13, FR-15).
    fn drawn(&self, a: Point, b: Point, modifiers: Modifiers) -> Placed {
        let mut d = b - a;
        if self.kind == ShapeKind::Line {
            if modifiers.shift {
                let step = std::f64::consts::FRAC_PI_4;
                let angle = (d.atan2() / step).round() * step;
                d = Vec2::from_angle(angle) * d.hypot();
            }
            let angle = if d.hypot() > 0.0 { d.atan2() } else { 0.0 };
            let (start, length) = if modifiers.alt {
                (a - d, 2.0 * d.hypot())
            } else {
                (a, d.hypot())
            };
            return Placed {
                frame: Affine::translate(start.to_vec2()) * Affine::rotate(angle),
                size: Size::new(length.max(MIN_SIZE), 0.0),
            };
        }
        if modifiers.shift {
            let side = d.x.abs().max(d.y.abs());
            d = Vec2::new(side.copysign(d.x), side.copysign(d.y));
        }
        let along = |delta: f64, from: f64| {
            if modifiers.alt {
                let half = delta.abs().max(MIN_SIZE / 2.0);
                (from - half, 2.0 * half)
            } else {
                let extent = delta.abs().max(MIN_SIZE);
                if delta < 0.0 {
                    (from - extent, extent)
                } else {
                    (from, extent)
                }
            }
        };
        let (x, width) = along(d.x, a.x);
        let (y, height) = along(d.y, a.y);
        Placed {
            frame: Affine::translate((x, y)),
            size: Size::new(width, height),
        }
    }

    /// The node of the default size centered at the page point `center`
    /// (FR-14, FR-15).
    fn default_at(&self, center: Point) -> Placed {
        let half = DEFAULT_SIZE / 2.0;
        if self.kind == ShapeKind::Line {
            Placed {
                frame: Affine::translate((center.x - half, center.y)),
                size: Size::new(DEFAULT_SIZE, 0.0),
            }
        } else {
            Placed {
                frame: Affine::translate((center.x - half, center.y - half)),
                size: Size::new(DEFAULT_SIZE, DEFAULT_SIZE),
            }
        }
    }

    fn kind_of(&self, size: Size) -> NodeKind {
        NodeKind::Shape(creation::default_shape(self.kind.geometry(), size))
    }

    /// Fixes the new node's ID, name, parent and index for a creation at the
    /// page point `at` (FR-2, FR-3), through the `InsertNode` resolver so that
    /// names are numbered as the command numbers them. `None` when nothing can
    /// be created (FR-10).
    fn plan(&self, ctx: &mut ToolContext<'_>, at: Point) -> Option<Planned> {
        let view = ctx.view();
        if view.read_only {
            return None;
        }
        let (doc, page) = (view.document?, view.page?);
        let (parent, index) = creation::target(doc, page, at, view.selection);
        let resolution = ctx
            .resolve(&Command::InsertNode {
                node: NewNode {
                    name: self.kind.name().to_owned(),
                    transform: Affine::IDENTITY.as_coeffs(),
                    opacity: 1.0,
                    blend_mode: BlendMode::Normal,
                    visible: true,
                    locked: false,
                    kind: self.kind_of(Size::new(DEFAULT_SIZE, DEFAULT_SIZE)),
                    extensions: ExtensionMap::new(),
                },
                parent,
                index: u32::try_from(index).ok(),
            })
            .ok()?;
        let id = *resolution.created.first()?;
        let name = match resolution.ops.first()? {
            Op::InsertSubtree { nodes, .. } => nodes.first()?.name().to_owned(),
            _ => return None,
        };
        Some(Planned {
            id,
            name,
            parent,
            index,
            label: resolution.label,
        })
    }

    /// Replaces the interaction's preview with the node `placed` describes.
    fn preview(&self, ctx: &mut ToolContext<'_>, planned: &Planned, placed: Placed) {
        let Some(doc) = ctx.view().document else {
            return;
        };
        let node = creation::node(
            doc,
            planned.id,
            planned.parent,
            &planned.name,
            self.kind_of(placed.size),
            placed.frame,
        );
        let _ = ctx.preview(
            vec![Op::InsertSubtree {
                nodes: vec![node],
                root: planned.id,
                parent: planned.parent,
                index: planned.index,
            }],
            planned.label.clone(),
        );
    }

    /// Creates the default-size node centered at the canvas point `position`
    /// in one step (FR-8, FR-14, FR-15).
    fn place(&self, ctx: &mut ToolContext<'_>, position: Point) {
        let center = ctx.view().viewport.screen_to_page(position);
        let Some(planned) = self.plan(ctx, center) else {
            return;
        };
        if ctx.begin_interaction().is_err() {
            return;
        }
        self.preview(ctx, &planned, self.default_at(center));
        ctx.finish_creation(planned.id);
    }

    /// Follows the drag to the canvas point `position` with `modifiers`.
    fn draw(&mut self, ctx: &mut ToolContext<'_>, position: Point, modifiers: Modifiers) {
        let Some(pressed) = self.pressed.as_mut() else {
            return;
        };
        pressed.position = position;
        pressed.modifiers = modifiers;
        let Some(planned) = pressed.planned.clone() else {
            return;
        };
        let viewport = ctx.view().viewport;
        let a = viewport.screen_to_page(pressed.start);
        let b = viewport.screen_to_page(position);
        let placed = self.drawn(a, b, modifiers);
        self.preview(ctx, &planned, placed);
        let at = [position.x, position.y];
        self.readout = Some(if self.kind == ShapeKind::Line {
            let [a, b, ..] = placed.frame.as_coeffs();
            Readout {
                kind: ReadoutKind::Length,
                value: [placed.size.width, b.atan2(a).to_degrees()],
                at,
            }
        } else {
            Readout {
                kind: ReadoutKind::Size,
                value: [placed.size.width, placed.size.height],
                at,
            }
        });
    }
}

impl Tool for ShapeTool {
    fn id(&self) -> &str {
        self.kind.tool_id()
    }

    fn on_input(&mut self, ctx: &mut ToolContext<'_>, input: &ToolInput) {
        match input {
            ToolInput::Press {
                position,
                modifiers,
                ..
            } => {
                self.pressed = Some(Pressed {
                    start: *position,
                    planned: None,
                    position: *position,
                    modifiers: *modifiers,
                });
            }
            ToolInput::DragStart {
                start,
                position,
                modifiers,
            } => {
                let at = ctx.view().viewport.screen_to_page(*start);
                let planned = self
                    .plan(ctx, at)
                    .filter(|_| ctx.begin_interaction().is_ok());
                match (planned, self.pressed.as_mut()) {
                    (Some(planned), Some(pressed)) => {
                        pressed.planned = Some(planned);
                        self.draw(ctx, *position, *modifiers);
                    }
                    _ => self.pressed = None,
                }
            }
            ToolInput::Drag {
                position,
                modifiers,
                ..
            } => self.draw(ctx, *position, *modifiers),
            ToolInput::Modifiers { modifiers } => {
                if let Some(position) = self.pressed.as_ref().map(|pressed| pressed.position) {
                    self.draw(ctx, position, *modifiers);
                }
            }
            ToolInput::DragEnd {
                position,
                modifiers,
                ..
            } => {
                self.draw(ctx, *position, *modifiers);
                if let Some(planned) = self.pressed.take().and_then(|pressed| pressed.planned) {
                    ctx.finish_creation(planned.id);
                }
                self.readout = None;
            }
            ToolInput::Click { position, .. } => {
                if self.pressed.take().is_some() {
                    self.place(ctx, *position);
                }
            }
            ToolInput::Key {
                key,
                down: true,
                repeat: false,
                ..
            } if self.pressed.is_none() => match key.as_str() {
                "Enter" => {
                    let center = ctx.view().viewport.center();
                    self.place(ctx, center);
                }
                "Escape" => ctx.activate_default_tool(),
                _ => {}
            },
            ToolInput::Hover { .. } | ToolInput::Leave | ToolInput::Key { .. } => {}
        }
    }

    fn cursor(&self) -> Cursor {
        Cursor::Crosshair
    }

    fn readout(&self) -> Option<Readout> {
        self.readout
    }

    fn cancel(&mut self) {
        self.pressed = None;
        self.readout = None;
    }
}

#[cfg(test)]
mod tests;
