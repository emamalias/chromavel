//! The text editor through the session (SPEC-TYP-002 T-1 – T-6, T-8, T-9).

#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "test helpers: a failure fails the test"
)]

use chromavel_core::{
    ActorId, BlendMode, ExtensionMap, KindPatch, Node, Origin, OriginKind, ParentRef, PropPatch,
    SessionId, TextBoxMode, TextPatch, TextStyle, TransactionId, Vec2,
};

use super::*;
use crate::host::LocalHost;
use crate::protocol::{Command, NewNode, PointerType, SelectMode, SessionConfig};
use crate::render::Viewport;
use crate::session::SequentialHost;

struct Fixture {
    session: Session,
    artboard: NodeId,
    time: f64,
}

fn fixture_on(apple_platform: bool) -> Fixture {
    let config = SessionConfig {
        apple_platform,
        ..SessionConfig::default()
    };
    let mut session = Session::new(config, Box::new(SequentialHost::new()));
    let artboard = session
        .dispatch(Command::NewDocument {
            name: "Editing".to_owned(),
            page_name: "Page 1".to_owned(),
            artboard_name: "Artboard".to_owned(),
            artboard_size: [1000.0, 1000.0],
            background: None,
        })
        .unwrap()
        .created[0];
    session
        .dispatch(Command::SetCanvasSize {
            size: [800.0, 600.0],
            device_pixel_ratio: 1.0,
            pixel_size: [800, 600],
        })
        .unwrap();
    session.set_viewport(Viewport::new(Point::ORIGIN, 1.0));
    Fixture {
        session,
        artboard,
        time: 0.0,
    }
}

fn fixture() -> Fixture {
    fixture_on(false)
}

fn text_node(data: TextData, transform: [f64; 6]) -> NewNode {
    NewNode {
        name: "Title".to_owned(),
        transform,
        opacity: 1.0,
        blend_mode: BlendMode::Normal,
        visible: true,
        locked: false,
        kind: NodeKind::Text(data),
        extensions: ExtensionMap::new(),
    }
}

fn plain(content: &str) -> TextData {
    TextData::new(content, TextStyle::new("Inter"))
}

fn none() -> Modifiers {
    Modifiers::default()
}

fn with(shift: bool, alt: bool, command: bool) -> Modifiers {
    Modifiers {
        shift,
        alt,
        command,
    }
}

fn shift() -> Modifiers {
    with(true, false, false)
}

fn alt() -> Modifiers {
    with(false, true, false)
}

fn command() -> Modifiers {
    with(false, false, true)
}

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

impl Fixture {
    /// Inserts a text node with its fonts loaded.
    fn insert_with(&mut self, data: TextData, transform: [f64; 6]) -> NodeId {
        let id = self
            .session
            .dispatch(Command::InsertNode {
                node: text_node(data, transform),
                parent: ParentRef::Node(self.artboard),
                index: None,
            })
            .unwrap()
            .created[0];
        LocalHost::default().run(&mut self.session);
        id
    }

    fn insert(&mut self, content: &str) -> NodeId {
        self.insert_with(plain(content), [1.0, 0.0, 0.0, 1.0, 10.0, 20.0])
    }

    /// An empty node inserted by a tool interaction the editor adopts, as
    /// placement does (FR-6, FR-22).
    fn create_empty(&mut self) -> NodeId {
        let id = self.insert("");
        let node = self.session.document().unwrap().node(id).unwrap().clone();
        self.session.dispatch(Command::Undo).unwrap();
        self.session.begin_tool_interaction().unwrap();
        self.session
            .preview_tool_interaction(
                vec![Op::InsertSubtree {
                    nodes: vec![node],
                    root: id,
                    parent: ParentRef::Node(self.artboard),
                    index: 0,
                }],
                Label::new("command.insert_node"),
            )
            .unwrap();
        self.session.start_text_edit(id, 0, 0, true).unwrap();
        self.session.publish(false);
        id
    }

    fn begin(&mut self, id: NodeId, range: Option<[u32; 2]>) {
        self.session
            .dispatch(Command::BeginTextEdit { id, range })
            .unwrap();
    }

    fn end(&mut self) {
        self.session.dispatch(Command::EndTextEdit).unwrap();
    }

