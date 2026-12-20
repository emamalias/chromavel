//! SPEC-EDT-006 T-1 – T-8: the parameter registry, the selection's values,
//! `SetParam` with and without an interaction.

use chromavel_core::{
    Affine, ArtboardData, BlendMode, Color, ExtensionMap, NodeId, NodeKind, Paint, ParentRef,
    Point, ShapeData, ShapeGeometry, Size, Stroke, TextData, TextStyle,
};
use proptest::prelude::*;

use super::{ParamContext, ParamRead, ParamRegistry, ParamSet};
use crate::protocol::{
    Command, EngineError, NewNode, ParamKind, ParamSchema, ParamSpec, ParamUnit, ParamValue, Query,
    QueryResult, SelectMode, SelectionState, SessionConfig, ViewModelKind, ViewModelPatch, codes,
};
use crate::session::transform;
use crate::session::{SequentialHost, Session};

const P: &str = "chromavel.props.";

fn p(name: &str) -> String {
    format!("{P}{name}")
}

struct Fixture {
    session: Session,
    artboard: NodeId,
}

fn fixture_with(config: SessionConfig) -> Fixture {
    let mut session = Session::new(config, Box::new(SequentialHost::new()));
    let artboard = session
        .dispatch(Command::NewDocument {
            name: "Params".to_owned(),
            page_name: "Page 1".to_owned(),
            artboard_name: "Artboard".to_owned(),
            artboard_size: [1000.0, 1000.0],
            background: None,
        })
        .unwrap()
        .created[0];
    Fixture { session, artboard }
}

fn fixture() -> Fixture {
    fixture_with(SessionConfig::default())
}

fn rect_kind() -> NodeKind {
    NodeKind::Shape(ShapeData::new(
        ShapeGeometry::Rectangle {
            corner_radii: [0.0; 4],
        },
        Size::new(100.0, 50.0),
    ))
}

impl Fixture {
    fn insert_in(&mut self, parent: ParentRef, kind: NodeKind, transform: Affine) -> NodeId {
        self.insert_flags(parent, kind, transform, false)
    }

    fn insert_flags(
        &mut self,
        parent: ParentRef,
        kind: NodeKind,
        transform: Affine,
        locked: bool,
    ) -> NodeId {
        self.session
            .dispatch(Command::InsertNode {
                node: NewNode {
                    name: "Node".to_owned(),
                    transform: transform.as_coeffs(),
                    opacity: 1.0,
                    blend_mode: BlendMode::Normal,
                    visible: true,
                    locked,
                    kind,
                    extensions: ExtensionMap::new(),
                },
                parent,
                index: None,
            })
            .unwrap()
            .created[0]
    }

    fn insert(&mut self, kind: NodeKind, x: f64, y: f64) -> NodeId {
        self.insert_in(
            ParentRef::Node(self.artboard),
            kind,
            Affine::translate((x, y)),
        )
    }

    fn rect(&mut self, x: f64, y: f64) -> NodeId {
        self.insert(rect_kind(), x, y)
    }

    fn shape(&mut self, geometry: ShapeGeometry) -> NodeId {
        self.insert(
            NodeKind::Shape(ShapeData::new(geometry, Size::new(100.0, 100.0))),
            0.0,
            0.0,
        )
    }

    fn text(&mut self, family: &str) -> NodeId {
        self.insert(
            NodeKind::Text(TextData::new("Hi", TextStyle::new(family))),
            0.0,
            0.0,
        )
    }

    fn select(&mut self, ids: &[NodeId]) {
        self.session
            .dispatch(Command::Select {
                ids: ids.to_vec(),
                mode: SelectMode::Replace,
            })
            .unwrap();
    }

    fn state(&self) -> SelectionState {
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

    fn common(&self, name: &str) -> Option<ParamValue> {
        self.state().common.get(&p(name)).cloned()
    }

    fn number(&self, name: &str) -> f64 {
        match self.common(name) {
            Some(ParamValue::Number(number)) => number,
            other => panic!("{name}: {other:?}"),
        }
    }

    fn mixed(&self, name: &str) -> bool {
        self.state().mixed.contains(&p(name))
    }

    fn set(&mut self, name: &str, value: ParamValue) -> Result<(), EngineError> {
        self.session
            .dispatch(Command::SetParam {
                ids: None,
                param: p(name),
                value,
                interaction: None,
            })
            .map(|_| ())
    }

    fn preview(
        &mut self,
        interaction: u32,
        name: &str,
        value: ParamValue,
    ) -> Result<(), EngineError> {
        self.session
            .dispatch(Command::SetParam {
                ids: None,
                param: p(name),
                value,
                interaction: Some(interaction),
            })
            .map(|_| ())
    }

    fn steps(&self) -> usize {
        self.session.history().undo_transactions().count()
    }

    fn node(&self, id: NodeId) -> chromavel_core::Node {
        self.session.document().unwrap().node(id).unwrap().clone()
    }

    fn shape_data(&self, id: NodeId) -> ShapeData {
        match self.node(id).kind() {
            NodeKind::Shape(shape) => shape.clone(),
            other => panic!("not a shape: {other:?}"),
        }
    }

    fn text_style(&self, id: NodeId) -> TextStyle {
        match self.node(id).kind() {
            NodeKind::Text(text) => text.style().clone(),
            other => panic!("not text: {other:?}"),
        }
    }

    fn corner(&self, id: NodeId) -> Point {
        let doc = self.session.document().unwrap();
        transform::node_box(doc, id, &self.session.typesetter().extents(doc))
            .unwrap()
            .at(Point::ORIGIN)
    }
}

fn number(value: f64) -> ParamValue {
    ParamValue::Number(value)
}

fn color(r: f32, g: f32, b: f32, a: f32) -> ParamValue {
    ParamValue::Color([r, g, b, a])
}

fn near(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < 1e-6, "{actual} != {expected}");
}

