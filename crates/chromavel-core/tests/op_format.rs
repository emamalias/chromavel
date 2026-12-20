//! SPEC-COL-001 T-2: the serialized form of every op kind, compared against
//! the committed snapshot of op format version 1 (`op-format-v1.json`), and
//! read back unchanged. A change to the snapshot is a change to the op
//! format: it needs a version bump or an additive, defaulted member.

use chromavel_core::{
    ActorId, AdjustmentId, AdjustmentInstance, Affine, ArtboardData, ArtboardPatch, AssetHash,
    AssetRef, Color, CommonPatch, DocumentPatch, GroupData, Guide, GuideAxis, GuideId, GuidePatch,
    ImageData, ImagePatch, KindPatch, Label, LineCap, Node, NodeId, NodeKind, OP_FORMAT_VERSION,
    Op, Origin, OriginKind, Page, PageId, PagePatch, Paint, ParentRef, PropPatch, Revision,
    SessionId, ShapeData, ShapeGeometry, ShapePatch, Size, Stroke, TaskId, TextAlign, TextBoxMode,
    TextData, TextStyle, Transaction, TransactionId, UnknownKind, Value,
};

const SNAPSHOT: &str = include_str!("op-format-v1.json");

#[allow(clippy::expect_used, reason = "the IDs are fixed and valid")]
fn id(text: &str) -> AdjustmentId {
    AdjustmentId::new(text).expect("valid ID")
}

fn node(raw: u128) -> NodeId {
    NodeId::from_raw(raw)
}

fn page(raw: u128) -> PageId {
    PageId::from_raw(raw)
}

