//! Fonts through the host (SPEC-TYP-001 step 8): `LoadFont` at first use, once
//! per file; relayout, bounds and frames after the reply; failures as notices;
//! `EditText`, `RegisterFont`, `ListFonts` and `DocumentInfo.missingFonts`.

#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "test helpers: a failure fails the test"
)]

use chromavel_core::{BlendMode, ExtensionMap, TextData, TextStyle};

use super::*;
use crate::host::LocalHost;
use crate::protocol::{
    HostReply, HostRequest, HostRequestId, NewNode, Query, QueryResult, ViewModelKind,
    ViewModelPatch, codes,
};

fn session() -> (Session, NodeId) {
    let mut session = Session::new(SessionConfig::default(), Box::new(SequentialHost::new()));
    let artboard = session
        .dispatch(Command::NewDocument {
            name: "Poster".to_owned(),
            page_name: "Page 1".to_owned(),
            artboard_name: "Artboard".to_owned(),
            artboard_size: [400.0, 200.0],
            background: None,
        })
        .unwrap()
        .created[0];
    session.drain_events();
    (session, artboard)
}

fn text_node(content: &str) -> NewNode {
    NewNode {
        name: "Text".to_owned(),
        transform: [1.0, 0.0, 0.0, 1.0, 10.0, 20.0],
        opacity: 1.0,
        blend_mode: BlendMode::Normal,
        visible: true,
        locked: false,
        kind: NodeKind::Text(TextData::new(content, TextStyle::new("Inter"))),
        extensions: ExtensionMap::new(),
    }
}

fn insert(session: &mut Session, artboard: NodeId, content: &str) -> NodeId {
    session
        .dispatch(Command::InsertNode {
            node: text_node(content),
            parent: ParentRef::Node(artboard),
            index: None,
        })
        .unwrap()
        .created[0]
}

fn font_files(requests: &[(HostRequestId, HostRequest)]) -> Vec<&str> {
    requests
        .iter()
        .filter_map(|(_, request)| match request {
            HostRequest::LoadFont { file } => Some(file.as_str()),
            HostRequest::Job { .. } => None,
        })
        .collect()
}

fn selection_bounds(session: &Session) -> Option<f64> {
    match session.query(&Query::GetViewModel {
        model: ViewModelKind::Selection,
    }) {
        Ok(QueryResult::ViewModel {
            patch: ViewModelPatch::Selection { state, .. },
        }) => state.bounds.map(|bounds| bounds.width),
        other => panic!("unexpected {other:?}"),
    }
}

#[test]
fn text_asks_for_its_bundled_font_once() {
    let (mut session, artboard) = session();
    insert(&mut session, artboard, "Hello");
    let requests = session.take_host_requests();
    assert_eq!(font_files(&requests), ["Inter-Variable.ttf"]);
    // Another text in the same family asks for nothing more.
    insert(&mut session, artboard, "World");
    assert!(session.take_host_requests().is_empty());
}

#[test]
fn a_loaded_font_lays_the_text_out_and_gives_it_bounds() {
    let (mut session, artboard) = session();
    insert(&mut session, artboard, "Hello");
    let before = selection_bounds(&session).unwrap();
    let mut host = LocalHost::default();
    host.run(&mut session);
    assert!(session.typesetter().registry().has_family("Inter"));
    let after = selection_bounds(&session).unwrap();
    // Without fonts the text is five missing-glyph boxes; with Inter it is laid out.
    assert!((after - before).abs() > 1.0, "{before} → {after}");
    // The selection view model followed the font.
    assert!(session.drain_events().iter().any(|event| matches!(
        event,
        EngineEvent::ViewModel {
            patch: ViewModelPatch::Selection { .. }
        }
    )));
}

