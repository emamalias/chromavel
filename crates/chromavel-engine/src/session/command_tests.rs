//! The first resolvers, `Undo` and `Redo` (SPEC-ENG-003 step 8, first part;
//! T-14 for `InsertNode`, `DeleteNodes`, `SetProps` and `Reorder`).

use chromavel_core::{
    Affine, BlendMode, ExtensionMap, GroupData, KindPatch, NodeKind, Point, PropPatch, ShapeData,
    ShapeGeometry, ShapePatch,
};

use super::*;
use crate::protocol::{NewNode, ReorderTarget, SelectMode, codes};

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

fn new_node(name: &str, kind: NodeKind) -> NewNode {
    NewNode {
        name: name.to_owned(),
        transform: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
        opacity: 1.0,
        blend_mode: BlendMode::Normal,
        visible: true,
        locked: false,
        kind,
        extensions: ExtensionMap::new(),
    }
}

fn rectangle() -> NodeKind {
    NodeKind::Shape(ShapeData::new(
        ShapeGeometry::Rectangle {
            corner_radii: [0.0; 4],
        },
        Size::new(10.0, 10.0),
    ))
}

fn group() -> NodeKind {
    NodeKind::Group(GroupData::new())
}

fn insert(session: &mut Session, name: &str, kind: NodeKind, parent: NodeId) -> NodeId {
    session
        .dispatch(Command::InsertNode {
            node: new_node(name, kind),
            parent: ParentRef::Node(parent),
            index: None,
        })
        .unwrap()
        .created[0]
}

fn doc(session: &Session) -> &Document {
    session.document().unwrap()
}

fn children(session: &Session, parent: NodeId) -> Vec<NodeId> {
    doc(session).children(ParentRef::Node(parent)).to_vec()
}

fn undo_label(session: &Session) -> Option<Label> {
    session.history().state().undo_label
}

fn counted(code: &str, count: u64) -> Label {
    let mut label = Label::new(code);
    label.params.insert("count".to_owned(), count.into());
    label
}

/// The resolution of `command` in the session's current state, without
/// applying it.
fn resolve(session: &mut Session, command: &Command) -> Result<Resolution, EngineError> {
    let kind = CommandKind::of(command).unwrap();
    let resolver = session.registry.get(kind).unwrap();
    let doc = session.document.as_ref().unwrap();
    let text = session.typesetter.extents(doc);
    resolver.resolve(
        &mut ResolveContext {
            document: doc,
            page: doc.pages()[0],
            selection: &session.selection,
            ids: &mut session.ids,
            text: &text,
            params: &session.params,
            adjustments: &session.adjustments,
        },
        command,
    )
}

/// The session's observable state, to check that a failed command changes
/// nothing.
fn snapshot(session: &Session) -> (Document, Vec<NodeId>, chromavel_core::HistoryState) {
    (
        doc(session).clone(),
        session.selection().to_vec(),
        session.history().state(),
    )
}

#[test]
fn t14_insert_node_numbers_names_selects_and_is_one_undo_step() {
    let (mut session, artboard) = session_with_document();
    let first = insert(&mut session, "Rectangle", rectangle(), artboard);
    assert_eq!(session.selection(), [first]);
    assert_eq!(
        undo_label(&session),
        Some(Label::new("command.insert_node"))
    );
    let second = insert(&mut session, "Rectangle", rectangle(), artboard);
    let other = insert(&mut session, "Group", group(), artboard);

    let doc = doc(&session);
    doc.validate().unwrap();
    assert_eq!(doc.node(first).unwrap().name(), "Rectangle 1");
    assert_eq!(doc.node(second).unwrap().name(), "Rectangle 2");
    assert_eq!(doc.node(other).unwrap().name(), "Group 1");
    // No index: the front, the end of the child list.
    assert_eq!(children(&session, artboard), [first, second, other]);
    assert_eq!(session.selection(), [other]);

    session.dispatch(Command::Undo).unwrap();
    assert!(doc_has_not(&session, other));
    assert_eq!(session.selection(), [second]);
    session.dispatch(Command::Redo).unwrap();
    assert_eq!(children(&session, artboard), [first, second, other]);
    assert_eq!(session.selection(), [other]);
}

