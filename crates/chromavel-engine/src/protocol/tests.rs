//! SPEC-ENG-003 T-1: every message variant encodes and decodes; the handshake and
//! rejection rules produce the specified errors.

use serde_json::{Value, json};

use super::*;

fn encode<T: Serialize>(value: &T) -> Value {
    serde_json::to_value(value).unwrap()
}

fn decode<T: for<'de> Deserialize<'de>>(value: Value) -> T {
    serde_json::from_value(value).unwrap()
}

fn round_trip<T>(value: &T, wire: Value)
where
    T: Serialize + for<'de> Deserialize<'de> + PartialEq + std::fmt::Debug,
{
    assert_eq!(encode(value), wire, "encoding");
    assert_eq!(&decode::<T>(wire), value, "decoding");
}

fn info_wire() -> Value {
    json!({
        "version": env!("CARGO_PKG_VERSION"),
        "buildHash": option_env!("CHROMAVEL_BUILD_HASH").unwrap_or("unknown"),
        "protocol": 1,
        "graphicsBackend": "none",
    })
}

fn ready_bridge() -> Bridge {
    let mut bridge = Bridge::new(Box::new(crate::session::SequentialHost::new()));
    let replies = bridge.handle(ToEngine::Init {
        protocol: PROTOCOL_VERSION,
        config: SessionConfig::default(),
    });
    assert!(matches!(replies.as_slice(), [FromEngine::Ready { .. }]));
    bridge
}

fn error_code(message: &FromEngine) -> &str {
    match message {
        FromEngine::Result {
            outcome: Outcome::Err { error, .. },
            ..
        }
        | FromEngine::Fatal { error }
        | FromEngine::Event {
            event: EngineEvent::Notice { notice: error },
        } => &error.code,
        other => panic!("expected an error, got {other:?}"),
    }
}

#[test]
fn t1_to_engine_variants_round_trip() {
    round_trip(
        &ToEngine::Init {
            protocol: 1,
            config: SessionConfig {
                locale: "de-DE".to_owned(),
                debug: true,
                read_only: true,
                apple_platform: true,
            },
        },
        json!({ "kind": "init", "protocol": 1, "config": { "locale": "de-DE", "debug": true, "readOnly": true, "applePlatform": true } }),
    );
    round_trip(
        &ToEngine::Command {
            id: RequestId(3),
            command: Box::new(Command::Unregistered),
        },
        json!({ "kind": "command", "id": 3, "command": { "type": "Unregistered" } }),
    );
    round_trip(
        &ToEngine::Query {
            id: RequestId(4),
            query: Query::GetEngineInfo,
        },
        json!({ "kind": "query", "id": 4, "query": { "type": "GetEngineInfo" } }),
    );
    round_trip(&ToEngine::Dispose, json!({ "kind": "dispose" }));
    // SPEC-EDT-001 section 6: an input's time is optional.
    round_trip(
        &ToEngine::Input {
            event: InputEvent::Pan { delta: [1.0, 2.0] },
            time: Some(1_234.5),
        },
        json!({ "kind": "input", "event": { "type": "Pan", "delta": [1.0, 2.0] }, "time": 1_234.5 }),
    );
    round_trip(
        &ToEngine::Input {
            event: InputEvent::Pan { delta: [1.0, 2.0] },
            time: None,
        },
        json!({ "kind": "input", "event": { "type": "Pan", "delta": [1.0, 2.0] } }),
    );
    // SPEC-EDT-003 section 7: pointer and key input; absent modifiers are false.
    round_trip(
        &ToEngine::Input {
            event: InputEvent::PointerDown {
                pointer_id: 3,
                position: [10.0, 20.0],
                button: PointerButton::Middle,
                buttons: 4,
                modifiers: Modifiers {
                    shift: false,
                    alt: true,
                    command: true,
                },
                pointer_type: PointerType::Pen,
                pressure: Some(0.25),
                ruler: None,
            },
            time: Some(5.0),
        },
        json!({ "kind": "input", "time": 5.0, "event": {
            "type": "PointerDown", "pointerId": 3, "position": [10.0, 20.0], "button": "Middle",
            "buttons": 4, "modifiers": { "alt": true, "mod": true }, "pointerType": "Pen",
            "pressure": 0.25
        } }),
    );
    let parsed: InputEvent = decode(json!({
        "type": "KeyDown", "key": " ", "code": "Space"
    }));
    assert_eq!(
        parsed,
        InputEvent::KeyDown {
            key: " ".to_owned(),
            code: "Space".to_owned(),
            modifiers: Modifiers::default(),
            repeat: false,
        }
    );
    // SPEC-EDT-011 T-19: a press on a ruler, and the guide readout.
    round_trip(
        &InputEvent::PointerDown {
            pointer_id: 1,
            position: [40.0, -8.0],
            button: PointerButton::Primary,
            buttons: 1,
            modifiers: Modifiers::default(),
            pointer_type: PointerType::Mouse,
            pressure: None,
            ruler: Some(chromavel_core::GuideAxis::Horizontal),
        },
        json!({
            "type": "PointerDown", "pointerId": 1, "position": [40.0, -8.0], "button": "Primary",
            "buttons": 1, "modifiers": {}, "pointerType": "Mouse", "ruler": "horizontal"
        }),
    );
    round_trip(
        &Readout {
            kind: ReadoutKind::Guide,
            value: [120.5, 0.0],
            at: [10.0, 20.0],
        },
        json!({ "kind": "guide", "value": [120.5, 0.0], "at": [10.0, 20.0] }),
    );
    round_trip(&InputEvent::Blur, json!({ "type": "Blur" }));
    round_trip(&Command::SelectAll, json!({ "type": "SelectAll" }));
    round_trip(
        &Command::SetTool {
            tool: "chromavel.tool.hand".to_owned(),
        },
        json!({ "type": "SetTool", "tool": "chromavel.tool.hand" }),
    );
    round_trip(
        &EngineEvent::FrameStats {
            frame: 7,
            outcome: DrawnFrame::Refining,
            latency_ms: Some(16.5),
            draw_calls: 3,
        },
        json!({ "type": "FrameStats", "frame": 7, "outcome": "Refining", "latencyMs": 16.5, "drawCalls": 3 }),
    );
}

