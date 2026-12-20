//! SPEC-IMG-001 in the engine: the adjustment commands (T-16), scrubbing
//! (T-9), the parameter sets (T-20), unknown adjustments and effective values
//! on load (T-8's engine part), and arbitrary commands (T-11's command part).
//! The definitions are this file's own, so the tests hold with and without
//! `test-hooks`.

use std::collections::BTreeMap;
use std::io::Cursor;
use std::sync::Arc;

use chromavel_core::{
    AdjustmentId, AdjustmentInstance, ImagePatch, KindPatch, NodeId, NodeKind, PropPatch, Value,
};
use chromavel_render::adjust::{
    AdjustmentDef, AdjustmentParam, AdjustmentUnit, ShaderFn, WorkingSpace,
};
use image::{ImageFormat, Rgba, RgbaImage};
use proptest::prelude::*;
use serde_json::json;

use super::{SequentialHost, Session};
use crate::host::LocalHost;
use crate::protocol::{
    AdjustmentRef, Command, EngineError, EngineEvent, NewNode, ParamKind, ParamUnit, ParamValue,
    Query, QueryResult, SelectMode, SelectionState, SessionConfig, ViewModelKind, ViewModelPatch,
    codes,
};

const FLIP: &str = "test.flip";
const GAIN: &str = "test.gain";

const FLIP_PARAMS: [AdjustmentParam; 1] = [AdjustmentParam {
    name: "amount",
    min: 0.0,
    max: 1.0,
    default: 0.0,
    step: 0.01,
    precision: 2,
    unit: AdjustmentUnit::None,
}];

const GAIN_PARAMS: [AdjustmentParam; 2] = [
    AdjustmentParam {
        name: "gain",
        min: -100.0,
        max: 100.0,
        default: 0.0,
        step: 1.0,
        precision: 0,
        unit: AdjustmentUnit::Percent,
    },
    AdjustmentParam {
        name: "bias",
        min: -0.5,
        max: 0.5,
        default: 0.0,
        step: 0.001,
        precision: 3,
        unit: AdjustmentUnit::None,
    },
];

/// `test.flip`, in gamma space.
struct Flip;

impl AdjustmentDef for Flip {
    fn id(&self) -> &str {
        FLIP
    }
    fn params(&self) -> &[AdjustmentParam] {
        &FLIP_PARAMS
    }
    fn working_space(&self) -> WorkingSpace {
        WorkingSpace::Gamma
    }
    fn shader(&self) -> ShaderFn {
        ShaderFn {
            name: "adj_test_flip",
            source: "fn adj_test_flip(c: vec3<f32>, p: vec4<f32>) -> vec3<f32> {\n    \
                     return mix(c, vec3<f32>(1.0) - c, p.x);\n}\n",
        }
    }
}

/// `test.gain`, in linear light, in the group `basic`.
struct Gain;

impl AdjustmentDef for Gain {
    fn id(&self) -> &str {
        GAIN
    }
    fn params(&self) -> &[AdjustmentParam] {
        &GAIN_PARAMS
    }
    fn group(&self) -> Option<&str> {
        Some("basic")
    }
    fn working_space(&self) -> WorkingSpace {
        WorkingSpace::Linear
    }
    fn shader(&self) -> ShaderFn {
        ShaderFn {
            name: "adj_test_gain",
            source: "fn adj_test_gain(c: vec3<f32>, p: vec4<f32>) -> vec3<f32> {\n    \
                     return c * (1.0 + p.x / 100.0) + vec3<f32>(p.y);\n}\n",
        }
    }
}

fn png() -> Vec<u8> {
    let image = RgbaImage::from_pixel(4, 4, Rgba([200, 30, 30, 255]));
    let mut out = Cursor::new(Vec::new());
    image.write_to(&mut out, ImageFormat::Png).unwrap();
    out.into_inner()
}

struct Fixture {
    session: Session,
    host: LocalHost,
    artboard: NodeId,
}

impl Fixture {
    fn new() -> Self {
        Self::with(SessionConfig::default())
    }

    fn with(config: SessionConfig) -> Self {
        let mut session = Session::new(config, Box::new(SequentialHost::new()));
        session.register_adjustment(Arc::new(Flip)).unwrap();
        session.register_adjustment(Arc::new(Gain)).unwrap();
        let artboard = session
            .dispatch(Command::NewDocument {
                name: "Adjust".to_owned(),
                page_name: "Page 1".to_owned(),
                artboard_name: "Artboard".to_owned(),
                artboard_size: [100.0, 100.0],
                background: None,
            })
            .unwrap()
            .created[0];
        session.drain_events();
        Self {
            session,
            host: LocalHost::default(),
            artboard,
        }
    }

    /// Imports an image and returns its node.
    fn image(&mut self) -> NodeId {
        assert!(
            self.session
                .submit(
                    3,
                    Command::ImportImage {
                        bytes: png(),
                        name: "a.png".to_owned(),
                        target: None,
                        at: None,
                        canvas: None,
                    },
                )
                .is_none()
        );
        self.host.run(&mut self.session);
        let (_, result) = self.session.take_completed().pop().unwrap();
        result.unwrap().created[0]
    }

    fn shape(&mut self) -> NodeId {
        self.session
            .dispatch(Command::InsertNode {
                node: NewNode {
                    name: "Shape".to_owned(),
                    transform: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
                    opacity: 1.0,
                    blend_mode: chromavel_core::BlendMode::Normal,
                    visible: true,
                    locked: false,
                    kind: NodeKind::Shape(chromavel_core::ShapeData::new(
                        chromavel_core::ShapeGeometry::Ellipse,
                        chromavel_core::Size::new(10.0, 10.0),
                    )),
                    extensions: chromavel_core::ExtensionMap::new(),
                },
                parent: chromavel_core::ParentRef::Node(self.artboard),
                index: None,
            })
            .unwrap()
            .created[0]
    }

    fn select(&mut self, ids: &[NodeId]) {
        self.session
            .dispatch(Command::Select {
                ids: ids.to_vec(),
                mode: SelectMode::Replace,
            })
            .unwrap();
    }

    fn stack(&self, id: NodeId) -> Vec<AdjustmentInstance> {
        match self.session.document().unwrap().node(id).unwrap().kind() {
            NodeKind::Image(image) => image.adjustments().to_vec(),
            _ => panic!("not an image"),
        }
    }

    /// Gives `id` the stack `stack` with `SetProps`.
    fn set_stack(&mut self, id: NodeId, stack: Vec<AdjustmentInstance>) {
        self.session
            .dispatch(Command::SetProps {
                ids: Some(vec![id]),
                patch: PropPatch {
                    kind: Some(KindPatch::Image(ImagePatch {
                        adjustments: Some(stack),
                        ..ImagePatch::default()
                    })),
                    ..PropPatch::default()
                },
            })
            .unwrap();
    }

    fn run(&mut self, command: Command) -> Result<(), EngineError> {
        self.session.dispatch(command).map(|_| ())
    }

    fn code(&mut self, command: Command) -> String {
        self.session.dispatch(command).unwrap_err().code
    }

    fn undo_label(&self) -> String {
        self.session
            .history()
            .state()
            .undo_label
            .map(|label| label.code)
            .unwrap_or_default()
    }

    fn selection(&self) -> SelectionState {
        match self
            .session
            .query(&Query::GetViewModel {
                model: ViewModelKind::Selection,
            })
            .unwrap()
        {
            QueryResult::ViewModel {
                patch: ViewModelPatch::Selection { state, .. },
            } => state,
            other => panic!("unexpected {other:?}"),
        }
    }
}

