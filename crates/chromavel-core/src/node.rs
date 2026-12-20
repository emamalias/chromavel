//! Nodes and their kind-specific data (SPEC-ENG-001 section 6).
//!
//! A [`Node`] built here is detached: commands build nodes to put into ops, and
//! only the document (through ops, M2.2) links them into its tree. Child lists
//! are therefore read-only outside the crate.

use serde::{Deserialize, Serialize};

use crate::adjust::AdjustmentInstance;
use crate::asset::AssetHash;
use crate::extension::{ExtensionMap, UnknownMembers, Value};
use crate::geometry::{Affine, Size};
use crate::id::{NodeId, PageId};
use crate::paint::{Color, Paint, Stroke};
use crate::wire;

/// The owner of a node's child list: a page, or an artboard or group node.
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ParentRef {
    /// A top-level node of this page.
    Page(PageId),
    /// A child of this node.
    Node(NodeId),
}

/// How a node's content is combined with what lies below it. Only `Normal`
/// exists in version 1; M4.4 adds the other modes.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BlendMode {
    /// Source-over compositing.
    #[default]
    Normal,
}

/// One element of the design tree.
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub(crate) id: NodeId,
    pub(crate) name: String,
    pub(crate) parent: ParentRef,
    #[serde(
        with = "wire::affine",
        default = "wire::identity",
        skip_serializing_if = "wire::is_identity"
    )]
    #[cfg_attr(feature = "typescript", ts(as = "Option<[f64; 6]>", optional))]
    pub(crate) transform: Affine,
    #[serde(
        default = "wire::one",
        skip_serializing_if = "wire::is_one",
        serialize_with = "wire::shortest_f32"
    )]
    #[cfg_attr(feature = "typescript", ts(as = "Option<f32>", optional))]
    pub(crate) opacity: f32,
    #[serde(default, skip_serializing_if = "wire::is_default")]
    #[cfg_attr(feature = "typescript", ts(as = "Option<BlendMode>", optional))]
    pub(crate) blend_mode: BlendMode,
    #[serde(default = "wire::yes", skip_serializing_if = "wire::is_true")]
    #[cfg_attr(feature = "typescript", ts(as = "Option<bool>", optional))]
    pub(crate) visible: bool,
    #[serde(default, skip_serializing_if = "wire::is_false")]
    #[cfg_attr(feature = "typescript", ts(as = "Option<bool>", optional))]
    pub(crate) locked: bool,
    #[serde(flatten)]
    pub(crate) kind: NodeKind,
    #[serde(default, skip_serializing_if = "ExtensionMap::is_empty")]
    #[cfg_attr(feature = "typescript", ts(as = "Option<ExtensionMap>", optional))]
    pub(crate) extensions: ExtensionMap,
    #[serde(default, skip_serializing_if = "UnknownMembers::is_empty")]
    #[cfg_attr(feature = "typescript", ts(as = "Option<UnknownMembers>", optional))]
    pub(crate) unknown: UnknownMembers,
}

impl Node {
    /// A node with the default common properties: identity transform, opacity 1,
    /// normal blending, visible and unlocked.
    #[must_use]
    pub fn new(id: NodeId, parent: ParentRef, name: impl Into<String>, kind: NodeKind) -> Self {
        Self {
            id,
            name: name.into(),
            parent,
            transform: Affine::IDENTITY,
            opacity: 1.0,
            blend_mode: BlendMode::Normal,
            visible: true,
            locked: false,
            kind,
            extensions: ExtensionMap::new(),
            unknown: UnknownMembers::new(),
        }
    }

    /// The same node with these extensions.
    #[must_use]
    pub fn with_extensions(mut self, extensions: ExtensionMap) -> Self {
        self.extensions = extensions;
        self
    }

    /// The same node with these members that this build does not know.
    #[must_use]
    pub fn with_unknown_members(mut self, unknown: UnknownMembers) -> Self {
        self.unknown = unknown;
        self
    }

    /// The same node with another local-to-parent transform.
    #[must_use]
    pub fn with_transform(mut self, transform: Affine) -> Self {
        self.transform = transform;
        self
    }

    /// The same node with another opacity (`0.0..=1.0`).
    #[must_use]
    pub fn with_opacity(mut self, opacity: f32) -> Self {
        self.opacity = opacity;
        self
    }

