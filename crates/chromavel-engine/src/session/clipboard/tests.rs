//! SPEC-EDT-008 T-2 – T-8 and T-12: copying, pasting and the context target.

use std::io::Cursor;

use chromavel_core::{
    Affine, BlendMode, CommonPatch, Document, ExtensionMap, GroupData, NodeId, NodeKind, ParentRef,
    Point, PropPatch, ShapeData, ShapeGeometry, Size, TextData, TextStyle,
};
use chromavel_io::fragment_from_json;
use image::{ImageFormat, Rgba, RgbaImage};
use proptest::prelude::*;

use super::*;
use crate::host::LocalHost;
use crate::protocol::{
    Command, CommandOutcome, NewNode, Query, QueryResult, SelectMode, SessionConfig,
};
use crate::session::{SequentialHost, Session};

struct Fixture {
    session: Session,
    artboard: NodeId,
}

fn session_with(read_only: bool, documents: usize) -> Fixture {
    let config = SessionConfig {
        read_only,
        ..SessionConfig::default()
    };
    let mut session = Session::new(config, Box::new(SequentialHost::new()));
    let mut artboard = NodeId::from_raw(0);
    // Each `NewDocument` draws new IDs: a later one is another document.
    for _ in 0..documents {
        artboard = session
            .dispatch(Command::NewDocument {
                name: "Clip".to_owned(),
                page_name: "Page 1".to_owned(),
                artboard_name: "Artboard".to_owned(),
                artboard_size: [1000.0, 800.0],
                background: None,
            })
            .unwrap()
            .created[0];
    }
    session.drain_events();
    Fixture { session, artboard }
}

fn fixture() -> Fixture {
    session_with(false, 1)
}

fn rectangle(w: f64, h: f64) -> NodeKind {
    NodeKind::Shape(ShapeData::new(
        ShapeGeometry::Rectangle {
            corner_radii: [0.0; 4],
        },
        Size::new(w, h),
    ))
}

fn text(content: &str) -> NodeKind {
    NodeKind::Text(TextData::new(content, TextStyle::new("Inter")))
}

fn translation(affine: Affine) -> [f64; 2] {
    let v = affine.translation();
    [v.x, v.y]
}

fn near(a: Affine, b: Affine) -> bool {
    a.as_coeffs()
        .iter()
        .zip(b.as_coeffs())
        .all(|(x, y)| (x - y).abs() < 1e-9)
}

impl Fixture {
    fn doc(&self) -> &Document {
        self.session.document().unwrap()
    }

    fn page(&self) -> chromavel_core::PageId {
        self.doc().pages()[0]
    }

    fn insert(&mut self, parent: ParentRef, name: &str, kind: NodeKind, at: Affine) -> NodeId {
        self.session
            .dispatch(Command::InsertNode {
                node: NewNode {
                    name: name.to_owned(),
                    transform: at.as_coeffs(),
                    opacity: 1.0,
                    blend_mode: BlendMode::Normal,
                    visible: true,
                    locked: false,
                    kind,
                    extensions: ExtensionMap::new(),
                },
                parent,
                index: None,
            })
            .unwrap()
            .created[0]
    }

    fn rect(&mut self, x: f64, y: f64) -> NodeId {
        self.insert(
            ParentRef::Node(self.artboard),
            "Rect",
            rectangle(40.0, 20.0),
            Affine::translate((x, y)),
        )
    }

    fn select(&mut self, ids: &[NodeId]) {
        self.session
            .dispatch(Command::Select {
                ids: ids.to_vec(),
                mode: SelectMode::Replace,
            })
            .unwrap();
    }

    fn set(&mut self, id: NodeId, common: CommonPatch) {
        self.session
            .dispatch(Command::SetProps {
                ids: Some(vec![id]),
                patch: PropPatch {
                    common,
                    ..PropPatch::default()
                },
            })
            .unwrap();
    }

    fn group(&mut self, ids: Vec<NodeId>) -> NodeId {
        self.session
            .dispatch(Command::Group {
                ids: Some(ids),
                name: "Group".to_owned(),
            })
            .unwrap()
            .created[0]
    }

    /// A canvas of 1000 × 800 CSS px at zoom 1 with the page origin at its
    /// top left corner.
    fn canvas(&mut self) {
        self.session
            .dispatch(Command::SetCanvasSize {
                size: [1000.0, 800.0],
                device_pixel_ratio: 1.0,
                pixel_size: [1000, 800],
            })
            .unwrap();
        self.view(Point::ORIGIN, 1.0);
    }

    fn view(&mut self, origin: Point, zoom: f64) {
        self.session
            .set_viewport(chromavel_render::Viewport::new(origin, zoom));
    }

    fn copy(&self) -> (Vec<u8>, Vec<NodeId>, String) {
        match self.session.query(&Query::SerializeSelection).unwrap() {
            QueryResult::Fragment { bytes, ids, text } => (bytes, ids, text),
            other => panic!("not a fragment: {other:?}"),
        }
    }