fn instance(id: &str, params: &[(&str, Value)]) -> AdjustmentInstance {
    let params = params
        .iter()
        .map(|(name, value)| ((*name).to_owned(), value.clone()))
        .collect();
    AdjustmentInstance::new(AdjustmentId::new(id).unwrap()).with_params(params)
}

fn numbers(values: &[(&str, f64)]) -> BTreeMap<String, ParamValue> {
    values
        .iter()
        .map(|(name, value)| ((*name).to_owned(), ParamValue::Number(*value)))
        .collect()
}

fn add(ids: Option<Vec<NodeId>>, adjustment: &str) -> Command {
    Command::AddAdjustment {
        ids,
        adjustment: adjustment.to_owned(),
        index: None,
        params: BTreeMap::new(),
        enabled: None,
    }
}

fn by_id(id: &str) -> AdjustmentRef {
    AdjustmentRef::Id { id: id.to_owned() }
}

fn by_index(index: u32) -> AdjustmentRef {
    AdjustmentRef::Index { index }
}

fn ids(stack: &[AdjustmentInstance]) -> Vec<&str> {
    stack.iter().map(|instance| instance.id.as_str()).collect()
}

#[test]
fn t16_add_inserts_at_the_end_or_a_clamped_index_with_values_and_undoes() {
    let mut f = Fixture::new();
    let image = f.image();
    f.select(&[image]);
    f.run(add(None, FLIP)).unwrap();
    assert_eq!(f.undo_label(), "command.add_adjustment");
    f.run(Command::AddAdjustment {
        ids: Some(vec![image]),
        adjustment: GAIN.to_owned(),
        index: Some(0),
        params: numbers(&[("gain", 25.4), ("bias", 0.12345)]),
        enabled: Some(false),
    })
    .unwrap();
    f.run(Command::AddAdjustment {
        ids: None,
        adjustment: FLIP.to_owned(),
        index: Some(99),
        params: numbers(&[("amount", 0.5)]),
        enabled: None,
    })
    .unwrap();
    let stack = f.stack(image);
    assert_eq!(ids(&stack), [GAIN, FLIP, FLIP]);
    assert!(!stack[0].enabled && stack[1].enabled);
    // Values are rounded to the parameter's precision.
    assert_eq!(stack[0].params["gain"], json!(25.0));
    assert_eq!(stack[0].params["bias"], json!(0.123));
    assert!(stack[1].params.is_empty());
    f.run(Command::Undo).unwrap();
    assert_eq!(ids(&f.stack(image)), [GAIN, FLIP]);
    f.run(Command::Redo).unwrap();
    assert_eq!(f.stack(image), stack);
}

#[test]
fn t16_remove_reorder_enable_and_reset_by_index_and_id() {
    let mut f = Fixture::new();
    let image = f.image();
    let unknown = instance("org.example.later", &[("x", json!({"deep": [1, 2]}))]);
    f.set_stack(
        image,
        vec![
            instance(FLIP, &[("amount", json!(0.5))]),
            instance(GAIN, &[("gain", json!(10))]),
            unknown.clone(),
            instance(FLIP, &[("amount", json!(1))]),
        ],
    );
    let target = Some(vec![image]);
    f.run(Command::ReorderAdjustment {
        ids: target.clone(),
        from: 0,
        to: 9,
    })
    .unwrap();
    assert_eq!(f.undo_label(), "command.reorder_adjustment");
    assert_eq!(
        ids(&f.stack(image)),
        [GAIN, "org.example.later", FLIP, FLIP]
    );
    f.run(Command::SetAdjustmentEnabled {
        ids: target.clone(),
        at: by_id(FLIP),
        enabled: false,
    })
    .unwrap();
    assert_eq!(f.undo_label(), "command.toggle_adjustment");
    let stack = f.stack(image);
    assert!(!stack[2].enabled && stack[3].enabled, "the first of the ID");
    assert_eq!(stack[2].params["amount"], json!(1));
    f.run(Command::RemoveAdjustment {
        ids: target.clone(),
        at: by_index(0),
    })
    .unwrap();
    assert_eq!(f.undo_label(), "command.remove_adjustment");
    assert_eq!(ids(&f.stack(image)), ["org.example.later", FLIP, FLIP]);
    // Reset of one ID, then of every known one: the unknown instance stays.
    f.run(Command::ResetAdjustments {
        ids: target.clone(),
        adjustment: None,
    })
    .unwrap();
    assert_eq!(f.undo_label(), "command.reset_adjustments");
    assert_eq!(f.stack(image), std::slice::from_ref(&unknown));
    f.run(Command::Undo).unwrap();
    assert_eq!(ids(&f.stack(image)), ["org.example.later", FLIP, FLIP]);
    f.run(Command::ResetAdjustments {
        ids: target.clone(),
        adjustment: Some(FLIP.to_owned()),
    })
    .unwrap();
    assert_eq!(f.stack(image), std::slice::from_ref(&unknown));
    // RemoveAdjustment removes an unknown instance.
    f.run(Command::RemoveAdjustment {
        ids: target,
        at: by_id("org.example.later"),
    })
    .unwrap();
    assert!(f.stack(image).is_empty());
}

#[test]
fn t16_commands_apply_to_several_images_and_skip_other_nodes() {
    let mut f = Fixture::new();
    let (a, b) = (f.image(), f.image());
    let shape = f.shape();
    f.select(&[a, b, shape]);
    f.run(add(None, GAIN)).unwrap();
    assert_eq!(ids(&f.stack(a)), [GAIN]);
    assert_eq!(ids(&f.stack(b)), [GAIN]);
    // By ID, images without the instance are skipped by Remove.
    f.run(add(Some(vec![a]), FLIP)).unwrap();
    f.run(Command::RemoveAdjustment {
        ids: None,
        at: by_id(FLIP),
    })
    .unwrap();
    assert_eq!(ids(&f.stack(a)), [GAIN]);
    // One undo step for the whole command.
    f.run(Command::Undo).unwrap();
    assert_eq!(ids(&f.stack(a)), [GAIN, FLIP]);
    assert_eq!(ids(&f.stack(b)), [GAIN]);
}

#[test]
fn t16_the_asset_is_never_modified() {
    // Criterion 1: the store's bytes and hash are those imported after any sequence of
    // adjustment commands.
    let mut f = Fixture::new();
    let image = f.image();
    let hash = match f.session.document().unwrap().node(image).unwrap().kind() {
        NodeKind::Image(data) => data.asset(),
        _ => panic!("not an image"),
    };
    let ids = Some(vec![image]);
    for command in [
        Command::AddAdjustment {
            ids: ids.clone(),
            adjustment: FLIP.to_owned(),
            index: None,
            params: numbers(&[("amount", 0.5)]),
            enabled: None,
        },
        Command::AddAdjustment {
            ids: ids.clone(),
            adjustment: GAIN.to_owned(),
            index: Some(0),
            params: BTreeMap::new(),
            enabled: Some(false),
        },
        Command::SetAdjustmentParams {
            ids: ids.clone(),
            at: by_id(GAIN),
            params: numbers(&[("gain", 40.0)]),
            interaction: None,
        },
        Command::ReorderAdjustment {
            ids: ids.clone(),
            from: 0,
            to: 1,
        },
        Command::RemoveAdjustment {
            ids: ids.clone(),
            at: by_id(FLIP),
        },
        Command::ResetAdjustments {
            ids: ids.clone(),
            adjustment: None,
        },
        Command::Undo,
    ] {
        f.run(command).unwrap();
    }
    let stored = f.host.store.get(hash).unwrap().unwrap();
    assert_eq!(stored, png());
    assert_eq!(chromavel_imaging::hash(&stored), hash);
}

