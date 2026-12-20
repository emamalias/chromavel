//! Selection (SPEC-EDT-002 T-1 – T-4, T-6, T-7): the selection functions, `Select`
//! and `SelectAll`, and the select tool through the session's input.

use chromavel_core::{
    BlendMode, Document, ExtensionMap, NodeId, NodeKind, ParentRef, Point, ShapeData,
    ShapeGeometry, Size,
};
use proptest::prelude::*;

use super::*;
use crate::protocol::{
    Command, InputEvent, Modifiers, NewNode, PointerButton, PointerType, SelectMode, SessionConfig,
};
use crate::render::Viewport;
use crate::session::{SequentialHost, Session};

/// The fixture's nodes. On the artboard (1000 × 1000 at the origin), back to
/// front: `r1`; group `g` holding `r2` and group `h` (holding `r3`, `r4`);
/// hidden `hidden`; locked `locked`. On the pasteboard: `loose`.
struct Fixture {
    session: Session,
    artboard: NodeId,
    r1: NodeId,
    g: NodeId,
    r2: NodeId,
    h: NodeId,
    r3: NodeId,
    r4: NodeId,
    loose: NodeId,
    /// Input time, ms; every helper advances it so that clicks do not form a
    /// series unless asked to.
    time: f64,
}

fn rect(
    session: &mut Session,
    parent: ParentRef,
    name: &str,
    at: [f64; 2],
    (visible, locked): (bool, bool),
) -> NodeId {
    session
        .dispatch(Command::InsertNode {
            node: NewNode {
                name: name.to_owned(),
                transform: [1.0, 0.0, 0.0, 1.0, at[0], at[1]],
                opacity: 1.0,
                blend_mode: BlendMode::Normal,
                visible,
                locked,
                kind: NodeKind::Shape(ShapeData::new(
                    ShapeGeometry::Rectangle {
                        corner_radii: [0.0; 4],
                    },
                    Size::new(100.0, 100.0),
                )),
                extensions: ExtensionMap::new(),
            },
            parent,
            index: None,
        })
        .unwrap()
        .created[0]
}

fn group(session: &mut Session, ids: Vec<NodeId>, name: &str) -> NodeId {
    session
        .dispatch(Command::Group {
            ids: Some(ids),
            name: name.to_owned(),
        })
        .unwrap()
        .created[0]
}

fn fixture_with(read_only: bool) -> Fixture {
    let mut session = Session::new(SessionConfig::default(), Box::new(SequentialHost::new()));
    session
        .dispatch(Command::NewDocument {
            name: "Selection".to_owned(),
            page_name: "Page 1".to_owned(),
            artboard_name: "Artboard".to_owned(),
            artboard_size: [1000.0, 1000.0],
            background: None,
        })
        .unwrap();
    let doc = session.document().unwrap();
    let page = doc.pages()[0];
    let artboard = doc.children(ParentRef::Page(page))[0];
    let on = ParentRef::Node(artboard);
    let r1 = rect(&mut session, on, "R1", [100.0, 100.0], (true, false));
    let r2 = rect(&mut session, on, "R2", [300.0, 100.0], (true, false));
    let r3 = rect(&mut session, on, "R3", [300.0, 300.0], (true, false));
    let r4 = rect(&mut session, on, "R4", [450.0, 300.0], (true, false));
    let h = group(&mut session, vec![r3, r4], "H");
    let g = group(&mut session, vec![r2, h], "G");
    rect(&mut session, on, "Hidden", [600.0, 100.0], (false, false));
    rect(&mut session, on, "Locked", [100.0, 300.0], (true, true));
    let loose = rect(
        &mut session,
        ParentRef::Page(page),
        "Loose",
        [1200.0, 100.0],
        (true, false),
    );
    session.set_viewport(Viewport::new(Point::ORIGIN, 1.0));
    session
        .dispatch(Command::Select {
            ids: Vec::new(),
            mode: SelectMode::Replace,
        })
        .unwrap();
    // Built writable; read-only from here on.
    session.config.read_only = read_only;
    session.drain_events();
    Fixture {
        session,
        artboard,
        r1,
        g,
        r2,
        h,
        r3,
        r4,
        loose,
        time: 0.0,
    }
}

fn fixture() -> Fixture {
    fixture_with(false)
}