fn doc_has_not(session: &Session, id: NodeId) -> bool {
    doc(session).node(id).is_none()
}

#[test]
fn t14_insert_node_builds_one_insert_subtree_with_its_properties() {
    let (mut session, artboard) = session_with_document();
    let mut spec = new_node("Ellipse", rectangle());
    spec.transform = [2.0, 0.0, 0.0, 2.0, 5.0, 6.0];
    spec.opacity = 0.5;
    spec.locked = true;
    let command = Command::InsertNode {
        node: spec,
        parent: ParentRef::Node(artboard),
        index: Some(0),
    };
    let resolution = resolve(&mut session, &command).unwrap();
    let [
        Op::InsertSubtree {
            nodes,
            root,
            parent,
            index,
        },
    ] = resolution.ops.as_slice()
    else {
        panic!("expected one InsertSubtree, got {:?}", resolution.ops);
    };
    assert_eq!((*parent, *index), (ParentRef::Node(artboard), 0));
    assert_eq!(resolution.created, [*root]);
    assert_eq!(resolution.selection, Some(vec![*root]));
    let [node] = nodes.as_slice() else {
        panic!("expected one node");
    };
    assert_eq!(node.id(), *root);
    assert_eq!(node.name(), "Ellipse 1");
    assert_eq!(
        node.transform(),
        Affine::new([2.0, 0.0, 0.0, 2.0, 5.0, 6.0])
    );
    assert!((node.opacity() - 0.5).abs() < f32::EPSILON);
    assert!(node.locked());
}

#[test]
fn t14_insert_node_errors_change_nothing() {
    let (mut session, artboard) = session_with_document();
    let shape = insert(&mut session, "Rectangle", rectangle(), artboard);
    let before = snapshot(&session);
    let cases = [
        (
            ParentRef::Node(NodeId::from_raw(0xdead)),
            None,
            "op.parent_not_found",
        ),
        (ParentRef::Node(shape), None, "op.invalid_parent"),
        (ParentRef::Node(artboard), Some(5), "op.index_out_of_range"),
    ];
    for (parent, index, code) in cases {
        let error = session
            .dispatch(Command::InsertNode {
                node: new_node("Rectangle", rectangle()),
                parent,
                index,
            })
            .unwrap_err();
        assert_eq!(error.code, code);
        assert_eq!(snapshot(&session), before);
    }
}

#[test]
fn t14_commands_without_a_document_fail() {
    let mut session = Session::new(SessionConfig::default(), Box::new(SequentialHost::new()));
    for command in [
        Command::DeleteNodes { ids: None },
        Command::Undo,
        Command::Redo,
    ] {
        let error = session.dispatch(command).unwrap_err();
        assert_eq!(error.code, codes::NO_DOCUMENT);
    }
}

#[test]
fn t14_delete_nodes_defaults_to_the_selection_and_acts_on_ancestors_only() {
    let (mut session, artboard) = session_with_document();
    let container = insert(&mut session, "Group", group(), artboard);
    let inner = insert(&mut session, "Rectangle", rectangle(), container);
    let loose = insert(&mut session, "Rectangle", rectangle(), artboard);

    let command = Command::DeleteNodes {
        ids: Some(vec![inner, loose, container]),
    };
    let resolution = resolve(&mut session, &command).unwrap();
    assert_eq!(
        resolution.ops,
        [
            Op::RemoveNode { id: container },
            Op::RemoveNode { id: loose }
        ]
    );
    assert_eq!(resolution.label, counted("command.delete_nodes", 2));

    // From the selection, which `InsertNode` set to `loose`.
    session
        .dispatch(Command::DeleteNodes { ids: None })
        .unwrap();
    assert!(doc_has_not(&session, loose));
    assert!(session.selection().is_empty());
    assert_eq!(
        undo_label(&session),
        Some(counted("command.delete_nodes", 1))
    );

    let error = session
        .dispatch(Command::DeleteNodes { ids: None })
        .unwrap_err();
    assert_eq!(error.code, codes::NOTHING_SELECTED);

    session.dispatch(Command::Undo).unwrap();
    assert_eq!(children(&session, artboard), [container, loose]);
    assert_eq!(session.selection(), [loose]);
}

