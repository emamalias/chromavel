//! Adjustment definitions, their registry and the assembly of fused shaders
//! (SPEC-IMG-001 sections 5 and 6, ADR-027).
//!
//! An adjustment is registered once, as an [`AdjustmentDef`]: an ID, a schema of
//! number parameters, a working space and a WGSL function. The pipeline holds no
//! code for a particular adjustment: it reads an instance's effective values
//! ([`effective`]), skips identities, and fuses a node's chain into one fragment
//! pass ([`assemble`]).

mod assemble;
pub mod basic;
#[cfg(test)]
mod basic_tests;
pub(crate) mod gpu;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod gpu_tests;
#[cfg(any(test, feature = "test-hooks"))]
pub mod testing;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

use chromavel_core::Value;
use chromavel_core::adjust::{
    AdjustmentInstance, AdjustmentParams, MAX_ADJUSTMENT_PARAMS, MAX_PARAM_NAME_LEN,
};

pub use assemble::assemble;
#[cfg(test)]
pub(crate) use assemble::{Link, chain_links};

/// Instances of one chain, and `vec4` parameters of the uniform block (section 5).
pub const MAX_CHAIN: usize = chromavel_core::adjust::MAX_ADJUSTMENTS;

/// The color encoding an adjustment works on (FR-6).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WorkingSpace {
    /// Linear light.
    Linear,
    /// Gamma-encoded sRGB, as stored.
    Gamma,
}

impl WorkingSpace {
    /// `"linear"` or `"gamma"`.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Linear => "linear",
            Self::Gamma => "gamma",
        }
    }
}

/// Which texels an adjustment reads to produce one (the tiling hook of TR-7).
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Footprint {
    /// Only the texel itself: fusable, the same at every resolution.
    PerPixel,
}

/// How a parameter's value is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdjustmentUnit {
    /// A plain number.
    None,
    /// Percent.
    Percent,
    /// Degrees.
    Degrees,
    /// Photographic stops.
    Stops,
}

/// One number parameter of a definition (section 6).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AdjustmentParam {
    /// Its name in the instance's parameters: `stops`.
    pub name: &'static str,
    /// Smallest value.
    pub min: f64,
    /// Largest value.
    pub max: f64,
    /// Default value, an identity of the adjustment.
    pub default: f64,
    /// One step of the arrow keys and of scrubbing.
    pub step: f64,
    /// Decimals kept.
    pub precision: u8,
    /// How it is shown.
    pub unit: AdjustmentUnit,
}

/// A definition's WGSL function: `fn <name>(c: vec3<f32>, p: vec4<f32>) -> vec3<f32>`,
/// with `<name>`, and every helper `source` declares, starting with the definition's
/// prefix ([`function_prefix`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShaderFn {
    /// The function's name.
    pub name: &'static str,
    /// The WGSL source that declares it.
    pub source: &'static str,
}

/// An adjustment (FR-3). Its parameters are numbers; `values` are always effective
/// values ([`effective`]) in [`Self::params`] order.
pub trait AdjustmentDef {
    /// Its ID, with the syntax of FR-15: `chromavel.adjust.exposure`.
    fn id(&self) -> &str;
    /// Its parameters, in display order; at most 64.
    fn params(&self) -> &[AdjustmentParam];
    /// A grouping for the panel: `basic` (M4.2).
    fn group(&self) -> Option<&str> {
        None
    }
    /// The space its function works in.
    fn working_space(&self) -> WorkingSpace;
    /// Which texels it reads.
    fn footprint(&self, _values: &[f64]) -> Footprint {
        Footprint::PerPixel
    }
    /// Its WGSL function.
    fn shader(&self) -> ShaderFn;
    /// Whether these values change no pixel (FR-4). By default: all equal their
    /// defaults.
    fn is_identity(&self, values: &[f64]) -> bool {
        self.params()
            .iter()
            .zip(values)
            .all(|(param, &value)| value.to_bits() == param.default.to_bits())
    }
    /// The instance's `vec4<f32>` of the uniform block. By default: the first four
    /// values.
    fn uniforms(&self, values: &[f64]) -> [f32; 4] {
        let mut out = [0.0; 4];
        for (slot, &value) in out.iter_mut().zip(values) {
            #[allow(clippy::cast_possible_truncation, reason = "uniforms are f32")]
            {
                *slot = value as f32;
            }
        }
        out
    }
}

