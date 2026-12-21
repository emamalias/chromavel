//! Remote transactions and observers through the session (SPEC-ENG-003
//! step 14; T-15).

use std::cell::RefCell;
use std::rc::Rc;

use chromavel_core::{
    ApplyOutcome, BlendMode, ExtensionMap, NodeKind, OpErrorCode, PropPatch, RejectReason,
    ShapeData, ShapeGeometry, TransactionId,
};
use proptest::prelude::*;

use super::*;
use crate::protocol::{NewNode, ReorderTarget, ViewModelKind, ViewModelPatch, codes};

fn new_document() -> Command {
    Command::NewDocument {
        name: "Poster".to_owned(),
        page_name: "Page 1".to_owned(),
        artboard_name: "Artboard".to_owned(),
        artboard_size: [1000.0, 1000.0],
        background: None,
    }
}

fn shape() -> NewNode {
    NewNode {
        name: "Ellipse".to_owned(),
        transform: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
        opacity: 1.0,
        blend_mode: BlendMode::Normal,
        visible: true,
        locked: false,
        kind: NodeKind::Shape(ShapeData::new(
            ShapeGeometry::Ellipse,
            Size::new(10.0, 10.0),
        )),
        extensions: ExtensionMap::new(),
    }
}

fn insert(session: &mut Session, parent: NodeId) -> NodeId {
    session
        .dispatch(Command::InsertNode {
            node: shape(),
            parent: ParentRef::Node(parent),
            index: None,
        })
        .unwrap()
        .created[0]
}

/// A session with an artboard holding two shapes, both selected, and its
/// events drained. Every call with the same arguments builds the same
/// session, IDs included.
fn session() -> (Session, NodeId, [NodeId; 2]) {
    let mut session = Session::new(SessionConfig::default(), Box::new(SequentialHost::new()));
    let artboard = session.dispatch(new_document()).unwrap().created[0];
    let a = insert(&mut session, artboard);
    let b = insert(&mut session, artboard);
    session
        .dispatch(Command::Select {
            ids: vec![a, b],
            mode: SelectMode::Replace,
        })
        .unwrap();
    session.drain_events();
    (session, artboard, [a, b])
}

fn opacity(value: f32) -> PropPatch {
    let mut patch = PropPatch::default();
    patch.common.opacity = Some(value);
    patch
}

/// A transaction of another participant, encoded in op format.
pub(super) fn remote(ops: Vec<Op>) -> String {
    let tx = Transaction {
        id: TransactionId::from_raw(0xfeed),
        origin: Origin {
            actor: ActorId::from_raw(0xa),
            session: SessionId::from_raw(0xb),
            kind: OriginKind::Remote,
        },
        base_revision: chromavel_core::Revision(0),
        ops,
        label: Label::new("remote"),
        undoable: true,
    };
    serde_json::to_string(&tx).unwrap()
}

fn undo_steps(session: &Session) -> usize {
    let mut history = session.history().clone();
    let mut doc = session.document().unwrap().clone();
    let mut ids = chromavel_core::SequentialIds::new();
    let mut steps = 0;
    while history.undo(&mut doc, &mut ids).is_ok() {
        steps += 1;
    }
    steps
}

#[test]
fn t15_rejected_transactions_change_nothing() {
    let (mut session, _, [a, _]) = session();
    let valid = remote(vec![Op::SetProps {
        id: a,
        patch: opacity(0.5),
    }]);
    let mut value: serde_json::Value = serde_json::from_str(&valid).unwrap();
    value["ops"][0]["type"] = "teleport_node".into();
    let unknown = value.to_string();
    value["ops"][0]["type"] = "set_props".into();
    value["format"] = 2.into();
    let version = value.to_string();

    let document = session.document().unwrap().clone();
    let revision = document.revision();
    let history = session.history().state();
    let selection = session.selection().to_vec();
    for (encoded, code) in [
        (unknown.as_str(), "sync.unknown_op"),
        (version.as_str(), "sync.version_mismatch"),
        ("{\"format\": 1}", "sync.malformed"),
        ("", "sync.malformed"),
    ] {
        let ApplyOutcome::Rejected(reason) = session.apply_remote(encoded) else {
            panic!("{code} applied");
        };
        assert_eq!(reason.code(), code);
        assert_eq!(session.document(), Some(&document), "{code}");
        assert_eq!(session.document().unwrap().revision(), revision, "{code}");
        assert_eq!(session.history().state(), history, "{code}");
        assert_eq!(session.selection(), selection, "{code}");
        assert!(session.drain_events().is_empty(), "{code}");
    }
}

