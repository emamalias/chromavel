//! SPEC-TYP-001 T-11: the layout cache (TR-2) and the 5,000-character layout time
//! (TR-1); the glyph outlines of FR-13 and the extents of section 5.

use std::time::{Duration, Instant};

use chromavel_core::{
    ActorId, Affine, ApplyMode, Color, Label, Node, Op, Origin, OriginKind, Paint, ParentRef,
    SequentialIds, SessionId, TextAlign, TextStyle, Transaction, TransactionId,
};
use kurbo::Shape;

use super::*;
use crate::bundled::bundled;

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
