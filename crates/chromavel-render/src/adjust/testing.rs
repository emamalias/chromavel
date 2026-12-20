//! The test adjustment of SPEC-IMG-001 FR-16, compiled only in tests and behind the
//! `test-hooks` feature, so that no document made by a production build depends on it.

use super::{AdjustmentDef, AdjustmentParam, AdjustmentUnit, ShaderFn, WorkingSpace};

/// `chromavel.test.invert`: `c' = mix(c, 1 − c, amount)` in gamma space.
#[derive(Clone, Copy, Debug, Default)]
pub struct Invert;

impl Invert {
    /// Its ID.
    pub const ID: &'static str = "chromavel.test.invert";
}

const PARAMS: [AdjustmentParam; 1] = [AdjustmentParam {
    name: "amount",
    min: 0.0,
    max: 1.0,
    default: 0.0,
    step: 0.01,
    precision: 2,
    unit: AdjustmentUnit::None,
}];

impl AdjustmentDef for Invert {
    fn id(&self) -> &str {
        Self::ID
    }

    fn params(&self) -> &[AdjustmentParam] {
        &PARAMS
    }

    fn working_space(&self) -> WorkingSpace {
        WorkingSpace::Gamma
    }

    fn shader(&self) -> ShaderFn {
        ShaderFn {
            name: "adj_chromavel_test_invert",
            source: "fn adj_chromavel_test_invert(c: vec3<f32>, p: vec4<f32>) -> vec3<f32> {\n    \
                     return mix(c, vec3<f32>(1.0) - c, p.x);\n}\n",
        }
    }
}
