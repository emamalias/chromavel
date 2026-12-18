//! Text layout (SPEC-TYP-001 FR-3 – FR-12): one text node's content shaped, broken into
//! lines and aligned by Parley, and exposed through this crate's own types.

use std::ops::Range;

use chromavel_core::{Point, Rect, Size, TextAlign, TextBoxMode, TextData};
use parley::fontique::Blob;
use parley::{
    Alignment, AlignmentOptions, Cursor, FontFamily, FontStyle, FontWeight, Layout, OverflowWrap,
    PositionedLayoutItem, Selection, StyleProperty,
};
use unicode_script::UnicodeScript;
use unicode_segmentation::UnicodeSegmentation;

use crate::bundled::{
    BUNDLED_FONTS, BundledFont, DEFAULT_FAMILY, bundled_fallback, bundled_family,
};
use crate::error::TextError;
use crate::registry::{FontFaceInfo, FontRegistry};

/// Which side of a cluster boundary a caret belongs to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Affinity {
    /// With the character after the offset.
    #[default]
    Downstream,
    /// With the character before the offset.
    Upstream,
}

impl Affinity {
    fn to_parley(self) -> parley::Affinity {
        match self {
            Self::Downstream => parley::Affinity::Downstream,
            Self::Upstream => parley::Affinity::Upstream,
        }
    }

    fn from_parley(affinity: parley::Affinity) -> Self {
        match affinity {
            parley::Affinity::Downstream => Self::Downstream,
            parley::Affinity::Upstream => Self::Upstream,
        }
    }
}

/// A font file and the face in it, as a glyph run uses it.
#[derive(Clone)]
pub struct FontHandle {
    data: Blob<u8>,
    index: u32,
}

impl FontHandle {
    /// The font file's bytes.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        self.data.data()
    }

    /// Index of the face in the file.
    #[must_use]
    pub fn index(&self) -> u32 {
        self.index
    }

    /// Identifies the file's bytes within this process, for caches.
    #[must_use]
    pub fn id(&self) -> u64 {
        self.data.id()
    }
}

impl std::fmt::Debug for FontHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FontHandle")
            .field("id", &self.id())
            .field("index", &self.index)
            .finish()
    }
}

/// One positioned glyph.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PositionedGlyph {
    /// Glyph ID in the run's font.
    pub id: u32,
    /// Pen position: x of the origin, in local units.
    pub x: f32,
    /// y of the baseline, in local units.
    pub y: f32,
}

/// Glyphs drawn with one font at one size and variation.
#[derive(Clone, Debug)]
pub struct GlyphRun {
    /// The font.
    pub font: FontHandle,
    /// Font size in local units.
    pub size: f32,
    /// Normalized variation coordinates (F2Dot14 bits), for variable fonts.
    pub coords: Vec<i16>,
    /// The glyphs; a glyph no font covers is in [`TextLayout::missing`] instead.
    pub glyphs: Vec<PositionedGlyph>,
}

/// Metrics of one line, in local units from the top of the text box.
#[derive(Clone, Debug, PartialEq)]
pub struct LineMetrics {
    /// y of the baseline.
    pub baseline: f64,
    /// Distance from the baseline up to the top of the line's content.
    pub ascent: f64,
    /// Distance from the baseline down to the bottom of the line's content.
    pub descent: f64,
    /// Top of the line box.
    pub top: f64,
    /// Bottom of the line box.
    pub bottom: f64,
    /// Left and right of the line's content after alignment.
    pub left: f64,
    /// See `left`.
    pub right: f64,
    /// The text the line holds, in UTF-8 bytes.
    pub range: Range<usize>,
    /// Whether the paragraph is right-to-left.
    pub rtl: bool,
}

/// A difference between what the style asked for and what is drawn (FR-9 – FR-11).
#[derive(Clone, Debug, PartialEq)]
pub enum Substitution {
    /// The family is not registered and not bundled; the default family is used.
    MissingFamily {
        /// The requested family, as the document keeps it.
        requested: String,
        /// The family used instead.
        used: String,
    },
    /// The family has no face with the requested weight or style; the nearest is used,
    /// without synthesis.
    FaceFallback {
        /// The family.
        family: String,
        /// Requested weight.
        weight: u16,
        /// Requested italic.
        italic: bool,
        /// The nearest weight the family has.
        used_weight: u16,
        /// Whether an italic face is used.
        used_italic: bool,
    },
    /// Characters no registered font covers, drawn as boxes.
    MissingGlyphs {
        /// How many.
        count: usize,
    },
}