    fn paste(
        &mut self,
        bytes: &[u8],
        placement: PastePlacement,
    ) -> Result<CommandOutcome, EngineError> {
        self.session
            .submit(
                3,
                Command::Paste {
                    content: PasteContent::Fragment {
                        bytes: bytes.to_vec(),
                    },
                    placement,
                },
            )
            .expect("answered at once")
    }

    fn page_transform(&self, id: NodeId) -> Affine {
        self.doc().local_to_page(id).unwrap()
    }
}

fn moved(transform: Affine) -> PropPatch {
    let mut patch = PropPatch::default();
    patch.common.transform = Some(transform);
    patch
}

// T-2: the fragment of the selection.
#[test]
fn t2_serialize_selection_writes_roots_with_page_transforms() {
    let mut f = fixture();
    let page = f.page();
    let on_board = f.rect(10.0, 20.0);
    let inner = f.rect(100.0, 50.0);
    let group = f.group(vec![inner]);
    f.set(
        group,
        CommonPatch {
            transform: Some(
                Affine::translate((5.0, 5.0)) * Affine::rotate(0.5) * Affine::scale(2.0),
            ),
            locked: Some(true),
            ..CommonPatch::default()
        },
    );
    let loose = f.insert(
        ParentRef::Page(page),
        "Loose",
        text("Hello\nworld"),
        Affine::translate((-300.0, 40.0)),
    );
    f.select(&[loose, group, on_board]);
    let history = f.session.history().state();
    f.session.drain_events();
    let (bytes, ids, plain) = f.copy();
    assert!(f.session.drain_events().is_empty(), "a query sends nothing");
    assert_eq!(f.session.history().state(), history);
    assert_eq!(ids, [on_board, group, loose], "document order");
    assert_eq!(plain, "Hello\nworld");
    let fragment = fragment_from_json(&bytes, &Limits::default()).unwrap();
    assert_eq!(fragment.roots(), [on_board, group, loose]);
    assert_eq!(fragment.source.document, f.doc().id());
    assert_eq!(fragment.source.page, page);
    assert_eq!(
        fragment.source.parents,
        [Some(f.artboard), Some(f.artboard), None]
    );
    for &id in &ids {
        let node = fragment.document.node(id).unwrap();
        assert!(
            near(node.transform(), f.page_transform(id)),
            "page transform"
        );
        assert_eq!(node.name(), f.doc().node(id).unwrap().name());
        assert_eq!(node.locked(), f.doc().node(id).unwrap().locked());
    }
    // Descendants keep their local transforms.
    assert_eq!(
        fragment.document.node(inner).unwrap().transform(),
        f.doc().node(inner).unwrap().transform()
    );
    assert_eq!(fragment.document.assets().len(), 0);
    // Without text nodes, the names of the roots.
    f.select(&[on_board, group]);
    let names = format!(
        "{}\n{}",
        f.doc().node(on_board).unwrap().name(),
        f.doc().node(group).unwrap().name()
    );
    assert_eq!(f.copy().2, names);
    // Every copy has a new fragment ID.
    let a = fragment_from_json(&f.copy().0, &Limits::default())
        .unwrap()
        .id;
    let b = fragment_from_json(&f.copy().0, &Limits::default())
        .unwrap()
        .id;
    assert_ne!(a, b);
}

#[test]
fn t2_errors_read_only_and_limits() {
    let mut f = fixture();
    let rect = f.rect(0.0, 0.0);
    f.select(&[]);
    let error = f.session.query(&Query::SerializeSelection).unwrap_err();
    assert_eq!(error.code, codes::SELECTION_EMPTY);
    let empty = Session::new(SessionConfig::default(), Box::new(SequentialHost::new()));
    assert_eq!(
        empty.query(&Query::SerializeSelection).unwrap_err().code,
        codes::NO_DOCUMENT
    );
    // `clipboard.too_large` with a lowered limit.
    let error = copy(f.doc(), &[rect], 1, 10).unwrap_err();
    assert_eq!(error.code, codes::CLIPBOARD_TOO_LARGE);
    // Allowed in a read-only session.
    let mut read_only = session_with(true, 1);
    let artboard = read_only.artboard;
    read_only.select(&[artboard]);
    assert_eq!(read_only.copy().1, [artboard]);
}

#[test]
fn t2_an_active_interaction_is_serialized_as_previewed_and_goes_on() {
    let mut f = fixture();
    let rect = f.rect(10.0, 10.0);
    f.session
        .dispatch(Command::BeginInteraction { interaction: 1 })
        .unwrap();
    f.session
        .dispatch(Command::UpdateInteraction {
            interaction: 1,
            ids: Some(vec![rect]),
            patch: moved(Affine::translate((70.0, 90.0))),
        })
        .unwrap();
    let (bytes, _, _) = f.copy();
    let fragment = fragment_from_json(&bytes, &Limits::default()).unwrap();
    assert_eq!(
        translation(fragment.document.node(rect).unwrap().transform()),
        [70.0, 90.0]
    );
    f.session
        .dispatch(Command::CommitInteraction { interaction: 1 })
        .expect("still active");
}

