//! The session skeleton and `NewDocument` (SPEC-ENG-003 step 7; T-14 for
//! `NewDocument`).

use chromavel_core::{Color, NodeKind, OpError, OpErrorCode, Paint, ParentRef, Subject};

use super::*;
use crate::protocol::{ErrorParam, codes};

fn session() -> Session {
    Session::new(SessionConfig::default(), Box::new(SequentialHost::new()))
}

fn new_document(size: [f64; 2], background: Option<Paint>) -> Command {
    Command::NewDocument {
        name: "Poster".to_owned(),
        page_name: "Page 1".to_owned(),
        artboard_name: "Artboard".to_owned(),
        artboard_size: size,
        background,
    }
}

#[test]
fn a_new_session_has_no_document() {
    assert!(session().document().is_none());
}

#[test]
fn t14_new_document_creates_one_page_with_one_numbered_artboard() {
    let mut session = session();
    let red = Paint::Solid(Color::new(1.0, 0.0, 0.0, 1.0));

    let outcome = session
        .dispatch(new_document([1080.0, 1350.0], Some(red.clone())))
        .unwrap();

    let doc = session.document().unwrap();
    doc.validate().unwrap();
    assert_eq!(doc.name(), "Poster");
    let [page] = doc.pages() else {
        panic!("expected one page, got {:?}", doc.pages());
    };
    assert_eq!(doc.page(*page).unwrap().name(), "Page 1");
    let [artboard] = doc.children(ParentRef::Page(*page)) else {
        panic!("expected one artboard");
    };
    assert_eq!(outcome.created, vec![*artboard]);
    assert_eq!(doc.node_count(), 1);
    let node = doc.node(*artboard).unwrap();
    assert_eq!(node.name(), "Artboard 1");
    assert_eq!(node.transform(), chromavel_core::Affine::IDENTITY);
    let NodeKind::Artboard(data) = node.kind() else {
        panic!("expected an artboard, got {:?}", node.kind());
    };
    assert_eq!(data.size(), Size::new(1080.0, 1350.0));
    assert_eq!(data.background(), Some(&red));
}

#[test]
fn t14_new_document_with_a_transparent_background() {
    let mut session = session();
    session
        .dispatch(new_document([100.0, 100.0], None))
        .unwrap();
    let doc = session.document().unwrap();
    let artboard = doc.children(ParentRef::Page(doc.pages()[0]))[0];
    let NodeKind::Artboard(data) = doc.node(artboard).unwrap().kind() else {
        panic!("expected an artboard");
    };
    assert_eq!(data.background(), None);
}

#[test]
fn t14_new_document_replaces_the_open_document() {
    let mut session = session();
    session
        .dispatch(new_document([100.0, 100.0], None))
        .unwrap();
    let first = session.document().unwrap().id();
    session
        .dispatch(new_document([200.0, 200.0], None))
        .unwrap();
    let doc = session.document().unwrap();
    assert_ne!(doc.id(), first);
    assert_eq!(doc.node_count(), 1);
}

#[test]
fn t14_an_invalid_artboard_size_fails_and_changes_nothing() {
    let mut session = session();
    for size in [
        [0.0, 100.0],
        [100.0, -1.0],
        [f64::NAN, 100.0],
        [f64::INFINITY, 1.0],
    ] {
        let error = session.dispatch(new_document(size, None)).unwrap_err();
        assert_eq!(error.code, "op.invalid_value", "{size:?}");
        assert_eq!(error.severity, Severity::Error);
        assert!(session.document().is_none(), "{size:?}");
    }
    session
        .dispatch(new_document([100.0, 100.0], None))
        .unwrap();
    let before = session.document().unwrap().clone();
    session
        .dispatch(new_document([0.0, 0.0], None))
        .unwrap_err();
    assert_eq!(session.document(), Some(&before));
}

#[test]
fn identifiers_come_from_the_host() {
    let created = |host: SequentialHost| {
        let mut session = Session::new(SessionConfig::default(), Box::new(host));
        session
            .dispatch(new_document([100.0, 100.0], None))
            .unwrap()
            .created
    };
    // The same host values give the same IDs.
    assert_eq!(
        created(SequentialHost::new()),
        created(SequentialHost::new())
    );
}

#[test]
fn an_unregistered_command_or_query_is_unknown() {
    let mut session = session();
    let error = session.dispatch(Command::Unregistered).unwrap_err();
    assert_eq!(error.code, codes::UNKNOWN_COMMAND);
    let error = session.query(&Query::Unregistered).unwrap_err();
    assert_eq!(error.code, codes::UNKNOWN_COMMAND);
    assert_eq!(
        session.query(&Query::GetEngineInfo).unwrap(),
        QueryResult::EngineInfo(EngineInfo::current())
    );
}

#[test]
fn op_errors_carry_their_op_index_and_subject() {
    let id = NodeId::from_raw(0xab);
    let error = op_error(&OpError::new(OpErrorCode::NodeNotFound, Subject::Node(id)).at_op(2));
    assert_eq!(error.code, "op.node_not_found");
    let params = error.params.unwrap();
    assert_eq!(params["opIndex"], ErrorParam::Number(2.0));
    assert_eq!(params["node"], ErrorParam::Text(id.to_string()));
}
