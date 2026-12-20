//! Adjustment commands, parameter sets and loading (SPEC-IMG-001 sections 5
//! and 7).
//!
//! The six commands are resolvers: each reads the targets' stacks, computes
//! the new ones and returns one `SetProps` op per changed image, with the
//! whole new stack (section 5, "Model"). Each registered definition is also a
//! parameter set of SPEC-EDT-006, so the properties panel shows it without
//! code of its own (FR-17).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use chromavel_core::{
    AdjustmentId, AdjustmentInstance, ApplyMode, Document, IdGenerator, ImageData, ImagePatch,
    KindPatch, Label, Node, NodeId, NodeKind, Op, Origin, OriginKind, PropPatch, Transaction,
    TransactionId, Value,
};
use chromavel_render::adjust::{
    AdjustmentDef, AdjustmentParam, AdjustmentRegistry, AdjustmentUnit, MAX_CHAIN, WorkingSpace,
    effective,
};

use super::params::{ParamContext, ParamRead, ParamSet, round};
use super::registry::{
    CommandKind, CommandResolver, Registry, Resolution, ResolveContext, wrong_command,
};
use super::resolvers::{LABELS, document_order, targets};
use crate::protocol::{
    AdjustmentInfo, AdjustmentRef, Command, EngineError, ErrorParam, ParamKind, ParamSchema,
    ParamSpec, ParamUnit, ParamValue, Severity, codes,
};

/// History labels of the adjustment commands (section 7).
const ADD: &str = LABELS[17];
const REMOVE: &str = LABELS[18];
const REORDER: &str = LABELS[19];
const SET: &str = LABELS[20];
const TOGGLE: &str = LABELS[21];
const RESET: &str = LABELS[22];

/// The note of a turned-off adjustment's parameters (FR-23).
const NOTE_OFF: &str = "adjust.off";

/// Registers the resolvers of the six commands.
pub(crate) fn register(registry: &mut Registry) {
    registry.register(CommandKind::AddAdjustment, Box::new(AddAdjustment));
    registry.register(CommandKind::RemoveAdjustment, Box::new(RemoveAdjustment));
    registry.register(CommandKind::ReorderAdjustment, Box::new(ReorderAdjustment));
    registry.register(
        CommandKind::SetAdjustmentParams,
        Box::new(SetAdjustmentParams),
    );
    registry.register(
        CommandKind::SetAdjustmentEnabled,
        Box::new(SetAdjustmentEnabled),
    );
    registry.register(CommandKind::ResetAdjustments, Box::new(ResetAdjustments));
}

fn error(code: &str) -> EngineError {
    let severity = if code == codes::ADJUST_STACK_FULL {
        Severity::Warning
    } else {
        Severity::Error
    };
    EngineError::new(code, severity)
}

fn invalid_param(name: &str) -> EngineError {
    error(codes::ADJUST_INVALID_PARAMS).with_param("param", ErrorParam::Text(name.to_owned()))
}

/// The image nodes among the command's targets, with their data.
fn images<'a>(
    cx: &ResolveContext<'a>,
    ids: Option<&[NodeId]>,
) -> Result<Vec<(NodeId, &'a ImageData)>, EngineError> {
    let doc: &'a Document = cx.document;
    let images: Vec<_> = targets(cx, ids)?
        .into_iter()
        .filter_map(|id| match doc.node(id)?.kind() {
            NodeKind::Image(image) => Some((id, image)),
            _ => None,
        })
        .collect();
    if images.is_empty() {
        return Err(error(codes::ADJUST_NOT_APPLICABLE));
    }
    Ok(images)
}

/// The op that gives `id` the stack `stack`.
// TODO(TD-51): the op replaces the whole stack, so concurrent edits of
// different instances of one image overwrite each other.
fn set_stack(id: NodeId, stack: Vec<AdjustmentInstance>) -> Op {
    Op::SetProps {
        id,
        patch: PropPatch {
            kind: Some(KindPatch::Image(ImagePatch {
                adjustments: Some(stack),
                ..ImagePatch::default()
            })),
            ..PropPatch::default()
        },
    }
}