fn mods(shift: bool, alt: bool, command: bool) -> Modifiers {
    Modifiers {
        shift,
        alt,
        command,
    }
}

impl Fixture {
    fn doc(&self) -> &Document {
        self.session.document().unwrap()
    }

    fn selection(&self) -> Vec<NodeId> {
        self.session.selection().to_vec()
    }

    fn select(&mut self, ids: &[NodeId]) {
        self.session
            .dispatch(Command::Select {
                ids: ids.to_vec(),
                mode: SelectMode::Replace,
            })
            .unwrap();
    }

    fn down(&mut self, at: [f64; 2], modifiers: Modifiers) {
        self.session.handle_input_at(
            InputEvent::PointerDown {
                pointer_id: 1,
                position: at,
                button: PointerButton::Primary,
                buttons: 1,
                modifiers,
                pointer_type: PointerType::Mouse,
                pressure: None,
                ruler: None,
            },
            Some(self.time),
        );
    }

    fn up(&mut self, at: [f64; 2], modifiers: Modifiers) {
        self.session.handle_input_at(
            InputEvent::PointerUp {
                pointer_id: 1,
                position: at,
                button: PointerButton::Primary,
                buttons: 0,
                modifiers,
                pointer_type: PointerType::Mouse,
            },
            Some(self.time),
        );
    }

    fn move_to(&mut self, at: [f64; 2], modifiers: Modifiers) {
        self.session.handle_input_at(
            InputEvent::PointerMove {
                pointer_id: 1,
                position: at,
                buttons: 1,
                modifiers,
                pointer_type: PointerType::Mouse,
                pressure: None,
                coalesced: Vec::new(),
            },
            Some(self.time),
        );
    }

    /// A click, 1 s after the previous input: never part of a series.
    fn click(&mut self, at: [f64; 2], modifiers: Modifiers) {
        self.time += 1000.0;
        self.down(at, modifiers);
        self.up(at, modifiers);
    }

    /// A click 100 ms after the previous one: continues a series.
    fn click_again(&mut self, at: [f64; 2]) {
        self.time += 100.0;
        self.down(at, Modifiers::default());
        self.up(at, Modifiers::default());
    }

    fn key(&mut self, name: &str, shift: bool) {
        let modifiers = mods(shift, false, false);
        self.time += 1000.0;
        self.session.handle_input_at(
            InputEvent::KeyDown {
                key: name.to_owned(),
                code: name.to_owned(),
                modifiers,
                repeat: false,
            },
            Some(self.time),
        );
        self.session.handle_input_at(
            InputEvent::KeyUp {
                key: name.to_owned(),
                code: name.to_owned(),
                modifiers,
            },
            Some(self.time),
        );
    }
}

fn sorted(mut ids: Vec<NodeId>) -> Vec<NodeId> {
    ids.sort();
    ids
}

// T-2: the selection functions.

#[test]
fn t2_scope_is_the_shared_group_parent() {
    let f = fixture();
    let doc = f.doc();
    assert_eq!(scope(doc, &[]), None);
    assert_eq!(scope(doc, &[f.r1]), None, "an artboard is not a scope");
    assert_eq!(scope(doc, &[f.loose]), None, "nor is the page");
    assert_eq!(scope(doc, &[f.r2]), Some(f.g));
    assert_eq!(scope(doc, &[f.r2, f.h]), Some(f.g));
    assert_eq!(scope(doc, &[f.r3, f.r4]), Some(f.h));
    assert_eq!(scope(doc, &[f.r2, f.r3]), None, "different parents");
    assert_eq!(hit_scope(doc, &[f.r2], false), HitScope::Within(f.g));
    assert_eq!(hit_scope(doc, &[f.r2], true), HitScope::Deep);
    assert_eq!(hit_scope(doc, &[f.r1], false), HitScope::Top);
}

#[test]
fn t2_normalize_keeps_no_node_with_its_ancestor() {
    let f = fixture();
    let doc = f.doc();
    assert_eq!(
        normalize(doc, &[], &[f.g, f.r3]),
        vec![f.g],
        "the ancestor wins among the named"
    );
    assert_eq!(
        normalize(doc, &[f.g], &[f.r3]),
        vec![f.r3],
        "named wins over kept"
    );
    assert_eq!(
        sorted(normalize(doc, &[f.r3, f.r1], &[f.g])),
        sorted(vec![f.g, f.r1])
    );
    let unknown = NodeId::from_raw(0xdead);
    assert!(normalize(doc, &[unknown], &[unknown]).is_empty());
}