#[test]
fn t15_without_a_document_a_transaction_is_rejected() {
    let mut session = Session::new(SessionConfig::default(), Box::new(SequentialHost::new()));
    let outcome = session.apply_remote(&remote(vec![]));
    assert_eq!(outcome, ApplyOutcome::Rejected(RejectReason::NoDocument));
    assert_eq!(RejectReason::NoDocument.code(), codes::NO_DOCUMENT);
    assert!(session.document().is_none());
    assert!(session.drain_events().is_empty());
}

#[test]
fn t15_a_remote_transaction_applies_without_a_history_entry() {
    let (mut session, _, [a, _]) = session();
    let steps = undo_steps(&session);
    let outcome = session.apply_remote(&remote(vec![Op::SetProps {
        id: a,
        patch: opacity(0.25),
    }]));
    assert_eq!(outcome, ApplyOutcome::Applied);
    assert_eq!(session.document().unwrap().node(a).unwrap().opacity(), 0.25);
    assert_eq!(undo_steps(&session), steps);
    // Undo reverts the local insert of the second shape, not the remote change.
    session.dispatch(Command::Undo).unwrap();
    assert_eq!(session.document().unwrap().node(a).unwrap().opacity(), 0.25);
}

#[test]
fn t15_a_missing_target_is_skipped_in_tolerant_mode() {
    let (mut session, _, _) = session();
    let missing = NodeId::from_raw(0xdead);
    let outcome = session.apply_remote(&remote(vec![Op::RemoveNode { id: missing }]));
    assert!(matches!(outcome, ApplyOutcome::AppliedWithAdjustments(_)));
}

#[test]
fn t15_deleted_nodes_leave_the_selection_with_one_selection_patch() {
    let (mut session, _, [a, b]) = session();
    session.apply_remote(&remote(vec![Op::RemoveNode { id: a }]));
    assert_eq!(session.selection(), [b]);
    let selections: Vec<_> = session
        .drain_events()
        .into_iter()
        .filter_map(|event| match event {
            EngineEvent::ViewModel {
                patch: ViewModelPatch::Selection { state, .. },
            } => Some(state),
            _ => None,
        })
        .collect();
    assert_eq!(selections.len(), 1);
    assert_eq!(selections[0].ids, [b]);
}

/// The state of each model, without the models' own revision counters,
/// which count patches and so differ between the two sessions.
fn snapshots(session: &Session) -> Vec<serde_json::Value> {
    let models = [
        ViewModelKind::DocumentInfo,
        ViewModelKind::LayerTree,
        ViewModelKind::Selection,
    ];
    let snapshot = |model| match session.query(&Query::GetViewModel { model }) {
        Ok(QueryResult::ViewModel { patch }) => {
            let mut value = serde_json::to_value(patch).unwrap();
            value.as_object_mut().unwrap().remove("revision");
            value
        }
        other => panic!("{other:?}"),
    };
    models.into_iter().map(snapshot).collect()
}

/// Every transaction `session` reports from now on, encoded.
fn record(session: &mut Session) -> Rc<RefCell<Vec<String>>> {
    let log = Rc::new(RefCell::new(Vec::new()));
    let sink = Rc::clone(&log);
    session.subscribe_transactions(Box::new(move |tx| {
        sink.borrow_mut().push(serde_json::to_string(tx).unwrap());
    }));
    log
}

#[test]
fn t15_view_models_match_those_of_the_same_ops_applied_locally() {
    let (mut local, _, [a, b]) = session();
    let (mut replica, _, _) = session();
    let log = record(&mut local);
    local
        .dispatch(Command::DeleteNodes { ids: Some(vec![a]) })
        .unwrap();
    local
        .dispatch(Command::SetProps {
            ids: Some(vec![b]),
            patch: opacity(0.5),
        })
        .unwrap();
    // The local delete cleared the selection; the replica's keeps `b`.
    local
        .dispatch(Command::Select {
            ids: vec![b],
            mode: SelectMode::Replace,
        })
        .unwrap();
    for encoded in log.borrow().iter() {
        assert_eq!(replica.apply_remote(encoded), ApplyOutcome::Applied);
    }
    assert_eq!(replica.document(), local.document());
    assert_eq!(replica.selection(), [b]);
    assert_eq!(snapshots(&replica), snapshots(&local));
}

