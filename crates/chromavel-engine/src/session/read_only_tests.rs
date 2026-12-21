//! Read-only sessions and memory stats (SPEC-ENG-003 step 13; T-6).

use chromavel_core::{BlendMode, ExtensionMap, NodeKind, PropPatch, ShapeData, ShapeGeometry};

use super::*;
use crate::protocol::{
    BoxAnchor, FlipAxis, NewNode, ReorderTarget, ViewModelKind, ViewModelPatch, codes,
};

fn new_document() -> Command {
    Command::NewDocument {
        name: "Poster".to_owned(),
        page_name: "Page 1".to_owned(),
        artboard_name: "Artboard".to_owned(),
        artboard_size: [1000.0, 1000.0],
        background: None,
    }
}

fn session(read_only: bool) -> (Session, NodeId) {
    let config = SessionConfig {
        read_only,
        ..SessionConfig::default()
    };
    let mut session = Session::new(config, Box::new(SequentialHost::new()));
    let artboard = session.dispatch(new_document()).unwrap().created[0];
    session.drain_events();
    (session, artboard)
}

fn rectangle() -> NewNode {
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

/// One of each document-changing command, all aimed at `artboard`.
fn mutating(artboard: NodeId) -> Vec<Command> {
    let ids = Some(vec![artboard]);
    let mut patch = PropPatch::default();
    patch.common.opacity = Some(0.5);
    vec![
        Command::InsertNode {
            node: rectangle(),
            parent: ParentRef::Node(artboard),
            index: None,
        },
        Command::DeleteNodes { ids: ids.clone() },
        Command::SetProps {
            ids: ids.clone(),
            patch: patch.clone(),
        },
        Command::Reorder {
            ids: ids.clone(),
            to: ReorderTarget::Front,
        },
        Command::Group {
            ids: ids.clone(),
            name: "Group".to_owned(),
        },
        Command::Ungroup { ids: ids.clone() },
        Command::Duplicate { ids: ids.clone() },
        Command::MoveBy { delta: [1.0, 2.0] },
        Command::ResizeTo {
            size: [50.0, 60.0],
            anchor: None,
        },
        Command::ResizeBy {
            scale: [2.0, 2.0],
            anchor: Some(BoxAnchor::Center),
        },
        Command::RotateBy {
            angle: 90.0,
            center: None,
        },
        Command::Flip {
            axis: FlipAxis::Horizontal,
        },
        Command::Align {
            alignment: crate::protocol::Alignment::Left,
        },
        Command::Distribute {
            axis: crate::protocol::DistributeAxis::Horizontal,
        },
        Command::SetTransform {
            id: artboard,
            position: Some([0.0, 0.0]),
            size: None,
            rotation: None,
        },
        Command::AddPage {
            name: "Page".to_owned(),
            artboard_name: "Artboard".to_owned(),
        },
        Command::DuplicatePage {
            page: None,
            name: "Copy".to_owned(),
        },
        Command::RenamePage {
            page: None,
            name: "Cover".to_owned(),
        },
        Command::DeletePage { page: None },
        Command::ReorderPage {
            page: None,
            index: 0,
        },
        Command::AddArtboard {
            name: "Artboard".to_owned(),
            size: [100.0, 100.0],
        },
        Command::Undo,
        Command::Redo,
        Command::BeginInteraction { interaction: 1 },
        Command::UpdateInteraction {
            interaction: 1,
            ids,
            patch,
        },
        Command::CommitInteraction { interaction: 1 },
        Command::CancelInteraction { interaction: 1 },
    ]
}

#[test]
fn t6_a_read_only_session_rejects_every_document_changing_command() {
    let (mut session, artboard) = session(true);
    session
        .dispatch(Command::Select {
            ids: vec![artboard],
            mode: SelectMode::Replace,
        })
        .unwrap();
    session.drain_events();
    let document = session.document().unwrap().clone();
    let history = session.history().state();
    for command in mutating(artboard) {
        let name = format!("{command:?}");
        let error = session.dispatch(command).unwrap_err();
        assert_eq!(error.code, codes::READ_ONLY, "{name}");
        assert_eq!(session.document(), Some(&document), "{name}");
        assert_eq!(session.history().state(), history, "{name}");
        assert_eq!(session.selection(), [artboard], "{name}");
        assert!(session.drain_events().is_empty(), "{name}");
    }
}

#[test]
fn t6_a_writable_session_accepts_the_same_commands() {
    // The same list, so a rejection above is due to the mode alone.
    let (mut session, artboard) = session(false);
    let first = mutating(artboard).remove(0);
    session.dispatch(first).unwrap();
    session.dispatch(Command::Undo).unwrap();
    session.dispatch(Command::Redo).unwrap();
    session
        .dispatch(Command::BeginInteraction { interaction: 1 })
        .unwrap();
    session
        .dispatch(Command::CancelInteraction { interaction: 1 })
        .unwrap();
}

#[test]
fn t6_read_only_allows_opening_documents_selecting_and_queries() {
    let (mut session, artboard) = session(true);
    session
        .dispatch(Command::Select {
            ids: vec![artboard],
            mode: SelectMode::Replace,
        })
        .unwrap();
    assert_eq!(session.selection(), [artboard]);
    session
        .query(&Query::GetNodeProps { id: artboard })
        .unwrap();
    session.query(&Query::GetMemoryStats).unwrap();
    let replaced = session.dispatch(new_document()).unwrap().created[0];
    assert_ne!(replaced, artboard);
    assert!(session.selection().is_empty());
}

fn read_only_flag(session: &Session) -> bool {
    let Ok(QueryResult::ViewModel {
        patch: ViewModelPatch::DocumentInfo {
            state: Some(info), ..
        },
    }) = session.query(&Query::GetViewModel {
        model: ViewModelKind::DocumentInfo,
    })
    else {
        panic!("no document info");
    };
    info.read_only
}

#[test]
fn t6_document_info_reports_the_mode() {
    assert!(read_only_flag(&session(true).0));
    assert!(!read_only_flag(&session(false).0));
}

#[test]
fn memory_stats_report_history_and_node_count() {
    let mut session = Session::new(SessionConfig::default(), Box::new(SequentialHost::new()));
    let empty = session.query(&Query::GetMemoryStats).unwrap();
    let budget = History::<Vec<NodeId>>::DEFAULT_BUDGET as u64;
    assert_eq!(
        empty,
        QueryResult::MemoryStats {
            history_bytes: 0,
            history_budget: budget,
            node_count: 0,
            heap_bytes: None,
        }
    );
    let artboard = session.dispatch(new_document()).unwrap().created[0];
    session
        .dispatch(Command::InsertNode {
            node: rectangle(),
            parent: ParentRef::Node(artboard),
            index: None,
        })
        .unwrap();
    let QueryResult::MemoryStats {
        history_bytes,
        history_budget,
        node_count,
        heap_bytes,
    } = session.query(&Query::GetMemoryStats).unwrap()
    else {
        panic!("not memory stats");
    };
    assert_eq!(node_count, 2);
    assert_eq!(history_budget, budget);
    assert_eq!(history_bytes, session.history().memory() as u64);
    assert!(history_bytes > 0);
    assert_eq!(heap_bytes, None);
}