// T-3: `Auto` in the same document.
#[test]
fn t3_auto_paste_offsets_each_repeat_with_new_ids() {
    let mut f = fixture();
    let rect = f.rect(100.0, 100.0);
    let before = f.page_transform(rect);
    let (bytes, _, _) = f.copy();
    let first = f.paste(&bytes, PastePlacement::Auto).unwrap().created;
    assert_eq!(first.len(), 1);
    assert_ne!(first[0], rect);
    assert_eq!(f.doc().parent(first[0]), Some(ParentRef::Node(f.artboard)));
    assert_eq!(translation(f.page_transform(first[0])), [116.0, 116.0]);
    assert_eq!(f.session.selection(), first.as_slice());
    // Directly above the selected original (SPEC-EDT-004 FR-3).
    let children = f.doc().children(ParentRef::Node(f.artboard)).to_vec();
    assert_eq!(children, [rect, first[0]]);
    let label = f.session.history().state().undo_label.clone().unwrap();
    assert_eq!(label.code, "command.paste");
    assert_eq!(label.params["count"], 1);
    let second = f.paste(&bytes, PastePlacement::Auto).unwrap().created;
    assert_eq!(translation(f.page_transform(second[0])), [132.0, 132.0]);
    // Undo removes the paste; redo inserts the same nodes again.
    f.session.dispatch(Command::Undo).unwrap();
    assert!(f.doc().node(second[0]).is_none());
    f.session.dispatch(Command::Redo).unwrap();
    assert!(f.doc().node(second[0]).is_some());
    // Undo does not reduce the count.
    f.session.dispatch(Command::Undo).unwrap();
    let third = f.paste(&bytes, PastePlacement::Auto).unwrap().created;
    assert_eq!(translation(f.page_transform(third[0])), [148.0, 148.0]);
    assert_eq!(before, f.page_transform(rect), "the original stays");
}

#[test]
fn t3_a_cut_pastes_back_in_place_then_offsets() {
    let mut f = fixture();
    let rect = f.rect(100.0, 100.0);
    let (bytes, ids, _) = f.copy();
    f.session
        .dispatch(Command::DeleteNodes { ids: Some(ids) })
        .unwrap();
    let first = f.paste(&bytes, PastePlacement::Auto).unwrap().created;
    assert_eq!(translation(f.page_transform(first[0])), [100.0, 100.0]);
    assert_ne!(first[0], rect, "no pasted node keeps a fragment ID");
    let second = f.paste(&bytes, PastePlacement::Auto).unwrap().created;
    assert_eq!(translation(f.page_transform(second[0])), [116.0, 116.0]);
    // Another fragment starts its own count.
    let other = f.rect(300.0, 300.0);
    f.select(&[other]);
    let (other_bytes, _, _) = f.copy();
    let pasted = f.paste(&other_bytes, PastePlacement::Auto).unwrap().created;
    assert_eq!(translation(f.page_transform(pasted[0])), [316.0, 316.0]);
    // Back to the first fragment: its count started again, and its
    // originals are still deleted.
    let again = f.paste(&bytes, PastePlacement::Auto).unwrap().created;
    assert_eq!(translation(f.page_transform(again[0])), [100.0, 100.0]);
}

#[test]
fn t3_several_roots_keep_their_parents_and_order() {
    let mut f = fixture();
    let page = f.page();
    let a = f.rect(10.0, 10.0);
    let b = f.rect(60.0, 10.0);
    let loose = f.insert(
        ParentRef::Page(page),
        "Loose",
        rectangle(10.0, 10.0),
        Affine::translate((-50.0, 0.0)),
    );
    f.select(&[a, b, loose]);
    let (bytes, _, _) = f.copy();
    let pasted = f.paste(&bytes, PastePlacement::Auto).unwrap().created;
    assert_eq!(pasted.len(), 3);
    let doc = f.doc();
    let board = doc.children(ParentRef::Node(f.artboard)).to_vec();
    // Above the frontmost selected child, in the fragment's order.
    assert_eq!(board, [a, b, pasted[0], pasted[1]]);
    assert_eq!(doc.parent(pasted[2]), Some(ParentRef::Page(page)));
    assert_eq!(translation(f.page_transform(pasted[2])), [-34.0, 16.0]);
    let label = f.session.history().state().undo_label.clone().unwrap();
    assert_eq!(label.params["count"], 3);
}

