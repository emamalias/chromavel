//! Interactions through the session (SPEC-ENG-003 step 12; T-16).

use chromavel_core::{BlendMode, ExtensionMap, NodeKind, PropPatch, ShapeData, ShapeGeometry};

use super::*;
use crate::protocol::{NewNode, SelectMode, codes};

fn session_with_shape() -> (Session, NodeId) {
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
    let shape = session
        .dispatch(Command::InsertNode {
            node: NewNode {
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
            },
            parent: ParentRef::Node(artboard),
            index: None,
        })
        .unwrap()
        .created[0];
    (session, shape)
}

fn opacity(value: f32) -> PropPatch {
    let mut patch = PropPatch::default();
    patch.common.opacity = Some(value);
    patch
}

fn opacity_of(session: &Session, id: NodeId) -> f32 {
    session.document().unwrap().node(id).unwrap().opacity()
}

fn update(session: &mut Session, interaction: u32, value: f32) {
    session
        .dispatch(Command::UpdateInteraction {
            interaction,
            ids: None,
            patch: opacity(value),
        })
        .unwrap();
}

fn begin(session: &mut Session, interaction: u32) {
    session
        .dispatch(Command::BeginInteraction { interaction })
        .unwrap();
}

/// Undo steps available, counted by undoing a copy of the session's history.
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
fn t16_five_hundred_updates_give_one_history_step() {
    let (mut session, shape) = session_with_shape();
    let steps = undo_steps(&session);
    begin(&mut session, 7);
    for step in 1..=500u16 {
        update(&mut session, 7, f32::from(step) / 1000.0);
    }
    assert!((opacity_of(&session, shape) - 0.5).abs() < f32::EPSILON);
    // Previews are not recorded.
    assert_eq!(undo_steps(&session), steps);
    session
        .dispatch(Command::CommitInteraction { interaction: 7 })
        .unwrap();
    assert_eq!(undo_steps(&session), steps + 1);
    let mut label = Label::new("command.set_props");
    label.params.insert("count".to_owned(), 1.into());
    assert_eq!(session.history().state().undo_label, Some(label));

    session.dispatch(Command::Undo).unwrap();
    assert!((opacity_of(&session, shape) - 1.0).abs() < f32::EPSILON);
    session.dispatch(Command::Redo).unwrap();
    assert!((opacity_of(&session, shape) - 0.5).abs() < f32::EPSILON);
}

#[test]
fn t16_cancel_restores_the_state_at_begin_and_records_nothing() {
    let (mut session, shape) = session_with_shape();
    let before = session.document().unwrap().clone();
    let history = session.history().state();
    begin(&mut session, 1);
    update(&mut session, 1, 0.2);
    update(&mut session, 1, 0.3);
    session
        .dispatch(Command::CancelInteraction { interaction: 1 })
        .unwrap();
    assert_eq!(session.document(), Some(&before));
    assert_eq!(session.history().state(), history);
    assert!((opacity_of(&session, shape) - 1.0).abs() < f32::EPSILON);
}

#[test]
fn t16_another_command_undo_or_begin_commits_the_active_interaction_first() {
    // Another command.
    let (mut session, shape) = session_with_shape();
    let steps = undo_steps(&session);
    begin(&mut session, 1);
    update(&mut session, 1, 0.4);
    let mut rename = PropPatch::default();
    rename.common.name = Some("Renamed".to_owned());
    session
        .dispatch(Command::SetProps {
            ids: Some(vec![shape]),
            patch: rename,
        })
        .unwrap();
    assert_eq!(undo_steps(&session), steps + 2);
    let error = session
        .dispatch(Command::CommitInteraction { interaction: 1 })
        .unwrap_err();
    assert_eq!(error.code, codes::NO_INTERACTION);

    // Undo: commits, then undoes the interaction's step.
    let (mut session, shape) = session_with_shape();
    begin(&mut session, 2);
    update(&mut session, 2, 0.4);
    session.dispatch(Command::Undo).unwrap();
    assert!((opacity_of(&session, shape) - 1.0).abs() < f32::EPSILON);
    session.dispatch(Command::Redo).unwrap();
    assert!((opacity_of(&session, shape) - 0.4).abs() < f32::EPSILON);

    // BeginInteraction: commits the first, starts the second.
    let (mut session, shape) = session_with_shape();
    let steps = undo_steps(&session);
    begin(&mut session, 3);
    update(&mut session, 3, 0.4);
    begin(&mut session, 4);
    update(&mut session, 4, 0.6);
    session
        .dispatch(Command::CommitInteraction { interaction: 4 })
        .unwrap();
    assert_eq!(undo_steps(&session), steps + 2);
    session.dispatch(Command::Undo).unwrap();
    assert!((opacity_of(&session, shape) - 0.4).abs() < f32::EPSILON);
}

