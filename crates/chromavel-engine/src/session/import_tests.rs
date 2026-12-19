//! `ImportImage`, host requests and live assets (SPEC-AST-001 steps 5, 9, 10;
//! T-1, T-6, T-7 and FR-9, FR-13).

use std::io::Cursor;

use chromavel_core::{Affine, AssetHash, GroupData, NodeKind};
use image::{ImageFormat, Rgba, RgbaImage};

use super::*;
use crate::assets::MemoryStore;
use crate::host::LocalHost;
use crate::protocol::{HostReply, HostRequest, Job, codes};

fn png(width: u32, height: u32) -> Vec<u8> {
    let image = RgbaImage::from_pixel(width, height, Rgba([200, 30, 30, 255]));
    let mut out = Cursor::new(Vec::new());
    image.write_to(&mut out, ImageFormat::Png).unwrap();
    out.into_inner()
}

fn session() -> (Session, NodeId) {
    let mut session = Session::new(SessionConfig::default(), Box::new(SequentialHost::new()));
    let artboard = session
        .dispatch(Command::NewDocument {
            name: "Poster".to_owned(),
            page_name: "Page 1".to_owned(),
            artboard_name: "Artboard".to_owned(),
            artboard_size: [100.0, 100.0],
            background: None,
        })
        .unwrap()
        .created[0];
    session.drain_events();
    (session, artboard)
}

fn import(bytes: Vec<u8>, name: &str) -> Command {
    Command::ImportImage {
        bytes,
        name: name.to_owned(),
        target: None,
        at: None,
        canvas: None,
    }
}

/// Submits `command`, runs the host, and returns the command's result.
fn run(
    session: &mut Session,
    host: &mut LocalHost,
    command: Command,
) -> Result<CommandOutcome, EngineError> {
    assert!(session.submit(7, command).is_none(), "answered later");
    host.run(session);
    let mut done = session.take_completed();
    assert_eq!(done.len(), 1);
    let (ticket, result) = done.remove(0);
    assert_eq!(ticket, 7);
    result
}

fn image_node(session: &Session, id: NodeId) -> (chromavel_core::ImageData, Affine) {
    let node = session.document().unwrap().node(id).unwrap();
    let NodeKind::Image(image) = node.kind() else {
        panic!("not an image");
    };
    (image.clone(), node.transform())
}

#[test]
fn t1_importing_the_same_file_twice_stores_one_asset() {
    let (mut session, _) = session();
    let mut host = LocalHost::default();
    let bytes = png(20, 10);
    let first = run(&mut session, &mut host, import(bytes.clone(), "logo.png")).unwrap();
    let second = run(
        &mut session,
        &mut host,
        import(bytes.clone(), "logo copy.png"),
    )
    .unwrap();
    assert_ne!(first.created, second.created);
    let doc = session.document().unwrap();
    assert_eq!(doc.assets().len(), 1);
    assert_eq!(host.store.list().unwrap().len(), 1);
    let asset = doc.assets().next().unwrap();
    assert_eq!(asset.hash(), chromavel_imaging::hash(&bytes));
    assert_eq!(asset.media_type(), "image/png");
    assert_eq!(asset.name(), Some("logo.png"));
    assert_eq!(
        asset.image().map(|meta| (meta.width, meta.height)),
        Some((20, 10))
    );
    assert_eq!(doc.node(first.created[0]).unwrap().name(), "logo");
    assert_eq!(session.selection(), second.created.as_slice());
}

#[test]
fn fr9_images_take_their_pixel_size_centered_on_the_artboard() {
    let (mut session, artboard) = session();
    let mut host = LocalHost::default();
    let id = run(&mut session, &mut host, import(png(20, 10), "small.png"))
        .unwrap()
        .created[0];
    let (image, transform) = image_node(&session, id);
    assert_eq!(image.size(), Size::new(20.0, 10.0));
    assert_eq!(transform, Affine::translate((40.0, 45.0)));
    assert_eq!(
        session.document().unwrap().parent(id),
        Some(ParentRef::Node(artboard))
    );
}

