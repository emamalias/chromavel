//! Parameter sets (SPEC-EDT-006 sections 5 – 7): named groups of parameters
//! with a schema, which the properties panel shows as sections.
//!
//! A [`ParamSet`] says which nodes it applies to, reads a parameter's value
//! from a node and writes one as ops. The [`ParamRegistry`] holds the sets in
//! registration order; the session registers the built-in ones at its start.
//! From the registry come the selection's values for the `Selection` view
//! model and the ops of `SetParam`.

mod builtin;

use std::collections::BTreeMap;

use chromavel_core::{Document, Label, NodeId, Op, TextExtents};
use chromavel_render::chromavel_text::FontRegistry;

use super::registry::{CommandResolver, Resolution, ResolveContext, wrong_command};
use super::resolvers::{counted, targets};
use super::transform;
use crate::protocol::{
    Command, EngineError, ParamKind, ParamSchema, ParamSpec, ParamValue, Severity, codes,
};

pub(crate) use builtin::register_builtin;

/// What a set reads from.
pub struct ParamContext<'a> {
    /// The document.
    pub document: &'a Document,
    /// The laid-out size of text nodes, for their boxes.
    pub text: &'a dyn TextExtents,
    /// The fonts, for choices and notes; absent while values are read and
    /// commands resolved, when text may be laid out.
    pub fonts: Option<&'a FontRegistry>,
    /// The adjustment definitions, for the canonical order of new instances
    /// (SPEC-IMG-001 FR-21).
    pub adjustments: &'a chromavel_render::adjust::AdjustmentRegistry,
}

/// A node's value of a parameter (FR-8).
#[derive(Clone, Debug, PartialEq)]
pub enum ParamRead {
    /// The node has no value: the fill color of a shape without a fill.
    None,
    /// Its value.
    Value(ParamValue),
    /// Values that differ within the node: four different corner radii.
    Mixed,
}

/// A parameter set (FR-6).
pub trait ParamSet {
    /// The set's schema.
    fn schema(&self) -> ParamSchema;

    /// Whether the set applies to the node.
    fn applies(&self, cx: &ParamContext<'_>, id: NodeId) -> bool;

    /// The node's value of `param`, unrounded.
    fn read(&self, cx: &ParamContext<'_>, id: NodeId, param: &str) -> ParamRead;

    /// The ops that give the node `value`, which has the kind of the
    /// parameter's schema and is within its range.
    ///
    /// # Errors
    ///
    /// `param.invalid` for a value the set does not accept.
    fn write(
        &self,
        cx: &ParamContext<'_>,
        id: NodeId,
        param: &str,
        value: &ParamValue,
    ) -> Result<Vec<Op>, EngineError>;

    /// The choices of `param` for the selection `ids` (FR-15).
    fn choices(
        &self,
        _cx: &ParamContext<'_>,
        _ids: &[NodeId],
        _param: &str,
    ) -> Option<Vec<ParamValue>> {
        None
    }

    /// A note shown with `param`'s control for the selection `ids` (FR-15).
    fn note(&self, _cx: &ParamContext<'_>, _ids: &[NodeId], _param: &str) -> Option<Label> {
        None
    }

    /// Whether only transformable targets may change (FR-12): the layout set.
    fn transforms(&self) -> bool {
        false
    }

    /// Whether the set's parameters are a creation tool's style, remembered
    /// for its next node (SPEC-EDT-006 FR-33).
    fn style(&self) -> bool {
        false
    }

    /// The history label code of a `SetParam` of `param`.
    fn label(&self, _param: &str) -> &'static str {
        super::resolvers::LABELS[2]
    }
}

/// The registered sets, in registration order.
#[derive(Default)]
pub struct ParamRegistry {
    sets: Vec<Box<dyn ParamSet>>,
    schemas: Vec<ParamSchema>,
}

impl std::fmt::Debug for ParamRegistry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list()
            .entries(self.schemas.iter().map(|schema| &schema.id))
            .finish()
    }
}

/// The values of the selection's parameters (FR-7, FR-8, FR-15).
#[derive(Debug, Default, PartialEq)]
pub(crate) struct SelectionValues {
    pub(crate) schemas: Vec<String>,
    pub(crate) common: BTreeMap<String, ParamValue>,
    pub(crate) mixed: Vec<String>,
    pub(crate) choices: BTreeMap<String, Vec<ParamValue>>,
    pub(crate) notes: BTreeMap<String, Label>,
}

