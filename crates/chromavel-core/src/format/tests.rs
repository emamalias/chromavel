//! SPEC-ENG-004 T-1, T-2 and T-3, and reading problems (section 9).

use proptest::prelude::*;
use serde_json::json;

use super::*;
use crate::adjust::{AdjustmentId, AdjustmentInstance, MAX_ADJUSTMENTS};
use crate::arb::{cases, document};
use crate::asset::ImageMeta;
use crate::geometry::{Affine, Size};
use crate::guide::GuideAxis;
use crate::id::SequentialIds;
use crate::node::TextBoxMode;
use crate::node::{
    ArtboardData, BlendMode, GroupData, ImageData, ShapeData, TextAlign, TextData, TextStyle,
    UnknownKind,
};
use crate::paint::{LineCap, LineJoin};

const HASH: &str = "3f2a00000000000000000000000000000000000000000000000000000000c1c1";

fn id(raw: u128) -> String {
    format!("{raw:032x}")
}

fn read(value: Value) -> Result<Decoded, DecodeError> {
    document_from_value(value, &Limits::default())
}

fn write(doc: &Document) -> Value {
    document_to_value(doc).expect("encodable")
}

/// Through bytes, as a file would be.
fn round_trip(doc: &Document) -> Decoded {
    let text = serde_json::to_string(&write(doc)).expect("serializable");
    read(serde_json::from_str(&text).expect("parses")).expect("reads back")
}

/// Every MVP node kind with non-default values for every property.
fn every_kind() -> Document {
    let mut ids = SequentialIds::new();
    let mut doc = Document::new(&mut ids, "Summer sale", "Page 1");
    doc.set_dpi(300.0);
    let page = doc.pages()[0];
    let hash: AssetHash = HASH.parse().expect("hash");
    doc.push_asset(
        AssetRef::new(hash, "image/jpeg", 2_481_930)
            .with_name("beach.jpg")
            .with_image(ImageMeta {
                width: 4032,
                height: 3024,
                has_alpha: false,
                orientation: 6,
                has_color_profile: true,
            }),
    );
    let artboard = NodeId::generate(&mut ids);
    doc.push_node(
        Node::new(
            artboard,
            ParentRef::Page(page),
            "Post",
            NodeKind::Artboard(
                ArtboardData::new(Size::new(1080.0, 1080.0))
                    .with_background(Some(Paint::Solid(Color::new(0.1, 0.2, 0.3, 0.4))))
                    .with_clip_content(false),
            ),
        )
        .with_transform(Affine::translate((10.0, -20.5))),
    );
    let group = NodeId::generate(&mut ids);
    doc.push_node(
        Node::new(
            group,
            ParentRef::Node(artboard),
            "Group",
            NodeKind::Group(GroupData::new()),
        )
        .with_opacity(0.5)
        .with_blend_mode(BlendMode::Normal)
        .with_visible(false)
        .with_locked(true),
    );
    doc.push_node(Node::new(
        NodeId::generate(&mut ids),
        ParentRef::Node(group),
        "beach",
        NodeKind::Image(
            ImageData::new(hash, Size::new(1080.0, 810.0)).with_adjustments(vec![
                AdjustmentInstance::new(AdjustmentId::new("chromavel.test.invert").unwrap())
                    .with_params([("amount".to_owned(), json!(0.5))].into()),
                AdjustmentInstance::new(AdjustmentId::new("org.example.later").unwrap())
                    .with_enabled(false),
            ]),
        ),
    ));
    for geometry in [
        ShapeGeometry::Rectangle {
            corner_radii: [24.0, 0.0, 1.5, 3.0],
        },
        ShapeGeometry::Ellipse,
        ShapeGeometry::Line,
        ShapeGeometry::Polygon { sides: 7 },
        ShapeGeometry::Star {
            points: 5,
            inner_ratio: 0.4,
        },
    ] {
        doc.push_node(Node::new(
            NodeId::generate(&mut ids),
            ParentRef::Node(artboard),
            "Shape",
            NodeKind::Shape(
                ShapeData::new(geometry, Size::new(900.0, 200.0))
                    .with_fill(Some(Paint::Solid(Color::new(0.1, 0.2, 0.6, 1.0))))
                    .with_stroke(Some(
                        Stroke::new(Paint::Solid(Color::BLACK), 3.0)
                            .with_cap(LineCap::Round)
                            .with_join(LineJoin::Bevel)
                            .with_miter_limit(2.0),
                    )),
            ),
        ));
    }
    doc.push_node(
        Node::new(
            NodeId::generate(&mut ids),
            ParentRef::Node(artboard),
            "Headline",
            NodeKind::Text(
                TextData::new(
                    "Summer sale\nnaïve ﬁ e\u{301}",
                    TextStyle::new("Inter")
                        .with_weight(700)
                        .with_italic(true)
                        .with_size(96.0)
                        .with_fill(Paint::Solid(Color::WHITE)),
                )
                .with_box_mode(TextBoxMode::FixedWidth { width: 820.0 })
                .with_align(TextAlign::Center),
            ),
        )
        .with_extensions([("com.example.tags".to_owned(), json!(["a", 1]))].into()),
    );
    doc.push_page(Page::new(PageId::generate(&mut ids), "Empty page"));
    doc
}