/// One text node laid out.
pub struct TextLayout {
    /// The content box: the widest line and the height for auto-width text, the box
    /// width and the height for fixed-width text.
    pub size: Size,
    /// Lines, top to bottom.
    pub lines: Vec<LineMetrics>,
    /// Glyph runs.
    pub runs: Vec<GlyphRun>,
    /// Boxes for characters no registered font covers (FR-10).
    pub missing: Vec<Rect>,
    /// What was substituted.
    pub substitutions: Vec<Substitution>,
    /// Bundled files that would improve the layout once registered (FR-2, FR-10).
    pub wanted: Vec<&'static BundledFont>,
    content: String,
    inner: Layout<()>,
}

impl std::fmt::Debug for TextLayout {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TextLayout")
            .field("size", &self.size)
            .field("lines", &self.lines)
            .field("runs", &self.runs.len())
            .field("missing", &self.missing)
            .field("substitutions", &self.substitutions)
            .finish_non_exhaustive()
    }
}

fn rect(bounds: parley::BoundingBox) -> Rect {
    Rect::new(bounds.x0, bounds.y0, bounds.x1, bounds.y1)
}

#[expect(clippy::cast_possible_truncation, reason = "layout works in f32")]
fn narrow(value: f64) -> f32 {
    value as f32
}

/// Checks that `offset` is a grapheme boundary of `content` (TR-6): the start of a
/// user-perceived character, or the end of the text.
///
/// # Errors
///
/// [`TextError::InvalidOffset`] otherwise.
pub fn check_offset(content: &str, offset: usize) -> Result<(), TextError> {
    let ok = offset == content.len()
        || content
            .grapheme_indices(true)
            .any(|(start, _)| start == offset);
    if ok {
        Ok(())
    } else {
        Err(TextError::InvalidOffset {
            offset,
            len: content.len(),
        })
    }
}

impl TextLayout {
    fn check(&self, offset: usize) -> Result<(), TextError> {
        check_offset(&self.content, offset)
    }

    /// The caret at `offset`, a thin rectangle as tall as its line (FR-12).
    ///
    /// # Errors
    ///
    /// [`TextError::InvalidOffset`] unless `offset` is a grapheme boundary.
    pub fn caret_rect(&self, offset: usize, affinity: Affinity) -> Result<Rect, TextError> {
        self.check(offset)?;
        let cursor = Cursor::from_byte_index(&self.inner, offset, affinity.to_parley());
        Ok(rect(cursor.geometry(&self.inner, 1.0)))
    }

    /// The text offset nearest to `point` (FR-12).
    #[must_use]
    pub fn offset_at(&self, point: Point) -> (usize, Affinity) {
        let cursor = Cursor::from_point(&self.inner, narrow(point.x), narrow(point.y));
        (cursor.index(), Affinity::from_parley(cursor.affinity()))
    }

    /// Rectangles covering `range`, one or more per line (FR-12).
    ///
    /// # Errors
    ///
    /// [`TextError::InvalidOffset`] unless both ends are grapheme boundaries.
    pub fn selection_rects(&self, range: Range<usize>) -> Result<Vec<Rect>, TextError> {
        self.check(range.start)?;
        self.check(range.end)?;
        let selection = Selection::new(
            Cursor::from_byte_index(&self.inner, range.start, parley::Affinity::Downstream),
            Cursor::from_byte_index(&self.inner, range.end, parley::Affinity::Upstream),
        );
        Ok(selection
            .geometry(&self.inner)
            .into_iter()
            .map(|(bounds, _)| rect(bounds))
            .collect())
    }

    /// The index of the visual line holding `offset`: the last line starting
    /// at or before it (SPEC-TYP-002 FR-13, FR-15, FR-17). 0 for an empty layout.
    #[must_use]
    pub fn line_of(&self, offset: usize) -> usize {
        self.lines
            .iter()
            .rposition(|line| line.range.start <= offset)
            .unwrap_or(0)
    }

