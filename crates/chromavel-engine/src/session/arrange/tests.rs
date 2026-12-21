//! Alignment and distribution (SPEC-EDT-007 T-1 – T-11).

use chromavel_core::{
    Affine, ApplyMode, ArtboardData, BlendMode, CommonPatch, ExtensionMap, GroupData, Label,
    NodeId, NodeKind, Op, Origin, OriginKind, ParentRef, PropPatch, Rect, ShapeData, ShapeGeometry,
    Size, TextData, TextStyle, Transaction, TransactionId,
};
use proptest::prelude::*;

use super::*;
use crate::protocol::{
    ArrangeState, Command, EngineEvent, InputEvent, NewNode, Query, QueryResult, SelectMode,
    SessionConfig, ViewModelKind, ViewModelPatch,
};
use crate::session::{SequentialHost, Session};

const ALIGNMENTS: [Alignment; 6] = [
    Alignment::Left,
    Alignment::HorizontalCenter,
    Alignment::Right,
    Alignment::Top,
    Alignment::VerticalMiddle,
    Alignment::Bottom,
];

struct Fixture {
    session: Session,
    artboard: NodeId,
}

fn fixture_with(read_only: bool) -> Fixture {
    let config = SessionConfig {
        read_only,
        ..SessionConfig::default()
    };
    let mut session = Session::new(config, Box::new(SequentialHost::new()));
    let artboard = session
        .dispatch(Command::NewDocument {
            name: "Arrange".to_owned(),
            page_name: "Page 1".to_owned(),
            artboard_name: "Artboard".to_owned(),
            artboard_size: [1000.0, 800.0],
            background: None,
        })
        .unwrap()
        .created[0];
    Fixture { session, artboard }
}

fn fixture() -> Fixture {
    fixture_with(false)
}

fn rectangle(size: Size) -> NodeKind {
    NodeKind::Shape(ShapeData::new(
        ShapeGeometry::Rectangle {
            corner_radii: [0.0; 4],
        },
        size,
    ))
}

/// The line of `rect` that `alignment` brings together.
fn line(rect: Rect, alignment: Alignment) -> f64 {
    match alignment {
        Alignment::Left => rect.x0,
        Alignment::HorizontalCenter => (rect.x0 + rect.x1) / 2.0,
        Alignment::Right => rect.x1,
        Alignment::Top => rect.y0,
        Alignment::VerticalMiddle => (rect.y0 + rect.y1) / 2.0,
        Alignment::Bottom => rect.y1,
    }
}

fn horizontal(alignment: Alignment) -> bool {
    matches!(
        alignment,
        Alignment::Left | Alignment::HorizontalCenter | Alignment::Right
    )
}

fn assert_near(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "{actual} != {expected}"
    );
}

impl Fixture {
    fn doc(&self) -> &chromavel_core::Document {
        self.session.document().unwrap()
    }

    fn page(&self) -> chromavel_core::PageId {
        self.doc().pages()[0]
    }

    fn insert(&mut self, parent: ParentRef, kind: NodeKind, transform: Affine) -> NodeId {
        self.session
            .dispatch(Command::InsertNode {
                node: NewNode {
                    name: "Node".to_owned(),
                    transform: transform.as_coeffs(),
                    opacity: 1.0,
                    blend_mode: BlendMode::Normal,
                    visible: true,
                    locked: false,
                    kind,
                    extensions: ExtensionMap::new(),
                },
                parent,
                index: None,
            })
            .unwrap()
            .created[0]
    }

    /// A `w` × `h` rectangle at `(x, y)` on the artboard.
    fn rect(&mut self, x: f64, y: f64, w: f64, h: f64) -> NodeId {
        self.insert(
            ParentRef::Node(self.artboard),
            rectangle(Size::new(w, h)),
            Affine::translate((x, y)),
        )
    }

    fn group(&mut self, ids: Vec<NodeId>) -> NodeId {
        self.session
            .dispatch(Command::Group {
                ids: Some(ids),
                name: "Group".to_owned(),
            })
            .unwrap()
            .created[0]
    }

    fn set(&mut self, id: NodeId, common: CommonPatch) {
        self.session
            .dispatch(Command::SetProps {
                ids: Some(vec![id]),
                patch: PropPatch {
                    common,
                    ..PropPatch::default()
                },
            })
            .unwrap();
    }

    fn lock(&mut self, id: NodeId) {
        self.set(
            id,
            CommonPatch {
                locked: Some(true),
                ..CommonPatch::default()
            },
        );
    }

    fn hide(&mut self, id: NodeId) {
        self.set(
            id,
            CommonPatch {
                visible: Some(false),
                ..CommonPatch::default()
            },
        );
    }

    fn transform(&self, id: NodeId) -> Affine {
        self.doc().node(id).unwrap().transform()
    }

