//! SPEC-AST-001 T-10 (performance) and T-11 (memory) of 24 MP JPEG imports through
//! the session and `LocalHost`, natively. Alone in their binary, so the counting
//! allocator sees only them; slow without optimization, so they are ignored by
//! plain `cargo test` and run in release by `just test-rust`, one at a time.

#![expect(clippy::unwrap_used, reason = "test code: a failure fails the test")]

use std::alloc::{GlobalAlloc, Layout, System};
use std::io::Cursor;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use chromavel_engine::host::LocalHost;
use chromavel_engine::jobs;
use chromavel_engine::protocol::{Command, HostReply, HostRequest, Job, SessionConfig};
use chromavel_engine::session::{SequentialHost, Session};
use chromavel_imaging::Limits;
use image::codecs::jpeg::JpegEncoder;
use image::{ExtendedColorType, ImageEncoder};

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
/// 24 MP, the size of TR-1.
const WIDTH: u32 = 6_000;
const HEIGHT: u32 = 4_000;

/// A 6,000 × 4,000 JPEG of smooth gradients with noise, so that it compresses like a
/// photograph rather than a flat image; `seed` makes each file different.
fn photo(seed: u32) -> Vec<u8> {
    let mut state = seed.wrapping_mul(0x9E37_79B9) | 1;
    let mut rgb = Vec::with_capacity((WIDTH * HEIGHT * 3) as usize);
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            let noise = (state & 0x1F) as u8;
            rgb.push((((x * 255 / WIDTH) & 0xFF) as u8).wrapping_add(noise));
            rgb.push((((y * 255 / HEIGHT) & 0xFF) as u8).wrapping_add(noise));
            rgb.push(((((x + y) / 40) & 0xFF) as u8).wrapping_add(noise));
        }
    }
    let mut out = Cursor::new(Vec::new());
    JpegEncoder::new_with_quality(&mut out, 90)
        .write_image(&rgb, WIDTH, HEIGHT, ExtendedColorType::Rgb8)
        .unwrap();
    out.into_inner()
}

fn session() -> Session {
    let mut session = Session::new(SessionConfig::default(), Box::new(SequentialHost::new()));
    session
        .dispatch(Command::NewDocument {
            name: "Photos".to_owned(),
            page_name: "Page 1".to_owned(),
            artboard_name: "Artboard".to_owned(),
            artboard_size: [1920.0, 1080.0],
            background: None,
        })
        .unwrap();
    session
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

#[test]
#[ignore = "release only; run by just test-rust"]
fn t10_a_24_mp_jpeg_imports_within_the_budget_and_the_engine_thread_stays_free() {
    // TR-1 natively: the import job (hash, probe, decode, orientation,
    // premultiplication, mip chain) within 1.5 s; TR-2: the session's own work for
    // the import (queuing the job, inserting the node) within one frame.
    const JOB_BUDGET: Duration = Duration::from_millis(1_500);
    const FRAME: Duration = Duration::from_millis(16);
    let bytes = photo(1);
    let mut session = session();

    let start = Instant::now();
    assert!(session.submit(1, import(bytes, "photo.jpg")).is_none());
    let (id, request) = session.take_host_requests().remove(0);
    let queued = start.elapsed();

    let mut store = chromavel_engine::assets::MemoryStore::new();
    let job_start = Instant::now();
    let reply = jobs::run(request, &mut store, &Limits::default());
    let job = job_start.elapsed();
    assert!(matches!(reply, HostReply::Imported { .. }));

    let reply_start = Instant::now();
    session.host_reply(id, reply);
    let inserted = reply_start.elapsed();
    let (_, result) = session.take_completed().remove(0);
    assert_eq!(result.unwrap().created.len(), 1);

    eprintln!(
        "T-10: 24 MP JPEG: job {:.0} ms, engine thread {:.2} ms to queue and {:.2} ms to insert",
        job.as_secs_f64() * 1e3,
        queued.as_secs_f64() * 1e3,
        inserted.as_secs_f64() * 1e3,
    );
    assert!(job < JOB_BUDGET, "import job took {job:?}");
    assert!(queued < FRAME, "queuing took {queued:?}");
    assert!(inserted < FRAME, "inserting took {inserted:?}");
}

#[test]
#[ignore = "release only; run by just test-rust"]
fn t11_ten_24_mp_imports_stay_within_nfr_30_and_retain_no_pixels() {
    // NFR-30 (600 MB for the engine's heap) bounds the peak of each import, the job's
    // decode included; after an import only the stored file and the document remain:
    // no decoded pixels (TR-4).
    const PEAK_BUDGET: usize = 600 * MIB;
    const DOCUMENT_SLACK: usize = 4 * MIB;
    let photos: Vec<Vec<u8>> = (0..10).map(photo).collect();
    let stored: usize = photos.iter().map(Vec::len).sum();
    let mut session = session();
    let mut host = LocalHost::default();
    let baseline = CURRENT.load(Ordering::Relaxed);
    let mut peak = 0;
    for (index, bytes) in photos.into_iter().enumerate() {
        let before = CURRENT.load(Ordering::Relaxed);
        PEAK.store(before, Ordering::Relaxed);
        assert!(session.submit(1, import(bytes, "photo.jpg")).is_none());
        host.run(&mut session);
        let (_, result) = session.take_completed().remove(0);
        assert!(result.is_ok(), "import {index}: {result:?}");
        peak = peak.max(PEAK.load(Ordering::Relaxed) - baseline);
    }
    session.drain_events();
    let retained = CURRENT.load(Ordering::Relaxed).saturating_sub(baseline);
    eprintln!(
        "T-11: ten 24 MP imports: peak {} MiB, retained {} MiB ({} MiB of stored files)",
        peak / MIB,
        retained / MIB,
        stored / MIB,
    );
    assert!(peak < PEAK_BUDGET, "peak {} MiB", peak / MIB);
    // One decoded 24 MP image with its mip chain is 128 MiB.
    assert!(
        retained < stored + DOCUMENT_SLACK,
        "retained {} MiB for {} MiB of files",
        retained / MIB,
        stored / MIB
    );
    assert_eq!(session.document().unwrap().assets().len(), 10);

    // A decode job allocates and releases its pixels too.
    let hash = session.document().unwrap().assets().next().unwrap().hash();
    let before = CURRENT.load(Ordering::Relaxed);
    let reply = jobs::run(
        HostRequest::Job {
            job: Job::DecodeImage {
                hash,
                max_dimension: Limits::WORKING_DIMENSION,
            },
        },
        &mut *host.store,
        &host.limits,
    );
    assert!(matches!(reply, HostReply::Decoded { .. }));
    drop(reply);
    assert!(CURRENT.load(Ordering::Relaxed) <= before + MIB);
}