/// Whether `doc` can be written and read back as itself: no unknown node
/// whose tag is a known kind or whose data names a common member, which only
/// code (never a file) can build.
fn encodable(doc: &Document) -> bool {
    doc.nodes_unordered().all(|node| match node.kind() {
        NodeKind::Unknown(kind) => {
            kind_members(kind.kind()).is_none()
                && kind
                    .data()
                    .keys()
                    .all(|key| !COMMON_MEMBERS.contains(&key.as_str()) && key != "children")
        }
        _ => true,
    })
}

/// Adds extensions and unknown members to the document, its pages and some nodes.
fn with_preserved_data(mut doc: Document) -> Document {
    doc.extensions
        .insert("org.example.doc".into(), json!({ "v": [1, 2.5, null] }));
    doc.unknown.insert("future_doc".into(), json!("x"));
    for page in doc.page_data.values_mut() {
        page.extensions.insert("org.example.page".into(), json!(1));
        page.unknown.insert("grid".into(), json!({ "size": 8 }));
    }
    for (index, node) in doc.nodes.values_mut().enumerate() {
        if index % 2 == 0 {
            node.extensions
                .insert("org.example.node".into(), json!(index));
        }
        if index % 3 == 0 && !matches!(node.kind, NodeKind::Unknown(_)) {
            node.unknown.insert("future_member".into(), json!([index]));
        }
    }
    doc
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(cases(256)))]

    // T-1: a random valid document is written, read back and structurally equal.
    #[test]
    fn t1_random_document_round_trips(doc in document()) {
        prop_assume!(encodable(&doc));
        let doc = with_preserved_data(doc);
        let decoded = round_trip(&doc);
        prop_assert_eq!(&decoded.document, &doc);
        prop_assert!(decoded.report.clamped.is_empty());
        // FR-5: saving the loaded document gives the same JSON.
        prop_assert_eq!(write(&decoded.document), write(&doc));
    }
}

// T-1 for every MVP node kind and property, with non-default values.
#[test]
fn t1_every_kind_and_property_round_trips() {
    let doc = every_kind();
    assert_eq!(doc.validate(), Ok(()));
    let decoded = round_trip(&doc);
    assert_eq!(decoded.document, doc);
    assert!(decoded.report.is_clean(), "{:?}", decoded.report);
}

// T-2: defaults are omitted.
#[test]
fn t2_defaults_are_omitted() {
    let mut ids = SequentialIds::new();
    let mut doc = Document::new(&mut ids, "Doc", "Page 1");
    let page = doc.pages()[0];
    let group = NodeId::generate(&mut ids);
    doc.push_node(Node::new(
        group,
        ParentRef::Page(page),
        "Group",
        NodeKind::Group(GroupData::new()),
    ));
    let value = write(&doc);
    assert_eq!(
        value,
        json!({
            "id": id(1),
            "name": "Doc",
            "color_space": "srgb",
            "pages": [{
                "id": id(2),
                "name": "Page 1",
                "children": [{ "id": id(3), "name": "Group", "kind": "group" }]
            }]
        })
    );
}