    fn select(&mut self, ids: &[NodeId]) {
        self.session
            .dispatch(Command::Select {
                ids: ids.to_vec(),
                mode: SelectMode::Replace,
            })
            .unwrap();
    }

    fn bounds(&self, id: NodeId) -> Rect {
        let doc = self.doc();
        bounds(doc, id, &self.session.typesetter().extents(doc)).unwrap()
    }

    fn participants(&self, ids: &[NodeId]) -> Result<Participants, EngineError> {
        let doc = self.doc();
        participants(doc, ids, &self.session.typesetter().extents(doc))
    }

    fn align(&mut self, alignment: Alignment) {
        self.session.dispatch(Command::Align { alignment }).unwrap();
    }

    fn distribute(&mut self, axis: DistributeAxis) {
        self.session.dispatch(Command::Distribute { axis }).unwrap();
    }

    fn error(&mut self, command: Command) -> String {
        self.session.dispatch(command).unwrap_err().code
    }

    fn undo_steps(&self) -> usize {
        self.session.history().undo_transactions().count()
    }

    fn undo(&mut self) {
        self.session.dispatch(Command::Undo).unwrap();
    }

    fn arrange(&self) -> ArrangeState {
        match self.session.query(&Query::GetViewModel {
            model: ViewModelKind::Selection,
        }) {
            Ok(QueryResult::ViewModel {
                patch: ViewModelPatch::Selection { state, .. },
            }) => state.arrange,
            other => panic!("unexpected {other:?}"),
        }
    }

    /// A second page with a rectangle on it, through a core transaction,
    /// since no command adds pages yet.
    fn rect_on_second_page(&mut self) -> NodeId {
        let session = &mut self.session;
        let doc = session.document.as_mut().unwrap();
        let other = chromavel_core::PageId::generate(&mut session.ids);
        let tx = Transaction {
            id: TransactionId::generate(&mut session.ids),
            origin: Origin {
                actor: session.actor,
                session: session.id,
                kind: OriginKind::System,
            },
            base_revision: doc.revision(),
            ops: vec![Op::InsertPage {
                page: chromavel_core::Page::new(other, "Page 2"),
                nodes: Vec::new(),
                index: 1,
            }],
            label: Label::new("test"),
            undoable: false,
        };
        doc.apply_transaction(&tx, ApplyMode::Strict, &mut session.ids)
            .unwrap();
        self.insert(
            ParentRef::Page(other),
            rectangle(Size::new(10.0, 10.0)),
            Affine::IDENTITY,
        )
    }
}

/// Three upright rectangles of different sizes on the artboard.
fn three(f: &mut Fixture) -> [NodeId; 3] {
    [
        f.rect(100.0, 100.0, 100.0, 50.0),
        f.rect(300.0, 250.0, 200.0, 80.0),
        f.rect(600.0, 50.0, 50.0, 150.0),
    ]
}

#[test]
fn t1_bounds_are_the_corners_of_the_box() {
    let mut f = fixture();
    let upright = f.rect(10.0, 20.0, 100.0, 50.0);
    assert_eq!(f.bounds(upright), Rect::new(10.0, 20.0, 110.0, 70.0));
    for degrees in [30.0_f64, 45.0, 90.0] {
        let rotated = f.insert(
            ParentRef::Node(f.artboard),
            rectangle(Size::new(100.0, 50.0)),
            Affine::translate((300.0, 300.0)) * Affine::rotate(degrees.to_radians()),
        );
        let doc = f.doc();
        let node_box =
            transform::node_box(doc, rotated, &f.session.typesetter().extents(doc)).unwrap();
        let corners = node_box.corners();
        let bounds = f.bounds(rotated);
        let xs = corners.map(|p| p.x);
        let ys = corners.map(|p| p.y);
        assert_near(bounds.x0, xs.iter().copied().fold(f64::MAX, f64::min), 1e-9);
        assert_near(bounds.x1, xs.iter().copied().fold(f64::MIN, f64::max), 1e-9);
        assert_near(bounds.y0, ys.iter().copied().fold(f64::MAX, f64::min), 1e-9);
        assert_near(bounds.y1, ys.iter().copied().fold(f64::MIN, f64::max), 1e-9);
    }
    let flipped = f.insert(
        ParentRef::Node(f.artboard),
        rectangle(Size::new(100.0, 50.0)),
        Affine::translate((500.0, 0.0)) * Affine::FLIP_X,
    );
    assert_eq!(f.bounds(flipped), Rect::new(400.0, 0.0, 500.0, 50.0));
    let line = f.insert(
        ParentRef::Node(f.artboard),
        NodeKind::Shape(ShapeData::new(ShapeGeometry::Line, Size::new(100.0, 0.0))),
        Affine::translate((0.0, 400.0)),
    );
    if let Some(bounds) = bounds(f.doc(), line, &f.session.typesetter().extents(f.doc())) {
        assert_near(bounds.height(), 0.0, 1e-9);
        assert_near(bounds.width(), 100.0, 1e-9);
    }
    let group = f.group(vec![upright, flipped]);
    assert_eq!(f.bounds(group), Rect::new(10.0, 0.0, 500.0, 70.0));
    assert_eq!(f.bounds(f.artboard), Rect::new(0.0, 0.0, 1000.0, 800.0));
}

