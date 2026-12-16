//! T-0130: a caller outside `chromavel-core` builds a whole subtree, a
//! container with its children, and inserts it with one `InsertSubtree`
//! (SPEC-ENG-002 section 6), as `Duplicate` does (SPEC-ENG-003).

use chromavel_core::{
    ActorId, ApplyMode, ArtboardData, Document, GroupData, IdGenerator, Label, Node, NodeId,
    NodeKind, Op, OpErrorCode, Origin, OriginKind, ParentRef, Revision, SequentialIds, SessionId,
    ShapeData, ShapeGeometry, Size, Transaction, TransactionId, UnknownKind, UnknownMembers,
};

fn tx(ops: Vec<Op>) -> Transaction {
    Transaction {
        id: TransactionId::from_raw(1),
        origin: Origin {
            actor: ActorId::from_raw(1),
            session: SessionId::from_raw(2),
            kind: OriginKind::User,
        },
        base_revision: Revision(0),
        ops,
        label: Label::new("test.insert"),
        undoable: true,
    }
}

fn rectangle(id: NodeId, parent: NodeId) -> Node {
    let geometry = ShapeGeometry::Rectangle {
        corner_radii: [0.0; 4],
    };
    Node::new(
        id,
        ParentRef::Node(parent),
        "Rectangle 1",
        NodeKind::Shape(ShapeData::new(geometry, Size::new(10.0, 10.0))),
    )
}

/// An artboard on the page holding a group, which holds an unknown-kind node
/// with a shape inside: every container kind with children.
fn subtree(ids: &mut dyn IdGenerator, page: ParentRef) -> (NodeId, Vec<Node>) {
    let [artboard, group, unknown, shape] = [(); 4].map(|()| NodeId::generate(ids));
    let nodes = vec![
        Node::new(
            artboard,
            page,
            "Artboard 1",
            NodeKind::Artboard(
                ArtboardData::new(Size::new(100.0, 100.0)).with_children(vec![group]),
            ),
        ),
        Node::new(
            group,
            ParentRef::Node(artboard),
            "Group 1",
            NodeKind::Group(GroupData::new().with_children(vec![unknown])),
        ),
        Node::new(
            unknown,
            ParentRef::Node(group),
            "Plugin node",
            NodeKind::Unknown(
                UnknownKind::new("com.example.widget", UnknownMembers::new())
                    .with_children(vec![shape]),
            ),
        ),
        rectangle(shape, unknown),
    ];
    (artboard, nodes)
}

#[test]
fn t0130_a_subtree_built_outside_the_core_inserts_with_one_op() {
    let mut ids = SequentialIds::new();
    let mut doc = Document::new(&mut ids, "Doc", "Page 1");
    let page = ParentRef::Page(doc.pages()[0]);
    let (root, nodes) = subtree(&mut ids, page);
    let before = doc.clone();
    let insert = Op::InsertSubtree {
        nodes: nodes.clone(),
        root,
        parent: page,
        index: 0,
    };

    let applied = doc
        .apply_transaction(&tx(vec![insert]), ApplyMode::Strict, &mut ids)
        .unwrap();

    doc.validate().unwrap();
    assert_eq!(doc.node_count(), 4);
    for node in &nodes {
        assert_eq!(doc.node(node.id()), Some(node));
    }
    doc.apply_transaction(&applied.inverse, ApplyMode::Strict, &mut ids)
        .unwrap();
    assert_eq!(doc, before);
}

#[test]
fn t0130_a_child_list_that_disagrees_with_the_parent_fields_is_rejected() {
    let mut ids = SequentialIds::new();
    let mut doc = Document::new(&mut ids, "Doc", "Page 1");
    let page = ParentRef::Page(doc.pages()[0]);
    let group = NodeId::generate(&mut ids);
    let stray = NodeId::generate(&mut ids);
    // The group lists a child that is not among the inserted nodes.
    let nodes = vec![Node::new(
        group,
        page,
        "Group 1",
        NodeKind::Group(GroupData::new().with_children(vec![stray])),
    )];
    let insert = Op::InsertSubtree {
        nodes,
        root: group,
        parent: page,
        index: 0,
    };
    let before = doc.clone();

    let error = doc
        .apply_transaction(&tx(vec![insert]), ApplyMode::Strict, &mut ids)
        .unwrap_err();

    assert_eq!(error.code(), OpErrorCode::InvalidValue, "{error}");
    assert_eq!(doc, before);
}