#[test]
fn t14_an_unknown_id_fails_with_node_not_found() {
    let (mut session, artboard) = session_with_document();
    insert(&mut session, "Rectangle", rectangle(), artboard);
    let before = snapshot(&session);
    let missing = NodeId::from_raw(0xdead);
    for command in [
        Command::DeleteNodes {
            ids: Some(vec![artboard, missing]),
        },
        Command::SetProps {
            ids: Some(vec![missing]),
            patch: PropPatch::default(),
        },
        Command::Reorder {
            ids: Some(vec![missing]),
            to: ReorderTarget::Front,
        },
    ] {
        let error = session.dispatch(command).unwrap_err();
        assert_eq!(error.code, "op.node_not_found");
        assert_eq!(
            error.params.unwrap()["node"],
            crate::protocol::ErrorParam::Text(missing.to_string())
        );
        assert_eq!(snapshot(&session), before);
    }
}

#[test]
fn t14_an_explicit_empty_id_list_changes_nothing_and_records_nothing() {
    let (mut session, artboard) = session_with_document();
    insert(&mut session, "Rectangle", rectangle(), artboard);
    let before = snapshot(&session);
    let outcome = session
        .dispatch(Command::DeleteNodes { ids: Some(vec![]) })
        .unwrap();
    assert!(outcome.created.is_empty());
    assert_eq!(snapshot(&session), before);
}

fn opacity(value: f32) -> PropPatch {
    let mut patch = PropPatch::default();
    patch.common.opacity = Some(value);
    patch
}

#[test]
fn t14_set_props_patches_each_node_and_keeps_the_selection() {
    let (mut session, artboard) = session_with_document();
    let a = insert(&mut session, "Rectangle", rectangle(), artboard);
    let b = insert(&mut session, "Rectangle", rectangle(), artboard);
    let command = Command::SetProps {
        ids: Some(vec![b, a]),
        patch: opacity(0.25),
    };
    let resolution = resolve(&mut session, &command).unwrap();
    assert_eq!(
        resolution.ops,
        [
            Op::SetProps {
                id: a,
                patch: opacity(0.25)
            },
            Op::SetProps {
                id: b,
                patch: opacity(0.25)
            },
        ]
    );
    assert_eq!(resolution.selection, None);

    session.dispatch(command).unwrap();
    for id in [a, b] {
        assert!((doc(&session).node(id).unwrap().opacity() - 0.25).abs() < f32::EPSILON);
    }
    assert_eq!(session.selection(), [b]);
    assert_eq!(undo_label(&session), Some(counted("command.set_props", 2)));
    session.dispatch(Command::Undo).unwrap();
    assert!((doc(&session).node(a).unwrap().opacity() - 1.0).abs() < f32::EPSILON);
}

#[test]
fn t14_set_props_with_a_mismatched_kind_fails_as_a_whole() {
    let (mut session, artboard) = session_with_document();
    let shape = insert(&mut session, "Rectangle", rectangle(), artboard);
    let container = insert(&mut session, "Group", group(), artboard);
    let before = snapshot(&session);
    let patch = PropPatch {
        kind: Some(KindPatch::Shape(ShapePatch::default())),
        ..PropPatch::default()
    };
    let error = session
        .dispatch(Command::SetProps {
            ids: Some(vec![shape, container]),
            patch,
        })
        .unwrap_err();
    assert_eq!(error.code, "op.kind_mismatch");
    assert_eq!(
        error.params.unwrap()["opIndex"],
        crate::protocol::ErrorParam::Number(1.0)
    );
    assert_eq!(snapshot(&session), before);
}