/// One op per image whose stack `change` alters.
fn changed(
    images: &[(NodeId, &ImageData)],
    mut change: impl FnMut(&mut Vec<AdjustmentInstance>) -> Result<(), EngineError>,
) -> Result<Vec<Op>, EngineError> {
    let mut ops = Vec::new();
    for &(id, image) in images {
        let mut stack = image.adjustments().to_vec();
        change(&mut stack)?;
        if stack.len() > MAX_CHAIN {
            return Err(error(codes::ADJUST_STACK_FULL));
        }
        if stack != image.adjustments() {
            ops.push(set_stack(id, stack));
        }
    }
    Ok(ops)
}

fn resolution(ops: Vec<Op>, label: &str) -> Resolution {
    Resolution {
        ops,
        label: Label::new(label),
        selection: None,
        created: Vec::new(),
    }
}

/// The registered definition of `id`.
fn definition<'a>(
    registry: &'a AdjustmentRegistry,
    id: &str,
) -> Result<&'a Arc<dyn AdjustmentDef>, EngineError> {
    registry
        .get(id)
        .ok_or_else(|| error(codes::ADJUST_UNKNOWN).with_debug(id.to_owned()))
}

/// The stored values of `params` for `def`: each declared, a finite number
/// within its range, rounded to its precision.
fn checked(
    def: &dyn AdjustmentDef,
    params: &BTreeMap<String, ParamValue>,
) -> Result<BTreeMap<String, Value>, EngineError> {
    params
        .iter()
        .map(|(name, value)| {
            let param = def
                .params()
                .iter()
                .find(|param| param.name == name)
                .ok_or_else(|| invalid_param(name))?;
            match value {
                ParamValue::Number(number)
                    if number.is_finite() && (param.min..=param.max).contains(number) =>
                {
                    Ok((name.clone(), number_value(param, *number)))
                }
                _ => Err(invalid_param(name)),
            }
        })
        .collect()
}

/// A parameter's value as stored: rounded to its precision.
/// The position at which a new instance of `def` goes into `stack`, by the
/// canonical order of FR-21: before the first instance of a registered
/// definition of the same group with a higher rank, or at the end. Instances
/// of unknown IDs and of other groups do not count; a definition without a
/// group is appended.
pub(crate) fn insertion(
    registry: &AdjustmentRegistry,
    stack: &[AdjustmentInstance],
    def: &dyn AdjustmentDef,
) -> usize {
    let (Some(group), Some(rank)) = (def.group(), registry.rank(def.id())) else {
        return stack.len();
    };
    stack
        .iter()
        .position(|instance| {
            let id = instance.id.as_str();
            registry.rank(id).is_some_and(|other| other > rank)
                && registry.get(id).and_then(|other| other.group()) == Some(group)
        })
        .unwrap_or(stack.len())
}

fn number_value(param: &AdjustmentParam, value: f64) -> Value {
    Value::from(round(value, param.precision))
}

/// The position `at` addresses in `stack`, if any.
fn position(stack: &[AdjustmentInstance], at: &AdjustmentRef) -> Option<usize> {
    match at {
        AdjustmentRef::Index { index } => {
            let index = usize::try_from(*index).ok()?;
            (index < stack.len()).then_some(index)
        }
        AdjustmentRef::Id { id } => stack.iter().position(|instance| instance.id.as_str() == id),
    }
}

/// With `Index`, every target must have the instance; with `Id`, at least one.
fn check_found(images: &[(NodeId, &ImageData)], at: &AdjustmentRef) -> Result<(), EngineError> {
    let found = |image: &&ImageData| position(image.adjustments(), at).is_some();
    let ok = match at {
        AdjustmentRef::Index { .. } => images.iter().map(|(_, image)| image).all(found),
        AdjustmentRef::Id { .. } => images.iter().map(|(_, image)| image).any(found),
    };
    if ok {
        Ok(())
    } else {
        Err(error(codes::ADJUST_NOT_FOUND))
    }
}

/// `AddAdjustment`.
struct AddAdjustment;

