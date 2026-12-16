//! `Group`, `Ungroup` and `Duplicate` (SPEC-ENG-003 step 8, second part; T-14).

use chromavel_core::{
    Affine, ExtensionMap, GroupData, NodeKind, Point, PropPatch, ShapeData, ShapeGeometry,
};

use super::*;
use crate::protocol::{NewNode, codes};

fn session_with_document() -> (Session, NodeId) {
    let mut session = Session::new(SessionConfig::default(), Box::new(SequentialHost::new()));
    let artboard = session
        .dispatch(Command::NewDocument {
            name: "Poster".to_owned(),
            page_name: "Page 1".to_owned(),
            artboard_name: "Artboard".to_owned(),
            artboard_size: [1000.0, 1000.0],
            background: None,
        })
        .unwrap()
        .created[0];
    (session, artboard)
}

fn insert(session: &mut Session, name: &str, kind: NodeKind, parent: ParentRef) -> NodeId {
    session
        .dispatch(Command::InsertNode {
            node: NewNode {
                name: name.to_owned(),
                transform: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
                opacity: 1.0,
                blend_mode: chromavel_core::BlendMode::Normal,
                visible: true,
                locked: false,
                kind,
                extensions: ExtensionMap::new(),
            },
            parent,
            index: None,
        })
        .unwrap()
        .created[0]
}

fn rectangle() -> NodeKind {
    NodeKind::Shape(ShapeData::new(
        ShapeGeometry::Rectangle {
            corner_radii: [0.0; 4],
        },
        Size::new(10.0, 10.0),
    ))
}

fn rect_in(session: &mut Session, parent: NodeId) -> NodeId {
    insert(session, "Rectangle", rectangle(), ParentRef::Node(parent))
}

fn group_in(session: &mut Session, parent: NodeId) -> NodeId {
    insert(
        session,
        "Group",
        NodeKind::Group(GroupData::new()),
        ParentRef::Node(parent),
    )
}

fn set_transform(session: &mut Session, id: NodeId, transform: Affine) {
    let mut patch = PropPatch::default();
    patch.common.transform = Some(transform);
    session
        .dispatch(Command::SetProps {
            ids: Some(vec![id]),
            patch,
        })
        .unwrap();
}

fn doc(session: &Session) -> &Document {
    session.document().unwrap()
}

fn children(session: &Session, parent: NodeId) -> Vec<NodeId> {
    doc(session).children(ParentRef::Node(parent)).to_vec()
}

fn world(session: &Session, id: NodeId) -> Point {
    doc(session).local_to_page(id).unwrap() * Point::new(3.0, 4.0)
}

fn assert_close(a: Point, b: Point) {
    assert!((a - b).hypot() < 1e-9, "{a:?} != {b:?}");
}

fn counted(code: &str, count: u64) -> Label {
    let mut label = Label::new(code);
    label.params.insert("count".to_owned(), count.into());
    label
}

fn snapshot(session: &Session) -> (Document, Vec<NodeId>, chromavel_core::HistoryState) {
    (
        doc(session).clone(),
        session.selection().to_vec(),
        session.history().state(),
    )
}

#[test]
fn t14_group_wraps_nodes_in_front_of_the_front_most_and_selects_the_group() {
    let (mut session, artboard) = session_with_document();
    let [a, b, c] = [0; 3].map(|_| rect_in(&mut session, artboard));

    let outcome = session
        .dispatch(Command::Group {
            ids: Some(vec![c, a]),
            name: "Group".to_owned(),
        })
        .unwrap();
    let [group] = outcome.created[..] else {
        panic!("expected one created node");
    };
    doc(&session).validate().unwrap();
    assert_eq!(children(&session, artboard), [b, group]);
    assert_eq!(children(&session, group), [a, c]);
    assert_eq!(doc(&session).node(group).unwrap().name(), "Group 1");
    assert_eq!(
        doc(&session).node(group).unwrap().transform(),
        Affine::IDENTITY
    );
    assert_eq!(session.selection(), [group]);
    assert_eq!(
        session.history().state().undo_label,
        Some(Label::new("command.group"))
    );

    // From the selection, numbered after the first.
    let second = session
        .dispatch(Command::Group {
            ids: None,
            name: "Group".to_owned(),
        })
        .unwrap()
        .created[0];
    assert_eq!(doc(&session).node(second).unwrap().name(), "Group 2");
    assert_eq!(children(&session, second), [group]);

    session.dispatch(Command::Undo).unwrap();
    session.dispatch(Command::Undo).unwrap();
    assert_eq!(children(&session, artboard), [a, b, c]);
    assert_eq!(doc(&session).node_count(), 4);
}