    fn content(&self, id: NodeId) -> String {
        match self.session.document().unwrap().node(id).map(Node::kind) {
            Some(NodeKind::Text(text)) => text.content().to_owned(),
            other => panic!("not text: {other:?}"),
        }
    }

    fn exists(&self, id: NodeId) -> bool {
        self.session.document().unwrap().node(id).is_some()
    }

    fn state(&self) -> TextInputState {
        *self.session.tool_state().text_input.unwrap()
    }

    /// The selection in UTF-16 code units.
    fn selection(&self) -> [u32; 2] {
        let state = self.state();
        [state.anchor, state.focus]
    }

    fn input(&mut self, event: InputEvent) {
        self.time += 16.0;
        self.session.handle_input_at(event, Some(self.time));
    }

    fn type_text(&mut self, text: &str) {
        self.input(InputEvent::TextInput {
            text: text.to_owned(),
        });
    }

    fn delete(&mut self, unit: TextUnit, forward: bool) {
        self.input(InputEvent::TextDelete { unit, forward });
    }

    fn compose(&mut self, text: &str) {
        self.input(InputEvent::Composition {
            text: text.to_owned(),
        });
    }

    fn compose_end(&mut self, text: &str) {
        self.input(InputEvent::CompositionEnd {
            text: text.to_owned(),
        });
    }

    fn key(&mut self, key: &str, modifiers: Modifiers) {
        self.input(InputEvent::KeyDown {
            key: key.to_owned(),
            code: key.to_owned(),
            modifiers,
            repeat: false,
        });
    }

    fn pause(&mut self) {
        self.time += BURST_PAUSE_MS + 1.0;
    }

    fn undo_steps(&self) -> usize {
        self.session.history().undo_transactions().count()
    }

    fn undo_label(&self) -> Option<String> {
        self.session
            .history()
            .state()
            .undo_label
            .map(|label| label.code)
    }

    fn notices(&mut self) -> Vec<String> {
        self.session
            .drain_events()
            .into_iter()
            .filter_map(|event| match event {
                crate::protocol::EngineEvent::Notice { notice } => Some(notice.code),
                _ => None,
            })
            .collect()
    }

    fn quads(&self) -> Vec<[Point; 4]> {
        self.session
            .overlay()
            .items
            .iter()
            .filter_map(|item| match *item {
                OverlayItem::Quad { corners, .. } => Some(corners),
                _ => None,
            })
            .collect()
    }

    fn lines(&self) -> usize {
        self.session
            .overlay()
            .items
            .iter()
            .filter(|item| matches!(item, OverlayItem::Line { .. }))
            .count()
    }
}

// T-1: entering by command, errors and the view model.

#[test]
fn t1_begin_text_edit_selects_the_node_and_reports_text_input() {
    let mut f = fixture();
    let id = f.insert("Héllo 😀");
    f.session
        .dispatch(Command::Select {
            ids: vec![],
            mode: SelectMode::Replace,
        })
        .unwrap();
    f.begin(id, None);
    assert_eq!(f.session.text_editing(), Some(id));
    assert_eq!(f.session.selection(), [id]);
    let state = f.state();
    assert_eq!(state.node, id);
    let name = f
        .session
        .document()
        .unwrap()
        .node(id)
        .unwrap()
        .name()
        .to_owned();
    assert_eq!(state.name, name);
    assert_eq!(state.content, "Héllo 😀");
    // UTF-16: "Héllo " is six units, the emoji two.
    assert_eq!([state.anchor, state.focus], [0, 8]);
    assert_eq!(state.composition, None);

    // A collapsed range has a caret 1 CSS px wide at the node's position.
    f.begin(id, Some([3, 3]));
    let state = f.state();
    assert_eq!([state.anchor, state.focus], [2, 2]);
    let [x, y, width, height] = state.caret;
    assert!(x > 10.0 && x < 60.0, "{x}");
    assert!((19.0..30.0).contains(&y), "{y}");
    assert!((width - 1.0).abs() < 1e-6, "{width}");
    assert!(height > 10.0, "{height}");

    f.end();
    assert_eq!(f.session.text_editing(), None);
    assert!(f.session.tool_state().text_input.is_none());
    assert_eq!(f.session.selection(), [id], "the node stays selected");
}

