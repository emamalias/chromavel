//! The wire types of export (SPEC-EXP-001 section 6): what an export request
//! names and what `ListExporters` answers.

use std::collections::BTreeMap;

use chromavel_core::NodeId;
use serde::{Deserialize, Serialize};

use super::{ParamSchema, ParamValue};

/// What an export draws; one artboard in this milestone (FR-1).
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ExportTarget {
    /// That artboard and its descendants.
    Artboard {
        /// The artboard.
        id: NodeId,
    },
}

/// An export request (SPEC-EXP-001 section 6).
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportRequest {
    /// What to draw.
    pub target: ExportTarget,
    /// Output pixels per document unit, 0.5 – 4 (FR-1).
    pub scale: f64,
    /// An exporter's ID, such as `chromavel.export.png`.
    pub format: String,
    /// Option values by parameter ID; the defaults for the rest (FR-16).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[cfg_attr(test, ts(as = "Option<BTreeMap<String, ParamValue>>", optional))]
    pub options: BTreeMap<String, ParamValue>,
}

/// One registered exporter, as `ListExporters` gives it (FR-17).
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExporterInfo {
    /// Its ID, such as `chromavel.export.png`.
    pub id: String,
    /// The media type of its files, such as `image/png`.
    pub media_type: String,
    /// The extension of its files without the dot, such as `png`.
    pub extension: String,
    /// Its options; the schema's ID is the exporter's.
    pub schema: ParamSchema,
    /// A value for every option.
    pub defaults: BTreeMap<String, ParamValue>,
    /// Whether its files can hold transparency.
    pub alpha: bool,
}
