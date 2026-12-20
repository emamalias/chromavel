//! Assembly of a chain's fused shader from the template `adjust.wgsl` (SPEC-IMG-001
//! section 5, "Shader assembly"), validated by `naga` (TR-4).

use std::fmt::Write as _;

use naga::valid::{Capabilities, ValidationFlags, Validator};

use super::{AdjustmentDef, AdjustmentError, MAX_CHAIN, WorkingSpace};

/// The template.
pub(crate) const TEMPLATE: &str = include_str!("adjust.wgsl");

/// The template's own functions, which definitions may call but not declare.
const TEMPLATE_FUNCTIONS: [&str; 5] = [
    "vs_main",
    "fs_main",
    "srgb_to_linear",
    "linear_to_srgb",
    "luma",
];

/// One step of a chain's body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Link {
    /// Convert to linear light.
    ToLinear,
    /// Convert to gamma-encoded sRGB.
    ToGamma,
    /// Call the function of the chain's instance at this index.
    Call(usize),
}

/// The steps of a chain: each instance's call, with a conversion only where the
/// working space changes (FR-6). The chain starts and ends in gamma space.
pub(crate) fn chain_links(spaces: impl IntoIterator<Item = WorkingSpace>) -> Vec<Link> {
    let mut current = WorkingSpace::Gamma;
    let mut links = Vec::new();
    for (index, space) in spaces.into_iter().enumerate() {
        if space != current {
            links.push(match space {
                WorkingSpace::Linear => Link::ToLinear,
                WorkingSpace::Gamma => Link::ToGamma,
            });
            current = space;
        }
        links.push(Link::Call(index));
    }
    if current == WorkingSpace::Linear {
        links.push(Link::ToGamma);
    }
    links
}

/// The WGSL of the fused pass of `chain`, validated (TR-4). Each definition's source
/// appears once however often it occurs in the chain.
///
/// # Errors
///
/// [`AdjustmentError::InvalidDefinition`] for a chain longer than 64 instances;
/// [`AdjustmentError::Shader`] when the assembled source does not parse or validate.
pub fn assemble(chain: &[&dyn AdjustmentDef]) -> Result<String, AdjustmentError> {
    let source = source(chain)?;
    validate(&source)?;
    Ok(source)
}

/// The unvalidated WGSL of `chain`.
fn source(chain: &[&dyn AdjustmentDef]) -> Result<String, AdjustmentError> {
    if chain.len() > MAX_CHAIN {
        return Err(AdjustmentError::InvalidDefinition(format!(
            "a chain of more than {MAX_CHAIN} instances"
        )));
    }
    let mut definitions = String::new();
    let mut seen: Vec<&str> = Vec::new();
    for def in chain {
        if !seen.contains(&def.id()) {
            seen.push(def.id());
            definitions.push_str(def.shader().source);
            definitions.push('\n');
        }
    }
    let mut body = String::new();
    for link in chain_links(chain.iter().map(|def| def.working_space())) {
        match link {
            Link::ToLinear => body.push_str("    c = srgb_to_linear(c);\n"),
            Link::ToGamma => body.push_str("    c = linear_to_srgb(c);\n"),
            Link::Call(index) => {
                let _ = writeln!(
                    body,
                    "    c = {}(c, chain.params[{index}]);",
                    chain[index].shader().name
                );
                // Keeps every later step finite (TR-5).
                body.push_str("    c = clamp(c, vec3<f32>(-1e15), vec3<f32>(1e15));\n");
            }
        }
    }
    Ok(TEMPLATE
        .replacen("//#DEFINITIONS", &definitions, 1)
        .replacen("    //#CHAIN\n", &body, 1))
}

/// Parses and validates `source` under the WebGL2 baseline's capabilities.
fn validate(source: &str) -> Result<naga::Module, AdjustmentError> {
    let module = naga::front::wgsl::parse_str(source)
        .map_err(|error| AdjustmentError::Shader(error.emit_to_string(source)))?;
    Validator::new(ValidationFlags::all(), Capabilities::empty())
        .validate(&module)
        .map_err(|error| AdjustmentError::Shader(error.emit_to_string(source)))?;
    Ok(module)
}

/// A definition's source validates alone, and declares only names with `prefix`.
pub(super) fn check_alone(def: &dyn AdjustmentDef, prefix: &str) -> Result<(), AdjustmentError> {
    let module = validate(&source(&[def])?)?;
    let foreign = module
        .functions
        .iter()
        .filter_map(|(_, function)| function.name.as_deref())
        .chain(module.types.iter().filter_map(|(_, ty)| ty.name.as_deref()))
        .chain(
            module
                .constants
                .iter()
                .filter_map(|(_, constant)| constant.name.as_deref()),
        )
        .find(|name| {
            !name.starts_with(prefix) && !TEMPLATE_FUNCTIONS.contains(name) && *name != "Chain"
        });
    match foreign {
        Some(name) => Err(AdjustmentError::InvalidDefinition(format!(
            "`{}` declares `{name}` without the prefix `{prefix}`",
            def.id()
        ))),
        None => Ok(()),
    }
}
