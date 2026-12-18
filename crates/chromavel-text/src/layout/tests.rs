//! SPEC-TYP-001 T-2 – T-5: line breaking, alignment, face matching and fallback, and
//! caret, hit and selection geometry.

use std::sync::Arc;

use chromavel_core::{Color, Paint, TextStyle};

use super::*;
use crate::bundled::bundled;
use crate::registry::FontSource;

fn registry(files: &[&str]) -> FontRegistry {
    let mut registry = FontRegistry::default();
    for file in files {
        let path = format!("{}/../../assets/fonts/{file}", env!("CARGO_MANIFEST_DIR"));
        let bytes = Arc::new(std::fs::read(&path).unwrap());
        registry
            .register(bytes, FontSource::Bundled(bundled(file).unwrap()))
            .unwrap();
    }
    registry
}

fn inter() -> FontRegistry {
    registry(&["Inter-Variable.ttf", "Inter-Italic-Variable.ttf"])
}

fn text(content: &str) -> TextData {
    TextData::new(content, TextStyle::new("Inter"))
}

fn fixed(content: &str, width: f64) -> TextData {
    text(content).with_box_mode(TextBoxMode::FixedWidth { width })
}

/// The text of each line, without trailing whitespace and line breaks.
fn line_texts(layout: &TextLayout) -> Vec<&str> {
    layout
        .lines
        .iter()
        .map(|line| layout.content()[line.range.clone()].trim_end())
        .collect()
}

const EPS: f64 = 0.01;

#[test]
fn t2_auto_width_breaks_only_at_explicit_breaks() {
    let mut r = inter();
    let long = "A sentence that is far longer than any box would be wide";
    let one = layout(&mut r, &text(long));
    assert_eq!(one.lines.len(), 1);
    let breaks = layout(&mut r, &text("one\ntwo\n\nfour\n"));
    assert_eq!(line_texts(&breaks), ["one", "two", "", "four", ""]);
    // Width is the widest line; height the sum of the lines (FR-4).
    let widest = breaks.lines.iter().map(|l| l.right).fold(0.0, f64::max);
    assert!((breaks.size.width - widest).abs() < EPS);
    assert!((breaks.size.height - breaks.lines[4].bottom).abs() < EPS);
}

#[test]
fn t2_fixed_width_wraps_at_spaces_and_hyphens() {
    let mut r = inter();
    let l = layout(
        &mut r,
        &fixed("The quick brown fox jumps over the lazy dog", 200.0),
    );
    assert!(l.lines.len() > 1);
    assert_eq!(l.size.width, 200.0);
    for line in &l.lines {
        assert!(line.right - line.left <= 200.0 + EPS, "{line:?}");
    }
    // Words stay whole.
    let joined = line_texts(&l).join(" ");
    assert_eq!(joined, "The quick brown fox jumps over the lazy dog");
    let hyphen = layout(&mut r, &fixed("well-known state-of-the-art", 130.0));
    assert!(line_texts(&hyphen).iter().any(|line| line.ends_with('-')));
}

#[test]
fn t2_a_word_longer_than_the_box_breaks_inside_the_word() {
    let mut r = inter();
    let l = layout(&mut r, &fixed("Supercalifragilisticexpialidocious", 120.0));
    assert!(l.lines.len() > 1);
    for line in &l.lines {
        assert!(line.right - line.left <= 120.0 + EPS);
    }
    assert_eq!(
        line_texts(&l).concat(),
        "Supercalifragilisticexpialidocious"
    );
}

#[test]
fn t2_a_box_narrower_than_a_glyph_holds_one_cluster_per_line() {
    let mut r = inter();
    let l = layout(&mut r, &fixed("abc", 1.0));
    assert_eq!(line_texts(&l), ["a", "b", "c"]);
}

#[test]
fn t2_cjk_breaks_between_ideographs() {
    let mut r = registry(&["Inter-Variable.ttf", "NotoSansSC-Regular.otf"]);
    let l = layout(&mut r, &fixed("你好世界。这是一个中文排版测试。", 100.0));
    assert!(l.lines.len() > 2);
    for line in &l.lines {
        assert!(line.right - line.left <= 100.0 + EPS);
    }
    assert!(l.missing.is_empty());
}

#[test]
fn t2_edge_cases_empty_whitespace_trailing_break_tab() {
    let mut r = inter();
    let empty = layout(&mut r, &text(""));
    assert_eq!(empty.lines.len(), 1);
    assert!(empty.size.height > 30.0);
    assert!(empty.caret_rect(0, Affinity::Downstream).is_ok());
    let spaces = layout(&mut r, &text("   "));
    assert_eq!(spaces.lines.len(), 1);
    let trailing = layout(&mut r, &text("x\n"));
    assert_eq!(trailing.lines.len(), 2);
    // A tab is laid out as a space (KL-24): no missing-glyph box.
    let tab = layout(&mut r, &text("a\tb"));
    assert!(tab.missing.is_empty());
    assert!(tab.substitutions.is_empty());
    assert_eq!(tab.content(), "a\tb");
}