#[test]
fn t16_select_does_not_commit_the_active_interaction() {
    let (mut session, shape) = session_with_shape();
    let steps = undo_steps(&session);
    begin(&mut session, 1);
    update(&mut session, 1, 0.4);
    session
        .dispatch(Command::Select {
            ids: vec![],
            mode: SelectMode::Replace,
        })
        .unwrap();
    assert_eq!(undo_steps(&session), steps);
    // The interaction is still active.
    session
        .dispatch(Command::UpdateInteraction {
            interaction: 1,
            ids: Some(vec![shape]),
            patch: opacity(0.5),
        })
        .unwrap();
    session
        .dispatch(Command::CommitInteraction { interaction: 1 })
        .unwrap();
    assert_eq!(undo_steps(&session), steps + 1);
}

#[test]
fn t16_interaction_commands_naming_another_interaction_fail() {
    let (mut session, _shape) = session_with_shape();
    for command in [
        Command::UpdateInteraction {
            interaction: 1,
            ids: None,
            patch: opacity(0.5),
        },
        Command::CommitInteraction { interaction: 1 },
        Command::CancelInteraction { interaction: 1 },
    ] {
        assert_eq!(
            session.dispatch(command).unwrap_err().code,
            codes::NO_INTERACTION
        );
    }
    begin(&mut session, 2);
    assert_eq!(
        session
            .dispatch(Command::CommitInteraction { interaction: 1 })
            .unwrap_err()
            .code,
        codes::NO_INTERACTION
    );
    // The other one is still active.
    session
        .dispatch(Command::CommitInteraction { interaction: 2 })
        .unwrap();
}

#[test]
fn t16_a_failed_update_keeps_the_previous_preview() {
    let (mut session, shape) = session_with_shape();
    begin(&mut session, 1);
    update(&mut session, 1, 0.4);
    let error = session
        .dispatch(Command::UpdateInteraction {
            interaction: 1,
            ids: None,
            patch: opacity(2.0),
        })
        .unwrap_err();
    assert_eq!(error.code, "op.invalid_value");
    assert!((opacity_of(&session, shape) - 0.4).abs() < f32::EPSILON);
}

#[test]
fn t16_new_document_discards_the_interaction() {
    let (mut session, _shape) = session_with_shape();
    begin(&mut session, 1);
    update(&mut session, 1, 0.4);
    session
        .dispatch(Command::NewDocument {
            name: "Other".to_owned(),
            page_name: "Page 1".to_owned(),
            artboard_name: "Artboard".to_owned(),
            artboard_size: [10.0, 10.0],
            background: None,
        })
        .unwrap();
    assert_eq!(
        session
            .dispatch(Command::CommitInteraction { interaction: 1 })
            .unwrap_err()
            .code,
        codes::NO_INTERACTION
    );
    assert!(!session.history().state().can_undo);
}

#[test]
fn t16_begin_without_a_document_fails() {
    let mut session = Session::new(SessionConfig::default(), Box::new(SequentialHost::new()));
    assert_eq!(
        session
            .dispatch(Command::BeginInteraction { interaction: 1 })
            .unwrap_err()
            .code,
        codes::NO_DOCUMENT
    );
}