#[test]
fn t16_set_params_keeps_the_others_and_appends_by_id() {
    let mut f = Fixture::new();
    let (a, b) = (f.image(), f.image());
    f.set_stack(
        a,
        vec![instance(GAIN, &[("gain", json!(10)), ("x", json!("kept"))])],
    );
    f.run(Command::SetAdjustmentParams {
        ids: Some(vec![a, b]),
        at: by_id(GAIN),
        params: numbers(&[("bias", 0.25)]),
        interaction: None,
    })
    .unwrap();
    assert_eq!(f.undo_label(), "command.set_adjustment");
    let stack = f.stack(a);
    assert_eq!(stack[0].params["gain"], json!(10));
    assert_eq!(stack[0].params["bias"], json!(0.25));
    assert_eq!(stack[0].params["x"], json!("kept"));
    assert_eq!(f.stack(b), [instance(GAIN, &[("bias", json!(0.25))])]);
    // By index every target must have the instance.
    f.run(Command::SetAdjustmentParams {
        ids: Some(vec![a, b]),
        at: by_index(0),
        params: numbers(&[("gain", -50.0)]),
        interaction: None,
    })
    .unwrap();
    assert_eq!(f.stack(b)[0].params["gain"], json!(-50.0));
    // The default on an image without the instance records nothing.
    let c = f.image();
    let before = f.session.document().unwrap().revision();
    f.run(Command::SetAdjustmentParams {
        ids: Some(vec![c]),
        at: by_id(FLIP),
        params: numbers(&[("amount", 0.0)]),
        interaction: None,
    })
    .unwrap();
    assert_eq!(f.session.document().unwrap().revision(), before);
}

#[test]
fn t16_errors_change_nothing() {
    let mut f = Fixture::new();
    let image = f.image();
    let shape = f.shape();
    f.set_stack(
        image,
        vec![
            instance(FLIP, &[]),
            instance("org.example.later", &[("amount", json!(1))]),
        ],
    );
    f.select(&[]);
    let revision = f.session.document().unwrap().revision();
    let on = Some(vec![image]);
    let cases: Vec<(Command, &str)> = vec![
        (add(on.clone(), "org.example.later"), codes::ADJUST_UNKNOWN),
        (add(on.clone(), "not an id"), codes::ADJUST_UNKNOWN),
        (add(Some(vec![shape]), FLIP), codes::ADJUST_NOT_APPLICABLE),
        (
            Command::AddAdjustment {
                ids: on.clone(),
                adjustment: FLIP.to_owned(),
                index: None,
                params: numbers(&[("amount", 2.0)]),
                enabled: None,
            },
            codes::ADJUST_INVALID_PARAMS,
        ),
        (
            Command::SetAdjustmentParams {
                ids: on.clone(),
                at: by_index(0),
                params: numbers(&[("other", 0.5)]),
                interaction: None,
            },
            codes::ADJUST_INVALID_PARAMS,
        ),
        (
            Command::SetAdjustmentParams {
                ids: on.clone(),
                at: by_index(0),
                params: [("amount".to_owned(), ParamValue::Bool(true))].into(),
                interaction: None,
            },
            codes::ADJUST_INVALID_PARAMS,
        ),
        (
            Command::SetAdjustmentParams {
                ids: on.clone(),
                at: by_index(0),
                params: numbers(&[("amount", f64::NAN)]),
                interaction: None,
            },
            codes::ADJUST_INVALID_PARAMS,
        ),
        (
            Command::SetAdjustmentParams {
                ids: on.clone(),
                at: by_index(1),
                params: numbers(&[("amount", 0.5)]),
                interaction: None,
            },
            codes::ADJUST_UNKNOWN,
        ),
        (
            Command::SetAdjustmentParams {
                ids: on.clone(),
                at: by_index(5),
                params: numbers(&[("amount", 0.5)]),
                interaction: None,
            },
            codes::ADJUST_NOT_FOUND,
        ),
        (
            Command::RemoveAdjustment {
                ids: on.clone(),
                at: by_id(GAIN),
            },
            codes::ADJUST_NOT_FOUND,
        ),
        (
            Command::SetAdjustmentEnabled {
                ids: on.clone(),
                at: by_index(2),
                enabled: false,
            },
            codes::ADJUST_NOT_FOUND,
        ),
        (
            Command::ReorderAdjustment {
                ids: on.clone(),
                from: 2,
                to: 0,
            },
            codes::ADJUST_NOT_FOUND,
        ),
        (
            Command::ResetAdjustments {
                ids: Some(vec![shape]),
                adjustment: None,
            },
            codes::ADJUST_NOT_APPLICABLE,
        ),
        (
            Command::RemoveAdjustment {
                ids: None,
                at: by_index(0),
            },
            codes::NOTHING_SELECTED,
        ),
    ];
    for (command, code) in cases {
        assert_eq!(f.code(command.clone()), code, "{command:?}");
    }
    assert_eq!(f.session.document().unwrap().revision(), revision);
    // The params of `adjust.invalid_params` name the parameter.
    let error = f
        .session
        .dispatch(Command::SetAdjustmentParams {
            ids: on.clone(),
            at: by_index(0),
            params: numbers(&[("other", 0.5)]),
            interaction: None,
        })
        .unwrap_err();
    assert_eq!(
        error.params.as_ref().and_then(|params| params.get("param")),
        Some(&crate::protocol::ErrorParam::Text("other".to_owned()))
    );

    // A 65th instance is `adjust.stack_full`, a warning.
    f.set_stack(image, vec![instance(FLIP, &[]); 64]);
    let error = f.session.dispatch(add(on.clone(), GAIN)).unwrap_err();
    assert_eq!(error.code, codes::ADJUST_STACK_FULL);
    assert_eq!(error.severity, crate::protocol::Severity::Warning);
    assert_eq!(f.stack(image).len(), 64);
}

#[test]
fn t16_commands_that_change_nothing_record_no_step() {
    let mut f = Fixture::new();
    let image = f.image();
    f.set_stack(image, vec![instance(FLIP, &[]), instance(GAIN, &[])]);
    f.run(Command::Undo).unwrap();
    f.set_stack(image, vec![instance(FLIP, &[]), instance(GAIN, &[])]);
    let revision = f.session.document().unwrap().revision();
    let on = Some(vec![image]);
    for command in [
        Command::ReorderAdjustment {
            ids: on.clone(),
            from: 1,
            to: 7,
        },
        Command::SetAdjustmentEnabled {
            ids: on.clone(),
            at: by_index(0),
            enabled: true,
        },
        Command::ResetAdjustments {
            ids: on.clone(),
            adjustment: Some("org.example.absent".to_owned()),
        },
    ] {
        f.run(command).unwrap();
    }
    assert_eq!(f.session.document().unwrap().revision(), revision);
    assert_eq!(f.undo_label(), "command.set_props");
}

#[test]
fn t16_a_read_only_session_refuses_the_commands() {
    let mut f = Fixture::with(SessionConfig {
        read_only: true,
        ..SessionConfig::default()
    });
    for command in [
        add(None, FLIP),
        Command::RemoveAdjustment {
            ids: None,
            at: by_index(0),
        },
        Command::ReorderAdjustment {
            ids: None,
            from: 0,
            to: 1,
        },
        Command::SetAdjustmentParams {
            ids: None,
            at: by_index(0),
            params: BTreeMap::new(),
            interaction: Some(1),
        },
        Command::SetAdjustmentEnabled {
            ids: None,
            at: by_index(0),
            enabled: true,
        },
        Command::ResetAdjustments {
            ids: None,
            adjustment: None,
        },
    ] {
        assert_eq!(f.code(command), codes::READ_ONLY);
    }
}