// T-4: `Auto` without a home.
#[test]
fn t4_into_another_document_at_the_canvas_center() {
    let mut a = fixture();
    let rect = a.rect(100.0, 100.0);
    let other = a.rect(300.0, 100.0);
    a.select(&[rect, other]);
    let (bytes, _, _) = a.copy();
    let mut b = session_with(false, 2);
    b.canvas();
    assert_ne!(a.doc().id(), b.doc().id());
    let pasted = b.paste(&bytes, PastePlacement::Auto).unwrap().created;
    // Bounds (100, 100) – (340, 120), centered at (500, 400).
    assert_eq!(translation(b.page_transform(pasted[0])), [380.0, 390.0]);
    assert_eq!(translation(b.page_transform(pasted[1])), [580.0, 390.0]);
    assert_eq!(b.doc().parent(pasted[0]), Some(ParentRef::Node(b.artboard)));
    // The next paste is offset by the count.
    let next = b.paste(&bytes, PastePlacement::Auto).unwrap().created;
    assert_eq!(translation(b.page_transform(next[0])), [396.0, 406.0]);
    // Without a canvas size: the first artboard's center.
    let mut c = session_with(false, 3);
    let pasted = c.paste(&bytes, PastePlacement::Auto).unwrap().created;
    assert_eq!(translation(c.page_transform(pasted[0])), [380.0, 390.0]);
}

#[test]
fn t4_a_locked_hidden_or_deleted_parent_is_no_home() {
    for case in 0..3 {
        let mut f = fixture();
        f.canvas();
        let inner = f.rect(100.0, 100.0);
        let group = f.group(vec![inner]);
        f.select(&[inner]);
        let (bytes, _, _) = f.copy();
        match case {
            0 => f.set(
                group,
                CommonPatch {
                    locked: Some(true),
                    ..CommonPatch::default()
                },
            ),
            1 => f.set(
                group,
                CommonPatch {
                    visible: Some(false),
                    ..CommonPatch::default()
                },
            ),
            _ => {
                f.session
                    .dispatch(Command::DeleteNodes {
                        ids: Some(vec![group]),
                    })
                    .unwrap();
            }
        }
        let pasted = f.paste(&bytes, PastePlacement::Auto).unwrap().created;
        assert_eq!(
            f.doc().parent(pasted[0]),
            Some(ParentRef::Node(f.artboard)),
            "case {case}"
        );
        // Centered at the canvas's center (500, 400).
        assert_eq!(translation(f.page_transform(pasted[0])), [480.0, 390.0]);
    }
}

#[test]
fn t4_out_of_view_and_artboards() {
    let mut f = fixture();
    f.canvas();
    let rect = f.rect(100.0, 100.0);
    f.select(&[rect]);
    let (bytes, _, _) = f.copy();
    // The home position is entirely outside the visible canvas.
    f.view(Point::new(5000.0, 5000.0), 1.0);
    let pasted = f.paste(&bytes, PastePlacement::Auto).unwrap().created;
    assert_eq!(translation(f.page_transform(pasted[0])), [5480.0, 5390.0]);
    // An artboard root goes to the page, beside the original.
    let page = f.page();
    let artboard = f.artboard;
    f.view(Point::ORIGIN, 1.0);
    f.select(&[artboard]);
    let children = f.doc().descendants(artboard).count();
    let (bytes, _, _) = f.copy();
    let copy = f.paste(&bytes, PastePlacement::Auto).unwrap().created;
    assert_eq!(f.doc().parent(copy[0]), Some(ParentRef::Page(page)));
    assert_eq!(translation(f.page_transform(copy[0])), [16.0, 16.0]);
    assert_eq!(f.doc().descendants(copy[0]).count(), children);
}

// T-5: `InPlace` and `At`.
#[test]
fn t5_in_place_and_at_a_point() {
    let mut f = fixture();
    f.canvas();
    let rect = f.rect(100.0, 100.0);
    f.select(&[rect]);
    let (bytes, _, _) = f.copy();
    for _ in 0..2 {
        let pasted = f.paste(&bytes, PastePlacement::InPlace).unwrap().created;
        assert_eq!(translation(f.page_transform(pasted[0])), [100.0, 100.0]);
        assert_eq!(f.doc().parent(pasted[0]), Some(ParentRef::Node(f.artboard)));
    }
    // Into another document: the artboard under the root's center.
    let mut b = session_with(false, 2);
    b.canvas();
    let pasted = b.paste(&bytes, PastePlacement::InPlace).unwrap().created;
    assert_eq!(translation(b.page_transform(pasted[0])), [100.0, 100.0]);
    assert_eq!(b.doc().parent(pasted[0]), Some(ParentRef::Node(b.artboard)));
    // Outside every artboard: onto the page.
    f.session
        .dispatch(Command::SetProps {
            ids: Some(vec![rect]),
            patch: moved(Affine::translate((2000.0, 0.0))),
        })
        .unwrap();
    f.select(&[rect]);
    let (far, _, _) = f.copy();
    let mut c = session_with(false, 2);
    let pasted = c.paste(&far, PastePlacement::InPlace).unwrap().created;
    assert_eq!(c.doc().parent(pasted[0]), Some(ParentRef::Page(c.page())));
    // `At`: the bounds centered at the page point of the canvas point, taken
    // when the command is submitted.
    f.view(Point::new(-100.0, 0.0), 2.0);
    let pasted = f
        .paste(
            &bytes,
            PastePlacement::At {
                canvas: [400.0, 300.0],
            },
        )
        .unwrap()
        .created;
    // Page point (100, 150); a 40 × 20 box centered there.
    assert_eq!(translation(f.page_transform(pasted[0])), [80.0, 140.0]);
    let error = f
        .paste(
            &bytes,
            PastePlacement::At {
                canvas: [f64::NAN, 0.0],
            },
        )
        .unwrap_err();
    assert_eq!(error.code, codes::MALFORMED_MESSAGE);
}