    /// The text laid out.
    #[must_use]
    pub fn content(&self) -> &str {
        &self.content
    }
}

/// The family to lay `requested` out in, what to report, and what to ask for.
fn resolve_family(
    registry: &FontRegistry,
    requested: &str,
    italic: bool,
    substitutions: &mut Vec<Substitution>,
    wanted: &mut Vec<&'static BundledFont>,
) -> String {
    if registry.has_family(requested) {
        // A registered family may still lack the bundled face in the requested style
        // (Inter's italic file after its upright one): ask for it, and lay out with the
        // nearest face meanwhile.
        for font in bundled_family(requested).filter(|font| font.italic == italic) {
            if !registry.has_bundled(font.file) && !wanted.contains(&font) {
                wanted.push(font);
            }
        }
        return requested.to_owned();
    }
    let mut bundled: Vec<&'static BundledFont> = bundled_family(requested).collect();
    if bundled.is_empty() {
        substitutions.push(Substitution::MissingFamily {
            requested: requested.to_owned(),
            used: DEFAULT_FAMILY.to_owned(),
        });
        bundled = bundled_family(DEFAULT_FAMILY).collect();
        if registry.has_family(DEFAULT_FAMILY) {
            return DEFAULT_FAMILY.to_owned();
        }
    }
    // A bundled family arrives later: ask for the face in the requested style, or all.
    let matching: Vec<&'static BundledFont> = bundled
        .iter()
        .copied()
        .filter(|font| font.italic == italic)
        .collect();
    for font in if matching.is_empty() {
        bundled
    } else {
        matching
    } {
        if !registry.has_bundled(font.file) && !wanted.contains(&font) {
            wanted.push(font);
        }
    }
    bundled_family(requested)
        .next()
        .map_or(DEFAULT_FAMILY, |font| font.family)
        .to_owned()
}

/// The face the family offers nearest to `weight` and `italic`, if it is not exact
/// (FR-9): the requested style when the family has it, then the nearest weight.
fn face_fallback(
    faces: &[&FontFaceInfo],
    family: &str,
    weight: u16,
    italic: bool,
) -> Option<Substitution> {
    if faces.is_empty() {
        return None;
    }
    let has_style = faces.iter().any(|face| face.italic == italic);
    let candidates: Vec<&&FontFaceInfo> = faces
        .iter()
        .filter(|face| !has_style || face.italic == italic)
        .collect();
    let used_weight = candidates
        .iter()
        .map(|face| weight.clamp(face.weight.0, face.weight.1))
        .min_by_key(|&used| used.abs_diff(weight))
        .unwrap_or(weight);
    (!has_style || used_weight != weight).then(|| Substitution::FaceFallback {
        family: family.to_owned(),
        weight,
        italic,
        used_weight,
        used_italic: if has_style { italic } else { !italic },
    })
}