#[test]
fn t16_list_adjustments_and_the_schemas_name_ranges_defaults_and_groups() {
    let mut bare = Session::new(SessionConfig::default(), Box::new(SequentialHost::new()));
    let QueryResult::Adjustments { adjustments } = bare.query(&Query::ListAdjustments).unwrap()
    else {
        panic!("not adjustments");
    };
    // Every build registers the six basic adjustments in canonical order (SPEC-IMG-001
    // T-22); a test-hooks build the test adjustment after them.
    let mut expected = vec![
        "chromavel.adjust.exposure",
        "chromavel.adjust.temperature",
        "chromavel.adjust.contrast",
        "chromavel.adjust.brightness",
        "chromavel.adjust.saturation",
        "chromavel.adjust.hue",
    ];
    if cfg!(feature = "test-hooks") {
        expected.push("chromavel.test.invert");
    }
    let listed: Vec<&str> = adjustments.iter().map(|info| info.id.as_str()).collect();
    assert_eq!(listed, expected);
    for info in &adjustments[..6] {
        assert_eq!(info.schema.group.as_deref(), Some("basic"), "{}", info.id);
        for spec in &info.schema.params {
            assert_eq!(spec.default, Some(ParamValue::Number(0.0)), "{}", spec.id);
        }
    }
    let exposure = &adjustments[0].schema.params[0];
    assert_eq!(exposure.id, "chromavel.adjust.exposure.stops");
    assert!(matches!(
        exposure.kind,
        ParamKind::Number {
            unit: ParamUnit::Stops,
            ..
        }
    ));
    let temperature: Vec<&str> = adjustments[1]
        .schema
        .params
        .iter()
        .map(|spec| spec.id.as_str())
        .collect();
    assert_eq!(
        temperature,
        [
            "chromavel.adjust.temperature.temperature",
            "chromavel.adjust.temperature.tint"
        ]
    );
    bare.register_adjustment(Arc::new(Gain)).unwrap();
    // A second registration of the ID is refused.
    let error = bare.register_adjustment(Arc::new(Gain)).unwrap_err();
    assert_eq!(error.code, codes::ADJUST_DUPLICATE);

    let QueryResult::Adjustments { adjustments } = bare.query(&Query::ListAdjustments).unwrap()
    else {
        panic!("not adjustments");
    };
    let gain = adjustments.last().unwrap();
    assert_eq!(gain.id, GAIN);
    assert_eq!(gain.working_space, "linear");
    assert_eq!(gain.schema.group.as_deref(), Some("basic"));
    let spec = &gain.schema.params[0];
    assert_eq!(spec.id, "test.gain.gain");
    assert_eq!(spec.default, Some(ParamValue::Number(0.0)));
    assert!(spec.wide, "a slider takes the row");
    assert_eq!(
        spec.kind,
        ParamKind::Number {
            min: -100.0,
            max: 100.0,
            step: 1.0,
            precision: 0,
            unit: ParamUnit::Percent,
            slider: true,
        }
    );
    let QueryResult::ParamSchemas { schemas } = bare.query(&Query::GetParamSchemas).unwrap() else {
        panic!("not schemas");
    };
    assert_eq!(
        schemas.last(),
        Some(&gain.schema),
        "after the built-in sets"
    );
    assert!(
        schemas
            .iter()
            .any(|schema| schema.id == "chromavel.props.layout")
    );
}

#[test]
fn t9_a_scrub_is_one_step_and_cancel_restores() {
    let mut f = Fixture::new();
    let image = f.image();
    f.select(&[image]);
    assert_eq!(f.undo_label(), "command.import_image");
    f.run(Command::BeginInteraction { interaction: 4 }).unwrap();
    for step in 1..=20 {
        f.run(Command::SetAdjustmentParams {
            ids: None,
            at: by_id(GAIN),
            params: numbers(&[("gain", f64::from(step))]),
            interaction: Some(4),
        })
        .unwrap();
        assert_eq!(f.stack(image)[0].params["gain"], json!(f64::from(step)));
    }
    assert_eq!(
        f.undo_label(),
        "command.import_image",
        "no step while scrubbing"
    );
    f.run(Command::CommitInteraction { interaction: 4 })
        .unwrap();
    assert_eq!(f.undo_label(), "command.set_adjustment");
    f.run(Command::Undo).unwrap();
    assert!(f.stack(image).is_empty());
    assert_eq!(f.undo_label(), "command.import_image");
    f.run(Command::Redo).unwrap();
    assert_eq!(f.stack(image), [instance(GAIN, &[("gain", json!(20.0))])]);

    // Cancel restores the stack without a step.
    let before = f.stack(image);
    f.run(Command::BeginInteraction { interaction: 5 }).unwrap();
    f.run(Command::SetAdjustmentParams {
        ids: None,
        at: by_index(0),
        params: numbers(&[("gain", -80.0)]),
        interaction: Some(5),
    })
    .unwrap();
    f.run(Command::CancelInteraction { interaction: 5 })
        .unwrap();
    assert_eq!(f.stack(image), before);
    assert_eq!(f.undo_label(), "command.set_adjustment");

    // The same through `SetParam`.
    f.run(Command::BeginInteraction { interaction: 6 }).unwrap();
    for value in [0.1, 0.2, 0.3] {
        f.run(Command::SetParam {
            ids: None,
            param: "test.flip.amount".to_owned(),
            value: ParamValue::Number(value),
            interaction: Some(6),
        })
        .unwrap();
    }
    f.run(Command::CommitInteraction { interaction: 6 })
        .unwrap();
    assert_eq!(f.undo_label(), "command.set_adjustment");
    assert_eq!(ids(&f.stack(image)), [GAIN, FLIP]);
    assert_eq!(f.stack(image)[1].params["amount"], json!(0.3));
    f.run(Command::Undo).unwrap();
    assert_eq!(ids(&f.stack(image)), [GAIN]);
}

#[test]
fn t22_an_image_selection_lists_the_six_basic_sets() {
    // SPEC-IMG-001 T-22: the six basic sets follow the built-in ones, in canonical
    // order, before any definition registered later; each reads its default.
    let mut f = Fixture::new();
    let image = f.image();
    f.select(&[image]);
    let state = f.selection();
    let basic: Vec<&str> = state
        .schemas
        .iter()
        .map(String::as_str)
        .filter(|id| id.starts_with("chromavel.adjust."))
        .collect();
    assert_eq!(
        basic,
        [
            "chromavel.adjust.exposure",
            "chromavel.adjust.temperature",
            "chromavel.adjust.contrast",
            "chromavel.adjust.brightness",
            "chromavel.adjust.saturation",
            "chromavel.adjust.hue",
        ]
    );
    let at = |id: &str| state.schemas.iter().position(|schema| schema == id);
    assert!(at("chromavel.props.layout") < at("chromavel.adjust.exposure"));
    assert!(at("chromavel.adjust.hue") < at(FLIP));
    for param in [
        "chromavel.adjust.exposure.stops",
        "chromavel.adjust.temperature.tint",
        "chromavel.adjust.hue.degrees",
    ] {
        assert_eq!(
            state.common.get(param),
            Some(&ParamValue::Number(0.0)),
            "{param}"
        );
    }
}