fn png(width: u32, height: u32) -> Vec<u8> {
    let image = RgbaImage::from_pixel(width, height, Rgba([20, 120, 200, 255]));
    let mut out = Cursor::new(Vec::new());
    image.write_to(&mut out, ImageFormat::Png).unwrap();
    out.into_inner()
}

fn import(f: &mut Fixture, host: &mut LocalHost, bytes: Vec<u8>) -> NodeId {
    let answer = f.session.submit(
        9,
        Command::ImportImage {
            bytes,
            name: "photo.png".to_owned(),
            target: None,
            at: None,
            canvas: None,
        },
    );
    assert!(answer.is_none());
    host.run(&mut f.session);
    f.session.take_completed().remove(0).1.unwrap().created[0]
}

/// Submits a paste that waits for its asset check, runs `host`, and answers.
fn paste_checked(
    f: &mut Fixture,
    host: &mut LocalHost,
    bytes: &[u8],
) -> Result<CommandOutcome, EngineError> {
    let answer = f.session.submit(
        5,
        Command::Paste {
            content: PasteContent::Fragment {
                bytes: bytes.to_vec(),
            },
            placement: PastePlacement::Auto,
        },
    );
    assert!(answer.is_none(), "answered after the check");
    host.run(&mut f.session);
    let mut done = f.session.take_completed();
    assert_eq!(done.len(), 1);
    let (ticket, result) = done.remove(0);
    assert_eq!(ticket, 5);
    result
}

fn notices(f: &mut Fixture) -> Vec<EngineError> {
    f.session
        .drain_events()
        .into_iter()
        .filter_map(|event| match event {
            EngineEvent::Notice { notice } => Some(notice),
            _ => None,
        })
        .collect()
}

// T-6: assets and two documents.
#[test]
fn t6_images_travel_between_documents_on_one_store() {
    let mut host = LocalHost::default();
    let mut a = fixture();
    let image = import(&mut a, &mut host, png(8, 8));
    let shape = a.rect(0.0, 0.0);
    a.select(&[image, shape]);
    let (bytes, _, _) = a.copy();
    let hash = a.doc().assets().next().unwrap().hash();
    let fragment = fragment_from_json(&bytes, &Limits::default()).unwrap();
    assert_eq!(
        fragment.document.assets().count(),
        1,
        "the referenced entry"
    );
    let mut b = session_with(false, 2);
    let pasted = paste_checked(&mut b, &mut host, &bytes).unwrap().created;
    assert_eq!(pasted.len(), 2);
    assert!(b.doc().asset(hash).is_some(), "the entry is added");
    assert!(matches!(
        b.doc().node(pasted[0]).unwrap().kind(),
        NodeKind::Image(_)
    ));
    assert!(notices(&mut b).is_empty());
    b.session.dispatch(Command::Undo).unwrap();
    assert!(b.doc().asset(hash).is_none(), "undo removes the entry");
    // An asset already in the table asks the host nothing.
    b.session.dispatch(Command::Redo).unwrap();
    assert!(b.paste(&bytes, PastePlacement::Auto).is_ok());
    assert!(
        b.session
            .take_host_requests()
            .iter()
            .all(|(_, request)| !matches!(
                request,
                HostRequest::Job {
                    job: Job::CheckAssets { .. }
                }
            ))
    );
}