    /// The same node with another blend mode.
    #[must_use]
    pub fn with_blend_mode(mut self, blend_mode: BlendMode) -> Self {
        self.blend_mode = blend_mode;
        self
    }

    /// The same node, shown or hidden.
    #[must_use]
    pub fn with_visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    /// The same node, locked or unlocked.
    #[must_use]
    pub fn with_locked(mut self, locked: bool) -> Self {
        self.locked = locked;
        self
    }

    /// Stable identifier.
    #[must_use]
    pub fn id(&self) -> NodeId {
        self.id
    }

    /// Name shown in the layers panel.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Owner of the child list that holds this node.
    #[must_use]
    pub fn parent(&self) -> ParentRef {
        self.parent
    }

    /// Local-to-parent transform.
    #[must_use]
    pub fn transform(&self) -> Affine {
        self.transform
    }

    /// Opacity in `0.0..=1.0`.
    #[must_use]
    pub fn opacity(&self) -> f32 {
        self.opacity
    }

    /// Blend mode.
    #[must_use]
    pub fn blend_mode(&self) -> BlendMode {
        self.blend_mode
    }

    /// Whether the node is shown.
    #[must_use]
    pub fn visible(&self) -> bool {
        self.visible
    }

    /// Whether the node is protected from selection on the canvas.
    #[must_use]
    pub fn locked(&self) -> bool {
        self.locked
    }

    /// Kind and kind-specific data.
    #[must_use]
    pub fn kind(&self) -> &NodeKind {
        &self.kind
    }

    /// Children in back-to-front order; empty for leaf kinds.
    #[must_use]
    pub fn children(&self) -> &[NodeId] {
        self.kind.children()
    }

    /// Plugin and future data by namespace.
    #[must_use]
    pub fn extensions(&self) -> &ExtensionMap {
        &self.extensions
    }

    /// Members of this node that this build does not know, kept for saving.
    #[must_use]
    pub fn unknown_members(&self) -> &UnknownMembers {
        &self.unknown
    }

    /// The same node with another parent, for building corrupt trees in tests.
    #[cfg(test)]
    pub(crate) fn with_parent(mut self, parent: ParentRef) -> Self {
        self.parent = parent;
        self
    }

    /// Mutable child list for container kinds; `None` for leaves.
    pub(crate) fn children_mut(&mut self) -> Option<&mut Vec<NodeId>> {
        match &mut self.kind {
            NodeKind::Artboard(data) => Some(&mut data.children),
            NodeKind::Group(data) => Some(&mut data.children),
            NodeKind::Unknown(data) => Some(&mut data.children),
            NodeKind::Shape(_) | NodeKind::Image(_) | NodeKind::Text(_) => None,
        }
    }
}

/// The kind of a node, with its kind-specific data.
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum NodeKind {
    /// A frame at the top level of a page.
    Artboard(ArtboardData),
    /// A container whose bounds derive from its children.
    Group(GroupData),
    /// A parametric shape.
    Shape(ShapeData),
    /// A placed image asset.
    Image(ImageData),
    /// A text box.
    Text(TextData),
    /// A kind this build does not know, preserved verbatim.
    Unknown(UnknownKind),
}

impl NodeKind {
    /// Whether nodes of this kind hold children: artboards, groups and
    /// unknown kinds.
    #[must_use]
    pub fn is_container(&self) -> bool {
        matches!(self, Self::Artboard(_) | Self::Group(_) | Self::Unknown(_))
    }

    /// Children in back-to-front order; empty for leaf kinds.
    #[must_use]
    pub fn children(&self) -> &[NodeId] {
        // TODO(TD-02): ordered arrays; position keys may replace them after M9.1.
        match self {
            Self::Artboard(data) => &data.children,
            Self::Group(data) => &data.children,
            Self::Unknown(data) => &data.children,
            Self::Shape(_) | Self::Image(_) | Self::Text(_) => &[],
        }
    }
}