// T-1 ----------------------------------------------------------------------

#[test]
fn t1_the_built_in_sets_are_registered_in_order() {
    let f = fixture();
    let QueryResult::ParamSchemas { schemas } = f.session.query(&Query::GetParamSchemas).unwrap()
    else {
        panic!("not schemas");
    };
    // The built-in sets; adjustment sets follow them (SPEC-IMG-001 FR-17).
    let ids: Vec<&str> = schemas
        .iter()
        .map(|schema| schema.id.as_str())
        .filter(|id| id.starts_with(P))
        .collect();
    assert_eq!(
        ids,
        [
            "layout",
            "appearance",
            "rectangle",
            "polygon",
            "star",
            "text",
            "fill",
            "stroke"
        ]
        .map(p)
    );
    let params: Vec<String> = schemas
        .iter()
        .filter(|schema| schema.id.starts_with(P))
        .flat_map(|schema| schema.params.iter().map(|param| param.id.clone()))
        .collect();
    assert_eq!(params.len(), 23);
    let mut unique = params.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), params.len());
    assert_eq!(
        schemas[6].switch.as_deref(),
        Some(p("fill.enabled").as_str())
    );
    let opacity = &schemas[1].params[0];
    assert!(opacity.wide);
    assert_eq!(
        opacity.kind,
        ParamKind::Number {
            min: 0.0,
            max: 100.0,
            step: 1.0,
            precision: 0,
            unit: ParamUnit::Percent,
            slider: true
        }
    );
}

