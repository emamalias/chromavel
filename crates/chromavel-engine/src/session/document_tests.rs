//! Autosave's signal and the document's name (SPEC-EDT-009 T-1, T-2).

use chromavel_core::{
    ApplyOutcome, BlendMode, ExtensionMap, NodeKind, PropPatch, ShapeData, ShapeGeometry,
    TransactionId,
};

use super::*;
use crate::protocol::{NewNode, SelectMode, ViewModelKind, ViewModelPatch, codes};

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
        name: "Rectangle".to_owned(),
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

fn session_with(config: SessionConfig) -> (Session, NodeId, NodeId) {
    let mut session = Session::new(config, Box::new(SequentialHost::new()));
    let artboard = session.dispatch(new_document()).unwrap().created[0];
    let shape = session
        .dispatch(Command::InsertNode {
            node: shape(),
            parent: ParentRef::Node(artboard),
            index: None,
        })
        .unwrap()
        .created[0];
    session.drain_events();
    (session, artboard, shape)
}

fn session() -> (Session, NodeId, NodeId) {
    session_with(SessionConfig::default())
}

fn revision(session: &Session) -> String {
    session.document().unwrap().revision().0.to_string()
}

/// The revisions of the `DocumentDirty` events queued since the last drain.
/// Each comes after every view-model patch of its message.
fn dirty(session: &mut Session) -> Vec<String> {
    let events = session.drain_events();
    if let Some(first) = events
        .iter()
        .position(|event| matches!(event, EngineEvent::DocumentDirty { .. }))
    {
        assert!(
            events[first..]
                .iter()
                .all(|event| !matches!(event, EngineEvent::ViewModel { .. })),
            "DocumentDirty comes after the patches: {events:?}"
        );
    }
    events
        .into_iter()
        .filter_map(|event| match event {
            EngineEvent::DocumentDirty { revision } => Some(revision),
            _ => None,
        })
        .collect()
}

fn opacity(value: f32) -> PropPatch {
    let mut patch = PropPatch::default();
    patch.common.opacity = Some(value);
    patch
}

#[test]
fn t1_a_document_change_sends_one_event_with_the_revision() {
    let (mut session, _, shape) = session();
    session
        .dispatch(Command::SetProps {
            ids: Some(vec![shape]),
            patch: opacity(0.5),
        })
        .unwrap();
    assert_eq!(dirty(&mut session), [revision(&session)]);

    session.dispatch(Command::Undo).unwrap();
    assert_eq!(dirty(&mut session), [revision(&session)]);
    session.dispatch(Command::Redo).unwrap();
    assert_eq!(dirty(&mut session), [revision(&session)]);
}

#[test]
fn t1_opening_a_document_sends_none() {
    let mut session = Session::new(SessionConfig::default(), Box::new(SequentialHost::new()));
    session.dispatch(new_document()).unwrap();
    assert!(dirty(&mut session).is_empty());

    let (source, _, _) = session_with(SessionConfig::default());
    let QueryResult::Document {
        bytes,
        format_version,
    } = source.query(&Query::SerializeDocument).unwrap()
    else {
        panic!("a document");
    };
    session
        .dispatch(Command::LoadDocument {
            bytes,
            format_version: Some(format_version),
        })
        .unwrap();
    assert!(dirty(&mut session).is_empty());
}

#[test]
fn t1_selection_viewport_tool_queries_and_rejections_send_none() {
    let (mut session, _, shape) = session();
    session
        .dispatch(Command::Select {
            ids: vec![shape],
            mode: SelectMode::Replace,
        })
        .unwrap();
    session.dispatch(Command::SelectAll).unwrap();
    session
        .dispatch(Command::ZoomBy {
            factor: 2.0,
            anchor: None,
        })
        .unwrap();
    session
        .dispatch(Command::SetTool {
            tool: "chromavel.tool.hand".to_owned(),
        })
        .unwrap();
    session.query(&Query::SerializeDocument).unwrap();
    session
        .query(&Query::GetViewModel {
            model: ViewModelKind::DocumentInfo,
        })
        .unwrap();
    session
        .dispatch(Command::SetProps {
            ids: Some(vec![NodeId::from_raw(0xdead)]),
            patch: opacity(0.1),
        })
        .unwrap_err();
    assert!(dirty(&mut session).is_empty());
}

#[test]
fn t1_previews_commits_and_cancellations_each_send_one() {
    let (mut session, _, shape) = session();
    session
        .dispatch(Command::BeginInteraction { interaction: 1 })
        .unwrap();
    assert!(dirty(&mut session).is_empty(), "an empty preview");
    for value in [0.4, 0.3] {
        session
            .dispatch(Command::UpdateInteraction {
                interaction: 1,
                ids: Some(vec![shape]),
                patch: opacity(value),
            })
            .unwrap();
        assert_eq!(dirty(&mut session), [revision(&session)], "a preview");
    }
    session
        .dispatch(Command::CommitInteraction { interaction: 1 })
        .unwrap();
    assert_eq!(dirty(&mut session), [revision(&session)], "the commit");

    session
        .dispatch(Command::BeginInteraction { interaction: 2 })
        .unwrap();
    session
        .dispatch(Command::UpdateInteraction {
            interaction: 2,
            ids: Some(vec![shape]),
            patch: opacity(0.9),
        })
        .unwrap();
    session.drain_events();
    session
        .dispatch(Command::CancelInteraction { interaction: 2 })
        .unwrap();
    assert_eq!(dirty(&mut session), [revision(&session)], "the cancel");

    // An interaction that previewed nothing commits nothing.
    session
        .dispatch(Command::BeginInteraction { interaction: 3 })
        .unwrap();
    session
        .dispatch(Command::CommitInteraction { interaction: 3 })
        .unwrap();
    assert!(dirty(&mut session).is_empty());
}

