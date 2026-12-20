//! The export task (SPEC-EXP-001 steps 6 – 8; T-1 natively, T-5, T-6, T-7,
//! T-13's `Export` part, T-15, T-16's reservation part and T-17). They need the
//! software adapter, so plain `cargo test` skips them; `just test-golden` runs
//! them.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test helpers: a failure fails the test"
)]

use std::io::Cursor;

use chromavel_core::{
    BlendMode, Color, CommonPatch, ExtensionMap, NodeKind, Paint, PropPatch, ShapeData,
    ShapeGeometry, TextData, TextStyle,
};
use chromavel_render::{
    AdapterPreference, ExportArea, RenderMode, RenderRequest, Renderer, RendererConfig,
};
use image::{ImageFormat, Rgba, RgbaImage};

use super::*;
use crate::assets::{AssetStore, MemoryStore};
use crate::exporters::tests::RawExporter;
use crate::exporters::{ExportLimits, Params};
use crate::host::LocalHost;
use crate::protocol::{
    ExportRequest, ExportTarget, Exported, HostReply, HostRequest, Job, NewNode, ParamValue,
    TaskStage, codes,
};

const RAW: &str = "test.export.raw";
const PNG: &str = "chromavel.export.png";
/// The `Export`'s request ID in these tests.
const TICKET: u32 = 41;

fn renderer(config: RendererConfig) -> Renderer {
    Renderer::headless(AdapterPreference::Software, config)
        .expect("no software adapter; install Lavapipe")
}

/// A session with a renderer, the raw exporter, and a 100 × 60 artboard with
/// a white background holding a red and a blue rectangle; the artboard.
fn session() -> (Session, NodeId) {
    let mut session = Session::new(SessionConfig::default(), Box::new(SequentialHost::new()));
    session.register_exporter(Box::new(RawExporter)).unwrap();
    let artboard = session
        .dispatch(Command::NewDocument {
            name: "Poster".to_owned(),
            page_name: "Page 1".to_owned(),
            artboard_name: "Artboard".to_owned(),
            artboard_size: [100.0, 60.0],
            background: Some(Paint::Solid(Color::WHITE)),
        })
        .unwrap()
        .created[0];
    for (x, color) in [
        (10.0, Color::new(1.0, 0.0, 0.0, 1.0)),
        (55.0, Color::new(0.0, 0.0, 1.0, 0.5)),
    ] {
        session
            .dispatch(Command::InsertNode {
                node: rectangle(x, color),
                parent: ParentRef::Node(artboard),
                index: None,
            })
            .unwrap();
    }
    session.attach_renderer(renderer(RendererConfig::default()));
    session.drain_events();
    (session, artboard)
}

fn host() -> LocalHost {
    let mut host = LocalHost::default();
    host.exporters.register(Box::new(RawExporter)).unwrap();
    host
}

fn rectangle(x: f64, color: Color) -> NewNode {
    NewNode {
        name: "Rectangle".to_owned(),
        transform: [1.0, 0.0, 0.0, 1.0, x, 10.0],
        opacity: 1.0,
        blend_mode: BlendMode::Normal,
        visible: true,
        locked: false,
        kind: NodeKind::Shape(
            ShapeData::new(ShapeGeometry::Ellipse, Size::new(35.5, 40.25))
                .with_fill(Some(Paint::Solid(color))),
        ),
        extensions: ExtensionMap::new(),
    }
}

fn request(artboard: NodeId, scale: f64, format: &str, options: Params) -> ExportRequest {
    ExportRequest {
        target: ExportTarget::Artboard { id: artboard },
        scale,
        format: format.to_owned(),
        options,
    }
}

/// The raw exporter's pixels without its size header.
fn raw(request_artboard: NodeId, scale: f64) -> ExportRequest {
    let mut options = Params::new();
    options.insert("test.export.raw.header".to_owned(), ParamValue::Bool(false));
    request(request_artboard, scale, RAW, options)
}