struct Probe(&'static str);

impl ParamSet for Probe {
    fn schema(&self) -> ParamSchema {
        ParamSchema {
            id: self.0.to_owned(),
            params: vec![ParamSpec {
                id: format!("{}.value", self.0),
                kind: ParamKind::Toggle,
                wide: false,
                default: None,
            }],
            switch: None,
            group: None,
        }
    }

    fn applies(&self, cx: &ParamContext<'_>, id: NodeId) -> bool {
        matches!(
            cx.document.node(id).map(chromavel_core::Node::kind),
            Some(NodeKind::Text(_))
        )
    }

    fn read(&self, _cx: &ParamContext<'_>, _id: NodeId, _param: &str) -> ParamRead {
        ParamRead::Value(ParamValue::Bool(true))
    }

    fn write(
        &self,
        _cx: &ParamContext<'_>,
        _id: NodeId,
        _param: &str,
        _value: &ParamValue,
    ) -> Result<Vec<chromavel_core::Op>, EngineError> {
        Ok(Vec::new())
    }
}

#[test]
fn t1_registration_refuses_duplicates_and_adds_sets_last() {
    let mut registry = ParamRegistry::default();
    super::register_builtin(&mut registry);
    let count = registry.schemas().len();
    let error = registry
        .register(Box::new(Probe("chromavel.props.text")))
        .unwrap_err();
    assert_eq!(error.code, codes::PARAM_DUPLICATE);
    assert_eq!(registry.schemas().len(), count);

    let mut f = fixture();
    f.session
        .register_param_set(Box::new(Probe("test.probe")))
        .unwrap();
    let text = f.text("Inter");
    f.select(&[text]);
    let state = f.state();
    assert_eq!(state.schemas.last().map(String::as_str), Some("test.probe"));
    assert_eq!(
        state.common.get("test.probe.value"),
        Some(&ParamValue::Bool(true))
    );
}

#[test]
fn t1_the_wire_format() {
    let command: Command = serde_json::from_str(
        r#"{"type":"SetParam","param":"chromavel.props.fill.color","value":[1,0.5,0,1],"interaction":3}"#,
    )
    .unwrap();
    assert_eq!(
        command,
        Command::SetParam {
            ids: None,
            param: p("fill.color"),
            value: color(1.0, 0.5, 0.0, 1.0),
            interaction: Some(3),
        }
    );
    for (json, value) in [
        ("12.5", number(12.5)),
        ("true", ParamValue::Bool(true)),
        ("\"center\"", ParamValue::Text("center".to_owned())),
    ] {
        assert_eq!(serde_json::from_str::<ParamValue>(json).unwrap(), value);
        assert_eq!(serde_json::to_string(&value).unwrap(), json);
    }
    let query: Query = serde_json::from_str(r#"{"type":"GetParamSchemas"}"#).unwrap();
    assert_eq!(query, Query::GetParamSchemas);
    let schema = serde_json::to_value(ParamSchema {
        id: "s".to_owned(),
        params: vec![ParamSpec {
            id: "s.n".to_owned(),
            kind: ParamKind::Number {
                min: 0.0,
                max: 1.0,
                step: 1.0,
                precision: 2,
                unit: ParamUnit::Length,
                slider: false,
            },
            wide: false,
            default: None,
        }],
        switch: None,
        group: None,
    })
    .unwrap();
    assert_eq!(
        schema,
        serde_json::json!({"id":"s","params":[{"id":"s.n","kind":{"type":"number","min":0.0,"max":1.0,"step":1.0,"precision":2,"unit":"length","slider":false},"wide":false}]})
    );
    let empty = serde_json::to_value(SelectionState::default()).unwrap();
    assert_eq!(
        empty,
        serde_json::json!({"ids":[],"bounds":null,"schemas":[],"common":{},"mixed":[],"choices":{},"notes":{},"arrange":{},"unknownAdjustments":[]})
    );
}

// T-2 ----------------------------------------------------------------------

#[test]
fn t2_the_sets_that_apply_to_the_selection() {
    let mut f = fixture();
    let schemas = |f: &mut Fixture, ids: &[NodeId]| -> Vec<String> {
        f.select(ids);
        f.state()
            .schemas
            .into_iter()
            .map(|id| id.trim_start_matches(P).to_owned())
            .collect()
    };
    assert!(schemas(&mut f, &[]).is_empty());
    let rect = f.rect(0.0, 0.0);
    let ellipse = f.shape(ShapeGeometry::Ellipse);
    let line = f.insert(
        NodeKind::Shape(ShapeData::new(ShapeGeometry::Line, Size::new(100.0, 0.0))),
        0.0,
        0.0,
    );
    let polygon = f.shape(ShapeGeometry::Polygon { sides: 5 });
    let star = f.shape(ShapeGeometry::Star {
        points: 5,
        inner_ratio: 0.5,
    });
    let text = f.text("Inter");
    let artboard = f.artboard;
    assert_eq!(
        schemas(&mut f, &[rect]),
        ["layout", "appearance", "rectangle", "fill", "stroke"]
    );
    assert_eq!(
        schemas(&mut f, &[rect, ellipse]),
        ["layout", "appearance", "fill", "stroke"]
    );
    assert_eq!(schemas(&mut f, &[line]), ["layout", "appearance", "stroke"]);
    assert_eq!(
        schemas(&mut f, &[polygon]),
        ["layout", "appearance", "polygon", "fill", "stroke"]
    );
    assert_eq!(
        schemas(&mut f, &[star]),
        ["layout", "appearance", "star", "fill", "stroke"]
    );
    assert_eq!(schemas(&mut f, &[text]), ["layout", "appearance", "text"]);
    assert_eq!(schemas(&mut f, &[rect, text]), ["layout", "appearance"]);
    assert_eq!(
        schemas(&mut f, &[artboard]),
        ["layout", "appearance", "fill"]
    );
    let group = f.insert_in(
        ParentRef::Node(f.artboard),
        NodeKind::Group(chromavel_core::GroupData::new()),
        Affine::IDENTITY,
    );
    assert_eq!(schemas(&mut f, &[group]), ["appearance"]);
}

// T-3 ----------------------------------------------------------------------

#[test]
fn t3_common_and_mixed_values() {
    let mut f = fixture();
    let a = f.rect(10.0, 20.0);
    let b = f.rect(10.0, 80.0);
    f.select(&[a, b]);
    near(f.number("layout.x"), 10.0);
    assert!(f.mixed("layout.y"));
    assert!(f.common("layout.y").is_none());
    near(f.number("appearance.opacity"), 100.0);
    assert_eq!(f.common("fill.enabled"), Some(ParamValue::Bool(true)));
    // Values some nodes lack: only the one with a stroke has a color.
    f.select(&[a]);
    f.set("stroke.enabled", ParamValue::Bool(true)).unwrap();
    f.select(&[a, b]);
    assert!(f.mixed("stroke.enabled"));
    assert!(f.common("stroke.color").is_some());
    assert!(!f.mixed("stroke.color"));
    // Rounding to the precision: 10.004 and 10.001 are both 10.
    f.select(&[b]);
    f.set("layout.x", number(10.004)).unwrap();
    f.select(&[a, b]);
    near(f.number("layout.x"), 10.0);
    // A node can be mixed itself: four different radii.
    f.session
        .dispatch(Command::SetProps {
            ids: Some(vec![a]),
            patch: radii_patch([1.0, 2.0, 3.0, 4.0]),
        })
        .unwrap();
    f.select(&[a]);
    assert!(f.mixed("rectangle.cornerRadius"));
}

fn radii_patch(corner_radii: [f64; 4]) -> chromavel_core::PropPatch {
    chromavel_core::PropPatch {
        kind: Some(chromavel_core::KindPatch::Shape(
            chromavel_core::ShapePatch {
                geometry: Some(ShapeGeometry::Rectangle { corner_radii }),
                ..chromavel_core::ShapePatch::default()
            },
        )),
        ..chromavel_core::PropPatch::default()
    }
}

/// The `Selection` patches sent since the last call.
fn selection_patches(session: &mut Session) -> Vec<SelectionState> {
    session
        .drain_events()
        .into_iter()
        .filter_map(|event| match event {
            crate::protocol::EngineEvent::ViewModel {
                patch: ViewModelPatch::Selection { state, .. },
            } => Some(state),
            _ => None,
        })
        .collect()
}

#[test]
fn t3_a_selection_patch_follows_every_change_of_a_value() {
    let mut f = fixture();
    let a = f.rect(0.0, 0.0);
    f.select(&[a]);
    selection_patches(&mut f.session);
    let mut patch = chromavel_core::PropPatch::default();
    patch.common.opacity = Some(0.5);
    f.session
        .dispatch(Command::SetProps { ids: None, patch })
        .unwrap();
    let sent = selection_patches(&mut f.session);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].common[&p("appearance.opacity")], number(50.0));
    f.session.dispatch(Command::Undo).unwrap();
    assert_eq!(
        selection_patches(&mut f.session)[0].common[&p("appearance.opacity")],
        number(100.0)
    );
    f.session.dispatch(Command::Redo).unwrap();
    assert_eq!(selection_patches(&mut f.session).len(), 1);
    // A change of another node sends nothing.
    let other = f.rect(500.0, 500.0);
    f.select(&[a]);
    selection_patches(&mut f.session);
    f.session
        .dispatch(Command::SetParam {
            ids: Some(vec![other]),
            param: p("appearance.opacity"),
            value: number(10.0),
            interaction: None,
        })
        .unwrap();
    assert!(selection_patches(&mut f.session).is_empty());
    // A preview sends one.
    f.session
        .dispatch(Command::BeginInteraction { interaction: 1 })
        .unwrap();
    f.preview(1, "layout.x", number(42.0)).unwrap();
    let sent = selection_patches(&mut f.session);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].common[&p("layout.x")], number(42.0));
}

