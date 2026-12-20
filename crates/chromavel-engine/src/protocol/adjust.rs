//! The wire types of adjustments (SPEC-IMG-001 section 6): which instance of a
//! stack a command addresses, and what `ListAdjustments` answers.

use serde::{Deserialize, Serialize};

use super::ParamSchema;

/// Which instance of a stack a command addresses.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum AdjustmentRef {
    /// The instance at this position.
    Index {
        /// Its position in the stack.
        index: u32,
    },
    /// The first instance with this adjustment ID.
    Id {
        /// The adjustment's ID.
        id: String,
    },
}

/// One registered adjustment, as `ListAdjustments` gives it.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdjustmentInfo {
    /// Its ID, such as `chromavel.adjust.exposure`.
    pub id: String,
    /// Its parameter set; the schema's ID is the adjustment's.
    pub schema: ParamSchema,
    /// The space it works in: `linear` or `gamma`.
    pub working_space: String,
}
