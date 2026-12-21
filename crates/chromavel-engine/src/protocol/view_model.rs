//! View models on the wire (SPEC-ENG-003 section 6, "View models").

use std::collections::BTreeMap;

use chromavel_core::{AssetHash, DocumentId, Label, NodeId, PageId, ParentRef};

use super::ParamValue;
use serde::{Deserialize, Serialize};

/// One row of the layers panel.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LayerRow {
    /// The node.
    pub id: NodeId,
    /// Its parent.
    pub parent: ParentRef,
    /// 0 for a node directly on a page.
    pub depth: u32,
    /// Position in the parent's child list, 0 = back.
    pub index: u32,
    /// The node's name.
    pub name: String,
    /// The node's kind.
    pub kind: NodeKindTag,
    /// Visible flag.
    pub visible: bool,
    /// Locked flag.
    pub locked: bool,
    /// Whether the node has children.
    pub has_children: bool,
    /// Whether the node is an image whose chain is not empty: some enabled
    /// instance of a known adjustment is not an identity (SPEC-IMG-001
    /// FR-27).
    #[serde(default)]
    pub adjusted: bool,
}

/// The kind of a node, without its data.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NodeKindTag {
    /// An artboard.
    Artboard,
    /// A group.
    Group,
    /// A shape.
    Shape,
    /// An image.
    Image,
    /// A text box.
    Text,
    /// A kind this build does not know.
    Unknown,
}

/// The view models a client can ask a snapshot of.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ViewModelKind {
    /// The layers panel.
    LayerTree,
    /// The selection.
    Selection,
    /// Undo and redo.
    History,
    /// The document's name, pages and artboards.
    DocumentInfo,
    /// The view of the canvas (SPEC-EDT-001).
    Viewport,
    /// The tools and the cursor (SPEC-EDT-003).
    Tool,
    /// The shown page's guides (SPEC-EDT-011 FR-24).
    Guides,
    /// The view options (SPEC-EDT-011 FR-3).
    ViewOptions,
    /// The rulers' scale (SPEC-EDT-011 FR-8).
    Rulers,
    /// The pages and the active one (SPEC-EDT-012 FR-9).
    Pages,
    /// The artboards' labels on the canvas (SPEC-EDT-012 FR-26).
    ArtboardLabels,
}

/// A change to one view model, or a full snapshot of it.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "model")]
pub enum ViewModelPatch {
    /// The layers panel: `reset` replaces every row; otherwise `upsert` holds
    /// the rows added or changed, `remove` the removed nodes, and `order` the
    /// full order of rows when it changed.
    LayerTree {
        /// The model's revision after this patch.
        revision: u32,
        /// Every row, in panel order.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        reset: Option<Vec<LayerRow>>,
        /// Rows added or changed.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        upsert: Option<Vec<LayerRow>>,
        /// Nodes removed.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        remove: Option<Vec<NodeId>>,
        /// Every node, in panel order.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        order: Option<Vec<NodeId>>,
    },
    /// The selection.
    Selection {
        /// The model's revision after this patch.
        revision: u32,
        /// The full state.
        state: SelectionState,
    },
    /// Undo and redo.
    History {
        /// The model's revision after this patch.
        revision: u32,
        /// The full state.
        state: HistoryView,
    },
    /// The document; `null` while the session has no document.
    DocumentInfo {
        /// The model's revision after this patch.
        revision: u32,
        /// The full state.
        state: Option<DocumentInfo>,
    },
    /// The view of the canvas (SPEC-EDT-001).
    Viewport {
        /// The model's revision after this patch.
        revision: u32,
        /// The full state.
        state: super::ViewportState,
    },
    /// The tools and the cursor (SPEC-EDT-003): always the full state.
    Tool {
        /// The model's revision after this patch.
        revision: u32,
        /// The full state.
        state: super::ToolState,
    },
    /// The shown page's guides (SPEC-EDT-011 FR-24).
    Guides {
        /// The model's revision after this patch.
        revision: u32,
        /// The full state.
        state: super::GuidesState,
    },
    /// The view options and the unit's size (SPEC-EDT-011 FR-3).
    ViewOptions {
        /// The model's revision after this patch.
        revision: u32,
        /// The full state.
        state: super::ViewOptionsState,
    },
    /// The rulers' scale; `null` while `rulers` is off or no document is
    /// open (SPEC-EDT-011 FR-8).
    Rulers {
        /// The model's revision after this patch.
        revision: u32,
        /// The full state.
        state: Option<super::RulersState>,
    },
    /// The pages, the active page and the current artboard; `null` without a
    /// document (SPEC-EDT-012 FR-9).
    Pages {
        /// The model's revision after this patch.
        revision: u32,
        /// The full state.
        state: Option<super::PagesState>,
    },
    /// The artboards' labels on the canvas (SPEC-EDT-012 FR-26).
    ArtboardLabels {
        /// The model's revision after this patch.
        revision: u32,
        /// The full state.
        state: super::ArtboardLabelsState,
    },
}