/// The untiled export of the session's live document, as the renderer gives it.
fn untiled(session: &mut Session, artboard: NodeId, scale: f64) -> Vec<u8> {
    let document = session.document.as_ref().unwrap();
    let renderer = session.renderer.renderer.as_mut().unwrap();
    renderer
        .render_to_image(&RenderRequest {
            document,
            page: document.pages()[0],
            mode: RenderMode::Export {
                area: ExportArea::Artboard(artboard),
                scale,
                background: None,
                omit_artboard_background: false,
                tile: None,
            },
            text: &session.typesetter,
            adjustments: &session.adjustments,
            unadjusted: chromavel_render::NO_NODES,
        })
        .unwrap()
        .wait()
        .unwrap()
        .rgba
}

/// Steps the task without a host until it waits for a reply or ends; the
/// readbacks are waited for.
fn step_until_waiting(session: &mut Session) -> ExportStep {
    loop {
        match session.step_export() {
            ExportStep::More => {}
            ExportStep::Waiting => match session.export_readback() {
                Some(readback) => readback.block(),
                None => return ExportStep::Waiting,
            },
            ExportStep::Idle => return ExportStep::Idle,
        }
    }
}

/// Steps until `tiles` tiles are read back, without a host.
fn step_tiles(session: &mut Session, tiles: usize) {
    while session.export.as_ref().unwrap().done < tiles {
        match session.step_export() {
            ExportStep::More => {}
            ExportStep::Waiting => session.export_readback().unwrap().block(),
            ExportStep::Idle => panic!("ended early"),
        }
    }
}

fn progress(events: &[EngineEvent]) -> Vec<(u32, f64, TaskStage)> {
    events
        .iter()
        .filter_map(|event| match event {
            EngineEvent::Progress {
                task,
                fraction,
                stage,
            } => Some((*task, *fraction, *stage)),
            _ => None,
        })
        .collect()
}

fn completed(session: &mut Session) -> Vec<(u32, Result<CommandOutcome, EngineError>)> {
    session.take_completed()
}