#[test]
fn t3_font_choices_and_the_missing_font_note() {
    let mut f = fixture();
    let text = f.text("Inter");
    f.select(&[text]);
    let state = f.state();
    let families = &state.choices[&p("text.family")];
    assert!(families.contains(&ParamValue::Text("Inter".to_owned())));
    assert!(state.choices.contains_key(&p("text.weight")));
    assert!(state.notes.is_empty());
    let missing = f.text("No Such Family");
    f.select(&[missing]);
    let state = f.state();
    let note = &state.notes[&p("text.family")];
    assert_eq!(note.code, "font.substituted");
    assert_eq!(note.params["family"], "Inter");
    assert_eq!(
        state.common[&p("text.family")],
        ParamValue::Text("No Such Family".to_owned())
    );
}

// T-4 ----------------------------------------------------------------------

#[test]
fn t4_position_is_relative_to_the_containing_artboard() {
    let mut f = fixture();
    let page = f.session.document().unwrap().pages()[0];
    let board = f.insert_in(
        ParentRef::Page(page),
        NodeKind::Artboard(ArtboardData::new(Size::new(400.0, 400.0))),
        Affine::translate((2000.0, 100.0)),
    );
    let inside = f.insert_in(
        ParentRef::Node(board),
        rect_kind(),
        Affine::translate((30.0, 40.0)),
    );
    f.select(&[inside]);
    near(f.number("layout.x"), 30.0);
    near(f.number("layout.y"), 40.0);
    f.set("layout.x", number(50.0)).unwrap();
    let corner = f.corner(inside);
    near(corner.x, 2050.0);
    near(corner.y, 140.0);
    near(f.number("layout.x"), 50.0);
    // An artboard is in page coordinates.
    f.select(&[board]);
    near(f.number("layout.x"), 2000.0);
    near(f.number("layout.y"), 100.0);
    // A node in a rotated group: the box's corner in the artboard's space.
    let group = f.insert_in(
        ParentRef::Node(board),
        NodeKind::Group(chromavel_core::GroupData::new()),
        Affine::rotate_about(std::f64::consts::FRAC_PI_2, Point::new(100.0, 100.0)),
    );
    let nested = f.insert_in(
        ParentRef::Node(group),
        rect_kind(),
        Affine::translate((100.0, 100.0)),
    );
    f.select(&[nested]);
    near(f.number("layout.x"), 100.0);
    near(f.number("layout.y"), 100.0);
    near(f.number("layout.rotation"), 90.0);
}