#[test]
fn t1_a_remote_transaction_sends_one() {
    let (mut session, _, shape) = session();
    let tx = Transaction {
        id: TransactionId::from_raw(0xfeed),
        origin: Origin {
            actor: ActorId::from_raw(0xa),
            session: SessionId::from_raw(0xb),
            kind: OriginKind::Remote,
        },
        base_revision: chromavel_core::Revision(0),
        ops: vec![Op::SetProps {
            id: shape,
            patch: opacity(0.2),
        }],
        label: Label::new("remote"),
        undoable: true,
    };
    let outcome = session.apply_remote(&serde_json::to_string(&tx).unwrap());
    assert!(matches!(outcome, ApplyOutcome::Applied), "{outcome:?}");
    assert_eq!(dirty(&mut session), [revision(&session)]);
}

#[test]
fn t1_the_wire_form() {
    let event = EngineEvent::DocumentDirty {
        revision: "42".to_owned(),
    };
    assert_eq!(
        serde_json::to_value(&event).unwrap(),
        serde_json::json!({ "type": "DocumentDirty", "revision": "42" })
    );
}

fn name(session: &Session) -> String {
    let QueryResult::ViewModel {
        patch: ViewModelPatch::DocumentInfo {
            state: Some(info), ..
        },
    } = session
        .query(&Query::GetViewModel {
            model: ViewModelKind::DocumentInfo,
        })
        .unwrap()
    else {
        panic!("document info");
    };
    info.name
}

#[test]
fn t2_set_document_name_is_one_undoable_step() {
    let (mut session, _, _) = session();
    session
        .dispatch(Command::SetDocumentName {
            name: "  Spring sale \n".to_owned(),
        })
        .unwrap();
    assert_eq!(name(&session), "Spring sale", "trimmed");
    let state = session.history().state();
    assert_eq!(
        state.undo_label.as_ref().map(|label| label.code.as_str()),
        Some("command.set_document_name")
    );
    assert_eq!(dirty(&mut session).len(), 1);

    session.dispatch(Command::Undo).unwrap();
    assert_eq!(name(&session), "Poster");
    session.dispatch(Command::Redo).unwrap();
    assert_eq!(name(&session), "Spring sale");
}

#[test]
fn t2_the_op_is_set_document_props() {
    let (mut session, _, _) = session();
    let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let sink = std::rc::Rc::clone(&seen);
    session.subscribe_transactions(Box::new(move |tx: &Transaction| {
        sink.borrow_mut().push(tx.ops.clone());
    }));
    session
        .dispatch(Command::SetDocumentName {
            name: "Renamed".to_owned(),
        })
        .unwrap();
    let seen = seen.borrow();
    assert_eq!(seen.len(), 1);
    assert!(matches!(
        seen[0].as_slice(),
        [Op::SetDocumentProps { patch }] if patch.name.as_deref() == Some("Renamed")
    ));
}

#[test]
fn t2_invalid_and_unchanged_names_record_nothing() {
    let (mut session, _, _) = session();
    let before = session.history().state();
    for invalid in [String::new(), " \t ".to_owned(), "x".repeat(201)] {
        let error = session
            .dispatch(Command::SetDocumentName { name: invalid })
            .unwrap_err();
        assert_eq!(error.code, codes::INVALID_DOCUMENT_NAME);
    }
    session
        .dispatch(Command::SetDocumentName {
            name: "Poster".to_owned(),
        })
        .unwrap();
    assert_eq!(session.history().state(), before, "the same name");
    assert!(dirty(&mut session).is_empty());
    session
        .dispatch(Command::SetDocumentName {
            name: "é".repeat(200),
        })
        .unwrap();
    assert_eq!(name(&session).chars().count(), 200, "200 characters fit");
}

#[test]
fn t2_read_only_and_no_document() {
    let config = SessionConfig {
        read_only: true,
        ..SessionConfig::default()
    };
    let mut session = Session::new(config, Box::new(SequentialHost::new()));
    session.dispatch(new_document()).unwrap();
    let error = session
        .dispatch(Command::SetDocumentName {
            name: "Renamed".to_owned(),
        })
        .unwrap_err();
    assert_eq!(error.code, codes::READ_ONLY);

    let mut empty = Session::new(SessionConfig::default(), Box::new(SequentialHost::new()));
    let error = empty
        .dispatch(Command::SetDocumentName {
            name: "Renamed".to_owned(),
        })
        .unwrap_err();
    assert_eq!(error.code, codes::NO_DOCUMENT);
}
