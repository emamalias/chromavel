//! Performance tests: T-7 of SPEC-ENG-001 (TR-4), a full bounds pass on a
//! 10,000-node document within 5 ms; T-11 of SPEC-ENG-002 (TR-1, TR-2), a
//! transaction moving 1,000 nodes, and its undo, each within 2 ms; T-14 of
//! SPEC-ENG-005 (TR-1), a point query on a 1,000-node document within 0.5 ms. The budgets
//! apply to release builds, so the tests are ignored in debug builds;
//! `just test-rust` runs them in release.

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

#[test]
#[cfg_attr(debug_assertions, ignore = "the budget applies to release builds")]
fn t11_moving_1000_nodes_and_undoing_within_2_ms() {
    use crate::history::{History, Selections};
    use crate::id::{ActorId, SessionId, TransactionId};
    use crate::op::Op;
    use crate::patch::PropPatch;
    use crate::transaction::{ApplyMode, Label, Origin, OriginKind, Transaction};

    let mut ids = SequentialIds::new();
    let mut doc = Document::new(&mut ids, "Perf", "Page 1");
    let page = ParentRef::Page(doc.pages()[0]);
    let shapes: Vec<NodeId> = (0..1000)
        .map(|_| {
            let id = NodeId::generate(&mut ids);
            doc.push_node(Node::new(
                id,
                page,
                "Shape",
                NodeKind::Shape(ShapeData::new(
                    ShapeGeometry::Ellipse,
                    Size::new(10.0, 10.0),
                )),
            ));
            id
        })
        .collect();
    let mut history = History::<Vec<NodeId>>::new();

    let mut best_apply = Duration::MAX;
    let mut best_undo = Duration::MAX;
    for round in 0..5u32 {
        let ops = shapes
            .iter()
            .map(|&id| {
                let mut patch = PropPatch::default();
                patch.common.transform = Some(Affine::translate((f64::from(round) + 1.0, 2.0)));
                Op::SetProps { id, patch }
            })
            .collect();
        let tx = Transaction {
            id: TransactionId::generate(&mut ids),
            origin: Origin {
                actor: ActorId::from_raw(1),
                session: SessionId::from_raw(1),
                kind: OriginKind::User,
            },
            base_revision: doc.revision(),
            ops,
            label: Label::new("transform.move"),
            undoable: true,
        };

        let start = Instant::now();
        let applied = doc
            .apply_transaction(&tx, ApplyMode::Strict, &mut ids)
            .expect("valid move");
        best_apply = best_apply.min(start.elapsed());
        let selections = Selections {
            before: shapes.clone(),
            after: shapes.clone(),
        };
        assert_eq!(history.commit(applied, tx, selections).len(), 1000);

        let start = Instant::now();
        let undone = history.undo(&mut doc, &mut ids).expect("one step");
        best_undo = best_undo.min(start.elapsed());
        assert_eq!(undone.changes.len(), 1000);
    }
    println!("moving 1,000 nodes: apply {best_apply:?}, undo {best_undo:?}");
    assert!(
        best_apply < Duration::from_millis(2),
        "apply took {best_apply:?}"
    );
    assert!(
        best_undo < Duration::from_millis(2),
        "undo took {best_undo:?}"
    );
}

#[test]
#[cfg_attr(debug_assertions, ignore = "the budget applies to release builds")]
fn t14_point_query_on_1000_nodes_within_half_a_millisecond() {
    use crate::geometry::Point;
    use crate::hit::{HitOptions, HitScope};

    // 2 artboards × 10 rotated groups × 49 overlapping stroked shapes: 1,002 nodes.
    let mut ids = SequentialIds::new();
    let mut doc = Document::new(&mut ids, "Perf", "Page 1");
    let page = doc.pages()[0];
    for a in 0..2u32 {
        let artboard = NodeId::generate(&mut ids);
        doc.push_node(
            Node::new(
                artboard,
                ParentRef::Page(page),
                "Artboard",
                NodeKind::Artboard(ArtboardData::new(Size::new(1080.0, 1080.0))),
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
                    Affine::translate((f64::from(g) * 10.0, 50.0)) * Affine::rotate(0.1),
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
                let shape = ShapeData::new(geometry, Size::new(200.0, 150.0))
                    .with_stroke(Some(Stroke::new(Paint::Solid(Color::BLACK), 2.0)));
                doc.push_node(
                    Node::new(
                        NodeId::generate(&mut ids),
                        ParentRef::Node(group),
                        "Shape",
                        NodeKind::Shape(shape),
                    )
                    .with_transform(Affine::translate((f64::from(s) * 2.0, f64::from(s)))),
                );
            }
        }
    }
    assert_eq!(doc.node_count(), 1002);
    assert_eq!(doc.validate(), Ok(()));

    // A point inside most of the shapes of the first artboard: the worst case,
    // where every shape passes the bounds check and its outline is tested.
    let point = Point::new(150.0, 150.0);
    let options = HitOptions::new(4.0, HitScope::Deep);
    let mut best = Duration::MAX;
    let mut hits = 0;
    for _ in 0..20 {
        let start = Instant::now();
        hits = doc.hit_point(page, point, options, &NoTextExtents).len();
        best = best.min(start.elapsed());
    }
    println!("point query on 1,002 nodes, {hits} hits: {best:?}");
    assert!(
        hits > 100,
        "only {hits} hits; the query should be the worst case"
    );
    assert!(
        best < Duration::from_micros(500),
        "point query took {best:?}"
    );
}
