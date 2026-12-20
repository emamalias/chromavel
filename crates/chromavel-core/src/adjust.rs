//! The adjustment stack of image nodes as data (SPEC-IMG-001 section 6).
//!
//! The core knows no adjustment definition: it keeps each instance's ID, flag
//! and parameters as read, and validates only the structure of a stack
//! (FR-15, invariant I-12). Definitions, effective values and rendering live in
//! `chromavel-render` (ADR-027).

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::extension::Value;

/// Instances per stack (FR-15).
pub const MAX_ADJUSTMENTS: usize = 64;

/// Parameters per instance (FR-15).
pub const MAX_ADJUSTMENT_PARAMS: usize = 64;

/// Longest adjustment ID, in characters (FR-15).
pub const MAX_ADJUSTMENT_ID_LEN: usize = 128;

/// Longest parameter name, in bytes (FR-15).
pub const MAX_PARAM_NAME_LEN: usize = 64;

/// Parameters of an instance by name; any JSON value, so that an unknown
/// adjustment's parameters are kept as read. Ordered by name, so a stack is
/// written deterministically.
pub type AdjustmentParams = BTreeMap<String, Value>;

/// A namespaced adjustment ID such as `chromavel.adjust.exposure`: 1 to 128
/// characters, at least two segments of ASCII letters, digits, `_` and `-`
/// separated by single `.` (FR-15).
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(with = "String"))]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[cfg_attr(feature = "typescript", ts(type = "string"))]
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct AdjustmentId(String);

/// An adjustment ID that breaks the syntax of FR-15.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidAdjustmentId(pub String);

impl fmt::Display for InvalidAdjustmentId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid adjustment ID `{}`", self.0)
    }
}

impl std::error::Error for InvalidAdjustmentId {}

impl AdjustmentId {
    /// The ID `id`, if its syntax is valid.
    ///
    /// # Errors
    ///
    /// [`InvalidAdjustmentId`] when `id` breaks FR-15.
    pub fn new(id: impl Into<String>) -> Result<Self, InvalidAdjustmentId> {
        let id = id.into();
        if is_valid_id(&id) {
            Ok(Self(id))
        } else {
            Err(InvalidAdjustmentId(id))
        }
    }

    /// The ID as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for AdjustmentId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for AdjustmentId {
    type Error = InvalidAdjustmentId;

    fn try_from(id: String) -> Result<Self, Self::Error> {
        Self::new(id)
    }
}

impl From<AdjustmentId> for String {
    fn from(id: AdjustmentId) -> Self {
        id.0
    }
}

/// Whether `id` has the syntax of FR-15.
#[must_use]
pub fn is_valid_id(id: &str) -> bool {
    let len = id.chars().count();
    (1..=MAX_ADJUSTMENT_ID_LEN).contains(&len)
        && id.split('.').count() >= 2
        && id.split('.').all(|segment| {
            !segment.is_empty()
                && segment
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        })
}

/// One entry of an image's adjustment stack (FR-1).
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AdjustmentInstance {
    /// The adjustment's ID.
    pub id: AdjustmentId,
    /// Whether it applies; written only when false.
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    #[cfg_attr(feature = "typescript", ts(as = "Option<bool>", optional))]
    pub enabled: bool,
    /// Parameters by name; written only when not empty.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[cfg_attr(
        feature = "typescript",
        ts(as = "Option<BTreeMap<String, Value>>", optional)
    )]
    pub params: AdjustmentParams,
}

impl AdjustmentInstance {
    /// An enabled instance of `id` without parameters.
    #[must_use]
    pub fn new(id: AdjustmentId) -> Self {
        Self {
            id,
            enabled: true,
            params: AdjustmentParams::new(),
        }
    }

    /// With these parameters.
    #[must_use]
    pub fn with_params(mut self, params: AdjustmentParams) -> Self {
        self.params = params;
        self
    }

    /// With this flag.
    #[must_use]
    pub fn with_enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}

const fn yes() -> bool {
    true
}

#[allow(clippy::trivially_copy_pass_by_ref, reason = "serde's signature")]
const fn is_true(value: &bool) -> bool {
    *value
}

/// What breaks FR-15 in `stack`, or `None` when its structure is valid. IDs are
/// valid by construction.
#[must_use]
pub fn stack_problem(stack: &[AdjustmentInstance]) -> Option<&'static str> {
    if stack.len() > MAX_ADJUSTMENTS {
        return Some("too many adjustments");
    }
    for instance in stack {
        if instance.params.len() > MAX_ADJUSTMENT_PARAMS {
            return Some("too many adjustment parameters");
        }
        if instance
            .params
            .keys()
            .any(|name| name.is_empty() || name.len() > MAX_PARAM_NAME_LEN)
        {
            return Some("adjustment parameter name");
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn t15_id_syntax() {
        for id in [
            "chromavel.adjust.exposure",
            "a.b",
            "com.example-x.my_adj2",
            &format!("a.{}", "b".repeat(126)),
        ] {
            assert!(AdjustmentId::new(id).is_ok(), "{id}");
        }
        for id in [
            "",
            "exposure",
            "a..b",
            ".a.b",
            "a.b.",
            "a.b c",
            "a.é",
            "a/b.c",
            &format!("a.{}", "b".repeat(127)),
        ] {
            assert!(AdjustmentId::new(id).is_err(), "{id}");
        }
    }

    #[test]
    fn t15_instance_encoding() {
        let instance: AdjustmentInstance = serde_json::from_value(json!({ "id": "a.b" })).unwrap();
        assert!(instance.enabled);
        assert!(instance.params.is_empty());
        assert_eq!(
            serde_json::to_value(&instance).unwrap(),
            json!({ "id": "a.b" })
        );
        let full = json!({ "id": "a.b", "enabled": false, "params": { "x": [1, { "y": null }] } });
        let instance: AdjustmentInstance = serde_json::from_value(full.clone()).unwrap();
        assert!(!instance.enabled);
        assert_eq!(serde_json::to_value(&instance).unwrap(), full);
        assert!(serde_json::from_value::<AdjustmentInstance>(json!({ "id": "ab" })).is_err());
        assert!(
            serde_json::from_value::<AdjustmentInstance>(json!({ "id": "a.b", "other": 1 }))
                .is_err()
        );
    }

    #[test]
    fn t15_stack_limits() {
        let id = AdjustmentId::new("a.b").unwrap();
        let one = AdjustmentInstance::new(id);
        assert_eq!(stack_problem(&vec![one.clone(); MAX_ADJUSTMENTS]), None);
        assert!(stack_problem(&vec![one.clone(); MAX_ADJUSTMENTS + 1]).is_some());
        let params = |n: usize| (0..n).map(|i| (format!("p{i}"), json!(i))).collect();
        assert_eq!(
            stack_problem(&[one.clone().with_params(params(MAX_ADJUSTMENT_PARAMS))]),
            None
        );
        assert!(
            stack_problem(&[one.clone().with_params(params(MAX_ADJUSTMENT_PARAMS + 1))]).is_some()
        );
        let named = |name: String| one.clone().with_params([(name, json!(0))].into());
        assert_eq!(
            stack_problem(&[named("x".repeat(MAX_PARAM_NAME_LEN))]),
            None
        );
        assert!(stack_problem(&[named("x".repeat(MAX_PARAM_NAME_LEN + 1))]).is_some());
        assert!(stack_problem(&[named(String::new())]).is_some());
    }
}
