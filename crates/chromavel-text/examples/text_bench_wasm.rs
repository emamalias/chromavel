//! The OQ-03 text-stack benchmark as a WebAssembly module (T-0050), run in Node by
//! `text_bench_wasm.mjs`, which hands over the fonts; the host supplies `env.now` in
//! milliseconds.
#![allow(
    unsafe_code,
    reason = "raw WebAssembly exports and imports, no bindings"
)]

#[path = "text_bench/common.rs"]
#[allow(dead_code, reason = "the names are the JavaScript runner's")]
mod common;

use std::cell::RefCell;

use chromavel_text::spike::{self, FontFile};

#[link(wasm_import_module = "env")]
unsafe extern "C" {
    fn now() -> f64;
}

thread_local! {
    static FONTS: RefCell<Vec<FontFile>> = const { RefCell::new(Vec::new()) };
}

/// A buffer of `len` bytes for the host to write a font into.
#[unsafe(no_mangle)]
pub extern "C" fn alloc(len: usize) -> *mut u8 {
    let mut buffer = vec![0u8; len];
    let ptr = buffer.as_mut_ptr();
    std::mem::forget(buffer);
    ptr
}

/// Takes the `len` bytes at `ptr`, from [`alloc`], as file `index` of `FONT_FILES`.
///
/// # Safety
///
/// `ptr` and `len` come from one [`alloc`] call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn add_font(ptr: *mut u8, len: usize, index: usize) {
    // SAFETY: the buffer was allocated by `alloc` with this length.
    let bytes = unsafe { Vec::from_raw_parts(ptr, len, len) };
    FONTS.with(|fonts| {
        fonts.borrow_mut().push(FontFile {
            bytes,
            role: spike::FONT_FILES[index].1,
        });
    });
}

/// Median milliseconds of scenario `scenario` on candidate `candidate` over `runs`
/// runs after three warm-up runs.
#[unsafe(no_mangle)]
pub extern "C" fn bench(candidate: usize, scenario: usize, runs: u32) -> f64 {
    FONTS.with(|fonts| {
        let mut candidate = spike::candidate(candidate, &fonts.borrow());
        let paragraphs = [spike::paragraph(false), spike::paragraph(true)];
        let mut times = Vec::new();
        let mut checksum = 0;
        for run in 0..runs + 3 {
            // SAFETY: an import without arguments or memory access.
            let start = unsafe { now() };
            checksum += common::run(candidate.as_mut(), scenario, &paragraphs);
            if run >= 3 {
                // SAFETY: as above.
                times.push(unsafe { now() } - start);
            }
        }
        std::hint::black_box(checksum);
        times.sort_by(f64::total_cmp);
        times.get(times.len() / 2).copied().unwrap_or(f64::NAN)
    })
}

/// The position hash of corpus sample `sample` on candidate `candidate`, to compare
/// with the native build (SPEC-TYP-001 TR-3).
#[unsafe(no_mangle)]
pub extern "C" fn hash(candidate: usize, sample: usize) -> u64 {
    FONTS.with(|fonts| {
        let mut candidate = spike::candidate(candidate, &fonts.borrow());
        common::summary(candidate.as_mut(), &spike::CORPUS[sample]).hash
    })
}
