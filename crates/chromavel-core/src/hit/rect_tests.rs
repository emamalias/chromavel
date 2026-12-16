//! SPEC-ENG-005 T-11 and T-12: rectangle queries.

use std::f64::consts::FRAC_PI_4;

use proptest::prelude::*;

use super::*;
use crate::arb::{all_nodes, cases, document_few_locked};
use crate::bounds::NoTextExtents;
use crate::id::SequentialIds;
use crate::node::{ArtboardData, GroupData, ParentRef};
use crate::paint::{Color, Paint};

struct Builder {
    ids: SequentialIds,
    doc: Document,
    page: PageId,
}

impl Builder {
    fn new() -> Self {
        let mut ids = SequentialIds::new();
        let doc = Document::new(&mut ids, "Doc", "Page 1");
        let page = doc.pages()[0];
        Self { ids, doc, page }
    }

    fn add_with(
        &mut self,
        parent: Option<NodeId>,
        kind: NodeKind,
        transform: Affine,
        edit: impl FnOnce(Node) -> Node,
    ) -> NodeId {
        let id = NodeId::generate(&mut self.ids);
        let parent = parent.map_or(ParentRef::Page(self.page), ParentRef::Node);
        self.doc.push_node(edit(
            Node::new(id, parent, "Node", kind).with_transform(transform),
        ));
        id
    }

    fn add(&mut self, parent: Option<NodeId>, kind: NodeKind, transform: Affine) -> NodeId {
        self.add_with(parent, kind, transform, |node| node)
    }

    fn group(&mut self, parent: Option<NodeId>) -> NodeId {
        self.add(parent, NodeKind::Group(GroupData::new()), Affine::IDENTITY)
    }

    fn artboard(&mut self, size: f64, clip: bool, x: f64) -> NodeId {
        let data = ArtboardData::new(Size::new(size, size)).with_clip_content(clip);
        self.add(None, NodeKind::Artboard(data), Affine::translate((x, 0.0)))
    }

    fn rect(&mut self, parent: Option<NodeId>, x: f64, y: f64, size: f64) -> NodeId {
        self.add(parent, square(size), Affine::translate((x, y)))
    }

    fn query(&self, rect: Rect, mode: RectMode, scope: HitScope) -> Vec<NodeId> {
        self.doc
            .query_rect(self.page, rect, mode, scope, &NoTextExtents)
    }
}

fn square(size: f64) -> NodeKind {
    NodeKind::Shape(
        ShapeData::new(
            ShapeGeometry::Rectangle {
                corner_radii: [0.0; 4],
            },
            Size::new(size, size),
        )
        .with_fill(Some(Paint::Solid(Color::BLACK))),
    )
}

// T-11: modes, scopes, rotation, clipping, hidden and locked nodes.
#[test]
fn t11_intersect_and_contain_modes() {
    let mut b = Builder::new();
    let a = b.rect(None, 0.0, 0.0, 10.0);
    let c = b.rect(None, 20.0, 0.0, 10.0);
    let marquee = Rect::new(5.0, 5.0, 31.0, 11.0);
    assert_eq!(
        b.query(marquee, RectMode::Intersect, HitScope::Top),
        vec![c, a],
        "front to back"
    );
    assert!(
        b.query(marquee, RectMode::Contain, HitScope::Top)
            .is_empty()
    );
    let around_c = Rect::new(20.0, 0.0, 30.0, 10.0);
    assert_eq!(b.query(around_c, RectMode::Contain, HitScope::Top), vec![c]);
    // Touching counts for Intersect; any two corners describe the rectangle.
    let touching = Rect::new(30.0, 10.0, 10.0, 0.0);
    assert_eq!(
        b.query(touching, RectMode::Intersect, HitScope::Top),
        vec![c, a]
    );
    // A degenerate rectangle: a point on the edge of `a`.
    let point = Rect::new(10.0, 5.0, 10.0, 5.0);
    assert_eq!(b.query(point, RectMode::Intersect, HitScope::Top), vec![a]);
    assert!(b.query(point, RectMode::Contain, HitScope::Top).is_empty());
}

#[test]
fn t11_rotated_nodes_use_their_visual_bounds() {
    let mut b = Builder::new();
    // A 10 × 10 square rotated 45° about its corner at (100, 100): its bounds
    // reach from x = 100 − 7.07 to 100 + 7.07.
    let rotated = b.add(
        None,
        square(10.0),
        Affine::translate((100.0, 100.0)) * Affine::rotate(FRAC_PI_4),
    );
    let left = Rect::new(90.0, 100.0, 93.5, 101.0);
    assert_eq!(
        b.query(left, RectMode::Intersect, HitScope::Top),
        vec![rotated]
    );
    let around = Rect::new(92.9, 99.9, 107.1, 114.2);
    assert_eq!(
        b.query(around, RectMode::Contain, HitScope::Top),
        vec![rotated]
    );
    assert!(
        b.query(
            Rect::new(93.0, 100.0, 107.0, 114.2),
            RectMode::Contain,
            HitScope::Top
        )
        .is_empty()
    );
}