#[test]
fn fallback_fonts_load_on_demand() {
    let (mut session, artboard) = session();
    let mut host = LocalHost::default();
    insert(&mut session, artboard, "Hello");
    host.run(&mut session);
    insert(&mut session, artboard, "שלום");
    let requests = session.take_host_requests();
    assert_eq!(font_files(&requests), ["NotoSansHebrew-Variable.ttf"]);
    for (id, request) in requests {
        let HostRequest::LoadFont { file } = request else {
            continue;
        };
        let bytes = std::fs::read(LocalHost::repository_fonts().join(file)).unwrap();
        session.host_reply(id, HostReply::Font { bytes });
    }
    assert!(
        session
            .typesetter()
            .registry()
            .has_family("Noto Sans Hebrew")
    );
}

#[test]
fn a_font_the_host_cannot_load_is_a_notice() {
    let (mut session, artboard) = session();
    let mut host = LocalHost::default();
    host.fonts = None;
    insert(&mut session, artboard, "Hello");
    session.drain_events();
    host.run(&mut session);
    let notices: Vec<EngineError> = session
        .drain_events()
        .into_iter()
        .filter_map(|event| match event {
            EngineEvent::Notice { notice } => Some(notice),
            EngineEvent::ViewModel { .. }
            | EngineEvent::FrameStats { .. }
            | EngineEvent::DocumentDirty { .. }
            | EngineEvent::Progress { .. } => None,
        })
        .collect();
    assert_eq!(notices.len(), 1);
    assert_eq!(notices[0].code, codes::FONT_UNAVAILABLE);
    // Not asked for again.
    insert(&mut session, artboard, "Again");
    assert!(session.take_host_requests().is_empty());
}

#[test]
fn bytes_that_are_not_a_font_are_refused() {
    let (mut session, artboard) = session();
    insert(&mut session, artboard, "Hello");
    session.drain_events();
    let (id, _) = session.take_host_requests().remove(0);
    session.host_reply(
        id,
        HostReply::Font {
            bytes: b"not a font".to_vec(),
        },
    );
    let events = session.drain_events();
    assert!(matches!(
        &events[..],
        [EngineEvent::Notice { notice }] if notice.code == codes::FONT_INVALID
    ));
}

#[test]
fn the_host_reads_only_bundled_file_names() {
    let host = LocalHost::default();
    assert!(matches!(
        host.load_font("../../Cargo.toml"),
        HostReply::Failed { error } if error.code == codes::FONT_UNAVAILABLE
    ));
    assert!(matches!(
        host.load_font("Inter-Variable.ttf"),
        HostReply::Font { .. }
    ));
}

#[test]
fn a_host_without_a_directory_answers_from_the_bytes_it_was_given() {
    let mut host = LocalHost::default();
    host.fonts = None;
    host.font_bytes.insert(
        "Inter-Variable.ttf".to_owned(),
        std::sync::Arc::new(vec![1, 2, 3]),
    );
    // A name outside the bundled set is refused even when given.
    host.font_bytes
        .insert("Other.ttf".to_owned(), std::sync::Arc::new(vec![4]));
    assert!(matches!(
        host.load_font("Inter-Variable.ttf"),
        HostReply::Font { bytes } if bytes == [1, 2, 3]
    ));
    for file in ["Other.ttf", "NotoSansSC-Regular.otf"] {
        assert!(matches!(
            host.load_font(file),
            HostReply::Failed { error } if error.code == codes::FONT_UNAVAILABLE
        ));
    }
}

fn content(session: &Session, id: NodeId) -> String {
    match session.document().unwrap().node(id).unwrap().kind() {
        NodeKind::Text(text) => text.content().to_owned(),
        _ => panic!("not text"),
    }
}

fn edit(id: NodeId, start: u32, end: u32, insert: &str) -> Command {
    Command::EditText {
        id,
        range: [start, end],
        insert: insert.to_owned(),
    }
}