#[test]
fn t2_select_all_takes_the_scope_and_skips_hidden_and_locked() {
    let f = fixture();
    let doc = f.doc();
    let page = doc.pages()[0];
    assert_eq!(
        sorted(select_all(doc, page, &[])),
        sorted(vec![f.r1, f.g, f.loose])
    );
    assert_eq!(
        sorted(select_all(doc, page, &[f.r3])),
        sorted(vec![f.r3, f.r4])
    );
}

#[test]
fn t2_siblings_wrap_and_skip_unselectable_nodes() {
    let f = fixture();
    let doc = f.doc();
    // On the artboard, back to front: r1, g, hidden, locked.
    assert_eq!(sibling(doc, &[f.r1], true), vec![f.g]);
    assert_eq!(
        sibling(doc, &[f.g], true),
        vec![f.r1],
        "hidden and locked skipped; wraps"
    );
    assert_eq!(sibling(doc, &[f.r1], false), vec![f.g], "wraps backwards");
    assert_eq!(
        sibling(doc, &[f.r1, f.g], true),
        vec![f.r1],
        "from the frontmost"
    );
    assert_eq!(sibling(doc, &[f.r3], true), vec![f.r4]);
    assert_eq!(
        sibling(doc, &[f.loose], true),
        vec![f.artboard],
        "page level"
    );
    assert!(sibling(doc, &[], true).is_empty());
}

#[test]
fn t2_children_parents_escape_and_behind() {
    let f = fixture();
    let doc = f.doc();
    assert_eq!(sorted(children(doc, &[f.g])), sorted(vec![f.r2, f.h]));
    assert_eq!(
        sorted(children(doc, &[f.g, f.r1])),
        sorted(vec![f.r2, f.h, f.r1])
    );
    assert_eq!(children(doc, &[f.r1]), vec![f.r1], "a leaf stays");
    assert_eq!(parents(doc, &[f.r3]), vec![f.h]);
    assert_eq!(parents(doc, &[f.r1]), vec![f.artboard]);
    assert_eq!(
        parents(doc, &[f.artboard]),
        vec![f.artboard],
        "not the page"
    );
    assert_eq!(parents(doc, &[f.r2, f.r3]), vec![f.g], "normalized");
    assert_eq!(escape(doc, &[f.r3]), vec![f.h]);
    assert!(escape(doc, &[f.r1]).is_empty());
    let hits = [f.r3, f.h, f.g];
    assert_eq!(behind(&hits, &[]), Some(f.r3));
    assert_eq!(behind(&hits, &[f.r3]), Some(f.h));
    assert_eq!(behind(&hits, &[f.g]), Some(f.r3), "wraps");
    assert_eq!(behind(&[], &[f.g]), None);
}

// T-1: `Select` keeps its invariants under random use.

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]
    #[test]
    fn t1_select_keeps_its_invariants(steps in prop::collection::vec(
        (prop::collection::vec(0_usize..9, 0..6), 0_usize..4), 1..12)) {
        let mut f = fixture();
        let doc = f.doc();
        let mut nodes = vec![f.artboard];
        nodes.extend(doc.descendants(f.artboard));
        nodes.push(f.loose);
        for (picks, mode) in steps {
            let mode = [SelectMode::Replace, SelectMode::Add, SelectMode::Toggle, SelectMode::Remove][mode];
            let ids: Vec<NodeId> = picks.iter().map(|&i| nodes[i % nodes.len()]).collect();
            f.session.dispatch(Command::Select { ids, mode }).unwrap();
            let selection = f.selection();
            let doc = f.doc();
            for &id in &selection {
                prop_assert!(doc.node(id).is_some());
                prop_assert!(!doc.ancestors(id).any(|a| selection.contains(&a)), "FR-2");
            }
            let order = crate::session::resolvers::document_order(doc);
            let positions: Vec<usize> = selection
                .iter()
                .map(|id| order.iter().position(|o| o == id).unwrap())
                .collect();
            prop_assert!(positions.windows(2).all(|w| w[0] < w[1]), "document order, no duplicates");
        }
    }
}

// T-3: clicks.

