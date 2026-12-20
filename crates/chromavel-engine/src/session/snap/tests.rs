//! The snapping service (SPEC-EDT-011 T-9 – T-11): target collection,
//! matching and its properties.

use chromavel_core::{
    Affine, BlendMode, CommonPatch, ExtensionMap, GuideAxis, NoTextExtents, NodeKind, ParentRef,
    PropPatch, ShapeData, ShapeGeometry, Size,
};
use proptest::prelude::*;

use super::*;
use crate::protocol::{Command, NewNode, SessionConfig};
use crate::session::{SequentialHost, Session};

struct Fixture {
    session: Session,
    artboard: NodeId,
}

fn fixture() -> Fixture {
    let mut session = Session::new(SessionConfig::default(), Box::new(SequentialHost::new()));
    let artboard = session
        .dispatch(Command::NewDocument {
            name: "Snap".to_owned(),
            page_name: "Page 1".to_owned(),
            artboard_name: "Artboard".to_owned(),
            artboard_size: [1000.0, 1000.0],
            background: None,
        })
        .unwrap()
        .created[0];
    Fixture { session, artboard }
}

fn rectangle(size: Size) -> NodeKind {
    NodeKind::Shape(ShapeData::new(
        ShapeGeometry::Rectangle {
            corner_radii: [0.0; 4],
        },
        size,
    ))
}

impl Fixture {
    fn doc(&self) -> &Document {
        self.session.document().unwrap()
    }

    fn page(&self) -> PageId {
        self.doc().pages()[0]
    }

    fn insert(&mut self, parent: ParentRef, transform: Affine, size: Size) -> NodeId {
        self.session
            .dispatch(Command::InsertNode {
                node: NewNode {
                    name: "Node".to_owned(),
                    transform: transform.as_coeffs(),
                    opacity: 1.0,
                    blend_mode: BlendMode::Normal,
                    visible: true,
                    locked: false,
                    kind: rectangle(size),
                    extensions: ExtensionMap::new(),
                },
                parent,
                index: None,
            })
            .unwrap()
            .created[0]
    }