#[test]
fn fr9_larger_images_are_scaled_down_to_fit_and_placed_at_a_point() {
    let (mut session, _) = session();
    let mut host = LocalHost::default();
    let command = Command::ImportImage {
        bytes: png(400, 200),
        name: "wide.png".to_owned(),
        target: None,
        at: Some([30.0, 30.0]),
        canvas: None,
    };
    let id = run(&mut session, &mut host, command).unwrap().created[0];
    let (image, transform) = image_node(&session, id);
    assert_eq!(image.size(), Size::new(100.0, 50.0));
    assert_eq!(transform, Affine::translate((-20.0, 5.0)));
}

#[test]
fn fr9_targets_are_artboards_or_groups_and_positions_are_in_page_space() {
    let (mut session, artboard) = session();
    let mut host = LocalHost::default();
    let group = session
        .dispatch(Command::InsertNode {
            node: crate::protocol::NewNode {
                name: "Group".to_owned(),
                transform: [1.0, 0.0, 0.0, 1.0, 10.0, 10.0],
                opacity: 1.0,
                blend_mode: chromavel_core::BlendMode::Normal,
                visible: true,
                locked: false,
                kind: NodeKind::Group(GroupData::default()),
                extensions: chromavel_core::ExtensionMap::new(),
            },
            parent: ParentRef::Node(artboard),
            index: None,
        })
        .unwrap()
        .created[0];
    let command = Command::ImportImage {
        bytes: png(10, 10),
        name: "icon".to_owned(),
        target: Some(group),
        at: Some([50.0, 50.0]),
        canvas: None,
    };
    let id = run(&mut session, &mut host, command).unwrap().created[0];
    assert_eq!(
        session.document().unwrap().parent(id),
        Some(ParentRef::Node(group))
    );
    assert_eq!(image_node(&session, id).1, Affine::translate((35.0, 35.0)));
    // Not a container: answered at once.
    let into_image = Command::ImportImage {
        bytes: png(10, 10),
        name: "x.png".to_owned(),
        target: Some(id),
        at: None,
        canvas: None,
    };
    let error = session.submit(1, into_image).unwrap().unwrap_err();
    assert_eq!(error.code, codes::NOT_A_CONTAINER);
}

#[test]
fn an_import_is_one_undo_step_and_t7_undo_removes_the_asset_and_redo_restores_it() {
    let (mut session, _) = session();
    let mut host = LocalHost::default();
    let bytes = png(8, 8);
    let hash = chromavel_imaging::hash(&bytes);
    let id = run(&mut session, &mut host, import(bytes, "a.png"))
        .unwrap()
        .created[0];
    assert_eq!(session.live_assets(), [hash].into());
    let state = session.history().state();
    assert_eq!(
        state.undo_label.map(|label| label.code.clone()),
        Some("command.import_image".to_owned())
    );
    session.dispatch(Command::Undo).unwrap();
    let doc = session.document().unwrap();
    assert!(doc.node(id).is_none());
    assert!(doc.asset(hash).is_none());
    assert!(session.live_assets().is_empty());
    session.dispatch(Command::Redo).unwrap();
    assert!(session.document().unwrap().asset(hash).is_some());
    assert_eq!(session.live_assets(), [hash].into());
}

#[test]
fn fr12_a_deleted_image_stays_live_while_undo_can_restore_it() {
    let (mut session, _) = session();
    let mut host = LocalHost::default();
    let bytes = png(8, 8);
    let hash = chromavel_imaging::hash(&bytes);
    let id = run(&mut session, &mut host, import(bytes, "a.png"))
        .unwrap()
        .created[0];
    session
        .dispatch(Command::DeleteNodes {
            ids: Some(vec![id]),
        })
        .unwrap();
    assert_eq!(session.live_assets(), [hash].into());
    session
        .dispatch(Command::NewDocument {
            name: "Other".to_owned(),
            page_name: "Page 1".to_owned(),
            artboard_name: "Artboard".to_owned(),
            artboard_size: [10.0, 10.0],
            background: None,
        })
        .unwrap();
    assert!(session.live_assets().is_empty());
}