/// Why a definition or a chain was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AdjustmentError {
    /// A definition with this ID is already registered.
    Duplicate(String),
    /// The definition is not coherent: the cause.
    InvalidDefinition(String),
    /// The assembled shader does not validate: `naga`'s message.
    Shader(String),
}

impl fmt::Display for AdjustmentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Duplicate(id) => write!(f, "adjustment `{id}` is already registered"),
            Self::InvalidDefinition(cause) => write!(f, "invalid adjustment definition: {cause}"),
            Self::Shader(message) => write!(f, "adjustment shader: {message}"),
        }
    }
}

impl std::error::Error for AdjustmentError {}

/// The registered definitions, by ID, in registration order (ADR-027). A definition is
/// never removed or replaced.
#[derive(Clone, Default)]
pub struct AdjustmentRegistry {
    defs: Vec<Arc<dyn AdjustmentDef>>,
    by_id: HashMap<String, usize>,
}

impl fmt::Debug for AdjustmentRegistry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list()
            .entries(self.defs.iter().map(|def| def.id()))
            .finish()
    }
}

impl AdjustmentRegistry {
    /// An empty registry.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers `def` after checking it (section 6).
    ///
    /// # Errors
    ///
    /// [`AdjustmentError::Duplicate`] for an ID already registered;
    /// [`AdjustmentError::InvalidDefinition`] for an ID that breaks FR-15, incoherent
    /// parameters, defaults that are not an identity or a function without the
    /// definition's prefix; [`AdjustmentError::Shader`] when its source does not
    /// validate alone.
    pub fn register(&mut self, def: Arc<dyn AdjustmentDef>) -> Result<(), AdjustmentError> {
        let id = def.id().to_owned();
        if self.by_id.contains_key(&id) {
            return Err(AdjustmentError::Duplicate(id));
        }
        check(def.as_ref())?;
        self.by_id.insert(id, self.defs.len());
        self.defs.push(def);
        Ok(())
    }

    /// Registers `def` without the shader check, for tests of chains that fail
    /// (SPEC-IMG-001 T-18).
    #[cfg(any(test, feature = "test-hooks"))]
    #[doc(hidden)]
    pub fn register_unchecked(&mut self, def: Arc<dyn AdjustmentDef>) {
        self.by_id.insert(def.id().to_owned(), self.defs.len());
        self.defs.push(def);
    }

    /// The definition with this ID.
    #[must_use]
    pub fn get(&self, id: &str) -> Option<&Arc<dyn AdjustmentDef>> {
        self.by_id.get(id).map(|&index| &self.defs[index])
    }

    /// The position of the definition `id` in registration order: its rank
    /// in the canonical order of its group (SPEC-IMG-001 FR-21).
    #[must_use]
    pub fn rank(&self, id: &str) -> Option<usize> {
        self.by_id.get(id).copied()
    }

    /// The definitions in registration order.
    pub fn iter(&self) -> impl Iterator<Item = &Arc<dyn AdjustmentDef>> {
        self.defs.iter()
    }

    /// The number of definitions.
    #[must_use]
    pub fn len(&self) -> usize {
        self.defs.len()
    }

    /// Whether no definition is registered.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.defs.is_empty()
    }
}

/// The built-in definitions: the six basic adjustments, in their canonical order
/// (SPEC-IMG-001 FR-20, FR-21).
///
/// # Panics
///
/// Never: the six are valid definitions, which `basic_tests` checks.
#[must_use]
pub fn builtin() -> AdjustmentRegistry {
    let mut registry = AdjustmentRegistry::new();
    for def in basic::all() {
        // The six are checked by `basic_tests`; a refusal here is a bug in them.
        #[expect(clippy::expect_used, reason = "the built-in definitions are tested")]
        registry
            .register(def)
            .expect("a built-in adjustment definition is valid");
    }
    registry
}