fn new_document(background: Option<Paint>) -> Command {
    Command::NewDocument {
        name: "Poster".to_owned(),
        page_name: "Page 1".to_owned(),
        artboard_name: "Artboard".to_owned(),
        artboard_size: [1080.0, 1350.0],
        background,
    }
}

#[test]
fn t1_new_document_round_trips_with_document_data_in_op_format() {
    let red = Paint::Solid(Color::new(1.0, 0.0, 0.0, 1.0));
    let wire = json!({
        "type": "NewDocument",
        "name": "Poster",
        "pageName": "Page 1",
        "artboardName": "Artboard",
        "artboardSize": [1080.0, 1350.0],
        "background": { "type": "solid", "color": [1.0, 0.0, 0.0, 1.0] },
    });
    round_trip(&new_document(Some(red)), wire.clone());

    // `null` is transparent; an absent background is white.
    let mut transparent = wire.clone();
    transparent["background"] = Value::Null;
    round_trip(&new_document(None), transparent);
    let mut absent = wire;
    absent.as_object_mut().unwrap().remove("background");
    assert_eq!(
        decode::<Command>(absent),
        new_document(Some(Paint::Solid(Color::WHITE)))
    );
}

#[test]
fn t1_editing_commands_round_trip_with_document_data_in_op_format() {
    use chromavel_core::{
        GroupData, NodeKind, ParentRef, PropPatch, ShapeData, ShapeGeometry, Size,
    };

    let parent = NodeId::from_raw(0xab);
    let a = NodeId::from_raw(1);
    let rectangle = NodeKind::Shape(
        ShapeData::new(
            ShapeGeometry::Rectangle {
                corner_radii: [4.0; 4],
            },
            Size::new(10.0, 20.0),
        )
        .with_fill(Some(Paint::Solid(Color::WHITE))),
    );
    let node = NewNode {
        name: "Rectangle".to_owned(),
        transform: [1.0, 0.0, 0.0, 1.0, 5.0, 6.0],
        opacity: 1.0,
        blend_mode: chromavel_core::BlendMode::Normal,
        visible: true,
        locked: false,
        kind: rectangle,
        extensions: chromavel_core::ExtensionMap::new(),
    };
    round_trip(
        &Command::InsertNode {
            node,
            parent: ParentRef::Node(parent),
            index: Some(2),
        },
        json!({
            "type": "InsertNode",
            "node": {
                "name": "Rectangle",
                "transform": [1.0, 0.0, 0.0, 1.0, 5.0, 6.0],
                "kind": "shape",
                "geometry": { "type": "rectangle", "corner_radii": [4.0, 4.0, 4.0, 4.0] },
                "size": [10.0, 20.0],
                "fill": { "type": "solid", "color": [1.0, 1.0, 1.0, 1.0] },
            },
            "parent": { "node": parent.to_string() },
            "index": 2,
        }),
    );
    // Absent members take the defaults of a new node.
    let Command::InsertNode { node, index, .. } = decode(json!({
        "type": "InsertNode",
        "node": { "name": "Group", "kind": "group" },
        "parent": { "node": parent.to_string() },
    })) else {
        panic!("expected InsertNode");
    };
    assert_eq!(index, None);
    assert_eq!(node.kind, NodeKind::Group(GroupData::new()));
    assert_eq!(node.affine(), chromavel_core::Affine::IDENTITY);
    assert!(node.visible && !node.locked);

    let mut patch = PropPatch::default();
    patch.common.opacity = Some(0.5);
    round_trip(
        &Command::SetProps {
            ids: Some(vec![a]),
            patch,
        },
        json!({ "type": "SetProps", "ids": [a.to_string()], "patch": { "opacity": 0.5 } }),
    );
    round_trip(
        &Command::DeleteNodes { ids: None },
        json!({ "type": "DeleteNodes" }),
    );
    round_trip(
        &Command::Reorder {
            ids: None,
            to: ReorderTarget::Into {
                parent: ParentRef::Node(parent),
                index: 0,
            },
        },
        json!({
            "type": "Reorder",
            "to": { "type": "Into", "parent": { "node": parent.to_string() }, "index": 0 },
        }),
    );
    round_trip(
        &Command::Reorder {
            ids: Some(vec![a]),
            to: ReorderTarget::Front,
        },
        json!({ "type": "Reorder", "ids": [a.to_string()], "to": { "type": "Front" } }),
    );
    round_trip(
        &Command::Group {
            ids: Some(vec![a]),
            name: "Group".to_owned(),
        },
        json!({ "type": "Group", "ids": [a.to_string()], "name": "Group" }),
    );
    round_trip(
        &Command::Ungroup { ids: None },
        json!({ "type": "Ungroup" }),
    );
    round_trip(
        &Command::Duplicate { ids: Some(vec![a]) },
        json!({ "type": "Duplicate", "ids": [a.to_string()] }),
    );
    // SPEC-EDT-002 section 7: the transform commands.
    round_trip(
        &Command::MoveBy { delta: [1.5, -2.0] },
        json!({ "type": "MoveBy", "delta": [1.5, -2.0] }),
    );
    round_trip(
        &Command::ResizeTo {
            size: [10.0, 20.0],
            anchor: None,
        },
        json!({ "type": "ResizeTo", "size": [10.0, 20.0] }),
    );
    round_trip(
        &Command::ResizeBy {
            scale: [-1.0, 2.0],
            anchor: Some(BoxAnchor::BottomRight),
        },
        json!({ "type": "ResizeBy", "scale": [-1.0, 2.0], "anchor": "bottomRight" }),
    );
    round_trip(
        &Command::RotateBy {
            angle: 90.0,
            center: Some([5.0, 6.0]),
        },
        json!({ "type": "RotateBy", "angle": 90.0, "center": [5.0, 6.0] }),
    );
    round_trip(
        &Command::Flip {
            axis: FlipAxis::Vertical,
        },
        json!({ "type": "Flip", "axis": "vertical" }),
    );
    round_trip(
        &Command::Align {
            alignment: Alignment::HorizontalCenter,
        },
        json!({ "type": "Align", "alignment": "horizontalCenter" }),
    );
    round_trip(
        &Command::Distribute {
            axis: DistributeAxis::Vertical,
        },
        json!({ "type": "Distribute", "axis": "vertical" }),
    );
    // SPEC-EDT-007 TR-7: an unknown alignment is rejected when decoded.
    assert!(
        serde_json::from_value::<Command>(json!({ "type": "Align", "alignment": "diagonal" }))
            .is_err()
    );
    round_trip(
        &Command::SetTransform {
            id: a,
            position: None,
            size: None,
            rotation: Some(45.0),
        },
        json!({ "type": "SetTransform", "id": a.to_string(), "rotation": 45.0 }),
    );
    for (mode, wire) in [
        (SelectMode::Replace, "Replace"),
        (SelectMode::Add, "Add"),
        (SelectMode::Toggle, "Toggle"),
        (SelectMode::Remove, "Remove"),
    ] {
        round_trip(
            &Command::Select { ids: vec![a], mode },
            json!({ "type": "Select", "ids": [a.to_string()], "mode": wire }),
        );
    }
    round_trip(
        &Command::BeginInteraction { interaction: 4 },
        json!({ "type": "BeginInteraction", "interaction": 4 }),
    );
    let mut patch = PropPatch::default();
    patch.common.opacity = Some(0.25);
    round_trip(
        &Command::UpdateInteraction {
            interaction: 4,
            ids: None,
            patch,
        },
        json!({ "type": "UpdateInteraction", "interaction": 4, "patch": { "opacity": 0.25 } }),
    );
    round_trip(
        &Command::CommitInteraction { interaction: 4 },
        json!({ "type": "CommitInteraction", "interaction": 4 }),
    );
    round_trip(
        &Command::CancelInteraction { interaction: 4 },
        json!({ "type": "CancelInteraction", "interaction": 4 }),
    );
    round_trip(&Command::Undo, json!({ "type": "Undo" }));
    round_trip(&Command::Redo, json!({ "type": "Redo" }));
}

