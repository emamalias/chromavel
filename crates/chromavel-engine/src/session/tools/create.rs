//! The creation tools (SPEC-EDT-004 FR-1, FR-5 – FR-19): rectangle, ellipse,
//! line, polygon, star and text, one implementation parameterized by kind, and
//! the artboard tool (SPEC-EDT-012 FR-17 – FR-19), whose node is always a child
//! of the page and which also takes presses on artboards' labels.
//!
//! A drag begins the tool's interaction at `DragStart` and previews one
//! `InsertSubtree` per move, so the new node keeps the ID and numbered name
//! the `InsertNode` resolver gave it at the start; the release commits. A click
//! or `Enter` places a node of the default size in one step. Where the node
//! goes is `session::creation`'s rule, shared with `ImportImage`.

use chromavel_core::{
    Affine, ArtboardData, BlendMode, ExtensionMap, HitScope, Label, Node, NodeId, NodeKind, Op,
    ParentRef, Point, ShapeGeometry, Size, TextBoxMode, Vec2,
};

use chromavel_render::OverlayList;

use super::select::{SelectTool, outline};
use super::{SnapCache, Tool, ToolContext, ToolInput, ToolView};
use crate::protocol::{Command, Cursor, Modifiers, NewNode, Readout, ReadoutKind};
use crate::session::artboards;
use crate::session::creation::{self, DEFAULT_SIZE, MIN_SIZE};
use crate::session::snap::{Axes, Kinds, Snap};

/// What a [`CreationTool`] creates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CreationKind {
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
    /// `chromavel.tool.text`.
    Text,
    /// `chromavel.tool.artboard` (SPEC-EDT-012).
    Artboard,
}

impl CreationKind {
    /// The seven kinds, in registration order (FR-1; SPEC-EDT-012 FR-17).
    pub const ALL: [Self; 7] = [
        Self::Rectangle,
        Self::Ellipse,
        Self::Line,
        Self::Polygon,
        Self::Star,
        Self::Text,
        Self::Artboard,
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
            Self::Text => "chromavel.tool.text",
            Self::Artboard => "chromavel.tool.artboard",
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
            Self::Text => "Text",
            Self::Artboard => "Artboard",
        }
    }

    /// The geometry of new shapes (FR-16); `None` for text and artboards.
    const fn geometry(self) -> Option<ShapeGeometry> {
        Some(match self {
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
            Self::Text | Self::Artboard => return None,
        })
    }
}

/// A node's box on the page: placed by `frame`, of `size`. For text, the
/// width is the wrapping width, and 0 means auto-width (FR-17, FR-18).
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

/// Creates one kind of node (SPEC-EDT-004 FR-13 – FR-19).
#[derive(Debug)]
pub struct CreationTool {
    kind: CreationKind,
    pressed: Option<Pressed>,
    readout: Option<Readout>,
    /// The gesture's snap targets (SPEC-EDT-011 FR-37).
    snap: SnapCache,
    /// The artboard tool's gestures on labels (SPEC-EDT-012 FR-27, FR-28) are
    /// the select tool's: this one, while `on_label`.
    select: SelectTool,
    on_label: bool,
    /// The artboard whose label is under the pointer (FR-29).
    hover: Option<NodeId>,
}

impl CreationTool {
    /// The tool for `kind`.
    #[must_use]
    pub fn new(kind: CreationKind) -> Self {
        Self {
            kind,
            pressed: None,
            readout: None,
            snap: SnapCache::default(),
            select: SelectTool::default(),
            on_label: false,
            hover: None,
        }
    }

