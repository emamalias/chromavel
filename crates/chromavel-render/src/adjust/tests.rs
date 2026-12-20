//! SPEC-IMG-001 T-1, the unit part of T-18 and the uniform part of T-11.

use std::sync::Arc;

use chromavel_core::adjust::AdjustmentParams;
use naga::back::glsl;
use naga::valid::{Capabilities, ValidationFlags, Validator};
use proptest::prelude::*;
use serde_json::json;

use super::testing::Invert;
use super::*;

/// A configurable definition for the registry's checks.
#[derive(Clone)]
struct Def {
    id: &'static str,
    params: Vec<AdjustmentParam>,
    space: WorkingSpace,
    shader: ShaderFn,
    identity_at_defaults: bool,
}

const NUMBER: AdjustmentParam = AdjustmentParam {
    name: "amount",
    min: -1.0,
    max: 1.0,
    default: 0.0,
    step: 0.1,
    precision: 1,
    unit: AdjustmentUnit::None,
};

/// A linear-space test definition: `c' = c × (1 + amount)`.
const SCALE: ShaderFn = ShaderFn {
    name: "adj_test_scale",
    source: "fn adj_test_scale(c: vec3<f32>, p: vec4<f32>) -> vec3<f32> {\n    \
             return c * (1.0 + p.x);\n}\n",
};

fn scale() -> Def {
    Def {
        id: "test.scale",
        params: vec![NUMBER],
        space: WorkingSpace::Linear,
        shader: SCALE,
        identity_at_defaults: true,
    }
}

impl AdjustmentDef for Def {
    fn id(&self) -> &str {
        self.id
    }
    fn params(&self) -> &[AdjustmentParam] {
        &self.params
    }
    fn working_space(&self) -> WorkingSpace {
        self.space
    }
    fn shader(&self) -> ShaderFn {
        self.shader
    }
    fn is_identity(&self, values: &[f64]) -> bool {
        self.identity_at_defaults
            && self
                .params
                .iter()
                .zip(values)
                .all(|(param, &value)| value.to_bits() == param.default.to_bits())
    }
}

fn register(def: Def) -> Result<(), AdjustmentError> {
    AdjustmentRegistry::new().register(Arc::new(def))
}

fn invalid(def: Def) -> bool {
    matches!(register(def), Err(AdjustmentError::InvalidDefinition(_)))
}

// T-1: the registry refuses each incoherent definition and a duplicate ID.
#[test]
fn t1_registry_checks_definitions() {
    assert_eq!(register(scale()), Ok(()));
    let mut registry = AdjustmentRegistry::new();
    registry.register(Arc::new(scale())).expect("registers");
    assert_eq!(
        registry.register(Arc::new(scale())),
        Err(AdjustmentError::Duplicate("test.scale".into()))
    );
    assert_eq!(registry.len(), 1);
    assert!(registry.get("test.scale").is_some());
    assert!(registry.get("test.other").is_none());

    assert!(invalid(Def {
        id: "noseparator",
        ..scale()
    }));
    let with = |param: AdjustmentParam| Def {
        params: vec![param],
        ..scale()
    };
    assert!(invalid(with(AdjustmentParam {
        default: 2.0,
        ..NUMBER
    })));
    assert!(invalid(with(AdjustmentParam { min: 1.0, ..NUMBER })));
    assert!(invalid(with(AdjustmentParam {
        max: f64::INFINITY,
        ..NUMBER
    })));
    assert!(invalid(with(AdjustmentParam {
        step: 0.0,
        ..NUMBER
    })));
    assert!(invalid(with(AdjustmentParam {
        precision: 9,
        ..NUMBER
    })));
    assert!(invalid(with(AdjustmentParam { name: "", ..NUMBER })));
    assert!(invalid(Def {
        params: vec![NUMBER, NUMBER],
        ..scale()
    }));
    assert!(invalid(Def {
        identity_at_defaults: false,
        ..scale()
    }));
    assert!(invalid(Def {
        shader: ShaderFn {
            name: "scale",
            ..SCALE
        },
        ..scale()
    }));
    // A helper without the prefix.
    assert!(invalid(Def {
        shader: ShaderFn {
            name: "adj_test_scale",
            source: "fn helper(x: f32) -> f32 { return x; }\n\
                     fn adj_test_scale(c: vec3<f32>, p: vec4<f32>) -> vec3<f32> { return c * helper(p.x); }\n",
        },
        ..scale()
    }));
    assert!(matches!(
        register(Def {
            shader: ShaderFn {
                name: "adj_test_scale",
                source: "fn adj_test_scale(c: vec3<f32>, p: vec4<f32>) -> vec3<f32> { return c * q; }\n",
            },
            ..scale()
        }),
        Err(AdjustmentError::Shader(_))
    ));
    assert_eq!(builtin().len(), 6);
}

// T-1: effective values (FR-14) and `is_identity`.
#[test]
fn t1_effective_values_and_identity() {
    let def = Invert;
    let params = |pairs: &[(&str, serde_json::Value)]| -> AdjustmentParams {
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect()
    };
    assert_eq!(effective(&def, &params(&[])), vec![0.0]);
    assert_eq!(
        effective(&def, &params(&[("amount", json!("x"))])),
        vec![0.0]
    );
    assert_eq!(
        effective(&def, &params(&[("amount", json!(null))])),
        vec![0.0]
    );
    assert_eq!(
        effective(&def, &params(&[("amount", json!(-3))])),
        vec![0.0]
    );
    assert_eq!(
        effective(&def, &params(&[("amount", json!(7.5))])),
        vec![1.0]
    );
    assert_eq!(
        effective(&def, &params(&[("amount", json!(0.25))])),
        vec![0.25]
    );
    assert_eq!(
        effective(
            &def,
            &params(&[("amount", json!(0.5)), ("undeclared", json!(9))])
        ),
        vec![0.5]
    );
    assert!(def.is_identity(&[0.0]));
    assert!(!def.is_identity(&[0.01]));
    assert_eq!(uniform_values(&def, &[0.5]), [0.5, 0.0, 0.0, 0.0]);
    let mut registry = AdjustmentRegistry::new();
    registry.register(Arc::new(Invert)).expect("registers");
    for def in registry.iter() {
        let defaults: Vec<f64> = def.params().iter().map(|p| p.default).collect();
        assert!(def.is_identity(&defaults), "{}", def.id());
    }
}