#[test]
fn t3_click_shift_click_mod_click_and_empty_canvas() {
    let mut f = fixture();
    let none = Modifiers::default();
    f.click([150.0, 150.0], none);
    assert_eq!(f.selection(), vec![f.r1]);
    f.click([350.0, 350.0], none);
    assert_eq!(f.selection(), vec![f.g], "the top-level group of the hit");
    f.click([150.0, 150.0], mods(true, false, false));
    assert_eq!(f.selection(), vec![f.r1, f.g], "Shift adds");
    f.click([150.0, 150.0], mods(true, false, false));
    assert_eq!(f.selection(), vec![f.g], "Shift toggles off");
    f.click([350.0, 350.0], mods(false, false, true));
    assert_eq!(f.selection(), vec![f.r3], "Mod selects the deepest");
    f.click([800.0, 800.0], mods(true, false, false));
    assert_eq!(
        f.selection(),
        vec![f.r3],
        "Shift on the background keeps the selection"
    );
    f.click([800.0, 800.0], none);
    assert!(f.selection().is_empty(), "the artboard's background clears");
    f.click([150.0, 150.0], none);
    f.click([1100.0, 500.0], none);
    assert!(f.selection().is_empty(), "empty canvas clears");
    f.click([650.0, 150.0], none);
    assert!(f.selection().is_empty(), "hidden nodes are not hit");
    f.click([150.0, 350.0], none);
    assert!(f.selection().is_empty(), "locked nodes are not hit");
}

#[test]
fn t3_press_selects_and_release_reduces_a_multi_selection() {
    let mut f = fixture();
    let none = Modifiers::default();
    f.select(&[f.r1, f.g]);
    f.time += 1000.0;
    f.down([150.0, 150.0], none);
    assert_eq!(
        f.selection(),
        vec![f.r1, f.g],
        "a press on a selected node keeps the selection"
    );
    f.up([150.0, 150.0], none);
    assert_eq!(f.selection(), vec![f.r1], "the click reduces it");

    f.select(&[f.g]);
    f.time += 1000.0;
    f.down([150.0, 150.0], none);
    assert_eq!(
        f.selection(),
        vec![f.r1],
        "a press on an unselected node selects it at once"
    );
    f.move_to([200.0, 200.0], none);
    f.up([200.0, 200.0], none);
    assert_eq!(f.selection(), vec![f.r1], "a drag decides nothing more");

    f.select(&[f.r1, f.g]);
    f.time += 1000.0;
    let shift = mods(true, false, false);
    f.down([150.0, 150.0], shift);
    assert_eq!(
        f.selection(),
        vec![f.r1, f.g],
        "Shift-press on a selected node waits for the release"
    );
    f.move_to([200.0, 200.0], shift);
    f.up([200.0, 200.0], shift);
    assert_eq!(f.selection(), vec![f.r1, f.g], "and a drag keeps it");
}

// T-4: scope.

#[test]
fn t4_double_clicks_descend_and_escape_climbs_out() {
    let mut f = fixture();
    let none = Modifiers::default();
    f.click([350.0, 350.0], none);
    assert_eq!(f.selection(), vec![f.g]);
    f.click_again([350.0, 350.0]);
    assert_eq!(f.selection(), vec![f.h], "the double-click enters g");
    f.click_again([350.0, 350.0]);
    assert_eq!(f.selection(), vec![f.r3], "a third click enters h");
    f.click([500.0, 350.0], none);
    assert_eq!(
        f.selection(),
        vec![f.r4],
        "clicks stay in the entered scope"
    );
    f.click([350.0, 150.0], none);
    assert_eq!(
        f.selection(),
        vec![f.g],
        "a hit outside the scope selects at the top level"
    );
    f.select(&[f.r3]);
    f.key("Escape", false);
    assert_eq!(f.selection(), vec![f.h]);
    f.key("Escape", false);
    assert_eq!(f.selection(), vec![f.g]);
    f.key("Escape", false);
    assert!(f.selection().is_empty());
}

#[test]
fn t4_a_double_click_on_a_leaf_is_a_click() {
    let mut f = fixture();
    f.click([150.0, 150.0], Modifiers::default());
    f.click_again([150.0, 150.0]);
    assert_eq!(f.selection(), vec![f.r1]);
}

// T-6: select-behind, keys and `SelectAll`.