/// Four rectangles `[a, b, c, d]` in the artboard, back to front.
fn four() -> (Session, NodeId, [NodeId; 4]) {
    let (mut session, artboard) = session_with_document();
    let ids = [0; 4].map(|_| insert(&mut session, "Rectangle", rectangle(), artboard));
    (session, artboard, ids)
}

fn reorder(session: &mut Session, ids: &[NodeId], to: ReorderTarget) -> Resolution {
    let command = Command::Reorder {
        ids: Some(ids.to_vec()),
        to,
    };
    let resolution = resolve(session, &command).unwrap();
    session.dispatch(command).unwrap();
    resolution
}

#[test]
fn t14_reorder_forward_and_backward_step_past_untargeted_siblings() {
    let (mut session, artboard, [a, b, c, d]) = four();
    let resolution = reorder(&mut session, &[b], ReorderTarget::Forward);
    assert_eq!(children(&session, artboard), [a, c, b, d]);
    assert_eq!(resolution.ops.len(), 1);
    assert_eq!(resolution.label, counted("command.reorder", 1));

    // Adjacent targets move together; one already at the front stays.
    reorder(&mut session, &[b, d], ReorderTarget::Forward);
    assert_eq!(children(&session, artboard), [a, c, b, d]);
    // Each passes its nearest untargeted sibling: `c` passes `b`, not `d`.
    reorder(&mut session, &[a, c], ReorderTarget::Forward);
    assert_eq!(children(&session, artboard), [b, a, c, d]);

    reorder(&mut session, &[a, c], ReorderTarget::Backward);
    assert_eq!(children(&session, artboard), [a, c, b, d]);
    let resolution = reorder(&mut session, &[a], ReorderTarget::Backward);
    assert!(resolution.ops.is_empty());
    assert_eq!(children(&session, artboard), [a, c, b, d]);
}

#[test]
fn t14_reorder_front_and_back_keep_relative_order() {
    let (mut session, artboard, [a, b, c, d]) = four();
    reorder(&mut session, &[c, a], ReorderTarget::Front);
    assert_eq!(children(&session, artboard), [b, d, a, c]);
    reorder(&mut session, &[c, a], ReorderTarget::Back);
    assert_eq!(children(&session, artboard), [a, c, b, d]);
    // Already at the back: no ops, no history step.
    let steps = session.history().state();
    let resolution = reorder(&mut session, &[a, c], ReorderTarget::Back);
    assert!(resolution.ops.is_empty());
    assert_eq!(session.history().state(), steps);

    session.dispatch(Command::Undo).unwrap();
    assert_eq!(children(&session, artboard), [b, d, a, c]);
}

#[test]
fn t14_reorder_into_another_parent_keeps_world_transforms() {
    let (mut session, artboard) = session_with_document();
    let container = insert(&mut session, "Group", group(), artboard);
    let rotated = Affine::translate((40.0, 30.0)) * Affine::rotate(0.5) * Affine::scale(2.0);
    let mut patch = PropPatch::default();
    patch.common.transform = Some(rotated);
    session
        .dispatch(Command::SetProps {
            ids: Some(vec![container]),
            patch,
        })
        .unwrap();
    let kept = insert(&mut session, "Rectangle", rectangle(), container);
    let a = insert(&mut session, "Rectangle", rectangle(), artboard);
    let mut patch = PropPatch::default();
    patch.common.transform = Some(Affine::translate((100.0, 200.0)));
    session
        .dispatch(Command::SetProps {
            ids: Some(vec![a]),
            patch,
        })
        .unwrap();
    let b = insert(&mut session, "Rectangle", rectangle(), artboard);
    let world =
        |session: &Session, id| doc(session).local_to_page(id).unwrap() * Point::new(3.0, 4.0);
    let before = [world(&session, a), world(&session, b)];

    reorder(
        &mut session,
        &[b, a],
        ReorderTarget::Into {
            parent: ParentRef::Node(container),
            index: 0,
        },
    );
    assert_eq!(children(&session, container), [a, b, kept]);
    assert_eq!(children(&session, artboard), [container]);
    let after = [world(&session, a), world(&session, b)];
    for (before, after) in before.iter().zip(after) {
        assert!((*before - after).hypot() < 1e-9, "{before:?} → {after:?}");
    }
    doc(&session).validate().unwrap();

    session.dispatch(Command::Undo).unwrap();
    assert_eq!(children(&session, artboard), [container, a, b]);
    assert_eq!(
        doc(&session).node(a).unwrap().transform(),
        Affine::translate((100.0, 200.0))
    );
}

