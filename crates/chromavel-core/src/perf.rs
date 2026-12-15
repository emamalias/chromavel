//! Performance test T-7 (SPEC-ENG-001 TR-4): a full bounds pass on a
//! 10,000-node document within 5 ms. The budget applies to release builds, so
//! the test is ignored in debug builds; `just test-rust` runs it in release.

use std::time::{Duration, Instant};

use crate::bounds::NoTextExtents;
use crate::document::Document;
use crate::geometry::{Affine, Size};
use crate::id::{NodeId, SequentialIds};
use crate::node::{ArtboardData, GroupData, Node, NodeKind, ParentRef, ShapeData, ShapeGeometry};
use crate::paint::{Color, Paint, Stroke};

/// 20 artboards × 10 groups × 49 shapes: 10,020 nodes, three levels deep,
/// with rotated groups and stroked shapes.
fn ten_thousand_nodes() -> Document {
    let mut ids = SequentialIds::new();
    let mut doc = Document::new(&mut ids, "Perf", "Page 1");
    let page = doc.pages()[0];
    for a in 0..20u32 {
        let artboard = NodeId::generate(&mut ids);
        doc.push_node(
            Node::new(
                artboard,
                ParentRef::Page(page),
                "Artboard",
                NodeKind::Artboard(
                    ArtboardData::new(Size::new(1080.0, 1080.0)).with_clip_content(a % 2 == 0),
                ),
            )
            .with_transform(Affine::translate((f64::from(a) * 1200.0, 0.0))),
        );
        for g in 0..10u32 {
            let group = NodeId::generate(&mut ids);
            doc.push_node(
                Node::new(
                    group,
                    ParentRef::Node(artboard),
                    "Group",
                    NodeKind::Group(GroupData::new()),
                )
                .with_transform(
                    Affine::translate((f64::from(g) * 100.0, 50.0)) * Affine::rotate(0.1),
                ),
            );
            for s in 0..49u32 {
                let geometry = match s % 3 {
                    0 => ShapeGeometry::Rectangle {
                        corner_radii: [4.0; 4],
                    },
                    1 => ShapeGeometry::Ellipse,
                    _ => ShapeGeometry::Star {
                        points: 5,
                        inner_ratio: 0.5,
                    },
                };
                let shape = ShapeData::new(geometry, Size::new(40.0, 30.0))
                    .with_stroke(Some(Stroke::new(Paint::Solid(Color::BLACK), 2.0)));
                doc.push_node(
                    Node::new(
                        NodeId::generate(&mut ids),
                        ParentRef::Node(group),
                        "Shape",
                        NodeKind::Shape(shape),
                    )
                    .with_transform(Affine::translate((f64::from(s) * 10.0, f64::from(s) * 5.0))),
                );
            }
        }
    }
    doc
}

#[test]
#[cfg_attr(debug_assertions, ignore = "the budget applies to release builds")]
fn t7_full_bounds_pass_on_10000_nodes_within_5_ms() {
    let doc = ten_thousand_nodes();
    assert_eq!(doc.node_count(), 10_020);
    assert_eq!(doc.validate(), Ok(()));
    let all: Vec<NodeId> = doc
        .pages()
        .iter()
        .flat_map(|&page| doc.children(ParentRef::Page(page)).to_vec())
        .flat_map(|top| std::iter::once(top).chain(doc.descendants(top)))
        .collect();
    assert_eq!(all.len(), doc.node_count());

    // Best of five passes, to keep scheduler noise out of the measurement.
    let mut best = Duration::MAX;
    for _ in 0..5 {
        let start = Instant::now();
        let bounded = all
            .iter()
            .filter(|&&id| doc.visual_bounds(id, &NoTextExtents).is_some())
            .count();
        best = best.min(start.elapsed());
        assert_eq!(bounded, all.len());
    }
    println!("full bounds pass on {} nodes: {best:?}", all.len());
    assert!(
        best < Duration::from_millis(5),
        "full bounds pass took {best:?}"
    );
}
