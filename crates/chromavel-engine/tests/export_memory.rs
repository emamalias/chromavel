//! SPEC-EXP-001 T-16 (memory) of exports through the session and `LocalHost`.
//! Alone in its binary, so the counting allocator sees only it; it needs the
//! software adapter and is slow without optimization, so plain `cargo test` skips
//! it and `just test-golden` runs it in release.

#![cfg(not(target_arch = "wasm32"))]
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test code: a failure fails the test"
)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};

use chromavel_engine::core::{
    BlendMode, Color, ExtensionMap, NodeId, NodeKind, Paint, ParentRef, ShapeData, ShapeGeometry,
    Size, TextData, TextStyle,
};
use chromavel_engine::host::LocalHost;
use chromavel_engine::protocol::{Command, ExportRequest, ExportTarget, NewNode, SessionConfig};
use chromavel_engine::render::{AdapterPreference, Renderer, RendererConfig};
use chromavel_engine::session::{SequentialHost, Session};

struct Counting;

static CURRENT: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn grew(size: usize) {
    let now = CURRENT.fetch_add(size, Ordering::Relaxed) + size;
    PEAK.fetch_max(now, Ordering::Relaxed);
}

// SAFETY: forwards to the system allocator; only counts the bytes live.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        grew(layout.size());
        // SAFETY: same layout, as the caller guarantees.
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        CURRENT.fetch_sub(layout.size(), Ordering::Relaxed);
        // SAFETY: allocated above with this layout.
        unsafe { System.dealloc(ptr, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        CURRENT.fetch_sub(layout.size(), Ordering::Relaxed);
        grew(new_size);
        // SAFETY: as the caller guarantees.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

const MIB: usize = 1024 * 1024;

fn node(name: &str, x: f64, y: f64, kind: NodeKind) -> NewNode {
    NewNode {
        name: name.to_owned(),
        transform: [1.0, 0.0, 0.0, 1.0, x, y],
        opacity: 1.0,
        blend_mode: BlendMode::Normal,
        visible: true,
        locked: false,
        kind,
        extensions: ExtensionMap::new(),
    }
}

/// A session with a renderer and an artboard of `side` × `side` holding a few
/// shapes, a large one among them, and a text.
fn session(side: f64) -> (Session, NodeId) {
    let mut session = Session::new(SessionConfig::default(), Box::new(SequentialHost::new()));
    let artboard = session
        .dispatch(Command::NewDocument {
            name: "Poster".to_owned(),
            page_name: "Page 1".to_owned(),
            artboard_name: "Artboard".to_owned(),
            artboard_size: [side, side],
            background: Some(Paint::Solid(Color::WHITE)),
        })
        .unwrap()
        .created[0];
    let shapes = [
        (0.1, ShapeGeometry::Ellipse, 0.8),
        (
            0.3,
            ShapeGeometry::Rectangle {
                corner_radii: [24.0; 4],
            },
            0.2,
        ),
        (0.6, ShapeGeometry::Ellipse, 0.3),
    ];
    for (at, geometry, extent) in shapes {
        session
            .dispatch(Command::InsertNode {
                node: node(
                    "Shape",
                    side * at,
                    side * at,
                    NodeKind::Shape(
                        ShapeData::new(geometry, Size::new(side * extent, side * extent))
                            .with_fill(Some(Paint::Solid(Color::new(0.2, 0.4, 0.8, 0.7)))),
                    ),
                ),
                parent: ParentRef::Node(artboard),
                index: None,
            })
            .unwrap();
    }
    session
        .dispatch(Command::InsertNode {
            node: node(
                "Text",
                side * 0.05,
                side * 0.05,
                NodeKind::Text(TextData::new(
                    "Export",
                    TextStyle::new("Inter").with_size(side / 20.0),
                )),
            ),
            parent: ParentRef::Node(artboard),
            index: None,
        })
        .unwrap();
    session.attach_renderer(
        Renderer::headless(AdapterPreference::Software, RendererConfig::default())
            .expect("no software adapter; install Lavapipe"),
    );
    session.drain_events();
    (session, artboard)
}

fn png(artboard: NodeId, scale: f64) -> ExportRequest {
    ExportRequest {
        target: ExportTarget::Artboard { id: artboard },
        scale,
        format: "chromavel.export.png".to_owned(),
        options: BTreeMap::new(),
    }
}

#[test]
#[ignore = "needs Lavapipe; release only; run by just test-golden"]
fn t16_a_16_mp_export_holds_at_most_two_outputs_and_keeps_nothing() {
    // TR-5: at most two copies of the output, beside the file and one tile.
    let (mut session, artboard) = session(4_096.0);
    let mut host = LocalHost::default();
    // Fonts load once, so that the measured export holds only its own allocations.
    host.run_export(&mut session, png(artboard, 0.5)).unwrap();
    session.drain_events();

    let output = 4_096 * 4_096 * 4;
    let tile = 2_048 * 2_048 * 4;
    let before = CURRENT.load(Ordering::Relaxed);
    PEAK.store(before, Ordering::Relaxed);
    let exported = host.run_export(&mut session, png(artboard, 1.0)).unwrap();
    let peak = PEAK.load(Ordering::Relaxed) - before;
    let file = exported.bytes.len();
    eprintln!(
        "16 Mpx PNG export: peak {} MiB above the start, file {} KiB",
        peak / MIB,
        file / 1024
    );
    assert_eq!(exported.size, [4_096, 4_096]);
    assert!(
        peak <= 2 * output + file + tile,
        "peak {peak} above {}",
        2 * output + file + tile
    );
    drop(exported);
    session.drain_events();
    // What stays is the renderer's content and scratch memory, reused by the next
    // frame or export, not the output: a second export keeps no more.
    let kept = CURRENT.load(Ordering::Relaxed).saturating_sub(before);
    host.run_export(&mut session, png(artboard, 1.0)).unwrap();
    session.drain_events();
    let kept_again = CURRENT.load(Ordering::Relaxed).saturating_sub(before);
    eprintln!(
        "kept after the answer: {} MiB, after another export: {} MiB",
        kept / MIB,
        kept_again / MIB
    );
    assert!(kept < output, "{} MiB kept after the answer", kept / MIB);
    assert!(
        kept_again <= kept + MIB,
        "{} MiB kept after a second export",
        kept_again / MIB
    );
}
