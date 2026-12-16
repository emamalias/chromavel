//! SPEC-TYP-001 T-11: the layout cache (TR-2) and the 5,000-character layout time
//! (TR-1); the glyph outlines of FR-13 and the extents of section 5; T-12: fuzzing.

use std::time::{Duration, Instant};

use chromavel_core::{
    ActorId, Affine, ApplyMode, Color, Label, Node, Op, Origin, OriginKind, Paint, ParentRef,
    SequentialIds, SessionId, TextAlign, TextStyle, Transaction, TransactionId,
};
use kurbo::Shape;
use proptest::prelude::*;

use super::*;
use crate::bundled::bundled;
use crate::layout::Affinity;

fn read(file: &str) -> Arc<Vec<u8>> {
    let path = format!("{}/../../assets/fonts/{file}", env!("CARGO_MANIFEST_DIR"));
    Arc::new(std::fs::read(&path).unwrap())
}

fn register(typesetter: &Typesetter, file: &str) {
    typesetter
        .register(read(file), FontSource::Bundled(bundled(file).unwrap()))
        .unwrap();
}

fn inter() -> Typesetter {
    let typesetter = Typesetter::default();
    register(&typesetter, "Inter-Variable.ttf");
    typesetter
}

fn text(content: &str) -> TextData {
    TextData::new(content, TextStyle::new("Inter"))
}

fn id(n: u128) -> NodeId {
    NodeId::from_raw(n)
}

#[test]
fn t11_unchanged_inputs_hit_the_cache() {
    let typesetter = inter();
    let a = text("Hello");
    let first = typesetter.layout(id(1), &a);
    let again = typesetter.layout(id(1), &a);
    assert!(Rc::ptr_eq(&first, &again));
    assert_eq!(typesetter.layouts_computed(), 1);
    // Another node's change leaves this one cached.
    typesetter.layout(id(2), &text("Other"));
    typesetter.layout(id(2), &text("Other, edited"));
    assert!(Rc::ptr_eq(&first, &typesetter.layout(id(1), &a)));
    assert_eq!(typesetter.layouts_computed(), 3);
    // The fill does not change the layout.
    let red = TextData::new(
        "Hello",
        TextStyle::new("Inter").with_fill(Paint::Solid(Color::new(1.0, 0.0, 0.0, 1.0))),
    );
    assert!(Rc::ptr_eq(&first, &typesetter.layout(id(1), &red)));
}

#[test]
fn t11_every_input_recomputes() {
    let typesetter = inter();
    let base = text("Hello world");
    typesetter.layout(id(1), &base);
    let changes = [
        text("Hello world!"),
        TextData::new("Hello world", TextStyle::new("Source Serif 4")),
        TextData::new("Hello world", TextStyle::new("Inter").with_weight(700)),
        TextData::new("Hello world", TextStyle::new("Inter").with_italic(true)),
        TextData::new("Hello world", TextStyle::new("Inter").with_size(12.0)),
        base.clone()
            .with_box_mode(TextBoxMode::FixedWidth { width: 40.0 }),
        base.clone().with_align(TextAlign::Center),
    ];
    for (n, changed) in changes.iter().enumerate() {
        let before = typesetter.layouts_computed();
        typesetter.layout(id(1), changed);
        assert_eq!(typesetter.layouts_computed(), before + 1, "change {n}");
    }
}

#[test]
fn t11_registering_a_font_recomputes() {
    let typesetter = inter();
    let arabic = text("Hello مرحبا");
    let before = typesetter.layout(id(1), &arabic);
    assert!(!before.missing.is_empty());
    assert_eq!(
        typesetter
            .take_wanted()
            .iter()
            .map(|font| font.file)
            .collect::<Vec<_>>(),
        ["NotoSansArabic-Variable.ttf"]
    );
    assert!(typesetter.take_wanted().is_empty());
    register(&typesetter, "NotoSansArabic-Variable.ttf");
    let after = typesetter.layout(id(1), &arabic);
    assert!(!Rc::ptr_eq(&before, &after));
    assert!(after.missing.is_empty());
}

#[test]
#[cfg_attr(debug_assertions, ignore = "the budget applies to release builds")]
fn t11_five_thousand_characters_lay_out_in_time() {
    let typesetter = inter();
    let words = "The quick brown fox jumps over the lazy dog, again and again. ";
    let content: String = words.chars().cycle().take(5_000).collect();
    let data = text(&content).with_box_mode(TextBoxMode::FixedWidth { width: 600.0 });
    // Warm the font caches, as an editor is after its first paragraph.
    typesetter.layout(id(1), &text("warm"));
    let mut best = Duration::MAX;
    for n in 0..5 {
        let start = Instant::now();
        let laid_out = typesetter.layout(id(10 + n), &data);
        best = best.min(start.elapsed());
        assert!(laid_out.lines.len() > 10);
    }
    // TR-1 is 20 ms in WebAssembly on the reference laptop; native is faster (ADR-010).
    assert!(best < Duration::from_millis(20), "{best:?}");
}