    /// A rectangle in the artboard with its top left corner at `(x, y)`.
    fn rect(&mut self, x: f64, y: f64, w: f64, h: f64) -> NodeId {
        self.insert(
            ParentRef::Node(self.artboard),
            Affine::translate((x, y)),
            Size::new(w, h),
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

    fn set(&mut self, id: NodeId, patch: CommonPatch) {
        self.session
            .dispatch(Command::SetProps {
                ids: Some(vec![id]),
                patch: PropPatch {
                    common: patch,
                    ..PropPatch::default()
                },
            })
            .unwrap();
    }

    fn guide(&mut self, axis: GuideAxis, position: f64) {
        self.session
            .dispatch(Command::AddGuide {
                axis,
                position: Some(position),
            })
            .unwrap();
    }

    fn targets(&self, exclude: &[NodeId], options: &ViewOptions, view: &Viewport) -> Targets {
        Targets::collect(
            self.doc(),
            self.page(),
            exclude,
            options,
            view,
            &NoTextExtents,
        )
    }
}

/// A 2000 × 2000 CSS px canvas showing the page from `origin` at `zoom`.
fn view(origin: Point, zoom: f64) -> Viewport {
    Viewport {
        origin,
        zoom,
        canvas_size: Size::new(2000.0, 2000.0),
        ..Viewport::default()
    }
}

fn whole() -> Viewport {
    view(Point::new(-100.0, -100.0), 1.0)
}

/// The x coordinates of `kind` targets.
fn xs(targets: &Targets, kind: TargetKind) -> Vec<f64> {
    targets
        .x
        .iter()
        .filter(|target| target.kind == kind)
        .map(|target| target.coord)
        .collect()
}

#[test]
fn t9_candidates() {
    let mut f = fixture();
    let a = f.rect(100.0, 100.0, 50.0, 50.0);
    let hidden = f.rect(200.0, 100.0, 50.0, 50.0);
    f.set(
        hidden,
        CommonPatch {
            visible: Some(false),
            ..CommonPatch::default()
        },
    );
    let locked = f.rect(300.0, 100.0, 50.0, 50.0);
    f.set(
        locked,
        CommonPatch {
            locked: Some(true),
            ..CommonPatch::default()
        },
    );
    let b = f.rect(400.0, 100.0, 50.0, 50.0);
    let c = f.rect(500.0, 100.0, 50.0, 50.0);
    let group = f.group(vec![b, c]);
    // In a group in a group: nested deeper than FR-31 (b) names.
    let d = f.rect(600.0, 100.0, 50.0, 50.0);
    let inner = f.group(vec![d]);
    let _outer = f.group(vec![inner]);
    // Outside the viewport, and on the page outside the artboard.
    let _far = f.rect(5_000.0, 100.0, 50.0, 50.0);
    let page = f.page();
    let _loose = f.insert(
        ParentRef::Page(page),
        Affine::translate((1_100.0, 0.0)),
        Size::new(10.0, 10.0),
    );
    let options = ViewOptions::default();

    let targets = f.targets(&[], &options, &whole());
    assert_eq!(xs(&targets, TargetKind::Artboard), [0.0, 500.0, 1_000.0]);
    let nodes = xs(&targets, TargetKind::Node);
    // The rectangle, the locked one, the group's bounds and the page's loose node.
    let expected = [
        100.0, 125.0, 150.0, 300.0, 325.0, 350.0, 400.0, 475.0, 550.0, 600.0, 625.0, 650.0,
        1_100.0, 1_105.0, 1_110.0,
    ];
    assert_eq!(nodes, expected);

    // The moved node and its descendants are never candidates.
    let targets = f.targets(&[a, group], &options, &whole());
    assert!(!xs(&targets, TargetKind::Node).contains(&100.0));
    assert!(!xs(&targets, TargetKind::Node).contains(&400.0));
    let targets = f.targets(&[f.artboard], &options, &whole());
    assert!(xs(&targets, TargetKind::Artboard).is_empty());
    assert_eq!(xs(&targets, TargetKind::Node), [1_100.0, 1_105.0, 1_110.0]);

    // Moving a group's child: its siblings are candidates.
    let targets = f.targets(&[b], &options, &whole());
    let nodes = xs(&targets, TargetKind::Node);
    assert!(nodes.contains(&500.0) && nodes.contains(&550.0));
    assert!(!nodes.contains(&450.0));
    // A child of a nested group: the inner group's children, not the outer's.
    let targets = f.targets(&[d], &options, &whole());
    assert!(!xs(&targets, TargetKind::Node).contains(&625.0));

    // Only what the viewport shows.
    let targets = f.targets(&[], &options, &view(Point::new(4_900.0, 0.0), 1.0));
    assert_eq!(xs(&targets, TargetKind::Node), [5_000.0, 5_025.0, 5_050.0]);
}

#[test]
fn t9_rotated_bounds() {
    let mut f = fixture();
    let page = f.page();
    let turned = f.insert(
        ParentRef::Page(page),
        Affine::translate((2_000.0, 0.0)) * Affine::rotate(std::f64::consts::FRAC_PI_4),
        Size::new(100.0, 100.0),
    );
    let bounds = page_bounds(f.doc(), turned, &NoTextExtents).unwrap();
    let half = 100.0 * std::f64::consts::FRAC_1_SQRT_2;
    assert!((bounds.x0 - (2_000.0 - half)).abs() < 1e-9);
    assert!((bounds.x1 - (2_000.0 + half)).abs() < 1e-9);
    assert!((bounds.y0).abs() < 1e-9 && (bounds.y1 - 2.0 * half).abs() < 1e-9);
    let targets = f.targets(
        &[],
        &ViewOptions::default(),
        &view(Point::new(1_800.0, 0.0), 1.0),
    );
    let nodes = xs(&targets, TargetKind::Node);
    assert_eq!(nodes.len(), 3);
    assert!((nodes[1] - 2_000.0).abs() < 1e-9);
}

#[test]
fn t9_guides_and_options() {
    let mut f = fixture();
    f.rect(100.0, 100.0, 50.0, 50.0);
    f.guide(GuideAxis::Vertical, 33.0);
    f.guide(GuideAxis::Horizontal, 44.0);
    let defaults = ViewOptions::default();
    let targets = f.targets(&[], &defaults, &whole());
    assert_eq!(xs(&targets, TargetKind::Guide), [33.0]);
    assert!(
        targets
            .y
            .iter()
            .any(|t| t.kind == TargetKind::Guide && t.coord == 44.0)
    );
    let off = |patch: fn(&mut ViewOptions)| {
        let mut options = defaults;
        patch(&mut options);
        f.targets(&[], &options, &whole())
    };
    assert!(xs(&off(|o| o.snap_guides = false), TargetKind::Guide).is_empty());
    assert!(xs(&off(|o| o.guides = false), TargetKind::Guide).is_empty());
    let no_objects = off(|o| o.snap_objects = false);
    assert!(xs(&no_objects, TargetKind::Node).is_empty());
    assert!(xs(&no_objects, TargetKind::Artboard).is_empty());
    assert!(no_objects.row.is_empty());
    assert_eq!(xs(&no_objects, TargetKind::Guide), [33.0]);
    assert!(off(|o| o.snapping = false).is_empty());
    // At zoom 8 the pixel grid is drawn: a grid target unless `snapGrid` is off.
    let zoomed = view(Point::ORIGIN, 8.0);
    assert_eq!(f.targets(&[], &defaults, &zoomed).grids.len(), 1);
    let mut options = defaults;
    options.snap_grid = false;
    assert!(f.targets(&[], &options, &zoomed).grids.is_empty());
}

#[test]
fn t9_grid_targets_follow_the_drawn_density() {
    assert_eq!(layout_step(10.0, 10, 1.0), Some(10.0));
    assert_eq!(layout_step(10.0, 10, 0.8), Some(10.0));
    // 5 CSS px apart: only the major lines.
    assert_eq!(layout_step(10.0, 10, 0.5), Some(100.0));
    assert_eq!(layout_step(10.0, 1, 0.5), None);
    assert_eq!(layout_step(10.0, 2, 0.1), None);

    let f = fixture();
    let mut options = ViewOptions {
        grid: true,
        ..ViewOptions::default()
    };
    let frame = |options: &ViewOptions, zoom: f64| {
        let targets = f.targets(&[], options, &view(Point::ORIGIN, zoom));
        targets.grids.first().copied()
    };
    let at_one = frame(&options, 1.0).unwrap();
    assert_eq!((at_one.layout, at_one.pixel), (Some((10.0, 10.0)), None));
    assert_eq!(frame(&options, 0.5).unwrap().layout, Some((100.0, 100.0)));
    let at_eight = frame(&options, 8.0).unwrap();
    assert_eq!(at_eight.pixel, Some((1.0, 1.0)));
    options.grid_major = 1;
    assert_eq!(frame(&options, 0.5), None);
    options.pixel_grid = false;
    options.grid = false;
    assert_eq!(frame(&options, 8.0), None);
}

/// Targets on x only, at `threshold` page units.
fn on_x(threshold: f64, targets: &[(f64, TargetKind)]) -> Targets {
    let mut x: Vec<Target> = targets
        .iter()
        .map(|&(coord, kind)| Target {
            coord,
            kind,
            span: (kind != TargetKind::Guide).then_some((0.0, 10.0)),
        })
        .collect();
    x.sort_by(|a, b| a.coord.total_cmp(&b.coord).then(a.kind.cmp(&b.kind)));
    Targets {
        x,
        threshold,
        ..Targets::default()
    }
}

/// A box from `left` to `left + width`, 100 – 110 along y.
fn bar(left: f64, width: f64) -> Rect {
    Rect::new(left, 100.0, left + width, 110.0)
}

#[test]
fn t10_threshold_at_three_zooms() {
    let mut f = fixture();
    f.rect(100.0, 2_000.0, 1.0, 1.0);
    for zoom in [0.5, 1.0, 8.0] {
        let viewport = view(Point::new(0.0, 0.0), zoom);
        let options = ViewOptions {
            pixel_grid: false,
            ..ViewOptions::default()
        };
        let targets = Targets::collect(
            f.doc(),
            f.page(),
            &[],
            &options,
            &Viewport {
                canvas_size: Size::new(1e6, 1e6),
                ..viewport
            },
            &NoTextExtents,
        );
        let t = THRESHOLD / zoom;
        assert_eq!(targets.threshold(), t);
        // Exactly at the threshold: snaps; just beyond: does not.
        let snap = targets.snap_box(bar(100.0 - t, 300.0), Axes::X);
        assert_eq!(snap.delta.x, t, "zoom {zoom}");
        let snap = targets.snap_box(bar(100.0 - t - 1e-6, 300.0), Axes::X);
        assert_eq!(snap.delta.x, 0.0, "zoom {zoom}");
        assert!(snap.matches.is_empty());
    }
}

#[test]
fn t10_nearest_pair_and_tie_breaks() {
    // The nearest pair wins, whatever its kind.
    let targets = on_x(
        6.0,
        &[(103.0, TargetKind::Guide), (101.0, TargetKind::Node)],
    );
    assert_eq!(targets.snap_box(bar(100.0, 300.0), Axes::X).delta.x, 1.0);
    // Equally near: guide before artboard before node.
    let targets = on_x(6.0, &[(97.0, TargetKind::Node), (103.0, TargetKind::Guide)]);
    assert_eq!(targets.snap_box(bar(100.0, 300.0), Axes::X).delta.x, 3.0);
    let targets = on_x(
        6.0,
        &[(97.0, TargetKind::Node), (103.0, TargetKind::Artboard)],
    );
    assert_eq!(targets.snap_box(bar(100.0, 300.0), Axes::X).delta.x, 3.0);
    // Equally near, same kind: start before center before end.
    let targets = on_x(6.0, &[(97.0, TargetKind::Node), (403.0, TargetKind::Node)]);
    assert_eq!(targets.snap_box(bar(100.0, 300.0), Axes::X).delta.x, -3.0);
    let targets = on_x(6.0, &[(247.0, TargetKind::Node), (403.0, TargetKind::Node)]);
    assert_eq!(targets.snap_box(bar(100.0, 300.0), Axes::X).delta.x, -3.0);
    // Same kind and line: the smaller target coordinate.
    let targets = on_x(6.0, &[(97.0, TargetKind::Node), (103.0, TargetKind::Node)]);
    assert_eq!(targets.snap_box(bar(100.0, 300.0), Axes::X).delta.x, -3.0);
}

#[test]
fn t10_grid_only_when_nothing_else_is_in_reach_and_never_for_centers() {
    let grid = GridFrame {
        bounds: Rect::new(0.0, 0.0, 1_000.0, 1_000.0),
        layout: Some((100.0, 100.0)),
        pixel: None,
        minor: (100.0, 100.0),
    };
    let mut targets = on_x(6.0, &[]);
    targets.grids.push(grid);
    let snap = targets.snap_box(bar(103.0, 40.0), Axes::X);
    assert_eq!(snap.delta.x, -3.0);
    assert!(snap.matches.is_empty(), "a grid match shows nothing more");
    // A node in reach wins over a nearer grid line.
    let mut targets = on_x(6.0, &[(108.0, TargetKind::Node)]);
    targets.grids.push(grid);
    assert_eq!(targets.snap_box(bar(103.0, 40.0), Axes::X).delta.x, 5.0);
    // A center near a grid line does not snap.
    let mut targets = on_x(6.0, &[]);
    targets.grids.push(grid);
    assert_eq!(targets.snap_box(bar(30.0, 142.0), Axes::X).delta.x, 0.0);
    // Lines past the artboard are not drawn: none beyond 1000.
    assert_eq!(targets.snap_box(bar(1_003.0, 40.0), Axes::X).delta.x, -3.0);
    assert_eq!(targets.snap_box(bar(1_103.0, 40.0), Axes::X).delta.x, 0.0);
    // Points snap to the grid as edges.
    let snap = targets.snap_point(Point::new(198.0, 0.0), Axes::X, Kinds::ALL);
    assert_eq!(snap.delta.x, 2.0);
    let snap = targets.snap_point(
        Point::new(198.0, 0.0),
        Axes::X,
        Kinds {
            grid: false,
            ..Kinds::ALL
        },
    );
    assert_eq!(snap.delta.x, 0.0);
}

#[test]
fn t10_axes_are_independent() {
    let mut f = fixture();
    f.rect(100.0, 200.0, 50.0, 50.0);
    let targets = f.targets(&[], &ViewOptions::default(), &whole());
    let moved = Rect::new(103.0, 405.0, 133.0, 445.0);
    let snap = targets.snap_box(moved, Axes::BOTH);
    assert_eq!(snap.delta, Vec2::new(-3.0, 0.0));
    let moved = Rect::new(303.0, 247.0, 333.0, 287.0);
    assert_eq!(
        targets.snap_box(moved, Axes::BOTH).delta,
        Vec2::new(0.0, 3.0)
    );
    assert_eq!(targets.snap_box(moved, Axes::X).delta, Vec2::ZERO);
    assert_eq!(
        targets
            .snap_box(Rect::new(103.0, 247.0, 133.0, 287.0), Axes::BOTH)
            .delta,
        Vec2::new(-3.0, 3.0)
    );
}

#[test]
fn t10_equal_spacing() {
    let mut f = fixture();
    // A row, clear of the artboard's targets: A′ at 1100 – 1200, A at
    // 1300 – 1400, B at 1600 – 1700, B′ at 1800 – 1900.
    for x in [1_100.0, 1_300.0, 1_600.0, 1_800.0] {
        f.rect(x, 2_000.0, 100.0, 100.0);
    }
    // Off the row: overlaps nothing along y.
    f.rect(1_050.0, 2_500.0, 10.0, 10.0);
    let viewport = view(Point::new(0.0, 1_500.0), 1.0);
    let options = ViewOptions {
        snap_guides: false,
        ..ViewOptions::default()
    };
    let targets = f.targets(&[], &options, &viewport);
    let at = |left: f64, width: f64| Rect::new(left, 2_020.0, left + width, 2_060.0);

    // Between A and B: equal gaps of 75 for a box 50 wide at 1475.
    let snap = targets.snap_box(at(1_472.0, 50.0), Axes::X);
    assert_eq!(snap.delta.x, 3.0);
    let spacing: Vec<&Match> = snap
        .matches
        .iter()
        .filter(|m| m.kind == TargetKind::Spacing)
        .collect();
    assert_eq!(spacing.len(), 1);
    assert_eq!(
        spacing[0].gaps,
        [
            Gap {
                from: 1_400.0,
                to: 1_475.0,
                at: 2_040.0
            },
            Gap {
                from: 1_525.0,
                to: 1_600.0,
                at: 2_040.0
            },
        ]
    );
    // After A, at the gap between A′ and A: left edge at 1500.
    let snap = targets.snap_box(at(1_497.0, 20.0), Axes::X);
    assert_eq!(snap.delta.x, 3.0);
    assert!(snap.matches.iter().any(|m| m.kind == TargetKind::Spacing
        && m.gaps[0]
            == Gap {
                from: 1_200.0,
                to: 1_300.0,
                at: 2_050.0
            }));
    // Before B, at the gap between B and B′: right edge at 1500.
    let snap = targets.snap_box(at(1_478.0, 25.0), Axes::X);
    assert_eq!(snap.delta.x, -3.0);
    assert!(snap.matches.iter().any(|m| m.kind == TargetKind::Spacing
        && m.gaps[1]
            == Gap {
                from: 1_700.0,
                to: 1_800.0,
                at: 2_050.0
            }));
    // A box wider than the space between A and B gets no middle target.
    let wide = targets.spacing_targets(at(1_420.0, 190.0), Axis::X);
    assert!(
        wide.iter()
            .all(|target| target.role != Role::Start || target.coord != 1_405.0)
    );
    // Spacing is for moves only.
    let snap = targets.snap_sides(
        at(1_472.0, 50.0),
        Sides {
            left: true,
            ..Sides::default()
        },
    );
    assert_eq!(snap.delta.x, 0.0);
    // And off without `snapObjects`.
    let options = ViewOptions {
        snap_objects: false,
        ..options
    };
    let targets = f.targets(&[], &options, &viewport);
    assert_eq!(targets.snap_box(at(1_472.0, 50.0), Axes::X).delta.x, 0.0);
}

#[test]
fn t10_every_coincident_match_with_its_span() {
    let mut f = fixture();
    f.rect(100.0, 200.0, 50.0, 50.0);
    f.rect(100.0, 600.0, 80.0, 20.0);
    f.guide(GuideAxis::Vertical, 100.0);
    let targets = f.targets(&[], &ViewOptions::default(), &whole());
    let snap = targets.snap_box(Rect::new(102.0, 400.0, 142.0, 440.0), Axes::X);
    assert_eq!(snap.delta.x, -2.0);
    let at_100: Vec<&Match> = snap.matches.iter().filter(|m| m.coord == 100.0).collect();
    assert_eq!(at_100.len(), 2);
    let guide = at_100.iter().find(|m| m.kind == TargetKind::Guide).unwrap();
    assert_eq!(guide.span, None);
    let nodes = at_100.iter().find(|m| m.kind == TargetKind::Node).unwrap();
    assert_eq!(nodes.span, Some((200.0, 620.0)));
    // The moved box's right edge lies on nothing; its center is not 125.
    assert!(snap.matches.iter().all(|m| m.axis == Axis::X));

    // The overlay: a canvas-high line for the guide, a span for the nodes.
    let mut out = OverlayList::default();
    overlay(&snap, &whole(), &mut out);
    assert!(out.items.contains(&OverlayItem::Line {
        from: Point::new(200.0, 0.0),
        to: Point::new(200.0, 2_000.0),
        color: smart_guide(),
    }));
    assert!(out.items.contains(&OverlayItem::Line {
        from: Point::new(200.0, 300.0),
        to: Point::new(200.0, 720.0),
        color: smart_guide(),
    }));
}

#[test]
fn t10_spacing_markers_and_the_item_limit() {
    let snap = Snap {
        delta: Vec2::ZERO,
        matches: vec![Match {
            axis: Axis::X,
            kind: TargetKind::Spacing,
            coord: 0.0,
            span: None,
            gaps: vec![
                Gap {
                    from: 10.0,
                    to: 20.0,
                    at: 5.0,
                };
                2
            ],
        }],
    };
    let mut out = OverlayList::default();
    overlay(&snap, &view(Point::ORIGIN, 2.0), &mut out);
    assert_eq!(out.items.len(), 6);
    assert_eq!(
        out.items[0],
        OverlayItem::Line {
            from: Point::new(20.0, 10.0),
            to: Point::new(40.0, 10.0),
            color: smart_guide(),
        }
    );
    assert_eq!(
        out.items[1],
        OverlayItem::Line {
            from: Point::new(20.0, 7.0),
            to: Point::new(20.0, 13.0),
            color: smart_guide(),
        }
    );
    let many = Snap {
        delta: Vec2::ZERO,
        matches: vec![snap.matches[0].clone(); 20],
    };
    let mut out = OverlayList::default();
    overlay(&many, &view(Point::ORIGIN, 1.0), &mut out);
    assert_eq!(out.items.len(), MAX_OVERLAY_ITEMS);
}

#[test]
fn t10_points_and_sides() {
    let mut f = fixture();
    f.rect(100.0, 200.0, 50.0, 50.0);
    f.guide(GuideAxis::Vertical, 403.0);
    let targets = f.targets(&[], &ViewOptions::default(), &whole());
    // A dragged guide snaps to nodes, never to other guides.
    let point = Point::new(401.0, 203.0);
    assert_eq!(
        targets.snap_point(point, Axes::BOTH, Kinds::ALL).delta,
        Vec2::new(2.0, -3.0)
    );
    assert_eq!(
        targets
            .snap_point(point, Axes::BOTH, Kinds::NOT_GUIDES)
            .delta,
        Vec2::new(0.0, -3.0)
    );
    // A resize snaps only the sides it drags.
    let bounds = Rect::new(20.0, 20.0, 152.0, 80.0);
    let right = Sides {
        right: true,
        ..Sides::default()
    };
    let snap = targets.snap_sides(bounds, right);
    assert_eq!(snap.delta, Vec2::new(-2.0, 0.0));
    assert_eq!(snap.matches[0].span, Some((20.0, 250.0)));
    let left = Sides {
        left: true,
        ..Sides::default()
    };
    assert_eq!(targets.snap_sides(bounds, left).delta, Vec2::ZERO);
}

/// Random rectangles in the artboard: `(x, y, w, h)`.
fn rects() -> impl Strategy<Value = Vec<(f64, f64, f64, f64)>> {
    prop::collection::vec(
        (0.0..900.0f64, 0.0..900.0f64, 1.0..200.0f64, 1.0..200.0f64),
        0..12,
    )
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn t11_corrections_are_bounded_and_exact(
        nodes in rects(),
        zoom in prop_oneof![Just(0.5), Just(1.0), Just(8.0), 0.1..20.0f64],
        boxes in prop::collection::vec(
            (-100.0..1_100.0f64, -100.0..1_100.0f64, 0.0..300.0f64, 0.0..300.0f64),
            1..8,
        ),
        off in any::<bool>(),
    ) {
        let mut f = fixture();
        for &(x, y, w, h) in &nodes {
            f.rect(x, y, w, h);
        }
        let options = ViewOptions {
            snapping: !off,
            // The grid's own lines are not targets of (a) – (c).
            pixel_grid: false,
            ..ViewOptions::default()
        };
        let viewport = Viewport {
            canvas_size: Size::new(1e5, 1e5),
            ..view(Point::new(-200.0, -200.0), zoom)
        };
        let targets = f.targets(&[], &options, &viewport);
        let t = THRESHOLD / zoom;
        for &(x, y, w, h) in &boxes {
            let bounds = Rect::new(x, y, x + w, y + h);
            let snap = targets.snap_box(bounds, Axes::BOTH);
            if off {
                prop_assert_eq!(&snap, &Snap::default());
                continue;
            }
            prop_assert!(snap.delta.x.abs() <= t && snap.delta.y.abs() <= t);
            let moved = bounds + snap.delta;
            let center = moved.center();
            for (axis, delta, lines) in [
                (Axis::X, snap.delta.x, [moved.x0, center.x, moved.x1]),
                (Axis::Y, snap.delta.y, [moved.y0, center.y, moved.y1]),
            ] {
                let matched: Vec<&Match> = snap.matches.iter().filter(|m| m.axis == axis).collect();
                if delta != 0.0 {
                    prop_assert!(!matched.is_empty());
                }
                for m in matched {
                    let on = |line: f64| (line - m.coord).abs() <= 1e-9;
                    prop_assert!(lines.iter().copied().any(on), "{m:?} {lines:?}");
                }
            }
            // With nothing in reach: unchanged.
            let far = Rect::new(1e5, 1e5, 1e5 + w, 1e5 + h);
            prop_assert_eq!(targets.snap_box(far, Axes::BOTH), Snap::default());
        }
    }
}
