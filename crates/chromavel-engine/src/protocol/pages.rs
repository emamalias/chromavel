//! Pages on the wire (SPEC-EDT-012 section 6).

use chromavel_core::{NodeId, PageId};
use serde::{Deserialize, Serialize};

/// The `Pages` view model (FR-9).
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PagesState {
    /// In document order.
    pub pages: Vec<PageRow>,
    /// The active page.
    pub active: PageId,
    /// The selected artboard, or the one holding the first selected node, else
    /// the active page's first artboard; absent when that page has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub current_artboard: Option<NodeId>,
}

/// One page of the `Pages` view model.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PageRow {
    /// The page.
    pub id: PageId,
    /// Its name.
    pub name: String,
    /// How many artboards it holds.
    pub artboards: u32,
}

/// The `ArtboardLabels` view model (FR-26): the active page's labels that
/// are on the canvas, front to back.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ArtboardLabelsState {
    /// One per artboard with a label zone on the canvas.
    pub labels: Vec<ArtboardLabel>,
}

/// The label of one artboard.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ArtboardLabel {
    /// The artboard.
    pub id: NodeId,
    /// Its name.
    pub name: String,
    /// The label zone: x, y, width and height in canvas CSS px.
    pub zone: [f64; 4],
    /// The artboard is selected.
    pub selected: bool,
    /// The artboard is locked: a press on its label passes through.
    pub locked: bool,
}

/// The direction of `GoToArtboard`.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Direction {
    /// The next one in the page's child order.
    Next,
    /// The previous one.
    Previous,
}