#[test]
fn t14_reorder_into_the_same_parent_moves_without_transform_changes() {
    let (mut session, artboard, [a, b, c, d]) = four();
    let resolution = reorder(
        &mut session,
        &[d, a],
        ReorderTarget::Into {
            parent: ParentRef::Node(artboard),
            index: 1,
        },
    );
    assert_eq!(children(&session, artboard), [b, a, d, c]);
    assert!(
        resolution
            .ops
            .iter()
            .all(|op| matches!(op, Op::MoveNode { .. }))
    );
}

#[test]
fn t14_reorder_into_errors_change_nothing() {
    let (mut session, artboard) = session_with_document();
    let container = insert(&mut session, "Group", group(), artboard);
    let inner = insert(&mut session, "Rectangle", rectangle(), container);
    let before = snapshot(&session);
    let cases = [
        (
            vec![inner],
            ParentRef::Node(NodeId::from_raw(0xdead)),
            0,
            "op.parent_not_found",
        ),
        (
            vec![inner],
            ParentRef::Node(artboard),
            3,
            "op.index_out_of_range",
        ),
        (
            vec![container],
            ParentRef::Node(inner),
            0,
            "op.invalid_parent",
        ),
        (
            vec![container],
            ParentRef::Node(container),
            0,
            "op.would_create_cycle",
        ),
    ];
    for (ids, parent, index, code) in cases {
        let error = session
            .dispatch(Command::Reorder {
                ids: Some(ids),
                to: ReorderTarget::Into { parent, index },
            })
            .unwrap_err();
        assert_eq!(error.code, code, "{parent:?}");
        assert_eq!(snapshot(&session), before);
    }
}

#[test]
fn t14_undo_and_redo_with_empty_stacks_fail() {
    let (mut session, _) = session_with_document();
    assert_eq!(
        session.dispatch(Command::Undo).unwrap_err().code,
        "history.nothing_to_undo"
    );
    assert_eq!(
        session.dispatch(Command::Redo).unwrap_err().code,
        "history.nothing_to_redo"
    );
}

#[test]
fn t14_new_document_clears_history_and_selection() {
    let (mut session, artboard) = session_with_document();
    insert(&mut session, "Rectangle", rectangle(), artboard);
    session
        .dispatch(Command::NewDocument {
            name: "Other".to_owned(),
            page_name: "Page 1".to_owned(),
            artboard_name: "Artboard".to_owned(),
            artboard_size: [10.0, 10.0],
            background: None,
        })
        .unwrap();
    assert!(session.selection().is_empty());
    assert!(!session.history().state().can_undo);
}

#[test]
fn t14_labels_are_the_documented_codes() {
    assert_eq!(
        LABELS,
        [
            "command.insert_node",
            "command.delete_nodes",
            "command.set_props",
            "command.reorder",
            "command.group",
            "command.ungroup",
            "command.duplicate",
            "command.import_image",
            "command.edit_text",
            "command.move",
            "command.resize",
            "command.rotate",
            "command.flip",
            "command.align",
            "command.distribute",
            "command.paste",
            "command.set_document_name",
            "command.add_adjustment",
            "command.remove_adjustment",
            "command.reorder_adjustment",
            "command.set_adjustment",
            "command.toggle_adjustment",
            "command.reset_adjustments",
            "command.add_guide",
            "command.move_guide",
            "command.remove_guide",
            "command.clear_guides",
            "command.add_page",
            "command.duplicate_page",
            "command.rename_page",
            "command.delete_page",
            "command.move_page",
            "command.add_artboard"
        ]
    );
}

