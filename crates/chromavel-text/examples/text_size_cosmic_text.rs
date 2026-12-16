//! Size probe of the OQ-03 benchmark (T-0050): a WebAssembly module that lays a line
//! out with `cosmic-text`, wraps it, places a caret and reads every glyph's outline
//! with the Skrifa it re-exports.
#![allow(unsafe_code, reason = "raw WebAssembly exports")]

use cosmic_text::fontdb::Database;
use cosmic_text::skrifa::instance::{LocationRef, Size};
use cosmic_text::skrifa::outline::{DrawSettings, OutlinePen};
use cosmic_text::skrifa::{FontRef, GlyphId, MetadataProvider};
use cosmic_text::{
    Align, Attrs, Buffer, Cursor, FontSystem, Metrics, PlatformFallback, Shaping, Wrap,
};

/// A buffer of `len` bytes for the host.
#[unsafe(no_mangle)]
pub extern "C" fn alloc(len: usize) -> *mut u8 {
    let mut buffer = vec![0u8; len];
    let ptr = buffer.as_mut_ptr();
    std::mem::forget(buffer);
    ptr
}

struct Count(u32);

impl OutlinePen for Count {
    fn move_to(&mut self, _x: f32, _y: f32) {
        self.0 += 1;
    }
    fn line_to(&mut self, _x: f32, _y: f32) {
        self.0 += 1;
    }
    fn quad_to(&mut self, _cx0: f32, _cy0: f32, _x: f32, _y: f32) {
        self.0 += 1;
    }
    fn curve_to(&mut self, _cx0: f32, _cy0: f32, _cx1: f32, _cy1: f32, _x: f32, _y: f32) {
        self.0 += 1;
    }
    fn close(&mut self) {}
}

/// Lays text out in the font at `ptr`; returns the outline point count.
///
/// # Safety
///
/// `ptr` and `len` come from one [`alloc`] call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn run(ptr: *mut u8, len: usize) -> u32 {
    // SAFETY: the buffer was allocated by `alloc` with this length.
    let bytes = unsafe { Vec::from_raw_parts(ptr, len, len) };
    let mut db = Database::new();
    db.load_font_data(bytes.clone());
    let mut fonts =
        FontSystem::new_with_locale_and_db_and_fallback("en-US".into(), db, PlatformFallback);
    let text = std::hint::black_box("Hello, שלום, مرحبا");
    let mut buffer = Buffer::new(&mut fonts, Metrics::new(32.0, 40.0));
    buffer.set_wrap(Wrap::WordOrGlyph);
    buffer.set_size(Some(100.0), None);
    buffer.set_text(text, &Attrs::new(), Shaping::Advanced, Some(Align::Center));
    buffer.shape_until_scroll(&mut fonts, false);
    let caret = buffer
        .cursor_position(&Cursor::new(0, 3))
        .map_or(0.0, |(x, _)| x);
    let mut pen = Count(u32::from(caret > 0.0));
    let Ok(font_ref) = FontRef::new(&bytes) else {
        return 0;
    };
    let outlines = font_ref.outline_glyphs();
    for run in buffer.layout_runs() {
        for glyph in run.glyphs {
            if let Some(outline) = outlines.get(GlyphId::new(u32::from(glyph.glyph_id))) {
                let settings = DrawSettings::unhinted(Size::new(32.0), LocationRef::default());
                let _ = outline.draw(settings, &mut pen);
            }
        }
    }
    pen.0
}