#[test]
fn t1_ranges_snap_to_grapheme_boundaries_and_clamp() {
    let mut f = fixture();
    // "e" + combining acute (three bytes), then a flag (eight bytes).
    let id = f.insert("Cafe\u{301} 🇫🇷");
    f.begin(id, Some([4, 5]));
    assert_eq!(f.selection(), [3, 3], "inside the cluster: its start");
    f.begin(id, Some([9, 12]));
    assert_eq!(f.selection(), [6, 6]);
    f.begin(id, Some([99, 0]));
    assert_eq!(f.selection(), [10, 0], "clamped, the direction kept");
}

#[test]
fn t1_errors() {
    let mut f = fixture();
    let id = f.insert("Locked");
    let code = |f: &mut Fixture, id| {
        f.session
            .dispatch(Command::BeginTextEdit { id, range: None })
            .unwrap_err()
            .code
    };
    let artboard = f.artboard;
    assert_eq!(code(&mut f, artboard), codes::TEXT_NOT_EDITABLE);
    assert_eq!(code(&mut f, NodeId::from_raw(0xdead)), "op.node_not_found");
    let mut patch = PropPatch::default();
    patch.common.locked = Some(true);
    f.session
        .dispatch(Command::SetProps {
            ids: Some(vec![id]),
            patch,
        })
        .unwrap();
    assert_eq!(code(&mut f, id), codes::TEXT_NOT_EDITABLE);

    let mut read_only = Session::new(
        SessionConfig {
            read_only: true,
            ..SessionConfig::default()
        },
        Box::new(SequentialHost::new()),
    );
    let error = read_only
        .dispatch(Command::BeginTextEdit { id, range: None })
        .unwrap_err();
    assert_eq!(error.code, codes::READ_ONLY);
}

#[test]
fn t1_editing_another_node_ends_the_first() {
    let mut f = fixture();
    let a = f.insert("First");
    let b = f.insert("Second");
    f.begin(a, Some([5, 5]));
    f.type_text("!");
    f.begin(b, None);
    assert_eq!(f.session.text_editing(), Some(b));
    assert_eq!(f.content(a), "First!");
    assert_eq!(f.undo_label().as_deref(), Some("command.edit_text"));
}

// T-2: insertion and deletion.

#[test]
fn t2_typing_replaces_the_selection_and_normalizes_line_breaks() {
    let mut f = fixture();
    let id = f.insert("Hello world");
    f.begin(id, Some([6, 11]));
    f.type_text("there");
    assert_eq!(f.content(id), "Hello there");
    assert_eq!(f.selection(), [11, 11]);
    f.type_text("\r\nnext\rline\u{7}\tend");
    assert_eq!(f.content(id), "Hello there\nnext\nline\tend");
}

#[test]
fn t2_deletion_by_grapheme_word_and_line() {
    let mut f = fixture();
    let id = f.insert("ok 👍🏽 cafe\u{301}");
    let end = u32::try_from(f.content(id).len()).unwrap();
    f.begin(id, Some([end, end]));
    f.delete(TextUnit::Grapheme, false);
    assert_eq!(f.content(id), "ok 👍🏽 caf", "the mark goes with its base");
    f.begin(id, Some([3, 3]));
    f.delete(TextUnit::Grapheme, true);
    assert_eq!(
        f.content(id),
        "ok  caf",
        "the skin tone goes with the emoji"
    );
    f.delete(TextUnit::Word, true);
    assert_eq!(f.content(id), "ok ");
    f.delete(TextUnit::Word, false);
    assert_eq!(f.content(id), "", "the space and the word before it");
    // At the ends nothing happens.
    f.delete(TextUnit::Grapheme, false);
    f.delete(TextUnit::Grapheme, true);
    assert_eq!(f.content(id), "");

    let id = f.insert("one\ntwo three");
    f.begin(id, Some([8, 8]));
    f.delete(TextUnit::Line, false);
    assert_eq!(f.content(id), "one\nthree");
    f.delete(TextUnit::Line, true);
    assert_eq!(f.content(id), "one\n");
    // A selection is deleted whatever the unit.
    f.begin(id, None);
    f.delete(TextUnit::Word, true);
    assert_eq!(f.content(id), "");
}