#[test]
fn t4_size_and_rotation_equal_set_transform() {
    let mut f = fixture();
    let a = f.rect(100.0, 100.0);
    let b = f.rect(100.0, 100.0);
    f.select(&[a]);
    f.set("layout.width", number(200.0)).unwrap();
    f.set("layout.rotation", number(270.0)).unwrap();
    near(f.number("layout.rotation"), -90.0);
    near(f.number("layout.width"), 200.0);
    f.session
        .dispatch(Command::SetTransform {
            id: b,
            position: None,
            size: Some([200.0, 50.0]),
            rotation: None,
        })
        .unwrap();
    f.session
        .dispatch(Command::SetTransform {
            id: b,
            position: None,
            size: None,
            rotation: Some(-90.0),
        })
        .unwrap();
    assert_eq!(f.node(a).transform(), f.node(b).transform());
    assert_eq!(f.shape_data(a).size(), f.shape_data(b).size());
    assert_eq!(
        f.session.history().state().undo_label.unwrap().code,
        "command.rotate"
    );
}

#[test]
fn t4_each_target_takes_the_value_and_locked_ones_are_skipped() {
    let mut f = fixture();
    let a = f.rect(10.0, 10.0);
    let b = f.rect(300.0, 70.0);
    let locked = f.insert_flags(
        ParentRef::Node(f.artboard),
        rect_kind(),
        Affine::translate((600.0, 70.0)),
        true,
    );
    f.select(&[a, b, locked]);
    f.set("layout.x", number(40.0)).unwrap();
    near(f.corner(a).x, 40.0);
    near(f.corner(b).x, 40.0);
    near(f.corner(locked).x, 600.0);
    // A style edit applies to locked nodes.
    f.set("appearance.opacity", number(50.0)).unwrap();
    assert!((f.node(locked).opacity() - 0.5).abs() < 1e-6);
    f.select(&[locked]);
    assert_eq!(
        f.set("layout.x", number(0.0)).unwrap_err().code,
        codes::SELECTION_LOCKED
    );
    // A line's height is 0 and stays 0.
    let line = f.insert(
        NodeKind::Shape(ShapeData::new(ShapeGeometry::Line, Size::new(100.0, 0.0))),
        0.0,
        0.0,
    );
    f.select(&[line]);
    near(f.number("layout.height"), 0.0);
    f.set("layout.height", number(30.0)).unwrap();
    near(f.number("layout.height"), 0.0);
}

// T-5 ----------------------------------------------------------------------

#[test]
fn t5_a_style_parameter_changes_one_member_only() {
    let mut f = fixture();
    let a = f.rect(0.0, 0.0);
    let b = f.rect(0.0, 0.0);
    let red = Paint::Solid(Color::new(1.0, 0.0, 0.0, 1.0));
    let blue = Paint::Solid(Color::new(0.0, 0.0, 1.0, 1.0));
    for (id, paint) in [(a, red.clone()), (b, blue.clone())] {
        f.session
            .dispatch(Command::SetProps {
                ids: Some(vec![id]),
                patch: chromavel_core::PropPatch {
                    kind: Some(chromavel_core::KindPatch::Shape(
                        chromavel_core::ShapePatch {
                            stroke: Some(Some(Stroke::new(paint, 2.0))),
                            ..chromavel_core::ShapePatch::default()
                        },
                    )),
                    ..chromavel_core::PropPatch::default()
                },
            })
            .unwrap();
    }
    f.select(&[a, b]);
    assert!(f.mixed("stroke.color"));
    let steps = f.steps();
    f.set("stroke.width", number(7.0)).unwrap();
    assert_eq!(f.steps(), steps + 1);
    assert_eq!(f.shape_data(a).stroke().unwrap().paint(), &red);
    assert_eq!(f.shape_data(b).stroke().unwrap().paint(), &blue);
    near(f.number("stroke.width"), 7.0);
    // The same value again records nothing.
    f.set("stroke.width", number(7.0)).unwrap();
    assert_eq!(f.steps(), steps + 1);
    f.session.dispatch(Command::Undo).unwrap();
    near(f.shape_data(a).stroke().unwrap().width(), 2.0);
    // Caps, joins.
    f.set("stroke.cap", ParamValue::Text("round".to_owned()))
        .unwrap();
    f.set("stroke.join", ParamValue::Text("bevel".to_owned()))
        .unwrap();
    let stroke = f.shape_data(a).stroke().unwrap().clone();
    assert_eq!(stroke.cap(), chromavel_core::LineCap::Round);
    assert_eq!(stroke.join(), chromavel_core::LineJoin::Bevel);
    assert_eq!(stroke.paint(), &red);
}

