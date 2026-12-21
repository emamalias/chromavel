//! The active page and the page commands (SPEC-EDT-012 steps 1 – 5; T-1 – T-6,
//! T-13's round trip).

use std::io::Cursor;

use chromavel_core::{
    Affine, ApplyOutcome, BlendMode, ExtensionMap, Guide, GuideAxis, GuideId, Page, PageId,
    PagePatch, Point, PropPatch, ShapeData, ShapeGeometry,
};
use image::{ImageFormat, RgbaImage};

use super::*;
use crate::host::LocalHost;
use crate::protocol::{
    FitTarget, InputEvent, Modifiers, NewNode, PageRow, PagesState, PasteContent, PastePlacement,
    PointerButton, PointerType, ViewModelKind, ViewModelPatch, codes,
};

/// Three pages. `a`: an artboard of 400 × 300 at the origin. `b`: an artboard
/// of the same size at (2000, 500) and a vertical guide at 2050. Each holds a
/// 40 × 40 rectangle at its (100, 100). `c`: no artboard, a 100 × 50
/// rectangle at (−500, −500).
struct Fixture {
    session: Session,
    a: PageId,
    b: PageId,
    c: PageId,
    artboard_a: NodeId,
    artboard_b: NodeId,
    rect_a: NodeId,
    rect_b: NodeId,
    rect_c: NodeId,
}

const CANVAS: [f64; 2] = [800.0, 600.0];

fn rectangle(id: NodeId, parent: ParentRef, size: [f64; 2], at: [f64; 2]) -> Node {
    Node::new(
        id,
        parent,
        "Rect",
        NodeKind::Shape(ShapeData::new(
            ShapeGeometry::Rectangle {
                corner_radii: [0.0; 4],
            },
            Size::new(size[0], size[1]),
        )),
    )
    .with_transform(Affine::translate((at[0], at[1])))
}

fn insert_op(node: Node) -> Op {
    Op::InsertSubtree {
        root: node.id(),
        parent: node.parent(),
        nodes: vec![node],
        index: 0,
    }
}

/// Applies `ops` as one undoable step, as a document-changing command does.
fn step(session: &mut Session, ops: Vec<Op>) {
    session.commit_user(ops, Label::new("test"), None).unwrap();
    session.publish(false);
}

fn remote(session: &mut Session, ops: Vec<Op>) {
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
    let outcome = session.apply_remote(&serde_json::to_string(&tx).unwrap());
    assert!(!matches!(outcome, ApplyOutcome::Rejected(_)), "{outcome:?}");
}

fn bytes(session: &Session) -> Vec<u8> {
    match session.query(&Query::SerializeDocument).unwrap() {
        QueryResult::Document { bytes, .. } => bytes,
        other => panic!("a document, got {other:?}"),
    }
}

fn load(session: &mut Session, bytes: Vec<u8>) {
    session
        .dispatch(Command::LoadDocument {
            bytes,
            format_version: None,
        })
        .unwrap();
}

fn set_canvas(session: &mut Session, [width, height]: [u32; 2]) {
    session
        .dispatch(Command::SetCanvasSize {
            size: [f64::from(width), f64::from(height)],
            device_pixel_ratio: 1.0,
            pixel_size: [width, height],
        })
        .unwrap();
}

/// The fixture's document, opened with `LoadDocument` in a session that is
/// read-only or not, on a canvas of 800 × 600.
fn fixture_with(read_only: bool) -> Fixture {
    let mut session = Session::new(SessionConfig::default(), Box::new(SequentialHost::new()));
    let artboard_a = session
        .dispatch(Command::NewDocument {
            name: "Deck".to_owned(),
            page_name: "A".to_owned(),
            artboard_name: "Artboard".to_owned(),
            artboard_size: [400.0, 300.0],
            background: None,
        })
        .unwrap()
        .created[0];
    let a = session.active_page().unwrap();
    let (b, c) = (PageId::from_raw(0xb0), PageId::from_raw(0xc0));
    let artboard_b = NodeId::from_raw(0xb1);
    let [rect_a, rect_b, rect_c] = [0xa2, 0xb2, 0xc2].map(NodeId::from_raw);
    let guide = Guide::new(GuideId::from_raw(0xb3), GuideAxis::Vertical, 2050.0);
    let square = |id, parent| rectangle(id, ParentRef::Node(parent), [40.0, 40.0], [100.0, 100.0]);
    step(
        &mut session,
        vec![
            insert_op(square(rect_a, artboard_a)),
            Op::InsertPage {
                page: Page::new(b, "B").with_guides(vec![guide]),
                nodes: Vec::new(),
                index: 1,
            },
            insert_op(
                Node::new(
                    artboard_b,
                    ParentRef::Page(b),
                    "Second",
                    NodeKind::Artboard(ArtboardData::new(Size::new(400.0, 300.0))),
                )
                .with_transform(Affine::translate((2000.0, 500.0))),
            ),
            insert_op(square(rect_b, artboard_b)),
            Op::InsertPage {
                page: Page::new(c, "C"),
                nodes: Vec::new(),
                index: 2,
            },
            insert_op(rectangle(
                rect_c,
                ParentRef::Page(c),
                [100.0, 50.0],
                [-500.0, -500.0],
            )),
        ],
    );
    let document = bytes(&session);
    let config = SessionConfig {
        read_only,
        ..SessionConfig::default()
    };
    let mut session = Session::new(config, Box::new(SequentialHost::new()));
    set_canvas(&mut session, [800, 600]);
    load(&mut session, document);
    // This session's host counts from 1 as the first one's did: past the
    // document's IDs and those the tests write out, so that new nodes get their
    // own.
    for _ in 0..0x1000 {
        let _ = NodeId::generate(&mut session.ids);
    }
    session.drain_events();
    Fixture {
        session,
        a,
        b,
        c,
        artboard_a,
        artboard_b,
        rect_a,
        rect_b,
        rect_c,
    }
}

fn fixture() -> Fixture {
    fixture_with(false)
}

fn activate(session: &mut Session, page: PageId) {
    session.dispatch(Command::SetActivePage { page }).unwrap();
    assert_eq!(session.active_page(), Some(page));
}

fn select(session: &mut Session, ids: &[NodeId]) {
    session
        .dispatch(Command::Select {
            ids: ids.to_vec(),
            mode: SelectMode::Replace,
        })
        .unwrap();
}