#[test]
fn t2_too_long_input_is_refused() {
    let mut f = fixture();
    let id = f.insert("Short");
    f.begin(id, None);
    f.notices();
    f.type_text(&"x".repeat(MAX_TEXT_INPUT + 1));
    assert_eq!(f.notices(), [codes::TEXT_TOO_LONG]);
    assert_eq!(f.content(id), "Short");
    assert_eq!(f.session.text_editing(), Some(id));
}

#[test]
fn t2_text_input_offsets_count_utf16_units() {
    assert_eq!(utf16("a😀b", 5), 3);
    assert_eq!(utf16("é", 2), 1);
    assert_eq!(utf16("abc", 99), 3);
}

// T-3: keys.

#[test]
fn t3_arrows_move_by_grapheme_and_collapse_selections() {
    let mut f = fixture();
    let id = f.insert("a👍🏽b");
    f.begin(id, Some([0, 0]));
    f.key("ArrowRight", none());
    f.key("ArrowRight", none());
    assert_eq!(f.selection(), [5, 5], "over the emoji in one step");
    f.key("ArrowLeft", shift());
    assert_eq!(f.selection(), [5, 1]);
    f.key("ArrowRight", none());
    assert_eq!(f.selection(), [5, 5], "collapses to the end");
    f.key("ArrowLeft", shift());
    f.key("ArrowLeft", none());
    assert_eq!(f.selection(), [1, 1], "collapses to the start");
}

#[test]
fn t3_word_and_line_keys_on_other_platforms() {
    let mut f = fixture_on(false);
    let id = f.insert("one two, three");
    f.begin(id, Some([0, 0]));
    f.key("ArrowRight", command());
    assert_eq!(f.selection(), [3, 3]);
    f.key("ArrowRight", command());
    assert_eq!(f.selection(), [7, 7], "skips the space");
    f.key("ArrowLeft", command());
    assert_eq!(f.selection(), [4, 4]);
    f.key("End", shift());
    assert_eq!(f.selection(), [4, 14]);
    f.key("Home", none());
    assert_eq!(f.selection(), [0, 0]);
    f.key("End", command());
    assert_eq!(f.selection(), [14, 14]);
    f.key("Home", with(true, false, true));
    assert_eq!(f.selection(), [14, 0]);
    // Alt is not a word modifier here: it collapses like a plain arrow.
    f.key("ArrowRight", alt());
    assert_eq!(f.selection(), [14, 14]);
    f.key("a", command());
    assert_eq!(f.selection(), [0, 14]);
}

#[test]
fn t3_word_and_line_keys_on_apple_platforms() {
    let mut f = fixture_on(true);
    let id = f.insert("one two\nthree");
    f.begin(id, Some([0, 0]));
    f.key("ArrowRight", alt());
    assert_eq!(f.selection(), [3, 3]);
    f.key("ArrowRight", command());
    assert_eq!(f.selection(), [7, 7], "the line's end, before the break");
    f.key("ArrowDown", command());
    assert_eq!(f.selection(), [13, 13]);
    f.key("ArrowLeft", with(true, false, true));
    assert_eq!(f.selection(), [13, 8]);
    f.key("ArrowUp", command());
    assert_eq!(f.selection(), [0, 0]);
    f.key("a", command());
    assert_eq!(f.selection(), [0, 13]);
}

#[test]
fn t3_vertical_movement_keeps_the_goal_x_on_wrapped_text() {
    let mut f = fixture();
    let data = plain("alpha beta gamma delta epsilon zeta")
        .with_box_mode(TextBoxMode::FixedWidth { width: 240.0 });
    let id = f.insert_with(data, [1.0, 0.0, 0.0, 1.0, 10.0, 20.0]);
    let (content, layout) = f.session.edited(id).unwrap();
    assert!(layout.lines.len() >= 3, "wraps");
    f.begin(id, Some([4, 4]));
    let x = f.state().caret[0];
    f.key("ArrowDown", none());
    let focus = f.state().focus as usize;
    assert_eq!(layout.line_of(focus), 1, "the second line");
    f.key("ArrowDown", none());
    f.key("ArrowUp", none());
    f.key("ArrowUp", none());
    assert_eq!(f.selection(), [4, 4], "back where it started");
    assert!((f.state().caret[0] - x).abs() < 1e-6);
    // Above the first line: the start; past the last: the end.
    f.key("ArrowUp", none());
    assert_eq!(f.selection(), [0, 0]);
    for _ in 0..layout.lines.len() {
        f.key("ArrowDown", none());
    }
    let end = u32::try_from(content.len()).unwrap();
    assert_eq!(f.selection(), [end, end]);
}