#[test]
fn t1_participants_are_movers_anchors_or_ignored() {
    let mut f = fixture();
    let mover = f.rect(0.0, 0.0, 10.0, 10.0);
    let locked = f.rect(20.0, 0.0, 10.0, 10.0);
    f.lock(locked);
    let inner = f.rect(40.0, 0.0, 10.0, 10.0);
    let locked_group = f.group(vec![inner]);
    f.lock(locked_group);
    let hidden = f.rect(60.0, 0.0, 10.0, 10.0);
    f.hide(hidden);
    let hidden_inner = f.rect(80.0, 0.0, 10.0, 10.0);
    let hidden_group = f.group(vec![hidden_inner]);
    f.hide(hidden_group);
    let empty = f.insert(
        ParentRef::Node(f.artboard),
        NodeKind::Group(GroupData::new()),
        Affine::IDENTITY,
    );
    let all = [mover, locked, inner, hidden, hidden_inner, empty];
    let participants = f.participants(&all).unwrap();
    let classified: Vec<(NodeId, bool)> =
        participants.list.iter().map(|p| (p.id, p.mover)).collect();
    assert_eq!(
        classified,
        vec![(mover, true), (locked, false), (inner, false)]
    );

    assert_eq!(
        f.participants(&[]).unwrap_err().code,
        codes::SELECTION_EMPTY
    );
    assert_eq!(
        f.participants(&[locked, hidden, empty]).unwrap_err().code,
        codes::SELECTION_LOCKED
    );
    let elsewhere = f.rect_on_second_page();
    assert_eq!(
        f.participants(&[mover, elsewhere]).unwrap_err().code,
        codes::SELECTION_MIXED_PAGES
    );
}

#[test]
fn t2_each_alignment_of_three_upright_rectangles() {
    let expected: [(Alignment, [f64; 3]); 6] = [
        (Alignment::Left, [100.0, 100.0, 100.0]),
        (Alignment::HorizontalCenter, [325.0, 275.0, 350.0]),
        (Alignment::Right, [550.0, 450.0, 600.0]),
        (Alignment::Top, [50.0, 50.0, 50.0]),
        (Alignment::VerticalMiddle, [165.0, 150.0, 115.0]),
        (Alignment::Bottom, [280.0, 250.0, 180.0]),
    ];
    let mut f = fixture();
    let ids = three(&mut f);
    f.select(&ids);
    let before: Vec<Rect> = ids.iter().map(|&id| f.bounds(id)).collect();
    for (alignment, positions) in expected {
        f.align(alignment);
        for (k, &id) in ids.iter().enumerate() {
            let after = f.bounds(id);
            let (moved, kept) = if horizontal(alignment) {
                ((after.x0, positions[k]), (after.y0, before[k].y0))
            } else {
                ((after.y0, positions[k]), (after.x0, before[k].x0))
            };
            assert_near(moved.0, moved.1, 1e-9);
            assert_near(kept.0, kept.1, 1e-9);
            assert_near(after.width(), before[k].width(), 1e-9);
            assert_near(after.height(), before[k].height(), 1e-9);
        }
        f.undo();
    }
}

#[test]
fn t3_rotated_and_flipped_nodes_meet_the_line_and_keep_their_shape() {
    let mut f = fixture();
    let rotated = f.insert(
        ParentRef::Node(f.artboard),
        rectangle(Size::new(120.0, 40.0)),
        Affine::translate((200.0, 300.0)) * Affine::rotate(30_f64.to_radians()),
    );
    let flipped = f.insert(
        ParentRef::Node(f.artboard),
        rectangle(Size::new(80.0, 60.0)),
        Affine::translate((600.0, 100.0)) * Affine::FLIP_Y * Affine::rotate(0.4),
    );
    let plain = f.rect(400.0, 500.0, 50.0, 50.0);
    let ids = [rotated, flipped, plain];
    f.select(&ids);
    let reference = ids
        .iter()
        .map(|&id| f.bounds(id))
        .reduce(|a, b| a.union(b))
        .unwrap();
    for alignment in ALIGNMENTS {
        let linear: Vec<[f64; 4]> = ids
            .iter()
            .map(|&id| {
                let c = f.transform(id).as_coeffs();
                [c[0], c[1], c[2], c[3]]
            })
            .collect();
        f.align(alignment);
        for (k, &id) in ids.iter().enumerate() {
            assert_near(
                line(f.bounds(id), alignment),
                line(reference, alignment),
                1e-9,
            );
            let c = f.transform(id).as_coeffs();
            assert_eq!([c[0], c[1], c[2], c[3]], linear[k]);
        }
        f.undo();
    }
}