fn invalid(debug: &str) -> EngineError {
    EngineError::new(codes::PARAM_INVALID, Severity::Error).with_debug(debug.to_owned())
}

/// `value` rounded to `precision` decimals, without a negative zero.
pub(crate) fn round(value: f64, precision: u8) -> f64 {
    let scale = 10f64.powi(i32::from(precision));
    let rounded = (value * scale).round() / scale;
    if rounded == 0.0 { 0.0 } else { rounded }
}

/// A read value rounded as its schema says.
fn rounded(spec: &ParamSpec, value: ParamValue) -> ParamValue {
    match (&spec.kind, value) {
        (ParamKind::Number { precision, .. }, ParamValue::Number(number)) => {
            ParamValue::Number(round(number, *precision))
        }
        (_, value) => value,
    }
}

impl ParamRegistry {
    /// Registers `set` after the others.
    ///
    /// # Errors
    ///
    /// `param.duplicate` when its ID or one of its parameter IDs is taken.
    pub fn register(&mut self, set: Box<dyn ParamSet>) -> Result<(), EngineError> {
        let schema = set.schema();
        let taken = |id: &str| {
            self.schemas
                .iter()
                .any(|other| other.id == id || other.params.iter().any(|param| param.id == id))
        };
        let mut own: Vec<&str> = schema
            .params
            .iter()
            .map(|param| param.id.as_str())
            .collect();
        own.push(&schema.id);
        let count = own.len();
        own.sort_unstable();
        own.dedup();
        if own.len() != count || own.iter().any(|id| taken(id)) {
            return Err(EngineError::new(codes::PARAM_DUPLICATE, Severity::Error)
                .with_debug(schema.id.clone()));
        }
        self.schemas.push(schema);
        self.sets.push(set);
        Ok(())
    }

    /// The schemas, in registration order.
    #[must_use]
    pub fn schemas(&self) -> &[ParamSchema] {
        &self.schemas
    }

    /// The set holding `param`, with the parameter's spec.
    fn find(&self, param: &str) -> Option<(&dyn ParamSet, &ParamSpec)> {
        self.schemas
            .iter()
            .zip(&self.sets)
            .find_map(|(schema, set)| {
                schema
                    .params
                    .iter()
                    .find(|spec| spec.id == param)
                    .map(|spec| (set.as_ref(), spec))
            })
    }

    /// The values of the selection `ids` (FR-7, FR-8, FR-15): one pass over
    /// the selected nodes for each parameter of each set that applies to all.
    pub(crate) fn selection_values(
        &self,
        cx: &ParamContext<'_>,
        ids: &[NodeId],
    ) -> SelectionValues {
        let mut values = SelectionValues::default();
        if ids.is_empty() {
            return values;
        }
        for (schema, set) in self.schemas.iter().zip(&self.sets) {
            if !ids.iter().all(|&id| set.applies(cx, id)) {
                continue;
            }
            values.schemas.push(schema.id.clone());
            for spec in &schema.params {
                let mut shared: Option<ParamValue> = None;
                let mut mixed = false;
                for &id in ids {
                    match set.read(cx, id, &spec.id) {
                        ParamRead::None => {}
                        ParamRead::Mixed => mixed = true,
                        ParamRead::Value(value) => {
                            let value = rounded(spec, value);
                            match &shared {
                                None => shared = Some(value),
                                Some(other) if *other != value => mixed = true,
                                Some(_) => {}
                            }
                        }
                    }
                    if mixed {
                        break;
                    }
                }
                if mixed {
                    values.mixed.push(spec.id.clone());
                } else if let Some(value) = shared {
                    values.common.insert(spec.id.clone(), value);
                }
            }
        }
        values.mixed.sort();
        values
    }

    /// Adds the choices and notes of the sets in `values.schemas` (FR-15).
    /// Separate from [`Self::selection_values`] so that the font registry is
    /// borrowed only while no text is laid out.
    pub(crate) fn selection_choices(
        &self,
        cx: &ParamContext<'_>,
        ids: &[NodeId],
        values: &mut SelectionValues,
    ) {
        for (schema, set) in self.schemas.iter().zip(&self.sets) {
            if !values.schemas.contains(&schema.id) {
                continue;
            }
            for spec in &schema.params {
                if let Some(choices) = set.choices(cx, ids, &spec.id) {
                    values.choices.insert(spec.id.clone(), choices);
                }
                if let Some(note) = set.note(cx, ids, &spec.id) {
                    values.notes.insert(spec.id.clone(), note);
                }
            }
        }
    }