#[test]
fn t1_view_model_queries_and_events_round_trip() {
    let a = NodeId::from_raw(1);
    round_trip(
        &Query::GetViewModel {
            model: ViewModelKind::LayerTree,
        },
        json!({ "type": "GetViewModel", "model": "LayerTree" }),
    );
    round_trip(
        &Query::GetNodeProps { id: a },
        json!({ "type": "GetNodeProps", "id": a.to_string() }),
    );
    round_trip(&Query::GetMemoryStats, json!({ "type": "GetMemoryStats" }));
    round_trip(
        &QueryResult::MemoryStats {
            history_bytes: 10,
            history_budget: 20,
            node_count: 3,
            heap_bytes: None,
        },
        json!({
            "type": "MemoryStats",
            "historyBytes": 10,
            "historyBudget": 20,
            "nodeCount": 3,
            "heapBytes": null
        }),
    );
    let row = LayerRow {
        id: a,
        parent: chromavel_core::ParentRef::Node(NodeId::from_raw(2)),
        depth: 1,
        index: 0,
        name: "Rectangle 1".to_owned(),
        kind: NodeKindTag::Shape,
        visible: true,
        locked: false,
        has_children: false,
        adjusted: false,
    };
    round_trip(
        &EngineEvent::ViewModel {
            patch: ViewModelPatch::LayerTree {
                revision: 3,
                reset: None,
                upsert: Some(vec![row]),
                remove: None,
                order: None,
            },
        },
        json!({
            "type": "ViewModel",
            "patch": {
                "model": "LayerTree",
                "revision": 3,
                "upsert": [{
                    "id": a.to_string(),
                    "parent": { "node": NodeId::from_raw(2).to_string() },
                    "depth": 1,
                    "index": 0,
                    "name": "Rectangle 1",
                    "kind": "shape",
                    "visible": true,
                    "locked": false,
                    "hasChildren": false,
                    "adjusted": false,
                }],
            },
        }),
    );
    round_trip(
        &ViewModelPatch::History {
            revision: 2,
            state: HistoryView {
                can_undo: true,
                can_redo: false,
                undo_label: Some(chromavel_core::Label::new("command.insert_node")),
                redo_label: None,
                last_step_unrecorded: false,
            },
        },
        json!({
            "model": "History",
            "revision": 2,
            "state": {
                "canUndo": true,
                "canRedo": false,
                "undoLabel": { "code": "command.insert_node" },
                "lastStepUnrecorded": false,
            },
        }),
    );
    round_trip(
        &ViewModelPatch::DocumentInfo {
            revision: 1,
            state: None,
        },
        json!({ "model": "DocumentInfo", "revision": 1, "state": null }),
    );
}