#[test]
fn t6_alt_click_cycles_behind_and_wraps() {
    let mut f = fixture();
    let alt = mods(false, true, false);
    let artboard = f.artboard;
    let over = rect(
        &mut f.session,
        ParentRef::Node(artboard),
        "Over",
        [150.0, 150.0],
        (true, false),
    );
    f.select(&[]);
    f.click([175.0, 175.0], alt);
    assert_eq!(f.selection(), vec![over], "none selected: the front");
    f.click([175.0, 175.0], alt);
    assert_eq!(f.selection(), vec![f.r1], "behind it");
    f.click([175.0, 175.0], alt);
    assert_eq!(
        f.selection(),
        vec![over],
        "wraps; the artboard is never picked"
    );
    f.click([125.0, 125.0], alt);
    assert_eq!(f.selection(), vec![f.r1], "a single hit");
    f.click([125.0, 125.0], alt);
    assert_eq!(f.selection(), vec![f.r1], "wraps to itself");
}

#[test]
fn t6_tab_enter_and_shift_enter() {
    let mut f = fixture();
    f.key("Tab", false);
    assert!(f.selection().is_empty(), "nothing with an empty selection");
    f.select(&[f.r1]);
    f.key("Tab", false);
    assert_eq!(f.selection(), vec![f.g]);
    f.key("Tab", true);
    assert_eq!(f.selection(), vec![f.r1]);
    f.select(&[f.g]);
    f.key("Enter", false);
    assert_eq!(f.selection(), vec![f.r2, f.h]);
    f.key("Enter", false);
    assert_eq!(f.selection(), vec![f.r2, f.r3, f.r4]);
    f.key("Enter", true);
    assert_eq!(f.selection(), vec![f.g], "Shift+Enter lifts and normalizes");
    f.key("Enter", true);
    assert_eq!(
        f.selection(),
        vec![f.artboard],
        "artboards by keyboard (KL-28)"
    );
}

#[test]
fn t6_select_all_at_the_top_level_and_in_a_scope() {
    let mut f = fixture();
    f.session.dispatch(Command::SelectAll).unwrap();
    assert_eq!(f.selection(), vec![f.r1, f.g, f.loose]);
    f.select(&[f.r3]);
    f.session.dispatch(Command::SelectAll).unwrap();
    assert_eq!(f.selection(), vec![f.r3, f.r4]);
    let mut empty = Session::new(SessionConfig::default(), Box::new(SequentialHost::new()));
    assert!(
        empty.dispatch(Command::SelectAll).is_ok(),
        "no document: nothing, no error"
    );
    assert!(empty.selection().is_empty());
}

#[test]
fn t6_selection_works_in_read_only_sessions() {
    let mut f = fixture_with(true);
    f.click([150.0, 150.0], Modifiers::default());
    assert_eq!(f.selection(), vec![f.r1]);
    f.session.dispatch(Command::SelectAll).unwrap();
    assert_eq!(f.selection(), vec![f.r1, f.g, f.loose]);
}

// T-7: history restores the selection and with it the scope.

#[test]
fn t7_undo_and_redo_restore_the_selection_and_scope() {
    let mut f = fixture();
    f.select(&[f.r3]);
    f.session
        .dispatch(Command::Duplicate { ids: None })
        .unwrap();
    let copy = f.selection()[0];
    assert_ne!(copy, f.r3);
    assert_eq!(scope(f.doc(), &f.selection()), Some(f.h));
    f.select(&[]);
    f.session.dispatch(Command::Undo).unwrap();
    assert_eq!(
        f.selection(),
        vec![f.r3],
        "the selection before the duplicate"
    );
    assert_eq!(scope(f.doc(), &f.selection()), Some(f.h), "and its scope");
    f.session.dispatch(Command::Redo).unwrap();
    assert_eq!(f.selection(), vec![copy]);
}

// T-5: the marquee.

impl Fixture {
    /// A drag from `from` to `to` with `modifiers`, released unless `release` is false.
    fn drag(&mut self, from: [f64; 2], to: [f64; 2], modifiers: Modifiers, release: bool) {
        self.time += 1000.0;
        self.down(from, modifiers);
        let middle = [(from[0] + to[0]) / 2.0, (from[1] + to[1]) / 2.0];
        self.move_to(middle, modifiers);
        self.move_to(to, modifiers);
        if release {
            self.up(to, modifiers);
        }
    }
}