impl CommandResolver for AddAdjustment {
    fn resolve(
        &self,
        cx: &mut ResolveContext<'_>,
        command: &Command,
    ) -> Result<Resolution, EngineError> {
        let Command::AddAdjustment {
            ids,
            adjustment,
            index,
            params,
            enabled,
        } = command
        else {
            return Err(wrong_command());
        };
        let def = definition(cx.adjustments, adjustment)?;
        let params = checked(def.as_ref(), params)?;
        let images = images(cx, ids.as_deref())?;
        let id = AdjustmentId::new(def.id()).map_err(|_| error(codes::ADJUST_UNKNOWN))?;
        let instance = AdjustmentInstance::new(id)
            .with_params(params)
            .with_enabled(enabled.unwrap_or(true));
        let ops = changed(&images, |stack| {
            if stack.len() >= MAX_CHAIN {
                return Err(error(codes::ADJUST_STACK_FULL));
            }
            let at = index.map_or_else(
                || insertion(cx.adjustments, stack, def.as_ref()),
                |index| {
                    usize::try_from(index)
                        .unwrap_or(usize::MAX)
                        .min(stack.len())
                },
            );
            stack.insert(at, instance.clone());
            Ok(())
        })?;
        Ok(resolution(ops, ADD))
    }
}

/// `RemoveAdjustment`.
struct RemoveAdjustment;

impl CommandResolver for RemoveAdjustment {
    fn resolve(
        &self,
        cx: &mut ResolveContext<'_>,
        command: &Command,
    ) -> Result<Resolution, EngineError> {
        let Command::RemoveAdjustment { ids, at } = command else {
            return Err(wrong_command());
        };
        let images = images(cx, ids.as_deref())?;
        check_found(&images, at)?;
        let ops = changed(&images, |stack| {
            if let Some(index) = position(stack, at) {
                stack.remove(index);
            }
            Ok(())
        })?;
        Ok(resolution(ops, REMOVE))
    }
}

/// `ReorderAdjustment`.
struct ReorderAdjustment;

impl CommandResolver for ReorderAdjustment {
    fn resolve(
        &self,
        cx: &mut ResolveContext<'_>,
        command: &Command,
    ) -> Result<Resolution, EngineError> {
        let Command::ReorderAdjustment { ids, from, to } = command else {
            return Err(wrong_command());
        };
        let images = images(cx, ids.as_deref())?;
        let at = AdjustmentRef::Index { index: *from };
        check_found(&images, &at)?;
        let ops = changed(&images, |stack| {
            if let Some(from) = position(stack, &at) {
                let to = usize::try_from(*to)
                    .unwrap_or(usize::MAX)
                    .min(stack.len() - 1);
                let instance = stack.remove(from);
                stack.insert(to, instance);
            }
            Ok(())
        })?;
        Ok(resolution(ops, REORDER))
    }
}

/// `SetAdjustmentParams`, recorded or as an interaction's preview.
struct SetAdjustmentParams;

impl CommandResolver for SetAdjustmentParams {
    fn resolve(
        &self,
        cx: &mut ResolveContext<'_>,
        command: &Command,
    ) -> Result<Resolution, EngineError> {
        let Command::SetAdjustmentParams {
            ids, at, params, ..
        } = command
        else {
            return Err(wrong_command());
        };
        resolve_params(cx, ids.as_deref(), at, params)
    }
}

/// The resolution of `SetAdjustmentParams` (section 7), also for an
/// interaction's preview.
pub(crate) fn resolve_params(
    cx: &ResolveContext<'_>,
    ids: Option<&[NodeId]>,
    at: &AdjustmentRef,
    params: &BTreeMap<String, ParamValue>,
) -> Result<Resolution, EngineError> {
    let images = images(cx, ids)?;
    if let AdjustmentRef::Index { .. } = at {
        check_found(&images, at)?;
    }
    let mut ops = Vec::new();
    for &(id, image) in &images {
        let mut stack = image.adjustments().to_vec();
        if let Some(index) = position(&stack, at) {
            let def = definition(cx.adjustments, stack[index].id.as_str())?;
            let values = checked(def.as_ref(), params)?;
            stack[index].params.extend(values);
        } else {
            let AdjustmentRef::Id { id: adjustment } = at else {
                return Err(error(codes::ADJUST_NOT_FOUND));
            };
            let def = definition(cx.adjustments, adjustment)?;
            let values = checked(def.as_ref(), params)?;
            // Defaults on an image without the instance change nothing.
            if def.is_identity(&effective(def.as_ref(), &values)) {
                continue;
            }
            if stack.len() >= MAX_CHAIN {
                return Err(error(codes::ADJUST_STACK_FULL));
            }
            let id = AdjustmentId::new(def.id()).map_err(|_| error(codes::ADJUST_UNKNOWN))?;
            let at = insertion(cx.adjustments, &stack, def.as_ref());
            stack.insert(at, AdjustmentInstance::new(id).with_params(values));
        }
        if stack != image.adjustments() {
            ops.push(set_stack(id, stack));
        }
    }
    Ok(resolution(ops, SET))
}