#[test]
fn t20_the_sets_read_write_and_mix_through_set_param() {
    let mut f = Fixture::new();
    let (a, b) = (f.image(), f.image());
    let shape = f.shape();
    f.select(&[a, b]);
    let state = f.selection();
    let at = |id: &str| state.schemas.iter().position(|schema| schema == id);
    let (flip, gain) = (at(FLIP).unwrap(), at(GAIN).unwrap());
    assert!(flip < gain, "in registration order");
    assert!(
        at("chromavel.props.layout").unwrap() < flip,
        "after the built-in sets"
    );
    // A node without an instance reads the default.
    assert_eq!(
        state.common.get("test.gain.gain"),
        Some(&ParamValue::Number(0.0))
    );
    // A selection with a shape shows no adjustment set.
    f.select(&[a, shape]);
    assert!(!f.selection().schemas.iter().any(|id| id == FLIP));

    // `SetParam` appends an instance; the default on a bare node records nothing.
    let set = |f: &mut Fixture, ids: Vec<NodeId>, param: &str, value: f64| {
        f.session.dispatch(Command::SetParam {
            ids: Some(ids),
            param: param.to_owned(),
            value: ParamValue::Number(value),
            interaction: None,
        })
    };
    let revision = f.session.document().unwrap().revision();
    set(&mut f, vec![a], "test.flip.amount", 0.0).unwrap();
    assert_eq!(f.session.document().unwrap().revision(), revision);
    set(&mut f, vec![a], "test.flip.amount", 0.456).unwrap();
    assert_eq!(f.undo_label(), "command.set_adjustment");
    assert_eq!(f.stack(a), [instance(FLIP, &[("amount", json!(0.46))])]);
    // It updates the first of two instances and leaves the other.
    f.set_stack(
        b,
        vec![
            instance(FLIP, &[("amount", json!(0.1))]).with_enabled(false),
            instance(FLIP, &[("amount", json!(0.9))]),
        ],
    );
    set(&mut f, vec![b], "test.flip.amount", 0.3).unwrap();
    let stack = f.stack(b);
    assert_eq!(stack[0].params["amount"], json!(0.3));
    assert!(stack[0].enabled, "enabled by the write (FR-23)");
    assert_eq!(stack[1].params["amount"], json!(0.9));

    // Different values are mixed; a typed value reaches both.
    f.select(&[a, b]);
    assert!(f.selection().mixed.contains(&"test.flip.amount".to_owned()));
    f.session.drain_events();
    f.session
        .dispatch(Command::SetParam {
            ids: None,
            param: "test.flip.amount".to_owned(),
            value: ParamValue::Number(0.7),
            interaction: None,
        })
        .unwrap();
    assert_eq!(
        f.selection().common.get("test.flip.amount"),
        Some(&ParamValue::Number(0.7))
    );
    // Out of range is `param.invalid`.
    let error = set(&mut f, vec![a], "test.flip.amount", 1.5).unwrap_err();
    assert_eq!(error.code, codes::PARAM_INVALID);
    // The `Selection` view model is sent again when undo changes a stack.
    f.session.drain_events();
    f.run(Command::Undo).unwrap();
    let events = f.session.drain_events();
    assert!(events.iter().any(|event| matches!(
        event,
        EngineEvent::ViewModel {
            patch: ViewModelPatch::Selection { .. },
            ..
        }
    )));
    assert!(f.selection().mixed.contains(&"test.flip.amount".to_owned()));
}

/// The document of `f` saved and loaded into a new session.
fn reload(f: &Fixture) -> (Session, crate::protocol::LoadReport) {
    let QueryResult::Document { bytes, .. } = f.session.query(&Query::SerializeDocument).unwrap()
    else {
        panic!("no document");
    };
    let mut session = Session::new(SessionConfig::default(), Box::new(SequentialHost::new()));
    session.register_adjustment(Arc::new(Flip)).unwrap();
    session.register_adjustment(Arc::new(Gain)).unwrap();
    let report = session
        .dispatch(Command::LoadDocument {
            bytes,
            format_version: None,
        })
        .unwrap()
        .report
        .unwrap();
    (session, report)
}

fn document_info(session: &Session) -> crate::protocol::DocumentInfo {
    match session
        .query(&Query::GetViewModel {
            model: ViewModelKind::DocumentInfo,
        })
        .unwrap()
    {
        QueryResult::ViewModel {
            patch: ViewModelPatch::DocumentInfo { state, .. },
        } => state.unwrap(),
        other => panic!("unexpected {other:?}"),
    }
}

#[test]
fn t8_unknown_adjustments_are_reported_kept_and_written_back() {
    let mut f = Fixture::new();
    let image = f.image();
    let unknown = instance(
        "org.example.later",
        &[
            ("curve", json!([[0, 0], [0.5, 0.7]])),
            ("mode", json!("soft")),
        ],
    );
    f.set_stack(
        image,
        vec![
            instance(FLIP, &[("amount", json!(0.5))]),
            unknown.clone(),
            instance(GAIN, &[("gain", json!(5))]),
        ],
    );
    assert_eq!(
        document_info(&f.session).unknown_adjustments,
        ["org.example.later"]
    );
    let (mut session, report) = reload(&f);
    assert_eq!(report.unknown_adjustments, ["org.example.later"]);
    assert!(!report.is_clean());
    assert_eq!(
        document_info(&session).unknown_adjustments,
        ["org.example.later"]
    );
    let notice = session
        .drain_events()
        .into_iter()
        .find_map(|event| match event {
            EngineEvent::Notice { notice } if notice.code == codes::FORMAT_LOAD_REPORT => {
                Some(notice)
            }
            _ => None,
        });
    assert_eq!(
        notice
            .unwrap()
            .params
            .as_ref()
            .and_then(|params| params.get("unknownAdjustments")),
        Some(&crate::protocol::ErrorParam::Number(1.0))
    );
    // Parameters of an unknown instance cannot be set; reset keeps it.
    let on = Some(vec![image]);
    let error = session
        .dispatch(Command::SetAdjustmentParams {
            ids: on.clone(),
            at: by_index(1),
            params: numbers(&[("amount", 0.5)]),
            interaction: None,
        })
        .unwrap_err();
    assert_eq!(error.code, codes::ADJUST_UNKNOWN);
    session
        .dispatch(Command::ResetAdjustments {
            ids: on.clone(),
            adjustment: None,
        })
        .unwrap();
    let NodeKind::Image(data) = session.document().unwrap().node(image).unwrap().kind() else {
        panic!("not an image");
    };
    assert_eq!(data.adjustments(), std::slice::from_ref(&unknown));
    // Saved again, it is written back unchanged.
    let QueryResult::Document { bytes, .. } = session.query(&Query::SerializeDocument).unwrap()
    else {
        panic!("no document");
    };
    let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    let written = json.to_string();
    assert!(
        written.contains(
            r#"{"id":"org.example.later","params":{"curve":[[0,0],[0.5,0.7]],"mode":"soft"}}"#
        ),
        "{written}"
    );
    session
        .dispatch(Command::RemoveAdjustment {
            ids: on,
            at: by_id("org.example.later"),
        })
        .unwrap();
    assert!(document_info(&session).unknown_adjustments.is_empty());
}

#[test]
fn t8_loading_stores_effective_values_and_counts_them_as_clamped() {
    let mut f = Fixture::new();
    let image = f.image();
    f.set_stack(
        image,
        vec![instance(
            GAIN,
            &[
                ("gain", json!(250)),
                ("bias", json!("strong")),
                ("extra", json!(1)),
            ],
        )],
    );
    let (session, report) = reload(&f);
    assert_eq!(report.clamped, 2);
    let NodeKind::Image(data) = session.document().unwrap().node(image).unwrap().kind() else {
        panic!("not an image");
    };
    let params = &data.adjustments()[0].params;
    assert_eq!(params["gain"], json!(100.0));
    assert_eq!(params["bias"], json!(0.0));
    assert_eq!(params["extra"], json!(1), "undeclared members are kept");
    assert!(!session.history().state().can_undo, "not a step");
}