// T-4: composition.

#[test]
fn t4_composition_is_a_preedit_committed_in_one_burst() {
    let mut f = fixture();
    let id = f.insert("ab");
    f.begin(id, Some([1, 2]));
    let steps = f.undo_steps();
    f.compose("に");
    assert_eq!(f.content(id), "aに", "the preedit replaces the selection");
    assert_eq!(f.state().composition, Some([1, 2]));
    f.compose("にほ");
    assert_eq!(f.content(id), "aにほ");
    assert_eq!(f.state().composition, Some([1, 3]));
    // Keys and deletions belong to the input method meanwhile.
    f.key("ArrowLeft", none());
    f.delete(TextUnit::Grapheme, false);
    assert_eq!(f.content(id), "aにほ");
    f.compose_end("日本");
    assert_eq!(f.content(id), "a日本");
    assert_eq!(f.state().composition, None);
    assert_eq!(f.selection(), [3, 3]);
    f.end();
    assert_eq!(f.undo_steps(), steps + 1);
    f.session.dispatch(Command::Undo).unwrap();
    assert_eq!(f.content(id), "ab");
}

#[test]
fn t4_a_cancelled_composition_restores_the_content() {
    let mut f = fixture();
    let id = f.insert("ab");
    f.begin(id, Some([2, 2]));
    f.compose("한");
    assert_eq!(f.content(id), "ab한");
    f.compose_end("");
    assert_eq!(f.content(id), "ab");
    assert_eq!(f.selection(), [2, 2]);
    assert_eq!(f.state().composition, None);
    f.type_text("c");
    assert_eq!(f.content(id), "abc");
}

// T-5: bursts.

#[test]
fn t5_each_rule_ends_a_burst() {
    let mut f = fixture();
    let id = f.insert("");
    f.begin(id, None);
    let start = f.undo_steps();
    f.type_text("a");
    f.type_text("b");
    assert_eq!(f.undo_steps(), start, "the burst is open");
    // A switch to deletion.
    f.delete(TextUnit::Grapheme, false);
    assert_eq!(f.undo_steps(), start + 1);
    // A switch back to insertion.
    f.type_text("c");
    assert_eq!(f.undo_steps(), start + 2);
    // A pause.
    f.pause();
    f.type_text("d");
    assert_eq!(f.undo_steps(), start + 3);
    // A line break ends the burst that holds it.
    f.type_text("\n");
    assert_eq!(f.undo_steps(), start + 4);
    // A selection change.
    f.type_text("e");
    f.key("ArrowLeft", none());
    assert_eq!(f.undo_steps(), start + 5);
    // Viewport commands leave it open, as for other interactions.
    f.type_text("f");
    f.session
        .dispatch(Command::ZoomBy {
            factor: 2.0,
            anchor: None,
        })
        .unwrap();
    assert_eq!(f.undo_steps(), start + 5);
    // A document command commits it first.
    let mut patch = PropPatch::default();
    patch.common.opacity = Some(0.5);
    f.session
        .dispatch(Command::SetProps { ids: None, patch })
        .unwrap();
    assert_eq!(f.undo_steps(), start + 7);
    f.session.dispatch(Command::Undo).unwrap();
    assert_eq!(f.undo_label().as_deref(), Some("command.edit_text"));
    assert_eq!(f.session.text_editing(), Some(id));
    assert_eq!(f.content(id), "acd\nfe");
}

#[test]
fn t5_moving_without_a_change_keeps_the_burst() {
    let mut f = fixture();
    let id = f.insert("ab");
    f.begin(id, Some([2, 2]));
    let start = f.undo_steps();
    f.type_text("c");
    f.key("ArrowRight", none());
    f.type_text("d");
    f.end();
    assert_eq!(f.undo_steps(), start + 1);
    assert_eq!(f.content(id), "abcd");
}