    /// The resolution of `SetParam` (section 7). With `preview`, every target
    /// gets its ops even when its value would not change, so that the
    /// preview replaces the previous one wholly; otherwise a target that
    /// already has the value is left out.
    pub(crate) fn resolve(
        &self,
        cx: &ResolveContext<'_>,
        ids: Option<&[NodeId]>,
        param: &str,
        value: &ParamValue,
        preview: bool,
    ) -> Result<Resolution, EngineError> {
        let (set, spec) = self.find(param).ok_or_else(|| {
            EngineError::new(codes::PARAM_UNKNOWN, Severity::Error).with_debug(param.to_owned())
        })?;
        let value = validate(spec, value)?;
        let pcx = ParamContext {
            document: cx.document,
            text: cx.text,
            fonts: None,
            adjustments: cx.adjustments,
        };
        let mut nodes: Vec<NodeId> = targets(cx, ids)?
            .into_iter()
            .filter(|&id| set.applies(&pcx, id))
            .collect();
        if nodes.is_empty() {
            return Err(EngineError::new(
                codes::PARAM_NOT_APPLICABLE,
                Severity::Error,
            ));
        }
        if set.transforms() {
            nodes = transform::transformable(cx.document, &nodes);
            if nodes.is_empty() {
                return Err(EngineError::new(codes::SELECTION_LOCKED, Severity::Warning));
            }
        }
        let count = nodes.len();
        let mut ops = Vec::new();
        for id in nodes {
            if !preview
                && let ParamRead::Value(current) = set.read(&pcx, id, param)
                && rounded(spec, current) == value
            {
                continue;
            }
            ops.extend(set.write(&pcx, id, param, &value)?);
        }
        Ok(Resolution {
            ops,
            label: counted(set.label(param), count),
            selection: None,
            created: Vec::new(),
        })
    }
}

impl ParamRegistry {
    /// The targets of a `SetParam` of `param` whose style is remembered
    /// (FR-33), back to front: none unless `param` is a style parameter.
    pub(crate) fn style_targets(
        &self,
        cx: &ResolveContext<'_>,
        ids: Option<&[NodeId]>,
        param: &str,
    ) -> Vec<NodeId> {
        let Some((set, _)) = self.find(param).filter(|(set, _)| set.style()) else {
            return Vec::new();
        };
        let pcx = ParamContext {
            document: cx.document,
            text: cx.text,
            fonts: None,
            adjustments: cx.adjustments,
        };
        targets(cx, ids)
            .unwrap_or_default()
            .into_iter()
            .filter(|&id| set.applies(&pcx, id))
            .collect()
    }
}

/// `value` checked against the parameter's kind (TR-8), numbers rounded to
/// its precision.
fn validate(spec: &ParamSpec, value: &ParamValue) -> Result<ParamValue, EngineError> {
    match (&spec.kind, value) {
        (
            ParamKind::Number {
                min,
                max,
                precision,
                ..
            },
            ParamValue::Number(number),
        ) => {
            if !number.is_finite() || number < min || number > max {
                return Err(invalid("number out of range"));
            }
            Ok(ParamValue::Number(round(*number, *precision)))
        }
        (ParamKind::Toggle, ParamValue::Bool(_)) => Ok(value.clone()),
        (ParamKind::Color { alpha }, ParamValue::Color(color)) => {
            if color
                .iter()
                .all(|c| c.is_finite() && (0.0..=1.0).contains(c))
                && (*alpha || color[3].total_cmp(&1.0).is_eq())
            {
                Ok(value.clone())
            } else {
                Err(invalid("color out of range"))
            }
        }
        (ParamKind::Choice { choices }, ParamValue::Text(_) | ParamValue::Number(_))
            if choices.is_empty() || choices.contains(value) =>
        {
            match value {
                ParamValue::Number(number) if !number.is_finite() => Err(invalid("not finite")),
                _ => Ok(value.clone()),
            }
        }
        _ => Err(invalid("value of another kind")),
    }
}

/// The resolver of `SetParam` without `interaction`.
pub(crate) struct SetParam;

impl CommandResolver for SetParam {
    fn resolve(
        &self,
        cx: &mut ResolveContext<'_>,
        command: &Command,
    ) -> Result<Resolution, EngineError> {
        let Command::SetParam {
            ids, param, value, ..
        } = command
        else {
            return Err(wrong_command());
        };
        cx.params.resolve(cx, ids.as_deref(), param, value, false)
    }
}

#[cfg(test)]
mod tests;