/// An arbitrary adjustment command; its targets are placeholders 0 – 2 for
/// the fixture's nodes.
fn command() -> impl Strategy<Value = Command> {
    let id = prop_oneof![
        Just(FLIP.to_owned()),
        Just(GAIN.to_owned()),
        Just("org.example.later".to_owned()),
        "[a-z.]{0,12}",
    ];
    let targets = prop::option::of(prop::collection::vec(
        (0u128..3).prop_map(NodeId::from_raw),
        0..4,
    ));
    let value = prop_oneof![
        any::<f64>().prop_map(ParamValue::Number),
        (-200.0..200.0f64).prop_map(ParamValue::Number),
        any::<bool>().prop_map(ParamValue::Bool),
        "[a-z]{0,4}".prop_map(ParamValue::Text),
    ];
    let name = prop_oneof![
        Just("amount".to_owned()),
        Just("gain".to_owned()),
        Just("bias".to_owned()),
        "[a-z]{0,6}",
    ];
    let params = prop::collection::btree_map(name, value, 0..3);
    let at = prop_oneof![
        (0u32..6).prop_map(|index| AdjustmentRef::Index { index }),
        id.clone().prop_map(|id| AdjustmentRef::Id { id }),
    ];
    prop_oneof![
        (
            targets.clone(),
            id.clone(),
            prop::option::of(0u32..80),
            params.clone(),
            prop::option::of(any::<bool>())
        )
            .prop_map(|(ids, adjustment, index, params, enabled)| {
                Command::AddAdjustment {
                    ids,
                    adjustment,
                    index,
                    params,
                    enabled,
                }
            }),
        (targets.clone(), at.clone()).prop_map(|(ids, at)| Command::RemoveAdjustment { ids, at }),
        (targets.clone(), 0u32..8, any::<u32>())
            .prop_map(|(ids, from, to)| Command::ReorderAdjustment { ids, from, to }),
        (targets.clone(), at.clone(), params).prop_map(|(ids, at, params)| {
            Command::SetAdjustmentParams {
                ids,
                at,
                params,
                interaction: None,
            }
        }),
        (targets.clone(), at, any::<bool>())
            .prop_map(|(ids, at, enabled)| Command::SetAdjustmentEnabled { ids, at, enabled }),
        (targets, prop::option::of(id))
            .prop_map(|(ids, adjustment)| Command::ResetAdjustments { ids, adjustment }),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn t11_arbitrary_adjustment_commands_give_only_their_codes(
        steps in prop::collection::vec(command(), 1..24),
    ) {
        let mut f = Fixture::new();
        let nodes = [f.image(), f.image(), f.shape()];
        f.select(&nodes[..2]);
        let allowed = [
            codes::ADJUST_UNKNOWN,
            codes::ADJUST_INVALID_PARAMS,
            codes::ADJUST_NOT_APPLICABLE,
            codes::ADJUST_NOT_FOUND,
            codes::ADJUST_STACK_FULL,
            codes::NOTHING_SELECTED,
        ];
        for command in steps {
            // The placeholder targets stand for the fixture's nodes.
            let command = retarget(command, &nodes);
            if let Err(error) = f.session.dispatch(command) {
                prop_assert!(allowed.contains(&error.code.as_str()), "{}", error.code);
            }
            for &id in &nodes[..2] {
                prop_assert!(f.stack(id).len() <= 64);
            }
        }
    }
}

/// `command` with its targets mapped onto `nodes` by position.
fn retarget(command: Command, nodes: &[NodeId; 3]) -> Command {
    let map = |ids: Option<Vec<NodeId>>| {
        ids.map(|ids| {
            ids.iter()
                .map(|id| nodes[usize::try_from(id.raw() % 3).unwrap_or(0)])
                .collect()
        })
    };
    match command {
        Command::AddAdjustment {
            ids,
            adjustment,
            index,
            params,
            enabled,
        } => Command::AddAdjustment {
            ids: map(ids),
            adjustment,
            index,
            params,
            enabled,
        },
        Command::RemoveAdjustment { ids, at } => Command::RemoveAdjustment { ids: map(ids), at },
        Command::ReorderAdjustment { ids, from, to } => Command::ReorderAdjustment {
            ids: map(ids),
            from,
            to,
        },
        Command::SetAdjustmentParams {
            ids,
            at,
            params,
            interaction,
        } => Command::SetAdjustmentParams {
            ids: map(ids),
            at,
            params,
            interaction,
        },
        Command::SetAdjustmentEnabled { ids, at, enabled } => Command::SetAdjustmentEnabled {
            ids: map(ids),
            at,
            enabled,
        },
        Command::ResetAdjustments { ids, adjustment } => Command::ResetAdjustments {
            ids: map(ids),
            adjustment,
        },
        other => other,
    }
}

// M4.2 ---------------------------------------------------------------------

use chromavel_render::adjust::basic::{
    Brightness, Contrast, Exposure, Hue, Saturation, Temperature,
};

/// The basic parameters with a non-default value each, in canonical order.
const BASIC: [(&str, &str, f64); 6] = [
    (Exposure::ID, "stops", 1.0),
    (Temperature::ID, "temperature", 30.0),
    (Contrast::ID, "amount", 50.0),
    (Brightness::ID, "amount", -20.0),
    (Saturation::ID, "amount", 40.0),
    (Hue::ID, "degrees", 90.0),
];

fn set_param(id: NodeId, param: &str, value: f64) -> Command {
    Command::SetParam {
        ids: Some(vec![id]),
        param: param.to_owned(),
        value: ParamValue::Number(value),
        interaction: None,
    }
}

fn canonical() -> Vec<&'static str> {
    BASIC.iter().map(|(id, _, _)| *id).collect()
}

#[test]
fn t7_new_basic_instances_take_the_canonical_order() {
    // SPEC-IMG-001 T-7 (engine): whatever the order of the changes.
    let mut f = Fixture::new();
    let (a, b, c, d, e) = (f.image(), f.image(), f.image(), f.image(), f.image());
    for &(id, param, value) in BASIC.iter().rev() {
        f.run(set_param(a, &format!("{id}.{param}"), value))
            .unwrap();
    }
    for &(id, param, value) in &BASIC {
        f.run(set_param(b, &format!("{id}.{param}"), value))
            .unwrap();
    }
    assert_eq!(ids(&f.stack(a)), canonical());
    assert_eq!(f.stack(a), f.stack(b));
    // Through `SetAdjustmentParams` by ID.
    for &(id, param, value) in BASIC.iter().rev() {
        f.run(Command::SetAdjustmentParams {
            ids: Some(vec![c]),
            at: by_id(id),
            params: numbers(&[(param, value)]),
            interaction: None,
        })
        .unwrap();
    }
    assert_eq!(f.stack(c), f.stack(a));
    // Through `AddAdjustment` without `index`.
    for &(id, param, value) in BASIC.iter().rev() {
        f.run(Command::AddAdjustment {
            ids: Some(vec![d]),
            adjustment: id.to_owned(),
            index: None,
            params: numbers(&[(param, value)]),
            enabled: None,
        })
        .unwrap();
    }
    assert_eq!(f.stack(d), f.stack(a));
    // `AddAdjustment` with `index` keeps its index.
    f.run(Command::AddAdjustment {
        ids: Some(vec![e]),
        adjustment: Contrast::ID.to_owned(),
        index: None,
        params: BTreeMap::new(),
        enabled: None,
    })
    .unwrap();
    f.run(Command::AddAdjustment {
        ids: Some(vec![e]),
        adjustment: Exposure::ID.to_owned(),
        index: Some(1),
        params: BTreeMap::new(),
        enabled: None,
    })
    .unwrap();
    assert_eq!(ids(&f.stack(e)), [Contrast::ID, Exposure::ID]);
}

