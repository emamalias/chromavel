//! The six basic adjustments (SPEC-IMG-001 section 6, FR-20): exposure, temperature
//! and tint, contrast, brightness, saturation and hue, in their canonical order.
//!
//! Their formulas are normative and frozen: changing a constant, a working space or a
//! range changes how saved documents look, and needs a new ID or a format migration.
//! The constants a pixel needs but that depend only on the parameters (the gains of
//! the temperature, the slope of the contrast, the cosine and sine of the hue) are
//! computed in [`AdjustmentDef::uniforms`] in `f64`.

use std::f64::consts::FRAC_PI_4;
use std::sync::Arc;

use super::{AdjustmentDef, AdjustmentParam, AdjustmentUnit, ShaderFn, WorkingSpace};

/// The group of the six (FR-21).
pub const GROUP: &str = "basic";

/// The six definitions, in their canonical order.
#[must_use]
pub fn all() -> [Arc<dyn AdjustmentDef>; 6] {
    [
        Arc::new(Exposure),
        Arc::new(Temperature),
        Arc::new(Contrast),
        Arc::new(Brightness),
        Arc::new(Saturation),
        Arc::new(Hue),
    ]
}

/// A parameter of −100 … +100 in steps of 1.
const fn amount(name: &'static str) -> AdjustmentParam {
    AdjustmentParam {
        name,
        min: -100.0,
        max: 100.0,
        default: 0.0,
        step: 1.0,
        precision: 0,
        unit: AdjustmentUnit::None,
    }
}

/// Rec. 709 luma, as the template's `luma`.
fn luma(c: [f64; 3]) -> f64 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

#[allow(clippy::cast_possible_truncation, reason = "uniforms are f32")]
fn f32s(values: [f64; 4]) -> [f32; 4] {
    values.map(|value| value as f32)
}

/// `chromavel.adjust.exposure`: `c' = c × 2^stops` in linear light.
#[derive(Clone, Copy, Debug, Default)]
pub struct Exposure;

impl Exposure {
    /// Its ID.
    pub const ID: &'static str = "chromavel.adjust.exposure";
}

const EXPOSURE: [AdjustmentParam; 1] = [AdjustmentParam {
    name: "stops",
    min: -5.0,
    max: 5.0,
    default: 0.0,
    step: 0.01,
    precision: 2,
    unit: AdjustmentUnit::Stops,
}];

impl AdjustmentDef for Exposure {
    fn id(&self) -> &str {
        Self::ID
    }
    fn params(&self) -> &[AdjustmentParam] {
        &EXPOSURE
    }
    fn group(&self) -> Option<&str> {
        Some(GROUP)
    }
    fn working_space(&self) -> WorkingSpace {
        WorkingSpace::Linear
    }
    fn shader(&self) -> ShaderFn {
        ShaderFn {
            name: "adj_chromavel_adjust_exposure",
            source: "fn adj_chromavel_adjust_exposure(c: vec3<f32>, p: vec4<f32>) -> vec3<f32> {\n    \
                     return c * p.x;\n}\n",
        }
    }
    fn uniforms(&self, values: &[f64]) -> [f32; 4] {
        f32s([values[0].exp2(), 0.0, 0.0, 0.0])
    }
}

/// `chromavel.adjust.temperature`: white-balance gains in linear light, normalized to
/// a luma of 1.
#[derive(Clone, Copy, Debug, Default)]
pub struct Temperature;

impl Temperature {
    /// Its ID.
    pub const ID: &'static str = "chromavel.adjust.temperature";
}

const TEMPERATURE: [AdjustmentParam; 2] = [amount("temperature"), amount("tint")];

impl AdjustmentDef for Temperature {
    fn id(&self) -> &str {
        Self::ID
    }
    fn params(&self) -> &[AdjustmentParam] {
        &TEMPERATURE
    }
    fn group(&self) -> Option<&str> {
        Some(GROUP)
    }
    fn working_space(&self) -> WorkingSpace {
        WorkingSpace::Linear
    }
    fn shader(&self) -> ShaderFn {
        ShaderFn {
            name: "adj_chromavel_adjust_temperature",
            source: "fn adj_chromavel_adjust_temperature(c: vec3<f32>, p: vec4<f32>) -> vec3<f32> {\n    \
                     return c * p.xyz;\n}\n",
        }
    }
    fn uniforms(&self, values: &[f64]) -> [f32; 4] {
        let t = values[0] / 100.0;
        let n = values[1] / 100.0;
        let r = [
            1.0 + 0.3 * t - 0.05 * n,
            1.0 - 0.25 * n,
            1.0 - 0.3 * t - 0.05 * n,
        ];
        // At least 0.76 within the ranges.
        let y = luma(r);
        f32s([r[0] / y, r[1] / y, r[2] / y, 0.0])
    }
}

/// `chromavel.adjust.contrast`: `c' = (c − 0.5) × k + 0.5` in gamma space, with
/// `k = tan((1 + 0.95 × amount / 100) × π / 4)`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Contrast;

impl Contrast {
    /// Its ID.
    pub const ID: &'static str = "chromavel.adjust.contrast";
}

const CONTRAST: [AdjustmentParam; 1] = [amount("amount")];

