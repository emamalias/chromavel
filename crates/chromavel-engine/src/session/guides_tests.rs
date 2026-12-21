//! The guide commands and the view options (SPEC-EDT-011 steps 4 – 6; T-6, T-7).

use chromavel_core::{ActorId, Guide, GuideAxis, GuideId, PropPatch, SessionId};

use super::*;
use crate::protocol::{
    EngineEvent, GuideInfo, GuidesState, Query, QueryResult, Unit, ViewModelKind, ViewModelPatch,
    ViewOptions, ViewOptionsPatch, ViewOptionsState, codes,
};

fn new_document() -> Command {
    Command::NewDocument {
        name: "Poster".to_owned(),
        page_name: "Page 1".to_owned(),
        artboard_name: "Artboard".to_owned(),
        artboard_size: [1000.0, 800.0],
        background: None,
    }
}

fn session_with(read_only: bool) -> (Session, NodeId) {
    let config = SessionConfig {
        read_only,
        ..SessionConfig::default()
    };
    let mut session = Session::new(config, Box::new(SequentialHost::new()));
    let artboard = session.dispatch(new_document()).unwrap().created[0];
    session
        .dispatch(Command::SetCanvasSize {
            size: [800.0, 600.0],
            device_pixel_ratio: 1.0,
            pixel_size: [800, 600],
        })
        .unwrap();
    session.drain_events();
    (session, artboard)
}

fn session() -> Session {
    session_with(false).0
}

fn add(session: &mut Session, axis: GuideAxis, position: f64) -> GuideId {
    session
        .dispatch(Command::AddGuide {
            axis,
            position: Some(position),
        })
        .unwrap();
    guides(session).last().unwrap().id()
}

fn guides(session: &Session) -> Vec<Guide> {
    super::guides::guides(session.document().unwrap(), session.active_page().unwrap()).to_vec()
}