#[test]
fn fr13_failed_imports_report_their_code_and_change_nothing() {
    let (mut session, _) = session();
    let mut host = LocalHost::default();
    let revision = session.document().unwrap().revision();
    let mut truncated = png(64, 64);
    truncated.truncate(truncated.len() / 2);
    let cases = [
        (b"not an image".to_vec(), codes::ASSET_UNSUPPORTED_FORMAT),
        (truncated, codes::ASSET_DECODE_FAILED),
    ];
    for (bytes, code) in cases {
        let error = run(&mut session, &mut host, import(bytes, "bad.png")).unwrap_err();
        assert_eq!(error.code, code);
    }
    host.limits.max_file_bytes = 10;
    let error = run(&mut session, &mut host, import(png(4, 4), "big.png")).unwrap_err();
    assert_eq!(error.code, codes::ASSET_TOO_LARGE);
    assert_eq!(session.document().unwrap().revision(), revision);
    assert!(host.store.list().unwrap().is_empty());
}

#[test]
fn fr13_storage_failures_leave_the_document_unchanged() {
    let (mut session, _) = session();
    let mut host = LocalHost::new(Box::new(MemoryStore::with_quota(16)));
    let revision = session.document().unwrap().revision();
    let error = run(&mut session, &mut host, import(png(8, 8), "a.png")).unwrap_err();
    assert_eq!(error.code, codes::ASSET_STORAGE_FAILED);
    assert_eq!(session.document().unwrap().revision(), revision);
}

#[test]
fn t6_oversized_images_emit_the_downscale_notice() {
    let (mut session, _) = session();
    let mut host = LocalHost::default();
    // A real 9,000 px image is slow in debug builds; the notice depends only on
    // the probed size, so the reply is made by hand.
    assert!(session.submit(1, import(png(4, 4), "huge.png")).is_none());
    let requests = session.take_host_requests();
    let (
        id,
        HostRequest::Job {
            job:
                Job::ImportAsset {
                    bytes,
                    max_dimension,
                },
        },
    ) = requests[0].clone()
    else {
        panic!("expected an import job");
    };
    assert_eq!(max_dimension, 8_192);
    let (mut asset, image) =
        crate::jobs::import_asset(&bytes, max_dimension, &host.limits).unwrap();
    asset.image.width = 9_000;
    asset.image.height = 3_000;
    host.store.put(asset.hash, &bytes).unwrap();
    session.drain_events();
    session.host_reply(id, HostReply::Imported { asset, image });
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
    assert_eq!(notices[0].code, codes::ASSET_DOWNSCALED);
    let params = notices[0].params.clone().unwrap();
    assert_eq!(
        params["workingWidth"],
        crate::protocol::ErrorParam::Number(8_192.0)
    );
    assert_eq!(
        params["workingHeight"],
        crate::protocol::ErrorParam::Number(2_730.0)
    );
    // The original bytes are the asset, in the store and live.
    let (_, result) = session.take_completed().remove(0);
    assert!(result.is_ok());
    let hash = chromavel_imaging::hash(&bytes);
    assert!(host.store.contains(hash).unwrap());
    assert!(session.live_assets().contains(&hash));
}

#[test]
fn imports_need_a_writable_document_and_dispatch_refers_to_submit() {
    let mut session = Session::new(SessionConfig::default(), Box::new(SequentialHost::new()));
    let error = session
        .submit(1, import(png(2, 2), "a.png"))
        .unwrap()
        .unwrap_err();
    assert_eq!(error.code, codes::NO_DOCUMENT);
    let error = session.dispatch(import(png(2, 2), "a.png")).unwrap_err();
    assert_eq!(error.code, codes::DEFERRED_COMMAND);
    let mut read_only = Session::new(
        SessionConfig {
            read_only: true,
            ..SessionConfig::default()
        },
        Box::new(SequentialHost::new()),
    );
    let error = read_only
        .submit(1, import(png(2, 2), "a.png"))
        .unwrap()
        .unwrap_err();
    assert_eq!(error.code, codes::READ_ONLY);
}

