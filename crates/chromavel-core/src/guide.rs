//! Guides: straight lines across a page that layout snaps to (SPEC-EDT-011
//! FR-16 – FR-20, ADR-028).
//!
//! A page holds an ordered list of guides. They are document data, changed
//! only by the ops `InsertGuide`, `RemoveGuide` and `SetGuideProps`; whether
//! they are shown or locked is editor state, not stored here.

use serde::{Deserialize, Serialize};

use crate::extension::UnknownMembers;
use crate::id::GuideId;
use crate::validate::finite;

/// Most guides a page holds (FR-17, invariant I-13).
pub const MAX_GUIDES_PER_PAGE: usize = 1_000;

/// Which line a guide is.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GuideAxis {
    /// The line y = position.
    Horizontal,
    /// The line x = position.
    Vertical,
}

/// One guide of a page.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Guide {
    pub(crate) id: GuideId,
    pub(crate) axis: GuideAxis,
    pub(crate) position: f64,
    #[serde(default, skip_serializing_if = "UnknownMembers::is_empty")]
    pub(crate) unknown: UnknownMembers,
}

impl Guide {
    /// A guide at `position` page units.
    #[must_use]
    pub fn new(id: GuideId, axis: GuideAxis, position: f64) -> Self {
        Self {
            id,
            axis,
            position,
            unknown: UnknownMembers::new(),
        }
    }

    /// The same guide with these members that this build does not know.
    #[must_use]
    pub fn with_unknown_members(mut self, unknown: UnknownMembers) -> Self {
        self.unknown = unknown;
        self
    }

    /// Stable identifier.
    #[must_use]
    pub fn id(&self) -> GuideId {
        self.id
    }

    /// Which line the guide is; never changes.
    #[must_use]
    pub fn axis(&self) -> GuideAxis {
        self.axis
    }

    /// Its coordinate in page units: y for a horizontal guide, x for a vertical one.
    #[must_use]
    pub fn position(&self) -> f64 {
        self.position
    }

    /// Members of the guide object this build does not know.
    #[must_use]
    pub fn unknown_members(&self) -> &UnknownMembers {
        &self.unknown
    }
}

/// Whether `position` is a valid guide position: finite and at most 1e9 in
/// magnitude (FR-17).
#[must_use]
pub fn valid_position(position: f64) -> bool {
    finite(position)
}

/// Changes to a guide; only fields that are `Some` change. The axis is not
/// patchable (FR-18).
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GuidePatch {
    /// Position in page units.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<f64>,
}

impl GuidePatch {
    /// Applies the patch; returns the patch that restores the previous values
    /// and whether anything changed.
    pub(crate) fn apply_to(self, guide: &mut Guide) -> (Self, bool) {
        let mut previous = Self::default();
        let mut changed = false;
        if let Some(position) = self.position {
            previous.position = Some(guide.position);
            changed |= position.to_bits() != guide.position.to_bits();
            guide.position = position;
        }
        (previous, changed)
    }
}