#[test]
fn t5_fill_and_stroke_on_and_off() {
    let mut f = fixture();
    let a = f.rect(0.0, 0.0);
    f.select(&[a]);
    f.set("fill.enabled", ParamValue::Bool(false)).unwrap();
    assert!(f.shape_data(a).fill().is_none());
    assert!(f.common("fill.color").is_none());
    f.set("fill.enabled", ParamValue::Bool(true)).unwrap();
    assert_eq!(
        f.shape_data(a).fill(),
        Some(&Paint::Solid(Color::from_rgba8(0xD9, 0xD9, 0xD9, 0xFF)))
    );
    // A stroke parameter on a node without a stroke gives it the default.
    f.set("stroke.color", color(1.0, 0.0, 0.0, 1.0)).unwrap();
    let stroke = f.shape_data(a).stroke().unwrap().clone();
    near(stroke.width(), 1.0);
    assert_eq!(
        stroke.paint(),
        &Paint::Solid(Color::new(1.0, 0.0, 0.0, 1.0))
    );
    f.set("stroke.enabled", ParamValue::Bool(false)).unwrap();
    assert!(f.shape_data(a).stroke().is_none());
    // An artboard's background is its fill.
    let artboard = f.artboard;
    f.select(&[artboard]);
    assert_eq!(f.common("fill.enabled"), Some(ParamValue::Bool(false)));
    f.set("fill.color", color(0.0, 1.0, 0.0, 1.0)).unwrap();
    assert_eq!(f.common("fill.color"), Some(color(0.0, 1.0, 0.0, 1.0)));
}

#[test]
fn t5_shape_and_text_parameters() {
    let mut f = fixture();
    let rect = f.rect(0.0, 0.0);
    f.select(&[rect]);
    f.set("rectangle.cornerRadius", number(12.0)).unwrap();
    assert_eq!(
        f.shape_data(rect).geometry(),
        ShapeGeometry::Rectangle {
            corner_radii: [12.0; 4]
        }
    );
    let polygon = f.shape(ShapeGeometry::Polygon { sides: 5 });
    f.select(&[polygon]);
    f.set("polygon.sides", number(8.0)).unwrap();
    assert_eq!(
        f.shape_data(polygon).geometry(),
        ShapeGeometry::Polygon { sides: 8 }
    );
    let star = f.shape(ShapeGeometry::Star {
        points: 5,
        inner_ratio: 0.5,
    });
    f.select(&[star]);
    f.set("star.points", number(7.0)).unwrap();
    f.set("star.innerRatio", number(25.0)).unwrap();
    assert_eq!(
        f.shape_data(star).geometry(),
        ShapeGeometry::Star {
            points: 7,
            inner_ratio: 0.25
        }
    );
    let a = f.text("Inter");
    let b = f.text("Lora");
    f.select(&[a, b]);
    f.set("text.size", number(48.0)).unwrap();
    assert_eq!(f.text_style(a).family(), "Inter");
    assert_eq!(f.text_style(b).family(), "Lora");
    near(f.text_style(b).size(), 48.0);
    f.set("text.weight", number(700.0)).unwrap();
    f.set("text.italic", ParamValue::Bool(true)).unwrap();
    f.set("text.color", color(0.0, 0.0, 1.0, 0.5)).unwrap();
    f.set("text.align", ParamValue::Text("center".to_owned()))
        .unwrap();
    f.set("text.family", ParamValue::Text("Lora".to_owned()))
        .unwrap();
    let style = f.text_style(a);
    assert_eq!(
        (style.family(), style.weight(), style.italic()),
        ("Lora", 700, true)
    );
    assert_eq!(
        f.common("text.align"),
        Some(ParamValue::Text("center".to_owned()))
    );
    assert_eq!(f.common("text.color"), Some(color(0.0, 0.0, 1.0, 0.5)));
}

#[test]
fn t5_errors() {
    let mut f = fixture();
    let a = f.rect(0.0, 0.0);
    let text = f.text("Inter");
    f.select(&[a]);
    let code =
        |f: &mut Fixture, name: &str, value: ParamValue| f.set(name, value).unwrap_err().code;
    assert_eq!(code(&mut f, "nothing", number(1.0)), codes::PARAM_UNKNOWN);
    assert_eq!(
        code(&mut f, "layout.width", number(0.0)),
        codes::PARAM_INVALID
    );
    assert_eq!(
        code(&mut f, "layout.width", number(f64::NAN)),
        codes::PARAM_INVALID
    );
    assert_eq!(
        code(&mut f, "layout.width", ParamValue::Bool(true)),
        codes::PARAM_INVALID
    );
    assert_eq!(
        code(&mut f, "fill.color", color(2.0, 0.0, 0.0, 1.0)),
        codes::PARAM_INVALID
    );
    assert_eq!(
        code(&mut f, "stroke.cap", ParamValue::Text("pointy".to_owned())),
        codes::PARAM_INVALID
    );
    assert_eq!(
        code(&mut f, "text.size", number(20.0)),
        codes::PARAM_NOT_APPLICABLE
    );
    f.select(&[text]);
    assert_eq!(
        code(&mut f, "text.family", ParamValue::Text(" ".to_owned())),
        codes::PARAM_INVALID
    );
    f.select(&[]);
    assert_eq!(
        code(&mut f, "appearance.opacity", number(1.0)),
        codes::NOTHING_SELECTED
    );
    let mut read_only = fixture_with(SessionConfig {
        read_only: true,
        ..SessionConfig::default()
    });
    let artboard = read_only.artboard;
    read_only.select(&[artboard]);
    assert_eq!(
        read_only
            .set("appearance.opacity", number(1.0))
            .unwrap_err()
            .code,
        codes::READ_ONLY
    );
}