#[test]
fn a_reply_after_the_document_was_replaced_creates_nothing() {
    let (mut session, _) = session();
    let mut host = LocalHost::default();
    assert!(session.submit(3, import(png(4, 4), "a.png")).is_none());
    session
        .dispatch(Command::NewDocument {
            name: "Other".to_owned(),
            page_name: "Page 1".to_owned(),
            artboard_name: "Artboard".to_owned(),
            artboard_size: [10.0, 10.0],
            background: None,
        })
        .unwrap();
    host.run(&mut session);
    let (ticket, result) = session.take_completed().remove(0);
    assert_eq!(ticket, 3);
    assert_eq!(result.unwrap_err().code, codes::NO_DOCUMENT);
    assert_eq!(session.document().unwrap().node_count(), 1);
    // Unknown replies are ignored.
    session.host_reply(
        crate::protocol::HostRequestId(99),
        HostReply::Failed {
            error: EngineError::new(codes::ASSET_MISSING, Severity::Warning),
        },
    );
    assert!(session.take_completed().is_empty());
    let _ = AssetHash::from_bytes([0; 32]);
}

/// The `missingAssets` of the last `DocumentInfo` patch among `events`.
fn missing_assets(events: &[EngineEvent]) -> Option<Vec<AssetHash>> {
    events.iter().rev().find_map(|event| match event {
        EngineEvent::ViewModel {
            patch:
                crate::protocol::ViewModelPatch::DocumentInfo {
                    state: Some(info), ..
                },
        } => Some(info.missing_assets.clone()),
        _ => None,
    })
}

/// A session with one imported image, its asset hash, and the session's
/// requests and events cleared.
fn with_image() -> (Session, AssetHash) {
    let (mut session, _) = session();
    let mut host = LocalHost::default();
    let created = run(&mut session, &mut host, import(png(8, 8), "a.png")).unwrap();
    let (image, _) = image_node(&session, created.created[0]);
    session.drain_events();
    (session, image.asset())
}

#[test]
fn decodes_are_requested_once_while_in_flight() {
    let (mut session, hash) = with_image();
    session.request_decodes(vec![hash]);
    session.request_decodes(vec![hash]);
    let requests = session.take_host_requests();
    assert_eq!(requests.len(), 1);
    assert!(matches!(
        &requests[0].1,
        HostRequest::Job {
            job: Job::DecodeImage { hash: requested, max_dimension: 8192 }
        } if *requested == hash
    ));
    // Answered, it may be asked for again (after an eviction).
    session.host_reply(
        requests[0].0,
        HostReply::Decoded {
            image: crate::protocol::DecodedPixels {
                width: 1,
                height: 1,
                levels: 1,
                pixels: vec![0; 4],
                downscaled_from: None,
            },
        },
    );
    session.request_decodes(vec![hash]);
    assert_eq!(session.take_host_requests().len(), 1);
}

#[test]
fn missing_assets_are_listed_in_document_info() {
    // Edge case "decode fails after the node exists": a store without the
    // bytes answers `asset.missing`.
    let (mut session, hash) = with_image();
    let mut empty = LocalHost::default();
    session.request_decodes(vec![hash]);
    empty.run(&mut session);
    let events = session.drain_events();
    assert_eq!(missing_assets(&events), Some(vec![hash]));
    // Not asked for again while missing.
    session.request_decodes(vec![hash]);
    assert!(session.take_host_requests().is_empty());
    // Undoing the import removes the asset from the table, and from the list.
    session.dispatch(Command::Undo).unwrap();
    assert_eq!(missing_assets(&session.drain_events()), Some(vec![]));
    // A new document forgets it.
    session
        .dispatch(Command::NewDocument {
            name: "Other".to_owned(),
            page_name: "Page 1".to_owned(),
            artboard_name: "Artboard".to_owned(),
            artboard_size: [10.0, 10.0],
            background: None,
        })
        .unwrap();
    session.request_decodes(vec![hash]);
    assert_eq!(session.take_host_requests().len(), 1);
}