#[test]
fn t6_images_whose_files_are_missing_are_left_out() {
    let mut host = LocalHost::default();
    let mut a = fixture();
    let image = import(&mut a, &mut host, png(8, 8));
    let other = import(&mut a, &mut host, png(9, 9));
    let shape = a.rect(0.0, 0.0);
    // A group holding only an image is left out with it.
    let group = a.group(vec![other]);
    a.select(&[image, shape, group]);
    let (bytes, _, _) = a.copy();
    let mut elsewhere = LocalHost::default();
    let mut b = session_with(false, 2);
    b.session.drain_events();
    let pasted = paste_checked(&mut b, &mut elsewhere, &bytes)
        .unwrap()
        .created;
    assert_eq!(pasted.len(), 1);
    assert!(matches!(
        b.doc().node(pasted[0]).unwrap().kind(),
        NodeKind::Shape(_)
    ));
    assert_eq!(b.doc().assets().count(), 0);
    let notices = notices(&mut b);
    assert_eq!(notices.len(), 1);
    assert_eq!(notices[0].code, codes::CLIPBOARD_ASSETS_MISSING);
    assert_eq!(
        notices[0].params.as_ref().unwrap()["count"],
        ErrorParam::Number(2.0)
    );
    // Only images: nothing remains, nothing changes.
    a.select(&[image]);
    let (only, _, _) = a.copy();
    let revision = b.doc().revision();
    let error = paste_checked(&mut b, &mut elsewhere, &only).unwrap_err();
    assert_eq!(error.code, codes::CLIPBOARD_ASSETS_MISSING);
    assert_eq!(b.doc().revision(), revision);
    // A failed check counts every asked asset as missing.
    let answer = b.session.submit(
        6,
        Command::Paste {
            content: PasteContent::Fragment { bytes: only },
            placement: PastePlacement::Auto,
        },
    );
    assert!(answer.is_none());
    let requests = b.session.take_host_requests();
    assert_eq!(requests.len(), 1);
    b.session.host_reply(
        requests[0].0,
        HostReply::Failed {
            error: EngineError::new(codes::ASSET_STORAGE_FAILED, Severity::Error),
        },
    );
    let done = b.session.take_completed();
    assert_eq!(
        done[0].1.as_ref().unwrap_err().code,
        codes::CLIPBOARD_ASSETS_MISSING
    );
    // `dispatch` refuses a paste.
    let error = b
        .session
        .dispatch(Command::Paste {
            content: PasteContent::Text {
                text: "x".to_owned(),
            },
            placement: PastePlacement::Auto,
        })
        .unwrap_err();
    assert_eq!(error.code, codes::DEFERRED_COMMAND);
}

#[test]
fn t6_unreadable_and_empty_fragments_change_nothing() {
    let mut f = fixture();
    let revision = f.doc().revision();
    for (bytes, code) in [
        (b"not json".to_vec(), codes::CLIPBOARD_UNREADABLE),
        (
            vec![b' '; CLIPBOARD_MAX_BYTES + 1],
            codes::CLIPBOARD_TOO_LARGE,
        ),
    ] {
        assert_eq!(
            f.paste(&bytes, PastePlacement::Auto).unwrap_err().code,
            code
        );
    }
    let id = |raw: u128| format!("{raw:032x}");
    let empty = serde_json::json!({
        "chromavel_clipboard": 1, "id": id(1), "format_version": 1,
        "source": { "document": id(2), "page": id(3), "parents": [] },
        "document": { "id": id(2), "name": "D", "color_space": "srgb",
                      "pages": [{ "id": id(3), "name": "P" }] }
    });
    let error = f
        .paste(&serde_json::to_vec(&empty).unwrap(), PastePlacement::Auto)
        .unwrap_err();
    assert_eq!(error.code, codes::CLIPBOARD_EMPTY);
    let mut newer = empty.clone();
    newer["chromavel_clipboard"] = serde_json::json!(9);
    let error = f
        .paste(&serde_json::to_vec(&newer).unwrap(), PastePlacement::Auto)
        .unwrap_err();
    assert_eq!(error.code, codes::CLIPBOARD_TOO_NEW);
    assert_eq!(
        error.params.unwrap()["envelopeVersion"],
        ErrorParam::Number(9.0)
    );
    assert_eq!(f.doc().revision(), revision);
}

fn paste_text(f: &mut Fixture, text: &str) -> Result<CommandOutcome, EngineError> {
    f.session
        .submit(
            4,
            Command::Paste {
                content: PasteContent::Text {
                    text: text.to_owned(),
                },
                placement: PastePlacement::Auto,
            },
        )
        .expect("answered at once")
}

// T-7: plain text.
#[test]
fn t7_text_becomes_one_text_node() {
    let mut f = fixture();
    f.canvas();
    let id = paste_text(&mut f, "One\r\nTwo\n").unwrap().created[0];
    let node = f.doc().node(id).unwrap();
    let NodeKind::Text(data) = node.kind() else {
        panic!("not text");
    };
    assert_eq!(data.content(), "One\nTwo");
    assert_eq!(data.box_mode(), TextBoxMode::AutoWidth);
    assert_eq!(node.name(), "Text 1");
    assert_eq!(f.doc().parent(id), Some(ParentRef::Node(f.artboard)));
    assert_eq!(f.session.selection(), [id]);
    assert!(f.session.text_edit.is_none(), "not edited");
    // Centered at the canvas's center.
    let extents = f.session.typesetter().extents(f.doc());
    let bounds = arrange::bounds(f.doc(), id, &extents).unwrap();
    assert!((bounds.center().x - 500.0).abs() < 1e-6, "{bounds:?}");
    assert!((bounds.center().y - 400.0).abs() < 1e-6, "{bounds:?}");
    // Numbered as `InsertNode` numbers it.
    let second = paste_text(&mut f, "Three").unwrap().created[0];
    assert_eq!(f.doc().node(second).unwrap().name(), "Text 2");
    for empty in ["", "  \n\t "] {
        assert_eq!(
            paste_text(&mut f, empty).unwrap_err().code,
            codes::CLIPBOARD_EMPTY
        );
    }
    let long = "x".repeat(super::super::text_edit::MAX_TEXT_INPUT + 1);
    assert_eq!(
        paste_text(&mut f, &long).unwrap_err().code,
        codes::TEXT_TOO_LONG
    );
}

