//! View models (SPEC-ENG-003 step 10): patches, revisions, snapshots, and
//! T-4 natively.

use chromavel_core::{
    Affine, BlendMode, ExtensionMap, GroupData, NodeKind, PropPatch, ShapeData, ShapeGeometry,
};

use super::*;
use crate::protocol::{
    LayerRow, NewNode, NodeKindTag, ReorderTarget, SelectMode, ViewModelKind, ViewModelPatch,
    ViewRect, codes,
};

fn new_session() -> Session {
    Session::new(SessionConfig::default(), Box::new(SequentialHost::new()))
}

fn new_document(session: &mut Session) -> NodeId {
    session
        .dispatch(Command::NewDocument {
            name: "Poster".to_owned(),
            page_name: "Page 1".to_owned(),
            artboard_name: "Artboard".to_owned(),
            artboard_size: [1000.0, 1000.0],
            background: None,
        })
        .unwrap()
        .created[0]
}

fn insert(session: &mut Session, kind: NodeKind, parent: NodeId) -> NodeId {
    session
        .dispatch(Command::InsertNode {
            node: NewNode {
                name: "Layer".to_owned(),
                transform: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
                opacity: 1.0,
                blend_mode: BlendMode::Normal,
                visible: true,
                locked: false,
                kind,
                extensions: ExtensionMap::new(),
            },
            parent: ParentRef::Node(parent),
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

fn patches(session: &mut Session) -> Vec<ViewModelPatch> {
    session
        .drain_events()
        .into_iter()
        .filter_map(|event| match event {
            EngineEvent::ViewModel { patch } => Some(patch),
            // Autosave's signal (SPEC-EDT-009 FR-12), tested in dirty_tests.
            EngineEvent::DocumentDirty { .. } => None,
            other => panic!("unexpected event {other:?}"),
        })
        .collect()
}

fn layer_patch(patches: &[ViewModelPatch]) -> &ViewModelPatch {
    let found: Vec<&ViewModelPatch> = patches
        .iter()
        .filter(|patch| matches!(patch, ViewModelPatch::LayerTree { .. }))
        .collect();
    assert_eq!(found.len(), 1, "{patches:?}");
    found[0]
}

fn snapshot(session: &Session, model: ViewModelKind) -> ViewModelPatch {
    match session.query(&Query::GetViewModel { model }).unwrap() {
        QueryResult::ViewModel { patch } => patch,
        other => panic!("unexpected {other:?}"),
    }
}

fn rows(session: &Session) -> Vec<LayerRow> {
    match snapshot(session, ViewModelKind::LayerTree) {
        ViewModelPatch::LayerTree {
            reset: Some(rows), ..
        } => rows,
        other => panic!("unexpected {other:?}"),
    }
}

#[test]
fn a_new_session_has_empty_models_at_revision_zero() {
    let session = new_session();
    assert_eq!(
        snapshot(&session, ViewModelKind::LayerTree),
        ViewModelPatch::LayerTree {
            revision: 0,
            reset: Some(Vec::new()),
            upsert: None,
            remove: None,
            order: None,
        }
    );
    assert_eq!(
        snapshot(&session, ViewModelKind::DocumentInfo),
        ViewModelPatch::DocumentInfo {
            revision: 0,
            state: None
        }
    );
}

#[test]
fn new_document_sends_every_model_in_full_and_snapshots_do_not_advance() {
    let mut session = new_session();
    let artboard = new_document(&mut session);
    let sent = patches(&mut session);
    assert_eq!(sent.len(), 11);
    let ViewModelPatch::DocumentInfo {
        revision: 1,
        state: Some(info),
    } = &sent[0]
    else {
        panic!("expected DocumentInfo first, got {:?}", sent[0]);
    };
    assert_eq!(info.name, "Poster");
    assert_eq!(info.revision, "1");
    assert_eq!(info.pages.len(), 1);
    assert_eq!(info.artboards[0].id, artboard);
    assert_eq!(info.artboards[0].name, "Artboard 1");
    assert_eq!(info.artboards[0].size, [1000.0, 1000.0]);
    assert_eq!(&sent[1], &snapshot(&session, ViewModelKind::LayerTree));
    assert_eq!(&sent[2], &snapshot(&session, ViewModelKind::Selection));
    assert_eq!(&sent[3], &snapshot(&session, ViewModelKind::History));
    assert_eq!(&sent[4], &snapshot(&session, ViewModelKind::Viewport));
    assert_eq!(&sent[5], &snapshot(&session, ViewModelKind::Tool));
    assert_eq!(&sent[6], &snapshot(&session, ViewModelKind::Guides));
    assert_eq!(&sent[7], &snapshot(&session, ViewModelKind::ViewOptions));
    assert_eq!(&sent[8], &snapshot(&session, ViewModelKind::Rulers));
    assert_eq!(&sent[9], &snapshot(&session, ViewModelKind::Pages));
    assert_eq!(
        &sent[10],
        &snapshot(&session, ViewModelKind::ArtboardLabels)
    );
    // A snapshot keeps the revision.
    assert_eq!(&sent[0], &snapshot(&session, ViewModelKind::DocumentInfo));

    // A second `NewDocument` resets every model again, one revision up.
    new_document(&mut session);
    let again = patches(&mut session);
    assert_eq!(again.len(), 11);
    assert!(matches!(
        again[1],
        ViewModelPatch::LayerTree {
            revision: 2,
            reset: Some(_),
            ..
        }
    ));
}

#[test]
fn layer_rows_list_children_front_to_back_in_pre_order() {
    let mut session = new_session();
    let artboard = new_document(&mut session);
    let back = insert(&mut session, rectangle(), artboard);
    let group = insert(&mut session, NodeKind::Group(GroupData::new()), artboard);
    let inner = insert(&mut session, rectangle(), group);
    let rows = rows(&session);
    let summary: Vec<(NodeId, u32, u32, bool)> = rows
        .iter()
        .map(|row| (row.id, row.depth, row.index, row.has_children))
        .collect();
    assert_eq!(
        summary,
        [
            (artboard, 0, 0, true),
            (group, 1, 1, true),
            (inner, 2, 0, false),
            (back, 1, 0, false),
        ]
    );
    assert_eq!(rows[1].kind, NodeKindTag::Group);
    assert_eq!(rows[1].parent, ParentRef::Node(artboard));
    assert_eq!(rows[1].name, "Layer 2");
}

/// A document with `count` rectangles in its artboard, events drained.
fn many(count: usize) -> (Session, NodeId, Vec<NodeId>) {
    let mut session = new_session();
    let artboard = new_document(&mut session);
    let ids = (0..count)
        .map(|_| insert(&mut session, rectangle(), artboard))
        .collect();
    session.drain_events();
    (session, artboard, ids)
}

#[test]
fn t4_renaming_one_of_1000_nodes_sends_one_small_row() {
    let (mut session, _artboard, ids) = many(1000);
    let mut patch = PropPatch::default();
    patch.common.name = Some("Renamed".to_owned());
    session
        .dispatch(Command::SetProps {
            ids: Some(vec![ids[500]]),
            patch,
        })
        .unwrap();
    let sent = patches(&mut session);
    let layer = layer_patch(&sent);
    let ViewModelPatch::LayerTree {
        reset: None,
        upsert: Some(upsert),
        remove: None,
        order: None,
        ..
    } = layer
    else {
        panic!("unexpected {layer:?}");
    };
    assert_eq!(upsert.len(), 1);
    assert_eq!(upsert[0].name, "Renamed");
    let size = serde_json::to_string(layer).unwrap().len();
    assert!(size < 1024, "{size} bytes");
    // The selection did not change; history did.
    assert!(
        !sent
            .iter()
            .any(|p| matches!(p, ViewModelPatch::Selection { .. }))
    );
    assert!(
        sent.iter()
            .any(|p| matches!(p, ViewModelPatch::History { .. }))
    );
}

#[test]
fn t4_insert_move_and_remove_send_only_changed_rows_and_the_order() {
    let (mut session, artboard, ids) = many(1000);

    // Insert at the front: the new row, and the artboard's row is unchanged.
    let added = insert(&mut session, rectangle(), artboard);
    let sent = patches(&mut session);
    let ViewModelPatch::LayerTree {
        upsert: Some(upsert),
        remove: None,
        order: Some(order),
        ..
    } = layer_patch(&sent)
    else {
        panic!("unexpected {sent:?}");
    };
    assert_eq!(upsert.iter().map(|row| row.id).collect::<Vec<_>>(), [added]);
    assert_eq!(order.len(), 1002);
    assert_eq!(order[1], added);

    // Move the back-most to the front: every row's index changes.
    session
        .dispatch(Command::Reorder {
            ids: Some(vec![ids[0]]),
            to: ReorderTarget::Front,
        })
        .unwrap();
    let sent = patches(&mut session);
    let ViewModelPatch::LayerTree {
        upsert: Some(upsert),
        order: Some(order),
        ..
    } = layer_patch(&sent)
    else {
        panic!("unexpected {sent:?}");
    };
    assert_eq!(upsert.len(), 1001);
    assert_eq!(order[1], ids[0]);

    // Move the front-most one step back: only the two swapped rows.
    session
        .dispatch(Command::Reorder {
            ids: Some(vec![ids[0]]),
            to: ReorderTarget::Backward,
        })
        .unwrap();
    let sent = patches(&mut session);
    let ViewModelPatch::LayerTree {
        upsert: Some(upsert),
        order: Some(_),
        ..
    } = layer_patch(&sent)
    else {
        panic!("unexpected {sent:?}");
    };
    assert_eq!(upsert.len(), 2);

    // Remove the front-most: one removal, no sibling's index changes.
    session
        .dispatch(Command::DeleteNodes {
            ids: Some(vec![added]),
        })
        .unwrap();
    let sent = patches(&mut session);
    let ViewModelPatch::LayerTree {
        upsert,
        remove: Some(remove),
        order: Some(order),
        ..
    } = layer_patch(&sent)
    else {
        panic!("unexpected {sent:?}");
    };
    assert_eq!(remove, &[added]);
    assert_eq!(upsert, &None);
    assert_eq!(order.len(), 1001);
}

#[test]
fn revisions_increase_by_one_per_patch_and_failures_send_nothing() {
    let (mut session, _artboard, ids) = many(3);
    let revision = |session: &Session| match snapshot(session, ViewModelKind::LayerTree) {
        ViewModelPatch::LayerTree { revision, .. } => revision,
        _ => unreachable!(),
    };
    let before = revision(&session);
    session
        .dispatch(Command::DeleteNodes {
            ids: Some(vec![ids[0]]),
        })
        .unwrap();
    assert_eq!(revision(&session), before + 1);
    session.drain_events();
    session
        .dispatch(Command::DeleteNodes {
            ids: Some(vec![NodeId::from_raw(0xdead)]),
        })
        .unwrap_err();
    assert!(session.drain_events().is_empty());
    assert_eq!(revision(&session), before + 1);
}

#[test]
fn selection_patches_carry_bounds_and_only_changes() {
    let (mut session, _artboard, ids) = many(2);
    let mut patch = PropPatch::default();
    patch.common.transform = Some(Affine::translate((100.0, 50.0)));
    session
        .dispatch(Command::SetProps {
            ids: Some(vec![ids[1]]),
            patch,
        })
        .unwrap();
    session.drain_events();

    session
        .dispatch(Command::Select {
            ids: ids.clone(),
            mode: SelectMode::Replace,
        })
        .unwrap();
    let sent = patches(&mut session);
    assert_eq!(sent.len(), 1);
    let ViewModelPatch::Selection { state, .. } = &sent[0] else {
        panic!("unexpected {sent:?}");
    };
    assert_eq!(state.ids, ids);
    assert_eq!(
        state.bounds,
        Some(ViewRect {
            x: 0.0,
            y: 0.0,
            width: 110.0,
            height: 60.0
        })
    );

    // Adding a node already selected changes nothing and sends nothing.
    session
        .dispatch(Command::Select {
            ids: vec![ids[0]],
            mode: SelectMode::Add,
        })
        .unwrap();
    assert!(session.drain_events().is_empty());

    // Nothing selected: no bounds.
    session
        .dispatch(Command::Select {
            ids: vec![],
            mode: SelectMode::Replace,
        })
        .unwrap();
    let sent = patches(&mut session);
    assert!(matches!(
        &sent[0],
        ViewModelPatch::Selection { state, .. } if state.bounds.is_none() && state.ids.is_empty()
    ));
}

#[test]
fn get_node_props_returns_the_node_in_op_format() {
    let mut session = new_session();
    assert_eq!(
        session
            .query(&Query::GetNodeProps {
                id: NodeId::from_raw(1)
            })
            .unwrap_err()
            .code,
        codes::NO_DOCUMENT
    );
    let artboard = new_document(&mut session);
    let shape = insert(&mut session, rectangle(), artboard);
    let QueryResult::NodeProps { node } =
        session.query(&Query::GetNodeProps { id: shape }).unwrap()
    else {
        panic!("expected NodeProps");
    };
    assert_eq!(&*node, session.document().unwrap().node(shape).unwrap());
    let json = serde_json::to_value(&node).unwrap();
    assert_eq!(json["kind"], "shape");
    assert_eq!(json["parent"]["node"], artboard.to_string());
    assert_eq!(
        session
            .query(&Query::GetNodeProps {
                id: NodeId::from_raw(0xdead)
            })
            .unwrap_err()
            .code,
        "op.node_not_found"
    );
}
