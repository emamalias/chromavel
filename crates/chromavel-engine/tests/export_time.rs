//! SPEC-EXP-001 T-11, natively: the time from `Export` to its answer for the 500-node
//! design of the M3.11 tests (SPEC-EDT-009 T-30: 499 rectangles on a 1,920 × 1,080
//! artboard) as PNG at 1× and 2×, on the software adapter and, where one is found, the
//! default (hardware) adapter; held to 3 s at 1× (TR-1). The estimate of `EstimateExport`
//! is compared with the file's size, for the calibration of section 6.
#![cfg(not(target_arch = "wasm32"))]
#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "test code: a failure fails the test"
)]

use std::collections::BTreeMap;
use std::time::Instant;

use chromavel_engine::core::{
    BlendMode, Color, ExtensionMap, NodeId, NodeKind, Paint, ParentRef, ShapeData, ShapeGeometry,
    Size,
};
use chromavel_engine::host::LocalHost;
use chromavel_engine::protocol::{
    Command, ExportRequest, ExportTarget, NewNode, Query, QueryResult, SessionConfig,
};
use chromavel_engine::render::{AdapterPreference, Renderer, RendererConfig};
use chromavel_engine::session::{SequentialHost, Session};

/// TR-1's bound at 1×.
const BOUND_MS: f64 = 3_000.0;

fn rectangle(index: u32) -> NewNode {
    let (column, row) = (f64::from(index % 25), f64::from(index / 25));
    NewNode {
        name: format!("Shape {index}"),
        transform: [1.0, 0.0, 0.0, 1.0, 40.0 + column * 74.0, 40.0 + row * 50.0],
        opacity: 1.0,
        blend_mode: BlendMode::Normal,
        visible: true,
        locked: false,
        kind: NodeKind::Shape(
            ShapeData::new(
                ShapeGeometry::Rectangle {
                    corner_radii: [0.0; 4],
                },
                Size::new(60.0, 60.0),
            )
            .with_fill(Some(Paint::Solid(Color::new(
                f32::from(u8::try_from(index % 7).unwrap_or(0)) / 7.0,
                0.4,
                0.7,
                1.0,
            )))),
        ),
        extensions: ExtensionMap::new(),
    }
}

/// The 500-node design with a renderer on `adapter`; `None` when there is no such adapter.
fn session(adapter: AdapterPreference) -> Option<(Session, NodeId, String)> {
    let renderer = Renderer::headless(adapter, RendererConfig::default()).ok()?;
    let name = format!("{:?}", renderer.info());
    let mut session = Session::new(SessionConfig::default(), Box::new(SequentialHost::new()));
    let artboard = session
        .dispatch(Command::NewDocument {
            name: "Five hundred".to_owned(),
            page_name: "Page 1".to_owned(),
            artboard_name: "Artboard".to_owned(),
            artboard_size: [1_920.0, 1_080.0],
            background: Some(Paint::Solid(Color::WHITE)),
        })
        .unwrap()
        .created[0];
    for index in 0..499 {
        session
            .dispatch(Command::InsertNode {
                node: rectangle(index),
                parent: ParentRef::Node(artboard),
                index: None,
            })
            .unwrap();
    }
    session.attach_renderer(renderer);
    session.drain_events();
    Some((session, artboard, name))
}

fn png(artboard: NodeId, scale: f64) -> ExportRequest {
    ExportRequest {
        target: ExportTarget::Artboard { id: artboard },
        scale,
        format: "chromavel.export.png".to_owned(),
        options: BTreeMap::new(),
    }
}

/// The best of three exports at `scale`, in milliseconds, and the file's and the estimate's
/// sizes.
fn measure(session: &mut Session, artboard: NodeId, scale: f64) -> (f64, usize, u64) {
    let mut host = LocalHost::default();
    // The first export builds the renderer's pipelines; it is not what is measured.
    host.run_export(session, png(artboard, 0.5)).unwrap();
    let mut best = f64::INFINITY;
    let mut file = 0;
    for _ in 0..3 {
        let start = Instant::now();
        let exported = host.run_export(session, png(artboard, scale)).unwrap();
        best = best.min(start.elapsed().as_secs_f64() * 1_000.0);
        file = exported.bytes.len();
        session.drain_events();
    }
    let estimate = match session
        .query(&Query::EstimateExport {
            request: png(artboard, scale),
        })
        .unwrap()
    {
        QueryResult::ExportEstimate {
            bytes: Some(bytes), ..
        } => bytes,
        other => panic!("unexpected {other:?}"),
    };
    (best, file, estimate)
}

#[test]
#[ignore = "needs Lavapipe; release only; run by just test-golden"]
fn t11_the_500_node_design_exports_within_3_s_at_1x() {
    let mut adapters = vec![AdapterPreference::Software];
    adapters.push(AdapterPreference::Any);
    let mut measured = 0;
    let mut seen = Vec::new();
    for adapter in adapters {
        let Some((mut session, artboard, name)) = session(adapter) else {
            assert!(
                adapter != AdapterPreference::Software,
                "no software adapter; install Lavapipe"
            );
            continue;
        };
        // `Any` falls back to the software adapter where there is no hardware one.
        if seen.contains(&name) {
            continue;
        }
        seen.push(name.clone());
        for (scale, bounded) in [(1.0, true), (2.0, false)] {
            let (ms, file, estimate) = measure(&mut session, artboard, scale);
            #[expect(clippy::cast_precision_loss, reason = "a ratio for the report")]
            let ratio = estimate as f64 / file as f64;
            eprintln!(
                "500 nodes, PNG at {scale}× on {name}: {ms:.0} ms; file {} KiB, estimate {} KiB ({ratio:.2}× the file)",
                file / 1024,
                estimate / 1024
            );
            if bounded {
                assert!(ms <= BOUND_MS, "{ms:.0} ms at 1× on {name}");
            }
        }
        measured += 1;
    }
    assert!(measured >= 1);
}