fn positions(session: &Session) -> Vec<(GuideAxis, f64)> {
    guides(session)
        .iter()
        .map(|guide| (guide.axis(), guide.position()))
        .collect()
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

fn counted(code: &str, count: usize) -> Label {
    let mut label = Label::new(code);
    label.params.insert("count".to_owned(), count.into());
    label
}

/// The patches of one model among the events queued since the last drain.
fn patches(session: &mut Session, kind: ViewModelKind) -> Vec<ViewModelPatch> {
    session
        .drain_events()
        .into_iter()
        .filter_map(|event| match event {
            EngineEvent::ViewModel { patch } if patch_kind(&patch) == kind => Some(patch),
            _ => None,
        })
        .collect()
}

fn patch_kind(patch: &ViewModelPatch) -> ViewModelKind {
    match patch {
        ViewModelPatch::LayerTree { .. } => ViewModelKind::LayerTree,
        ViewModelPatch::Selection { .. } => ViewModelKind::Selection,
        ViewModelPatch::History { .. } => ViewModelKind::History,
        ViewModelPatch::DocumentInfo { .. } => ViewModelKind::DocumentInfo,
        ViewModelPatch::Viewport { .. } => ViewModelKind::Viewport,
        ViewModelPatch::Tool { .. } => ViewModelKind::Tool,
        ViewModelPatch::Guides { .. } => ViewModelKind::Guides,
        ViewModelPatch::ViewOptions { .. } => ViewModelKind::ViewOptions,
        ViewModelPatch::Rulers { .. } => ViewModelKind::Rulers,
        ViewModelPatch::Pages { .. } => ViewModelKind::Pages,
        ViewModelPatch::ArtboardLabels { .. } => ViewModelKind::ArtboardLabels,
    }
}

fn guides_patch(session: &mut Session) -> Option<GuidesState> {
    let mut found = patches(session, ViewModelKind::Guides);
    assert!(found.len() <= 1);
    found.pop().map(|patch| match patch {
        ViewModelPatch::Guides { state, .. } => state,
        _ => unreachable!(),
    })
}

fn set_options(
    session: &mut Session,
    patch: ViewOptionsPatch,
) -> Result<CommandOutcome, EngineError> {
    session.dispatch(Command::SetViewOptions { options: patch })
}

#[test]
fn t6_add_guide_with_and_without_a_position() {
    let mut session = session();
    set_options(
        &mut session,
        ViewOptionsPatch {
            guides: Some(false),
            ..ViewOptionsPatch::default()
        },
    )
    .unwrap();
    let selection = session.selection().to_vec();
    let viewport = *session.viewport();
    let tool = session.tool_state();
    let steps = undo_steps(&session);
    let id = add(&mut session, GuideAxis::Vertical, 120.5);
    assert_eq!(positions(&session), [(GuideAxis::Vertical, 120.5)]);
    assert_eq!(undo_steps(&session), steps + 1);
    assert_eq!(
        session.history().state().undo_label,
        Some(Label::new("command.add_guide"))
    );
    // An added guide is shown; nothing else changes (FR-21, FR-23).
    assert!(session.view_options().guides);
    assert_eq!(session.selection(), selection);
    assert_eq!(*session.viewport(), viewport);
    assert_eq!(session.tool_state(), tool);
    assert_eq!(guides(&session)[0].id(), id);

    // Without a position: the center of the visible page rectangle, rounded.
    let center = session.viewport().visible_page_rect().center();
    session
        .dispatch(Command::AddGuide {
            axis: GuideAxis::Horizontal,
            position: None,
        })
        .unwrap();
    assert_eq!(
        positions(&session)[1],
        (GuideAxis::Horizontal, center.y.round())
    );
    // In millimeters: a whole millimeter.
    set_options(
        &mut session,
        ViewOptionsPatch {
            unit: Some(Unit::Mm),
            ..ViewOptionsPatch::default()
        },
    )
    .unwrap();
    session
        .dispatch(Command::AddGuide {
            axis: GuideAxis::Vertical,
            position: None,
        })
        .unwrap();
    let mm = 96.0 / 25.4;
    assert_eq!(
        positions(&session)[2],
        (GuideAxis::Vertical, (center.x / mm).round() * mm)
    );
}

#[test]
fn t6_set_remove_and_clear_with_undo_and_redo() {
    let mut session = session();
    let a = add(&mut session, GuideAxis::Vertical, 10.0);
    let b = add(&mut session, GuideAxis::Horizontal, 20.0);
    let c = add(&mut session, GuideAxis::Vertical, 30.0);
    let start = guides(&session);
    let steps = undo_steps(&session);

    session
        .dispatch(Command::SetGuide {
            id: b,
            position: -5.25,
        })
        .unwrap();
    assert_eq!(positions(&session)[1], (GuideAxis::Horizontal, -5.25));
    assert_eq!(
        session.history().state().undo_label,
        Some(Label::new("command.move_guide"))
    );

    session
        .dispatch(Command::RemoveGuides { ids: vec![c, a, c] })
        .unwrap();
    assert_eq!(positions(&session), [(GuideAxis::Horizontal, -5.25)]);
    assert_eq!(
        session.history().state().undo_label,
        Some(counted("command.remove_guide", 2))
    );
    session.dispatch(Command::Undo).unwrap();
    assert_eq!(
        guides(&session).iter().map(Guide::id).collect::<Vec<_>>(),
        [a, b, c]
    );

    session.dispatch(Command::ClearGuides).unwrap();
    assert!(guides(&session).is_empty());
    assert_eq!(
        session.history().state().undo_label,
        Some(counted("command.clear_guides", 3))
    );
    assert_eq!(undo_steps(&session), steps + 2);

    // Undo restores the guides exactly, in their order; redo repeats.
    session.dispatch(Command::Undo).unwrap();
    session.dispatch(Command::Undo).unwrap();
    assert_eq!(guides(&session), start);
    session.dispatch(Command::Redo).unwrap();
    session.dispatch(Command::Redo).unwrap();
    assert!(guides(&session).is_empty());
}

#[test]
fn t6_commands_without_effect_record_nothing() {
    let mut session = session();
    let a = add(&mut session, GuideAxis::Vertical, 10.0);
    let steps = undo_steps(&session);
    let revision = session.document().unwrap().revision();
    session
        .dispatch(Command::SetGuide {
            id: a,
            position: 10.0,
        })
        .unwrap();
    session
        .dispatch(Command::RemoveGuides { ids: Vec::new() })
        .unwrap();
    session
        .dispatch(Command::RemoveGuides { ids: vec![a] })
        .unwrap();
    assert_eq!(undo_steps(&session), steps + 1);
    let revision_after = session.document().unwrap().revision();
    assert_ne!(revision_after, revision);
    session.dispatch(Command::ClearGuides).unwrap();
    assert_eq!(undo_steps(&session), steps + 1);
    assert_eq!(session.document().unwrap().revision(), revision_after);
}

#[test]
fn t6_errors_change_nothing() {
    let mut session = session();
    let a = add(&mut session, GuideAxis::Vertical, 10.0);
    let before = session.document().unwrap().clone();
    let history = session.history().state();
    let missing = GuideId::from_raw(0xdead);
    for (command, code) in [
        (
            Command::SetGuide {
                id: missing,
                position: 1.0,
            },
            codes::GUIDE_NOT_FOUND,
        ),
        (
            Command::RemoveGuides {
                ids: vec![a, missing],
            },
            codes::GUIDE_NOT_FOUND,
        ),
        (
            Command::SetGuide {
                id: a,
                position: f64::NAN,
            },
            codes::GUIDE_INVALID,
        ),
        (
            Command::SetGuide {
                id: a,
                position: 2e9,
            },
            codes::GUIDE_INVALID,
        ),
        (
            Command::AddGuide {
                axis: GuideAxis::Horizontal,
                position: Some(f64::INFINITY),
            },
            codes::GUIDE_INVALID,
        ),
        (
            Command::AddGuide {
                axis: GuideAxis::Horizontal,
                position: Some(-1.5e9),
            },
            codes::GUIDE_INVALID,
        ),
    ] {
        let error = session.dispatch(command).unwrap_err();
        assert_eq!(error.code, code);
        assert_eq!(session.document(), Some(&before), "{code}");
        assert_eq!(session.history().state(), history, "{code}");
    }
    let error = session
        .dispatch(Command::SetGuide {
            id: missing,
            position: 1.0,
        })
        .unwrap_err();
    assert_eq!(
        error.params.unwrap()["guide"],
        crate::protocol::ErrorParam::Text(missing.to_string())
    );
}

#[test]
fn t6_a_page_holds_at_most_a_thousand_guides() {
    let mut session = session();
    for index in 1..chromavel_core::MAX_GUIDES_PER_PAGE {
        add(&mut session, GuideAxis::Vertical, index as f64);
    }
    add(&mut session, GuideAxis::Horizontal, 0.0);
    let error = session
        .dispatch(Command::AddGuide {
            axis: GuideAxis::Horizontal,
            position: Some(1.0),
        })
        .unwrap_err();
    assert_eq!(error.code, codes::GUIDE_LIMIT);
    assert_eq!(guides(&session).len(), chromavel_core::MAX_GUIDES_PER_PAGE);
}

#[test]
fn t6_read_only_and_no_document() {
    let (mut session, _) = session_with(true);
    let commands = [
        Command::AddGuide {
            axis: GuideAxis::Vertical,
            position: None,
        },
        Command::SetGuide {
            id: GuideId::from_raw(1),
            position: 1.0,
        },
        Command::RemoveGuides { ids: Vec::new() },
        Command::ClearGuides,
    ];
    for command in commands.clone() {
        assert_eq!(
            session.dispatch(command).unwrap_err().code,
            codes::READ_ONLY
        );
    }
    assert!(session.drain_events().is_empty());
    // Guides locked do not stop the commands (FR-23).
    let mut session = Session::new(SessionConfig::default(), Box::new(SequentialHost::new()));
    for command in commands {
        assert_eq!(
            session.dispatch(command).unwrap_err().code,
            codes::NO_DOCUMENT
        );
    }
    let mut session = self::session();
    set_options(
        &mut session,
        ViewOptionsPatch {
            guides_locked: Some(true),
            ..ViewOptionsPatch::default()
        },
    )
    .unwrap();
    let a = add(&mut session, GuideAxis::Vertical, 1.0);
    session
        .dispatch(Command::RemoveGuides { ids: vec![a] })
        .unwrap();
}

fn begin_opacity(session: &mut Session, artboard: NodeId, opacity: f32) {
    session
        .dispatch(Command::BeginInteraction { interaction: 1 })
        .unwrap();
    let mut patch = PropPatch::default();
    patch.common.opacity = Some(opacity);
    session
        .dispatch(Command::UpdateInteraction {
            interaction: 1,
            ids: Some(vec![artboard]),
            patch,
        })
        .unwrap();
}

#[test]
fn t6_t7_an_active_interaction_is_committed_by_guides_not_by_options() {
    let (mut session, artboard) = session_with(false);
    let steps = undo_steps(&session);
    begin_opacity(&mut session, artboard, 0.5);
    // The view options leave it open (FR-1).
    set_options(
        &mut session,
        ViewOptionsPatch {
            rulers: Some(true),
            ..ViewOptionsPatch::default()
        },
    )
    .unwrap();
    assert_eq!(undo_steps(&session), steps);
    session
        .dispatch(Command::CommitInteraction { interaction: 1 })
        .unwrap();
    assert_eq!(undo_steps(&session), steps + 1);

    // A guide command commits it first, as a step of its own (FR-23).
    begin_opacity(&mut session, artboard, 0.25);
    add(&mut session, GuideAxis::Vertical, 3.0);
    assert_eq!(undo_steps(&session), steps + 3);
    assert_eq!(
        session
            .dispatch(Command::CommitInteraction { interaction: 1 })
            .unwrap_err()
            .code,
        codes::NO_INTERACTION
    );
}

/// A transaction of another participant, encoded in op format.
fn remote(ops: Vec<Op>) -> String {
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

#[test]
fn t6_guides_view_model_and_document_dirty() {
    let mut session = session();
    let a = add(&mut session, GuideAxis::Vertical, 10.0);
    let events = session.drain_events();
    assert!(
        events
            .iter()
            .any(|event| matches!(event, EngineEvent::DocumentDirty { .. }))
    );
    let state = events
        .into_iter()
        .find_map(|event| match event {
            EngineEvent::ViewModel {
                patch: ViewModelPatch::Guides { state, .. },
            } => Some(state),
            _ => None,
        })
        .unwrap();
    let info = GuideInfo {
        id: a,
        axis: GuideAxis::Vertical,
        position: 10.0,
    };
    assert_eq!(state.guides, [info]);

    // Undone and redone.
    session.dispatch(Command::Undo).unwrap();
    assert_eq!(guides_patch(&mut session).unwrap().guides, []);
    session.dispatch(Command::Redo).unwrap();
    assert_eq!(guides_patch(&mut session).unwrap().guides, [info]);

    // A remote change.
    let page = session.document().unwrap().pages()[0];
    let guide = Guide::new(GuideId::from_raw(0xbeef), GuideAxis::Horizontal, -3.0);
    let outcome = session.apply_remote(&remote(vec![Op::InsertGuide {
        page,
        guide,
        index: 0,
    }]));
    assert_eq!(outcome, chromavel_core::ApplyOutcome::Applied);
    assert_eq!(
        guides_patch(&mut session).unwrap().guides,
        [
            GuideInfo {
                id: GuideId::from_raw(0xbeef),
                axis: GuideAxis::Horizontal,
                position: -3.0,
            },
            info,
        ]
    );
    // A change elsewhere sends no `Guides` patch.
    session.dispatch(Command::SelectAll).unwrap();
    assert_eq!(guides_patch(&mut session), None);
    // The snapshot answers `GetViewModel`.
    let QueryResult::ViewModel { patch } = session
        .query(&Query::GetViewModel {
            model: ViewModelKind::Guides,
        })
        .unwrap()
    else {
        panic!("not a view model");
    };
    assert!(matches!(patch, ViewModelPatch::Guides { state, .. } if state.guides.len() == 2));
}

#[test]
fn t7_defaults_and_patches() {
    let mut session = Session::new(SessionConfig::default(), Box::new(SequentialHost::new()));
    assert_eq!(*session.view_options(), ViewOptions::default());
    let defaults = ViewOptions::default();
    assert!(!defaults.rulers && !defaults.grid && !defaults.guides_locked);
    assert!(defaults.pixel_grid && defaults.guides && defaults.snapping);
    assert!(defaults.snap_guides && defaults.snap_grid && defaults.snap_objects);
    assert_eq!(
        (defaults.unit, defaults.grid_spacing, defaults.grid_major),
        (Unit::Px, 10.0, 10)
    );

    // Without a document, a patch sets only what it names.
    set_options(
        &mut session,
        ViewOptionsPatch {
            grid: Some(true),
            grid_spacing: Some(0.01),
            grid_major: Some(1),
            unit: Some(Unit::Pt),
            ..ViewOptionsPatch::default()
        },
    )
    .unwrap();
    let expected = ViewOptions {
        grid: true,
        grid_spacing: 0.01,
        grid_major: 1,
        unit: Unit::Pt,
        ..ViewOptions::default()
    };
    assert_eq!(*session.view_options(), expected);
    let state = match patches(&mut session, ViewModelKind::ViewOptions).pop() {
        Some(ViewModelPatch::ViewOptions { state, .. }) => state,
        other => panic!("{other:?}"),
    };
    assert_eq!(
        state,
        ViewOptionsState {
            options: expected,
            unit_size: 96.0 / 72.0,
        }
    );
    set_options(
        &mut session,
        ViewOptionsPatch {
            grid_spacing: Some(100_000.0),
            grid_major: Some(100),
            ..ViewOptionsPatch::default()
        },
    )
    .unwrap();
    assert_eq!(session.view_options().grid_spacing, 100_000.0);
    session.drain_events();
    // An empty patch changes nothing and sends nothing.
    set_options(&mut session, ViewOptionsPatch::default()).unwrap();
    assert!(patches(&mut session, ViewModelKind::ViewOptions).is_empty());
}

#[test]
fn t7_invalid_values_change_nothing() {
    let mut session = session();
    let before = *session.view_options();
    for (patch, option) in [
        (Some(0.0), "gridSpacing"),
        (Some(0.009), "gridSpacing"),
        (Some(100_000.5), "gridSpacing"),
        (Some(f64::NAN), "gridSpacing"),
        (Some(f64::INFINITY), "gridSpacing"),
        (Some(-10.0), "gridSpacing"),
    ]
    .map(|(spacing, option)| {
        (
            ViewOptionsPatch {
                grid_spacing: spacing,
                rulers: Some(true),
                ..ViewOptionsPatch::default()
            },
            option,
        )
    })
    .into_iter()
    .chain([0, 101].map(|major| {
        (
            ViewOptionsPatch {
                grid_major: Some(major),
                rulers: Some(true),
                ..ViewOptionsPatch::default()
            },
            "gridMajor",
        )
    })) {
        let error = set_options(&mut session, patch).unwrap_err();
        assert_eq!(error.code, codes::VIEW_INVALID_OPTION);
        assert_eq!(
            error.params.unwrap()["option"],
            crate::protocol::ErrorParam::Text(option.to_owned())
        );
        assert_eq!(*session.view_options(), before);
    }
    assert!(patches(&mut session, ViewModelKind::ViewOptions).is_empty());
}

#[test]
fn t7_kept_across_documents_allowed_read_only_and_not_recorded() {
    let (mut session, _) = session_with(true);
    let revision = session.document().unwrap().revision();
    let history = session.history().state();
    let patch = ViewOptionsPatch {
        rulers: Some(true),
        snapping: Some(false),
        unit: Some(Unit::Cm),
        ..ViewOptionsPatch::default()
    };
    set_options(&mut session, patch).unwrap();
    let expected = *session.view_options();
    assert!(expected.rulers && !expected.snapping);
    // Not a document change: no revision, no step, no `DocumentDirty`.
    assert_eq!(session.document().unwrap().revision(), revision);
    assert_eq!(session.history().state(), history);
    assert!(
        !session
            .drain_events()
            .iter()
            .any(|event| matches!(event, EngineEvent::DocumentDirty { .. }))
    );

    let mut session = self::session();
    set_options(&mut session, patch).unwrap();
    let bytes = match session.query(&Query::SerializeDocument).unwrap() {
        QueryResult::Document { bytes, .. } => bytes,
        other => panic!("{other:?}"),
    };
    session.dispatch(new_document()).unwrap();
    assert_eq!(*session.view_options(), expected);
    session
        .dispatch(Command::LoadDocument {
            bytes,
            format_version: None,
        })
        .unwrap();
    assert_eq!(*session.view_options(), expected);
    // A document open sends the full state, with the options kept.
    let reset = patches(&mut session, ViewModelKind::ViewOptions);
    assert!(matches!(
        reset.last(),
        Some(ViewModelPatch::ViewOptions { state, .. }) if state.options == expected
    ));
}

#[test]
fn t7_unit_size_at_two_resolutions() {
    let mut session = session();
    set_options(
        &mut session,
        ViewOptionsPatch {
            unit: Some(Unit::In),
            ..ViewOptionsPatch::default()
        },
    )
    .unwrap();
    let unit_size = |session: &mut Session| match patches(session, ViewModelKind::ViewOptions).pop()
    {
        Some(ViewModelPatch::ViewOptions { state, .. }) => state.unit_size,
        other => panic!("{other:?}"),
    };
    assert_eq!(unit_size(&mut session), 96.0);
    let bytes = match session.query(&Query::SerializeDocument).unwrap() {
        QueryResult::Document { bytes, .. } => bytes,
        other => panic!("{other:?}"),
    };
    let mut value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    value["dpi"] = 300.0.into();
    session
        .dispatch(Command::LoadDocument {
            bytes: serde_json::to_vec(&value).unwrap(),
            format_version: None,
        })
        .unwrap();
    assert_eq!(unit_size(&mut session), 300.0);
}

#[test]
fn t8_rulers_view_model() {
    let mut session = Session::new(SessionConfig::default(), Box::new(SequentialHost::new()));
    set_options(
        &mut session,
        ViewOptionsPatch {
            rulers: Some(true),
            ..ViewOptionsPatch::default()
        },
    )
    .unwrap();
    // No document: absent (FR-8).
    assert!(patches(&mut session, ViewModelKind::Rulers).is_empty());
    let artboard = session.dispatch(new_document()).unwrap().created[0];
    let rulers = |session: &mut Session| match patches(session, ViewModelKind::Rulers).pop() {
        Some(ViewModelPatch::Rulers { state, .. }) => state,
        other => panic!("{other:?}"),
    };
    let state = rulers(&mut session).unwrap();
    assert_eq!(state.horizontal.selection, None);
    session
        .dispatch(Command::Select {
            ids: vec![artboard],
            mode: SelectMode::Replace,
        })
        .unwrap();
    let state = rulers(&mut session).unwrap();
    let view = *session.viewport();
    let left = view.page_to_screen(chromavel_core::Point::ORIGIN);
    let right = view.page_to_screen(chromavel_core::Point::new(1000.0, 800.0));
    assert_eq!(state.horizontal.selection, Some([left.x, right.x]));
    assert_eq!(state.vertical.selection, Some([left.y, right.y]));
    assert_eq!(
        state,
        super::rulers::scale(
            Unit::Px,
            96.0,
            &view,
            Some(chromavel_core::Rect::new(0.0, 0.0, 1000.0, 800.0))
        )
    );
    // A zoom changes the scale.
    session
        .dispatch(Command::ZoomTo {
            zoom: 4.0,
            anchor: None,
        })
        .unwrap();
    assert_eq!(rulers(&mut session).unwrap().horizontal.step, 20.0);
    // Off: absent.
    set_options(
        &mut session,
        ViewOptionsPatch {
            rulers: Some(false),
            ..ViewOptionsPatch::default()
        },
    )
    .unwrap();
    assert_eq!(rulers(&mut session), None);
}
