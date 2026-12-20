//! SPEC-IMG-001 T-1 and T-11 for the six basic adjustments (M4.2).

use chromavel_core::adjust::AdjustmentParams;
use proptest::prelude::*;
use serde_json::json;

use super::basic::{Brightness, Contrast, Exposure, GROUP, Hue, Saturation, Temperature};
use super::*;

const IDS: [&str; 6] = [
    Exposure::ID,
    Temperature::ID,
    Contrast::ID,
    Brightness::ID,
    Saturation::ID,
    Hue::ID,
];

thread_local! {
    /// Registering validates every shader, so the tests share one registry per thread.
    static REGISTRY: AdjustmentRegistry = builtin();
}

fn def(id: &str) -> Arc<dyn AdjustmentDef> {
    REGISTRY.with(|registry| registry.get(id).expect("registered").clone())
}

fn uniforms(id: &str, values: &[f64]) -> [f32; 4] {
    uniform_values(def(id).as_ref(), values)
}

fn close(actual: f32, expected: f64) -> bool {
    let tolerance = 1e-6 * expected.abs().max(1.0);
    (f64::from(actual) - expected).abs() <= tolerance
}

/// A parameter's name, range, step, precision and unit.
type Spec = (&'static str, f64, f64, f64, u8, AdjustmentUnit);

// T-1: the registry holds exactly the six, in canonical order, with section 6's schema.
#[test]
fn t1_builtin_registers_the_six() {
    let registry = builtin();
    let ids: Vec<&str> = registry.iter().map(|def| def.id()).collect();
    assert_eq!(ids, IDS);
    let expected: [(&str, &[Spec], WorkingSpace); 6] = [
        (
            Exposure::ID,
            &[("stops", -5.0, 5.0, 0.01, 2, AdjustmentUnit::Stops)],
            WorkingSpace::Linear,
        ),
        (
            Temperature::ID,
            &[
                ("temperature", -100.0, 100.0, 1.0, 0, AdjustmentUnit::None),
                ("tint", -100.0, 100.0, 1.0, 0, AdjustmentUnit::None),
            ],
            WorkingSpace::Linear,
        ),
        (
            Contrast::ID,
            &[("amount", -100.0, 100.0, 1.0, 0, AdjustmentUnit::None)],
            WorkingSpace::Gamma,
        ),
        (
            Brightness::ID,
            &[("amount", -100.0, 100.0, 1.0, 0, AdjustmentUnit::None)],
            WorkingSpace::Gamma,
        ),
        (
            Saturation::ID,
            &[("amount", -100.0, 100.0, 1.0, 0, AdjustmentUnit::None)],
            WorkingSpace::Linear,
        ),
        (
            Hue::ID,
            &[("degrees", -180.0, 180.0, 1.0, 0, AdjustmentUnit::Degrees)],
            WorkingSpace::Gamma,
        ),
    ];
    for (id, params, space) in expected {
        let def = def(id);
        assert_eq!(def.group(), Some(GROUP), "{id}");
        assert_eq!(def.working_space(), space, "{id}");
        assert_eq!(def.footprint(&[]), Footprint::PerPixel, "{id}");
        let actual: Vec<_> = def
            .params()
            .iter()
            .map(|p| (p.name, p.min, p.max, p.step, p.precision, p.unit))
            .collect();
        assert_eq!(actual, params.to_vec(), "{id}");
        assert!(def.params().iter().all(|p| p.default == 0.0), "{id}");
    }
}

// T-1: an identity at the defaults, and not one step away in each parameter.
#[test]
fn t1_identity_only_at_the_defaults() {
    for def in builtin().iter() {
        let defaults: Vec<f64> = def.params().iter().map(|p| p.default).collect();
        assert!(def.is_identity(&defaults), "{}", def.id());
        for (index, param) in def.params().iter().enumerate() {
            for delta in [param.step, -param.step] {
                let mut values = defaults.clone();
                values[index] += delta;
                assert!(!def.is_identity(&values), "{} {}", def.id(), param.name);
            }
        }
    }
}

// T-1: `uniforms` gives section 6's computed values, the identity at the defaults and
// finite values at every corner of the ranges.
#[test]
fn t1_uniforms_match_the_computed_values() {
    let cases: [(&str, &[f64], [f64; 3]); 14] = [
        (Exposure::ID, &[1.0], [2.0, 0.0, 0.0]),
        (Exposure::ID, &[-5.0], [0.031_25, 0.0, 0.0]),
        (Exposure::ID, &[5.0], [32.0, 0.0, 0.0]),
        (
            Temperature::ID,
            &[100.0, 0.0],
            [1.3 / 1.042_12, 1.0 / 1.042_12, 0.7 / 1.042_12],
        ),
        (
            Temperature::ID,
            &[0.0, 100.0],
            [0.95 / 0.806_96, 0.75 / 0.806_96, 0.95 / 0.806_96],
        ),
        (Contrast::ID, &[100.0], [25.451_7, 0.0, 0.0]),
        (Contrast::ID, &[50.0], [2.286_2, 0.0, 0.0]),
        (Contrast::ID, &[-100.0], [0.039_290, 0.0, 0.0]),
        (Brightness::ID, &[100.0], [0.5, 0.0, 0.0]),
        (Brightness::ID, &[-50.0], [-0.25, 0.0, 0.0]),
        (Saturation::ID, &[-100.0], [0.0, 0.0, 0.0]),
        (Saturation::ID, &[100.0], [2.0, 0.0, 0.0]),
        (Hue::ID, &[90.0], [0.0, 1.0, 0.0]),
        (Hue::ID, &[180.0], [-1.0, 0.0, 0.0]),
    ];
    for (id, values, expected) in cases {
        let actual = uniforms(id, values);
        for (a, e) in actual.iter().zip(expected) {
            // The table's values have five or six significant digits.
            let tolerance = 1e-4 * e.abs().max(1.0);
            assert!(
                (f64::from(*a) - e).abs() <= tolerance,
                "{id} {values:?}: {actual:?}"
            );
        }
    }
    // Exactly, where the table's value is exact.
    assert!(close(uniforms(Exposure::ID, &[1.0])[0], 2.0));
    assert!(close(uniforms(Brightness::ID, &[-50.0])[0], -0.25));
    // The identity uniforms at the defaults.
    let identity: [(&str, &[f64], [f64; 2]); 6] = [
        (Exposure::ID, &[0.0], [1.0, 0.0]),
        (Temperature::ID, &[0.0, 0.0], [1.0, 1.0]),
        (Contrast::ID, &[0.0], [1.0, 0.0]),
        (Brightness::ID, &[0.0], [0.0, 0.0]),
        (Saturation::ID, &[0.0], [1.0, 0.0]),
        (Hue::ID, &[0.0], [1.0, 0.0]),
    ];
    for (id, values, expected) in identity {
        let actual = uniforms(id, values);
        assert!(close(actual[0], expected[0]), "{id}: {actual:?}");
        assert!(close(actual[1], expected[1]), "{id}: {actual:?}");
    }
    // Every corner of the ranges is finite.
    for def in builtin().iter() {
        let params = def.params();
        for corner in 0..(1u32 << params.len()) {
            let values: Vec<f64> = params
                .iter()
                .enumerate()
                .map(|(i, p)| if corner & (1 << i) == 0 { p.min } else { p.max })
                .collect();
            assert!(
                def.uniforms(&values).iter().all(|v| v.is_finite()),
                "{} {values:?}",
                def.id()
            );
        }
    }
}

// T-1: `effective` clamps to the ranges.
#[test]
fn t1_effective_clamps() {
    let params = |name: &str, value: f64| -> AdjustmentParams {
        [(name.to_owned(), json!(value))].into_iter().collect()
    };
    assert_eq!(
        effective(def(Exposure::ID).as_ref(), &params("stops", -7.0)),
        [-5.0]
    );
    assert_eq!(
        effective(def(Hue::ID).as_ref(), &params("degrees", 400.0)),
        [180.0]
    );
}

// A reference of the fused pass in `f32`, for T-11.

fn to_linear(x: f32) -> f32 {
    let a = x.abs();
    let v = if a <= 0.040_45 {
        a / 12.92
    } else {
        ((a + 0.055) / 1.055).powf(2.4)
    };
    v.copysign(x)
}

fn to_gamma(x: f32) -> f32 {
    let a = x.abs();
    let v = if a <= 0.003_130_8 {
        a * 12.92
    } else {
        1.055 * a.powf(1.0 / 2.4) - 0.055
    };
    v.copysign(x)
}

fn luma32(c: [f32; 3]) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

/// One instance's function on `c`, as its WGSL source.
fn apply(id: &str, c: [f32; 3], p: [f32; 4]) -> [f32; 3] {
    match id {
        Exposure::ID => c.map(|x| x * p[0]),
        Temperature::ID => [c[0] * p[0], c[1] * p[1], c[2] * p[2]],
        Contrast::ID => c.map(|x| (x - 0.5) * p[0] + 0.5),
        Brightness::ID => c.map(|x| x + p[0]),
        Saturation::ID => {
            let y = luma32(c);
            c.map(|x| y + (x - y) * p[0])
        }
        Hue::ID => {
            let (k, s) = (p[0], p[1]);
            let rows = [
                [
                    0.213 + 0.787 * k - 0.213 * s,
                    0.715 - 0.715 * k - 0.715 * s,
                    0.072 - 0.072 * k + 0.928 * s,
                ],
                [
                    0.213 - 0.213 * k + 0.143 * s,
                    0.715 + 0.285 * k + 0.140 * s,
                    0.072 - 0.072 * k - 0.283 * s,
                ],
                [
                    0.213 - 0.213 * k - 0.787 * s,
                    0.715 - 0.715 * k + 0.715 * s,
                    0.072 + 0.928 * k + 0.072 * s,
                ],
            ];
            rows.map(|row| row[0] * c[0] + row[1] * c[1] + row[2] * c[2])
        }
        _ => unreachable!("{id}"),
    }
}

/// The chain on one straight color, returning every intermediate and the result.
fn run(chain: &[(&str, Vec<f64>)], c: [f32; 3], bound: bool) -> (Vec<[f32; 3]>, [f32; 3]) {
    let mut c = c;
    let mut space = WorkingSpace::Gamma;
    let mut steps = Vec::new();
    for (id, values) in chain {
        let def = def(id);
        let wanted = def.working_space();
        if wanted != space {
            c = c.map(match wanted {
                WorkingSpace::Linear => to_linear,
                WorkingSpace::Gamma => to_gamma,
            });
            space = wanted;
        }
        c = apply(id, c, uniform_values(def.as_ref(), values));
        if bound {
            c = c.map(|x| x.clamp(-1e15, 1e15));
        }
        steps.push(c);
    }
    if space == WorkingSpace::Linear {
        c = c.map(to_gamma);
        steps.push(c);
    }
    (steps, c.map(|x| x.clamp(0.0, 1.0)))
}

fn value(param: AdjustmentParam) -> impl Strategy<Value = f64> {
    let (min, max) = (param.min, param.max);
    prop_oneof![Just(min), Just(max), Just(param.default), min..=max,]
}

fn instance() -> impl Strategy<Value = (&'static str, Vec<f64>)> {
    prop::sample::select(IDS.to_vec()).prop_flat_map(|id| {
        let def = def(id);
        let values: Vec<_> = def.params().iter().copied().map(value).collect();
        values.prop_map(move |values| (id, values))
    })
}

fn channel() -> impl Strategy<Value = f32> {
    prop_oneof![Just(0.0f32), Just(1.0f32), Just(1.0 / 255.0), 0.0f32..=1.0]
}

fn cases() -> u32 {
    std::env::var("CHROMAVEL_PROPTEST_CASES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(256)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(cases()))]

    // T-11: random chains of the six stay finite with the bound, and end in 0 – 1.
    #[test]
    fn t11_random_chains_stay_finite(
        chain in prop::collection::vec(instance(), 1..=MAX_CHAIN),
        c in [channel(), channel(), channel()],
    ) {
        let (steps, result) = run(&chain, c, true);
        for step in &steps {
            prop_assert!(step.iter().all(|x| x.is_finite()), "{chain:?} {c:?}: {steps:?}");
        }
        prop_assert!(result.iter().all(|x| (0.0..=1.0).contains(x)));
    }
}

// T-11: what the bound is for. Forty exposures at +5 overflow `f32`, and the hue's
// mixed-sign matrix then gives NaN; with the bound everything stays finite.
#[test]
fn t11_the_bound_keeps_overflow_out() {
    let mut chain: Vec<(&str, Vec<f64>)> = vec![(Exposure::ID, vec![5.0]); 40];
    chain.push((Hue::ID, vec![90.0]));
    let (steps, _) = run(&chain, [1.0, 0.5, 0.25], false);
    assert!(steps.iter().flatten().any(|x| !x.is_finite()));
    let (steps, result) = run(&chain, [1.0, 0.5, 0.25], true);
    assert!(steps.iter().flatten().all(|x| x.is_finite()));
    assert!(result.iter().all(|x| (0.0..=1.0).contains(x)));
}

// The template carries the bound after every instance.
#[test]
fn t11_the_assembled_chain_holds_the_bound() {
    let registry = builtin();
    let all: Vec<&dyn AdjustmentDef> = registry.iter().map(AsRef::as_ref).collect();
    let source = assemble(&all).expect("assembles");
    assert_eq!(
        source
            .matches("clamp(c, vec3<f32>(-1e15), vec3<f32>(1e15))")
            .count(),
        6
    );
}