#[test]
fn t3_alignment_positions_lines_in_the_box() {
    let mut r = inter();
    let content = "Short\nA much longer line here";
    let place = |r: &mut FontRegistry, align| {
        let l = layout(r, &fixed(content, 400.0).with_align(align));
        (l.lines[0].left, l.lines[0].right)
    };
    let (start_l, start_r) = place(&mut r, TextAlign::Start);
    let (end_l, end_r) = place(&mut r, TextAlign::End);
    let (center_l, center_r) = place(&mut r, TextAlign::Center);
    assert!(start_l.abs() < EPS);
    assert!((end_r - 400.0).abs() < EPS);
    assert!(((center_l + center_r) / 2.0 - 200.0).abs() < EPS);
    assert!((start_r - start_l - (end_r - end_l)).abs() < EPS);
    // Auto-width text aligns within its widest line.
    let auto = layout(&mut r, &text(content).with_align(TextAlign::End));
    assert!((auto.lines[0].right - auto.size.width).abs() < EPS);
}

#[test]
fn t3_justify_fills_all_but_the_last_line() {
    let mut r = inter();
    let content = "Justified text stretches every line to both edges except the last one";
    let justified = layout(
        &mut r,
        &fixed(content, 300.0).with_align(TextAlign::Justify),
    );
    let start = layout(&mut r, &fixed(content, 300.0));
    assert!(justified.lines.len() > 2);
    assert_eq!(justified.lines.len(), start.lines.len());
    // The x of the last glyph on each line's baseline.
    let last_x = |l: &TextLayout, line: usize| {
        let baseline = l.lines[line].baseline;
        l.runs
            .iter()
            .flat_map(|run| &run.glyphs)
            .filter(|g| (f64::from(g.y) - baseline).abs() < EPS)
            .map(|g| f64::from(g.x))
            .fold(f64::MIN, f64::max)
    };
    let last = justified.lines.len() - 1;
    for line in 0..last {
        assert!(
            last_x(&justified, line) > last_x(&start, line) + 1.0,
            "line {line}"
        );
    }
    // The last line is start-aligned.
    assert!((last_x(&justified, last) - last_x(&start, last)).abs() < EPS);
}

#[test]
fn t3_right_to_left_paragraphs_start_at_the_right() {
    let mut r = registry(&["Inter-Variable.ttf", "NotoSansHebrew-Variable.ttf"]);
    let content = "שלום עולם";
    let start = layout(&mut r, &fixed(content, 400.0));
    assert!(start.lines[0].rtl);
    assert!((start.lines[0].right - 400.0).abs() < EPS);
    let end = layout(&mut r, &fixed(content, 400.0).with_align(TextAlign::End));
    assert!(end.lines[0].left.abs() < EPS);
}

#[test]
fn t4_weight_and_style_fallback_without_synthesis() {
    // Source Serif 4 has no italic file; 200 – 900 upright.
    let mut r = registry(&["Inter-Variable.ttf", "SourceSerif4-Variable.ttf"]);
    let style = TextStyle::new("Source Serif 4")
        .with_italic(true)
        .with_weight(100);
    let l = layout(&mut r, &TextData::new("Serif", style));
    assert_eq!(
        l.substitutions,
        [Substitution::FaceFallback {
            family: "Source Serif 4".to_owned(),
            weight: 100,
            italic: true,
            used_weight: 200,
            used_italic: false,
        }]
    );
    // Inside the variable range nothing is substituted.
    let ok = layout(
        &mut r,
        &TextData::new("Serif", TextStyle::new("Source Serif 4").with_weight(650)),
    );
    assert!(ok.substitutions.is_empty());
    // Weight changes the advance through the variable axis.
    let regular = layout(&mut r, &text("Weight")).size.width;
    let bold = layout(
        &mut r,
        &TextData::new("Weight", TextStyle::new("Inter").with_weight(700)),
    )
    .size
    .width;
    assert!(bold > regular + 1.0);
}

#[test]
fn t4_missing_family_uses_the_default_and_is_reported() {
    let mut r = inter();
    let style = TextStyle::new("Helvetica Neue").with_fill(Paint::Solid(Color::BLACK));
    let l = layout(&mut r, &TextData::new("Hello", style));
    assert_eq!(
        l.substitutions,
        [Substitution::MissingFamily {
            requested: "Helvetica Neue".to_owned(),
            used: "Inter".to_owned(),
        }]
    );
    assert!(l.missing.is_empty());
    assert!(l.wanted.is_empty());
}

#[test]
fn t4_a_bundled_family_not_yet_registered_is_wanted_not_missing() {
    let mut r = inter();
    let l = layout(
        &mut r,
        &TextData::new("code", TextStyle::new("JetBrains Mono")),
    );
    assert!(
        l.substitutions
            .iter()
            .all(|s| !matches!(s, Substitution::MissingFamily { .. }))
    );
    assert_eq!(
        l.wanted.iter().map(|f| f.file).collect::<Vec<_>>(),
        ["JetBrainsMono-Variable.ttf"]
    );
    // An empty registry asks for the default family's upright file.
    let mut empty = FontRegistry::default();
    let l = layout(&mut empty, &text("x"));
    assert_eq!(
        l.wanted.iter().map(|f| f.file).collect::<Vec<_>>(),
        ["Inter-Variable.ttf"]
    );
}