#[test]
fn t4_nested_and_mixed_parents_align_in_page_space() {
    let mut f = fixture();
    let page = f.page();
    let in_group = f.rect(100.0, 100.0, 40.0, 40.0);
    let sibling = f.rect(150.0, 100.0, 10.0, 10.0);
    let group = f.group(vec![in_group, sibling]);
    f.set(
        group,
        CommonPatch {
            transform: Some(
                Affine::translate((50.0, 60.0)) * Affine::rotate(0.5) * Affine::scale(1.5),
            ),
            ..CommonPatch::default()
        },
    );
    let on_artboard = f.rect(700.0, 300.0, 60.0, 30.0);
    let second = f.insert(
        ParentRef::Page(page),
        NodeKind::Artboard(ArtboardData::new(Size::new(300.0, 300.0))),
        Affine::translate((1200.0, 0.0)),
    );
    let on_second = f.insert(
        ParentRef::Node(second),
        rectangle(Size::new(20.0, 20.0)),
        Affine::translate((100.0, 100.0)),
    );
    let on_page = f.insert(
        ParentRef::Page(page),
        rectangle(Size::new(30.0, 30.0)),
        Affine::translate((-200.0, 900.0)),
    );
    let ids = [in_group, on_artboard, on_second, on_page];
    f.select(&ids);
    let parents: Vec<_> = ids.iter().map(|&id| f.doc().parent(id)).collect();
    let untouched = [f.transform(sibling), f.transform(group)];
    let reference = ids
        .iter()
        .map(|&id| f.bounds(id))
        .reduce(|a, b| a.union(b))
        .unwrap();
    f.align(Alignment::Left);
    for (k, &id) in ids.iter().enumerate() {
        assert_near(f.bounds(id).x0, reference.x0, 1e-9);
        assert_eq!(f.doc().parent(id), parents[k]);
    }
    assert_eq!([f.transform(sibling), f.transform(group)], untouched);

    // A selected group and an artboard move as units.
    f.undo();
    let children = [f.transform(in_group), f.transform(on_second)];
    f.select(&[group, second, on_page]);
    f.align(Alignment::Top);
    assert_eq!([f.transform(in_group), f.transform(on_second)], children);
    let top = f.bounds(group).y0;
    assert_near(f.bounds(second).y0, top, 1e-9);
    assert_near(f.bounds(on_page).y0, top, 1e-9);
}

#[test]
fn t5_a_single_node_aligns_to_its_artboard() {
    let mut f = fixture();
    let alone = f.rect(100.0, 200.0, 100.0, 50.0);
    f.select(&[alone]);
    let expected = [
        (Alignment::Left, 0.0),
        (Alignment::HorizontalCenter, 450.0),
        (Alignment::Right, 900.0),
        (Alignment::Top, 0.0),
        (Alignment::VerticalMiddle, 375.0),
        (Alignment::Bottom, 750.0),
    ];
    for (alignment, at) in expected {
        f.align(alignment);
        let bounds = f.bounds(alone);
        let value = if horizontal(alignment) {
            bounds.x0
        } else {
            bounds.y0
        };
        assert_near(value, at, 1e-9);
        f.undo();
    }

    let inner = f.rect(10.0, 10.0, 20.0, 20.0);
    let other = f.rect(500.0, 500.0, 20.0, 20.0);
    f.group(vec![inner, other]);
    f.select(&[inner]);
    f.align(Alignment::Right);
    assert_near(f.bounds(inner).x1, 1000.0, 1e-9);

    let page = f.page();
    let outside = f.insert(
        ParentRef::Page(page),
        rectangle(Size::new(10.0, 10.0)),
        Affine::translate((-100.0, 0.0)),
    );
    f.select(&[outside]);
    assert_eq!(
        f.error(Command::Align {
            alignment: Alignment::Left
        }),
        codes::SELECTION_NO_ARTBOARD
    );
    let artboard = f.artboard;
    f.select(&[artboard]);
    assert_eq!(
        f.error(Command::Align {
            alignment: Alignment::Left
        }),
        codes::SELECTION_NO_ARTBOARD
    );
}