#[test]
fn t1_from_engine_variants_round_trip() {
    round_trip(
        &FromEngine::Ready {
            protocol: 1,
            info: EngineInfo::current(),
            capabilities: Capabilities { test_hooks: false },
        },
        json!({
            "kind": "ready",
            "protocol": 1,
            "info": info_wire(),
            "capabilities": { "testHooks": false },
        }),
    );
    let mut info = info_wire();
    info["type"] = json!("EngineInfo");
    round_trip(
        &FromEngine::ok(RequestId(7), QueryResult::EngineInfo(EngineInfo::current())),
        json!({ "kind": "result", "id": 7, "ok": true, "value": info }),
    );
    round_trip(
        &FromEngine::ok(
            RequestId(9),
            CommandOutcome {
                created: vec![NodeId::from_raw(0x1f)],
                fonts: Vec::new(),
                report: None,
                exported: None,
            },
        ),
        json!({
            "kind": "result",
            "id": 9,
            "ok": true,
            "value": { "type": "CommandOutcome", "created": ["0000000000000000000000000000001f"] },
        }),
    );
    round_trip(
        &FromEngine::err(
            RequestId(8),
            EngineError::new(codes::UNKNOWN_COMMAND, Severity::Error)
                .with_param("name", ErrorParam::Text("Frobnicate".to_owned()))
                .with_param("count", ErrorParam::Number(2.0))
                .with_param("retry", ErrorParam::Bool(false))
                .with_debug("detail"),
        ),
        json!({
            "kind": "result",
            "id": 8,
            "ok": false,
            "error": {
                "code": "bridge.unknown_command",
                "params": { "count": 2.0, "name": "Frobnicate", "retry": false },
                "severity": "error",
                "debug": "detail",
            },
        }),
    );
    round_trip(
        &FromEngine::notice(EngineError::new(
            codes::MALFORMED_MESSAGE,
            Severity::Warning,
        )),
        json!({
            "kind": "event",
            "event": { "type": "Notice", "notice": { "code": "bridge.malformed_message", "severity": "warning" } },
        }),
    );
    round_trip(
        &FromEngine::Fatal {
            error: EngineError::new(codes::ENGINE_PANIC, Severity::Fatal).with_debug("boom"),
        },
        json!({
            "kind": "fatal",
            "error": { "code": "engine.panic", "severity": "fatal", "debug": "boom" },
        }),
    );
}

#[test]
fn t1_every_graphics_backend_and_severity_encodes_as_specified() {
    let backends = [
        (GraphicsBackend::WebGpu, "webgpu"),
        (GraphicsBackend::WebGl2, "webgl2"),
        (GraphicsBackend::Software, "software"),
        (GraphicsBackend::None, "none"),
    ];
    for (backend, wire) in backends {
        round_trip(&backend, json!(wire));
    }
    let severities = [
        (Severity::Info, "info"),
        (Severity::Warning, "warning"),
        (Severity::Error, "error"),
        (Severity::Fatal, "fatal"),
    ];
    for (severity, wire) in severities {
        round_trip(&severity, json!(wire));
    }
}

#[test]
fn t1_result_with_mismatched_ok_field_does_not_decode() {
    let wire = json!({ "kind": "result", "id": 1, "ok": true, "error": { "code": "x", "severity": "error" } });
    assert!(serde_json::from_value::<FromEngine>(wire).is_err());
}

#[test]
fn t1_unknown_message_kind_does_not_decode() {
    let wire = json!({ "kind": "teleport", "id": 1 });
    assert!(serde_json::from_value::<ToEngine>(wire).is_err());
}

#[test]
fn t1_unknown_command_and_query_names_decode_as_unregistered() {
    let command: ToEngine = decode(
        json!({ "kind": "command", "id": 1, "command": { "type": "AlignSelection", "edge": "left" } }),
    );
    assert_eq!(
        command,
        ToEngine::Command {
            id: RequestId(1),
            command: Box::new(Command::Unregistered)
        }
    );
    let query: ToEngine =
        decode(json!({ "kind": "query", "id": 2, "query": { "type": "GetFrameStats" } }));
    assert_eq!(
        query,
        ToEngine::Query {
            id: RequestId(2),
            query: Query::Unregistered
        }
    );
}

#[test]
fn t1_session_config_fields_default_when_missing() {
    let message: ToEngine = decode(json!({ "kind": "init", "protocol": 1, "config": {} }));
    assert_eq!(
        message,
        ToEngine::Init {
            protocol: 1,
            config: SessionConfig::default()
        }
    );
}

#[test]
fn t1_init_answers_ready_with_engine_info() {
    let mut bridge = Bridge::new(Box::new(crate::session::SequentialHost::new()));
    let replies = bridge.handle(ToEngine::Init {
        protocol: PROTOCOL_VERSION,
        config: SessionConfig::default(),
    });
    assert_eq!(
        replies,
        vec![FromEngine::Ready {
            protocol: PROTOCOL_VERSION,
            info: EngineInfo::current(),
            capabilities: Capabilities { test_hooks: false },
        }]
    );
}

#[test]
fn t1_protocol_mismatch_is_fatal_and_closes_the_session() {
    let mut bridge = Bridge::new(Box::new(crate::session::SequentialHost::new()));
    let replies = bridge.handle(ToEngine::Init {
        protocol: PROTOCOL_VERSION + 1,
        config: SessionConfig::default(),
    });
    assert_eq!(replies.len(), 1);
    assert_eq!(error_code(&replies[0]), codes::PROTOCOL_MISMATCH);
    let FromEngine::Fatal { error } = &replies[0] else {
        panic!("expected fatal");
    };
    assert_eq!(error.severity, Severity::Fatal);
    let params = error.params.as_ref().unwrap();
    assert_eq!(
        params["engine"],
        ErrorParam::Number(f64::from(PROTOCOL_VERSION))
    );
    assert_eq!(
        params["client"],
        ErrorParam::Number(f64::from(PROTOCOL_VERSION + 1))
    );

    let after = bridge.handle(ToEngine::Query {
        id: RequestId(1),
        query: Query::GetEngineInfo,
    });
    assert_eq!(error_code(&after[0]), codes::SESSION_POISONED);
}

#[test]
fn t1_duplicate_init_is_malformed_and_session_continues() {
    let mut bridge = ready_bridge();
    let replies = bridge.handle(ToEngine::Init {
        protocol: PROTOCOL_VERSION,
        config: SessionConfig::default(),
    });
    assert!(matches!(replies.as_slice(), [FromEngine::Event { .. }]));
    assert_eq!(error_code(&replies[0]), codes::MALFORMED_MESSAGE);

    let info = bridge.handle(ToEngine::Query {
        id: RequestId(1),
        query: Query::GetEngineInfo,
    });
    assert_eq!(
        info,
        vec![FromEngine::ok(
            RequestId(1),
            QueryResult::EngineInfo(EngineInfo::current())
        )]
    );
}

