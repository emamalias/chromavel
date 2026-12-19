//! The parameters and answers of the project job functions (SPEC-EDT-009
//! FR-15 – FR-17, section 6), which the browser's job worker calls to make,
//! rewrite and summarize stored documents without a session of the editor.

use chromavel_core::{AssetHash, DocumentId, Paint};
use serde::{Deserialize, Serialize};

/// What `newDocument` makes: the document `NewDocument` would create.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewDocumentParams {
    /// The document's name.
    pub name: String,
    /// The first page's name.
    pub page_name: String,
    /// The artboard's base name.
    pub artboard_name: String,
    /// The artboard's size in page units.
    pub artboard_size: [f64; 2],
    /// The artboard's background; none is transparent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub background: Option<Paint>,
}

/// What `rewriteDocument` changes; both absent rewrites the document at the
/// current format version.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RewriteParams {
    /// A new name, under the rules of `SetDocumentName`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub name: Option<String>,
    /// Give the document a new `DocumentId`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(test, ts(as = "Option<bool>", optional))]
    pub new_id: bool,
}

/// What the project index caches of a stored document (FR-4, FR-17).
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentSummary {
    /// The document's ID.
    pub document_id: DocumentId,
    /// Its name.
    pub name: String,
    /// The format version the bytes were read from.
    pub format_version: u32,
    /// The size of the first artboard of the first page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub artboard: Option<[f64; 2]>,
    /// Every entry of the asset table, ascending.
    pub assets: Vec<AssetHash>,
}