#[test]
fn t6_locked_nodes_are_the_reference_and_do_not_move() {
    let mut f = fixture();
    let [a, b, c] = three(&mut f);
    f.lock(b);
    let anchor = f.transform(b);
    f.select(&[a, b, c]);
    f.align(Alignment::Right);
    assert_eq!(f.transform(b), anchor);
    assert_near(f.bounds(a).x1, 500.0, 1e-9);
    assert_near(f.bounds(c).x1, 500.0, 1e-9);
    f.undo();

    // Several anchors: their union.
    f.lock(c);
    f.select(&[a, b, c]);
    f.align(Alignment::Right);
    assert_near(f.bounds(a).x1, 650.0, 1e-9);
    f.undo();

    // A node inside a locked group.
    let inner = f.rect(800.0, 600.0, 10.0, 10.0);
    let group = f.group(vec![inner]);
    f.lock(group);
    f.select(&[a, inner]);
    f.align(Alignment::Bottom);
    assert_near(f.bounds(a).y1, 610.0, 1e-9);
    f.undo();

    // One mover and one anchor outside every artboard.
    let page = f.page();
    let free = f.insert(
        ParentRef::Page(page),
        rectangle(Size::new(10.0, 10.0)),
        Affine::translate((-100.0, -100.0)),
    );
    let fixed = f.insert(
        ParentRef::Page(page),
        rectangle(Size::new(30.0, 30.0)),
        Affine::translate((-300.0, -300.0)),
    );
    f.lock(fixed);
    f.select(&[free, fixed]);
    f.align(Alignment::Left);
    assert_near(f.bounds(free).x0, -300.0, 1e-9);

    // Only anchors, or only hidden nodes.
    f.select(&[b, c]);
    let align = Command::Align {
        alignment: Alignment::Left,
    };
    assert_eq!(f.error(align.clone()), codes::SELECTION_LOCKED);
    let hidden = f.rect(0.0, 0.0, 5.0, 5.0);
    f.hide(hidden);
    f.select(&[hidden]);
    assert_eq!(f.error(align), codes::SELECTION_LOCKED);

    // A hidden node changes no result.
    let mut g = fixture();
    let [x, y, z] = three(&mut g);
    let ghost = g.rect(-500.0, -500.0, 10.0, 10.0);
    g.hide(ghost);
    g.select(&[x, y, z, ghost]);
    g.align(Alignment::Left);
    assert_near(g.bounds(y).x0, 100.0, 1e-9);
    assert_eq!(g.transform(ghost), Affine::translate((-500.0, -500.0)));
}

fn gaps(f: &Fixture, ids: &[NodeId], horizontal: bool) -> Vec<f64> {
    let mut spans: Vec<(f64, f64)> = ids
        .iter()
        .map(|&id| {
            let b = f.bounds(id);
            if horizontal {
                (b.x0, b.x1)
            } else {
                (b.y0, b.y1)
            }
        })
        .collect();
    spans.sort_by(|a, b| (a.0 + a.1).total_cmp(&(b.0 + b.1)));
    spans.windows(2).map(|w| w[1].0 - w[0].1).collect()
}

#[test]
fn t7_distribution_gives_equal_gaps_and_keeps_the_outer_nodes() {
    for axis in [DistributeAxis::Horizontal, DistributeAxis::Vertical] {
        let horizontal = axis == DistributeAxis::Horizontal;
        let mut f = fixture();
        let mut ids = Vec::new();
        for (position, extent) in [
            (0.0, 50.0),
            (70.0, 20.0),
            (300.0, 80.0),
            (310.0, 10.0),
            (600.0, 40.0),
        ] {
            let id = if horizontal {
                f.rect(position, 10.0, extent, 30.0)
            } else {
                f.rect(10.0, position, 30.0, extent)
            };
            ids.push(id);
        }
        f.select(&ids);
        let outer = [f.transform(ids[0]), f.transform(ids[4])];
        f.distribute(axis);
        assert_eq!([f.transform(ids[0]), f.transform(ids[4])], outer);
        // 640 − 200 = 440 of free space in four gaps.
        for gap in gaps(&f, &ids, horizontal) {
            assert_near(gap, 110.0, 1e-9);
        }
        // The other axis is untouched.
        for &id in &ids {
            let b = f.bounds(id);
            assert_near(if horizontal { b.y0 } else { b.x0 }, 10.0, 1e-9);
        }
        // Again: nothing to do.
        let steps = f.undo_steps();
        f.distribute(axis);
        assert_eq!(f.undo_steps(), steps);
    }
}

#[test]
fn t7_rotated_nodes_in_different_parents_are_distributed_by_their_bounds() {
    let mut f = fixture();
    let page = f.page();
    let first = f.rect(0.0, 0.0, 40.0, 40.0);
    let rotated = f.insert(
        ParentRef::Node(f.artboard),
        rectangle(Size::new(60.0, 20.0)),
        Affine::translate((100.0, 0.0)) * Affine::rotate(0.7),
    );
    let on_page = f.insert(
        ParentRef::Page(page),
        rectangle(Size::new(30.0, 30.0)),
        Affine::translate((500.0, 50.0)),
    );
    let ids = [first, rotated, on_page];
    f.select(&ids);
    f.distribute(DistributeAxis::Horizontal);
    let gaps = gaps(&f, &ids, true);
    assert_near(gaps[0], gaps[1], 1e-9);
}