fn code(result: &Result<CommandOutcome, EngineError>) -> &str {
    &result.as_ref().unwrap_err().code
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn t1_the_task_gives_the_untiled_export_at_1x_and_2x() {
    let (mut session, artboard) = session();
    let mut host = host();
    for (scale, size) in [(1.0, [100, 60]), (2.0, [200, 120]), (1.1, [110, 66])] {
        let exported = host.run_export(&mut session, raw(artboard, scale)).unwrap();
        assert_eq!(exported.size, size, "FR-2 at {scale}×");
        assert_eq!(exported.extension, "raw");
        assert!(exported.warnings.is_empty());
        assert_eq!(
            exported.bytes,
            untiled(&mut session, artboard, scale),
            "{scale}×"
        );
    }
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn t5_tiles_are_stitched_without_seams() {
    // Tiles of 32 px: 200 × 120 is 7 × 4 tiles, the last column 8 px wide and
    // the last row 24 px high.
    let (mut session, artboard) = session();
    let mut host = host();
    let whole = untiled(&mut session, artboard, 2.0);
    session.set_export_limits(ExportLimits {
        tile: 32,
        ..ExportLimits::default()
    });
    assert_eq!(export::tiles([200, 120], 32).len(), 28);
    assert_eq!(export::tiles([200, 120], 32)[6].width, 8);
    assert_eq!(export::tiles([200, 120], 32)[27].height, 24);
    let tiled = host.run_export(&mut session, raw(artboard, 2.0)).unwrap();
    assert_eq!(tiled.bytes, whole, "the stitched output is the untiled one");
    // A size that rounds up: 110 × 66 at 1.1×.
    let whole = untiled(&mut session, artboard, 1.1);
    assert_eq!(
        host.run_export(&mut session, raw(artboard, 1.1))
            .unwrap()
            .bytes,
        whole
    );
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn t2_a_transparent_png_leaves_out_the_artboard_background() {
    let (mut session, artboard) = session();
    let mut host = host();
    let decode = |exported: &Exported| {
        image::load_from_memory_with_format(&exported.bytes, ImageFormat::Png)
            .unwrap()
            .to_rgba8()
    };
    let mut options = Params::new();
    let opaque = decode(
        &host
            .run_export(&mut session, request(artboard, 1.0, PNG, options.clone()))
            .unwrap(),
    );
    assert_eq!(
        opaque.get_pixel(2, 2).0,
        [255, 255, 255, 255],
        "background drawn"
    );
    options.insert(
        "chromavel.export.png.transparent".to_owned(),
        ParamValue::Bool(true),
    );
    let clear = decode(
        &host
            .run_export(&mut session, request(artboard, 1.0, PNG, options))
            .unwrap(),
    );
    assert_eq!(clear.get_pixel(2, 2).0, [0, 0, 0, 0], "background left out");
    assert_eq!(clear.get_pixel(27, 30).0, [255, 0, 0, 255], "opaque red");
    // The translucent blue keeps its straight color (TR-6): no dark fringe.
    let blue = clear.get_pixel(72, 30).0;
    assert!(
        blue[2] >= 254 && blue[0] == 0 && blue[3].abs_diff(128) <= 1,
        "{blue:?}"
    );

    // A hidden artboard exports as nothing.
    session
        .dispatch(Command::SetProps {
            ids: Some(vec![artboard]),
            patch: PropPatch {
                common: CommonPatch {
                    visible: Some(false),
                    ..CommonPatch::default()
                },
                ..PropPatch::default()
            },
        })
        .unwrap();
    let hidden = host.run_export(&mut session, raw(artboard, 1.0)).unwrap();
    assert!(hidden.bytes.iter().all(|&b| b == 0));
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn t6_cancelling_at_every_stage_answers_at_once_and_drops_late_replies() {
    let (mut session, artboard) = session();
    session.set_export_limits(ExportLimits {
        tile: 32,
        ..ExportLimits::default()
    });

    // While preparing.
    assert!(
        session
            .submit(
                TICKET,
                Command::Export {
                    request: raw(artboard, 1.0)
                }
            )
            .is_none()
    );
    session
        .dispatch(Command::CancelTask { task: TICKET })
        .unwrap();
    let done = completed(&mut session);
    assert_eq!(done.len(), 1);
    assert_eq!(
        (done[0].0, code(&done[0].1)),
        (TICKET, codes::EXPORT_CANCELLED)
    );
    assert_eq!(session.step_export(), ExportStep::Idle);

    // Between two tiles.
    session.drain_events();
    assert!(
        session
            .submit(
                TICKET,
                Command::Export {
                    request: raw(artboard, 1.0)
                }
            )
            .is_none()
    );
    step_tiles(&mut session, 2);
    session
        .dispatch(Command::CancelTask { task: TICKET })
        .unwrap();
    assert_eq!(code(&completed(&mut session)[0].1), codes::EXPORT_CANCELLED);
    assert!(session.export_readback().is_none());

    // With the encode request outstanding: the late reply is dropped.
    session.drain_events();
    assert!(
        session
            .submit(
                TICKET,
                Command::Export {
                    request: raw(artboard, 1.0)
                }
            )
            .is_none()
    );
    assert_eq!(step_until_waiting(&mut session), ExportStep::Waiting);
    let requests = session.take_host_requests();
    let [
        (
            id,
            HostRequest::Job {
                job:
                    Job::EncodeImage {
                        width,
                        height,
                        format,
                        ..
                    },
            },
        ),
    ] = requests.as_slice()
    else {
        panic!("expected the encode job, got {requests:?}");
    };
    assert_eq!((*width, *height, format.as_str()), (100, 60, RAW));
    let events = session.drain_events();
    session
        .dispatch(Command::CancelTask { task: TICKET })
        .unwrap();
    assert_eq!(code(&completed(&mut session)[0].1), codes::EXPORT_CANCELLED);
    session.host_reply(
        *id,
        HostReply::Encoded {
            bytes: vec![1, 2, 3],
        },
    );
    assert!(
        completed(&mut session).is_empty(),
        "the late reply is dropped"
    );

    // Progress: stages in order, never decreasing, one per tile, the request ID.
    let seen = progress(&events);
    assert!(seen.iter().all(|&(task, _, _)| task == TICKET));
    assert!(seen.windows(2).all(|w| w[0].1 <= w[1].1));
    let stages: Vec<_> = seen.iter().map(|&(_, _, stage)| stage).collect();
    // Prepare, render begins, 4 × 2 tiles, encode.
    let mut expected = vec![TaskStage::Prepare, TaskStage::Render];
    expected.extend([TaskStage::Render; 8]);
    expected.push(TaskStage::Encode);
    assert_eq!(stages, expected);
    assert_eq!(seen.last().unwrap().1, 0.7);
    assert_eq!(seen[seen.len() - 2].1, 0.7);

    // Cancelling a task that has ended, or an unknown one, does nothing.
    assert!(
        session
            .dispatch(Command::CancelTask { task: TICKET })
            .is_ok()
    );
    assert!(
        session
            .dispatch(Command::CancelTask { task: 9_999 })
            .is_ok()
    );
    assert!(completed(&mut session).is_empty());

    // A new export starts and finishes.
    let mut host = host();
    assert_eq!(
        host.run_export(&mut session, raw(artboard, 1.0))
            .unwrap()
            .size,
        [100, 60]
    );
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn t7_edits_during_an_export_leave_the_output_as_the_snapshot() {
    let (mut session, artboard) = session();
    let mut host = host();
    let original = host
        .run_export(&mut session, raw(artboard, 1.0))
        .unwrap()
        .bytes;
    let undo_steps = session.history().state();
    session.set_export_limits(ExportLimits {
        tile: 32,
        ..ExportLimits::default()
    });
    session.drain_events();
    assert!(
        session
            .submit(
                TICKET,
                Command::Export {
                    request: raw(artboard, 1.0)
                }
            )
            .is_none()
    );
    step_tiles(&mut session, 1);

    // A second export is refused.
    let busy = session.submit(
        TICKET + 1,
        Command::Export {
            request: raw(artboard, 1.0),
        },
    );
    assert_eq!(busy.unwrap().unwrap_err().code, codes::EXPORT_BUSY);

    // Recolor and move the red rectangle, then draw the canvas.
    let red = session
        .document()
        .unwrap()
        .children(ParentRef::Node(artboard))[0];
    session
        .dispatch(Command::SetProps {
            ids: Some(vec![red]),
            patch: PropPatch {
                common: CommonPatch {
                    transform: Some(chromavel_core::Affine::translate(
                        chromavel_core::Vec2::new(40.0, 0.0),
                    )),
                    ..CommonPatch::default()
                },
                ..PropPatch::default()
            },
        })
        .unwrap();
    session.render_frame().unwrap().unwrap();
    step_tiles(&mut session, 3);
    // The live document shows the edit: the red rectangle has moved.
    let live = untiled(&mut session, artboard, 1.0);
    assert_ne!(live, original);
    step_tiles(&mut session, 5);
    session.dispatch(Command::Undo).unwrap();
    session
        .dispatch(Command::DeleteNodes {
            ids: Some(vec![red]),
        })
        .unwrap();
    step_tiles(&mut session, 6);
    session
        .dispatch(Command::DeleteNodes {
            ids: Some(vec![artboard]),
        })
        .unwrap();
    host.run(&mut session);
    loop {
        if let Some((_, result)) = completed(&mut session).pop() {
            assert_eq!(result.unwrap().exported.unwrap().bytes, original);
            break;
        }
        if session.step_export() == ExportStep::Waiting {
            if let Some(readback) = session.export_readback() {
                readback.block();
            }
            host.run(&mut session);
        }
    }
    // The export itself records no history step and sends no `DocumentDirty`
    // beyond those of the edits.
    let events = session.drain_events();
    let dirty = events
        .iter()
        .filter(|e| matches!(e, EngineEvent::DocumentDirty { .. }))
        .count();
    assert_eq!(dirty, 4, "one per edit");
    assert_ne!(session.history().state(), undo_steps);

    // `NewDocument` during an export cancels it.
    let (mut session, artboard) = self::session();
    assert!(
        session
            .submit(
                TICKET,
                Command::Export {
                    request: raw(artboard, 1.0)
                }
            )
            .is_none()
    );
    session
        .dispatch(Command::NewDocument {
            name: "Other".to_owned(),
            page_name: "Page 1".to_owned(),
            artboard_name: "Artboard".to_owned(),
            artboard_size: [10.0, 10.0],
            background: None,
        })
        .unwrap();
    assert_eq!(code(&completed(&mut session)[0].1), codes::EXPORT_CANCELLED);
    assert_eq!(session.step_export(), ExportStep::Idle);
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn t7_an_export_changes_nothing_and_runs_in_a_read_only_session() {
    let (mut session, artboard) = session();
    let mut host = host();
    let state = session.history().state();
    let revision = session.document().unwrap().revision();
    host.run_export(&mut session, raw(artboard, 1.0)).unwrap();
    assert_eq!(session.history().state(), state);
    assert_eq!(session.document().unwrap().revision(), revision);
    assert!(
        !session
            .drain_events()
            .iter()
            .any(|e| matches!(e, EngineEvent::DocumentDirty { .. }))
    );

    let bytes = chromavel_io::document_to_json(session.document().unwrap()).unwrap();
    let mut read_only = Session::new(
        SessionConfig {
            read_only: true,
            ..SessionConfig::default()
        },
        Box::new(SequentialHost::new()),
    );
    read_only
        .dispatch(Command::LoadDocument {
            bytes,
            format_version: None,
        })
        .unwrap();
    read_only.attach_renderer(renderer(RendererConfig::default()));
    let exported = LocalHost::default()
        .run_export(&mut read_only, request(artboard, 1.0, PNG, Params::new()))
        .unwrap();
    assert_eq!(exported.size, [100, 60]);
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn t13_a_registered_exporter_exports_through_its_job() {
    let (mut session, artboard) = session();
    let mut host = host();
    let exported = host
        .run_export(&mut session, request(artboard, 0.5, RAW, Params::new()))
        .unwrap();
    assert_eq!(exported.media_type, "application/octet-stream");
    assert_eq!(&exported.bytes[..8], [50, 0, 0, 0, 30, 0, 0, 0]);
    assert_eq!(exported.bytes.len(), 8 + 50 * 30 * 4);
    // A host without it fails the job.
    let error = LocalHost::default()
        .run_export(&mut session, request(artboard, 0.5, RAW, Params::new()))
        .unwrap_err();
    assert_eq!(error.code, codes::EXPORT_ENCODE_FAILED);
}

fn png(width: u32, height: u32) -> Vec<u8> {
    let image = RgbaImage::from_pixel(width, height, Rgba([0, 160, 0, 255]));
    let mut out = Cursor::new(Vec::new());
    image.write_to(&mut out, ImageFormat::Png).unwrap();
    out.into_inner()
}

/// The session with a 20 × 20 green image imported into its artboard; the
/// host holding it and the image's asset.
fn with_image() -> (Session, NodeId, LocalHost, chromavel_core::AssetHash) {
    let (mut session, artboard) = session();
    let mut host = host();
    assert!(
        session
            .submit(
                1,
                Command::ImportImage {
                    bytes: png(20, 20),
                    name: "green.png".to_owned(),
                    target: None,
                    at: Some([50.0, 30.0]),
                    canvas: None,
                },
            )
            .is_none()
    );
    host.run(&mut session);
    let (_, result) = session.take_completed().pop().unwrap();
    let image = result.unwrap().created[0];
    let NodeKind::Image(data) = session.document().unwrap().node(image).unwrap().kind() else {
        panic!("not an image");
    };
    let hash = data.asset();
    (session, artboard, host, hash)
}

fn rgba_at(exported: &[u8], width: u32, x: u32, y: u32) -> [u8; 4] {
    let at = ((y * width + x) * 4) as usize;
    exported[at..at + 4].try_into().unwrap()
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn t15_the_task_waits_for_images_and_exports_them_at_working_resolution() {
    let (mut session, artboard, mut host, _) = with_image();
    // A new renderer has no texture of the image.
    session.attach_renderer(renderer(RendererConfig::default()));
    host.hold_decodes(true);
    session.drain_events();
    assert!(
        session
            .submit(
                TICKET,
                Command::Export {
                    request: raw(artboard, 1.0)
                }
            )
            .is_none()
    );
    for _ in 0..3 {
        host.run(&mut session);
        assert_eq!(session.step_export(), ExportStep::Waiting);
    }
    let stages: Vec<_> = progress(&session.drain_events())
        .into_iter()
        .map(|(_, _, stage)| stage)
        .collect();
    assert_eq!(
        stages,
        [TaskStage::Prepare],
        "no tile while the decode is held"
    );
    host.release(&mut session);
    loop {
        match session.step_export() {
            ExportStep::More => {}
            ExportStep::Waiting => match session.export_readback() {
                Some(readback) => readback.block(),
                None => host.run(&mut session),
            },
            ExportStep::Idle => break,
        }
    }
    let (_, result) = completed(&mut session).pop().unwrap();
    let exported = result.unwrap().exported.unwrap();
    assert!(exported.warnings.is_empty());
    assert_eq!(
        rgba_at(&exported.bytes, 100, 50, 30),
        [0, 160, 0, 255],
        "the image"
    );
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn t15_missing_and_undecodable_images_export_as_placeholders_with_a_warning() {
    for undecodable in [false, true] {
        let (mut session, artboard, _, hash) = with_image();
        let mut store = MemoryStore::new();
        if undecodable {
            store.put(hash, b"not an image").unwrap();
        }
        let mut host = LocalHost::new(Box::new(store));
        host.exporters.register(Box::new(RawExporter)).unwrap();
        session.attach_renderer(renderer(RendererConfig::default()));
        let exported = host.run_export(&mut session, raw(artboard, 1.0)).unwrap();
        assert_eq!(exported.warnings.len(), 1, "undecodable: {undecodable}");
        assert_eq!(exported.warnings[0].code, codes::EXPORT_MISSING_ASSETS);
        assert_eq!(
            exported.warnings[0].params.as_ref().unwrap()["count"],
            crate::protocol::ErrorParam::Number(1.0)
        );
        assert_ne!(
            rgba_at(&exported.bytes, 100, 50, 30),
            [0, 160, 0, 255],
            "a placeholder"
        );
    }
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn t15_an_unavailable_font_exports_with_its_substitute_and_a_warning() {
    let (mut session, artboard) = session();
    for family in ["Inter", "No Such Family"] {
        session
            .dispatch(Command::InsertNode {
                node: NewNode {
                    name: "Text".to_owned(),
                    transform: [1.0, 0.0, 0.0, 1.0, 5.0, 5.0],
                    opacity: 1.0,
                    blend_mode: BlendMode::Normal,
                    visible: true,
                    locked: false,
                    kind: NodeKind::Text(TextData::new(
                        "Hi",
                        TextStyle::new(family).with_size(12.0),
                    )),
                    extensions: ExtensionMap::new(),
                },
                parent: ParentRef::Node(artboard),
                index: None,
            })
            .unwrap();
    }
    let mut host = host();
    let exported = host.run_export(&mut session, raw(artboard, 1.0)).unwrap();
    assert_eq!(exported.warnings.len(), 1);
    assert_eq!(exported.warnings[0].code, codes::EXPORT_MISSING_FONTS);
    assert_eq!(
        exported.warnings[0].params.as_ref().unwrap()["count"],
        crate::protocol::ErrorParam::Number(1.0)
    );
    assert!(
        session.typesetter().registry().has_family("Inter"),
        "loaded through the host"
    );
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn t15_an_asset_texture_evicted_between_tiles_is_decoded_again() {
    let (mut session, artboard, mut host, _) = with_image();
    let reference = host
        .run_export(&mut session, raw(artboard, 1.0))
        .unwrap()
        .bytes;
    session.set_export_limits(ExportLimits {
        tile: 16,
        ..ExportLimits::default()
    });
    assert_eq!(
        host.run_export(&mut session, raw(artboard, 1.0))
            .unwrap()
            .bytes,
        reference,
        "tiles of 16 px"
    );
    // An asset budget of one byte evicts the texture from every tile that does
    // not show the image, and the tiles that do show it ask for it again.
    session.attach_renderer(renderer(RendererConfig {
        asset_budget_bytes: 1,
        ..RendererConfig::default()
    }));
    assert!(
        session
            .submit(
                TICKET,
                Command::Export {
                    request: raw(artboard, 1.0)
                }
            )
            .is_none()
    );
    let mut decodes = 0;
    let result = loop {
        if let Some((_, result)) = completed(&mut session).pop() {
            break result;
        }
        for (id, request) in session.take_host_requests() {
            decodes += usize::from(matches!(
                request,
                HostRequest::Job {
                    job: Job::DecodeImage { .. }
                }
            ));
            let reply =
                crate::jobs::run_with(request, &mut *host.store, &host.limits, &host.exporters);
            session.host_reply(id, reply);
        }
        if session.step_export() == ExportStep::Waiting
            && let Some(readback) = session.export_readback()
        {
            readback.block();
        }
    };
    let exported = result.unwrap().exported.unwrap();
    assert!(exported.warnings.is_empty());
    // Rows 16 – 31 and 32 – 47 each show the image in two tiles after tiles
    // that do not.
    assert!(decodes >= 2, "decoded {decodes} times");
    assert_eq!(exported.bytes, reference);
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn t16_a_refused_reservation_is_out_of_memory_before_any_tile() {
    let (mut session, artboard) = session();
    session.limit_export_reservation(100 * 60 * 4 - 1);
    let result = session.submit(
        TICKET,
        Command::Export {
            request: raw(artboard, 1.0),
        },
    );
    assert_eq!(
        result.unwrap().unwrap_err().code,
        codes::EXPORT_OUT_OF_MEMORY
    );
    assert!(!session.export_running());
    assert!(progress(&session.drain_events()).is_empty());
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn t17_a_lost_device_fails_the_export_and_the_next_one_works() {
    let (mut session, artboard) = session();
    session.set_export_limits(ExportLimits {
        tile: 32,
        ..ExportLimits::default()
    });
    assert!(
        session
            .submit(
                TICKET,
                Command::Export {
                    request: raw(artboard, 1.0)
                }
            )
            .is_none()
    );
    step_tiles(&mut session, 1);
    session.renderer.renderer.as_ref().unwrap().destroy_device();
    let mut host = host();
    while session.step_export() != ExportStep::Idle {
        if let Some(readback) = session.export_readback() {
            readback.block();
        }
        host.run(&mut session);
    }
    let (_, result) = completed(&mut session).pop().unwrap();
    assert_eq!(code(&result), codes::EXPORT_DEVICE_LOST);
    assert_eq!(pollster::block_on(session.recover_renderer()), Some(Ok(())));
    assert_eq!(
        host.run_export(&mut session, raw(artboard, 1.0))
            .unwrap()
            .size,
        [100, 60]
    );

    // Without a renderer: `gpu.unavailable`, and the estimate still answers.
    session.detach_renderer();
    let result = session.submit(
        TICKET,
        Command::Export {
            request: raw(artboard, 1.0),
        },
    );
    assert_eq!(result.unwrap().unwrap_err().code, "gpu.unavailable");
    assert!(
        session
            .query(&crate::protocol::Query::EstimateExport {
                request: raw(artboard, 1.0)
            })
            .is_ok()
    );
}