#[test]
fn t1_get_engine_info_answers_with_the_request_id() {
    let mut bridge = ready_bridge();
    let replies = bridge.handle(ToEngine::Query {
        id: RequestId(42),
        query: Query::GetEngineInfo,
    });
    assert_eq!(
        replies,
        vec![FromEngine::ok(
            RequestId(42),
            QueryResult::EngineInfo(EngineInfo::current())
        )]
    );
}

#[test]
fn t1_unregistered_command_and_query_are_unknown() {
    let mut bridge = ready_bridge();
    let command = bridge.handle(ToEngine::Command {
        id: RequestId(1),
        command: Box::new(Command::Unregistered),
    });
    let query = bridge.handle(ToEngine::Query {
        id: RequestId(2),
        query: Query::Unregistered,
    });
    assert!(matches!(
        command.as_slice(),
        [FromEngine::Result {
            id: RequestId(1),
            ..
        }]
    ));
    assert!(matches!(
        query.as_slice(),
        [FromEngine::Result {
            id: RequestId(2),
            ..
        }]
    ));
    assert_eq!(error_code(&command[0]), codes::UNKNOWN_COMMAND);
    assert_eq!(error_code(&query[0]), codes::UNKNOWN_COMMAND);
}

#[test]
fn t1_request_before_init_is_malformed_with_its_id() {
    let mut bridge = Bridge::new(Box::new(crate::session::SequentialHost::new()));
    let replies = bridge.handle(ToEngine::Query {
        id: RequestId(5),
        query: Query::GetEngineInfo,
    });
    assert!(matches!(
        replies.as_slice(),
        [FromEngine::Result {
            id: RequestId(5),
            ..
        }]
    ));
    assert_eq!(error_code(&replies[0]), codes::MALFORMED_MESSAGE);
}

#[test]
fn t1_requests_after_dispose_are_poisoned() {
    let mut bridge = ready_bridge();
    assert!(bridge.handle(ToEngine::Dispose).is_empty());
    let replies = bridge.handle(ToEngine::Query {
        id: RequestId(9),
        query: Query::GetEngineInfo,
    });
    assert!(matches!(
        replies.as_slice(),
        [FromEngine::Result {
            id: RequestId(9),
            ..
        }]
    ));
    assert_eq!(error_code(&replies[0]), codes::SESSION_POISONED);
}

#[test]
fn t1_malformed_uses_result_with_id_or_notice_without() {
    assert!(matches!(
        Bridge::malformed(Some(RequestId(3)), "bad"),
        FromEngine::Result {
            id: RequestId(3),
            ..
        }
    ));
    assert!(matches!(
        Bridge::malformed(None, "bad"),
        FromEngine::Event { .. }
    ));
}

#[cfg(not(feature = "test-hooks"))]
#[test]
fn t1_debug_panic_does_not_exist_without_test_hooks() {
    let query: Query = decode(json!({ "type": "DebugPanic" }));
    assert_eq!(query, Query::Unregistered);
}

#[cfg(feature = "test-hooks")]
mod test_hooks {
    use super::*;

    fn debug_bridge() -> Bridge {
        let mut bridge = Bridge::new(Box::new(crate::session::SequentialHost::new()));
        let replies = bridge.handle(ToEngine::Init {
            protocol: PROTOCOL_VERSION,
            config: SessionConfig {
                debug: true,
                ..SessionConfig::default()
            },
        });
        let [FromEngine::Ready { capabilities, .. }] = replies.as_slice() else {
            panic!("expected ready");
        };
        assert!(capabilities.test_hooks);
        bridge
    }

    #[test]
    #[should_panic(expected = "DebugPanic requested")]
    fn t5_debug_panic_panics_in_a_debug_session() {
        debug_bridge().handle(ToEngine::Query {
            id: RequestId(1),
            query: Query::DebugPanic,
        });
    }

    #[test]
    fn t5_debug_panic_is_unknown_outside_a_debug_session() {
        let mut bridge = ready_bridge();
        let replies = bridge.handle(ToEngine::Query {
            id: RequestId(1),
            query: Query::DebugPanic,
        });
        assert_eq!(error_code(&replies[0]), codes::UNKNOWN_COMMAND);
    }
}

#[test]
fn t1_a_command_reaches_the_session_and_answers_with_its_outcome() {
    let mut bridge = ready_bridge();
    let replies = bridge.handle(ToEngine::Command {
        id: RequestId(5),
        command: Box::new(new_document(None)),
    });
    let artboard =
        bridge
            .session()
            .unwrap()
            .document()
            .unwrap()
            .children(chromavel_core::ParentRef::Page(
                bridge.session().unwrap().document().unwrap().pages()[0],
            ))[0];
    // The view-model patches of `NewDocument` come first, then the result (FR-4).
    let (result, events) = replies.split_last().unwrap();
    assert_eq!(events.len(), 11);
    assert!(events.iter().all(|reply| matches!(
        reply,
        FromEngine::Event {
            event: EngineEvent::ViewModel { .. }
        }
    )));
    assert_eq!(
        result,
        &FromEngine::ok(
            RequestId(5),
            CommandOutcome {
                created: vec![artboard],
                fonts: Vec::new(),
                report: None,
                exported: None,
            }
        )
    );

    let failed = bridge.handle(ToEngine::Command {
        id: RequestId(6),
        command: Box::new(Command::NewDocument {
            name: String::new(),
            page_name: String::new(),
            artboard_name: String::new(),
            artboard_size: [0.0, 0.0],
            background: None,
        }),
    });
    assert_eq!(error_code(&failed[0]), "op.invalid_value");
}