#[test]
fn t7_distribution_orders_by_center_then_document_order() {
    // Equal centers: the result is the same whatever the selection order.
    let run = |reverse: bool| {
        let mut f = fixture();
        let ids = [
            f.rect(0.0, 0.0, 10.0, 10.0),
            f.rect(100.0, 0.0, 10.0, 10.0),
            f.rect(100.0, 20.0, 10.0, 10.0),
            f.rect(300.0, 0.0, 10.0, 10.0),
        ];
        let mut chosen = ids.to_vec();
        if reverse {
            chosen.reverse();
        }
        f.select(&chosen);
        f.distribute(DistributeAxis::Horizontal);
        ids.map(|id| f.bounds(id).x0)
    };
    let forward = run(false);
    assert_eq!(forward, run(true));
    assert_near(forward[1], 100.0, 1e-9);
    assert_near(forward[2], 200.0, 1e-9);
}

#[test]
fn t7_anchors_split_runs_and_runs_that_do_not_fit_space_centers() {
    let mut f = fixture();
    let ids = [
        f.rect(0.0, 0.0, 10.0, 10.0),
        f.rect(20.0, 0.0, 10.0, 10.0),
        f.rect(200.0, 0.0, 10.0, 10.0),
        f.rect(210.0, 0.0, 10.0, 10.0),
        f.rect(400.0, 0.0, 10.0, 10.0),
    ];
    f.lock(ids[2]);
    f.select(&ids);
    f.distribute(DistributeAxis::Horizontal);
    assert_near(f.bounds(ids[1]).x0, 100.0, 1e-9);
    assert_near(f.bounds(ids[2]).x0, 200.0, 1e-9);
    assert_near(f.bounds(ids[3]).x0, 300.0, 1e-9);

    // A run longer than its space: centers at equal steps. By center the
    // order is wide[0] (50), wide[2] (150), wide[1] (190).
    let mut g = fixture();
    let wide = [
        g.rect(0.0, 0.0, 100.0, 10.0),
        g.rect(40.0, 0.0, 300.0, 10.0),
        g.rect(100.0, 0.0, 100.0, 10.0),
    ];
    g.select(&wide);
    g.distribute(DistributeAxis::Horizontal);
    let center = |b: Rect| (b.x0 + b.x1) / 2.0;
    assert_near(center(g.bounds(wide[2])), 120.0, 1e-9);
    let steps = g.undo_steps();
    g.distribute(DistributeAxis::Horizontal);
    assert_eq!(g.undo_steps(), steps);

    // Only fixed nodes: nothing changes; too few; no mover.
    let mut h = fixture();
    let [a, b, c] = three(&mut h);
    h.lock(b);
    h.select(&[a, b, c]);
    let steps = h.undo_steps();
    h.distribute(DistributeAxis::Horizontal);
    assert_eq!(h.undo_steps(), steps);
    h.select(&[a, c]);
    assert_eq!(
        h.error(Command::Distribute {
            axis: DistributeAxis::Horizontal
        }),
        codes::SELECTION_TOO_FEW
    );
    h.lock(a);
    h.lock(c);
    h.select(&[a, b, c]);
    assert_eq!(
        h.error(Command::Distribute {
            axis: DistributeAxis::Vertical
        }),
        codes::SELECTION_LOCKED
    );
}

#[test]
fn t8_one_command_is_one_undo_step() {
    let mut f = fixture();
    let ids = three(&mut f);
    f.select(&ids);
    let before: Vec<Affine> = ids.iter().map(|&id| f.transform(id)).collect();
    let steps = f.undo_steps();
    f.align(Alignment::Left);
    assert_eq!(f.undo_steps(), steps + 1);
    let label = f.session.history().state().undo_label.unwrap();
    assert_eq!(label.code, "command.align");
    assert_eq!(label.params["count"], chromavel_core::Value::from(2_usize));
    assert_eq!(f.session.selection(), &ids);
    let after: Vec<Affine> = ids.iter().map(|&id| f.transform(id)).collect();
    // Again: no step.
    f.align(Alignment::Left);
    assert_eq!(f.undo_steps(), steps + 1);
    f.undo();
    assert_eq!(ids.map(|id| f.transform(id)).to_vec(), before);
    f.session.dispatch(Command::Redo).unwrap();
    assert_eq!(ids.map(|id| f.transform(id)).to_vec(), after);

    f.distribute(DistributeAxis::Vertical);
    let label = f.session.history().state().undo_label.unwrap();
    assert_eq!(label.code, "command.distribute");
}

#[test]
fn t8_errors_read_only_and_no_document() {
    let mut f = fixture();
    let align = Command::Align {
        alignment: Alignment::Top,
    };
    f.select(&[]);
    assert_eq!(f.error(align.clone()), codes::SELECTION_EMPTY);

    let mut read_only = fixture_with(true);
    assert_eq!(read_only.error(align.clone()), codes::READ_ONLY);
    assert_eq!(
        read_only.error(Command::Distribute {
            axis: DistributeAxis::Horizontal
        }),
        codes::READ_ONLY
    );

    let mut empty = Session::new(SessionConfig::default(), Box::new(SequentialHost::new()));
    assert_eq!(empty.dispatch(align).unwrap_err().code, codes::NO_DOCUMENT);
}