#[test]
fn outlines_cover_the_glyphs_and_are_cached() {
    let typesetter = inter();
    let data = text("Hg");
    let laid_out = typesetter.layout(id(1), &data);
    let outline = typesetter.outline(id(1), &data);
    assert!(Rc::ptr_eq(&outline, &typesetter.outline(id(1), &data)));
    let bounds = outline.bounding_box();
    // Ink starts near the origin, rises above the baseline and descends below it.
    let baseline = laid_out.lines[0].baseline;
    assert!(bounds.x0 >= 0.0 && bounds.x0 < 5.0, "{bounds:?}");
    assert!(
        bounds.y0 < baseline - 20.0 && bounds.y1 > baseline + 4.0,
        "{bounds:?}"
    );
    assert!(bounds.x1 <= laid_out.size.width + 1.0);
}

#[test]
fn variable_weights_draw_heavier_outlines() {
    let typesetter = inter();
    let area = |weight: u16| {
        let data = TextData::new("I", TextStyle::new("Inter").with_weight(weight));
        typesetter
            .outline(id(u128::from(weight)), &data)
            .area()
            .abs()
    };
    assert!(area(900) > area(100) * 2.0);
}

#[test]
fn missing_glyphs_draw_as_hollow_boxes() {
    let typesetter = inter();
    let data = text("\u{0915}");
    let laid_out = typesetter.layout(id(1), &data);
    assert_eq!(laid_out.missing.len(), 1);
    let cell = laid_out.missing[0];
    let outline = typesetter.outline(id(1), &data);
    let edge = Point::new(cell.x0 + cell.width() * 0.13, cell.center().y);
    assert!(outline.winding(edge) != 0);
    assert_eq!(outline.winding(cell.center()), 0);
}

#[test]
fn extents_give_text_nodes_their_laid_out_size() {
    let typesetter = inter();
    let mut ids = SequentialIds::default();
    let mut document = Document::new(&mut ids, "Test", "Page 1");
    let page = document.pages()[0];
    let node = NodeId::generate(&mut ids);
    let data = text("Size");
    let tx = Transaction {
        id: TransactionId::generate(&mut ids),
        origin: Origin {
            actor: ActorId::from_raw(1),
            session: SessionId::from_raw(2),
            kind: OriginKind::User,
        },
        base_revision: document.revision(),
        ops: vec![Op::InsertSubtree {
            nodes: vec![
                Node::new(
                    node,
                    ParentRef::Page(page),
                    "Text",
                    NodeKind::Text(data.clone()),
                )
                .with_transform(Affine::translate((10.0, 20.0))),
            ],
            root: node,
            parent: ParentRef::Page(page),
            index: 0,
        }],
        label: Label::new("test.insert"),
        undoable: true,
    };
    document
        .apply_transaction(&tx, ApplyMode::Strict, &mut ids)
        .unwrap();
    let size = typesetter.layout(node, &data).size;
    let bounds = document
        .visual_bounds(node, &typesetter.extents(&document))
        .unwrap();
    assert!((bounds.width() - size.width).abs() < 1e-9);
    assert!((bounds.x0 - 10.0).abs() < 1e-9);
    // A node no longer in the document loses its layout.
    typesetter.retain(&document);
    assert_eq!(typesetter.inner.borrow().entries.len(), 1);
    typesetter.retain(&Document::new(&mut ids, "Empty", "Page 1"));
    assert_eq!(typesetter.inner.borrow().entries.len(), 0);
}

/// Pieces random text is built from: every bundled script, combining marks, emoji
/// sequences, bidirectional controls, line breaks, unassigned and private-use code points.
const PIECES: [&str; 24] = [
    "a",
    "W",
    " ",
    "  ",
    "\n",
    "\r\n",
    "\t",
    "fi",
    "ffl",
    "é",
    "e\u{301}\u{308}",
    "مرحبا",
    "ل",
    "\u{64B}",
    "שלום",
    "\u{5B4}",
    "नमस्ते",
    "\u{94D}",
    "你好",
    "。",
    "👨‍👩‍👧",
    "🇩🇪",
    "\u{202E}\u{2067}\u{200D}\u{FE0F}",
    "\u{1F700}\u{E000}\u{10FFFD}",
];

fn every_bundled_font() -> Typesetter {
    let typesetter = Typesetter::default();
    for font in &crate::BUNDLED_FONTS {
        register(&typesetter, font.file);
    }
    typesetter
}

