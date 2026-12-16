//! Size probe of the OQ-03 benchmark (T-0050): a WebAssembly module that lays a line
//! out with Parley, wraps it, places a caret and reads every glyph's outline with
//! Skrifa.
#![allow(unsafe_code, reason = "raw WebAssembly exports")]

use std::sync::Arc;

use chromavel_text::spike::skrifa::instance::{LocationRef, Size};
use chromavel_text::spike::skrifa::outline::{DrawSettings, OutlinePen};
use chromavel_text::spike::skrifa::{FontRef, GlyphId, MetadataProvider};
use parley::fontique::{Blob, Collection, CollectionOptions, SourceCache};
use parley::{
    Affinity, Alignment, AlignmentOptions, Cursor, FontContext, FontFamily, Layout, LayoutContext,
    PositionedLayoutItem, StyleProperty,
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
    let mut collection = Collection::new(CollectionOptions {
        shared: false,
        system_fonts: false,
    });
    let families = collection.register_fonts(Blob::new(Arc::new(bytes)), None);
    let name = families
        .first()
        .and_then(|(id, _)| collection.family_name(*id).map(str::to_owned))
        .unwrap_or_default();
    let mut fonts = FontContext {
        collection,
        source_cache: SourceCache::default(),
    };
    let mut layouts: LayoutContext<()> = LayoutContext::new();
    let text = std::hint::black_box("Hello, שלום, مرحبا");
    let mut builder = layouts.ranged_builder(&mut fonts, text, 1.0, false);
    builder.push_default(StyleProperty::FontFamily(FontFamily::named(&name)));
    builder.push_default(StyleProperty::FontSize(32.0));
    let mut layout: Layout<()> = builder.build(text);
    layout.break_all_lines(Some(100.0));
    layout.set_alignment(Alignment::Center, AlignmentOptions::default());
    let caret = Cursor::from_byte_index(&layout, 3, Affinity::Downstream).geometry(&layout, 1.0);
    let mut pen = Count(u32::from(caret.x0 > 0.0));
    for line in layout.lines() {
        for item in line.items() {
            let PositionedLayoutItem::GlyphRun(run) = item else {
                continue;
            };
            let font = run.run().font();
            let Ok(font_ref) = FontRef::from_index(font.data.as_ref(), font.index) else {
                continue;
            };
            let outlines = font_ref.outline_glyphs();
            for glyph in run.positioned_glyphs() {
                if let Some(outline) = outlines.get(GlyphId::new(glyph.id)) {
                    let settings = DrawSettings::unhinted(Size::new(32.0), LocationRef::default());
                    let _ = outline.draw(settings, &mut pen);
                }
            }
        }
    }
    pen.0
}