#[test]
fn edit_text_replaces_a_range_in_one_undo_step() {
    let (mut session, artboard) = session();
    let id = insert(&mut session, artboard, "Hello world");
    session.dispatch(edit(id, 6, 11, "there")).unwrap();
    assert_eq!(content(&session, id), "Hello there");
    assert_eq!(
        session.history().state().undo_label.map(|label| label.code),
        Some("command.edit_text".to_owned())
    );
    session.dispatch(Command::Undo).unwrap();
    assert_eq!(content(&session, id), "Hello world");
    session.dispatch(Command::Redo).unwrap();
    assert_eq!(content(&session, id), "Hello there");
}

#[test]
fn edit_text_needs_grapheme_boundaries_and_a_text_node() {
    let (mut session, artboard) = session();
    // "e" + combining acute: one grapheme of three bytes.
    let id = insert(&mut session, artboard, "Cafe\u{301}!");
    for [start, end] in [[4, 5], [5, 5], [6, 3], [0, 99]] {
        let error = session.dispatch(edit(id, start, end, "x")).unwrap_err();
        assert_eq!(error.code, codes::TEXT_INVALID_OFFSET, "{start}..{end}");
    }
    session.dispatch(edit(id, 3, 6, "é")).unwrap();
    assert_eq!(content(&session, id), "Café!");
    let error = session.dispatch(edit(artboard, 0, 0, "x")).unwrap_err();
    assert_eq!(error.code, "op.kind_mismatch");
}

#[test]
fn register_font_answers_its_faces_and_is_allowed_read_only() {
    let mut session = Session::new(
        SessionConfig {
            read_only: true,
            ..SessionConfig::default()
        },
        Box::new(SequentialHost::new()),
    );
    let bytes =
        std::fs::read(LocalHost::repository_fonts().join("JetBrainsMono-Variable.ttf")).unwrap();
    let outcome = session.dispatch(Command::RegisterFont { bytes }).unwrap();
    assert_eq!(
        outcome.fonts,
        [crate::protocol::FontFace {
            family: "JetBrains Mono".to_owned(),
            weight: [100, 800],
            italic: false,
        }]
    );
    let error = session
        .dispatch(Command::RegisterFont {
            bytes: b"OTTO not really".to_vec(),
        })
        .unwrap_err();
    assert_eq!(error.code, codes::FONT_INVALID);
}

#[test]
fn list_fonts_offers_registered_and_bundled_families() {
    let (mut session, artboard) = session();
    insert(&mut session, artboard, "Hello");
    LocalHost::default().run(&mut session);
    let Ok(QueryResult::Fonts { families }) = session.query(&Query::ListFonts) else {
        panic!("no fonts");
    };
    let names: Vec<&str> = families.iter().map(|family| family.name.as_str()).collect();
    assert_eq!(names, ["Inter", "JetBrains Mono", "Source Serif 4"]);
    // Inter is loaded, with its upright face; the others load at first use.
    assert_eq!(families[0].faces.len(), 1);
    assert!(families[1].faces.is_empty() && families[1].bundled);
}

#[test]
fn document_info_lists_missing_families() {
    let (mut session, artboard) = session();
    let id = insert(&mut session, artboard, "Hello");
    let patch = chromavel_core::PropPatch {
        kind: Some(chromavel_core::KindPatch::Text(chromavel_core::TextPatch {
            style: Some(TextStyle::new("Comic Neue")),
            ..chromavel_core::TextPatch::default()
        })),
        ..chromavel_core::PropPatch::default()
    };
    session
        .dispatch(Command::SetProps {
            ids: Some(vec![id]),
            patch,
        })
        .unwrap();
    let Ok(QueryResult::ViewModel {
        patch: ViewModelPatch::DocumentInfo { state, .. },
    }) = session.query(&Query::GetViewModel {
        model: ViewModelKind::DocumentInfo,
    })
    else {
        panic!("no document info");
    };
    assert_eq!(state.unwrap().missing_fonts, ["Comic Neue"]);
}