/// Validates `source` under the WebGL2 baseline and translates its entry points to
/// GLSL ES 3.00.
fn translates_to_glsl(source: &str) {
    let module = naga::front::wgsl::parse_str(source).expect("parses");
    let info = Validator::new(ValidationFlags::all(), Capabilities::empty())
        .validate(&module)
        .expect("validates");
    for entry_point in &module.entry_points {
        let options = glsl::Options {
            version: glsl::Version::Embedded {
                version: 300,
                is_webgl: true,
            },
            ..glsl::Options::default()
        };
        let pipeline_options = glsl::PipelineOptions {
            shader_stage: entry_point.stage,
            entry_point: entry_point.name.clone(),
            multiview: None,
        };
        let mut output = String::new();
        glsl::Writer::new(
            &mut output,
            &module,
            &info,
            &options,
            &pipeline_options,
            naga::proc::BoundsCheckPolicies::default(),
        )
        .and_then(|mut writer| writer.write())
        .expect("translates");
        assert!(output.starts_with("#version 300 es"));
    }
}

// T-18 (unit): every registered definition alone and all in registration order
// assemble, validate and translate; a function appears once however often it is in
// the chain; an invalid source is `AdjustmentError::Shader`.
#[test]
fn t18_chains_assemble_validate_and_translate() {
    let mut registry = builtin();
    registry.register(Arc::new(Invert)).expect("registers");
    registry.register(Arc::new(scale())).expect("registers");
    let all: Vec<&dyn AdjustmentDef> = registry.iter().map(AsRef::as_ref).collect();
    for def in &all {
        translates_to_glsl(&assemble(&[*def]).expect("assembles"));
    }
    translates_to_glsl(&assemble(&all).expect("assembles"));
    translates_to_glsl(&assemble(&[]).expect("an empty chain assembles"));

    let twice = assemble(&[&Invert, &Invert, &Invert]).expect("assembles");
    assert_eq!(twice.matches("fn adj_chromavel_test_invert").count(), 1);
    assert_eq!(
        twice
            .matches("adj_chromavel_test_invert(c, chain.params[")
            .count(),
        3
    );
    assert!(twice.contains("chain.params[2]"));

    let broken = Def {
        shader: ShaderFn {
            name: "adj_test_scale",
            source: "fn adj_test_scale(c: vec3<f32>, p: vec4<f32>) -> vec3<f32> { return c * q; }\n",
        },
        ..scale()
    };
    assert!(matches!(
        assemble(&[&Invert, &broken]),
        Err(AdjustmentError::Shader(_))
    ));
    let long: Vec<&dyn AdjustmentDef> = vec![&Invert; MAX_CHAIN + 1];
    assert!(assemble(&long).is_err());
}

// T-5 (unit part): conversions are inserted only where the working space changes.
#[test]
fn t5_conversions_only_where_the_space_changes() {
    use WorkingSpace::{Gamma, Linear};
    assert_eq!(chain_links([]), vec![]);
    assert_eq!(
        chain_links([Gamma, Gamma]),
        vec![Link::Call(0), Link::Call(1)]
    );
    assert_eq!(
        chain_links([Linear, Linear, Gamma, Linear]),
        vec![
            Link::ToLinear,
            Link::Call(0),
            Link::Call(1),
            Link::ToGamma,
            Link::Call(2),
            Link::ToLinear,
            Link::Call(3),
            Link::ToGamma,
        ]
    );
    let scale = scale();
    let source = assemble(&[&Invert, &scale, &scale, &Invert]).expect("assembles");
    assert_eq!(source.matches("c = srgb_to_linear(c);").count(), 1);
    assert_eq!(source.matches("c = linear_to_srgb(c);").count(), 1);
}

fn json_value() -> impl Strategy<Value = serde_json::Value> {
    prop_oneof![
        any::<f64>().prop_map(|v| json!(v)),
        (-1e30f64..1e30).prop_map(|v| json!(v)),
        any::<i64>().prop_map(|v| json!(v)),
        any::<bool>().prop_map(|v| json!(v)),
        ".{0,4}".prop_map(|v| json!(v)),
        Just(json!(null)),
        Just(json!([1, { "a": 2 }])),
    ]
}

proptest! {
    // T-11 (uniform part): any stored parameters give effective values within range
    // and finite uniform values, for every registered definition.
    #[test]
    fn t11_any_params_give_finite_uniforms(
        params in prop::collection::btree_map(
            prop_oneof![
                prop::sample::select(vec!["amount", "stops", "temperature", "tint", "degrees"])
                    .prop_map(str::to_owned),
                "[a-z]{1,8}",
            ],
            json_value(),
            0..6,
        )
    ) {
        let mut registry = builtin();
        registry.register(Arc::new(Invert)).expect("registers");
        registry.register(Arc::new(scale())).expect("registers");
        for def in registry.iter() {
            let values = effective(def.as_ref(), &params);
            for (value, param) in values.iter().zip(def.params()) {
                prop_assert!((param.min..=param.max).contains(value));
            }
            prop_assert!(uniform_values(def.as_ref(), &values).iter().all(|v| v.is_finite()));
        }
    }
}