#[test]
fn t1_host_requests_and_replies_round_trip() {
    round_trip(
        &ToEngine::HostReply {
            id: HostRequestId(3),
            reply: HostReply::Failed {
                error: EngineError::new(codes::ASSET_MISSING, Severity::Warning),
            },
        },
        json!({
            "kind": "host_reply", "id": 3,
            "reply": { "type": "Failed", "error": { "code": "asset.missing", "severity": "warning" } }
        }),
    );
    round_trip(
        &FromEngine::HostRequest {
            id: HostRequestId(4),
            request: HostRequest::Job {
                job: Job::ImportAsset {
                    bytes: vec![1, 2],
                    max_dimension: 8192,
                },
            },
        },
        json!({
            "kind": "host_request", "id": 4,
            "request": { "type": "Job", "job": { "type": "ImportAsset", "bytes": [1, 2], "maxDimension": 8192 } }
        }),
    );
    round_trip(
        &Command::ImportImage {
            bytes: vec![9],
            name: "a.png".to_owned(),
            target: None,
            at: Some([1.0, 2.0]),
            canvas: None,
        },
        json!({ "type": "ImportImage", "bytes": [9], "name": "a.png", "at": [1.0, 2.0] }),
    );
}

#[test]
fn an_import_through_the_bridge_answers_after_the_host_reply() {
    let mut bridge = ready_bridge();
    bridge.handle(ToEngine::Command {
        id: RequestId(1),
        command: Box::new(new_document(None)),
    });
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbaImage::from_pixel(4, 2, image::Rgba([1, 2, 3, 255]))
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    let replies = bridge.handle(ToEngine::Command {
        id: RequestId(2),
        command: Box::new(Command::ImportImage {
            bytes: png.into_inner(),
            name: "dot.png".to_owned(),
            target: None,
            at: None,
            canvas: None,
        }),
    });
    // No result yet: one host request.
    let [FromEngine::HostRequest { id, request }] = replies.as_slice() else {
        panic!("expected one host request: {replies:?}");
    };
    let mut store = crate::assets::MemoryStore::new();
    let reply = crate::jobs::run(
        request.clone(),
        &mut store,
        &chromavel_imaging::Limits::default(),
    );
    let replies = bridge.handle(ToEngine::HostReply { id: *id, reply });
    let (result, events) = replies.split_last().unwrap();
    assert!(!events.is_empty());
    let FromEngine::Result {
        id,
        outcome:
            Outcome::Ok {
                value: ResultValue::Command(outcome),
                ..
            },
    } = result
    else {
        panic!("expected the import's result: {result:?}");
    };
    assert_eq!((*id, outcome.created.len()), (RequestId(2), 1));
}

#[test]
fn set_pasteboard_round_trips_and_host_calls_get_the_session_replies() {
    // SPEC-EDT-001 section 5 (T-0172): the theme's pasteboard, and the bridge's
    // session calls for attaching a renderer and drawing frames.
    round_trip(
        &Command::SetPasteboard {
            color: Color::new(0.25, 0.5, 1.0, 1.0),
        },
        json!({ "type": "SetPasteboard", "color": [0.25, 0.5, 1.0, 1.0] }),
    );

    let mut waiting = Bridge::new(Box::new(crate::session::SequentialHost::new()));
    assert!(
        waiting.with_session(|_| ()).is_none(),
        "no session before init"
    );

    let mut bridge = ready_bridge();
    let (value, replies) = bridge
        .with_session(|session| {
            session
                .dispatch(new_document(None))
                .map(|outcome| outcome.created.len())
        })
        .expect("a session after init");
    assert_eq!(value.ok(), Some(1));
    // The command's view models are sent with the call's replies.
    assert!(!replies.is_empty());
    assert!(replies.iter().all(|reply| matches!(
        reply,
        FromEngine::Event {
            event: EngineEvent::ViewModel { .. }
        }
    )));

    bridge.handle(ToEngine::Dispose);
    assert!(
        bridge.with_session(|_| ()).is_none(),
        "no session after dispose"
    );
}

#[test]
fn spec_edt_007_arrange_state_on_the_wire() {
    let state = ArrangeState {
        align: None,
        distribute: Some(codes::SELECTION_TOO_FEW.to_owned()),
    };
    assert_eq!(
        serde_json::to_value(&state).unwrap(),
        json!({ "distribute": "selection.too_few" })
    );
    // A `Selection` state without `arrange` decodes with both available.
    let decoded: SelectionState =
        serde_json::from_value(json!({ "ids": [], "bounds": null })).unwrap();
    assert_eq!(decoded.arrange, ArrangeState::default());
}

/// SPEC-EDT-008 T-10: the clipboard's messages on the wire.
#[test]
fn spec_edt_008_clipboard_messages_on_the_wire() {
    let a = NodeId::from_raw(0xa);
    round_trip(
        &Query::SerializeSelection,
        json!({ "type": "SerializeSelection" }),
    );
    round_trip(
        &QueryResult::Fragment {
            bytes: vec![123, 125],
            ids: vec![a],
            text: "Rectangle 1".to_owned(),
        },
        json!({ "type": "Fragment", "bytes": [123, 125], "ids": [a.to_string()], "text": "Rectangle 1" }),
    );
    round_trip(
        &Command::Paste {
            content: PasteContent::Fragment { bytes: vec![1, 2] },
            placement: PastePlacement::Auto,
        },
        json!({
            "type": "Paste",
            "content": { "type": "Fragment", "bytes": [1, 2] },
            "placement": { "type": "Auto" }
        }),
    );
    round_trip(
        &Command::Paste {
            content: PasteContent::Text {
                text: "Hello".to_owned(),
            },
            placement: PastePlacement::At {
                canvas: [10.0, 20.5],
            },
        },
        json!({
            "type": "Paste",
            "content": { "type": "Text", "text": "Hello" },
            "placement": { "type": "At", "canvas": [10.0, 20.5] }
        }),
    );
    round_trip(
        &Command::Paste {
            content: PasteContent::Text {
                text: String::new(),
            },
            placement: PastePlacement::InPlace,
        },
        json!({
            "type": "Paste",
            "content": { "type": "Text", "text": "" },
            "placement": { "type": "InPlace" }
        }),
    );
    // TR-7: an unknown placement or content is rejected when decoded.
    for wire in [
        json!({ "type": "Paste", "content": { "type": "Text", "text": "" }, "placement": { "type": "Beside" } }),
        json!({ "type": "Paste", "content": { "type": "Html", "html": "" }, "placement": { "type": "Auto" } }),
    ] {
        assert!(serde_json::from_value::<Command>(wire).is_err());
    }
    round_trip(
        &Query::GetContextTarget { canvas: None },
        json!({ "type": "GetContextTarget" }),
    );
    round_trip(
        &Query::GetContextTarget {
            canvas: Some([4.0, 5.0]),
        },
        json!({ "type": "GetContextTarget", "canvas": [4.0, 5.0] }),
    );
    round_trip(
        &QueryResult::ContextTarget {
            select: Some(vec![a]),
            anchor: [4.0, 5.0],
        },
        json!({ "type": "ContextTarget", "select": [a.to_string()], "anchor": [4.0, 5.0] }),
    );
    round_trip(
        &QueryResult::ContextTarget {
            select: None,
            anchor: [0.0, 0.0],
        },
        json!({ "type": "ContextTarget", "anchor": [0.0, 0.0] }),
    );
    let hash = chromavel_core::AssetHash::from_bytes([7; 32]);
    round_trip(
        &HostRequest::Job {
            job: Job::CheckAssets { hashes: vec![hash] },
        },
        json!({ "type": "Job", "job": { "type": "CheckAssets", "hashes": [hash.to_string()] } }),
    );
    round_trip(
        &HostReply::AssetsChecked {
            present: vec![hash],
        },
        json!({ "type": "AssetsChecked", "present": [hash.to_string()] }),
    );
}

