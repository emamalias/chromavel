//! Size probe of the OQ-03 benchmark (T-0050): a WebAssembly module that takes font
//! bytes and lays nothing out, the baseline the others are measured against.
#![allow(unsafe_code, reason = "raw WebAssembly exports")]

/// A buffer of `len` bytes for the host.
#[unsafe(no_mangle)]
pub extern "C" fn alloc(len: usize) -> *mut u8 {
    let mut buffer = vec![0u8; len];
    let ptr = buffer.as_mut_ptr();
    std::mem::forget(buffer);
    ptr
}

/// Sums the font bytes at `ptr`.
///
/// # Safety
///
/// `ptr` and `len` come from one [`alloc`] call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn run(ptr: *mut u8, len: usize) -> u32 {
    // SAFETY: the buffer was allocated by `alloc` with this length.
    let bytes = unsafe { Vec::from_raw_parts(ptr, len, len) };
    let text = std::hint::black_box("Hello, שלום, مرحبا");
    bytes.iter().map(|&b| u32::from(b)).sum::<u32>() + u32::try_from(text.len()).unwrap_or(0)
}
