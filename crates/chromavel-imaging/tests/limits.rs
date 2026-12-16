//! SPEC-AST-001 T-4: header limits reject oversized declarations before any
//! pixel buffer is allocated. Alone in its binary, so the counting allocator
//! sees only this test.

mod common;

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

use chromavel_imaging::{ImageError, Limits, decode, probe};
use common::{jpeg_patched_to, png_declaring};

struct Counting;

static LARGEST: AtomicUsize = AtomicUsize::new(0);

// SAFETY: forwards to the system allocator; only records the largest request.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        LARGEST.fetch_max(layout.size(), Ordering::Relaxed);
        // SAFETY: same layout, as the caller guarantees.
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: allocated above with this layout.
        unsafe { System.dealloc(ptr, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        LARGEST.fetch_max(new_size, Ordering::Relaxed);
        // SAFETY: as the caller guarantees.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

#[test]
fn t4_header_limits_reject_oversized_declarations_without_allocating() {
    let bombs = [
        png_declaring(100_000, 100_000),
        png_declaring(30_001, 1),
        png_declaring(20_000, 20_000),
        jpeg_patched_to(60_000, 60_000),
        jpeg_patched_to(20_000, 20_000),
    ];
    let limits = Limits::default();
    for bomb in &bombs {
        LARGEST.store(0, Ordering::Relaxed);
        let probed = probe(bomb, &limits);
        assert!(matches!(probed, Err(ImageError::TooLarge(_))), "{probed:?}");
        let decoded = decode(bomb, 8_192, &limits);
        assert!(
            matches!(decoded, Err(ImageError::TooLarge(_))),
            "{decoded:?}"
        );
        let largest = LARGEST.load(Ordering::Relaxed);
        assert!(largest < 1 << 20, "allocated {largest} bytes");
    }
    // The file-size limit is checked first.
    let small = Limits {
        max_file_bytes: 10,
        ..Limits::default()
    };
    assert!(matches!(
        probe(&bombs[0], &small),
        Err(ImageError::TooLarge(_))
    ));
}