#[test]
fn spec_exp_001_export_messages_on_the_wire() {
    let artboard = chromavel_core::NodeId::from_raw(0x2a);
    let mut options = std::collections::BTreeMap::new();
    options.insert(
        "chromavel.export.jpeg.quality".to_owned(),
        ParamValue::Number(80.0),
    );
    let request = ExportRequest {
        target: ExportTarget::Artboard { id: artboard },
        scale: 2.0,
        format: "chromavel.export.jpeg".to_owned(),
        options: options.clone(),
    };
    let request_wire = json!({
        "target": { "type": "Artboard", "id": artboard.to_string() },
        "scale": 2.0,
        "format": "chromavel.export.jpeg",
        "options": { "chromavel.export.jpeg.quality": 80.0 }
    });
    round_trip(
        &Command::Export {
            request: request.clone(),
        },
        json!({ "type": "Export", "request": request_wire }),
    );
    round_trip(
        &Command::CancelTask { task: 7 },
        json!({ "type": "CancelTask", "task": 7 }),
    );
    // Without options, the field is absent.
    round_trip(
        &ExportRequest {
            options: std::collections::BTreeMap::new(),
            ..request.clone()
        },
        json!({
            "target": { "type": "Artboard", "id": artboard.to_string() },
            "scale": 2.0,
            "format": "chromavel.export.jpeg"
        }),
    );
    round_trip(
        &CommandOutcome {
            exported: Some(Exported {
                bytes: vec![0xff, 0xd8],
                media_type: "image/jpeg".to_owned(),
                extension: "jpg".to_owned(),
                size: [20, 10],
                warnings: vec![
                    EngineError::new(codes::EXPORT_MISSING_FONTS, Severity::Warning)
                        .with_param("count", ErrorParam::Number(1.0)),
                ],
            }),
            ..CommandOutcome::default()
        },
        json!({
            "type": "CommandOutcome",
            "created": [],
            "exported": {
                "bytes": [255, 216],
                "mediaType": "image/jpeg",
                "extension": "jpg",
                "size": [20, 10],
                "warnings": [{
                    "code": "export.missing_fonts",
                    "params": { "count": 1.0 },
                    "severity": "warning"
                }]
            }
        }),
    );
    round_trip(
        &EngineEvent::Progress {
            task: 7,
            fraction: 0.35,
            stage: TaskStage::Render,
        },
        json!({ "type": "Progress", "task": 7, "fraction": 0.35, "stage": "render" }),
    );
    round_trip(
        &HostRequest::Job {
            job: Job::EncodeImage {
                width: 1,
                height: 1,
                pixels: vec![1, 2, 3, 4],
                format: "chromavel.export.jpeg".to_owned(),
                options,
            },
        },
        json!({
            "type": "Job",
            "job": {
                "type": "EncodeImage", "width": 1, "height": 1, "pixels": [1, 2, 3, 4],
                "format": "chromavel.export.jpeg",
                "options": { "chromavel.export.jpeg.quality": 80.0 }
            }
        }),
    );
    round_trip(
        &HostReply::Encoded { bytes: vec![5] },
        json!({ "type": "Encoded", "bytes": [5] }),
    );
}