/// `SetAdjustmentEnabled`.
struct SetAdjustmentEnabled;

impl CommandResolver for SetAdjustmentEnabled {
    fn resolve(
        &self,
        cx: &mut ResolveContext<'_>,
        command: &Command,
    ) -> Result<Resolution, EngineError> {
        let Command::SetAdjustmentEnabled { ids, at, enabled } = command else {
            return Err(wrong_command());
        };
        let images = images(cx, ids.as_deref())?;
        check_found(&images, at)?;
        let ops = changed(&images, |stack| {
            if let Some(index) = position(stack, at) {
                stack[index].enabled = *enabled;
            }
            Ok(())
        })?;
        Ok(resolution(ops, TOGGLE))
    }
}

/// `ResetAdjustments`.
struct ResetAdjustments;

impl CommandResolver for ResetAdjustments {
    fn resolve(
        &self,
        cx: &mut ResolveContext<'_>,
        command: &Command,
    ) -> Result<Resolution, EngineError> {
        let Command::ResetAdjustments { ids, adjustment } = command else {
            return Err(wrong_command());
        };
        let images = images(cx, ids.as_deref())?;
        let registry = cx.adjustments;
        let ops = changed(&images, |stack| {
            // Instances of unknown IDs are another version's data: kept.
            stack.retain(|instance| match adjustment {
                Some(adjustment) => instance.id.as_str() != adjustment,
                None => registry.get(instance.id.as_str()).is_none(),
            });
            Ok(())
        })?;
        Ok(resolution(ops, RESET))
    }
}

fn unit(unit: AdjustmentUnit) -> ParamUnit {
    match unit {
        AdjustmentUnit::Percent => ParamUnit::Percent,
        AdjustmentUnit::Degrees => ParamUnit::Degrees,
        AdjustmentUnit::None => ParamUnit::None,
        AdjustmentUnit::Stops => ParamUnit::Stops,
    }
}

/// The parameter set of a definition (section 5, "Panel").
pub(crate) fn schema(def: &dyn AdjustmentDef) -> ParamSchema {
    ParamSchema {
        id: def.id().to_owned(),
        params: def
            .params()
            .iter()
            .map(|param| ParamSpec {
                id: format!("{}.{}", def.id(), param.name),
                kind: ParamKind::Number {
                    min: param.min,
                    max: param.max,
                    step: param.step,
                    precision: param.precision,
                    unit: unit(param.unit),
                    slider: true,
                },
                // A slider needs the row's width for its track, as opacity's has.
                wide: true,
                default: Some(ParamValue::Number(param.default)),
            })
            .collect(),
        switch: None,
        group: def.group().map(str::to_owned),
    }
}

/// `ListAdjustments`: the registered definitions in registration order.
pub(crate) fn list(registry: &AdjustmentRegistry) -> Vec<AdjustmentInfo> {
    registry
        .iter()
        .map(|def| AdjustmentInfo {
            id: def.id().to_owned(),
            schema: schema(def.as_ref()),
            working_space: match def.working_space() {
                WorkingSpace::Linear => "linear",
                WorkingSpace::Gamma => "gamma",
            }
            .to_owned(),
        })
        .collect()
}

/// A definition as a parameter set of SPEC-EDT-006 (FR-17).
pub(crate) struct AdjustmentSet {
    def: Arc<dyn AdjustmentDef>,
}

impl AdjustmentSet {
    pub(crate) fn new(def: Arc<dyn AdjustmentDef>) -> Self {
        Self { def }
    }