fn arbitrary_text() -> impl Strategy<Value = TextData> {
    let content = prop::collection::vec(
        prop_oneof![
            3 => prop::sample::select(PIECES.as_slice()).prop_map(str::to_owned),
            1 => any::<char>().prop_map(String::from),
        ],
        0..40,
    )
    .prop_map(|pieces| pieces.concat());
    let family = prop::sample::select(
        [
            "Inter",
            "Source Serif 4",
            "JetBrains Mono",
            "Noto Sans Arabic",
            "Missing",
        ]
        .as_slice(),
    );
    let mode = prop_oneof![
        Just(TextBoxMode::AutoWidth),
        prop_oneof![1e-6f64..2.0, 2.0f64..800.0, Just(1e6)]
            .prop_map(|width| TextBoxMode::FixedWidth { width }),
    ];
    let align = prop::sample::select(
        [
            TextAlign::Start,
            TextAlign::Center,
            TextAlign::End,
            TextAlign::Justify,
        ]
        .as_slice(),
    );
    (
        content,
        family,
        100u16..=900,
        any::<bool>(),
        1.0f64..400.0,
        mode,
        align,
    )
        .prop_map(|(content, family, weight, italic, size, mode, align)| {
            let style = TextStyle::new(family)
                .with_weight(weight)
                .with_italic(italic)
                .with_size(size);
            TextData::new(content, style)
                .with_box_mode(mode)
                .with_align(align)
        })
}

/// Every query a layout answers, at every offset and at points in and around it.
fn exercise(layout: &TextLayout, points: &[(f64, f64)]) {
    let len = layout.content().len();
    for offset in 0..=len + 1 {
        let _ = layout.caret_rect(offset, Affinity::Downstream);
        let _ = layout.caret_rect(offset, Affinity::Upstream);
        let _ = layout.selection_rects(0..offset);
        let _ = layout.selection_rects(offset..len + 1);
    }
    for &(x, y) in points {
        let point = kurbo::Point::new(
            x * (layout.size.width + 20.0) - 10.0,
            y * (layout.size.height + 20.0) - 10.0,
        );
        let (offset, _) = layout.offset_at(point);
        assert!(offset <= len && layout.content().is_char_boundary(offset));
    }
}

/// Fuzz cases: `CHROMAVEL_PROPTEST_CASES`, default 64 (`just test-rust` runs 20,000 in
/// release).
fn cases() -> u32 {
    std::env::var("CHROMAVEL_PROPTEST_CASES")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(64)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(cases()))]

    /// T-12, TR-4: random text, sizes and widths, on every bundled font, lay out, outline
    /// and answer geometry queries without panicking, with finite sizes.
    #[test]
    fn t12_random_text_and_widths_never_panic(
        texts in prop::collection::vec(arbitrary_text(), 1..4),
        points in prop::collection::vec((-0.5f64..1.5, -0.5f64..1.5), 4),
    ) {
        let typesetter = every_bundled_font();
        for (n, text) in texts.iter().enumerate() {
            let layout = typesetter.layout(id(n as u128 + 1), text);
            prop_assert!(layout.size.width.is_finite() && layout.size.height.is_finite());
            prop_assert!(!layout.lines.is_empty());
            exercise(&layout, &points);
            let outline = typesetter.outline(id(n as u128 + 1), text);
            prop_assert!(outline.elements().iter().all(|el| el
                .end_point()
                .is_none_or(|p| p.x.is_finite() && p.y.is_finite())));
        }
    }

    /// T-12, TR-4: a font with bytes flipped that still registers lays out and outlines
    /// without panicking, alone and beside the bundled fallback fonts.
    #[test]
    fn t12_damaged_fonts_lay_out_and_outline_without_panicking(
        file in prop::sample::select(
            ["Inter-Variable.ttf", "NotoSansHebrew-Variable.ttf", "NotoSansSC-Regular.otf"].as_slice(),
        ),
        flips in prop::collection::vec((any::<prop::sample::Index>(), any::<u8>()), 1..64),
        with_fallbacks in any::<bool>(),
        text in arbitrary_text(),
    ) {
        let typesetter = if with_fallbacks { every_bundled_font() } else { Typesetter::default() };
        let mut damaged = (*read(file)).clone();
        let len = damaged.len();
        for (at, value) in flips {
            damaged[at.index(len)] = value;
        }
        let Ok(faces) = typesetter.register(Arc::new(damaged), FontSource::Registered) else {
            return Ok(());
        };
        for (n, face) in faces.iter().enumerate() {
            let style = text.style();
            let text = TextData::new(
                text.content(),
                TextStyle::new(face.family.clone())
                    .with_weight(style.weight())
                    .with_italic(style.italic())
                    .with_size(style.size()),
            )
            .with_box_mode(text.box_mode());
            let layout = typesetter.layout(id(n as u128 + 1), &text);
            exercise(&layout, &[(0.5, 0.5), (-0.2, 1.2)]);
            let _ = typesetter.outline(id(n as u128 + 1), &text);
        }
    }
}