/// SPEC-EDT-011 T-19: the layout aids' messages on the wire.
#[test]
fn spec_edt_011_layout_aid_messages_on_the_wire() {
    use chromavel_core::{GuideAxis, GuideId};
    let a = GuideId::from_raw(0xa);
    round_trip(
        &Command::SetViewOptions {
            options: ViewOptionsPatch {
                rulers: Some(true),
                unit: Some(Unit::Mm),
                grid_spacing: Some(8.0),
                guides_locked: Some(false),
                ..ViewOptionsPatch::default()
            },
        },
        json!({
            "type": "SetViewOptions",
            "options": { "rulers": true, "unit": "mm", "gridSpacing": 8.0, "guidesLocked": false }
        }),
    );
    // An unknown option is malformed, not ignored.
    assert!(
        serde_json::from_value::<Command>(
            json!({ "type": "SetViewOptions", "options": { "ruler": true } })
        )
        .is_err()
    );
    round_trip(
        &Command::AddGuide {
            axis: GuideAxis::Vertical,
            position: None,
        },
        json!({ "type": "AddGuide", "axis": "vertical" }),
    );
    round_trip(
        &Command::AddGuide {
            axis: GuideAxis::Horizontal,
            position: Some(-2.5),
        },
        json!({ "type": "AddGuide", "axis": "horizontal", "position": -2.5 }),
    );
    round_trip(
        &Command::SetGuide {
            id: a,
            position: 3.0,
        },
        json!({ "type": "SetGuide", "id": a.to_string(), "position": 3.0 }),
    );
    round_trip(
        &Command::RemoveGuides { ids: vec![a] },
        json!({ "type": "RemoveGuides", "ids": [a.to_string()] }),
    );
    round_trip(&Command::ClearGuides, json!({ "type": "ClearGuides" }));
    for model in ["Guides", "ViewOptions", "Rulers"] {
        let kind: ViewModelKind = decode(json!(model));
        assert_eq!(encode(&kind), json!(model));
    }
    round_trip(
        &ViewModelPatch::Guides {
            revision: 2,
            state: GuidesState {
                guides: vec![GuideInfo {
                    id: a,
                    axis: GuideAxis::Horizontal,
                    position: 1.5,
                }],
            },
        },
        json!({
            "model": "Guides",
            "revision": 2,
            "state": { "guides": [{ "id": a.to_string(), "axis": "horizontal", "position": 1.5 }] }
        }),
    );
    round_trip(
        &ViewModelPatch::ViewOptions {
            revision: 1,
            state: ViewOptionsState::default(),
        },
        json!({
            "model": "ViewOptions",
            "revision": 1,
            "state": {
                "options": {
                    "rulers": false, "unit": "px", "grid": false, "gridSpacing": 10.0,
                    "gridMajor": 10, "pixelGrid": true, "guides": true, "guidesLocked": false,
                    "snapping": true, "snapGuides": true, "snapGrid": true, "snapObjects": true
                },
                "unitSize": 1.0
            }
        }),
    );
    let scale = RulerScale {
        first: -26.0,
        spacing: 100.0,
        first_value: -50.0,
        step: 50.0,
        divisions: 5,
        selection: Some([94.0, 294.0]),
    };
    round_trip(
        &ViewModelPatch::Rulers {
            revision: 3,
            state: Some(RulersState {
                unit: Unit::Px,
                decimals: 0,
                horizontal: scale,
                vertical: RulerScale {
                    selection: None,
                    ..scale
                },
            }),
        },
        json!({
            "model": "Rulers",
            "revision": 3,
            "state": {
                "unit": "px",
                "decimals": 0,
                "horizontal": {
                    "first": -26.0, "spacing": 100.0, "firstValue": -50.0, "step": 50.0,
                    "divisions": 5, "selection": [94.0, 294.0]
                },
                "vertical": {
                    "first": -26.0, "spacing": 100.0, "firstValue": -50.0, "step": 50.0,
                    "divisions": 5
                }
            }
        }),
    );
    round_trip(
        &ViewModelPatch::Rulers {
            revision: 4,
            state: None,
        },
        json!({ "model": "Rulers", "revision": 4, "state": null }),
    );
    for unit in ["px", "mm", "cm", "in", "pt"] {
        let decoded: Unit = decode(json!(unit));
        assert_eq!(encode(&decoded), json!(unit));
    }
}

#[test]
fn the_page_messages_of_spec_edt_012() {
    use chromavel_core::PageId;
    let (page, artboard) = (PageId::from_raw(0xa), NodeId::from_raw(0xb));
    round_trip(
        &Command::SetActivePage { page },
        json!({ "type": "SetActivePage", "page": page.to_string() }),
    );
    round_trip(
        &Command::AddPage {
            name: "Page".to_owned(),
            artboard_name: "Artboard".to_owned(),
        },
        json!({ "type": "AddPage", "name": "Page", "artboardName": "Artboard" }),
    );
    round_trip(
        &Command::DuplicatePage {
            page: Some(page),
            name: "Copy".to_owned(),
        },
        json!({ "type": "DuplicatePage", "page": page.to_string(), "name": "Copy" }),
    );
    round_trip(
        &Command::RenamePage {
            page: None,
            name: "Cover".to_owned(),
        },
        json!({ "type": "RenamePage", "name": "Cover" }),
    );
    round_trip(
        &Command::DeletePage { page: None },
        json!({ "type": "DeletePage" }),
    );
    round_trip(
        &Command::ReorderPage {
            page: Some(page),
            index: 2,
        },
        json!({ "type": "ReorderPage", "page": page.to_string(), "index": 2 }),
    );
    let mut state = PagesState {
        pages: vec![PageRow {
            id: page,
            name: "Cover".to_owned(),
            artboards: 1,
        }],
        active: page,
        current_artboard: Some(artboard),
    };
    let rows = json!([{ "id": page.to_string(), "name": "Cover", "artboards": 1 }]);
    round_trip(
        &ViewModelPatch::Pages {
            revision: 2,
            state: Some(state.clone()),
        },
        json!({
            "model": "Pages",
            "revision": 2,
            "state": {
                "pages": rows,
                "active": page.to_string(),
                "currentArtboard": artboard.to_string(),
            }
        }),
    );
    state.current_artboard = None;
    round_trip(&state, json!({ "pages": rows, "active": page.to_string() }));
    round_trip(
        &ViewModelPatch::Pages {
            revision: 3,
            state: None,
        },
        json!({ "model": "Pages", "revision": 3, "state": null }),
    );
    round_trip(
        &Command::AddArtboard {
            name: "Artboard".to_owned(),
            size: [1080.0, 1920.0],
        },
        json!({ "type": "AddArtboard", "name": "Artboard", "size": [1080.0, 1920.0] }),
    );
    round_trip(
        &Command::GoToArtboard {
            direction: Direction::Previous,
        },
        json!({ "type": "GoToArtboard", "direction": "Previous" }),
    );
    round_trip(
        &ViewModelPatch::ArtboardLabels {
            revision: 4,
            state: ArtboardLabelsState {
                labels: vec![ArtboardLabel {
                    id: artboard,
                    name: "Cover".to_owned(),
                    zone: [10.0, 20.5, 240.0, 20.0],
                    selected: true,
                    locked: false,
                }],
            },
        },
        json!({
            "model": "ArtboardLabels",
            "revision": 4,
            "state": { "labels": [{
                "id": artboard.to_string(),
                "name": "Cover",
                "zone": [10.0, 20.5, 240.0, 20.0],
                "selected": true,
                "locked": false,
            }] }
        }),
    );
}