#[test]
fn t7_read_only_no_document_and_an_active_interaction() {
    let mut f = session_with(true, 1);
    assert_eq!(paste_text(&mut f, "x").unwrap_err().code, codes::READ_ONLY);
    let mut none = Fixture {
        session: Session::new(SessionConfig::default(), Box::new(SequentialHost::new())),
        artboard: NodeId::from_raw(0),
    };
    assert_eq!(
        paste_text(&mut none, "x").unwrap_err().code,
        codes::NO_DOCUMENT
    );
    // An active interaction is committed first, as its own step.
    let mut f = fixture();
    let rect = f.rect(0.0, 0.0);
    f.session
        .dispatch(Command::BeginInteraction { interaction: 2 })
        .unwrap();
    f.session
        .dispatch(Command::UpdateInteraction {
            interaction: 2,
            ids: Some(vec![rect]),
            patch: moved(Affine::translate((50.0, 0.0))),
        })
        .unwrap();
    paste_text(&mut f, "after").unwrap();
    f.session.dispatch(Command::Undo).unwrap();
    assert_eq!(translation(f.page_transform(rect)), [50.0, 0.0]);
}

fn target(f: &Fixture, canvas: Option<[f64; 2]>) -> (Option<Vec<NodeId>>, [f64; 2]) {
    match f
        .session
        .query(&Query::GetContextTarget { canvas })
        .unwrap()
    {
        QueryResult::ContextTarget { select, anchor } => (select, anchor),
        other => panic!("{other:?}"),
    }
}

// T-12: the context target.
#[test]
fn t12_context_target_follows_the_select_tools_click() {
    let mut f = fixture();
    f.canvas();
    let a = f.rect(100.0, 100.0);
    let b = f.rect(300.0, 100.0);
    f.select(&[a]);
    // On an unselected node: it alone.
    assert_eq!(
        target(&f, Some([310.0, 110.0])),
        (Some(vec![b]), [310.0, 110.0])
    );
    // On a selected node: no change.
    assert_eq!(target(&f, Some([110.0, 110.0])).0, None);
    // On the artboard's background and on empty canvas: cleared.
    assert_eq!(target(&f, Some([600.0, 600.0])).0, Some(vec![]));
    assert_eq!(target(&f, Some([1500.0, 900.0])).0, Some(vec![]));
    // A locked node is not hit.
    f.set(
        b,
        CommonPatch {
            locked: Some(true),
            ..CommonPatch::default()
        },
    );
    assert_eq!(target(&f, Some([310.0, 110.0])).0, Some(vec![]));
    // Inside a group: the group; inside a selected group, no change.
    let group = f.group(vec![a]);
    f.select(&[]);
    assert_eq!(target(&f, Some([110.0, 110.0])).0, Some(vec![group]));
    f.select(&[group]);
    assert_eq!(target(&f, Some([110.0, 110.0])).0, None);
    // Inside an entered group, the node itself.
    f.select(&[a]);
    assert_eq!(target(&f, Some([110.0, 110.0])).0, None);
    // From the keyboard: no change, the anchor at the selection's center.
    assert_eq!(target(&f, None), (None, [120.0, 110.0]));
    f.select(&[]);
    assert_eq!(target(&f, None), (None, [500.0, 400.0]));
    // Kept inside the canvas.
    f.select(&[group]);
    f.view(Point::new(2000.0, 0.0), 1.0);
    assert_eq!(target(&f, None).1, [0.0, 110.0]);
    // Nothing changed, and no document is an error.
    assert_eq!(f.session.selection(), [group]);
    let empty = Session::new(SessionConfig::default(), Box::new(SequentialHost::new()));
    assert_eq!(
        empty
            .query(&Query::GetContextTarget { canvas: None })
            .unwrap_err()
            .code,
        codes::NO_DOCUMENT
    );
    assert!(
        f.session
            .query(&Query::GetContextTarget {
                canvas: Some([f64::INFINITY, 0.0])
            })
            .is_err()
    );
}