#[test]
fn t8_an_active_interaction_is_committed_first() {
    let mut f = fixture();
    let ids = three(&mut f);
    f.select(&ids);
    let steps = f.undo_steps();
    f.session
        .dispatch(Command::BeginInteraction { interaction: 7 })
        .unwrap();
    f.session
        .dispatch(Command::UpdateInteraction {
            interaction: 7,
            ids: Some(vec![ids[0]]),
            patch: PropPatch {
                common: CommonPatch {
                    opacity: Some(0.5),
                    ..CommonPatch::default()
                },
                ..PropPatch::default()
            },
        })
        .unwrap();
    f.align(Alignment::Bottom);
    assert_eq!(f.undo_steps(), steps + 2);
    assert_eq!(
        f.session.history().state().undo_label.unwrap().code,
        "command.align"
    );
}

#[test]
fn t8_a_text_being_edited_moves_and_stays_in_editing() {
    let mut f = fixture();
    let text = f.insert(
        ParentRef::Node(f.artboard),
        NodeKind::Text(TextData::new("Title", TextStyle::new("Inter"))),
        Affine::translate((100.0, 100.0)),
    );
    f.select(&[text]);
    f.session
        .dispatch(Command::BeginTextEdit {
            id: text,
            range: Some([5, 5]),
        })
        .unwrap();
    f.session.handle_input_at(
        InputEvent::TextInput {
            text: "s".to_owned(),
        },
        Some(16.0),
    );
    let steps = f.undo_steps();
    f.align(Alignment::Left);
    assert_eq!(f.session.text_editing(), Some(text));
    assert_near(f.bounds(text).x0, 0.0, 1e-9);
    assert!(f.undo_steps() > steps);
    assert_eq!(
        f.session.history().state().undo_label.unwrap().code,
        "command.align"
    );
}

fn selection_patches(session: &mut Session) -> Vec<ArrangeState> {
    session
        .drain_events()
        .into_iter()
        .filter_map(|event| match event {
            EngineEvent::ViewModel {
                patch: ViewModelPatch::Selection { state, .. },
            } => Some(state.arrange),
            _ => None,
        })
        .collect()
}

fn state(align: Option<&str>, distribute: Option<&str>) -> ArrangeState {
    ArrangeState {
        align: align.map(str::to_owned),
        distribute: distribute.map(str::to_owned),
    }
}

#[test]
fn t9_availability_is_reported_in_the_selection_view_model() {
    let mut f = fixture();
    let empty = codes::SELECTION_EMPTY;
    assert_eq!(f.arrange(), state(Some(empty), Some(empty)));
    let [a, b, c] = three(&mut f);
    f.select(&[a]);
    assert_eq!(f.arrange(), state(None, Some(codes::SELECTION_TOO_FEW)));
    f.select(&[a, b]);
    assert_eq!(f.arrange(), state(None, Some(codes::SELECTION_TOO_FEW)));
    f.session.drain_events();
    f.select(&[a, b, c]);
    assert_eq!(selection_patches(&mut f.session), vec![state(None, None)]);
    f.align(Alignment::Left);
    assert_eq!(f.arrange(), state(None, None));

    // Locking every selected node.
    for id in [a, b, c] {
        f.lock(id);
    }
    let locked = codes::SELECTION_LOCKED;
    assert_eq!(f.arrange(), state(Some(locked), Some(locked)));

    let page = f.page();
    let outside = f.insert(
        ParentRef::Page(page),
        rectangle(Size::new(10.0, 10.0)),
        Affine::IDENTITY,
    );
    f.select(&[outside]);
    assert_eq!(
        f.arrange(),
        state(
            Some(codes::SELECTION_NO_ARTBOARD),
            Some(codes::SELECTION_TOO_FEW)
        )
    );
    let elsewhere = f.rect_on_second_page();
    // The selection never spans pages (SPEC-EDT-012 FR-5).
    f.select(&[outside, elsewhere]);
    assert_eq!(f.session.selection(), [outside]);

    let read_only = fixture_with(true);
    let only = codes::READ_ONLY;
    assert_eq!(read_only.arrange(), state(Some(only), Some(only)));
}

/// A random node: its transform, size, an optional group transform around
/// it, and a flag (0 locks it, 1 hides it).
fn arbitrary_node() -> impl Strategy<Value = (Affine, Size, Option<Affine>, u8)> {
    let transform = (-500.0..500.0, -500.0..500.0, -3.2..3.2, any::<bool>()).prop_map(
        |(x, y, angle, flip): (f64, f64, f64, bool)| {
            let base = Affine::translate((x, y)) * Affine::rotate(angle);
            if flip { base * Affine::FLIP_X } else { base }
        },
    );
    let group = proptest::option::of(
        (-200.0..200.0, -200.0..200.0, -3.2..3.2, 0.2..5.0).prop_map(
            |(x, y, angle, scale): (f64, f64, f64, f64)| {
                Affine::translate((x, y)) * Affine::rotate(angle) * Affine::scale(scale)
            },
        ),
    );
    (
        transform,
        (1.0..300.0, 1.0..300.0).prop_map(|(w, h): (f64, f64)| Size::new(w, h)),
        group,
        0..10_u8,
    )
}

