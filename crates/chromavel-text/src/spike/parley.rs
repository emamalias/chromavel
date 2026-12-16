//! Parley 0.14 with Fontique, system fonts off (ADR-010's proposal).

use std::sync::Arc;

use parley::fontique::{
    Blob, Collection, CollectionOptions, FallbackKey, GenericFamily, Script, SourceCache,
};
use parley::{
    Affinity, Alignment, AlignmentOptions, Cursor, FontContext, FontFamily, FontWeight, Layout,
    LayoutContext, OverflowWrap, PositionedLayoutItem, Selection, StyleProperty,
};

use super::{Candidate, FontFile, Geometry, HASH_START, PRIMARY_FAMILY, Role, Summary};

/// Parley over the corpus fonts.
pub struct Parley {
    fonts: FontContext,
    layouts: LayoutContext<()>,
}

impl Parley {
    /// Registers `fonts`: the primary family by name, fallbacks per script, emoji as
    /// the emoji generic family.
    #[must_use]
    pub fn new(fonts: &[FontFile]) -> Self {
        let mut collection = Collection::new(CollectionOptions {
            shared: false,
            system_fonts: false,
        });
        for font in fonts {
            let registered =
                collection.register_fonts(Blob::new(Arc::new(font.bytes.clone())), None);
            let families = registered.iter().map(|(family, _)| *family);
            match font.role {
                Role::Primary => {}
                Role::Script(script) => {
                    collection.append_fallbacks(
                        FallbackKey::new(Script::parse(script).unwrap_or(Script::UNKNOWN), None),
                        families,
                    );
                }
                Role::Emoji => {
                    collection.append_generic_families(GenericFamily::Emoji, families);
                }
            }
        }
        Self {
            fonts: FontContext {
                collection,
                source_cache: SourceCache::default(),
            },
            layouts: LayoutContext::new(),
        }
    }

    fn build(&mut self, text: &str, size: f32, weight: f32, width: Option<f32>) -> Layout<()> {
        let mut builder = self
            .layouts
            .ranged_builder(&mut self.fonts, text, 1.0, false);
        builder.push_default(StyleProperty::FontFamily(FontFamily::named(PRIMARY_FAMILY)));
        builder.push_default(StyleProperty::FontSize(size));
        builder.push_default(StyleProperty::FontWeight(FontWeight::new(weight)));
        builder.push_default(StyleProperty::OverflowWrap(OverflowWrap::Anywhere));
        let mut layout = builder.build(text);
        layout.break_all_lines(width);
        layout.set_alignment(Alignment::Start, AlignmentOptions::default());
        layout
    }
}

impl Candidate for Parley {
    fn layout(&mut self, text: &str, size: f32, weight: f32, width: Option<f32>) -> Summary {
        let layout = self.build(text, size, weight, width);
        let mut summary = Summary {
            lines: layout.len(),
            width: layout.width(),
            height: layout.height(),
            hash: HASH_START,
            ..Summary::default()
        };
        for (index, line) in layout.lines().enumerate() {
            for item in line.items() {
                let PositionedLayoutItem::GlyphRun(run) = item else {
                    continue;
                };
                for glyph in run.positioned_glyphs() {
                    summary.glyphs += 1;
                    summary.notdef += usize::from(glyph.id == 0);
                    super::hash_glyph(&mut summary.hash, index, glyph.id, glyph.x, glyph.y);
                }
                if run.run().is_rtl() {
                    let offsets: Vec<usize> = run
                        .run()
                        .visual_clusters()
                        .map(|cluster| cluster.text_range().start)
                        .collect();
                    let ok = super::decreasing(&offsets);
                    summary.rtl_reordered = Some(summary.rtl_reordered.unwrap_or(true) && ok);
                }
            }
        }
        summary
    }

    fn geometry(&mut self, text: &str, size: f32) -> Geometry {
        let layout = self.build(text, size, 400.0, None);
        let mut offsets = super::cluster_starts(text);
        offsets.push(text.len());
        let mut geometry = Geometry::default();
        for &offset in &offsets {
            let caret = Cursor::from_byte_index(&layout, offset, Affinity::Downstream)
                .geometry(&layout, 1.0);
            #[expect(clippy::cast_possible_truncation, reason = "layout units are f32")]
            let x = caret.x0 as f32;
            geometry.carets.push(x);
            let y = size / 2.0;
            geometry
                .hits
                .push(Cursor::from_point(&layout, x + 0.5, y).index());
        }
        let selection = Selection::new(
            Cursor::from_byte_index(&layout, 0, Affinity::Downstream),
            Cursor::from_byte_index(&layout, text.len(), Affinity::Upstream),
        );
        #[expect(clippy::cast_possible_truncation, reason = "layout units are f32")]
        for (rect, _) in selection.geometry(&layout) {
            geometry.selection.push([
                rect.x0 as f32,
                rect.y0 as f32,
                rect.x1 as f32,
                rect.y1 as f32,
            ]);
        }
        geometry
    }
}