#[test]
fn t15_a_remote_transaction_keeps_the_active_interactions_preview() {
    // SPEC-COL-001 T-7 (FR-12): the preview is applied again over the new
    // state, and committing it gives one step that undo reverts to that state.
    let (mut session, _, [a, b]) = session();
    let steps = undo_steps(&session);
    session
        .dispatch(Command::BeginInteraction { interaction: 4 })
        .unwrap();
    session
        .dispatch(Command::UpdateInteraction {
            interaction: 4,
            ids: Some(vec![a]),
            patch: opacity(0.5),
        })
        .unwrap();
    session.apply_remote(&remote(vec![Op::SetProps {
        id: b,
        patch: opacity(0.75),
    }]));
    let doc = session.document().unwrap();
    assert_eq!(doc.node(a).unwrap().opacity(), 0.5);
    assert_eq!(doc.node(b).unwrap().opacity(), 0.75);
    session
        .dispatch(Command::CommitInteraction { interaction: 4 })
        .unwrap();
    assert_eq!(undo_steps(&session), steps + 1);
    session.dispatch(Command::Undo).unwrap();
    let doc = session.document().unwrap();
    assert_eq!(doc.node(a).unwrap().opacity(), 1.0);
    assert_eq!(
        doc.node(b).unwrap().opacity(),
        0.75,
        "the remote change stays"
    );
}

#[test]
fn t15_a_remote_deletion_of_the_previewed_node_cancels_the_interaction() {
    // SPEC-COL-001 T-7 (FR-12).
    let (mut session, _, [a, b]) = session();
    let steps = undo_steps(&session);
    session
        .dispatch(Command::BeginInteraction { interaction: 4 })
        .unwrap();
    session
        .dispatch(Command::UpdateInteraction {
            interaction: 4,
            ids: Some(vec![a]),
            patch: opacity(0.5),
        })
        .unwrap();
    session.apply_remote(&remote(vec![Op::RemoveNode { id: a }]));
    let doc = session.document().unwrap();
    assert!(doc.node(a).is_none());
    assert_eq!(doc.node(b).unwrap().opacity(), 1.0);
    let error = session
        .dispatch(Command::CommitInteraction { interaction: 4 })
        .unwrap_err();
    assert_eq!(error.code, codes::NO_INTERACTION);
    assert_eq!(undo_steps(&session), steps);
}

#[test]
fn t15_remote_apply_is_allowed_in_a_read_only_session() {
    let config = SessionConfig {
        read_only: true,
        ..SessionConfig::default()
    };
    let mut session = Session::new(config, Box::new(SequentialHost::new()));
    let artboard = session.dispatch(new_document()).unwrap().created[0];
    let outcome = session.apply_remote(&remote(vec![Op::SetProps {
        id: artboard,
        patch: opacity(0.5),
    }]));
    assert_eq!(outcome, ApplyOutcome::Applied);
}

#[test]
fn t15_observers_skip_previews_cancelled_interactions_and_remote_transactions() {
    let (mut session, _, [a, _]) = session();
    let log = record(&mut session);
    let update = |session: &mut Session, value| {
        session
            .dispatch(Command::UpdateInteraction {
                interaction: 1,
                ids: Some(vec![a]),
                patch: opacity(value),
            })
            .unwrap();
    };
    session
        .dispatch(Command::BeginInteraction { interaction: 1 })
        .unwrap();
    update(&mut session, 0.5);
    update(&mut session, 0.4);
    session
        .dispatch(Command::CancelInteraction { interaction: 1 })
        .unwrap();
    session.apply_remote(&remote(vec![Op::SetProps {
        id: a,
        patch: opacity(0.9),
    }]));
    assert!(log.borrow().is_empty());
    session
        .dispatch(Command::BeginInteraction { interaction: 1 })
        .unwrap();
    update(&mut session, 0.3);
    update(&mut session, 0.2);
    session
        .dispatch(Command::CommitInteraction { interaction: 1 })
        .unwrap();
    session.dispatch(Command::Undo).unwrap();
    session.dispatch(Command::Redo).unwrap();
    assert_eq!(log.borrow().len(), 3, "commit, undo, redo");
}