/// The selection as the UI sees it, with the values of its parameters for
/// the properties panel (SPEC-EDT-006 FR-7, FR-8, FR-15).
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SelectionState {
    /// Back-to-front document order.
    pub ids: Vec<NodeId>,
    /// Page-space bounds; `null` when the selection is empty, spread over
    /// pages, or without extent.
    pub bounds: Option<ViewRect>,
    /// IDs of the parameter sets that apply to every selected node, in
    /// registration order.
    #[serde(default)]
    pub schemas: Vec<String>,
    /// Parameter ID → the value every selected node that has one shares.
    #[serde(default)]
    pub common: BTreeMap<String, ParamValue>,
    /// Parameters whose values differ, in ID order.
    #[serde(default)]
    pub mixed: Vec<String>,
    /// Parameter ID → its choices for this selection.
    #[serde(default)]
    pub choices: BTreeMap<String, Vec<ParamValue>>,
    /// Parameter ID → a note shown with its control.
    #[serde(default)]
    pub notes: BTreeMap<String, Label>,
    /// Whether `Align` and `Distribute` would run (SPEC-EDT-007 FR-20).
    #[serde(default)]
    pub arrange: ArrangeState,
    /// The distinct adjustment IDs the engine does not know in the stacks of
    /// the selected images, in ID order; empty unless every selected node is
    /// an image (SPEC-IMG-001 FR-26).
    #[serde(default, rename = "unknownAdjustments")]
    pub unknown_adjustments: Vec<String>,
}

/// The code of the error each arrange command would fail with for the
/// current selection; absent when it would run (SPEC-EDT-007 FR-20).
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArrangeState {
    /// `Align`'s error code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub align: Option<String>,
    /// `Distribute`'s error code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub distribute: Option<String>,
}

/// An axis-aligned rectangle.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, ts(rename = "Rect"))]
pub struct ViewRect {
    /// Left edge.
    pub x: f64,
    /// Top edge.
    pub y: f64,
    /// Width.
    pub width: f64,
    /// Height.
    pub height: f64,
}

/// Whether undo and redo are available, and their labels.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, ts(rename = "HistoryState"))]
pub struct HistoryView {
    /// Whether there is a step to undo.
    pub can_undo: bool,
    /// Whether there is a step to redo.
    pub can_redo: bool,
    /// Label of the step undo would revert.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub undo_label: Option<Label>,
    /// Label of the step redo would reapply.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub redo_label: Option<Label>,
    /// The last step exceeded the history budget and was not recorded.
    pub last_step_unrecorded: bool,
}

impl From<chromavel_core::HistoryState> for HistoryView {
    fn from(state: chromavel_core::HistoryState) -> Self {
        Self {
            can_undo: state.can_undo,
            can_redo: state.can_redo,
            undo_label: state.undo_label,
            redo_label: state.redo_label,
            last_step_unrecorded: state.last_step_unrecorded,
        }
    }
}

/// The document's identity, mode, pages, artboards and missing assets.
/// `formatVersion` and `missingFonts` with M2.8 and M2.7.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentInfo {
    /// The document.
    pub id: DocumentId,
    /// Its name.
    pub name: String,
    /// The document revision, a 64-bit count, as a decimal string.
    pub revision: String,
    /// The session is read-only (FR-12).
    pub read_only: bool,
    /// Pages in document order.
    pub pages: Vec<PageInfo>,
    /// Artboards in document order.
    pub artboards: Vec<ArtboardInfo>,
    /// The file format version the document was read from, the current one
    /// for a new document (SPEC-ENG-004); a save writes the current one.
    pub format_version: u32,
    /// Assets of the asset table that image nodes show but whose bytes the
    /// store does not have, in hash order (SPEC-AST-001 section 7).
    pub missing_assets: Vec<AssetHash>,
    /// Families text nodes ask for that are neither registered nor bundled, in
    /// name order (SPEC-TYP-001 section 7); the text uses the default family.
    pub missing_fonts: Vec<String>,
    /// Adjustment IDs of image stacks that this build does not know, each
    /// once, in ID order (SPEC-IMG-001 FR-11); kept and not drawn.
    pub unknown_adjustments: Vec<String>,
}

/// A page of [`DocumentInfo`].
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PageInfo {
    /// The page.
    pub id: PageId,
    /// Its name.
    pub name: String,
}

/// An artboard of [`DocumentInfo`].
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ArtboardInfo {
    /// The artboard.
    pub id: NodeId,
    /// Its page.
    pub page: PageId,
    /// Its name.
    pub name: String,
    /// Width and height.
    pub size: [f64; 2],
}