/// A node kind that this build does not know: its tag, its other members, and
/// the children it was loaded with. It renders as a placeholder; its children
/// stay in the tree.
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UnknownKind {
    #[serde(rename = "unknown_kind")]
    pub(crate) kind: String,
    #[serde(default, skip_serializing_if = "UnknownMembers::is_empty")]
    #[cfg_attr(feature = "typescript", ts(as = "Option<UnknownMembers>", optional))]
    pub(crate) data: UnknownMembers,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "typescript", ts(as = "Option<Vec<NodeId>>", optional))]
    pub(crate) children: Vec<NodeId>,
}

impl UnknownKind {
    /// An unknown node with this `kind` tag and these members (all except the
    /// common ones and `children`), and no children yet.
    #[must_use]
    pub fn new(kind: impl Into<String>, data: UnknownMembers) -> Self {
        Self {
            kind: kind.into(),
            data,
            children: Vec::new(),
        }
    }

    /// The same unknown node with these children, in back-to-front order, replacing
    /// any it had. For building a whole subtree for `Op::InsertSubtree`; the
    /// op checks that the child list and the children's parent fields agree.
    #[must_use]
    pub fn with_children(mut self, children: Vec<NodeId>) -> Self {
        self.children = children;
        self
    }

    /// The unrecognized `kind` tag.
    #[must_use]
    pub fn kind(&self) -> &str {
        &self.kind
    }

    /// The member with this name.
    #[must_use]
    pub fn member(&self, name: &str) -> Option<&Value> {
        self.data.get(name)
    }

    /// All members except the common ones and `children`.
    #[must_use]
    pub fn data(&self) -> &UnknownMembers {
        &self.data
    }

    /// Children in back-to-front order.
    #[must_use]
    pub fn children(&self) -> &[NodeId] {
        &self.children
    }
}

/// Data of an artboard.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArtboardData {
    #[serde(with = "wire::size")]
    #[cfg_attr(feature = "schema", schemars(with = "[f64; 2]"))]
    #[cfg_attr(feature = "typescript", ts(as = "[f64; 2]"))]
    pub(crate) size: Size,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub(crate) background: Option<Paint>,
    pub(crate) clip_content: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "typescript", ts(as = "Option<Vec<NodeId>>", optional))]
    pub(crate) children: Vec<NodeId>,
}

impl ArtboardData {
    /// An empty artboard of this size with a white background that clips its content.
    #[must_use]
    pub fn new(size: Size) -> Self {
        Self {
            size,
            background: Some(Paint::Solid(Color::WHITE)),
            clip_content: true,
            children: Vec::new(),
        }
    }

    /// The same artboard with another background; `None` is transparent.
    #[must_use]
    pub fn with_background(mut self, background: Option<Paint>) -> Self {
        self.background = background;
        self
    }

    /// The same artboard, clipping its content or not.
    #[must_use]
    pub fn with_clip_content(mut self, clip_content: bool) -> Self {
        self.clip_content = clip_content;
        self
    }

    /// The same artboard with these children, in back-to-front order, replacing
    /// any it had. For building a whole subtree for `Op::InsertSubtree`; the
    /// op checks that the child list and the children's parent fields agree.
    #[must_use]
    pub fn with_children(mut self, children: Vec<NodeId>) -> Self {
        self.children = children;
        self
    }

    /// Size; positive in both dimensions.
    #[must_use]
    pub fn size(&self) -> Size {
        self.size
    }

    /// Background paint; `None` is transparent.
    #[must_use]
    pub fn background(&self) -> Option<&Paint> {
        self.background.as_ref()
    }

    /// Whether content outside the artboard is hidden.
    #[must_use]
    pub fn clip_content(&self) -> bool {
        self.clip_content
    }

    /// Children in back-to-front order.
    #[must_use]
    pub fn children(&self) -> &[NodeId] {
        &self.children
    }
}

/// Data of a group: only its children.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct GroupData {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "typescript", ts(as = "Option<Vec<NodeId>>", optional))]
    pub(crate) children: Vec<NodeId>,
}

impl GroupData {
    /// An empty group.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The same group with these children, in back-to-front order, replacing
    /// any it had. For building a whole subtree for `Op::InsertSubtree`; the
    /// op checks that the child list and the children's parent fields agree.
    #[must_use]
    pub fn with_children(mut self, children: Vec<NodeId>) -> Self {
        self.children = children;
        self
    }