#[test]
fn t15_a_failed_command_reports_nothing() {
    let (mut session, _, _) = session();
    let log = record(&mut session);
    let missing = NodeId::from_raw(0xdead);
    let error = session
        .dispatch(Command::DeleteNodes {
            ids: Some(vec![missing]),
        })
        .unwrap_err();
    assert_eq!(error.code, OpErrorCode::NodeNotFound.as_str());
    assert!(log.borrow().is_empty());
}

/// One step of a random session script.
#[derive(Clone, Debug)]
enum Step {
    Insert(usize),
    Opacity(usize, f32),
    Delete(usize),
    Group(usize),
    Duplicate(usize),
    Front(usize),
    Undo,
    Redo,
    /// Begins an interaction on a node, with this many previews.
    Begin(usize, Vec<f32>),
    Commit,
    Cancel,
}

fn step() -> impl Strategy<Value = Step> {
    let pick = 0..64_usize;
    let value = (0_u8..=100).prop_map(|v| f32::from(v) / 100.0);
    prop_oneof![
        pick.clone().prop_map(Step::Insert),
        (pick.clone(), value.clone()).prop_map(|(p, v)| Step::Opacity(p, v)),
        pick.clone().prop_map(Step::Delete),
        pick.clone().prop_map(Step::Group),
        pick.clone().prop_map(Step::Duplicate),
        pick.clone().prop_map(Step::Front),
        Just(Step::Undo),
        Just(Step::Redo),
        (pick, prop::collection::vec(value, 0..3)).prop_map(|(p, v)| Step::Begin(p, v)),
        Just(Step::Commit),
        Just(Step::Cancel),
    ]
}

/// Runs `step` on `session`; errors are part of the script.
fn run(session: &mut Session, step: &Step) {
    let nodes = resolvers::document_order(session.document().unwrap());
    if nodes.is_empty() {
        return;
    }
    let node = |pick: usize| nodes[pick % nodes.len()];
    let one = |pick: usize| Some(vec![node(pick)]);
    let _ = match step.clone() {
        Step::Insert(p) => session.dispatch(Command::InsertNode {
            node: shape(),
            parent: ParentRef::Node(node(p)),
            index: None,
        }),
        Step::Opacity(p, v) => session.dispatch(Command::SetProps {
            ids: one(p),
            patch: opacity(v),
        }),
        Step::Delete(p) => session.dispatch(Command::DeleteNodes { ids: one(p) }),
        Step::Group(p) => session.dispatch(Command::Group {
            ids: Some(vec![node(p), node(p + 1)]),
            name: "Group".to_owned(),
        }),
        Step::Duplicate(p) => session.dispatch(Command::Duplicate { ids: one(p) }),
        Step::Front(p) => session.dispatch(Command::Reorder {
            ids: one(p),
            to: ReorderTarget::Front,
        }),
        Step::Undo => session.dispatch(Command::Undo),
        Step::Redo => session.dispatch(Command::Redo),
        Step::Begin(p, values) => {
            let begun = session.dispatch(Command::BeginInteraction { interaction: 1 });
            for value in values {
                let _ = session.dispatch(Command::UpdateInteraction {
                    interaction: 1,
                    ids: one(p),
                    patch: opacity(value),
                });
            }
            begun
        }
        Step::Commit => session.dispatch(Command::CommitInteraction { interaction: 1 }),
        Step::Cancel => session.dispatch(Command::CancelInteraction { interaction: 1 }),
    };
}

fn cases() -> u32 {
    std::env::var("CHROMAVEL_PROPTEST_CASES")
        .ok()
        .and_then(|cases| cases.parse().ok())
        .unwrap_or(128)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(cases()))]

    /// SPEC-COL-001 T-6 and T-8 through the session: a replica fed the
    /// reported transactions equals the session's document.
    #[test]
    fn t15_a_replica_fed_the_reported_transactions_stays_equal(
        script in prop::collection::vec(step(), 1..40),
    ) {
        let (mut local, _, _) = session();
        let (mut replica, _, _) = session();
        let log = record(&mut local);
        for step in &script {
            run(&mut local, step);
        }
        // An interaction still active is committed, as the next command would.
        let _ = local.dispatch(Command::CommitInteraction { interaction: 1 });
        for encoded in log.borrow().iter() {
            let outcome = replica.apply_remote(encoded);
            prop_assert!(!matches!(outcome, ApplyOutcome::Rejected(_)), "{outcome:?}");
        }
        prop_assert_eq!(replica.document(), local.document());
    }
}