// T-6 ----------------------------------------------------------------------

#[test]
fn t6_previews_inside_an_interaction_are_one_step() {
    let mut f = fixture();
    let a = f.rect(0.0, 0.0);
    f.select(&[a]);
    let steps = f.steps();
    f.session
        .dispatch(Command::BeginInteraction { interaction: 7 })
        .unwrap();
    for width in 1..=500 {
        f.preview(7, "layout.width", number(f64::from(width)))
            .unwrap();
    }
    // Back to a value seen before: previews are absolute.
    f.preview(7, "layout.width", number(150.0)).unwrap();
    f.preview(7, "layout.width", number(150.0)).unwrap();
    near(f.number("layout.width"), 150.0);
    assert_eq!(f.steps(), steps);
    f.session
        .dispatch(Command::CommitInteraction { interaction: 7 })
        .unwrap();
    assert_eq!(f.steps(), steps + 1);
    f.session.dispatch(Command::Undo).unwrap();
    near(f.number("layout.width"), 100.0);

    // Cancel restores the state at begin.
    f.session
        .dispatch(Command::BeginInteraction { interaction: 8 })
        .unwrap();
    f.preview(8, "fill.color", color(1.0, 0.0, 0.0, 1.0))
        .unwrap();
    f.session
        .dispatch(Command::CancelInteraction { interaction: 8 })
        .unwrap();
    assert_eq!(
        f.shape_data(a).fill(),
        Some(&Paint::Solid(Color::from_rgba8(0xD9, 0xD9, 0xD9, 0xFF)))
    );

    // Another command commits it; the next preview fails.
    f.session
        .dispatch(Command::BeginInteraction { interaction: 9 })
        .unwrap();
    f.preview(9, "appearance.opacity", number(30.0)).unwrap();
    let steps = f.steps();
    f.set("layout.x", number(5.0)).unwrap();
    assert_eq!(f.steps(), steps + 2);
    assert_eq!(
        f.preview(9, "appearance.opacity", number(40.0))
            .unwrap_err()
            .code,
        codes::NO_INTERACTION
    );
}

#[test]
fn t6_a_text_parameter_while_editing_keeps_the_editing_session() {
    let mut f = fixture();
    let text = f.text("Inter");
    f.session
        .dispatch(Command::BeginTextEdit {
            id: text,
            range: Some([1, 1]),
        })
        .unwrap();
    f.session
        .dispatch(Command::BeginInteraction { interaction: 2 })
        .unwrap();
    f.preview(2, "text.size", number(40.0)).unwrap();
    f.session
        .dispatch(Command::CommitInteraction { interaction: 2 })
        .unwrap();
    f.set("text.size", number(50.0)).unwrap();
    let tool = match f
        .session
        .query(&Query::GetViewModel {
            model: ViewModelKind::Tool,
        })
        .unwrap()
    {
        QueryResult::ViewModel {
            patch: ViewModelPatch::Tool { state, .. },
        } => state,
        other => panic!("unexpected {other:?}"),
    };
    let input = tool.text_input.expect("still editing");
    assert_eq!(input.node, text);
    assert_eq!((input.anchor, input.focus), (1, 1));
    near(f.text_style(text).size(), 50.0);
}

// T-7 ----------------------------------------------------------------------

fn param_and_value() -> impl Strategy<Value = (&'static str, ParamValue)> {
    prop_oneof![
        (-1e4f64..1e4).prop_map(|v| ("layout.x", ParamValue::Number(v))),
        (-1e4f64..1e4).prop_map(|v| ("layout.y", ParamValue::Number(v))),
        (1f64..1e4).prop_map(|v| ("layout.width", ParamValue::Number(v))),
        (1f64..1e4).prop_map(|v| ("layout.height", ParamValue::Number(v))),
        (-180f64..180.0).prop_map(|v| ("layout.rotation", ParamValue::Number(v))),
        (0f64..100.0).prop_map(|v| ("appearance.opacity", ParamValue::Number(v))),
        (0f64..500.0).prop_map(|v| ("rectangle.cornerRadius", ParamValue::Number(v))),
        (0f64..100.0).prop_map(|v| ("stroke.width", ParamValue::Number(v))),
        any::<bool>().prop_map(|v| ("fill.enabled", ParamValue::Bool(v))),
        (0f32..=1.0, 0f32..=1.0)
            .prop_map(|(r, a)| ("fill.color", ParamValue::Color([r, 0.5, 0.0, a]))),
    ]
}