fn opacity(id: NodeId, value: f32) -> Command {
    let mut patch = PropPatch::default();
    patch.common.opacity = Some(value);
    Command::SetProps {
        ids: Some(vec![id]),
        patch,
    }
}

/// Zoom and the page point at the canvas's center.
fn view(session: &Session) -> (f64, Point) {
    let view = session.viewport();
    (view.zoom, view.screen_to_page(view.center()))
}

#[track_caller]
fn assert_view(session: &Session, (zoom, center): (f64, Point)) {
    let (z, c) = view(session);
    assert!(
        (z - zoom).abs() < 1e-9 && (c - center).hypot() < 1e-9,
        "{z} at {c:?}, expected {zoom} at {center:?}"
    );
}

/// The view that fits a rectangle of `size` centered on `center` in the
/// canvas (SPEC-EDT-001 FR-7).
fn fitted(size: [f64; 2], center: [f64; 2]) -> (f64, Point) {
    let zoom = ((CANVAS[0] - 96.0) / size[0]).min((CANVAS[1] - 96.0) / size[1]);
    (zoom, Point::new(center[0], center[1]))
}

/// The canvas point of a page point.
fn on_canvas(session: &Session, x: f64, y: f64) -> [f64; 2] {
    let p = session.viewport().page_to_screen(Point::new(x, y));
    [p.x, p.y]
}

fn snapshot(session: &Session, model: ViewModelKind) -> ViewModelPatch {
    match session.query(&Query::GetViewModel { model }).unwrap() {
        QueryResult::ViewModel { patch } => patch,
        other => panic!("a view model, got {other:?}"),
    }
}

fn row_ids(session: &Session) -> Vec<NodeId> {
    match snapshot(session, ViewModelKind::LayerTree) {
        ViewModelPatch::LayerTree {
            reset: Some(rows), ..
        } => rows.iter().map(|row| row.id).collect(),
        other => panic!("layer rows, got {other:?}"),
    }
}

fn pages_state(session: &Session) -> PagesState {
    match snapshot(session, ViewModelKind::Pages) {
        ViewModelPatch::Pages {
            state: Some(state), ..
        } => state,
        other => panic!("pages, got {other:?}"),
    }
}

/// The states of the `Pages` patches queued since the last drain.
fn pages_patches(session: &mut Session) -> Vec<Option<PagesState>> {
    session
        .drain_events()
        .into_iter()
        .filter_map(|event| match event {
            EngineEvent::ViewModel {
                patch: ViewModelPatch::Pages { state, .. },
            } => Some(state),
            _ => None,
        })
        .collect()
}

fn down(position: [f64; 2]) -> InputEvent {
    InputEvent::PointerDown {
        pointer_id: 1,
        position,
        button: PointerButton::Primary,
        buttons: 1,
        modifiers: Modifiers::default(),
        pointer_type: PointerType::Mouse,
        pressure: None,
        ruler: None,
    }
}

fn moved(position: [f64; 2]) -> InputEvent {
    InputEvent::PointerMove {
        pointer_id: 1,
        position,
        buttons: 1,
        modifiers: Modifiers::default(),
        pointer_type: PointerType::Mouse,
        pressure: None,
        coalesced: Vec::new(),
    }
}

fn png() -> Vec<u8> {
    let mut out = Cursor::new(Vec::new());
    RgbaImage::new(8, 8)
        .write_to(&mut out, ImageFormat::Png)
        .unwrap();
    out.into_inner()
}

/// Submits a deferred command and returns the node it created.
fn run(session: &mut Session, command: Command) -> NodeId {
    let mut host = LocalHost::default();
    let result = match session.submit(7, command) {
        Some(result) => result,
        None => {
            host.run(session);
            session.take_completed().remove(0).1
        }
    };
    result.unwrap().created[0]
}

fn code(result: Result<CommandOutcome, EngineError>) -> String {
    result.unwrap_err().code
}

// ---------------------------------------------------------------------------
// T-1: the active page.
// ---------------------------------------------------------------------------

#[test]
fn t1_the_first_page_is_active_after_new_and_load_document() {
    let mut session = Session::new(SessionConfig::default(), Box::new(SequentialHost::new()));
    assert_eq!(session.active_page(), None);
    session
        .dispatch(Command::NewDocument {
            name: "New".to_owned(),
            page_name: "Page 1".to_owned(),
            artboard_name: "Artboard".to_owned(),
            artboard_size: [10.0, 10.0],
            background: None,
        })
        .unwrap();
    let only = session.document().unwrap().pages()[0];
    assert_eq!(session.active_page(), Some(only));

    let mut f = fixture();
    assert_eq!(f.session.active_page(), Some(f.a));
    // Also when the same document, whose IDs are the same, is opened again
    // while another page is active.
    activate(&mut f.session, f.c);
    let document = bytes(&f.session);
    load(&mut f.session, document);
    assert_eq!(f.session.active_page(), Some(f.a));
    assert_view(&f.session, fitted([400.0, 300.0], [200.0, 150.0]));
}

#[test]
fn t1_set_active_page_records_nothing_and_clears_the_selection() {
    let mut f = fixture();
    f.session.dispatch(opacity(f.rect_a, 0.5)).unwrap();
    select(&mut f.session, &[f.rect_a]);
    f.session.drain_events();
    let before = f.session.document().unwrap().clone();
    let history = f.session.history().state();

    activate(&mut f.session, f.b);
    assert!(f.session.selection().is_empty());
    assert_eq!(f.session.document().unwrap(), &before);
    assert_eq!(f.session.document().unwrap().revision(), before.revision());
    assert_eq!(f.session.history().state(), history);
    let events = f.session.drain_events();
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, EngineEvent::DocumentDirty { .. })),
        "turning a page does not make the design dirty"
    );
    let layers: Vec<_> = events
        .iter()
        .filter_map(|event| match event {
            EngineEvent::ViewModel {
                patch: patch @ ViewModelPatch::LayerTree { reset, .. },
            } => Some((patch, reset)),
            _ => None,
        })
        .collect();
    assert_eq!(layers.len(), 1);
    assert!(layers[0].1.is_some(), "a reset: {:?}", layers[0].0);
    assert_eq!(row_ids(&f.session), [f.artboard_b, f.rect_b]);

    // The same page again: nothing.
    activate(&mut f.session, f.b);
    assert!(f.session.drain_events().is_empty());
}