impl AdjustmentDef for Contrast {
    fn id(&self) -> &str {
        Self::ID
    }
    fn params(&self) -> &[AdjustmentParam] {
        &CONTRAST
    }
    fn group(&self) -> Option<&str> {
        Some(GROUP)
    }
    fn working_space(&self) -> WorkingSpace {
        WorkingSpace::Gamma
    }
    fn shader(&self) -> ShaderFn {
        ShaderFn {
            name: "adj_chromavel_adjust_contrast",
            source: "fn adj_chromavel_adjust_contrast(c: vec3<f32>, p: vec4<f32>) -> vec3<f32> {\n    \
                     return (c - vec3<f32>(0.5)) * p.x + vec3<f32>(0.5);\n}\n",
        }
    }
    fn uniforms(&self, values: &[f64]) -> [f32; 4] {
        let k = ((1.0 + 0.95 * values[0] / 100.0) * FRAC_PI_4).tan();
        f32s([k, 0.0, 0.0, 0.0])
    }
}

/// `chromavel.adjust.brightness`: `c' = c + amount / 100 × 0.5` in gamma space.
#[derive(Clone, Copy, Debug, Default)]
pub struct Brightness;

impl Brightness {
    /// Its ID.
    pub const ID: &'static str = "chromavel.adjust.brightness";
}

const BRIGHTNESS: [AdjustmentParam; 1] = [amount("amount")];

impl AdjustmentDef for Brightness {
    fn id(&self) -> &str {
        Self::ID
    }
    fn params(&self) -> &[AdjustmentParam] {
        &BRIGHTNESS
    }
    fn group(&self) -> Option<&str> {
        Some(GROUP)
    }
    fn working_space(&self) -> WorkingSpace {
        WorkingSpace::Gamma
    }
    fn shader(&self) -> ShaderFn {
        ShaderFn {
            name: "adj_chromavel_adjust_brightness",
            source: "fn adj_chromavel_adjust_brightness(c: vec3<f32>, p: vec4<f32>) -> vec3<f32> {\n    \
                     return c + vec3<f32>(p.x);\n}\n",
        }
    }
    fn uniforms(&self, values: &[f64]) -> [f32; 4] {
        f32s([values[0] / 100.0 * 0.5, 0.0, 0.0, 0.0])
    }
}

/// `chromavel.adjust.saturation`: `c' = mix(Y(c), c, 1 + amount / 100)` in linear light.
#[derive(Clone, Copy, Debug, Default)]
pub struct Saturation;

impl Saturation {
    /// Its ID.
    pub const ID: &'static str = "chromavel.adjust.saturation";
}

const SATURATION: [AdjustmentParam; 1] = [amount("amount")];

impl AdjustmentDef for Saturation {
    fn id(&self) -> &str {
        Self::ID
    }
    fn params(&self) -> &[AdjustmentParam] {
        &SATURATION
    }
    fn group(&self) -> Option<&str> {
        Some(GROUP)
    }
    fn working_space(&self) -> WorkingSpace {
        WorkingSpace::Linear
    }
    fn shader(&self) -> ShaderFn {
        ShaderFn {
            name: "adj_chromavel_adjust_saturation",
            source: "fn adj_chromavel_adjust_saturation(c: vec3<f32>, p: vec4<f32>) -> vec3<f32> {\n    \
                     return mix(vec3<f32>(luma(c)), c, p.x);\n}\n",
        }
    }
    fn uniforms(&self, values: &[f64]) -> [f32; 4] {
        f32s([1.0 + values[0] / 100.0, 0.0, 0.0, 0.0])
    }
}

/// `chromavel.adjust.hue`: the hue-rotate matrix of the W3C Filter Effects Module
/// Level 1, in gamma space.
#[derive(Clone, Copy, Debug, Default)]
pub struct Hue;

impl Hue {
    /// Its ID.
    pub const ID: &'static str = "chromavel.adjust.hue";
}

const HUE: [AdjustmentParam; 1] = [AdjustmentParam {
    name: "degrees",
    min: -180.0,
    max: 180.0,
    default: 0.0,
    step: 1.0,
    precision: 0,
    unit: AdjustmentUnit::Degrees,
}];

impl AdjustmentDef for Hue {
    fn id(&self) -> &str {
        Self::ID
    }
    fn params(&self) -> &[AdjustmentParam] {
        &HUE
    }
    fn group(&self) -> Option<&str> {
        Some(GROUP)
    }
    fn working_space(&self) -> WorkingSpace {
        WorkingSpace::Gamma
    }
    fn shader(&self) -> ShaderFn {
        ShaderFn {
            name: "adj_chromavel_adjust_hue",
            source: HUE_SOURCE,
        }
    }
    fn uniforms(&self, values: &[f64]) -> [f32; 4] {
        let (sin, cos) = values[0].to_radians().sin_cos();
        f32s([cos, sin, 0.0, 0.0])
    }
}

/// The rows of the hue matrix with `C = p.x` and `S = p.y` (SPEC-IMG-001 section 6).
const HUE_SOURCE: &str = "\
fn adj_chromavel_adjust_hue(c: vec3<f32>, p: vec4<f32>) -> vec3<f32> {
    let k = p.x;
    let s = p.y;
    let r = vec3<f32>(0.213 + 0.787 * k - 0.213 * s, 0.715 - 0.715 * k - 0.715 * s, 0.072 - 0.072 * k + 0.928 * s);
    let g = vec3<f32>(0.213 - 0.213 * k + 0.143 * s, 0.715 + 0.285 * k + 0.140 * s, 0.072 - 0.072 * k - 0.283 * s);
    let b = vec3<f32>(0.213 - 0.213 * k - 0.787 * s, 0.715 - 0.715 * k + 0.715 * s, 0.072 + 0.928 * k + 0.072 * s);
    return vec3<f32>(dot(r, c), dot(g, c), dot(b, c));
}
";