#[test]
fn t7_unknown_and_ungrouped_instances_are_not_moved() {
    let mut f = Fixture::new();
    let image = f.image();
    let unknown = instance("vendor.filter.glow", &[]);
    f.set_stack(
        image,
        vec![instance(Contrast::ID, &[("amount", json!(50))]), unknown],
    );
    // No later-ranked basic instance: the end, after the unknown one.
    f.run(set_param(image, "chromavel.adjust.saturation.amount", 10.0))
        .unwrap();
    // A higher-ranked one: before it.
    f.run(set_param(image, "chromavel.adjust.exposure.stops", 1.0))
        .unwrap();
    assert_eq!(
        ids(&f.stack(image)),
        [
            Exposure::ID,
            Contrast::ID,
            "vendor.filter.glow",
            Saturation::ID
        ]
    );
    // A definition without a group is appended; it does not count either.
    f.set_stack(
        image,
        vec![instance(Contrast::ID, &[("amount", json!(50))])],
    );
    f.run(set_param(image, "test.flip.amount", 0.5)).unwrap();
    f.run(set_param(image, "chromavel.adjust.hue.degrees", 10.0))
        .unwrap();
    assert_eq!(ids(&f.stack(image)), [Contrast::ID, FLIP, Hue::ID]);
    // `test.gain` is in the group and registered after the six.
    f.set_stack(image, vec![instance(GAIN, &[("gain", json!(5))])]);
    f.run(set_param(image, "chromavel.adjust.hue.degrees", 10.0))
        .unwrap();
    assert_eq!(ids(&f.stack(image)), [Hue::ID, GAIN]);
}

#[test]
fn t7_a_scrub_creates_its_instance_at_one_position() {
    let mut f = Fixture::new();
    let image = f.image();
    f.set_stack(
        image,
        vec![
            instance(Contrast::ID, &[("amount", json!(50))]),
            instance(Hue::ID, &[("degrees", json!(30))]),
        ],
    );
    f.select(&[image]);
    f.run(Command::BeginInteraction { interaction: 7 }).unwrap();
    for value in [5.0, 10.0, 15.0] {
        f.run(Command::SetParam {
            ids: None,
            param: "chromavel.adjust.brightness.amount".to_owned(),
            value: ParamValue::Number(value),
            interaction: Some(7),
        })
        .unwrap();
        assert_eq!(
            ids(&f.stack(image)),
            [Contrast::ID, Brightness::ID, Hue::ID]
        );
    }
    f.run(Command::CommitInteraction { interaction: 7 })
        .unwrap();
    assert_eq!(
        ids(&f.stack(image)),
        [Contrast::ID, Brightness::ID, Hue::ID]
    );
    assert_eq!(f.stack(image)[1].params["amount"], json!(15.0));
}

#[test]
fn t22_a_write_in_the_panel_enables_a_disabled_first_instance() {
    let mut f = Fixture::new();
    let (image, other) = (f.image(), f.image());
    let off = instance(Exposure::ID, &[("stops", json!(1.0))]).with_enabled(false);
    f.set_stack(image, vec![off.clone()]);
    f.set_stack(
        other,
        vec![instance(Contrast::ID, &[("amount", json!(20))])],
    );
    // The note, for that adjustment's parameters only.
    f.select(&[image, other]);
    let notes = f.selection().notes;
    assert_eq!(
        notes.keys().collect::<Vec<_>>(),
        ["chromavel.adjust.exposure.stops"]
    );
    assert_eq!(notes["chromavel.adjust.exposure.stops"].code, "adjust.off");
    // `SetAdjustmentParams` leaves it disabled.
    f.run(Command::SetAdjustmentParams {
        ids: Some(vec![image]),
        at: by_id(Exposure::ID),
        params: numbers(&[("stops", 2.0)]),
        interaction: None,
    })
    .unwrap();
    assert!(!f.stack(image)[0].enabled);
    // `SetParam` sets the value and enables it in one step.
    f.run(set_param(image, "chromavel.adjust.exposure.stops", 1.5))
        .unwrap();
    let stack = f.stack(image);
    assert!(stack[0].enabled);
    assert_eq!(stack[0].params["stops"], json!(1.5));
    assert!(f.selection().notes.is_empty());
    f.run(Command::Undo).unwrap();
    assert!(!f.stack(image)[0].enabled);
    assert_eq!(f.stack(image)[0].params["stops"], json!(2.0));
}

/// The `document.json` bytes of the session's document.
fn serialized(session: &Session) -> Vec<u8> {
    let QueryResult::Document { bytes, .. } = session.query(&Query::SerializeDocument).unwrap()
    else {
        panic!("no document");
    };
    bytes
}

fn dirty_events(session: &mut Session) -> usize {
    session
        .drain_events()
        .iter()
        .filter(|event| matches!(event, EngineEvent::DocumentDirty { .. }))
        .count()
}

fn compare(ids: Option<Vec<NodeId>>, show_original: bool) -> Command {
    Command::SetComparePreview { ids, show_original }
}

#[test]
fn t23_the_compare_preview_is_editor_state() {
    let mut f = Fixture::new();
    let (a, b, shape) = (f.image(), f.image(), f.shape());
    f.set_stack(a, vec![instance(Exposure::ID, &[("stops", json!(1.0))])]);
    f.set_stack(b, vec![instance(Hue::ID, &[("degrees", json!(90))])]);
    f.select(&[a, b, shape]);
    let (label, bytes) = (f.undo_label(), serialized(&f.session));
    let revision = f.session.document().unwrap().revision();
    f.session.drain_events();
    f.run(compare(None, true)).unwrap();
    assert_eq!(
        f.session
            .compare_preview()
            .iter()
            .copied()
            .collect::<Vec<_>>(),
        {
            let mut images = vec![a, b];
            images.sort();
            images
        }
    );
    assert_eq!(f.undo_label(), label, "no history step");
    assert_eq!(dirty_events(&mut f.session), 0);
    assert_eq!(serialized(&f.session), bytes);
    assert_eq!(f.session.document().unwrap().revision(), revision);
    // The rows keep their badge.
    assert!(layer_row(&f.session, a).adjusted);
    // Replacing, then releasing; `ids` is ignored with `false`.
    f.run(compare(Some(vec![b, shape]), true)).unwrap();
    assert_eq!(f.session.compare_preview().len(), 1);
    assert!(f.session.compare_preview().contains(&b));
    f.run(compare(Some(vec![NodeId::from_raw(0xdead)]), false))
        .unwrap();
    assert!(f.session.compare_preview().is_empty());
    // Allowed during an open interaction, which stays open.
    f.run(Command::BeginInteraction { interaction: 9 }).unwrap();
    f.run(Command::SetParam {
        ids: Some(vec![a]),
        param: "chromavel.adjust.exposure.stops".to_owned(),
        value: ParamValue::Number(2.0),
        interaction: Some(9),
    })
    .unwrap();
    f.run(compare(None, true)).unwrap();
    f.run(Command::CommitInteraction { interaction: 9 })
        .unwrap();
    assert_eq!(f.stack(a)[0].params["stops"], json!(2.0));
}