/// The prefix of every WGSL name a definition declares: `adj_` and its ID with `.` and
/// `-` replaced by `_`.
#[must_use]
pub fn function_prefix(id: &str) -> String {
    format!("adj_{}", id.replace(['.', '-'], "_"))
}

/// The effective values of `params` for `def`, in its parameter order (FR-14): a
/// stored number clamped to the range, otherwise the default.
#[must_use]
pub fn effective(def: &dyn AdjustmentDef, params: &AdjustmentParams) -> Vec<f64> {
    def.params()
        .iter()
        .map(|param| match params.get(param.name) {
            Some(Value::Number(number)) => number
                .as_f64()
                .filter(|v| v.is_finite())
                // `+ 0.0` turns −0 into 0, so a stored −0 at a default of 0 is an identity.
                .map_or(param.default, |v| v.clamp(param.min, param.max) + 0.0),
            _ => param.default,
        })
        .collect()
}

/// The instances of `stack` that run (FR-2): enabled, of a registered
/// definition and not an identity at their effective values, each with its
/// definition and those values, in stack order.
#[must_use]
pub fn active<'r>(
    registry: &'r AdjustmentRegistry,
    stack: &[AdjustmentInstance],
) -> Vec<(&'r dyn AdjustmentDef, Vec<f64>)> {
    stack
        .iter()
        .filter(|instance| instance.enabled)
        .filter_map(|instance| {
            let def = registry.get(instance.id.as_str())?.as_ref();
            let values = effective(def, &instance.params);
            (!def.is_identity(&values)).then_some((def, values))
        })
        .collect()
}

/// The uniform values of an instance with these effective values, with any value
/// that is not finite replaced by zero (TR-5).
#[must_use]
pub fn uniform_values(def: &dyn AdjustmentDef, values: &[f64]) -> [f32; 4] {
    def.uniforms(values)
        .map(|value| if value.is_finite() { value } else { 0.0 })
}

/// The checks of [`AdjustmentRegistry::register`] besides the duplicate ID.
fn check(def: &dyn AdjustmentDef) -> Result<(), AdjustmentError> {
    let invalid = |cause: String| Err(AdjustmentError::InvalidDefinition(cause));
    let id = def.id();
    if !chromavel_core::adjust::is_valid_id(id) {
        return invalid(format!("ID `{id}`"));
    }
    let params = def.params();
    if params.len() > MAX_ADJUSTMENT_PARAMS {
        return invalid(format!(
            "`{id}` has more than {MAX_ADJUSTMENT_PARAMS} parameters"
        ));
    }
    for (index, param) in params.iter().enumerate() {
        let name = param.name;
        if name.is_empty()
            || name.len() > MAX_PARAM_NAME_LEN
            || params[..index].iter().any(|p| p.name == name)
        {
            return invalid(format!("`{id}`: parameter name `{name}`"));
        }
        let coherent = param.min.is_finite()
            && param.max.is_finite()
            && param.min < param.max
            && (param.min..=param.max).contains(&param.default)
            && param.step.is_finite()
            && param.step > 0.0
            && param.precision <= 6;
        if !coherent {
            return invalid(format!(
                "`{id}`: parameter `{name}` range, step or precision"
            ));
        }
    }
    let defaults: Vec<f64> = params.iter().map(|p| p.default).collect();
    if !def.is_identity(&defaults) {
        return invalid(format!("`{id}`: the defaults are not an identity"));
    }
    let prefix = function_prefix(id);
    if !def.shader().name.starts_with(&prefix) {
        return invalid(format!(
            "`{id}`: function name without the prefix `{prefix}`"
        ));
    }
    assemble::check_alone(def, &prefix)
}