#[test]
fn t11_scopes() {
    let mut b = Builder::new();
    let artboard = b.artboard(1000.0, true, 0.0);
    let outer = b.group(Some(artboard));
    let inner = b.group(Some(outer));
    let leaf = b.rect(Some(inner), 0.0, 0.0, 10.0);
    let sibling = b.rect(Some(outer), 50.0, 0.0, 10.0);
    let loose = b.rect(None, 2000.0, 0.0, 10.0);
    let everything = Rect::new(-10.0, -10.0, 3000.0, 1100.0);
    let intersect = |scope| b.query(everything, RectMode::Intersect, scope);
    assert_eq!(intersect(HitScope::Top), vec![loose, outer, artboard]);
    assert_eq!(intersect(HitScope::Within(outer)), vec![sibling, inner]);
    assert_eq!(intersect(HitScope::Within(inner)), vec![leaf]);
    assert_eq!(
        intersect(HitScope::Deep),
        vec![loose, sibling, leaf, artboard]
    );
    // A missing container, or one on another page, behaves as Top.
    assert_eq!(
        intersect(HitScope::Within(NodeId::from_raw(9999))),
        vec![loose, outer, artboard]
    );
}

#[test]
fn t11_clipping_artboards_clip_query_bounds() {
    let mut b = Builder::new();
    let clipping = b.artboard(100.0, true, 0.0);
    let clipped = b.rect(Some(clipping), 80.0, 80.0, 50.0);
    let open = b.artboard(100.0, false, 500.0);
    let spilling = b.rect(Some(open), 80.0, 80.0, 50.0);
    // Outside both artboards: only the content of the open one.
    let outside = Rect::new(0.0, 110.0, 700.0, 140.0);
    assert_eq!(
        b.query(outside, RectMode::Intersect, HitScope::Top),
        vec![spilling]
    );
    // The clipped square lies inside its artboard's box once clipped.
    let artboard_box = Rect::new(0.0, 0.0, 100.0, 100.0);
    assert_eq!(
        b.query(artboard_box, RectMode::Contain, HitScope::Top),
        vec![clipped, clipping]
    );
}

#[test]
fn t11_hidden_locked_and_unbounded_candidates_are_left_out() {
    let mut b = Builder::new();
    let visible = b.rect(None, 0.0, 0.0, 10.0);
    b.add_with(None, square(10.0), Affine::IDENTITY, |n| {
        n.with_visible(false)
    });
    b.add_with(None, square(10.0), Affine::IDENTITY, |n| {
        n.with_locked(true)
    });
    let locked_group = b.add_with(
        None,
        NodeKind::Group(GroupData::new()),
        Affine::IDENTITY,
        |n| n.with_locked(true),
    );
    b.rect(Some(locked_group), 0.0, 0.0, 10.0);
    b.group(None);
    let everything = Rect::new(-100.0, -100.0, 100.0, 100.0);
    for scope in [HitScope::Top, HitScope::Deep] {
        assert_eq!(
            b.query(everything, RectMode::Intersect, scope),
            vec![visible],
            "{scope:?}"
        );
    }
    assert!(
        b.query(
            everything,
            RectMode::Intersect,
            HitScope::Within(locked_group)
        )
        .is_empty()
    );
}

#[test]
fn t11_invalid_input_gives_nothing() {
    let mut b = Builder::new();
    b.rect(None, 0.0, 0.0, 10.0);
    let mut ids = SequentialIds::new();
    let other = PageId::generate(&mut ids);
    let all = Rect::new(-10.0, -10.0, 20.0, 20.0);
    assert!(
        b.doc
            .query_rect(
                other,
                all,
                RectMode::Intersect,
                HitScope::Top,
                &NoTextExtents
            )
            .is_empty()
    );
    for rect in [
        Rect::new(f64::NAN, 0.0, 10.0, 10.0),
        Rect::new(0.0, 0.0, f64::INFINITY, 10.0),
    ] {
        assert!(b.query(rect, RectMode::Intersect, HitScope::Top).is_empty());
    }
}

/// Every text node is 50 × 20, so that generated text has bounds.
struct AllText;

impl TextExtents for AllText {
    fn text_size(&self, _id: NodeId) -> Option<Size> {
        Some(Size::new(50.0, 20.0))
    }
}