#[test]
fn t5_undo_and_redo_while_editing_keep_editing_and_place_the_caret() {
    let mut f = fixture();
    let id = f.insert("Hello");
    f.begin(id, Some([5, 5]));
    f.type_text(" world");
    f.begin(id, Some([0, 0]));
    f.session.dispatch(Command::Undo).unwrap();
    assert_eq!(f.content(id), "Hello");
    assert_eq!(f.session.text_editing(), Some(id));
    assert_eq!(f.session.selection(), [id]);
    assert_eq!(f.selection(), [5, 5], "the end of the restored range");
    f.session.dispatch(Command::Redo).unwrap();
    assert_eq!(f.content(id), "Hello world");
    assert_eq!(f.selection(), [11, 11]);
    // Undo with a burst open commits it first, then undoes it.
    f.type_text("!");
    f.session.dispatch(Command::Undo).unwrap();
    assert_eq!(f.content(id), "Hello world");
    assert_eq!(f.session.text_editing(), Some(id));
}

#[test]
fn t5_creation_and_its_first_burst_are_one_entry() {
    let mut f = fixture();
    let start = f.undo_steps();
    let id = f.create_empty();
    // Moving in the empty node and pausing keep the creation open.
    f.key("ArrowRight", none());
    f.pause();
    f.type_text("Hi");
    f.end();
    assert_eq!(f.undo_steps(), start + 1);
    assert_eq!(f.undo_label().as_deref(), Some("command.insert_node"));
    assert_eq!(f.content(id), "Hi");
    f.session.dispatch(Command::Undo).unwrap();
    assert!(!f.exists(id), "one undo removes the node");
}

// T-6: leaving.

#[test]
fn t6_escape_set_tool_and_selection_changes_end_editing() {
    let mut f = fixture();
    let id = f.insert("Text");
    let other = f.insert("Other");
    f.begin(id, None);
    f.key("Escape", none());
    assert_eq!(f.session.text_editing(), None);
    assert_eq!(f.session.selection(), [id]);

    f.begin(id, None);
    f.session
        .dispatch(Command::SetTool {
            tool: "chromavel.tool.hand".to_owned(),
        })
        .unwrap();
    assert_eq!(f.session.text_editing(), None);

    f.begin(id, None);
    f.session
        .dispatch(Command::Select {
            ids: vec![other],
            mode: SelectMode::Replace,
        })
        .unwrap();
    assert_eq!(f.session.text_editing(), None);
    assert_eq!(f.session.selection(), [other]);
}

#[test]
fn t6_removal_or_a_remote_lock_ends_editing() {
    let mut f = fixture();
    let id = f.insert("Text");
    f.begin(id, None);
    let mut patch = PropPatch::default();
    patch.common.locked = Some(true);
    f.session
        .apply_remote(&remote(vec![Op::SetProps { id, patch }]));
    f.session.publish(false);
    assert_eq!(f.session.text_editing(), None);
    assert!(f.exists(id));

    let id = f.insert("Gone");
    f.begin(id, None);
    f.session.apply_remote(&remote(vec![Op::RemoveNode { id }]));
    f.session.publish(false);
    assert_eq!(f.session.text_editing(), None);
    assert!(f.session.tool_state().text_input.is_none());
}

#[test]
fn t6_an_emptied_node_is_removed_in_its_own_entry() {
    let mut f = fixture();
    let id = f.insert("ab");
    f.begin(id, None);
    f.delete(TextUnit::Grapheme, false);
    let steps = f.undo_steps();
    f.key("Escape", none());
    assert!(!f.exists(id));
    assert_eq!(f.undo_steps(), steps + 2, "the deletion, then the removal");
    assert_eq!(f.undo_label().as_deref(), Some("command.delete_nodes"));
    assert!(f.session.selection().is_empty());
    f.session.dispatch(Command::Undo).unwrap();
    assert_eq!(f.content(id), "");
    f.session.dispatch(Command::Undo).unwrap();
    assert_eq!(f.content(id), "ab");
}