/// One op of every kind, with most optional members present.
fn every_op() -> Vec<Op> {
    let hash = AssetHash::from_bytes([0xab; 32]);
    let red = Paint::Solid(Color::new(1.0, 0.0, 0.0, 1.0));
    let artboard = Node::new(
        node(0x10),
        ParentRef::Page(page(1)),
        "Post",
        NodeKind::Artboard(ArtboardData::new(Size::new(1080.0, 1080.0)).with_background(None)),
    );
    let shape = Node::new(
        node(0x11),
        ParentRef::Node(node(0x10)),
        "Banner",
        NodeKind::Shape(
            ShapeData::new(
                ShapeGeometry::Rectangle {
                    corner_radii: [24.0, 24.0, 0.0, 0.0],
                },
                Size::new(900.0, 200.0),
            )
            .with_fill(Some(red.clone()))
            .with_stroke(Some(Stroke::new(red.clone(), 2.0).with_cap(LineCap::Round))),
        ),
    )
    .with_transform(Affine::translate((90.0, 760.0)))
    .with_opacity(0.5)
    .with_locked(true);
    let text = Node::new(
        node(0x12),
        ParentRef::Page(page(2)),
        "Headline",
        NodeKind::Text(
            TextData::new("Summer sale", TextStyle::new("Inter").with_weight(700))
                .with_box_mode(TextBoxMode::FixedWidth { width: 820.0 })
                .with_align(TextAlign::Center),
        ),
    )
    .with_visible(false)
    .with_extensions([("com.example.notes".to_owned(), Value::from("draft"))].into());
    let mut inserted_page = Page::new(page(2), "Page 2");
    inserted_page = inserted_page.with_unknown_members(
        [(
            "future_member".to_owned(),
            serde_json::json!({ "kept": true }),
        )]
        .into(),
    );
    vec![
        Op::SetProps {
            id: node(0x11),
            patch: PropPatch {
                common: CommonPatch {
                    name: Some("Banner 2".into()),
                    transform: Some(Affine::IDENTITY),
                    opacity: Some(1.0),
                    ..CommonPatch::default()
                },
                kind: Some(KindPatch::Shape(ShapePatch {
                    fill: Some(None),
                    stroke: Some(Some(Stroke::new(red, 4.0))),
                    ..ShapePatch::default()
                })),
                extensions: vec![
                    ("com.example.a".into(), Some(Value::Null)),
                    ("com.example.b".into(), None),
                ],
            },
        },
        Op::SetProps {
            id: node(0x12),
            patch: PropPatch {
                kind: Some(KindPatch::Image(ImagePatch {
                    adjustments: Some(vec![
                        AdjustmentInstance::new(id("chromavel.test.invert"))
                            .with_params([("amount".to_owned(), Value::from(0.5))].into()),
                        AdjustmentInstance::new(id("org.example.future")).with_enabled(false),
                    ]),
                    ..ImagePatch::default()
                })),
                ..PropPatch::default()
            },
        },
        Op::SetProps {
            id: node(0x10),
            patch: PropPatch {
                kind: Some(KindPatch::Artboard(ArtboardPatch {
                    clip_content: Some(false),
                    ..ArtboardPatch::default()
                })),
                ..PropPatch::default()
            },
        },
        Op::InsertSubtree {
            nodes: vec![artboard, shape],
            root: node(0x10),
            parent: ParentRef::Page(page(1)),
            index: 0,
        },
        Op::RemoveNode { id: node(0x11) },
        Op::MoveNode {
            id: node(0x11),
            parent: ParentRef::Node(node(0x10)),
            index: 2,
        },
        Op::EditText {
            id: node(0x12),
            range: 0..6,
            insert: "Winter".into(),
        },
        Op::SetPageProps {
            id: page(1),
            patch: PagePatch {
                name: Some("Cover".into()),
                extensions: vec![],
            },
        },
        Op::InsertPage {
            page: inserted_page,
            nodes: vec![
                text,
                Node::new(
                    node(0x13),
                    ParentRef::Page(page(2)),
                    "Photo",
                    NodeKind::Image(ImageData::new(hash, Size::new(4032.0, 3024.0))),
                ),
                Node::new(
                    node(0x14),
                    ParentRef::Page(page(2)),
                    "From the future",
                    NodeKind::Unknown(UnknownKind::new(
                        "com.example.sticker",
                        [("emoji".to_owned(), Value::from("sun"))].into(),
                    )),
                ),
                Node::new(
                    node(0x15),
                    ParentRef::Page(page(2)),
                    "Group",
                    NodeKind::Group(GroupData::new()),
                ),
            ],
            index: 1,
        },
        Op::RemovePage { id: page(2) },
        Op::MovePage {
            id: page(1),
            index: 0,
        },
        Op::SetDocumentProps {
            patch: DocumentPatch {
                name: Some("Summer sale".into()),
                dpi: Some(300.0),
                extensions: vec![("com.example.c".into(), Some(serde_json::json!([1, 2])))],
            },
        },
        Op::AddAsset {
            asset: AssetRef::new(hash, "image/jpeg", 2_481_930),
        },
        Op::RemoveAsset { hash },
        Op::InsertGuide {
            page: page(1),
            guide: Guide::new(GuideId::from_raw(0x20), GuideAxis::Horizontal, 120.0),
            index: 0,
        },
        Op::SetGuideProps {
            page: page(1),
            id: GuideId::from_raw(0x20),
            patch: GuidePatch {
                position: Some(640.5),
            },
        },
        Op::RemoveGuide {
            page: page(1),
            id: GuideId::from_raw(0x20),
        },
    ]
}

fn transaction() -> Transaction {
    Transaction {
        id: TransactionId::from_raw(0x0f3c_9a1e_5b7d_4c2a_9e8f_7a6b_5c4d_3e2f),
        origin: Origin {
            actor: ActorId::from_raw(0xa),
            session: SessionId::from_raw(0xb),
            kind: OriginKind::AiTask(TaskId::from_raw(0xc)),
        },
        base_revision: Revision(41),
        ops: every_op(),
        label: Label {
            code: "transform.move".into(),
            params: [("count".to_owned(), Value::from(2))].into(),
        },
        undoable: true,
    }
}

#[test]
fn t2_every_op_kind_matches_the_version_1_snapshot() {
    let ops = every_op();
    let kinds: std::collections::HashSet<_> = ops.iter().map(std::mem::discriminant).collect();
    assert_eq!(kinds.len(), 15, "one op of every kind");

    let written = serde_json::to_string_pretty(&transaction()).expect("serializable") + "\n";
    assert!(
        written == SNAPSHOT,
        "the op format changed; the new form is:\n{written}"
    );
    let read: Transaction = serde_json::from_str(SNAPSHOT).expect("the snapshot reads");
    assert_eq!(read, transaction());
}