#[test]
fn t4_a_registered_family_still_wants_its_bundled_face_in_the_requested_style() {
    // The upright file arrived first: italic text asks for the italic file, whatever
    // order the host answers in.
    let mut r = registry(&["Inter-Variable.ttf"]);
    let italic = TextData::new("Italic", TextStyle::new("Inter").with_italic(true));
    let l = layout(&mut r, &italic);
    assert_eq!(
        l.wanted.iter().map(|f| f.file).collect::<Vec<_>>(),
        ["Inter-Italic-Variable.ttf"]
    );
    assert!(layout(&mut r, &text("Upright")).wanted.is_empty());
    let l = layout(&mut inter(), &italic);
    assert!(l.wanted.is_empty());
    assert!(l.substitutions.is_empty(), "{:?}", l.substitutions);
}

#[test]
fn t4_uncovered_characters_are_boxes_and_want_their_bundled_fallback() {
    let mut r = inter();
    let l = layout(&mut r, &text("ab مرحبا 👋 ✓"));
    assert!(!l.missing.is_empty());
    let wanted: Vec<&str> = l.wanted.iter().map(|f| f.file).collect();
    assert!(
        wanted.contains(&"NotoSansArabic-Variable.ttf"),
        "{wanted:?}"
    );
    assert!(wanted.contains(&"NotoEmoji-Variable.ttf"), "{wanted:?}");
    for b in &l.missing {
        assert!(b.width() > 0.0 && b.height() > 0.0);
    }
    // With the fallbacks registered, Arabic and the emoji are covered.
    let mut full = registry(&[
        "Inter-Variable.ttf",
        "NotoSansArabic-Variable.ttf",
        "NotoEmoji-Variable.ttf",
    ]);
    let l = layout(&mut full, &text("ab مرحبا 👋"));
    assert!(l.missing.is_empty(), "{:?}", l.missing);
    assert!(l.wanted.is_empty());
    assert!(l.substitutions.is_empty());
}

#[test]
fn t5_caret_hit_and_selection_geometry_for_left_to_right_text() {
    let mut r = inter();
    // A ligature ("ffi"), a combining mark and kerning.
    let content = "office cafe\u{0301} AV";
    let l = layout(&mut r, &text(content));
    let starts: Vec<usize> = content
        .grapheme_indices(true)
        .map(|(i, _)| i)
        .chain([content.len()])
        .collect();
    let mut previous = -1.0;
    for &offset in &starts {
        let caret = l.caret_rect(offset, Affinity::Downstream).unwrap();
        assert!(caret.x0 > previous, "carets advance at {offset}");
        assert!(caret.height() > 30.0);
        previous = caret.x0;
        // A point just right of the caret maps back to it.
        if offset < content.len() {
            let (hit, _) = l.offset_at(Point::new(caret.x0 + 0.5, 16.0));
            assert_eq!(hit, offset);
        }
    }
    // Inside the cluster "e" + combining acute: refused (TR-6).
    let inside = content.find('\u{0301}').unwrap();
    assert_eq!(
        l.caret_rect(inside, Affinity::Downstream)
            .unwrap_err()
            .code(),
        "text.invalid_offset"
    );
    assert!(
        l.caret_rect(content.len() + 1, Affinity::Downstream)
            .is_err()
    );
    // Points before and after the text map to its ends.
    assert_eq!(l.offset_at(Point::new(-50.0, 10.0)).0, 0);
    assert_eq!(l.offset_at(Point::new(5000.0, 10.0)).0, content.len());
    // Selection of the whole text: one rectangle across it.
    let all = l.selection_rects(0..content.len()).unwrap();
    assert_eq!(all.len(), 1);
    assert!(all[0].x0.abs() < EPS && (all[0].x1 - l.size.width).abs() < EPS);
    // A two-line selection gives a rectangle per line.
    let two = layout(&mut r, &text("first\nsecond"));
    assert_eq!(two.selection_rects(2..9).unwrap().len(), 2);
    assert!(two.selection_rects(0.."first".len()).is_ok());
}

#[test]
fn line_of_finds_the_visual_line_of_an_offset() {
    let mut r = inter();
    let breaks = layout(&mut r, &text("one\ntwo\n"));
    assert_eq!(breaks.lines.len(), 3);
    assert_eq!(breaks.line_of(0), 0);
    assert_eq!(breaks.line_of(3), 0);
    assert_eq!(breaks.line_of(4), 1);
    assert_eq!(breaks.line_of(8), 2);
    let wrapped = layout(&mut r, &fixed("alpha beta gamma delta", 60.0));
    assert!(wrapped.lines.len() > 1);
    for (index, line) in wrapped.lines.iter().enumerate() {
        assert_eq!(wrapped.line_of(line.range.start), index);
    }
    let empty = layout(&mut r, &text(""));
    assert_eq!(empty.line_of(0), 0);
}