// T-2: keys are written in a stable order, and equal documents give equal bytes
// whatever order their maps were filled in.
#[test]
fn t2_key_order_is_stable_and_output_byte_identical() {
    let doc = every_kind();
    let mut reversed = doc.clone();
    let nodes: Vec<Node> = reversed.nodes.drain().map(|(_, node)| node).collect();
    for node in nodes.into_iter().rev() {
        reversed.nodes.insert(node.id(), node);
    }
    let bytes = serde_json::to_vec(&write(&doc)).expect("bytes");
    assert_eq!(serde_json::to_vec(&write(&reversed)).expect("bytes"), bytes);
    assert_eq!(
        serde_json::to_vec(&write(&round_trip(&doc).document)).expect("bytes"),
        bytes
    );
    let text = String::from_utf8(bytes).expect("UTF-8");
    assert!(
        text.starts_with(&format!(
            r#"{{"assets":{{"{HASH}":{{"byte_length":2481930,"image":{{"#
        )),
        "{text}"
    );
    // A node's members in key order, colors with their shortest digits (TR-6).
    assert!(
        text.contains(r#"{"background":{"color":[0.1,0.2,0.3,0.4],"type":"solid"},"children":["#),
        "{text}"
    );
    assert!(text.contains(r#""clip_content":false,"id":""#), "{text}");
    assert!(text.contains(r#""opacity":0.5,"visible":false}"#), "{text}");
}

// T-2 (TR-6): `f32` values are written with their own shortest digits.
#[test]
fn t2_floats_use_their_shortest_representation() {
    for value in [0.1f32, 0.3, 1.0 / 3.0, 217.0 / 255.0, 1e-7, 0.999_999_9] {
        let text = serde_json::to_string(&Color::new(value, 0.0, 0.0, 1.0)).expect("text");
        let first = text
            .trim_start_matches('[')
            .split(',')
            .next()
            .expect("component");
        assert_eq!(first.parse::<f32>().ok(), Some(value), "{text}");
        assert!(first.len() <= 12, "{text}");
        let back: Color = serde_json::from_str(&text).expect("color");
        assert_eq!(back.r().to_bits(), value.to_bits());
    }
}

// The member lists match the members the op format writes for every kind.
#[test]
fn member_lists_match_the_op_format() {
    let doc = every_kind();
    let unknown = Node::new(
        NodeId::from_raw(99),
        ParentRef::Page(doc.pages()[0]),
        "X",
        NodeKind::Unknown(UnknownKind::new("x", UnknownMembers::new())),
    );
    let mut seen = std::collections::BTreeSet::new();
    for node in doc.nodes_unordered().chain([&unknown]) {
        let Value::Object(map) = serde_json::to_value(node).expect("value") else {
            panic!("node is not an object");
        };
        let tag = map["kind"].as_str().expect("kind").to_owned();
        let kind = kind_members(&tag).unwrap_or(&[]);
        for key in map.keys() {
            let key = key.as_str();
            assert!(
                COMMON_MEMBERS.contains(&key)
                    || kind.contains(&key)
                    || ["parent", "children", "unknown", "unknown_kind", "data"].contains(&key),
                "{tag}: member `{key}` missing from the lists"
            );
            seen.insert((tag.clone(), key.to_owned()));
        }
    }
    for tag in ["artboard", "group", "shape", "image", "text"] {
        for &member in kind_members(tag).expect("known") {
            assert!(
                seen.contains(&(tag.to_owned(), member.to_owned())),
                "{tag}: listed member `{member}` is never written"
            );
        }
    }
}

/// A hand-written file with unknown members everywhere and an unknown kind.
fn hand_edited() -> Value {
    json!({
        "id": id(1),
        "name": "Doc",
        "color_space": "srgb",
        "future_doc": { "a": 1 },
        "pages": [{
            "id": id(2),
            "name": "Page 1",
            "zoom": 2,
            "children": [
                {
                    "id": id(3), "kind": "artboard", "name": "Board",
                    "size": [100.0, 100.0], "clip_content": true,
                    "background": { "type": "solid", "color": [1.0, 1.0, 1.0, 1.0] },
                    "children": [
                        {
                            "id": id(4), "kind": "hyperpath", "name": "Mystery",
                            "transform": [1.0, 0.0, 0.0, 1.0, 5.0, 5.0],
                            "sides": 7, "curve": { "points": [[0, 1], [2, 3]] },
                            "children": [{
                                "id": id(5), "kind": "shape", "name": "Inside",
                                "geometry": { "type": "ellipse" }, "size": [10.0, 20.0],
                                "glow": 0.5
                            }]
                        },
                        {
                            "id": id(6), "kind": "constellation", "name": "Stars",
                            "children": "not nodes"
                        }
                    ]
                }
            ]
        }]
    })
}

// T-3: unknown members and kinds survive a load and save cycle.
#[test]
fn t3_unknown_members_and_kinds_survive_load_and_save() {
    let input = hand_edited();
    let decoded = read(input.clone()).expect("loads");
    let doc = &decoded.document;
    assert_eq!(
        doc.unknown_members().get("future_doc"),
        Some(&json!({ "a": 1 }))
    );
    let mystery = doc.node(NodeId::from_raw(4)).expect("unknown node");
    let NodeKind::Unknown(kind) = mystery.kind() else {
        panic!("not an unknown kind: {mystery:?}");
    };
    assert_eq!(kind.kind(), "hyperpath");
    assert_eq!(kind.member("sides"), Some(&json!(7)));
    assert_eq!(kind.children(), &[NodeId::from_raw(5)]);
    assert_eq!(mystery.transform(), Affine::translate((5.0, 5.0)));
    let inside = doc
        .node(NodeId::from_raw(5))
        .expect("child of the unknown node");
    assert_eq!(inside.parent(), ParentRef::Node(NodeId::from_raw(4)));
    assert_eq!(inside.unknown_members().get("glow"), Some(&json!(0.5)));
    // `children` that are not nodes stay data of the unknown node.
    let NodeKind::Unknown(stars) = doc.node(NodeId::from_raw(6)).expect("stars").kind() else {
        panic!("not an unknown kind");
    };
    assert_eq!(stars.member("children"), Some(&json!("not nodes")));
    assert!(stars.children().is_empty());

    assert_eq!(
        decoded.report.unknown_kinds,
        vec![
            (NodeId::from_raw(4), "hyperpath".to_owned()),
            (NodeId::from_raw(6), "constellation".to_owned())
        ]
    );
    assert_eq!(
        decoded.report.unknown_members,
        vec![
            (Subject::Node(NodeId::from_raw(5)), "glow".to_owned()),
            (Subject::Page(PageId::from_raw(2)), "zoom".to_owned()),
            (Subject::Document, "future_doc".to_owned()),
        ]
    );
    // Written back unchanged: equal as JSON values.
    assert_eq!(write(doc), input);
}

// Section 9: out-of-range cosmetic values are clamped and reported.
#[test]
fn out_of_range_cosmetic_values_are_clamped_and_reported() {
    let decoded = read(json!({
        "id": id(1), "name": "Doc",
        "pages": [{ "id": id(2), "name": "P", "children": [
            { "id": id(3), "kind": "shape", "name": "S", "opacity": 3,
              "geometry": { "type": "star", "points": 2, "inner_ratio": 1.5 },
              "size": [10, 10],
              "fill": { "type": "solid", "color": [2, -1, 0.5, 1] },
              "stroke": { "paint": { "type": "solid", "color": [0, 0, 0, 1] },
                          "width": -2, "cap": "butt", "join": "miter", "miter_limit": 0.5 } },
            { "id": id(4), "kind": "text", "name": "T", "content": "Hi",
              "style": { "family": "Inter", "weight": 1000, "italic": false, "size": 0.5,
                         "fill": { "type": "solid", "color": [0, 0, 0, 7] } },
              "box": { "mode": "auto_width" }, "align": "start" }
        ] }]
    }))
    .expect("loads");
    let shape = decoded.document.node(NodeId::from_raw(3)).expect("shape");
    assert!((shape.opacity() - 1.0).abs() < f32::EPSILON);
    let NodeKind::Shape(data) = shape.kind() else {
        panic!("not a shape");
    };
    assert_eq!(
        data.geometry(),
        ShapeGeometry::Star {
            points: 3,
            inner_ratio: 0.95
        }
    );
    assert_eq!(
        data.fill(),
        Some(&Paint::Solid(Color::new(1.0, 0.0, 0.5, 1.0)))
    );
    let stroke = data.stroke().expect("stroke");
    assert!(stroke.width().abs() < f64::EPSILON);
    assert!((stroke.miter_limit() - 1.0).abs() < f64::EPSILON);
    let NodeKind::Text(text) = decoded
        .document
        .node(NodeId::from_raw(4))
        .expect("text")
        .kind()
    else {
        panic!("not text");
    };
    assert_eq!(text.style().weight(), 900);
    assert!((text.style().size() - 1.0).abs() < f64::EPSILON);
    let three = NodeId::from_raw(3);
    let four = NodeId::from_raw(4);
    assert_eq!(
        decoded.report.clamped,
        vec![
            (three, "opacity"),
            (three, "geometry"),
            (three, "fill"),
            (three, "stroke"),
            (four, "style.weight"),
            (four, "style.size"),
            (four, "style.fill"),
        ]
    );
}

fn schema_path(value: Value) -> String {
    match read(value) {
        Err(DecodeError::Schema(error)) => format!("{}|{}", error.path(), error.message()),
        other => panic!("expected a schema error, got {other:?}"),
    }
}

// Section 9: missing and malformed members are reported with where they are.
#[test]
fn malformed_members_report_their_path() {
    assert_eq!(schema_path(json!([])), "|the document must be an object");
    assert_eq!(
        schema_path(json!({ "id": id(1), "name": "D" })),
        "|missing member `pages`"
    );
    assert_eq!(
        schema_path(json!({ "id": "XYZ", "name": "D", "pages": [] })),
        "id|identifier must be 32 lowercase hexadecimal characters"
    );
    assert_eq!(
        schema_path(json!({ "id": id(1), "name": "D", "color_space": "p3", "pages": [] })),
        "color_space|unsupported color space"
    );
    let path = schema_path(json!({
        "id": id(1), "name": "D",
        "pages": [{ "id": id(2), "name": "P", "children": [
            { "id": id(3), "kind": "group", "name": "G", "children": [
                { "id": id(4), "kind": "shape", "name": "S", "geometry": { "type": "ellipse" } }
            ] }
        ] }]
    }));
    assert_eq!(
        path,
        "pages[0].children[0].children[0]|missing field `size`"
    );
    assert_eq!(
        schema_path(json!({
            "id": id(1), "name": "D",
            "assets": { "abc": { "media_type": "image/png", "byte_length": 1 } },
            "pages": []
        })),
        "assets|asset key `abc` is not a SHA-256 hash"
    );
    // Nested values are closed in version 1 (section 6).
    let closed = schema_path(json!({
        "id": id(1), "name": "D",
        "assets": { HASH: { "media_type": "image/png", "byte_length": 1, "x": 1 } },
        "pages": []
    }));
    assert!(closed.starts_with("assets|unknown field `x`"), "{closed}");
}

// Section 9: structural problems fail validation; empty `pages` too.
#[test]
fn structural_problems_fail_validation() {
    let invariants = |value: Value| match read(value) {
        Err(DecodeError::Invalid(error)) => error
            .violations()
            .iter()
            .map(|v| v.invariant)
            .collect::<Vec<_>>(),
        other => panic!("expected a validation error, got {other:?}"),
    };
    assert_eq!(
        invariants(json!({ "id": id(1), "name": "D", "pages": [] })),
        [9]
    );
    let shape = |n: u128| {
        json!({ "id": id(n), "kind": "shape", "name": "S",
        "geometry": { "type": "ellipse" }, "size": [1, 1] })
    };
    // The same node ID twice.
    assert_eq!(
        invariants(json!({ "id": id(1), "name": "D",
            "pages": [{ "id": id(2), "name": "P", "children": [shape(3), shape(3)] }] })),
        [2]
    );
    // An artboard inside a group.
    assert_eq!(
        invariants(json!({ "id": id(1), "name": "D",
            "pages": [{ "id": id(2), "name": "P", "children": [
                { "id": id(3), "kind": "group", "name": "G", "children": [
                    { "id": id(4), "kind": "artboard", "name": "A", "size": [1, 1],
                      "clip_content": true }
                ] }
            ] }] })),
        [5]
    );
    // An image whose asset is not in the table.
    assert_eq!(
        invariants(json!({ "id": id(1), "name": "D",
            "pages": [{ "id": id(2), "name": "P", "children": [
                { "id": id(3), "kind": "image", "name": "I", "asset": HASH, "size": [1, 1] }
            ] }] })),
        [8]
    );
}

// Limits on depth and node count stop reading early.
#[test]
fn depth_and_node_count_limits_stop_reading() {
    let mut node = json!({ "id": id(100), "kind": "group", "name": "G" });
    for level in 0..70u128 {
        node = json!({ "id": id(level + 3), "kind": "group", "name": "G", "children": [node] });
    }
    let deep = json!({ "id": id(1), "name": "D",
        "pages": [{ "id": id(2), "name": "P", "children": [node] }] });
    let path = schema_path(deep);
    assert!(path.ends_with("|nodes nested deeper than 64"), "{path}");

    let many: Vec<Value> = (0..20u128)
        .map(|n| json!({ "id": id(n + 10), "kind": "group", "name": "G" }))
        .collect();
    let wide = json!({ "id": id(1), "name": "D",
        "pages": [{ "id": id(2), "name": "P", "children": many }] });
    let limits = Limits {
        max_depth: 64,
        max_nodes: 10,
    };
    match document_from_value(wide, &limits) {
        Err(DecodeError::Schema(error)) => {
            assert_eq!(
                error.to_string(),
                "pages[0].children[10]: more than 10 nodes"
            );
        }
        other => panic!("expected a schema error, got {other:?}"),
    }
}

fn with_image(image: &Value) -> Value {
    json!({
        "id": id(1), "name": "D",
        "assets": { HASH: { "media_type": "image/png", "byte_length": 1 } },
        "pages": [{ "id": id(2), "name": "P", "children": [image] }]
    })
}

// SPEC-IMG-001 T-8 (core) and T-15: stacks are read and written as they are,
// unknown adjustments and nested parameters included; an empty stack is not
// written; a malformed stack is a schema error.
#[test]
fn t15_adjustment_stacks_round_trip() {
    let stack = json!([
        { "id": "chromavel.test.invert", "params": { "amount": 0.25 } },
        { "id": "org.example.future", "enabled": false,
          "params": { "curve": [[0, 0], [0.5, 0.6]], "mode": "soft", "deep": { "a": null } } },
        { "id": "chromavel.test.invert" }
    ]);
    let image = json!({ "id": id(3), "kind": "image", "name": "I", "asset": HASH,
                        "size": [10.0, 5.0], "adjustments": stack });
    let decoded = read(with_image(&image)).expect("reads");
    assert!(decoded.report.is_clean(), "{:?}", decoded.report);
    let node = decoded.document.node(NodeId::from_raw(3)).expect("node");
    let NodeKind::Image(data) = node.kind() else {
        panic!("image")
    };
    assert_eq!(data.adjustments().len(), 3);
    assert!(!data.adjustments()[1].enabled);
    assert_eq!(write(&decoded.document)["pages"][0]["children"][0], image);

    let bare =
        json!({ "id": id(3), "kind": "image", "name": "I", "asset": HASH, "size": [1.0, 1.0] });
    let decoded = read(with_image(&bare)).expect("reads");
    let NodeKind::Image(data) = decoded.document.node(NodeId::from_raw(3)).unwrap().kind() else {
        panic!("image")
    };
    assert!(data.adjustments().is_empty());
    assert_eq!(write(&decoded.document)["pages"][0]["children"][0], bare);

    let bad = |adjustments: Value| {
        let mut image = bare.clone();
        image["adjustments"] = adjustments;
        schema_path(with_image(&image))
    };
    let path = bad(json!([{ "id": "a.b", "x": 1 }]));
    assert!(
        path.starts_with("pages[0].children[0]|unknown field `x`"),
        "{path}"
    );
    let path = bad(json!([{ "id": "nodot" }]));
    assert!(path.contains("invalid adjustment ID"), "{path}");
    let path = bad(json!(vec![json!({ "id": "a.b" }); MAX_ADJUSTMENTS + 1]));
    assert_eq!(
        path,
        "pages[0].children[0].adjustments|too many adjustments"
    );
    assert!(read(with_image(&bare)).is_ok());
    // On another kind, `adjustments` stays an unknown member.
    let group = json!({ "id": id(3), "kind": "group", "name": "G", "adjustments": [1] });
    let decoded = read(with_image(&group)).expect("reads");
    assert_eq!(decoded.report.unknown_members.len(), 1);
    assert_eq!(write(&decoded.document)["pages"][0]["children"][0], group);
}

fn with_guides(guides: &Value) -> Value {
    json!({
        "id": id(1), "name": "D",
        "pages": [{ "id": id(2), "name": "P", "guides": guides.clone() }]
    })
}

// SPEC-EDT-011 T-5: guides are read and written in their order with members
// this build does not know; a page without guides writes no `guides`; each
// malformed form and too many guides are schema errors.
#[test]
fn t5_guides_round_trip() {
    let guides = json!([
        { "id": id(10), "axis": "horizontal", "position": 120.0 },
        { "id": id(11), "axis": "vertical", "position": -640.5, "color": "#00ff00" },
        { "id": id(12), "axis": "horizontal", "position": 120.0 }
    ]);
    let decoded = read(with_guides(&guides)).expect("reads");
    let page = decoded.document.page(PageId::from_raw(2)).expect("page");
    assert_eq!(page.guides().len(), 3);
    assert_eq!(page.guides()[1].axis(), GuideAxis::Vertical);
    assert_eq!(page.guides()[1].position(), -640.5);
    assert_eq!(
        page.guides()[1].unknown_members().get("color"),
        Some(&json!("#00ff00"))
    );
    assert_eq!(write(&decoded.document)["pages"][0]["guides"], guides);

    let empty = read(with_guides(&json!([]))).expect("reads");
    assert!(write(&empty.document)["pages"][0].get("guides").is_none());
    let plain = Document::new(&mut SequentialIds::new(), "D", "P");
    assert!(write(&plain)["pages"][0].get("guides").is_none());

    let g =
        |axis: Value, position: Value| json!({ "id": id(10), "axis": axis, "position": position });
    for (guides, expected) in [
        (json!({}), "pages[0].guides|expected an array"),
        (json!([1]), "pages[0].guides[0]|a guide must be an object"),
        (
            json!([g(json!("diagonal"), json!(1))]),
            "pages[0].guides[0].axis|unknown variant",
        ),
        (
            json!([g(json!("vertical"), json!("1"))]),
            "pages[0].guides[0].position|invalid type",
        ),
        (
            json!([g(json!("vertical"), json!(2e9))]),
            "pages[0].guides[0].position|position out of range",
        ),
        (
            json!([{ "axis": "vertical", "position": 1 }]),
            "pages[0].guides[0]|missing member `id`",
        ),
        (
            json!([
                g(json!("vertical"), json!(1)),
                g(json!("horizontal"), json!(2))
            ]),
            "pages[0].guides[1].id|guide ID listed twice",
        ),
    ] {
        let path = schema_path(with_guides(&guides));
        assert!(
            path.starts_with(expected),
            "{path} does not start with {expected}"
        );
    }
    let many: Vec<Value> = (0..=crate::guide::MAX_GUIDES_PER_PAGE as u128)
        .map(|i| json!({ "id": id(100 + i), "axis": "vertical", "position": 0 }))
        .collect();
    assert_eq!(
        schema_path(with_guides(&Value::Array(many))),
        "pages[0].guides|more than 1000 guides"
    );
}