#[test]
fn groups_are_pasted_with_their_children() {
    let mut f = fixture();
    let a = f.rect(0.0, 0.0);
    let b = f.rect(50.0, 0.0);
    let group = f.group(vec![a, b]);
    f.select(&[group]);
    let (bytes, _, _) = f.copy();
    let pasted = f.paste(&bytes, PastePlacement::Auto).unwrap().created;
    let node = f.doc().node(pasted[0]).unwrap();
    let NodeKind::Group(data) = node.kind() else {
        panic!("not a group");
    };
    assert_eq!(
        *data,
        GroupData::new().with_children(node.children().to_vec())
    );
    assert_eq!(node.children().len(), 2);
    assert!(node.children().iter().all(|id| ![a, b].contains(id)));
}

/// A node's properties without its ID, parent and children (and for a root
/// its transform), with its subtree in order.
fn shape_of(doc: &Document, id: NodeId, root: bool) -> serde_json::Value {
    let node = doc.node(id).unwrap();
    let mut value = serde_json::to_value(node).unwrap();
    let map = value.as_object_mut().unwrap();
    for key in ["id", "parent", "children"] {
        map.remove(key);
    }
    if root {
        map.remove("transform");
    }
    let children: Vec<serde_json::Value> = node
        .children()
        .iter()
        .map(|&child| shape_of(doc, child, false))
        .collect();
    map.insert("subtree".to_owned(), serde_json::Value::Array(children));
    value
}

type Spec = (f64, f64, f64, f64, u8, bool);

fn arbitrary_nodes() -> impl Strategy<Value = Vec<Spec>> {
    proptest::collection::vec(
        (
            -400.0..1200.0_f64,
            -300.0..900.0_f64,
            -3.2..3.2_f64,
            0.3..3.0_f64,
            0..6_u8,
            any::<bool>(),
        ),
        1..7,
    )
}

fn build(nodes: &[Spec], mask: u32) -> (Fixture, Vec<NodeId>) {
    let mut f = fixture();
    let page = f.page();
    let mut roots = Vec::new();
    for (index, &(x, y, angle, scale, flags, on_board)) in nodes.iter().enumerate() {
        let parent = if on_board {
            ParentRef::Node(f.artboard)
        } else {
            ParentRef::Page(page)
        };
        let kind = if flags == 5 {
            text("Words")
        } else {
            rectangle(30.0, 20.0)
        };
        let id = f.insert(
            parent,
            "Node",
            kind,
            Affine::translate((x, y)) * Affine::rotate(angle),
        );
        let id = if flags % 2 == 0 {
            let group = f.group(vec![id]);
            f.set(
                group,
                CommonPatch {
                    transform: Some(Affine::translate((x / 3.0, 7.0)) * Affine::scale(scale)),
                    ..CommonPatch::default()
                },
            );
            group
        } else {
            id
        };
        if flags == 1 {
            f.set(
                id,
                CommonPatch {
                    locked: Some(true),
                    ..CommonPatch::default()
                },
            );
        }
        if flags == 3 {
            f.set(
                id,
                CommonPatch {
                    visible: Some(false),
                    ..CommonPatch::default()
                },
            );
        }
        if mask & (1 << index) != 0 {
            roots.push(id);
        }
    }
    (f, roots)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    // T-8: copy and paste round trips, in place and into another document.
    #[test]
    fn t8_round_trips_keep_every_property(nodes in arbitrary_nodes(), mask in 1..128_u32) {
        let (mut f, roots) = build(&nodes, mask);
        prop_assume!(!roots.is_empty());
        f.select(&roots);
        let selected = f.session.selection().to_vec();
        let (bytes, ids, _) = f.copy();
        prop_assert_eq!(&ids, &selected);
        let before = f.doc().clone();
        let pasted = f.paste(&bytes, PastePlacement::InPlace).unwrap().created;
        prop_assert_eq!(pasted.len(), ids.len());
        let doc = f.doc();
        prop_assert!(doc.validate().is_ok());
        for (&original, &copy) in ids.iter().zip(&pasted) {
            for id in std::iter::once(copy).chain(doc.descendants(copy)) {
                prop_assert!(before.node(id).is_none(), "a new ID");
            }
            prop_assert_eq!(shape_of(&before, original, true), shape_of(doc, copy, true));
            prop_assert!(near(
                doc.local_to_page(copy).unwrap(),
                before.local_to_page(original).unwrap()
            ));
        }
        f.session.dispatch(Command::Undo).unwrap();
        prop_assert!(f.doc() == &before, "undo restores the document");
        // Into an empty second document: positions relative to each other kept.
        let mut b = session_with(false, 2);
        b.canvas();
        let pasted = b.paste(&bytes, PastePlacement::Auto).unwrap().created;
        prop_assert!(b.doc().validate().is_ok());
        let first = before.local_to_page(ids[0]).unwrap().translation();
        let offset = b.page_transform(pasted[0]).translation() - first;
        for (&original, &copy) in ids.iter().zip(&pasted) {
            prop_assert_eq!(shape_of(&before, original, true), shape_of(b.doc(), copy, true));
            let expected = Affine::translate(offset) * before.local_to_page(original).unwrap();
            prop_assert!(near(b.page_transform(copy), expected));
        }
    }
}