#[test]
fn other_format_versions_are_rejected() {
    let mut value: serde_json::Value = serde_json::from_str(SNAPSHOT).expect("valid JSON");
    assert_eq!(value["format"], OP_FORMAT_VERSION);
    value["format"] = 2.into();
    let error = serde_json::from_value::<Transaction>(value).expect_err("version 2");
    assert!(
        error
            .to_string()
            .contains("unsupported op format version 2")
    );
}

#[test]
fn malformed_ops_are_errors() {
    let bad = [
        r#"{ "type": "teleport_node", "id": "00000000000000000000000000000001" }"#,
        r#"{ "type": "remove_node", "id": "1" }"#,
        r#"{ "type": "remove_node", "id": "00000000000000000000000000000001", "extra": 1 }"#,
        r#"{ "type": "set_props", "id": "00000000000000000000000000000001", "patch": { "fill": null } }"#,
        r#"{ "type": "set_props", "id": "00000000000000000000000000000001", "patch": { "kind": "text", "size": [1, 1] } }"#,
        r#"{ "type": "set_props", "id": "00000000000000000000000000000001", "patch": { "kind": "shape", "adjustments": [] } }"#,
        r#"{ "type": "set_props", "id": "00000000000000000000000000000001", "patch": { "adjustments": [] } }"#,
        r#"{ "type": "set_props", "id": "00000000000000000000000000000001", "patch": { "kind": "image", "adjustments": [{ "id": "nodot" }] } }"#,
        r#"{ "type": "edit_text", "id": "00000000000000000000000000000001", "range": [0], "insert": "" }"#,
        r#"{ "type": "remove_asset", "hash": "AB" }"#,
    ];
    for json in bad {
        assert!(
            serde_json::from_str::<Op>(json).is_err(),
            "accepted: {json}"
        );
    }
}

/// Every member name in `value`, recursively.
fn member_names(value: &serde_json::Value, out: &mut Vec<String>) {
    match value {
        serde_json::Value::Object(map) => {
            for (key, member) in map {
                out.push(key.clone());
                member_names(member, out);
            }
        }
        serde_json::Value::Array(items) => items.iter().for_each(|item| member_names(item, out)),
        _ => {}
    }
}

// SPEC-COL-001 T-4: every op kind targets by ID; a position among siblings
// always comes with the ID of what it positions.
#[test]
fn t4_every_op_targets_by_id() {
    let value: serde_json::Value = serde_json::from_str(SNAPSHOT).expect("valid JSON");
    let ops = value["ops"].as_array().expect("ops");
    for op in ops {
        let kind = op["type"].as_str().expect("type");
        let has = |member: &str| op.get(member).is_some();
        let targeted = has("id") || has("root") || has("hash") || has("asset") || has("page");
        assert!(
            targeted || kind == "set_document_props",
            "{kind} has no ID target"
        );
        if has("index") {
            assert!(
                has("id") || has("root") || has("page"),
                "{kind}: index without ID"
            );
        }
    }
    let kinds: std::collections::BTreeSet<&str> =
        ops.iter().filter_map(|op| op["type"].as_str()).collect();
    let all: std::collections::BTreeSet<&str> = chromavel_core::OP_TYPES.into_iter().collect();
    assert_eq!(kinds, all, "the snapshot covers every op kind");
}

// SPEC-COL-001 T-9 (ops): no editor state is part of any op.
#[test]
fn t9_ops_carry_no_editor_state() {
    let value: serde_json::Value = serde_json::from_str(SNAPSHOT).expect("valid JSON");
    let mut names = Vec::new();
    member_names(&value, &mut names);
    for editor_state in [
        "selection",
        "viewport",
        "active_tool",
        "tool",
        "caret",
        "entered_group",
    ] {
        assert!(
            !names.iter().any(|name| name == editor_state),
            "{editor_state}"
        );
    }
}