    /// Children in back-to-front order.
    #[must_use]
    pub fn children(&self) -> &[NodeId] {
        &self.children
    }
}

/// Parametric geometry of a shape, fitted to the shape's size.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ShapeGeometry {
    /// A rectangle with corner radii, top-left, top-right, bottom-right, bottom-left.
    Rectangle {
        /// Radii, each at least 0.
        corner_radii: [f64; 4],
    },
    /// An ellipse inscribed in the box.
    Ellipse,
    /// A horizontal line whose length is the width; the height is 0.
    Line,
    /// A regular polygon inscribed in the ellipse of the box.
    Polygon {
        /// Number of sides, `3..=64`.
        sides: u32,
    },
    /// A star with points on the ellipse of the box.
    Star {
        /// Number of points, `3..=64`.
        points: u32,
        /// Inner radius as a fraction of the outer one, `0.05..=0.95`.
        inner_ratio: f64,
    },
}

/// Data of a shape.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ShapeData {
    pub(crate) geometry: ShapeGeometry,
    #[serde(with = "wire::size")]
    #[cfg_attr(feature = "schema", schemars(with = "[f64; 2]"))]
    #[cfg_attr(feature = "typescript", ts(as = "[f64; 2]"))]
    pub(crate) size: Size,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub(crate) fill: Option<Paint>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub(crate) stroke: Option<Stroke>,
}

impl ShapeData {
    /// Default stroke width of a new line.
    pub const DEFAULT_LINE_WIDTH: f64 = 2.0;

    /// A shape with the default paint: a `#D9D9D9` fill and no stroke, or for a
    /// line no fill and a 2 px black stroke.
    #[must_use]
    pub fn new(geometry: ShapeGeometry, size: Size) -> Self {
        let (fill, stroke) = match geometry {
            ShapeGeometry::Line => (
                None,
                Some(Stroke::new(
                    Paint::Solid(Color::BLACK),
                    Self::DEFAULT_LINE_WIDTH,
                )),
            ),
            _ => (
                Some(Paint::Solid(Color::from_rgba8(0xD9, 0xD9, 0xD9, 0xFF))),
                None,
            ),
        };
        Self {
            geometry,
            size,
            fill,
            stroke,
        }
    }

    /// The same shape with another fill; `None` is unfilled.
    #[must_use]
    pub fn with_fill(mut self, fill: Option<Paint>) -> Self {
        self.fill = fill;
        self
    }

    /// The same shape with another stroke; `None` is unstroked.
    #[must_use]
    pub fn with_stroke(mut self, stroke: Option<Stroke>) -> Self {
        self.stroke = stroke;
        self
    }

    /// Geometry.
    #[must_use]
    pub fn geometry(&self) -> ShapeGeometry {
        self.geometry
    }

    /// Size of the box; non-negative.
    #[must_use]
    pub fn size(&self) -> Size {
        self.size
    }

    /// Fill.
    #[must_use]
    pub fn fill(&self) -> Option<&Paint> {
        self.fill.as_ref()
    }

    /// Stroke.
    #[must_use]
    pub fn stroke(&self) -> Option<&Stroke> {
        self.stroke.as_ref()
    }
}

/// Data of an image node.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImageData {
    pub(crate) asset: AssetHash,
    #[serde(with = "wire::size")]
    #[cfg_attr(feature = "schema", schemars(with = "[f64; 2]"))]
    #[cfg_attr(feature = "typescript", ts(as = "[f64; 2]"))]
    pub(crate) size: Size,
    /// The adjustment stack (SPEC-IMG-001 FR-1); not written when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(
        feature = "typescript",
        ts(as = "Option<Vec<AdjustmentInstance>>", optional)
    )]
    pub(crate) adjustments: Vec<AdjustmentInstance>,
}

impl ImageData {
    /// The asset with this hash, displayed at this size in local units, without
    /// adjustments.
    #[must_use]
    pub fn new(asset: AssetHash, size: Size) -> Self {
        Self {
            asset,
            size,
            adjustments: Vec::new(),
        }
    }

    /// With this adjustment stack.
    #[must_use]
    pub fn with_adjustments(mut self, adjustments: Vec<AdjustmentInstance>) -> Self {
        self.adjustments = adjustments;
        self
    }

