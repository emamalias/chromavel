//! Layout aids on the wire (SPEC-EDT-011 section 6): the view options, the
//! guides and the rulers' scale.

use chromavel_core::{GuideAxis, GuideId};
use serde::{Deserialize, Serialize};

/// A unit of the rulers and of the guide and grid dialogs (FR-6).
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Unit {
    /// One page unit.
    #[default]
    Px,
    /// Millimeters: `dpi` / 25.4 page units.
    Mm,
    /// Centimeters: `dpi` / 2.54 page units.
    Cm,
    /// Inches: `dpi` page units.
    In,
    /// Points: `dpi` / 72 page units.
    Pt,
}

impl Unit {
    /// Page units in one of this unit at resolution `dpi` (FR-6).
    #[must_use]
    pub fn size(self, dpi: f64) -> f64 {
        match self {
            Self::Px => 1.0,
            Self::Mm => dpi / 25.4,
            Self::Cm => dpi / 2.54,
            Self::In => dpi,
            Self::Pt => dpi / 72.0,
        }
    }
}

/// The view options of FR-1: editor state, not saved in the document.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent options, one per toggle of the View menu"
)]
pub struct ViewOptions {
    /// The rulers are shown.
    pub rulers: bool,
    /// The unit of the rulers and dialogs.
    pub unit: Unit,
    /// The layout grid is shown.
    pub grid: bool,
    /// Distance between grid lines, 0.01 – 100,000 page units.
    pub grid_spacing: f64,
    /// Every `grid_major`-th line is a major line, 1 – 100; 1: none is.
    pub grid_major: u32,
    /// The pixel grid is shown at high zoom.
    pub pixel_grid: bool,
    /// Guides are shown, hit and snapped to.
    pub guides: bool,
    /// Guides cannot be moved or removed with the pointer.
    pub guides_locked: bool,
    /// Gestures snap.
    pub snapping: bool,
    /// Snapping uses guides.
    pub snap_guides: bool,
    /// Snapping uses the drawn grids.
    pub snap_grid: bool,
    /// Snapping uses artboards, other nodes and equal spacing.
    pub snap_objects: bool,
}

impl Default for ViewOptions {
    fn default() -> Self {
        Self {
            rulers: false,
            unit: Unit::Px,
            grid: false,
            grid_spacing: 10.0,
            grid_major: 10,
            pixel_grid: true,
            guides: true,
            guides_locked: false,
            snapping: true,
            snap_guides: true,
            snap_grid: true,
            snap_objects: true,
        }
    }
}

/// `SetViewOptions`: the members to change, named as in [`ViewOptions`].
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[allow(missing_docs, reason = "each member is the option of the same name")]
pub struct ViewOptionsPatch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub rulers: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub unit: Option<Unit>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub grid: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub grid_spacing: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub grid_major: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub pixel_grid: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub guides: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub guides_locked: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub snapping: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub snap_guides: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub snap_grid: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub snap_objects: Option<bool>,
}

/// The `ViewOptions` view model (FR-3).
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ViewOptionsState {
    /// The options.
    pub options: ViewOptions,
    /// Page units in one `options.unit` (FR-6).
    pub unit_size: f64,
}

impl Default for ViewOptionsState {
    fn default() -> Self {
        Self {
            options: ViewOptions::default(),
            unit_size: 1.0,
        }
    }
}

/// One guide of the shown page.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuideInfo {
    /// The guide.
    pub id: GuideId,
    /// Which line it is.
    pub axis: GuideAxis,
    /// Its coordinate in page units.
    pub position: f64,
}

/// The `Guides` view model: the shown page's guides, in their order (FR-24).
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuidesState {
    /// The guides.
    pub guides: Vec<GuideInfo>,
}

/// The scale of one ruler (FR-7, FR-8). Major tick `k` (0, 1, …) is at
/// `first + k × spacing` canvas CSS px and is labeled `first_value + k ×
/// step`; `first` ≤ 0, so the ticks cover the ruler from its start.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RulerScale {
    /// Canvas CSS px of the first major tick.
    pub first: f64,
    /// CSS px between major ticks.
    pub spacing: f64,
    /// The label of the first major tick, in the unit.
    pub first_value: f64,
    /// The value between major ticks, in the unit.
    pub step: f64,
    /// Equal parts of a major interval that minor ticks mark; 1: none.
    pub divisions: u32,
    /// The selection's bounds along the axis, in canvas CSS px; absent without one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub selection: Option<[f64; 2]>,
}

/// The `Rulers` view model (FR-8).
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RulersState {
    /// The unit of the labels.
    pub unit: Unit,
    /// Decimals of the labels.
    pub decimals: u32,
    /// The top ruler: along x.
    pub horizontal: RulerScale,
    /// The left ruler: along y.
    pub vertical: RulerScale,
}