#[test]
fn t14_group_of_nodes_from_different_parents_keeps_world_transforms() {
    let (mut session, artboard) = session_with_document();
    let outer = group_in(&mut session, artboard);
    set_transform(
        &mut session,
        outer,
        Affine::translate((40.0, 30.0)) * Affine::rotate(0.5) * Affine::scale(2.0),
    );
    let inner = rect_in(&mut session, outer);
    let loose = rect_in(&mut session, artboard);
    set_transform(&mut session, loose, Affine::translate((100.0, 0.0)));
    let before = [world(&session, inner), world(&session, loose)];

    let group = session
        .dispatch(Command::Group {
            ids: Some(vec![inner, loose]),
            name: "Group".to_owned(),
        })
        .unwrap()
        .created[0];
    // `loose` is front-most: the group goes in its parent, directly in front.
    assert_eq!(children(&session, artboard), [outer, group]);
    assert_eq!(children(&session, group), [inner, loose]);
    assert_close(world(&session, inner), before[0]);
    assert_close(world(&session, loose), before[1]);
    doc(&session).validate().unwrap();
}

#[test]
fn t14_group_errors_change_nothing() {
    let (mut session, artboard) = session_with_document();
    let shape = rect_in(&mut session, artboard);
    let page = doc(&session).pages()[0];
    let before = snapshot(&session);

    let error = session
        .dispatch(Command::Group {
            ids: Some(vec![artboard]),
            name: "Group".to_owned(),
        })
        .unwrap_err();
    assert_eq!(error.code, "op.invalid_parent");
    assert_eq!(snapshot(&session), before);

    // A second page is not reachable through commands yet; a node on the
    // pasteboard of the same page is, and groups with an artboard child.
    let loose = insert(
        &mut session,
        "Rectangle",
        rectangle(),
        ParentRef::Page(page),
    );
    let group = session
        .dispatch(Command::Group {
            ids: Some(vec![shape, loose]),
            name: "Group".to_owned(),
        })
        .unwrap()
        .created[0];
    assert_eq!(doc(&session).parent(group), Some(ParentRef::Page(page)));
    doc(&session).validate().unwrap();
}

#[test]
fn t14_group_of_nodes_on_different_pages_fails_with_mixed_pages() {
    let (mut session, artboard) = session_with_document();
    let shape = rect_in(&mut session, artboard);
    // A second page through a core transaction, since no command adds pages yet.
    let doc = session.document.as_mut().unwrap();
    let other = chromavel_core::PageId::generate(&mut session.ids);
    let tx = Transaction {
        id: TransactionId::generate(&mut session.ids),
        origin: Origin {
            actor: session.actor,
            session: session.id,
            kind: OriginKind::System,
        },
        base_revision: doc.revision(),
        ops: vec![Op::InsertPage {
            page: chromavel_core::Page::new(other, "Page 2"),
            nodes: Vec::new(),
            index: 1,
        }],
        label: Label::new("test"),
        undoable: false,
    };
    doc.apply_transaction(&tx, ApplyMode::Strict, &mut session.ids)
        .unwrap();
    let elsewhere = insert(
        &mut session,
        "Rectangle",
        rectangle(),
        ParentRef::Page(other),
    );
    let before = snapshot(&session);
    let error = session
        .dispatch(Command::Group {
            ids: Some(vec![shape, elsewhere]),
            name: "Group".to_owned(),
        })
        .unwrap_err();
    assert_eq!(error.code, codes::MIXED_PAGES);
    assert_eq!(snapshot(&session), before);
}