#[test]
fn t5_marquee_intersects_contains_adds_and_goes_deep() {
    let mut f = fixture();
    let none = Modifiers::default();
    f.drag([50.0, 50.0], [220.0, 220.0], none, true);
    assert_eq!(f.selection(), vec![f.r1], "intersect");
    f.drag([50.0, 50.0], [190.0, 190.0], mods(false, true, false), true);
    assert!(f.selection().is_empty(), "Alt: r1 is not inside");
    f.drag([50.0, 50.0], [210.0, 210.0], mods(false, true, false), true);
    assert_eq!(f.selection(), vec![f.r1], "Alt: inside");
    f.select(&[f.g]);
    f.drag([50.0, 50.0], [220.0, 220.0], mods(true, false, false), true);
    assert_eq!(f.selection(), vec![f.r1, f.g], "Shift adds");
    f.drag([280.0, 280.0], [420.0, 420.0], none, true);
    assert_eq!(f.selection(), vec![f.g], "top level");
    f.drag(
        [280.0, 280.0],
        [420.0, 420.0],
        mods(false, false, true),
        true,
    );
    assert_eq!(f.selection(), vec![f.r3], "Mod: deepest");
    f.select(&[]);
    f.drag([1100.0, -50.0], [-50.0, 1100.0], none, true);
    assert_eq!(
        f.selection(),
        vec![f.r1, f.g],
        "never artboards, hidden or locked nodes"
    );
}

#[test]
fn t5_marquee_keeps_the_scope() {
    let mut f = fixture();
    f.select(&[f.r3]);
    f.drag([440.0, 250.0], [600.0, 450.0], Modifiers::default(), true);
    assert_eq!(
        f.selection(),
        vec![f.r4],
        "only h's children are candidates"
    );
}

#[test]
fn t5_escape_and_pointer_cancel_restore_the_selection_at_the_press() {
    let mut f = fixture();
    f.select(&[f.g]);
    f.drag([50.0, 50.0], [220.0, 220.0], Modifiers::default(), false);
    assert_eq!(f.selection(), vec![f.r1], "live while dragging");
    f.key("Escape", false);
    assert_eq!(f.selection(), vec![f.g]);
    f.up([220.0, 220.0], Modifiers::default());
    assert_eq!(
        f.selection(),
        vec![f.g],
        "the rest of the gesture is ignored"
    );
    f.drag([50.0, 50.0], [220.0, 220.0], Modifiers::default(), false);
    f.session
        .handle_input(InputEvent::PointerCancel { pointer_id: 1 });
    assert_eq!(f.selection(), vec![f.g]);
    assert!(rects(&f.session).is_empty(), "no marquee left");
}

// T-8: the overlay.

fn lines(session: &Session) -> Vec<(Point, Point)> {
    session
        .overlay()
        .items
        .iter()
        .filter_map(|item| match *item {
            chromavel_render::OverlayItem::Line { from, to, .. } => Some((from, to)),
            chromavel_render::OverlayItem::Rect { .. }
            | chromavel_render::OverlayItem::Quad { .. } => None,
        })
        .collect()
}

/// The overlay's rectangles: handles (white-filled, M3.4) or the others.
fn overlay_rects(session: &Session, handles: bool) -> Vec<chromavel_core::Rect> {
    session
        .overlay()
        .items
        .iter()
        .filter_map(|item| match *item {
            chromavel_render::OverlayItem::Rect { rect, fill, .. }
                if (fill == Some(chromavel_core::Color::WHITE)) == handles =>
            {
                Some(rect)
            }
            chromavel_render::OverlayItem::Rect { .. }
            | chromavel_render::OverlayItem::Line { .. }
            | chromavel_render::OverlayItem::Quad { .. } => None,
        })
        .collect()
}

fn rects(session: &Session) -> Vec<chromavel_core::Rect> {
    overlay_rects(session, false)
}

fn handles(session: &Session) -> usize {
    overlay_rects(session, true).len()
}