    /// The box a drag from the page point `a` to `b` draws (FR-13, FR-15).
    fn drawn(&self, a: Point, b: Point, modifiers: Modifiers) -> Placed {
        if self.kind == CreationKind::Text {
            // FR-18: the dragged rectangle's top left corner and width.
            return Placed {
                frame: Affine::translate((a.x.min(b.x), a.y.min(b.y))),
                size: Size::new((b.x - a.x).abs().max(MIN_SIZE), (b.y - a.y).abs()),
            };
        }
        let mut d = b - a;
        if self.kind == CreationKind::Line {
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
        if self.kind == CreationKind::Text {
            // FR-17: auto-width with the box's top left corner at the point.
            Placed {
                frame: Affine::translate(center.to_vec2()),
                size: Size::ZERO,
            }
        } else if self.kind == CreationKind::Line {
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

    /// A new node of `size` in the tool's last-used style (SPEC-EDT-006
    /// FR-34), else the defaults of FR-16 and FR-19.
    fn kind_of(&self, styles: &creation::Styles, size: Size) -> NodeKind {
        if self.kind == CreationKind::Artboard {
            // SPEC-EDT-012 FR-18: white, clipping its content.
            return NodeKind::Artboard(ArtboardData::new(size));
        }
        match self.kind.geometry() {
            Some(geometry) => NodeKind::Shape(styles.shape(geometry, size)),
            None if size.width > 0.0 => {
                NodeKind::Text(styles.text(TextBoxMode::FixedWidth { width: size.width }))
            }
            None => NodeKind::Text(styles.text(TextBoxMode::AutoWidth)),
        }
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
        let (parent, index) = if self.kind == CreationKind::Artboard {
            // SPEC-EDT-012 FR-18: whatever lies under it.
            let parent = ParentRef::Page(page);
            (parent, doc.children(parent).len())
        } else {
            creation::target(doc, page, at, view.selection)
        };
        let resolution = ctx
            .resolve(&Command::InsertNode {
                node: NewNode {
                    name: self.kind.name().to_owned(),
                    transform: Affine::IDENTITY.as_coeffs(),
                    opacity: 1.0,
                    blend_mode: BlendMode::Normal,
                    visible: true,
                    locked: false,
                    kind: self.kind_of(view.styles, Size::new(DEFAULT_SIZE, DEFAULT_SIZE)),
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
            self.kind_of(ctx.view().styles, placed.size),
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

    /// Creates the default-size node at the page point `at` in one
    /// step: centered there (FR-8, FR-14, FR-15), except that a clicked text
    /// box has its top left corner there (FR-17), and so has an artboard, of
    /// the current one's size (SPEC-EDT-012 FR-19).
    /// Returns the new node.
    fn place(
        &self,
        ctx: &mut ToolContext<'_>,
        mut at: Point,
        centered: bool,
        snap: bool,
    ) -> Option<NodeId> {
        if snap {
            // SPEC-EDT-011 FR-37: a click places by the snapped point.
            at += ctx
                .snap_targets(&[])
                .snap_point(at, Axes::BOTH, Kinds::ALL)
                .delta;
        }
        let artboard = self.artboard_size(ctx);
        let planned = self.plan(ctx, at)?;
        ctx.begin_interaction().ok()?;
        let placed = match artboard {
            Some(size) => Placed {
                frame: Affine::translate(at.to_vec2()),
                size,
            },
            None => self.default_at(at),
        };
        self.preview(ctx, &planned, placed);
        if centered && self.kind == CreationKind::Text {
            // The box's size follows its laid-out content.
            let view = ctx.view();
            let size = view.document.and_then(|doc| {
                doc.geometry_bounds(planned.id, &view.text.extents(doc))
                    .map(|bounds| bounds.size())
            });
            if let Some(size) = size {
                let offset = Vec2::new(size.width / 2.0, size.height / 2.0);
                let frame = Affine::translate((at - offset).to_vec2());
                self.preview(ctx, &planned, Placed { frame, ..placed });
            }
        }
        self.finish(ctx, planned.id);
        Some(planned.id)
    }

    /// SPEC-EDT-012 FR-19: `Enter` with the artboard tool: an artboard of the
    /// current one's size at the free place, in view.
    fn place_beside(&self, ctx: &mut ToolContext<'_>) {
        let view = ctx.view();
        let Some((doc, page)) = view.document.zip(view.page) else {
            return;
        };
        let at = artboards::free_place(doc, page, view.selection);
        if let Some(id) = self.place(ctx, at, false, false) {
            ctx.reveal_artboard(id);
        }
    }

    /// The size of a placed artboard, for the artboard tool.
    fn artboard_size(&self, ctx: &ToolContext<'_>) -> Option<Size> {
        let view = ctx.view();
        let (doc, page) = view.document.zip(view.page)?;
        (self.kind == CreationKind::Artboard)
            .then(|| artboards::default_size(doc, page, view.selection))
    }

    /// SPEC-EDT-012 FR-27 – FR-29: the artboard tool's inputs on labels. A
    /// press on one starts a gesture of the select tool, which gets the rest of
    /// it. Returns whether `input` was taken.
    fn label_input(&mut self, ctx: &mut ToolContext<'_>, input: &ToolInput) -> bool {
        if self.kind != CreationKind::Artboard {
            return false;
        }
        match input {
            ToolInput::Press {
                position,
                modifiers,
                ..
            } => {
                self.hover = None;
                let label = ctx.artboard_label_at(*position);
                self.on_label = label.is_some();
                if let Some(label) = label {
                    self.select.press_label(ctx, label, *modifiers);
                }
                self.on_label
            }
            // Keys wait for the gesture to end.
            ToolInput::Key { .. } => self.on_label,
            ToolInput::Hover { position, .. } => {
                self.hover = ctx.artboard_label_at(*position);
                false
            }
            ToolInput::Leave => {
                self.hover = None;
                false
            }
            _ if self.on_label => {
                self.select.on_input(ctx, input);
                if let ToolInput::DragEnd { position, .. } | ToolInput::Click { position, .. } =
                    input
                {
                    self.on_label = false;
                    self.hover = ctx.artboard_label_at(*position);
                }
                true
            }
            _ => false,
        }
    }

    /// Ends the creation of `id`: a text node is edited at once
    /// (SPEC-TYP-002 FR-6).
    fn finish(&self, ctx: &mut ToolContext<'_>, id: NodeId) {
        if self.kind == CreationKind::Text {
            ctx.finish_text_creation(id);
        } else {
            ctx.finish_creation(id);
        }
    }

    /// SPEC-TYP-002 FR-7: the editable text node under the canvas point
    /// `position`, which a text tool click edits instead of creating.
    fn text_at(&self, ctx: &ToolContext<'_>, position: Point) -> Option<NodeId> {
        if self.kind != CreationKind::Text {
            return None;
        }
        let doc = ctx.view().document?;
        ctx.hit(position, HitScope::Deep)
            .into_iter()
            .find(|&id| matches!(doc.node(id).map(Node::kind), Some(NodeKind::Text(_))))
            .filter(|&id| ctx.text_editable(id))
    }

    /// SPEC-EDT-011 FR-37: the page points of the press `start` and the
    /// pointer `position` (canvas CSS px), each snapped as a point unless
    /// `Mod` is held, and their smart guides. With `Shift` making a square
    /// only the pointer's larger extent is matched; a line constrained by
    /// `Shift` does not snap. `exclude` is the node being drawn.
    fn snapped(
        &mut self,
        ctx: &mut ToolContext<'_>,
        start: Point,
        position: Point,
        modifiers: Modifiers,
        exclude: &[NodeId],
    ) -> (Point, Point) {
        let viewport = *ctx.view().viewport;
        let mut a = viewport.screen_to_page(start);
        let mut b = viewport.screen_to_page(position);
        let constrained_line = self.kind == CreationKind::Line && modifiers.shift;
        if modifiers.command || constrained_line {
            ctx.show_snap(Snap::default());
            return (a, b);
        }
        let targets = self.snap.get(ctx, exclude);
        let press = targets.snap_point(a, Axes::BOTH, Kinds::ALL);
        a += press.delta;
        let square =
            modifiers.shift && !matches!(self.kind, CreationKind::Line | CreationKind::Text);
        let axes = if square {
            let d = b - a;
            if d.x.abs() >= d.y.abs() {
                Axes::X
            } else {
                Axes::Y
            }
        } else {
            Axes::BOTH
        };
        let pointer = targets.snap_point(b, axes, Kinds::ALL);
        b += pointer.delta;
        let mut matches = press.matches;
        matches.extend(pointer.matches);
        ctx.show_snap(Snap {
            delta: pointer.delta,
            matches,
        });
        (a, b)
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
        let start = pressed.start;
        let (a, b) = self.snapped(ctx, start, position, modifiers, &[planned.id]);
        let placed = self.drawn(a, b, modifiers);
        self.preview(ctx, &planned, placed);
        let at = [position.x, position.y];
        self.readout = Some(if self.kind == CreationKind::Line {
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

impl Tool for CreationTool {
    fn id(&self) -> &str {
        self.kind.tool_id()
    }

    fn on_input(&mut self, ctx: &mut ToolContext<'_>, input: &ToolInput) {
        if self.label_input(ctx, input) {
            return;
        }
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
                    self.finish(ctx, planned.id);
                }
                self.readout = None;
                self.snap.clear();
            }
            ToolInput::Click {
                position,
                modifiers,
                ..
            } => {
                if self.pressed.take().is_some() {
                    match self.text_at(ctx, *position) {
                        Some(text) => {
                            ctx.begin_text_edit_at(text, *position, 1);
                        }
                        None => {
                            let at = ctx.view().viewport.screen_to_page(*position);
                            let centered = self.kind != CreationKind::Text;
                            self.place(ctx, at, centered, !modifiers.command);
                        }
                    }
                }
            }
            ToolInput::Key {
                key,
                down: true,
                repeat: false,
                ..
            } if self.pressed.is_none() => match key.as_str() {
                "Enter" if self.kind == CreationKind::Artboard => self.place_beside(ctx),
                "Enter" => {
                    let viewport = ctx.view().viewport;
                    let center = viewport.screen_to_page(viewport.center());
                    // `Enter` placement does not snap (SPEC-EDT-011 FR-37).
                    self.place(ctx, center, true, false);
                }
                "Escape" => ctx.activate_default_tool(),
                _ => {}
            },
            ToolInput::Hover { .. } | ToolInput::Leave | ToolInput::Key { .. } => {}
        }
    }

    fn overlay(&self, view: &ToolView<'_>, out: &mut OverlayList) {
        if self.on_label {
            self.select.overlay(view, out);
        } else if let (Some(id), Some(doc)) = (self.hover, view.document)
            && !view.selection.contains(&id)
        {
            outline(doc, &view.text.extents(doc), view.viewport, id, out);
        }
    }

    fn cursor(&self) -> Cursor {
        if self.on_label {
            self.select.cursor()
        } else if self.hover.is_some() {
            Cursor::Default
        } else if self.kind == CreationKind::Text {
            Cursor::Text
        } else {
            Cursor::Crosshair
        }
    }

    fn readout(&self) -> Option<Readout> {
        self.readout
            .or_else(|| self.select.readout().filter(|_| self.on_label))
    }

    fn rebase(&mut self, ctx: &mut ToolContext<'_>) -> bool {
        self.on_label && self.select.rebase(ctx)
    }

    fn cancel(&mut self) {
        self.pressed = None;
        self.readout = None;
        self.snap.clear();
        self.select.cancel();
        self.on_label = false;
        self.hover = None;
    }
}

#[cfg(test)]
mod tests;