    /// The parameter `param` names, with its position.
    fn param(&self, param: &str) -> Option<(usize, &AdjustmentParam)> {
        let name = param.strip_prefix(self.def.id())?.strip_prefix('.')?;
        self.def
            .params()
            .iter()
            .enumerate()
            .find(|(_, spec)| spec.name == name)
    }

    fn image<'a>(cx: &ParamContext<'a>, id: NodeId) -> Option<&'a ImageData> {
        match cx.document.node(id)?.kind() {
            NodeKind::Image(image) => Some(image),
            _ => None,
        }
    }
}

impl ParamSet for AdjustmentSet {
    fn schema(&self) -> ParamSchema {
        schema(self.def.as_ref())
    }

    fn applies(&self, cx: &ParamContext<'_>, id: NodeId) -> bool {
        Self::image(cx, id).is_some()
    }

    fn read(&self, cx: &ParamContext<'_>, id: NodeId, param: &str) -> ParamRead {
        let (Some(image), Some((index, spec))) = (Self::image(cx, id), self.param(param)) else {
            return ParamRead::None;
        };
        let value = image
            .adjustments()
            .iter()
            .find(|instance| instance.id.as_str() == self.def.id())
            .map_or(spec.default, |instance| {
                effective(self.def.as_ref(), &instance.params)[index]
            });
        ParamRead::Value(ParamValue::Number(value))
    }

    fn write(
        &self,
        cx: &ParamContext<'_>,
        id: NodeId,
        param: &str,
        value: &ParamValue,
    ) -> Result<Vec<Op>, EngineError> {
        let invalid = || EngineError::new(codes::PARAM_INVALID, Severity::Error);
        let (Some(image), Some((_, spec)), ParamValue::Number(number)) =
            (Self::image(cx, id), self.param(param), value)
        else {
            return Err(invalid());
        };
        let mut stack = image.adjustments().to_vec();
        let stored = number_value(spec, *number);
        if let Some(instance) = stack
            .iter_mut()
            .find(|instance| instance.id.as_str() == self.def.id())
        {
            instance.params.insert(spec.name.to_owned(), stored);
            // A change made in the panel is visible (FR-23).
            instance.enabled = true;
        } else {
            // The default on an image without the instance changes nothing.
            if round(*number, spec.precision).to_bits() == spec.default.to_bits() {
                return Ok(Vec::new());
            }
            if stack.len() >= MAX_CHAIN {
                return Err(error(codes::ADJUST_STACK_FULL));
            }
            let adjustment = AdjustmentId::new(self.def.id()).map_err(|_| invalid())?;
            let at = insertion(cx.adjustments, &stack, self.def.as_ref());
            stack.insert(
                at,
                AdjustmentInstance::new(adjustment)
                    .with_params([(spec.name.to_owned(), stored)].into()),
            );
        }
        Ok(vec![set_stack(id, stack)])
    }

    fn label(&self, _param: &str) -> &'static str {
        SET
    }

    /// `adjust.off` while the first instance is disabled in a selected image
    /// (FR-23).
    fn note(&self, cx: &ParamContext<'_>, ids: &[NodeId], param: &str) -> Option<Label> {
        self.param(param)?;
        let off = ids.iter().any(|&id| {
            Self::image(cx, id).is_some_and(|image| {
                image
                    .adjustments()
                    .iter()
                    .find(|instance| instance.id.as_str() == self.def.id())
                    .is_some_and(|instance| !instance.enabled)
            })
        });
        off.then(|| Label::new(NOTE_OFF))
    }
}

/// The distinct unknown adjustment IDs in the stacks of the images `ids`, in
/// ID order; empty unless every one of them is an image (FR-26).
pub(crate) fn unknown_in(
    document: &Document,
    ids: &[NodeId],
    registry: &AdjustmentRegistry,
) -> Vec<String> {
    let mut unknown = BTreeSet::new();
    for &id in ids {
        let Some(NodeKind::Image(image)) = document.node(id).map(Node::kind) else {
            return Vec::new();
        };
        for instance in image.adjustments() {
            if registry.get(instance.id.as_str()).is_none() {
                unknown.insert(instance.id.as_str().to_owned());
            }
        }
    }
    unknown.into_iter().collect()
}