#[test]
fn t14_ungroup_puts_children_in_the_group_place_with_composed_transforms() {
    let (mut session, artboard) = session_with_document();
    let back = rect_in(&mut session, artboard);
    let group = group_in(&mut session, artboard);
    let front = rect_in(&mut session, artboard);
    set_transform(
        &mut session,
        group,
        Affine::translate((10.0, 20.0)) * Affine::rotate(1.0),
    );
    let x = rect_in(&mut session, group);
    let y = rect_in(&mut session, group);
    set_transform(&mut session, y, Affine::scale(3.0));
    let before = [world(&session, x), world(&session, y)];

    session
        .dispatch(Command::Ungroup {
            ids: Some(vec![group]),
        })
        .unwrap();
    doc(&session).validate().unwrap();
    assert_eq!(children(&session, artboard), [back, x, y, front]);
    assert!(doc(&session).node(group).is_none());
    assert_close(world(&session, x), before[0]);
    assert_close(world(&session, y), before[1]);
    assert_eq!(session.selection(), [x, y]);
    assert_eq!(
        session.history().state().undo_label,
        Some(counted("command.ungroup", 1))
    );

    session.dispatch(Command::Undo).unwrap();
    assert_eq!(children(&session, artboard), [back, group, front]);
    assert_eq!(children(&session, group), [x, y]);
    assert_eq!(
        doc(&session).node(y).unwrap().transform(),
        Affine::scale(3.0)
    );
}

#[test]
fn t14_ungroup_of_two_groups_in_one_parent() {
    let (mut session, artboard) = session_with_document();
    let first = group_in(&mut session, artboard);
    let second = group_in(&mut session, artboard);
    let a = rect_in(&mut session, first);
    let b = rect_in(&mut session, first);
    let c = rect_in(&mut session, second);
    session
        .dispatch(Command::Ungroup {
            ids: Some(vec![second, first]),
        })
        .unwrap();
    assert_eq!(children(&session, artboard), [a, b, c]);
    assert_eq!(session.selection(), [a, b, c]);
    assert_eq!(doc(&session).node_count(), 4);
}

#[test]
fn t14_ungroup_of_a_non_group_fails_with_not_a_group() {
    let (mut session, artboard) = session_with_document();
    let group = group_in(&mut session, artboard);
    let shape = rect_in(&mut session, artboard);
    let before = snapshot(&session);
    let error = session
        .dispatch(Command::Ungroup {
            ids: Some(vec![group, shape]),
        })
        .unwrap_err();
    assert_eq!(error.code, codes::NOT_A_GROUP);
    assert_eq!(
        error.params.unwrap()["node"],
        crate::protocol::ErrorParam::Text(shape.to_string())
    );
    assert_eq!(snapshot(&session), before);
}

#[test]
fn t14_duplicate_copies_subtrees_in_front_of_their_originals() {
    let (mut session, artboard) = session_with_document();
    let a = rect_in(&mut session, artboard);
    let group = group_in(&mut session, artboard);
    let inner = rect_in(&mut session, group);
    set_transform(&mut session, inner, Affine::translate((5.0, 5.0)));
    let b = rect_in(&mut session, artboard);

    let outcome = session
        .dispatch(Command::Duplicate {
            ids: Some(vec![b, group, a]),
        })
        .unwrap();
    let [a2, group2, b2] = outcome.created[..] else {
        panic!("expected three copies, got {:?}", outcome.created);
    };
    let doc_ = doc(&session);
    doc_.validate().unwrap();
    assert_eq!(children(&session, artboard), [a, a2, group, group2, b, b2]);
    assert_eq!(session.selection(), [a2, group2, b2]);
    // Names unchanged; the subtree copied with new IDs.
    assert_eq!(doc_.node(a2).unwrap().name(), doc_.node(a).unwrap().name());
    let [inner2] = children(&session, group2)[..] else {
        panic!("expected one child");
    };
    assert_ne!(inner2, inner);
    let copy = doc_.node(inner2).unwrap();
    assert_eq!(copy.transform(), Affine::translate((5.0, 5.0)));
    assert_eq!(copy.parent(), ParentRef::Node(group2));
    assert_eq!(copy.kind(), doc_.node(inner).unwrap().kind());
    assert_eq!(
        session.history().state().undo_label,
        Some(counted("command.duplicate", 3))
    );

    session.dispatch(Command::Undo).unwrap();
    assert_eq!(children(&session, artboard), [a, group, b]);
    assert_eq!(doc(&session).node_count(), 5);
}

#[test]
fn t14_duplicate_of_a_node_and_its_descendant_copies_the_ancestor_once() {
    let (mut session, artboard) = session_with_document();
    let group = group_in(&mut session, artboard);
    let inner = rect_in(&mut session, group);
    let outcome = session
        .dispatch(Command::Duplicate {
            ids: Some(vec![inner, group]),
        })
        .unwrap();
    assert_eq!(outcome.created.len(), 1);
    assert_eq!(doc(&session).node_count(), 5);
}