fn square(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<(Point, Point)> {
    let corners = [
        Point::new(x0, y0),
        Point::new(x1, y0),
        Point::new(x1, y1),
        Point::new(x0, y1),
    ];
    (0..4).map(|i| (corners[i], corners[(i + 1) % 4])).collect()
}

#[test]
fn t8_outlines_follow_zoom_pan_and_rotation() {
    let mut f = fixture();
    f.select(&[f.r1]);
    assert_eq!(lines(&f.session), square(100.0, 100.0, 200.0, 200.0));
    assert!(rects(&f.session).is_empty(), "no bounding box for one node");
    assert_eq!(handles(&f.session), 8);
    f.session
        .set_viewport(Viewport::new(Point::new(50.0, 0.0), 2.0));
    f.session.publish(false);
    assert_eq!(lines(&f.session), square(100.0, 200.0, 300.0, 400.0));
    f.session.set_viewport(Viewport::new(Point::ORIGIN, 1.0));
    // A node turned by 90° about its origin at (700, 500): its box runs left.
    let artboard = f.artboard;
    let turned = f
        .session
        .dispatch(Command::InsertNode {
            node: NewNode {
                name: "Turned".to_owned(),
                transform: [0.0, 1.0, -1.0, 0.0, 700.0, 500.0],
                opacity: 1.0,
                blend_mode: BlendMode::Normal,
                visible: true,
                locked: false,
                kind: NodeKind::Shape(ShapeData::new(
                    ShapeGeometry::Rectangle {
                        corner_radii: [0.0; 4],
                    },
                    Size::new(100.0, 50.0),
                )),
                extensions: ExtensionMap::new(),
            },
            parent: ParentRef::Node(artboard),
            index: None,
        })
        .unwrap()
        .created[0];
    f.select(&[turned]);
    let expected = [
        (Point::new(700.0, 500.0), Point::new(700.0, 600.0)),
        (Point::new(700.0, 600.0), Point::new(650.0, 600.0)),
        (Point::new(650.0, 600.0), Point::new(650.0, 500.0)),
        (Point::new(650.0, 500.0), Point::new(700.0, 500.0)),
    ];
    let actual = lines(&f.session);
    assert_eq!(actual.len(), 4);
    for (a, e) in actual.iter().zip(expected) {
        assert!(
            (a.0 - e.0).hypot() < 1e-9 && (a.1 - e.1).hypot() < 1e-9,
            "{a:?} vs {e:?}"
        );
    }
}

#[test]
fn t8_multi_selection_box_hover_and_marquee() {
    let mut f = fixture();
    f.select(&[f.r1, f.g]);
    let outlines = lines(&f.session);
    assert_eq!(outlines.len(), 12, "an outline each and the selection box");
    assert_eq!(
        outlines[8..],
        square(100.0, 100.0, 550.0, 400.0),
        "the selection box"
    );
    assert!(rects(&f.session).is_empty());
    assert_eq!(handles(&f.session), 8);
    f.select(&[]);
    f.session.handle_input(InputEvent::PointerMove {
        pointer_id: 1,
        position: [150.0, 150.0],
        buttons: 0,
        modifiers: Modifiers::default(),
        pointer_type: PointerType::Mouse,
        pressure: None,
        coalesced: Vec::new(),
    });
    assert_eq!(
        lines(&f.session),
        square(100.0, 100.0, 200.0, 200.0),
        "hover"
    );
    f.select(&[f.r1]);
    assert_eq!(
        lines(&f.session).len(),
        4,
        "no hover outline on a selected node"
    );
    f.session
        .handle_input(InputEvent::PointerLeave { pointer_id: 1 });
    f.select(&[]);
    assert!(
        f.session.overlay().items.is_empty(),
        "leaving ends the hover"
    );
    f.drag([50.0, 50.0], [80.0, 90.0], Modifiers::default(), false);
    assert_eq!(
        rects(&f.session),
        vec![chromavel_core::Rect::new(50.0, 50.0, 80.0, 90.0)],
        "the marquee"
    );
    f.up([80.0, 90.0], Modifiers::default());
    assert!(rects(&f.session).is_empty());
}

#[test]
fn t8_above_the_limit_only_the_bounding_box_is_drawn() {
    let mut f = fixture();
    let artboard = f.artboard;
    for index in 0..super::super::tools::OUTLINE_LIMIT {
        let x = f64::from(u32::try_from(index % 20).unwrap()) * 10.0;
        rect(
            &mut f.session,
            ParentRef::Node(artboard),
            "Many",
            [x, 600.0],
            (true, false),
        );
    }
    f.session.dispatch(Command::SelectAll).unwrap();
    assert!(f.selection().len() > super::super::tools::OUTLINE_LIMIT);
    assert_eq!(lines(&f.session).len(), 4, "only the selection box");
    assert_eq!(handles(&f.session), 8);
}