fn select(session: &mut Session, ids: &[NodeId], mode: SelectMode) {
    session
        .dispatch(Command::Select {
            ids: ids.to_vec(),
            mode,
        })
        .unwrap();
}

#[test]
fn select_modes_combine_with_the_selection_in_document_order() {
    let (mut session, _artboard, [a, b, c, d]) = four();
    select(&mut session, &[c, a], SelectMode::Replace);
    assert_eq!(session.selection(), [a, c]);
    select(&mut session, &[d, a], SelectMode::Add);
    assert_eq!(session.selection(), [a, c, d]);
    select(&mut session, &[a, b, b], SelectMode::Toggle);
    assert_eq!(session.selection(), [b, c, d]);
    select(&mut session, &[c, a], SelectMode::Remove);
    assert_eq!(session.selection(), [b, d]);
    select(&mut session, &[], SelectMode::Replace);
    assert!(session.selection().is_empty());
}

#[test]
fn select_is_not_a_document_change_and_not_undoable() {
    let (mut session, _artboard, [a, _, c, _]) = four();
    let revision = doc(&session).revision();
    let history = session.history().state();
    select(&mut session, &[a], SelectMode::Replace);
    assert_eq!(doc(&session).revision(), revision);
    assert_eq!(session.history().state(), history);
    // Undo reverts the last insert, not the selection change, and restores
    // the selection before that step: the node inserted before it.
    session.dispatch(Command::Undo).unwrap();
    assert_eq!(session.selection(), [c]);
}

#[test]
fn select_of_an_unknown_node_fails_and_changes_nothing() {
    let (mut session, _artboard, [a, ..]) = four();
    select(&mut session, &[a], SelectMode::Replace);
    let before = snapshot(&session);
    let error = session
        .dispatch(Command::Select {
            ids: vec![NodeId::from_raw(0xdead)],
            mode: SelectMode::Add,
        })
        .unwrap_err();
    assert_eq!(error.code, "op.node_not_found");
    assert_eq!(snapshot(&session), before);
}

#[test]
fn select_without_a_document() {
    let mut session = Session::new(SessionConfig::default(), Box::new(SequentialHost::new()));
    session
        .dispatch(Command::Select {
            ids: vec![],
            mode: SelectMode::Replace,
        })
        .unwrap();
    let error = session
        .dispatch(Command::Select {
            ids: vec![NodeId::from_raw(1)],
            mode: SelectMode::Replace,
        })
        .unwrap_err();
    assert_eq!(error.code, codes::NO_DOCUMENT);
}

#[test]
fn undo_drops_restored_selection_entries_that_no_longer_exist() {
    let (mut session, _artboard, [a, b, ..]) = four();
    select(&mut session, &[a, b], SelectMode::Replace);
    session
        .dispatch(Command::SetProps {
            ids: None,
            patch: opacity(0.5),
        })
        .unwrap();
    // `b` removed outside history, as a remote change would.
    let doc = session.document.as_mut().unwrap();
    let tx = Transaction {
        id: TransactionId::generate(&mut session.ids),
        origin: Origin {
            actor: session.actor,
            session: session.id,
            kind: OriginKind::Remote,
        },
        base_revision: doc.revision(),
        ops: vec![Op::RemoveNode { id: b }],
        label: Label::new("test"),
        undoable: true,
    };
    doc.apply_transaction(&tx, ApplyMode::Strict, &mut session.ids)
        .unwrap();

    session.dispatch(Command::Undo).unwrap();
    assert_eq!(session.selection(), [a]);
}