#[test]
fn t1_errors_and_read_only() {
    let mut session = Session::new(SessionConfig::default(), Box::new(SequentialHost::new()));
    let page = PageId::from_raw(1);
    assert_eq!(
        code(session.dispatch(Command::SetActivePage { page })),
        "session.no_document"
    );
    let mut f = fixture();
    select(&mut f.session, &[f.rect_a]);
    assert_eq!(
        code(f.session.dispatch(Command::SetActivePage { page })),
        codes::PAGE_NOT_FOUND
    );
    assert_eq!(f.session.active_page(), Some(f.a));
    assert_eq!(f.session.selection(), [f.rect_a]);

    let mut f = fixture_with(true);
    activate(&mut f.session, f.b);
    f.session.dispatch(Command::SelectAll).unwrap();
    assert_eq!(f.session.selection(), [f.rect_b]);
}

#[test]
fn t1_a_gesture_and_an_interaction_are_committed_unless_the_page_is_active() {
    let mut f = fixture();
    let press = on_canvas(&f.session, 120.0, 120.0);
    f.session.handle_input(down(press));
    f.session.handle_input(moved([press[0] + 50.0, press[1]]));
    assert!(f.session.tool_interaction_active());
    // Naming the active page interrupts nothing.
    activate(&mut f.session, f.a);
    assert!(f.session.tool_interaction_active());
    assert!(!f.session.history().state().can_undo);

    activate(&mut f.session, f.b);
    assert!(f.session.interaction.is_none());
    assert!(f.session.history().state().can_undo, "committed as a step");
    let settled = f.session.document().unwrap().clone();
    // The rest of the gesture is ignored.
    f.session.handle_input(moved([press[0] + 90.0, press[1]]));
    assert_eq!(f.session.document().unwrap(), &settled);
}

#[test]
fn t1_the_queries_and_the_selection_act_on_the_active_page() {
    let mut f = fixture();
    activate(&mut f.session, f.b);
    f.session.dispatch(Command::SelectAll).unwrap();
    assert_eq!(f.session.selection(), [f.rect_b]);
    select(&mut f.session, &[]);

    // Hit testing: a click, and the context target.
    let at = on_canvas(&f.session, 2120.0, 620.0);
    let target = f
        .session
        .query(&Query::GetContextTarget { canvas: Some(at) })
        .unwrap();
    assert_eq!(
        target,
        QueryResult::ContextTarget {
            select: Some(vec![f.rect_b]),
            anchor: at,
        }
    );
    f.session.handle_input(down(at));
    assert_eq!(f.session.selection(), [f.rect_b]);
    f.session
        .handle_input(InputEvent::PointerCancel { pointer_id: 1 });

    // The marquee.
    select(&mut f.session, &[]);
    let start = on_canvas(&f.session, 2060.0, 560.0);
    f.session.handle_input(down(start));
    f.session
        .handle_input(moved(on_canvas(&f.session, 2200.0, 700.0)));
    assert_eq!(f.session.selection(), [f.rect_b]);
    f.session
        .handle_input(InputEvent::PointerCancel { pointer_id: 1 });

    // Guides and the snap targets.
    let ViewModelPatch::Guides { state, .. } = snapshot(&f.session, ViewModelKind::Guides) else {
        panic!("guides");
    };
    assert_eq!(state.guides.len(), 1);
    let snapped = f.session.snap_targets(&[]);
    activate(&mut f.session, f.a);
    assert_ne!(snapped, f.session.snap_targets(&[]));
    f.session
        .dispatch(Command::AddGuide {
            axis: GuideAxis::Horizontal,
            position: Some(10.0),
        })
        .unwrap();
    let doc = f.session.document().unwrap();
    let count = |page| doc.page(page).unwrap().guides().len();
    assert_eq!((count(f.a), count(f.b)), (1, 1));
}

#[test]
fn t1_new_content_goes_to_the_active_page() {
    let mut f = fixture();
    let page_of = |f: &Fixture, id| f.session.document().unwrap().page_of(id);
    select(&mut f.session, &[f.rect_a]);
    let QueryResult::Fragment { bytes, .. } = f.session.query(&Query::SerializeSelection).unwrap()
    else {
        panic!("a fragment");
    };
    let import = Command::ImportImage {
        bytes: png(),
        name: "dot.png".to_owned(),
        target: None,
        at: None,
        canvas: None,
    };
    let paste = |content, placement| Command::Paste { content, placement };
    let fragment = PasteContent::Fragment { bytes };
    let text = PasteContent::Text {
        text: "Hello".to_owned(),
    };

    activate(&mut f.session, f.b);
    // Into the current artboard; its page has one.
    let image = run(&mut f.session, import.clone());
    assert_eq!(
        f.session.document().unwrap().parent(image),
        Some(ParentRef::Node(f.artboard_b))
    );
    // The source's parent is on another page, so it is no home (FR-35).
    for placement in [PastePlacement::Auto, PastePlacement::InPlace] {
        let pasted = run(&mut f.session, paste(fragment.clone(), placement));
        assert_eq!(page_of(&f, pasted), Some(f.b));
        assert_eq!(f.session.selection(), [pasted]);
    }
    let pasted = run(&mut f.session, paste(text, PastePlacement::Auto));
    assert_eq!(page_of(&f, pasted), Some(f.b));

    // On a page without an artboard: the page.
    activate(&mut f.session, f.c);
    let image = run(&mut f.session, import);
    assert_eq!(
        f.session.document().unwrap().parent(image),
        Some(ParentRef::Page(f.c))
    );

    // A creation tool.
    f.session
        .dispatch(Command::SetTool {
            tool: "chromavel.tool.rectangle".to_owned(),
        })
        .unwrap();
    f.session.handle_input(down([10.0, 10.0]));
    f.session.handle_input(moved([60.0, 60.0]));
    f.session.handle_input(InputEvent::PointerUp {
        pointer_id: 1,
        position: [60.0, 60.0],
        button: PointerButton::Primary,
        buttons: 0,
        modifiers: Modifiers::default(),
        pointer_type: PointerType::Mouse,
    });
    let drawn = f.session.selection()[0];
    assert_eq!(page_of(&f, drawn), Some(f.c));
}

#[test]
fn t1_fits_use_the_active_page() {
    let mut f = fixture();
    activate(&mut f.session, f.b);
    f.session
        .dispatch(Command::ZoomTo {
            zoom: 3.0,
            anchor: None,
        })
        .unwrap();
    let expected = fitted([400.0, 300.0], [2200.0, 650.0]);
    for target in [
        FitTarget::All,
        FitTarget::Artboard { id: None },
        FitTarget::Artboard {
            id: Some(f.artboard_b),
        },
    ] {
        f.session.dispatch(Command::ZoomToFit { target }).unwrap();
        assert_view(&f.session, expected);
    }
    // An artboard of another page is not one to fit.
    let result = f.session.dispatch(Command::ZoomToFit {
        target: FitTarget::Artboard {
            id: Some(f.artboard_a),
        },
    });
    assert_eq!(code(result), "op.node_not_found");
}