    /// The adjustment stack, in order.
    #[must_use]
    pub fn adjustments(&self) -> &[AdjustmentInstance] {
        &self.adjustments
    }

    /// Hash of the image asset.
    #[must_use]
    pub fn asset(&self) -> AssetHash {
        self.asset
    }

    /// Displayed size; non-negative.
    #[must_use]
    pub fn size(&self) -> Size {
        self.size
    }
}

/// How a text box is sized.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum TextBoxMode {
    /// One line per paragraph; the box grows with the text.
    AutoWidth,
    /// Lines wrap at this width (positive); the height grows with the text.
    FixedWidth {
        /// Wrapping width in local units.
        width: f64,
    },
}

/// Horizontal alignment of text lines.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextAlign {
    /// Aligned to the start of the line (left for left-to-right text).
    #[default]
    Start,
    /// Centered.
    Center,
    /// Aligned to the end of the line.
    End,
    /// Stretched to both edges, except the last line.
    Justify,
}

/// The single style of a text node in version 1 (runs arrive in M5.5).
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TextStyle {
    pub(crate) family: String,
    weight: u16,
    italic: bool,
    size: f64,
    fill: Paint,
}

impl TextStyle {
    /// Default weight (regular).
    pub const DEFAULT_WEIGHT: u16 = 400;
    /// Default font size in document units.
    pub const DEFAULT_SIZE: f64 = 32.0;

    /// Regular, upright, 32-unit black text in this family.
    #[must_use]
    pub fn new(family: impl Into<String>) -> Self {
        Self {
            family: family.into(),
            weight: Self::DEFAULT_WEIGHT,
            italic: false,
            size: Self::DEFAULT_SIZE,
            fill: Paint::Solid(Color::BLACK),
        }
    }

    /// The same style with another weight (`100..=900`).
    #[must_use]
    pub fn with_weight(mut self, weight: u16) -> Self {
        self.weight = weight;
        self
    }

    /// The same style, italic or upright.
    #[must_use]
    pub fn with_italic(mut self, italic: bool) -> Self {
        self.italic = italic;
        self
    }

    /// The same style with another size (`1.0..=2000.0`).
    #[must_use]
    pub fn with_size(mut self, size: f64) -> Self {
        self.size = size;
        self
    }

    /// The same style with another fill.
    #[must_use]
    pub fn with_fill(mut self, fill: Paint) -> Self {
        self.fill = fill;
        self
    }

    /// Requested family name, kept even if the font is missing.
    #[must_use]
    pub fn family(&self) -> &str {
        &self.family
    }

    /// Weight.
    #[must_use]
    pub fn weight(&self) -> u16 {
        self.weight
    }

    /// Whether the text is italic.
    #[must_use]
    pub fn italic(&self) -> bool {
        self.italic
    }

    /// Font size in document units.
    #[must_use]
    pub fn size(&self) -> f64 {
        self.size
    }

    /// Fill of the glyphs.
    #[must_use]
    pub fn fill(&self) -> &Paint {
        &self.fill
    }
}

/// Data of a text node. Its laid-out size is not stored: bounds queries get it
/// from a `TextExtents` provider (SPEC-ENG-001 section 5).
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TextData {
    pub(crate) content: String,
    pub(crate) style: TextStyle,
    #[serde(rename = "box")]
    pub(crate) box_mode: TextBoxMode,
    pub(crate) align: TextAlign,
}

impl TextData {
    /// Auto-width, start-aligned text with this content and style.
    #[must_use]
    pub fn new(content: impl Into<String>, style: TextStyle) -> Self {
        Self {
            content: content.into(),
            style,
            box_mode: TextBoxMode::AutoWidth,
            align: TextAlign::Start,
        }
    }

    /// The same text with another box mode.
    #[must_use]
    pub fn with_box_mode(mut self, box_mode: TextBoxMode) -> Self {
        self.box_mode = box_mode;
        self
    }

    /// The same text with another alignment.
    #[must_use]
    pub fn with_align(mut self, align: TextAlign) -> Self {
        self.align = align;
        self
    }

    /// Text content (UTF-8, not normalized).
    #[must_use]
    pub fn content(&self) -> &str {
        &self.content
    }

    /// Style.
    #[must_use]
    pub fn style(&self) -> &TextStyle {
        &self.style
    }