fn any_value() -> impl Strategy<Value = ParamValue> {
    prop_oneof![
        any::<f64>().prop_map(ParamValue::Number),
        any::<bool>().prop_map(ParamValue::Bool),
        ".{0,8}".prop_map(ParamValue::Text),
        any::<[f32; 4]>().prop_map(ParamValue::Color),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(
        std::env::var("CHROMAVEL_PROPTEST_CASES").ok().and_then(|v| v.parse().ok()).unwrap_or(64)
    ))]

    #[test]
    fn t7_set_param_holds_the_value_and_undo_restores(
        positions in proptest::collection::vec((-500f64..500.0, -500f64..500.0, -3f64..3.0), 1..5),
        pick in 0usize..5,
        (name, value) in param_and_value(),
    ) {
        let mut f = fixture();
        let ids: Vec<NodeId> = positions
            .iter()
            .map(|&(x, y, angle)| f.insert_in(
                ParentRef::Node(f.artboard),
                rect_kind(),
                Affine::translate((x, y)) * Affine::rotate(angle),
            ))
            .collect();
        let bystander = f.rect(5.0, 5.0);
        let selected = &ids[..=pick.min(ids.len() - 1)];
        f.select(selected);
        let before = f.session.document().unwrap().clone();
        let bystander_before = f.node(bystander);
        f.set(name, value.clone()).unwrap();
        let state = f.state();
        prop_assert!(!state.mixed.contains(&p(name)), "{name} mixed");
        match (state.common.get(&p(name)), &value) {
            (Some(ParamValue::Number(got)), ParamValue::Number(want)) => {
                let want = super::round(*want, if name == "appearance.opacity" { 0 } else { 2 });
                let delta = (got - want).abs();
                let turned = name == "layout.rotation" && (delta - 360.0).abs() < 0.02;
                prop_assert!(delta < 0.02 || turned, "{name}: {got} != {want}");
            }
            (Some(got), want) => prop_assert_eq!(got, want),
            (None, _) => prop_assert!(false, "{} has no value", name),
        }
        prop_assert_eq!(f.node(bystander), bystander_before);
        if f.session.history().state().can_undo
            && f.session.document().unwrap() != &before
        {
            f.session.dispatch(Command::Undo).unwrap();
            prop_assert_eq!(f.session.document().unwrap().node_count(), before.node_count());
            for id in selected {
                prop_assert_eq!(
                    f.session.document().unwrap().node(*id),
                    before.node(*id)
                );
            }
        }
    }

    #[test]
    fn t7_any_value_of_any_parameter_never_panics(
        index in 0usize..23,
        value in any_value(),
        interaction in any::<bool>(),
    ) {
        let mut f = fixture();
        let a = f.rect(0.0, 0.0);
        let text = f.text("Inter");
        f.select(&[a, text]);
        let QueryResult::ParamSchemas { schemas } = f.session.query(&Query::GetParamSchemas).unwrap() else {
            panic!("not schemas");
        };
        let params: Vec<String> = schemas.iter().flat_map(|s| s.params.iter().map(|p| p.id.clone())).collect();
        if interaction {
            f.session.dispatch(Command::BeginInteraction { interaction: 1 }).unwrap();
        }
        let _ = f.session.dispatch(Command::SetParam {
            ids: None,
            param: params[index].clone(),
            value,
            interaction: interaction.then_some(1),
        });
    }
}

// T-8 ----------------------------------------------------------------------

/// TR-3: the selection's values for 1,000 selected shapes take at most 1 ms
/// (release). Run by `just test-rust`.
#[test]
#[ignore = "timing; run in release by `just test-rust`"]
fn t8_values_of_a_thousand_selected_shapes() {
    let mut f = fixture();
    let ids: Vec<NodeId> = (0..1000)
        .map(|i| f.rect(f64::from(i % 40) * 20.0, f64::from(i / 40) * 20.0))
        .collect();
    f.select(&ids);
    let doc = f.session.document().unwrap();
    let extents = f.session.typesetter().extents(doc);
    let cx = ParamContext {
        document: doc,
        text: &extents,
        fonts: None,
        adjustments: &f.session.adjustments,
    };
    let runs = 50;
    let start = std::time::Instant::now();
    for _ in 0..runs {
        std::hint::black_box(f.session.params.selection_values(&cx, &ids));
    }
    let mean = start.elapsed() / runs;
    println!("selection values for 1,000 shapes: {mean:?}");
    assert!(mean.as_secs_f64() <= 1e-3, "{mean:?} > 1 ms");
}