#[test]
fn t6_an_unrecorded_empty_creation_is_cancelled() {
    let mut f = fixture();
    let start = f.undo_steps();
    let before = f.session.selection().to_vec();
    let id = f.create_empty();
    f.key("ArrowRight", none());
    f.key("Escape", none());
    assert!(!f.exists(id));
    assert_eq!(f.undo_steps(), start, "nothing recorded");
    assert_eq!(f.session.text_editing(), None);
    assert_eq!(f.session.selection(), before);

    // Once a deletion follows the typing, the creation is recorded; emptying
    // the node then removes it in an entry of its own.
    let id = f.create_empty();
    f.type_text("x");
    f.delete(TextUnit::Grapheme, false);
    f.key("Escape", none());
    assert!(!f.exists(id));
    assert_eq!(f.undo_steps(), start + 3);
    assert_eq!(f.undo_label().as_deref(), Some("command.delete_nodes"));
}

// T-8: the overlay and the cursor.

#[test]
fn t8_the_overlay_follows_a_rotated_node() {
    let mut f = fixture();
    let (sin, cos) = 30f64.to_radians().sin_cos();
    let id = f.insert_with(plain("Rotated"), [cos, sin, -sin, cos, 200.0, 200.0]);
    f.begin(id, Some([0, 3]));
    let along = Vec2::new(cos, sin);
    let down = Vec2::new(-sin, cos);
    let parallel = |v: Vec2, axis: Vec2| v.cross(axis).abs() < 1e-6 * v.hypot().max(1.0);

    // The selection: one highlight quad whose edges follow the rotation.
    let selection = f.quads();
    assert_eq!(selection.len(), 1);
    let [a, b, _, d] = selection[0];
    assert!(
        parallel(b - a, along) && parallel(d - a, down),
        "{a:?} {b:?} {d:?}"
    );
    assert_eq!(f.lines(), 4, "the box outline");

    // The caret: 1 px across, as tall as the line, along the rotated axis.
    f.key("ArrowRight", none());
    let caret = f.quads();
    assert_eq!(caret.len(), 1);
    let [top, across, _, bottom] = caret[0];
    assert!(((across - top).hypot() - 1.0).abs() < 1e-6);
    assert!(parallel(bottom - top, down));
    assert!((bottom - top).hypot() > 10.0);

    // The composition's underline.
    f.compose("ab");
    assert_eq!(f.lines(), 5);
    f.compose_end("ab");
    f.key("Escape", none());
    assert!(f.quads().is_empty());
}

#[test]
fn t8_the_cursor_is_text_over_the_node() {
    let mut f = fixture();
    let id = f.insert("Hover me");
    f.begin(id, None);
    let hover = |f: &mut Fixture, at: [f64; 2]| {
        f.input(InputEvent::PointerMove {
            pointer_id: 1,
            position: at,
            buttons: 0,
            modifiers: none(),
            pointer_type: PointerType::Mouse,
            pressure: None,
            coalesced: Vec::new(),
        });
        f.session.tool_state().cursor
    };
    assert_eq!(hover(&mut f, [20.0, 28.0]), Cursor::Text);
    assert_ne!(hover(&mut f, [600.0, 500.0]), Cursor::Text);
}

// T-9: style changes while editing.

#[test]
fn t9_a_style_change_applies_to_the_node_and_keeps_editing() {
    let mut f = fixture();
    let id = f.insert("Styled");
    f.begin(id, Some([2, 4]));
    f.type_text("x");
    let patch = PropPatch {
        kind: Some(KindPatch::Text(TextPatch {
            style: Some(TextStyle::new("Inter").with_size(48.0)),
            ..TextPatch::default()
        })),
        ..PropPatch::default()
    };
    f.session
        .dispatch(Command::SetProps { ids: None, patch })
        .unwrap();
    assert_eq!(f.session.text_editing(), Some(id));
    assert_eq!(f.content(id), "Stxed");
    assert_eq!(f.selection(), [3, 3]);
    let NodeKind::Text(data) = f.session.document().unwrap().node(id).unwrap().kind() else {
        panic!("not text");
    };
    assert!((data.style().size() - 48.0).abs() < 1e-9);
    assert!(f.state().caret[3] > 40.0, "the caret grows with the text");
}
