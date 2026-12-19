//! `LoadDocument` and `SerializeDocument` (SPEC-ENG-004 step 7).

use serde_json::{Value, json};

use super::*;
use crate::protocol::{
    EngineEvent, ErrorParam, LoadReport, Query, QueryResult, ViewModelKind, ViewModelPatch, codes,
};

fn session() -> Session {
    Session::new(SessionConfig::default(), Box::new(SequentialHost::new()))
}

fn serialized(session: &Session) -> Vec<u8> {
    match session.query(&Query::SerializeDocument).unwrap() {
        QueryResult::Document {
            bytes,
            format_version,
        } => {
            assert_eq!(format_version, 1);
            bytes
        }
        other => panic!("not a document: {other:?}"),
    }
}

fn load(session: &mut Session, value: &Value) -> Result<CommandOutcome, EngineError> {
    session.dispatch(Command::LoadDocument {
        bytes: serde_json::to_vec(value).unwrap(),
        format_version: None,
    })
}

fn id(raw: u128) -> String {
    format!("{raw:032x}")
}

fn hand_edited() -> Value {
    json!({
        "id": id(1), "name": "Poster", "future": 1,
        "pages": [{ "id": id(2), "name": "Page 1", "children": [
            { "id": id(3), "kind": "artboard", "name": "A", "size": [100.0, 100.0],
              "clip_content": true, "opacity": 4, "children": [
                { "id": id(4), "kind": "hyperpath", "name": "Mystery", "sides": 7 },
                { "id": id(5), "kind": "text", "name": "T", "content": "Hi",
                  "style": { "family": "Comic Neue", "weight": 400, "italic": false,
                             "size": 20.0, "fill": { "type": "solid", "color": [0, 0, 0, 1] } },
                  "box": { "mode": "auto_width" }, "align": "start" }
            ] }
        ] }]
    })
}

#[test]
fn serialized_document_loads_back_equal_with_a_clean_report() {
    let mut first = session();
    first
        .dispatch(Command::NewDocument {
            name: "Poster".to_owned(),
            page_name: "Page 1".to_owned(),
            artboard_name: "Artboard".to_owned(),
            artboard_size: [400.0, 200.0],
            background: None,
        })
        .unwrap();
    let bytes = serialized(&first);

    let mut second = session();
    let outcome = second
        .dispatch(Command::LoadDocument {
            bytes: bytes.clone(),
            format_version: Some(1),
        })
        .unwrap();
    assert_eq!(
        outcome.report,
        Some(LoadReport {
            source_version: 1,
            ..LoadReport::default()
        })
    );
    assert_eq!(second.document(), first.document());
    assert_eq!(serialized(&second), bytes);
    // No notice for a clean report.
    assert!(
        !second
            .drain_events()
            .iter()
            .any(|event| matches!(event, EngineEvent::Notice { .. }))
    );
}

#[test]
fn load_replaces_the_document_clears_history_and_reports() {
    let mut session = session();
    session
        .dispatch(Command::NewDocument {
            name: "Old".to_owned(),
            page_name: "P".to_owned(),
            artboard_name: "A".to_owned(),
            artboard_size: [10.0, 10.0],
            background: None,
        })
        .unwrap();
    let old = session.document().unwrap().pages()[0];
    let outcome = load(&mut session, &hand_edited()).unwrap();
    let report = outcome.report.unwrap();
    assert_eq!(report.unknown_kinds, ["hyperpath"]);
    assert_eq!((report.unknown_members, report.clamped), (1, 1));
    assert_eq!(report.missing_fonts, ["Comic Neue"]);
    let document = session.document().unwrap();
    assert_eq!(document.name(), "Poster");
    assert!(document.page(old).is_none());
    assert!(!session.history().state().can_undo);
    assert!(session.selection().is_empty());
    let events = session.drain_events();
    let notice = events
        .iter()
        .find_map(|event| match event {
            EngineEvent::Notice { notice } => Some(notice),
            EngineEvent::ViewModel { .. }
            | EngineEvent::FrameStats { .. }
            | EngineEvent::DocumentDirty { .. }
            | EngineEvent::Progress { .. } => None,
        })
        .unwrap();
    assert_eq!(notice.code, codes::FORMAT_LOAD_REPORT);
    let Ok(QueryResult::ViewModel {
        patch: ViewModelPatch::DocumentInfo { state, .. },
    }) = session.query(&Query::GetViewModel {
        model: ViewModelKind::DocumentInfo,
    })
    else {
        panic!("no document info");
    };
    assert_eq!(state.unwrap().format_version, 1);
    // The unknown data is written back.
    let saved: Value = serde_json::from_slice(&serialized(&session)).unwrap();
    assert_eq!(saved["future"], json!(1));
    assert_eq!(
        saved["pages"][0]["children"][0]["children"][0],
        json!({ "id": id(4), "kind": "hyperpath", "name": "Mystery", "sides": 7 })
    );
}

#[test]
fn failed_loads_change_nothing_and_name_the_versions() {
    let mut session = session();
    let error = session
        .dispatch(Command::LoadDocument {
            bytes: serde_json::to_vec(&hand_edited()).unwrap(),
            format_version: Some(3),
        })
        .unwrap_err();
    assert_eq!(error.code, "format.too_new");
    let params = error.params.unwrap();
    assert_eq!(params["fileVersion"], ErrorParam::Number(3.0));
    assert_eq!(params["supportedVersion"], ErrorParam::Number(1.0));
    assert!(session.document().is_none());

    let error = load(
        &mut session,
        &json!({ "id": id(1), "name": "D", "pages": [] }),
    )
    .unwrap_err();
    assert_eq!(error.code, "format.invalid_document");
    let error = session
        .dispatch(Command::LoadDocument {
            bytes: b"{".to_vec(),
            format_version: None,
        })
        .unwrap_err();
    assert_eq!(error.code, "format.corrupt");
    assert!(session.document().is_none());
    assert_eq!(
        session.query(&Query::SerializeDocument).unwrap_err().code,
        codes::NO_DOCUMENT
    );
}

#[test]
fn read_only_sessions_may_load() {
    let mut session = Session::new(
        SessionConfig {
            read_only: true,
            ..SessionConfig::default()
        },
        Box::new(SequentialHost::new()),
    );
    load(&mut session, &hand_edited()).unwrap();
    assert!(session.document().is_some());
}
