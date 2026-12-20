//! Parameter sets on the wire (SPEC-EDT-006 section 6): the schemas the
//! properties panel generates its sections from, and the values of parameters.

use serde::{Deserialize, Serialize};

/// The schema of one parameter set: a section of the properties panel.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParamSchema {
    /// The set's ID, namespaced: `chromavel.props.stroke`.
    pub id: String,
    /// Its parameters, in display order.
    pub params: Vec<ParamSpec>,
    /// The toggle drawn in the section's heading (FR-16), by parameter ID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub switch: Option<String>,
    /// A grouping of sections the panel may show together, such as `basic`
    /// for the basic adjustments (SPEC-IMG-001); the panel ignores it until
    /// M4.2.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub group: Option<String>,
}

/// One parameter of a [`ParamSchema`].
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParamSpec {
    /// The parameter's ID, namespaced: `chromavel.props.stroke.width`.
    pub id: String,
    /// What kind of value it takes, with its limits.
    pub kind: ParamKind,
    /// Whether its control takes the whole row instead of half of it.
    #[serde(default)]
    pub wide: bool,
    /// The value a node without one reads, where the set has one: an
    /// adjustment's default (SPEC-IMG-001).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub default: Option<ParamValue>,
}

/// The kind of a parameter's value, which picks its control (FR-16).
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ParamKind {
    /// A number in `min..=max`.
    Number {
        /// Smallest value.
        min: f64,
        /// Largest value.
        max: f64,
        /// One step of the arrow keys and of scrubbing.
        step: f64,
        /// Decimals kept.
        precision: u8,
        /// How the value is shown.
        unit: ParamUnit,
        /// Whether a slider is shown beside the field.
        slider: bool,
    },
    /// On or off.
    Toggle,
    /// An sRGB color with straight alpha.
    Color {
        /// Whether it may be transparent.
        alpha: bool,
    },
    /// One of a list. Empty `choices`: they depend on the selection and come
    /// in `SelectionState.choices`.
    Choice {
        /// The values offered.
        choices: Vec<ParamValue>,
    },
}

/// How a number is shown.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ParamUnit {
    /// A plain number.
    None,
    /// Document units, shown without a unit.
    Length,
    /// Degrees.
    Degrees,
    /// Percent.
    Percent,
    /// Photographic stops (SPEC-IMG-001 section 6).
    Stops,
}

/// A parameter's value: a JSON number, boolean, string, or four numbers (sRGB
/// and straight alpha, `0 – 1`).
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ParamValue {
    /// A number.
    Number(f64),
    /// A toggle's state.
    Bool(bool),
    /// A choice that is a name.
    Text(String),
    /// A color as `[r, g, b, a]`.
    Color([f32; 4]),
}