    /// Box mode.
    #[must_use]
    pub fn box_mode(&self) -> TextBoxMode {
        self.box_mode
    }

    /// Alignment.
    #[must_use]
    pub fn align(&self) -> TextAlign {
        self.align
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page() -> ParentRef {
        ParentRef::Page(PageId::from_raw(1))
    }

    #[test]
    fn new_node_has_the_default_common_properties() {
        let node = Node::new(
            NodeId::from_raw(2),
            page(),
            "Group 1",
            NodeKind::Group(GroupData::new()),
        );
        assert_eq!(node.id(), NodeId::from_raw(2));
        assert_eq!(node.parent(), page());
        assert_eq!(node.name(), "Group 1");
        assert_eq!(node.transform(), Affine::IDENTITY);
        assert!((node.opacity() - 1.0).abs() < f32::EPSILON);
        assert_eq!(node.blend_mode(), BlendMode::Normal);
        assert!(node.visible());
        assert!(!node.locked());
        assert!(node.children().is_empty());

        let changed = node
            .with_transform(Affine::translate((5.0, 6.0)))
            .with_opacity(0.5)
            .with_visible(false)
            .with_locked(true);
        assert_eq!(changed.transform(), Affine::translate((5.0, 6.0)));
        assert!((changed.opacity() - 0.5).abs() < f32::EPSILON);
        assert!(!changed.visible());
        assert!(changed.locked());
    }

    #[test]
    fn artboard_defaults_to_white_and_clipping() {
        let artboard = ArtboardData::new(Size::new(1080.0, 1080.0));
        assert_eq!(artboard.size(), Size::new(1080.0, 1080.0));
        assert_eq!(artboard.background(), Some(&Paint::Solid(Color::WHITE)));
        assert!(artboard.clip_content());
        assert!(artboard.children().is_empty());
        let open = artboard.with_background(None).with_clip_content(false);
        assert_eq!(open.background(), None);
        assert!(!open.clip_content());
    }

    #[test]
    fn shapes_default_to_gray_fill_and_lines_to_black_stroke() {
        let gray = Paint::Solid(Color::from_rgba8(0xD9, 0xD9, 0xD9, 0xFF));
        for geometry in [
            ShapeGeometry::Rectangle {
                corner_radii: [0.0; 4],
            },
            ShapeGeometry::Ellipse,
            ShapeGeometry::Polygon { sides: 6 },
            ShapeGeometry::Star {
                points: 5,
                inner_ratio: 0.5,
            },
        ] {
            let shape = ShapeData::new(geometry, Size::new(10.0, 20.0));
            assert_eq!(shape.fill(), Some(&gray), "{geometry:?}");
            assert_eq!(shape.stroke(), None, "{geometry:?}");
            assert_eq!(shape.geometry(), geometry);
            assert_eq!(shape.size(), Size::new(10.0, 20.0));
        }

        let line = ShapeData::new(ShapeGeometry::Line, Size::new(100.0, 0.0));
        assert_eq!(line.fill(), None);
        let stroke = line.stroke().expect("lines have a default stroke");
        assert_eq!(stroke.paint(), &Paint::Solid(Color::BLACK));
        assert!((stroke.width() - 2.0).abs() < f64::EPSILON);
    }

    #[test]
    fn text_defaults_follow_the_specification() {
        let text = TextData::new("Summer sale", TextStyle::new("Inter"));
        assert_eq!(text.content(), "Summer sale");
        assert_eq!(text.box_mode(), TextBoxMode::AutoWidth);
        assert_eq!(text.align(), TextAlign::Start);
        let style = text.style();
        assert_eq!(style.family(), "Inter");
        assert_eq!(style.weight(), 400);
        assert!(!style.italic());
        assert!((style.size() - 32.0).abs() < f64::EPSILON);
        assert_eq!(style.fill(), &Paint::Solid(Color::BLACK));
    }

    #[test]
    fn image_keeps_its_asset_and_size() {
        let hash = AssetHash::from_bytes([1; 32]);
        let image = ImageData::new(hash, Size::new(4032.0, 3024.0));
        assert_eq!(
            (image.asset(), image.size()),
            (hash, Size::new(4032.0, 3024.0))
        );
    }
}
