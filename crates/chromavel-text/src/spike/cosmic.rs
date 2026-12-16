//! `cosmic-text` 0.19 with its own font database, system fonts off (OQ-03's
//! alternative).

use cosmic_text::fontdb::Database;
use cosmic_text::{
    Affinity, Attrs, Buffer, Cursor, Fallback, Family, FontSystem, Metrics, Shaping, Weight, Wrap,
};
use unicode_script::Script;

use super::{Candidate, FontFile, Geometry, HASH_START, PRIMARY_FAMILY, Summary};

/// Family names of the corpus fallbacks, as the fonts name themselves.
struct CorpusFallback;

impl Fallback for CorpusFallback {
    fn common_fallback(&self) -> &[&'static str] {
        &["Noto Emoji"]
    }

    fn forbidden_fallback(&self) -> &[&'static str] {
        &[]
    }

    fn script_fallback(&self, script: Script, _locale: &str) -> &[&'static str] {
        match script {
            Script::Arabic => &["Noto Sans Arabic"],
            Script::Hebrew => &["Noto Sans Hebrew"],
            Script::Devanagari => &["Noto Sans Devanagari"],
            Script::Han => &["Noto Sans SC"],
            _ => &[],
        }
    }
}

/// Records whether the right-to-left glyphs in `rtl` are in visual order, then clears
/// it.
fn check_rtl(summary: &mut Summary, rtl: &mut Vec<(f32, usize)>) {
    if rtl.is_empty() {
        return;
    }
    rtl.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut offsets: Vec<usize> = rtl.iter().map(|&(_, start)| start).collect();
    offsets.dedup();
    let ok = super::decreasing(&offsets);
    summary.rtl_reordered = Some(summary.rtl_reordered.unwrap_or(true) && ok);
    rtl.clear();
}

/// `cosmic-text` over the corpus fonts.
pub struct CosmicText {
    fonts: FontSystem,
}

impl CosmicText {
    /// Loads `fonts` into a database of their own.
    #[must_use]
    pub fn new(fonts: &[FontFile]) -> Self {
        let mut db = Database::new();
        for font in fonts {
            db.load_font_data(font.bytes.clone());
        }
        Self {
            fonts: FontSystem::new_with_locale_and_db_and_fallback(
                "en-US".to_owned(),
                db,
                CorpusFallback,
            ),
        }
    }

    fn build(&mut self, text: &str, size: f32, weight: f32, width: Option<f32>) -> Buffer {
        // No default line height from the font: the caller chooses one (FR-8 wants the
        // font's own line metrics).
        let mut buffer = Buffer::new(&mut self.fonts, Metrics::new(size, size * 1.2));
        buffer.set_wrap(Wrap::WordOrGlyph);
        buffer.set_size(width, None);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "weights are 100 – 900"
        )]
        let attrs = Attrs::new()
            .family(Family::Name(PRIMARY_FAMILY))
            .weight(Weight(weight as u16));
        buffer.set_text(text, &attrs, Shaping::Advanced, None);
        buffer.shape_until_scroll(&mut self.fonts, false);
        buffer
    }
}

impl Candidate for CosmicText {
    fn layout(&mut self, text: &str, size: f32, weight: f32, width: Option<f32>) -> Summary {
        let buffer = self.build(text, size, weight, width);
        let mut summary = Summary {
            hash: HASH_START,
            ..Summary::default()
        };
        for (index, run) in buffer.layout_runs().enumerate() {
            summary.lines += 1;
            summary.width = summary.width.max(run.line_w);
            summary.height = summary.height.max(run.line_top + run.line_height);
            // Glyphs of right-to-left runs by x, left to right, with their text offsets.
            let mut rtl: Vec<(f32, usize)> = Vec::new();
            for glyph in run.glyphs {
                summary.glyphs += 1;
                summary.notdef += usize::from(glyph.glyph_id == 0);
                super::hash_glyph(
                    &mut summary.hash,
                    index,
                    u32::from(glyph.glyph_id),
                    glyph.x + glyph.x_offset,
                    run.line_y + glyph.y_offset,
                );
                if glyph.level.is_rtl() {
                    rtl.push((glyph.x, glyph.start));
                } else {
                    check_rtl(&mut summary, &mut rtl);
                }
            }
            check_rtl(&mut summary, &mut rtl);
        }
        summary
    }

    fn geometry(&mut self, text: &str, size: f32) -> Geometry {
        let buffer = self.build(text, size, 400.0, None);
        let mut offsets = super::cluster_starts(text);
        offsets.push(text.len());
        let mut geometry = Geometry::default();
        for &offset in &offsets {
            let cursor = Cursor::new_with_affinity(0, offset, Affinity::After);
            let x = buffer.cursor_position(&cursor).map_or(f32::NAN, |(x, _)| x);
            geometry.carets.push(x);
            geometry.hits.push(
                buffer
                    .hit(x + 0.5, size / 2.0)
                    .map_or(usize::MAX, |cursor| cursor.index),
            );
        }
        let start = Cursor::new(0, 0);
        let end = Cursor::new(0, text.len());
        for run in buffer.layout_runs() {
            for (x0, width) in run.highlight(start, end) {
                geometry.selection.push([
                    x0,
                    run.line_top,
                    x0 + width,
                    run.line_top + run.line_height,
                ]);
            }
        }
        geometry
    }
}
