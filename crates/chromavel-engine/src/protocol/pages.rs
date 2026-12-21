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