#[test]
fn other_decode_failures_are_sent_as_notices() {
    let (mut session, hash) = with_image();
    session.request_decodes(vec![hash]);
    let (id, _) = session.take_host_requests().remove(0);
    session.host_reply(
        id,
        HostReply::Failed {
            error: EngineError::new(codes::ASSET_DECODE_FAILED, Severity::Warning),
        },
    );
    let events = session.drain_events();
    assert!(events.iter().any(|event| matches!(
        event,
        EngineEvent::Notice { notice } if notice.code == codes::ASSET_DECODE_FAILED
    )));
    assert_eq!(missing_assets(&events), None);
    session.request_decodes(vec![hash]);
    assert!(session.take_host_requests().is_empty());
}

/// SPEC-EDT-004 T-8: with a point and no target, the image goes into the
/// artboard under the point, directly above the selected child, fitted and
/// selected; a canvas point is converted through the view at submission.
#[test]
fn spec_edt_004_t8_a_point_chooses_the_artboard_and_the_order() {
    use chromavel_core::{ArtboardData, BlendMode, ExtensionMap, ShapeData, ShapeGeometry};

    use crate::protocol::{NewNode, SelectMode};

    let (mut session, artboard) = session();
    let mut host = LocalHost::default();
    let insert = |session: &mut Session, kind: NodeKind, parent: ParentRef, x: f64| {
        session
            .dispatch(Command::InsertNode {
                node: NewNode {
                    name: "Node".to_owned(),
                    transform: [1.0, 0.0, 0.0, 1.0, x, 0.0],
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
    };
    let page = session.document().unwrap().pages()[0];
    let second = insert(
        &mut session,
        NodeKind::Artboard(ArtboardData::new(Size::new(100.0, 100.0))),
        ParentRef::Page(page),
        200.0,
    );
    let square = || {
        NodeKind::Shape(ShapeData::new(
            ShapeGeometry::Ellipse,
            Size::new(10.0, 10.0),
        ))
    };
    let a = insert(&mut session, square(), ParentRef::Node(second), 0.0);
    let _b = insert(&mut session, square(), ParentRef::Node(second), 0.0);
    session
        .dispatch(Command::Select {
            ids: vec![a],
            mode: SelectMode::Replace,
        })
        .unwrap();

    // A page point in the second artboard: inside it, above `a`, fitted.
    let id = run(
        &mut session,
        &mut host,
        Command::ImportImage {
            bytes: png(400, 200),
            name: "wide.png".to_owned(),
            target: None,
            at: Some([250.0, 50.0]),
            canvas: None,
        },
    )
    .unwrap()
    .created[0];
    let doc = session.document().unwrap();
    assert_eq!(doc.parent(id), Some(ParentRef::Node(second)));
    assert_eq!(doc.children(ParentRef::Node(second))[1], id);
    let (image, transform) = image_node(&session, id);
    assert_eq!(image.size(), Size::new(100.0, 50.0));
    assert_eq!(transform, Affine::translate((0.0, 25.0)));
    assert_eq!(session.selection(), [id]);

    // A canvas point, at zoom 2 from the origin: page (25, 25), in the first
    // artboard, on top.
    session.set_viewport(crate::render::Viewport::new(
        chromavel_core::Point::ORIGIN,
        2.0,
    ));
    let id = run(
        &mut session,
        &mut host,
        Command::ImportImage {
            bytes: png(20, 10),
            name: "small.png".to_owned(),
            target: None,
            at: None,
            canvas: Some([50.0, 50.0]),
        },
    )
    .unwrap()
    .created[0];
    let doc = session.document().unwrap();
    assert_eq!(doc.parent(id), Some(ParentRef::Node(artboard)));
    assert_eq!(image_node(&session, id).1, Affine::translate((15.0, 20.0)));

    // A point outside every artboard: the page, unfitted.
    let id = run(
        &mut session,
        &mut host,
        Command::ImportImage {
            bytes: png(400, 200),
            name: "loose.png".to_owned(),
            target: None,
            at: Some([1000.0, 1000.0]),
            canvas: None,
        },
    )
    .unwrap()
    .created[0];
    let doc = session.document().unwrap();
    assert_eq!(doc.parent(id), Some(ParentRef::Page(page)));
    assert_eq!(image_node(&session, id).0.size(), Size::new(400.0, 200.0));
}