// ---------------------------------------------------------------------------
// T-2: the selection, and what does not depend on the active page.
// ---------------------------------------------------------------------------

#[test]
fn t2_the_selection_holds_only_nodes_of_the_active_page() {
    let mut f = fixture();
    select(&mut f.session, &[f.rect_b, f.rect_a, f.rect_c]);
    assert_eq!(f.session.selection(), [f.rect_a]);
    select(&mut f.session, &[f.rect_b]);
    assert!(f.session.selection().is_empty());

    // A remote move to another page takes the node out of the selection.
    select(&mut f.session, &[f.rect_a]);
    let to_c = Op::MoveNode {
        id: f.rect_a,
        parent: ParentRef::Page(f.c),
        index: 0,
    };
    remote(&mut f.session, vec![to_c]);
    assert!(f.session.selection().is_empty());
    assert_eq!(f.session.active_page(), Some(f.a));
}

#[test]
fn t2_commands_by_id_and_the_stored_project_do_not_depend_on_the_active_page() {
    let mut f = fixture();
    let first = bytes(&f.session);
    let summary = crate::jobs::document_summary(&first, chromavel_io::FORMAT_VERSION).unwrap();
    activate(&mut f.session, f.c);
    assert_eq!(bytes(&f.session), first);
    assert_eq!(summary.artboard, Some([400.0, 300.0]));

    f.session
        .dispatch(Command::DeleteNodes {
            ids: Some(vec![f.rect_a]),
        })
        .unwrap();
    assert!(f.session.document().unwrap().node(f.rect_a).is_none());
    assert_eq!(f.session.active_page(), Some(f.c));

    // A copy made on another page is not selected here.
    f.session
        .dispatch(Command::Duplicate {
            ids: Some(vec![f.rect_b]),
        })
        .unwrap();
    assert!(f.session.selection().is_empty());
    assert_eq!(f.session.active_page(), Some(f.c));
}

// ---------------------------------------------------------------------------
// T-3: the viewport per page.
// ---------------------------------------------------------------------------

#[test]
fn t3_each_page_is_found_where_it_was_left() {
    let mut f = fixture();
    let left = chromavel_render::Viewport::new(Point::new(30.0, -20.0), 2.5);
    f.session.set_viewport(left);
    let expected = view(&f.session);

    // Not shown before: the first artboard, or all the content without one.
    activate(&mut f.session, f.b);
    assert_view(&f.session, fitted([400.0, 300.0], [2200.0, 650.0]));
    activate(&mut f.session, f.c);
    assert_view(&f.session, fitted([100.0, 50.0], [-450.0, -475.0]));

    activate(&mut f.session, f.a);
    assert_view(&f.session, expected);

    // The remembered point is at the center of the canvas as it is now.
    activate(&mut f.session, f.b);
    set_canvas(&mut f.session, [500, 900]);
    activate(&mut f.session, f.a);
    assert_view(&f.session, expected);
}

#[test]
fn t3_the_memory_lasts_until_another_document_opens() {
    let mut f = fixture();
    f.session
        .set_viewport(chromavel_render::Viewport::new(Point::ORIGIN, 9.0));
    activate(&mut f.session, f.b);
    let document = bytes(&f.session);
    load(&mut f.session, document);
    activate(&mut f.session, f.b);
    activate(&mut f.session, f.a);
    assert_view(&f.session, fitted([400.0, 300.0], [200.0, 150.0]));
}

#[test]
fn t3_pages_turned_before_the_canvas_has_a_size() {
    let mut f = fixture();
    f.session
        .set_viewport(chromavel_render::Viewport::new(Point::ORIGIN, 9.0));
    let expected = view(&f.session);
    set_canvas(&mut f.session, [0, 0]);
    activate(&mut f.session, f.b);
    activate(&mut f.session, f.a);
    activate(&mut f.session, f.b);
    set_canvas(&mut f.session, [800, 600]);
    assert_view(&f.session, fitted([400.0, 300.0], [2200.0, 650.0]));
    activate(&mut f.session, f.a);
    let (zoom, _) = view(&f.session);
    assert!((zoom - expected.0).abs() < 1e-9);
}

// ---------------------------------------------------------------------------
// T-5: following a removed page and a step.
// ---------------------------------------------------------------------------

#[test]
fn t5_a_removed_page_gives_way_to_the_one_at_its_index() {
    // By a command's transaction and by a remote one alike.
    for by in [step, remote] as [fn(&mut Session, Vec<Op>); 2] {
        for (index, next) in [(0, 1), (1, 2), (2, 1)] {
            let mut f = fixture();
            let pages = [f.a, f.b, f.c];
            f.session.dispatch(Command::SelectAll).unwrap();
            activate(&mut f.session, pages[index]);
            f.session.dispatch(Command::SelectAll).unwrap();
            by(&mut f.session, vec![Op::RemovePage { id: pages[index] }]);
            assert_eq!(f.session.active_page(), Some(pages[next]), "page {index}");
            assert!(f.session.selection().is_empty());
            assert_eq!(pages_state(&f.session).active, pages[next]);
        }
    }
}

#[test]
fn t5_the_index_is_the_one_the_page_had_last() {
    let mut f = fixture();
    // B, C, A: with A active and last, its removal shows C.
    step(&mut f.session, vec![Op::MovePage { id: f.a, index: 2 }]);
    assert_eq!(f.session.active_page(), Some(f.a));
    remote(&mut f.session, vec![Op::RemovePage { id: f.a }]);
    assert_eq!(f.session.active_page(), Some(f.c));
}

#[test]
fn t5_a_gesture_on_a_removed_page_is_cancelled() {
    let mut f = fixture();
    activate(&mut f.session, f.b);
    let press = on_canvas(&f.session, 2120.0, 620.0);
    f.session.handle_input(down(press));
    f.session.handle_input(moved([press[0] + 50.0, press[1]]));
    assert!(f.session.tool_interaction_active());
    remote(&mut f.session, vec![Op::RemovePage { id: f.b }]);
    assert!(f.session.interaction.is_none());
    assert_eq!(f.session.active_page(), Some(f.c));
    let settled = f.session.document().unwrap().clone();
    f.session.handle_input(moved([press[0] + 90.0, press[1]]));
    assert_eq!(f.session.document().unwrap(), &settled);
    assert!(f.session.selection().is_empty());
}