fn build(nodes: &[(Affine, Size, Option<Affine>, u8)]) -> (Fixture, Vec<NodeId>) {
    let mut f = fixture();
    let mut ids = Vec::new();
    for &(transform, size, group, flag) in nodes {
        let id = f.insert(ParentRef::Node(f.artboard), rectangle(size), transform);
        if let Some(group_transform) = group {
            let group = f.group(vec![id]);
            f.set(
                group,
                CommonPatch {
                    transform: Some(group_transform),
                    ..CommonPatch::default()
                },
            );
        }
        match flag {
            0 => f.lock(id),
            1 => f.hide(id),
            _ => {}
        }
        ids.push(id);
    }
    f.select(&ids);
    (f, ids)
}

fn snapshot(f: &Fixture) -> Vec<(NodeId, Affine)> {
    let doc = f.doc();
    let mut ids: Vec<NodeId> = Vec::new();
    for &page in doc.pages() {
        let mut stack: Vec<NodeId> = doc.children(ParentRef::Page(page)).to_vec();
        while let Some(id) = stack.pop() {
            ids.push(id);
            stack.extend(doc.node(id).unwrap().children().iter().copied());
        }
    }
    ids.sort();
    ids.into_iter()
        .map(|id| (id, doc.node(id).unwrap().transform()))
        .collect()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn t10_aligning_twice_equals_aligning_once(
        nodes in proptest::collection::vec(arbitrary_node(), 1..7),
        which in 0..6_usize,
    ) {
        let alignment = ALIGNMENTS[which];
        let (mut f, ids) = build(&nodes);
        let available = f.arrange().align;
        let before = snapshot(&f);
        let steps = f.undo_steps();
        match f.session.dispatch(Command::Align { alignment }) {
            Err(error) => {
                prop_assert_eq!(Some(error.code), available);
                prop_assert_eq!(snapshot(&f), before);
            }
            Ok(_) => {
                prop_assert_eq!(available, None);
                let doc = f.doc();
                let extents = f.session.typesetter().extents(doc);
                let found = participants(doc, &ids, &extents).unwrap();
                let target = reference(doc, &found, &extents).unwrap();
                for p in found.movers() {
                    prop_assert!((line(p.bounds, alignment) - line(target, alignment)).abs() <= 1e-6);
                }
                let once = snapshot(&f);
                let moved_steps = f.undo_steps();
                prop_assert!(moved_steps <= steps + 1);
                f.align(alignment);
                prop_assert_eq!(f.undo_steps(), moved_steps);
                prop_assert_eq!(snapshot(&f), once);
                if moved_steps > steps {
                    f.undo();
                    prop_assert_eq!(snapshot(&f), before);
                }
            }
        }
    }

    #[test]
    fn t11_distributing_twice_equals_distributing_once(
        nodes in proptest::collection::vec(arbitrary_node(), 1..8),
        vertical in any::<bool>(),
    ) {
        let axis = if vertical { DistributeAxis::Vertical } else { DistributeAxis::Horizontal };
        let (mut f, ids) = build(&nodes);
        let available = f.arrange().distribute;
        let before = snapshot(&f);
        let steps = f.undo_steps();
        let order = |f: &Fixture| -> Vec<NodeId> {
            let doc = f.doc();
            let extents = f.session.typesetter().extents(doc);
            let mut list = participants(doc, &ids, &extents).unwrap().list;
            let center = |r: Rect| if vertical { r.y0 + r.y1 } else { r.x0 + r.x1 };
            list.sort_by(|a, b| center(a.bounds).total_cmp(&center(b.bounds)));
            list.into_iter().map(|p| p.id).collect()
        };
        match f.session.dispatch(Command::Distribute { axis }) {
            Err(error) => {
                prop_assert_eq!(Some(error.code), available);
                prop_assert_eq!(snapshot(&f), before);
            }
            Ok(_) => {
                prop_assert_eq!(available, None);
                let once = snapshot(&f);
                let sorted = order(&f);
                let moved_steps = f.undo_steps();
                f.distribute(axis);
                prop_assert_eq!(f.undo_steps(), moved_steps);
                prop_assert_eq!(snapshot(&f), once);
                prop_assert_eq!(order(&f), sorted);
                if moved_steps > steps {
                    f.undo();
                    prop_assert_eq!(snapshot(&f), before);
                }
            }
        }
    }
}