/// The distinct adjustment IDs of image stacks that `registry` does not
/// know, in ID order (FR-11).
pub(crate) fn unknown(document: &Document, registry: &AdjustmentRegistry) -> Vec<String> {
    let mut ids = BTreeSet::new();
    for id in document_order(document) {
        if let Some(NodeKind::Image(image)) = document.node(id).map(Node::kind) {
            for instance in image.adjustments() {
                if registry.get(instance.id.as_str()).is_none() {
                    ids.insert(instance.id.as_str().to_owned());
                }
            }
        }
    }
    ids.into_iter().collect()
}

/// Rewrites every stored parameter of a known instance that differs from its
/// effective value to that value (section 5, "Loading"), as one system
/// transaction on a document not yet installed; the number rewritten.
pub(crate) fn apply_effective(
    document: &mut Document,
    registry: &AdjustmentRegistry,
    ids: &mut dyn IdGenerator,
) -> u32 {
    let mut rewritten = 0u32;
    let mut ops = Vec::new();
    for id in document_order(document) {
        let Some(NodeKind::Image(image)) = document.node(id).map(Node::kind) else {
            continue;
        };
        let mut stack = image.adjustments().to_vec();
        for instance in &mut stack {
            let Some(def) = registry.get(instance.id.as_str()) else {
                continue;
            };
            let values = effective(def.as_ref(), &instance.params);
            for (param, value) in def.params().iter().zip(values) {
                if let Some(stored) = instance.params.get_mut(param.name)
                    && stored.as_f64() != Some(value)
                {
                    *stored = Value::from(value);
                    rewritten += 1;
                }
            }
        }
        if stack != image.adjustments() {
            ops.push(set_stack(id, stack));
        }
    }
    if ops.is_empty() {
        return 0;
    }
    let tx = Transaction {
        id: TransactionId::generate(ids),
        origin: Origin {
            actor: chromavel_core::ActorId::from_raw(0),
            session: chromavel_core::SessionId::from_raw(0),
            kind: OriginKind::System,
        },
        base_revision: document.revision(),
        ops,
        label: Label::new("format.effective_values"),
        undoable: false,
    };
    // Effective values satisfy every rule of a stack, so the ops apply.
    match document.apply_transaction(&tx, ApplyMode::Strict, ids) {
        Ok(_) => rewritten,
        Err(_) => 0,
    }
}

impl super::Session {
    /// `SetComparePreview` (SPEC-IMG-001 FR-22): replaces the set of image nodes
    /// drawn without their adjustments, dropping the content of the nodes that
    /// enter or leave it.
    pub(super) fn set_compare_preview(
        &mut self,
        ids: Option<&[NodeId]>,
        show_original: bool,
    ) -> Result<(), EngineError> {
        let document = self
            .document
            .as_ref()
            .ok_or_else(super::errors::no_document)?;
        let next: BTreeSet<NodeId> = if show_original {
            let targets = match ids {
                Some(ids) => ids,
                None if self.selection.is_empty() => {
                    return Err(super::errors::nothing_selected());
                }
                None => &self.selection,
            };
            if let Some(&missing) = targets.iter().find(|&&id| document.node(id).is_none()) {
                return Err(super::errors::node_error(
                    chromavel_core::OpErrorCode::NodeNotFound,
                    missing,
                ));
            }
            let images: BTreeSet<NodeId> = targets
                .iter()
                .copied()
                .filter(|&id| {
                    document
                        .node(id)
                        .is_some_and(|node| matches!(node.kind(), NodeKind::Image(_)))
                })
                .collect();
            if images.is_empty() {
                return Err(error(codes::ADJUST_NOT_APPLICABLE));
            }
            images
        } else {
            BTreeSet::new()
        };
        let changed: Vec<NodeId> = self.compare.symmetric_difference(&next).copied().collect();
        self.compare = next;
        if !changed.is_empty()
            && let Some(renderer) = self.renderer.renderer.as_mut()
        {
            renderer.invalidate_nodes(&changed);
            self.ids.0.request_frame();
        }
        Ok(())
    }

    /// The image nodes the compare preview draws without their adjustments.
    #[must_use]
    pub fn compare_preview(&self) -> &BTreeSet<NodeId> {
        &self.compare
    }
}