#[test]
fn t5_undo_and_redo_of_an_inserted_page() {
    let mut f = fixture();
    let new = PageId::from_raw(0xd0);
    let insert = Op::InsertPage {
        page: Page::new(new, "New"),
        nodes: Vec::new(),
        index: 1,
    };
    step(&mut f.session, vec![insert]);
    activate(&mut f.session, new);
    f.session
        .set_viewport(chromavel_render::Viewport::new(Point::new(5.0, 6.0), 4.0));
    let expected = view(&f.session);

    f.session.dispatch(Command::Undo).unwrap();
    assert_eq!(f.session.active_page(), Some(f.b), "now at its index");
    f.session.dispatch(Command::Redo).unwrap();
    assert_eq!(f.session.active_page(), Some(new), "it came back");
    assert_view(&f.session, expected);
}

#[test]
fn t5_undo_and_redo_of_a_removed_page() {
    let mut f = fixture();
    activate(&mut f.session, f.b);
    step(&mut f.session, vec![Op::RemovePage { id: f.b }]);
    assert_eq!(f.session.active_page(), Some(f.c));
    f.session.dispatch(Command::Undo).unwrap();
    assert_eq!(f.session.active_page(), Some(f.b));
    f.session.dispatch(Command::Redo).unwrap();
    assert_eq!(f.session.active_page(), Some(f.c));
}