/// Lays `text` out with the fonts of `registry` (FR-3 – FR-12): a pure function of
/// its inputs and the registry's fonts.
pub fn layout(registry: &mut FontRegistry, text: &TextData) -> TextLayout {
    let style = text.style();
    let content = text.content();
    let mut substitutions = Vec::new();
    let mut wanted = Vec::new();
    let family = resolve_family(
        registry,
        style.family(),
        style.italic(),
        &mut substitutions,
        &mut wanted,
    );
    let faces: Vec<&FontFaceInfo> = registry
        .faces()
        .iter()
        .filter(|face| face.family.eq_ignore_ascii_case(&family))
        .collect();
    if let Some(fallback) = face_fallback(&faces, &family, style.weight(), style.italic()) {
        substitutions.push(fallback);
    }
    let size = narrow(style.size());
    let registered: Vec<&'static str> = BUNDLED_FONTS
        .iter()
        .filter(|font| registry.has_bundled(font.file))
        .map(|font| font.file)
        .collect();

    // Parley has no tab stops: a tab is laid out as one space, which keeps every byte
    // offset (KL-24).
    let shaped = content.replace('\t', " ");
    let (fonts, layouts) = registry.contexts();
    let mut builder = layouts.ranged_builder(fonts, &shaped, 1.0, false);
    builder.push_default(StyleProperty::FontFamily(FontFamily::named(&family)));
    builder.push_default(StyleProperty::FontSize(size));
    builder.push_default(StyleProperty::FontWeight(FontWeight::new(f32::from(
        style.weight(),
    ))));
    builder.push_default(StyleProperty::FontStyle(if style.italic() {
        FontStyle::Italic
    } else {
        FontStyle::Normal
    }));
    // A word longer than the box breaks inside the word (FR-6).
    builder.push_default(StyleProperty::OverflowWrap(OverflowWrap::Anywhere));
    let mut inner: Layout<()> = builder.build(&shaped);
    let width = match text.box_mode() {
        TextBoxMode::AutoWidth => None,
        TextBoxMode::FixedWidth { width } => Some(narrow(width)),
    };
    let alignment = match text.align() {
        TextAlign::Start => Alignment::Start,
        TextAlign::Center => Alignment::Center,
        TextAlign::End => Alignment::End,
        TextAlign::Justify => Alignment::Justify,
    };
    // Alignment applies at line breaking.
    inner.set_alignment(alignment, AlignmentOptions::default());
    inner.break_all_lines(width);

    let limit = f64::from(size) * 4.0;
    let mut lines = Vec::new();
    let mut runs = Vec::new();
    let mut missing = Vec::new();
    let mut missing_count = 0;
    for line in inner.lines() {
        let m = line.metrics();
        let baseline = f64::from(m.baseline);
        lines.push(LineMetrics {
            baseline,
            ascent: (baseline - f64::from(m.content_block_min_coord)).clamp(0.0, limit),
            descent: (f64::from(m.content_block_max_coord) - baseline).clamp(0.0, limit),
            top: f64::from(m.block_min_coord),
            bottom: f64::from(m.block_max_coord),
            left: f64::from(m.offset + m.indent),
            right: f64::from(m.offset + m.indent + m.advance - m.hanging_advance),
            range: line.text_range(),
            rtl: inner.is_rtl(),
        });
        for item in line.items() {
            let PositionedLayoutItem::GlyphRun(glyph_run) = item else {
                continue;
            };
            let run = glyph_run.run();
            let font = run.font();
            let cap = run
                .font_metrics()
                .cap_height
                .unwrap_or(0.7 * run.font_size());
            let mut glyphs = Vec::new();
            for glyph in glyph_run.positioned_glyphs() {
                if glyph.id == 0 {
                    missing.push(Rect::new(
                        f64::from(glyph.x),
                        f64::from(glyph.y - cap),
                        f64::from(glyph.x + glyph.advance),
                        f64::from(glyph.y),
                    ));
                } else {
                    glyphs.push(PositionedGlyph {
                        id: glyph.id,
                        x: glyph.x,
                        y: glyph.y,
                    });
                }
            }
            for cluster in run.clusters() {
                if !cluster.glyphs().any(|glyph| glyph.id == 0) {
                    continue;
                }
                missing_count += 1;
                let script = if cluster.is_emoji() {
                    None
                } else {
                    content
                        .get(cluster.text_range())
                        .and_then(|text| text.chars().next())
                        .map(|c| c.script().short_name())
                };
                let fallback = match script {
                    Some("Zyyy" | "Zinh" | "Zzzz") => None,
                    script => bundled_fallback(script),
                };
                if let Some(font) = fallback
                    && !registered.contains(&font.file)
                    && !wanted.contains(&font)
                {
                    wanted.push(font);
                }
            }
            runs.push(GlyphRun {
                font: FontHandle {
                    data: font.data.clone(),
                    index: font.index,
                },
                size: run.font_size(),
                coords: run
                    .normalized_coords()
                    .iter()
                    .map(|coord| coord.to_bits())
                    .collect(),
                glyphs,
            });
        }
    }
    if missing_count > 0 {
        substitutions.push(Substitution::MissingGlyphs {
            count: missing_count,
        });
    }
    let height = f64::from(inner.height());
    let size = match text.box_mode() {
        TextBoxMode::AutoWidth => Size::new(f64::from(inner.width()), height),
        TextBoxMode::FixedWidth { width } => Size::new(width, height),
    };
    TextLayout {
        size,
        lines,
        runs,
        missing,
        substitutions,
        wanted,
        content: content.to_owned(),
        inner,
    }
}

#[cfg(test)]
mod tests;