#[test]
fn t23_deleted_nodes_leave_the_preview_and_loading_empties_it() {
    let mut f = Fixture::new();
    let (a, b, c) = (f.image(), f.image(), f.image());
    f.run(compare(Some(vec![a, b, c]), true)).unwrap();
    // By a command.
    f.run(Command::DeleteNodes { ids: Some(vec![a]) }).unwrap();
    assert!(!f.session.compare_preview().contains(&a));
    // By the undo of its insertion: `c` was imported last.
    f.run(Command::Undo).unwrap();
    assert!(
        !f.session.compare_preview().contains(&a),
        "a node that comes back is not compared"
    );
    f.run(compare(Some(vec![a, b, c]), true)).unwrap();
    f.run(Command::Undo).unwrap();
    assert!(f.session.document().unwrap().node(c).is_none());
    assert!(!f.session.compare_preview().contains(&c));
    // By a remote transaction.
    let tx = chromavel_core::Transaction {
        id: chromavel_core::TransactionId::from_raw(0xfeed),
        origin: chromavel_core::Origin {
            actor: chromavel_core::ActorId::from_raw(0xa),
            session: chromavel_core::SessionId::from_raw(0xb),
            kind: chromavel_core::OriginKind::Remote,
        },
        base_revision: f.session.document().unwrap().revision(),
        ops: vec![chromavel_core::Op::RemoveNode { id: b }],
        label: chromavel_core::Label::new("remote"),
        undoable: true,
    };
    let outcome = f.session.apply_remote(&serde_json::to_string(&tx).unwrap());
    assert!(
        matches!(outcome, chromavel_core::ApplyOutcome::Applied),
        "{outcome:?}"
    );
    assert!(!f.session.compare_preview().contains(&b));
    assert!(f.session.compare_preview().contains(&a));
    // `LoadDocument` and `NewDocument` empty it.
    let bytes = serialized(&f.session);
    f.run(Command::LoadDocument {
        bytes,
        format_version: None,
    })
    .unwrap();
    assert!(f.session.compare_preview().is_empty());
    f.run(compare(Some(vec![a]), true)).unwrap();
    f.run(Command::NewDocument {
        name: "Next".to_owned(),
        page_name: "Page 1".to_owned(),
        artboard_name: "Artboard".to_owned(),
        artboard_size: [10.0, 10.0],
        background: None,
    })
    .unwrap();
    assert!(f.session.compare_preview().is_empty());
}

#[test]
fn t23_the_compare_preview_in_a_read_only_session() {
    let mut f = Fixture::new();
    let image = f.image();
    let bytes = serialized(&f.session);
    let mut session = Session::new(
        SessionConfig {
            read_only: true,
            ..SessionConfig::default()
        },
        Box::new(SequentialHost::new()),
    );
    session
        .dispatch(Command::LoadDocument {
            bytes,
            format_version: None,
        })
        .unwrap();
    session.dispatch(compare(Some(vec![image]), true)).unwrap();
    assert!(session.compare_preview().contains(&image));
}

#[test]
fn t23_compare_preview_errors_change_nothing() {
    let mut session = Session::new(SessionConfig::default(), Box::new(SequentialHost::new()));
    let code = |session: &mut Session, command| session.dispatch(command).unwrap_err().code;
    assert_eq!(code(&mut session, compare(None, true)), codes::NO_DOCUMENT);
    assert_eq!(code(&mut session, compare(None, false)), codes::NO_DOCUMENT);
    let mut f = Fixture::new();
    let (image, shape) = (f.image(), f.shape());
    f.run(compare(Some(vec![image]), true)).unwrap();
    f.select(&[]);
    assert_eq!(f.code(compare(None, true)), codes::NOTHING_SELECTED);
    assert_eq!(
        f.code(compare(Some(vec![image, NodeId::from_raw(0xdead)]), true)),
        "op.node_not_found"
    );
    assert_eq!(
        f.code(compare(Some(vec![shape]), true)),
        codes::ADJUST_NOT_APPLICABLE
    );
    assert!(f.session.compare_preview().contains(&image), "unchanged");
    // `false` without a selection is fine.
    f.run(compare(None, false)).unwrap();
    assert!(f.session.compare_preview().is_empty());
}

fn layer_row(session: &Session, id: NodeId) -> crate::protocol::LayerRow {
    match session
        .query(&Query::GetViewModel {
            model: ViewModelKind::LayerTree,
        })
        .unwrap()
    {
        QueryResult::ViewModel {
            patch: ViewModelPatch::LayerTree { reset, .. },
        } => reset
            .unwrap_or_default()
            .into_iter()
            .find(|row| row.id == id)
            .unwrap(),
        other => panic!("unexpected {other:?}"),
    }
}

#[test]
fn t24_unknown_adjustments_of_the_selection() {
    let mut f = Fixture::new();
    let (a, b, plain, shape) = (f.image(), f.image(), f.image(), f.shape());
    f.set_stack(
        a,
        vec![
            instance("vendor.z", &[]),
            instance(Exposure::ID, &[("stops", json!(1))]),
            instance("vendor.a", &[]),
        ],
    );
    f.set_stack(
        b,
        vec![instance("vendor.a", &[]), instance("vendor.m", &[])],
    );
    f.select(&[plain]);
    assert!(f.selection().unknown_adjustments.is_empty());
    f.select(&[a, b]);
    assert_eq!(
        f.selection().unknown_adjustments,
        ["vendor.a", "vendor.m", "vendor.z"]
    );
    f.select(&[a, b, shape]);
    assert!(f.selection().unknown_adjustments.is_empty());
    // Sent again after `RemoveAdjustment` by ID, and after an undo.
    f.select(&[a, b]);
    f.session.drain_events();
    f.run(Command::RemoveAdjustment {
        ids: None,
        at: by_id("vendor.a"),
    })
    .unwrap();
    let sent = |f: &mut Fixture| {
        f.session
            .drain_events()
            .into_iter()
            .find_map(|event| match event {
                EngineEvent::ViewModel {
                    patch: ViewModelPatch::Selection { state, .. },
                } => Some(state.unknown_adjustments),
                _ => None,
            })
    };
    assert_eq!(sent(&mut f).unwrap(), ["vendor.m", "vendor.z"]);
    f.run(Command::Undo).unwrap();
    assert_eq!(sent(&mut f).unwrap(), ["vendor.a", "vendor.m", "vendor.z"]);
}

#[test]
fn t24_the_layer_row_marks_an_adjusted_image() {
    let mut f = Fixture::new();
    let (image, shape) = (f.image(), f.shape());
    assert!(!layer_row(&f.session, image).adjusted, "no stack");
    assert!(!layer_row(&f.session, shape).adjusted);
    assert!(!layer_row(&f.session, f.artboard).adjusted);
    for stack in [
        vec![instance(Exposure::ID, &[("stops", json!(0))])],
        vec![instance(Exposure::ID, &[("stops", json!(1))]).with_enabled(false)],
        vec![instance("vendor.filter.glow", &[("x", json!(1))])],
    ] {
        f.set_stack(image, stack.clone());
        assert!(!layer_row(&f.session, image).adjusted, "{stack:?}");
    }
    f.set_stack(image, vec![instance(Exposure::ID, &[("stops", json!(1))])]);
    assert!(layer_row(&f.session, image).adjusted);
    // It follows an interaction's preview and its cancellation.
    f.set_stack(image, Vec::new());
    f.run(Command::BeginInteraction { interaction: 3 }).unwrap();
    f.run(Command::SetParam {
        ids: Some(vec![image]),
        param: "chromavel.adjust.contrast.amount".to_owned(),
        value: ParamValue::Number(10.0),
        interaction: Some(3),
    })
    .unwrap();
    assert!(layer_row(&f.session, image).adjusted);
    f.run(Command::CancelInteraction { interaction: 3 })
        .unwrap();
    assert!(!layer_row(&f.session, image).adjusted);
    // Between two non-default values, the layer tree is not sent (TR-17).
    f.set_stack(
        image,
        vec![instance(Contrast::ID, &[("amount", json!(10))])],
    );
    f.session.drain_events();
    f.run(set_param(image, "chromavel.adjust.contrast.amount", 20.0))
        .unwrap();
    assert!(
        !f.session.drain_events().iter().any(|event| matches!(
            event,
            EngineEvent::ViewModel {
                patch: ViewModelPatch::LayerTree { .. }
            }
        )),
        "no LayerTree patch"
    );
}