/// FR-21 – FR-23 applied node by node, without a traversal.
fn brute_force(
    doc: &Document,
    page: PageId,
    rect: Rect,
    mode: RectMode,
    scope: HitScope,
) -> Vec<NodeId> {
    let rect = rect.abs();
    let on_page: Vec<NodeId> = all_nodes(doc)
        .into_iter()
        .filter(|&id| doc.page_of(id) == Some(page))
        .collect();
    let container = match scope {
        HitScope::Within(container) if on_page.contains(&container) => Some(container),
        _ => None,
    };
    let is_artboard = |id: NodeId| {
        doc.node(id)
            .is_some_and(|node| matches!(node.kind(), NodeKind::Artboard(_)))
    };
    on_page
        .into_iter()
        .rev()
        .filter(|&id| {
            let chain: Vec<NodeId> = std::iter::once(id).chain(doc.ancestors(id)).collect();
            if chain.iter().any(|&n| {
                doc.node(n)
                    .is_none_or(|node| !node.visible() || node.locked())
            }) {
                return false;
            }
            let Some(node) = doc.node(id) else {
                return false;
            };
            let parent = node.parent();
            let candidate = match (scope, container) {
                (HitScope::Deep, _) => {
                    !matches!(node.kind(), NodeKind::Group(_) | NodeKind::Unknown(_))
                }
                (_, Some(container)) => parent == ParentRef::Node(container),
                _ => match parent {
                    ParentRef::Page(_) => true,
                    ParentRef::Node(parent) => {
                        is_artboard(parent)
                            && matches!(doc.parent(parent), Some(ParentRef::Page(_)))
                    }
                },
            };
            if !candidate {
                return false;
            }
            let clip = doc
                .ancestors(id)
                .find_map(|ancestor| match doc.node(ancestor)?.kind() {
                    NodeKind::Artboard(artboard) if artboard.clip_content() => doc
                        .local_to_page(ancestor)
                        .map(|to_page| to_page.transform_rect_bbox(artboard.size().to_rect())),
                    _ => None,
                });
            let own = match node.kind() {
                NodeKind::Artboard(artboard) => doc
                    .local_to_page(id)
                    .map(|to_page| to_page.transform_rect_bbox(artboard.size().to_rect())),
                _ => doc.visual_bounds(id, &AllText),
            };
            let Some(mut bounds) = own else {
                return false;
            };
            if let Some(clip) = clip {
                bounds = Rect::new(
                    bounds.x0.max(clip.x0),
                    bounds.y0.max(clip.y0),
                    bounds.x1.min(clip.x1),
                    bounds.y1.min(clip.y1),
                );
                if bounds.x0 > bounds.x1 || bounds.y0 > bounds.y1 {
                    return false;
                }
            }
            match mode {
                RectMode::Intersect => {
                    bounds.x0 <= rect.x1
                        && bounds.x1 >= rect.x0
                        && bounds.y0 <= rect.y1
                        && bounds.y1 >= rect.y0
                }
                RectMode::Contain => {
                    bounds.x0 >= rect.x0
                        && bounds.x1 <= rect.x1
                        && bounds.y0 >= rect.y0
                        && bounds.y1 <= rect.y1
                }
            }
        })
        .collect()
}

/// A fraction of an anchor's size, placing a corner before, inside or after it.
fn fraction() -> impl Strategy<Value = f64> {
    -1.0..2.0f64
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(cases(256)))]

    // T-12: the traversal equals the node-by-node definition, order included.
    #[test]
    fn t12_rect_queries_match_brute_force(
        doc in document_few_locked(),
        corners in (fraction(), fraction(), fraction(), fraction()),
        anchor_pick in any::<prop::sample::Index>(),
        contain in any::<bool>(),
        scope_pick in 0usize..3,
        container_pick in any::<prop::sample::Index>(),
    ) {
        let page = doc.pages()[0];
        // Corners placed around the bounds of a random node, so that the
        // rectangle meets the generated content, which spans ±10,000 units.
        let nodes: Vec<NodeId> = all_nodes(&doc)
            .into_iter()
            .filter(|&id| doc.page_of(id) == Some(page))
            .collect();
        let anchor = (!nodes.is_empty())
            .then(|| doc.visual_bounds(nodes[anchor_pick.index(nodes.len())], &AllText))
            .flatten()
            .unwrap_or(Rect::new(0.0, 0.0, 100.0, 100.0));
        let (w, h) = (anchor.width().max(1.0), anchor.height().max(1.0));
        let rect = Rect::new(
            anchor.x0 + corners.0 * w,
            anchor.y0 + corners.1 * h,
            anchor.x0 + corners.2 * w,
            anchor.y0 + corners.3 * h,
        );
        let mode = if contain { RectMode::Contain } else { RectMode::Intersect };
        let scope = match scope_pick {
            0 => HitScope::Top,
            1 => HitScope::Deep,
            // A container that has children, or a missing one when there is none.
            _ => {
                let containers: Vec<NodeId> = nodes
                    .iter()
                    .copied()
                    .filter(|&id| doc.node(id).is_some_and(|node| !node.children().is_empty()))
                    .collect();
                HitScope::Within(if containers.is_empty() {
                    NodeId::from_raw(u128::MAX)
                } else {
                    containers[container_pick.index(containers.len())]
                })
            }
        };
        let actual = doc.query_rect(page, rect, mode, scope, &AllText);
        let expected = brute_force(&doc, page, rect, mode, scope);
        prop_assert_eq!(actual, expected);
    }
}