#[test]
fn t5_undo_and_redo_show_the_page_they_change() {
    let mut f = fixture();
    activate(&mut f.session, f.b);
    select(&mut f.session, &[f.rect_b]);
    f.session.dispatch(opacity(f.rect_b, 0.5)).unwrap();
    // Nodes that go away name their page through their parent.
    f.session
        .dispatch(Command::InsertNode {
            node: NewNode {
                name: "Ellipse".to_owned(),
                transform: Affine::IDENTITY.as_coeffs(),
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
            parent: ParentRef::Page(f.b),
            index: None,
        })
        .unwrap();
    activate(&mut f.session, f.a);

    for command in [Command::Undo, Command::Undo, Command::Redo, Command::Redo] {
        activate(&mut f.session, f.a);
        f.session.dispatch(command.clone()).unwrap();
        assert_eq!(f.session.active_page(), Some(f.b), "{command:?}");
        assert!(!f.session.selection().is_empty(), "the step's selection");
    }

    // Guides and page properties count as well.
    f.session.dispatch(Command::ClearGuides).unwrap();
    activate(&mut f.session, f.a);
    f.session.dispatch(Command::Undo).unwrap();
    assert_eq!(f.session.active_page(), Some(f.b));
    let rename = Op::SetPageProps {
        id: f.c,
        patch: PagePatch {
            name: Some("Last".to_owned()),
            ..PagePatch::default()
        },
    };
    step(&mut f.session, vec![rename]);
    assert_eq!(f.session.active_page(), Some(f.b), "only a step follows");
    f.session.dispatch(Command::Undo).unwrap();
    assert_eq!(f.session.active_page(), Some(f.c));
}

#[test]
fn t5_what_does_not_turn_the_page() {
    let mut f = fixture();
    // A step that only moves pages.
    step(&mut f.session, vec![Op::MovePage { id: f.c, index: 0 }]);
    f.session.dispatch(Command::Undo).unwrap();
    assert_eq!(f.session.active_page(), Some(f.a));
    // A step that changes the active page too.
    let both = [f.rect_a, f.rect_c].map(|id| Op::MoveNode {
        id,
        parent: ParentRef::Page(f.b),
        index: 0,
    });
    step(&mut f.session, both.to_vec());
    f.session.dispatch(Command::Undo).unwrap();
    assert_eq!(f.session.active_page(), Some(f.a));
    // A remote edit elsewhere.
    remote(&mut f.session, vec![Op::RemoveNode { id: f.rect_b }]);
    assert_eq!(f.session.active_page(), Some(f.a));
    // The document's own name.
    f.session
        .dispatch(Command::SetDocumentName {
            name: "Renamed".to_owned(),
        })
        .unwrap();
    f.session.dispatch(Command::Undo).unwrap();
    assert_eq!(f.session.active_page(), Some(f.a));
}

// ---------------------------------------------------------------------------
// T-6: the `Pages` view model.
// ---------------------------------------------------------------------------

#[test]
fn t6_the_pages_view_model() {
    let session = Session::new(SessionConfig::default(), Box::new(SequentialHost::new()));
    assert_eq!(
        snapshot(&session, ViewModelKind::Pages),
        ViewModelPatch::Pages {
            revision: 0,
            state: None
        }
    );

    let mut f = fixture();
    let row = |id, name: &str, artboards| PageRow {
        id,
        name: name.to_owned(),
        artboards,
    };
    let state = PagesState {
        pages: vec![row(f.a, "A", 1), row(f.b, "B", 1), row(f.c, "C", 0)],
        active: f.a,
        current_artboard: Some(f.artboard_a),
    };
    assert_eq!(pages_state(&f.session), state);

    // Sent only when it changes.
    f.session.dispatch(opacity(f.rect_a, 0.5)).unwrap();
    assert!(pages_patches(&mut f.session).is_empty());
    activate(&mut f.session, f.c);
    let expected = PagesState {
        active: f.c,
        current_artboard: None,
        ..state.clone()
    };
    assert_eq!(pages_patches(&mut f.session), [Some(expected)]);

    // A remote change of the list.
    remote(&mut f.session, vec![Op::MovePage { id: f.c, index: 0 }]);
    let moved = PagesState {
        pages: vec![row(f.c, "C", 0), row(f.a, "A", 1), row(f.b, "B", 1)],
        active: f.c,
        current_artboard: None,
    };
    assert_eq!(pages_patches(&mut f.session), [Some(moved)]);
}

#[test]
fn t6_the_current_artboard_follows_the_selection() {
    let mut f = fixture();
    let (second, inside, loose) = (
        NodeId::from_raw(0xe1),
        NodeId::from_raw(0xe2),
        NodeId::from_raw(0xe3),
    );
    let artboard = Node::new(
        second,
        ParentRef::Page(f.a),
        "Second",
        NodeKind::Artboard(ArtboardData::new(Size::new(50.0, 50.0))),
    );
    let on_page = rectangle(loose, ParentRef::Page(f.a), [5.0, 5.0], [900.0, 0.0]);
    step(
        &mut f.session,
        vec![
            Op::InsertSubtree {
                nodes: vec![artboard],
                root: second,
                parent: ParentRef::Page(f.a),
                index: 1,
            },
            insert_op(rectangle(
                inside,
                ParentRef::Node(second),
                [5.0, 5.0],
                [0.0, 0.0],
            )),
            Op::InsertSubtree {
                nodes: vec![on_page],
                root: loose,
                parent: ParentRef::Page(f.a),
                index: 2,
            },
        ],
    );
    assert_eq!(pages_state(&f.session).pages[0].artboards, 2);
    for (ids, current) in [
        (vec![second], second),
        (vec![inside], second),
        (vec![loose], f.artboard_a),
        (vec![], f.artboard_a),
    ] {
        select(&mut f.session, &ids);
        assert_eq!(
            pages_state(&f.session).current_artboard,
            Some(current),
            "{ids:?}"
        );
    }
}

// ---------------------------------------------------------------------------
// T-4: the page commands, with their parts of T-3, T-5, T-6 and T-13.
// ---------------------------------------------------------------------------

fn add_page() -> Command {
    Command::AddPage {
        name: "Page".to_owned(),
        artboard_name: "Artboard".to_owned(),
    }
}

fn duplicate(page: Option<PageId>) -> Command {
    Command::DuplicatePage {
        page,
        name: "Copy".to_owned(),
    }
}

fn rename(page: Option<PageId>, name: &str) -> Command {
    Command::RenamePage {
        page,
        name: name.to_owned(),
    }
}

fn delete(page: Option<PageId>) -> Command {
    Command::DeletePage { page }
}

fn reorder(page: Option<PageId>, index: u32) -> Command {
    Command::ReorderPage { page, index }
}

/// Dispatches `command`, one step labeled `label`, and checks that undo and
/// redo restore the document before and after it.
#[track_caller]
fn one_step(session: &mut Session, command: Command, label: &str) -> CommandOutcome {
    let before = session.document().unwrap().clone();
    let outcome = session.dispatch(command).unwrap();
    let after = session.document().unwrap().clone();
    assert!(after.validate().is_ok());
    assert_eq!(
        session.history().state().undo_label,
        Some(Label::new(label))
    );
    session.dispatch(Command::Undo).unwrap();
    assert_eq!(session.document().unwrap(), &before, "undone");
    session.dispatch(Command::Redo).unwrap();
    assert_eq!(session.document().unwrap(), &after, "redone");
    outcome
}

fn page_names(session: &Session) -> Vec<String> {
    let rows = pages_state(session).pages;
    rows.into_iter().map(|row| row.name).collect()
}

#[test]
fn t4_add_page_takes_after_the_current_artboard() {
    let mut f = fixture();
    // The second artboard of A, transparent and turned, is the current one.
    let wide = NodeId::from_raw(0xe1);
    let artboard = Node::new(
        wide,
        ParentRef::Page(f.a),
        "Wide",
        NodeKind::Artboard(
            ArtboardData::new(Size::new(640.0, 90.0))
                .with_background(None)
                .with_clip_content(false),
        ),
    )
    .with_transform(Affine::rotate(0.3));
    step(
        &mut f.session,
        vec![Op::InsertSubtree {
            nodes: vec![artboard],
            root: wide,
            parent: ParentRef::Page(f.a),
            index: 1,
        }],
    );
    select(&mut f.session, &[wide]);
    let outcome = one_step(&mut f.session, add_page(), "command.add_page");
    let added = f.session.active_page().unwrap();
    assert_eq!(page_names(&f.session), ["A", "Page 1", "B", "C"]);
    assert!(f.session.selection().is_empty());
    let doc = f.session.document().unwrap();
    assert_eq!(doc.pages()[1], added);
    assert_eq!(outcome.created, doc.page(added).unwrap().children());
    let node = doc.node(outcome.created[0]).unwrap();
    assert_eq!(node.name(), "Artboard 1");
    assert_eq!(node.transform(), Affine::IDENTITY);
    assert_eq!(
        node.kind(),
        &NodeKind::Artboard(ArtboardData::new(Size::new(640.0, 90.0)).with_background(None))
    );
    assert_view(&f.session, fitted([640.0, 90.0], [320.0, 45.0]));

    // The lowest free number, whatever page holds the others.
    f.session.dispatch(rename(Some(f.c), "Page 3")).unwrap();
    f.session.dispatch(add_page()).unwrap();
    f.session.dispatch(add_page()).unwrap();
    assert_eq!(
        page_names(&f.session),
        ["A", "Page 1", "Page 2", "Page 4", "B", "Page 3"]
    );

    // Without an artboard to take after: empty.
    activate(&mut f.session, f.c);
    let outcome = one_step(&mut f.session, add_page(), "command.add_page");
    assert!(outcome.created.is_empty());
    let added = f.session.active_page().unwrap();
    let doc = f.session.document().unwrap();
    assert_eq!(doc.pages().last(), Some(&added));
    assert!(doc.page(added).unwrap().children().is_empty());
}

/// Every node under `page`, in pre-order.
fn tree(doc: &Document, page: PageId) -> Vec<&Node> {
    super::resolvers::page_order(doc, page)
        .filter_map(|id| doc.node(id))
        .collect()
}

#[test]
fn t4_duplicate_page_copies_everything_under_new_ids() {
    let mut f = fixture();
    // Extension data and unknown members, on the page, a guide and a node.
    let mut value: serde_json::Value = serde_json::from_slice(&bytes(&f.session)).unwrap();
    {
        let page = &mut value["pages"][1];
        page["extensions"] = serde_json::json!({ "org.example.page": { "tag": 7 } });
        page["future"] = serde_json::json!("kept");
        page["guides"][0]["future"] = serde_json::json!(1);
        page["children"][0]["future"] = serde_json::json!([true]);
        page["children"][0]["locked"] = serde_json::json!(true);
    }
    load(&mut f.session, serde_json::to_vec(&value).unwrap());

    let outcome = one_step(
        &mut f.session,
        duplicate(Some(f.b)),
        "command.duplicate_page",
    );
    assert_eq!(page_names(&f.session), ["A", "B", "Copy", "C"]);
    let copy = f.session.active_page().unwrap();
    assert!(f.session.selection().is_empty());
    let doc = f.session.document().unwrap();
    assert_eq!(doc.pages()[2], copy);
    let (from, to) = (doc.page(f.b).unwrap(), doc.page(copy).unwrap());
    assert_eq!(outcome.created, to.children());
    assert!(!from.extensions().is_empty() && !from.unknown_members().is_empty());
    assert_eq!(from.extensions(), to.extensions());
    assert_eq!(from.unknown_members(), to.unknown_members());
    let guides = from.guides().iter().zip(to.guides());
    assert_eq!((from.guides().len(), to.guides().len()), (1, 1));
    for (old, new) in guides {
        assert_ne!(old.id(), new.id());
        assert_eq!(
            (old.axis(), old.position(), old.unknown_members()),
            (new.axis(), new.position(), new.unknown_members())
        );
        assert!(!new.unknown_members().is_empty());
    }
    let (old, new) = (tree(doc, f.b), tree(doc, copy));
    assert_eq!((old.len(), new.len()), (2, 2));
    for (old, new) in old.iter().zip(&new) {
        assert_ne!(old.id(), new.id());
        assert_eq!(old.name(), new.name());
        assert_eq!(old.transform(), new.transform());
        assert_eq!(old.locked(), new.locked());
        assert_eq!(old.unknown_members(), new.unknown_members());
    }
    assert!(!new[0].unknown_members().is_empty());
}

#[test]
fn t3_a_duplicated_page_starts_with_its_sources_viewport() {
    let mut f = fixture();
    f.session.set_viewport(chromavel_render::Viewport::new(
        Point::new(30.0, -20.0),
        2.5,
    ));
    let current = view(&f.session);
    // The active page: the viewport it is shown at.
    f.session.dispatch(duplicate(None)).unwrap();
    assert_view(&f.session, current);
    // Another page: the one remembered.
    activate(&mut f.session, f.b);
    f.session.dispatch(duplicate(Some(f.a))).unwrap();
    assert_view(&f.session, current);
    // A page never shown: fitted.
    f.session.dispatch(duplicate(Some(f.c))).unwrap();
    assert_view(&f.session, fitted([100.0, 50.0], [-450.0, -475.0]));
}

#[test]
fn t4_rename_page() {
    let mut f = fixture();
    one_step(
        &mut f.session,
        rename(None, " \t Cover\n"),
        "command.rename_page",
    );
    assert_eq!(page_names(&f.session), ["Cover", "B", "C"]);
    let history = f.session.history().state();
    let revision = f.session.document().unwrap().revision();
    f.session.dispatch(rename(None, "Cover ")).unwrap();
    for name in ["", " \u{a0}\t", &"é".repeat(256)] {
        assert_eq!(
            code(f.session.dispatch(rename(None, name))),
            codes::PAGE_INVALID_NAME
        );
    }
    assert_eq!(f.session.history().state(), history);
    assert_eq!(f.session.document().unwrap().revision(), revision);
    // The longest name, and one another page has.
    f.session.dispatch(rename(None, &"é".repeat(255))).unwrap();
    f.session.dispatch(rename(None, "B")).unwrap();
    assert_eq!(page_names(&f.session), ["B", "B", "C"]);
}

#[test]
fn t4_t5_delete_page() {
    for (index, next) in [(0, 1), (1, 2), (2, 1)] {
        let mut f = fixture();
        let pages = [f.a, f.b, f.c];
        activate(&mut f.session, pages[index]);
        f.session.dispatch(Command::SelectAll).unwrap();
        one_step(&mut f.session, delete(None), "command.delete_page");
        assert_eq!(f.session.active_page(), Some(pages[next]), "page {index}");
        assert!(f.session.selection().is_empty());
        f.session.dispatch(Command::Undo).unwrap();
        assert_eq!(f.session.active_page(), Some(pages[index]));
    }
    let mut f = fixture();
    f.session.dispatch(delete(None)).unwrap();
    f.session.dispatch(delete(None)).unwrap();
    assert_eq!(f.session.active_page(), Some(f.c));
    assert_eq!(code(f.session.dispatch(delete(None))), codes::PAGE_LAST);
    assert_eq!(page_names(&f.session), ["C"]);
}

#[test]
fn t5_undo_and_redo_of_add_page() {
    let mut f = fixture();
    f.session.dispatch(add_page()).unwrap();
    let added = f.session.active_page().unwrap();
    f.session.dispatch(Command::Undo).unwrap();
    assert_eq!(f.session.active_page(), Some(f.b), "now at its index");
    f.session.dispatch(Command::Redo).unwrap();
    assert_eq!(f.session.active_page(), Some(added));
}

#[test]
fn t4_reorder_page() {
    for (index, order) in [
        (0, ["B", "A", "C"]),
        (2, ["A", "C", "B"]),
        (u32::MAX, ["A", "C", "B"]),
    ] {
        let mut f = fixture();
        activate(&mut f.session, f.b);
        select(&mut f.session, &[f.rect_b]);
        one_step(&mut f.session, reorder(None, index), "command.move_page");
        assert_eq!(page_names(&f.session), order);
        assert_eq!(f.session.active_page(), Some(f.b));
        assert_eq!(f.session.selection(), [f.rect_b]);
    }
    let mut f = fixture();
    f.session.dispatch(reorder(Some(f.b), 1)).unwrap();
    f.session.dispatch(reorder(Some(f.c), 9)).unwrap();
    assert!(!f.session.history().state().can_undo);
}

#[test]
fn t4_commands_on_another_page_leave_the_view_alone() {
    let mut f = fixture();
    f.session
        .set_viewport(chromavel_render::Viewport::new(Point::new(3.0, 4.0), 1.5));
    select(&mut f.session, &[f.rect_a]);
    let expected = view(&f.session);
    for command in [
        rename(Some(f.b), "Other"),
        reorder(Some(f.c), 0),
        delete(Some(f.b)),
        delete(Some(f.c)),
    ] {
        f.session.dispatch(command).unwrap();
        assert_eq!(f.session.active_page(), Some(f.a));
        assert_eq!(f.session.selection(), [f.rect_a]);
        assert_view(&f.session, expected);
    }
}

#[test]
fn t4_an_unknown_page_read_only_and_no_document() {
    let unknown = Some(PageId::from_raw(0xdead));
    let commands = |page| {
        [
            duplicate(page),
            rename(page, "X"),
            delete(page),
            reorder(page, 0),
        ]
    };
    let mut f = fixture();
    let before = f.session.document().unwrap().clone();
    for command in commands(unknown) {
        assert_eq!(code(f.session.dispatch(command)), codes::PAGE_NOT_FOUND);
    }
    assert_eq!(f.session.document().unwrap(), &before);
    assert_eq!(f.session.active_page(), Some(f.a));

    let mut read_only = fixture_with(true).session;
    let mut empty = Session::new(SessionConfig::default(), Box::new(SequentialHost::new()));
    for command in commands(None).into_iter().chain([add_page()]) {
        assert_eq!(
            code(read_only.dispatch(command.clone())),
            "session.read_only"
        );
        assert_eq!(code(empty.dispatch(command)), "session.no_document");
    }
}

#[test]
fn t4_the_limits() {
    let mut f = fixture();
    let pages = super::pages::MAX_PAGES - 3;
    let ops = (0..pages)
        .map(|n| Op::InsertPage {
            page: Page::new(PageId::from_raw(0x10_0000 + n as u128), "Filler"),
            nodes: Vec::new(),
            index: 3,
        })
        .collect();
    step(&mut f.session, ops);
    for command in [add_page(), duplicate(None)] {
        assert_eq!(code(f.session.dispatch(command)), codes::PAGE_LIMIT);
    }
    assert_eq!(f.session.active_page(), Some(f.a));
    f.session.dispatch(delete(Some(f.c))).unwrap();
    f.session.dispatch(add_page()).unwrap();
}

#[test]
fn t4_a_copy_beyond_the_node_limit_changes_nothing() {
    let mut f = fixture();
    // More than half of the nodes a document may hold, on page C.
    let count = chromavel_core::Limits::default().max_nodes / 2 + 1;
    let group = NodeId::from_raw(0x100_0000);
    let ids: Vec<NodeId> = (1..count)
        .map(|n| NodeId::from_raw(0x100_0000 + n as u128))
        .collect();
    let mut nodes = vec![Node::new(
        group,
        ParentRef::Page(f.c),
        "Many",
        NodeKind::Group(chromavel_core::GroupData::new().with_children(ids.clone())),
    )];
    nodes.extend(
        ids.iter()
            .map(|&id| rectangle(id, ParentRef::Node(group), [1.0, 1.0], [0.0, 0.0])),
    );
    step(
        &mut f.session,
        vec![Op::InsertSubtree {
            nodes,
            root: group,
            parent: ParentRef::Page(f.c),
            index: 0,
        }],
    );
    let revision = f.session.document().unwrap().revision();
    let result = f.session.dispatch(duplicate(Some(f.c)));
    assert_eq!(code(result), "op.limit_exceeded");
    assert_eq!(f.session.document().unwrap().revision(), revision);
    assert_eq!(f.session.active_page(), Some(f.a));
    assert_eq!(page_names(&f.session), ["A", "B", "C"]);
}

#[test]
fn t4_an_active_interaction_is_committed_first() {
    let mut f = fixture();
    let press = on_canvas(&f.session, 120.0, 120.0);
    f.session.handle_input(down(press));
    f.session.handle_input(moved([press[0] + 50.0, press[1]]));
    assert!(f.session.tool_interaction_active());
    f.session.dispatch(add_page()).unwrap();
    assert!(f.session.interaction.is_none());
    f.session.dispatch(Command::Undo).unwrap();
    assert_eq!(
        f.session.history().state().undo_label.unwrap().code,
        "command.move"
    );
}

#[test]
fn t4_a_text_edit_ends_on_the_page_it_is_on() {
    let mut f = fixture();
    let text = run(
        &mut f.session,
        Command::Paste {
            content: PasteContent::Text {
                text: "Hello".to_owned(),
            },
            placement: PastePlacement::Auto,
        },
    );
    f.session
        .dispatch(Command::BeginTextEdit {
            id: text,
            range: None,
        })
        .unwrap();
    f.session.dispatch(duplicate(None)).unwrap();
    assert!(f.session.text_edit.is_none());
    assert!(f.session.selection().is_empty());
    assert!(f.session.document().unwrap().node(text).is_some());
}

#[test]
fn t6_the_pages_patches_of_the_page_commands() {
    let mut f = fixture();
    f.session.drain_events();
    let one = |session: &mut Session, command: Command| {
        session.dispatch(command).unwrap();
        let mut patches = pages_patches(session);
        assert_eq!(patches.len(), 1, "one patch");
        let state = patches.remove(0).unwrap();
        assert_eq!(state, pages_state(session));
        state
    };
    let added = one(&mut f.session, add_page());
    assert_eq!(added.pages.len(), 4);
    assert_eq!(
        (added.active, added.pages[1].artboards),
        (added.pages[1].id, 1)
    );
    assert_eq!(
        added.current_artboard,
        super::pages::first_artboard(f.session.document().unwrap(), added.active)
    );
    let copied = one(&mut f.session, duplicate(None));
    assert_eq!(copied.active, copied.pages[2].id);
    assert_eq!(one(&mut f.session, rename(None, "Z")).pages[2].name, "Z");
    assert_eq!(
        one(&mut f.session, reorder(None, 0)).pages[0].id,
        copied.active
    );
    assert_eq!(one(&mut f.session, delete(None)).pages.len(), 4);
    assert_eq!(one(&mut f.session, Command::Undo).pages.len(), 5);
}

#[test]
fn t13_pages_built_by_the_commands_round_trip() {
    let mut session = Session::new(SessionConfig::default(), Box::new(SequentialHost::new()));
    session
        .dispatch(Command::NewDocument {
            name: "Deck".to_owned(),
            page_name: "Page 1".to_owned(),
            artboard_name: "Artboard".to_owned(),
            artboard_size: [400.0, 300.0],
            background: None,
        })
        .unwrap();
    session.dispatch(add_page()).unwrap();
    session
        .dispatch(Command::AddGuide {
            axis: GuideAxis::Vertical,
            position: Some(12.5),
        })
        .unwrap();
    session.dispatch(duplicate(None)).unwrap();
    session.dispatch(rename(None, "Last")).unwrap();
    session.dispatch(reorder(None, 0)).unwrap();
    assert_eq!(page_names(&session), ["Last", "Page 1", "Page 2"]);
    let mut opened = Session::new(SessionConfig::default(), Box::new(SequentialHost::new()));
    load(&mut opened, bytes(&session));
    assert_eq!(opened.document().unwrap(), session.document().unwrap());
    assert_eq!(bytes(&opened), bytes(&session));
}
