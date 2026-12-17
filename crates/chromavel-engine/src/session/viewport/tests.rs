//! SPEC-EDT-001 T-1 – T-5 (viewport math) and T-6 (the viewport commands and
//! input through the session).
#![allow(
    clippy::float_cmp,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "exact values are expected where asserted; test sizes are small and positive"
)]

use chromavel_core::{
    BlendMode, ExtensionMap, NodeKind, ParentRef, Point, Rect, ShapeData, ShapeGeometry, Size, Vec2,
};
use proptest::prelude::*;

use super::*;
use crate::protocol::{
    Command, EngineEvent, InputEvent, NewNode, SelectMode, SessionConfig, ViewModelPatch,
    ViewportState, WheelUnit, ZoomDirection, codes,
};
use crate::session::{SequentialHost, Session};

fn close(a: f64, b: f64, tolerance: f64) -> bool {
    (a - b).abs() <= tolerance * a.abs().max(b.abs()).max(1.0)
}

fn sized(width: f64, height: f64) -> Viewport {
    let mut view = Viewport::default();
    view.resize(Size::new(width, height), 1.0, (0, 0));
    view
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2_000))]

    /// T-1: the anchor stays fixed, and zooming back returns to the origin (TR-5).
    #[test]
    fn t1_zoom_about_keeps_the_anchor(
        ox in -5_000.0..5_000.0f64,
        oy in -5_000.0..5_000.0f64,
        start in MIN_ZOOM..MAX_ZOOM,
        target in MIN_ZOOM..MAX_ZOOM,
        ax in 0.0..2_000.0f64,
        ay in 0.0..2_000.0f64,
    ) {
        let mut view = sized(2_000.0, 2_000.0);
        view.origin = Point::new(ox, oy);
        view.zoom = start;
        let anchor = Point::new(ax, ay);
        let before = view.screen_to_page(anchor);
        view.zoom_about(anchor, target);
        let after = view.screen_to_page(anchor);
        prop_assert!(close(before.x, after.x, 1e-9) && close(before.y, after.y, 1e-9));
        let screen = view.page_to_screen(before);
        prop_assert!((screen.x - ax).abs() < 1e-6 && (screen.y - ay).abs() < 1e-6);

        view.zoom_about(anchor, start);
        prop_assert!((view.origin.x - ox).abs() < 1e-6, "{} vs {ox}", view.origin.x);
        prop_assert!((view.origin.y - oy).abs() < 1e-6, "{} vs {oy}", view.origin.y);
    }
}

/// T-2: clamped at both limits; the anchor is still respected.
#[test]
fn t2_zoom_is_clamped_at_both_limits() {
    let mut view = sized(800.0, 600.0);
    let anchor = Point::new(200.0, 100.0);
    let page = view.screen_to_page(anchor);
    view.zoom_about(anchor, 1_000.0);
    assert_eq!(view.zoom, MAX_ZOOM);
    assert!((view.page_to_screen(page) - anchor).hypot() < 1e-9);
    let origin = view.origin;
    // Beyond the limit again: nothing changes, no jitter.
    view.zoom_about(Point::new(700.0, 500.0), 2_000.0);
    assert_eq!(view.origin, origin);

    view.zoom_about(anchor, 0.0001);
    assert_eq!(view.zoom, MIN_ZOOM);
    assert!((view.page_to_screen(page) - anchor).hypot() < 1e-6);
    assert_eq!(clamp_zoom(-3.0), MIN_ZOOM);
}

/// T-3: padding and centering for wide, tall, tiny, zero-area and too-large targets.
#[test]
fn t3_fit_pads_and_centers() {
    let check = |target: Rect, zoom: f64| {
        let mut view = sized(800.0, 600.0);
        view.fit(target, FIT_PADDING, None);
        assert!(close(view.zoom, zoom, 1e-12), "{target:?}: {}", view.zoom);
        let center = view.page_to_screen(target.center());
        assert!((center - Point::new(400.0, 300.0)).hypot() < 1e-6);
        view
    };
    // Wide: the width limits, 48 px each side.
    let view = check(Rect::new(0.0, 0.0, 2_000.0, 100.0), 704.0 / 2_000.0);
    assert!(close(
        view.page_to_screen(Point::new(0.0, 0.0)).x,
        48.0,
        1e-12
    ));
    // Tall: the height limits.
    let view = check(Rect::new(-50.0, 10.0, 50.0, 1_010.0), 504.0 / 1_000.0);
    assert!(close(
        view.page_to_screen(Point::new(0.0, 10.0)).y,
        48.0,
        1e-12
    ));
    // Tiny: zoomed in up to the limit.
    check(Rect::new(5.0, 5.0, 5.5, 5.5), MAX_ZOOM);
    // Too large for the smallest zoom: clamped, centered.
    check(Rect::new(0.0, 0.0, 1e9, 1e9), MIN_ZOOM);
    // Zero area: a point is centered at the current zoom; a line fits its length.
    check(Rect::new(30.0, 40.0, 30.0, 40.0), 1.0);
    check(Rect::new(0.0, 0.0, 352.0, 0.0), 2.0);
    // A cap.
    let mut view = sized(800.0, 600.0);
    view.fit(Rect::new(0.0, 0.0, 10.0, 10.0), FIT_PADDING, Some(1.0));
    assert_eq!(view.zoom, 1.0);
    // No canvas: nothing.
    let mut view = Viewport::default();
    view.fit(Rect::new(0.0, 0.0, 10.0, 10.0), FIT_PADDING, None);
    assert_eq!(view, Viewport::default());
}

/// T-4: panning keeps 64 px of content visible, and a violating view may move back.
#[test]
fn t4_pan_keeps_content_visible() {
    let content = Rect::new(0.0, 0.0, 1_000.0, 500.0);
    let mut view = sized(800.0, 600.0);
    // Far to the left: the content's right edge stops 64 px inside the left edge.
    view.pan_by(Vec2::new(-10_000.0, 0.0), Some(content));
    assert!(close(
        view.page_to_screen(Point::new(1_000.0, 0.0)).x,
        PAN_KEEP,
        1e-12
    ));
    // Far down: the content's top edge stops 64 px above the bottom edge.
    view.pan_by(Vec2::new(0.0, 10_000.0), Some(content));
    assert!(close(
        view.page_to_screen(Point::new(0.0, 0.0)).y,
        600.0 - PAN_KEEP,
        1e-12
    ));
    // Inside the limit panning is free.
    let mut view = sized(800.0, 600.0);
    view.pan_by(Vec2::new(-100.0, 30.0), Some(content));
    assert_eq!(view.origin, Point::new(100.0, -30.0));
    // Content smaller than 64 px on screen must stay fully visible.
    let small = Rect::new(0.0, 0.0, 10.0, 10.0);
    let mut view = sized(800.0, 600.0);
    view.pan_by(Vec2::new(5_000.0, 5_000.0), Some(small));
    assert_eq!(
        view.page_to_screen(Point::new(10.0, 10.0)),
        Point::new(800.0, 600.0)
    );
    // Without content panning is unbounded.
    let mut view = sized(800.0, 600.0);
    view.pan_by(Vec2::new(1e6, 0.0), None);
    assert_eq!(view.origin.x, -1e6);
    // A view past the limit (after a zoom) may pan toward the content only.
    let mut view = sized(800.0, 600.0);
    view.origin = Point::new(5_000.0, 0.0);
    view.pan_by(Vec2::new(-100.0, 0.0), Some(content));
    assert_eq!(view.origin.x, 5_000.0, "away from the content");
    view.pan_by(Vec2::new(100.0, 0.0), Some(content));
    assert_eq!(view.origin.x, 4_900.0, "toward the content");
}

/// T-5: the stops up and down, from stops and from between them.
#[test]
fn t5_zoom_stops_step_up_and_down() {
    let mut zoom = MIN_ZOOM;
    let mut up = vec![zoom];
    while zoom < MAX_ZOOM {
        zoom = zoom_step(zoom, ZoomDirection::In);
        up.push(zoom);
    }
    assert_eq!(up, ZOOM_STOPS);
    let mut down = vec![zoom];
    while zoom > MIN_ZOOM {
        zoom = zoom_step(zoom, ZoomDirection::Out);
        down.push(zoom);
    }
    down.reverse();
    assert_eq!(down, ZOOM_STOPS);
    assert_eq!(zoom_step(0.9, ZoomDirection::In), 1.0);
    assert_eq!(zoom_step(0.9, ZoomDirection::Out), 0.75);
    assert_eq!(zoom_step(MAX_ZOOM, ZoomDirection::In), MAX_ZOOM);
    assert_eq!(zoom_step(MIN_ZOOM, ZoomDirection::Out), MIN_ZOOM);
    // A stop reached by arithmetic still counts as that stop.
    assert_eq!(zoom_step(0.1 * 10.0 / 3.0, ZoomDirection::In), 0.5);
}

// T-6: through the session.

fn new_document() -> Command {
    Command::NewDocument {
        name: "Poster".to_owned(),
        page_name: "Page 1".to_owned(),
        artboard_name: "Artboard".to_owned(),
        artboard_size: [1_000.0, 500.0],
        background: None,
    }
}

fn canvas(width: f64, height: f64, ratio: f64) -> Command {
    Command::SetCanvasSize {
        size: [width, height],
        device_pixel_ratio: ratio,
        pixel_size: [(width * ratio) as u32, (height * ratio) as u32],
    }
}

fn session_with(config: SessionConfig) -> Session {
    let mut session = Session::new(config, Box::new(SequentialHost::new()));
    session.dispatch(canvas(800.0, 600.0, 2.0)).unwrap();
    session.dispatch(new_document()).unwrap();
    session.drain_events();
    session
}

fn editor() -> Session {
    session_with(SessionConfig::default())
}

/// The zoom of the initial fit of the 1,000 × 500 artboard on 800 × 600.
const FIT: f64 = 704.0 / 1_000.0;

fn wheel(delta: [f64; 2], unit: WheelUnit, zoom_modifier: bool, shift: bool) -> InputEvent {
    InputEvent::Wheel {
        delta,
        unit,
        position: [200.0, 150.0],
        zoom_modifier,
        shift,
    }
}

fn zoom_to(zoom: f64) -> Command {
    Command::ZoomTo { zoom, anchor: None }
}

fn fit(target: FitTarget) -> Command {
    Command::ZoomToFit { target }
}

fn viewport_patches(session: &mut Session) -> Vec<ViewportState> {
    session
        .drain_events()
        .into_iter()
        .filter_map(|event| match event {
            EngineEvent::ViewModel {
                patch: ViewModelPatch::Viewport { state, .. },
            } => Some(state),
            _ => None,
        })
        .collect()
}

#[test]
fn t6_opening_a_document_fits_its_first_artboard() {
    let session = editor();
    let view = session.viewport();
    assert!(close(view.zoom, FIT, 1e-12));
    assert!((view.page_to_screen(Point::new(500.0, 250.0)) - view.center()).hypot() < 1e-9);
    assert_eq!(view.pixel_size, (1600, 1200));
    assert_eq!(view.device_pixel_ratio, 2.0);
}

#[test]
fn t6_the_initial_fit_waits_for_a_canvas_size() {
    let mut session = Session::new(SessionConfig::default(), Box::new(SequentialHost::new()));
    session.dispatch(new_document()).unwrap();
    assert_eq!(session.viewport().zoom, 1.0);
    session.dispatch(canvas(800.0, 600.0, 1.0)).unwrap();
    assert!(close(session.viewport().zoom, FIT, 1e-12));
    // Only once: a later resize keeps the center instead of fitting again.
    session.dispatch(zoom_to(3.0)).unwrap();
    session.dispatch(canvas(400.0, 300.0, 1.0)).unwrap();
    assert_eq!(session.viewport().zoom, 3.0);
}

#[test]
fn t6_zoom_modifier_wheel_zooms_about_the_pointer() {
    let mut session = editor();
    let anchor = Point::new(200.0, 150.0);
    let page = session.viewport().screen_to_page(anchor);
    session.handle_input(wheel([0.0, -10.0], WheelUnit::Pixels, true, false));
    let view = *session.viewport();
    assert!(close(view.zoom, FIT * 0.1f64.exp(), 1e-12));
    assert!((view.page_to_screen(page) - anchor).hypot() < 1e-9);
    // One mouse notch of 3 lines: about 12.5%.
    session.handle_input(wheel([0.0, -3.0], WheelUnit::Lines, true, false));
    let ratio = session.viewport().zoom / view.zoom;
    assert!((1.10..=1.15).contains(&ratio), "{ratio}");
    assert!((session.viewport().page_to_screen(page) - anchor).hypot() < 1e-9);
    // Down zooms out.
    session.handle_input(wheel([0.0, 3.0], WheelUnit::Lines, true, false));
    assert!(close(session.viewport().zoom, view.zoom, 1e-12));
}

#[test]
fn t6_plain_wheel_pans() {
    let mut session = editor();
    let origin = session.viewport().origin;
    // Scrolling down shows what is below.
    session.handle_input(wheel([0.0, 70.4], WheelUnit::Pixels, false, false));
    let moved = session.viewport().origin - origin;
    assert!(close(moved.y, 100.0, 1e-12) && moved.x == 0.0);
    // Lines are 40 px.
    session.handle_input(wheel([0.0, -1.0], WheelUnit::Lines, false, false));
    let moved = session.viewport().origin - origin;
    assert!(close(moved.y, 100.0 - 40.0 / FIT, 1e-12));
    // Shift turns a vertical delta horizontal.
    let before = session.viewport().origin;
    session.handle_input(wheel([0.0, 7.04], WheelUnit::Pixels, false, true));
    let moved = session.viewport().origin - before;
    assert!(close(moved.x, 10.0, 1e-12) && moved.y == 0.0);
    // Two axes pan both.
    let before = session.viewport().origin;
    session.handle_input(wheel([7.04, 7.04], WheelUnit::Pixels, false, false));
    let moved = session.viewport().origin - before;
    assert!(close(moved.x, 10.0, 1e-12) && close(moved.y, 10.0, 1e-12));
}

#[test]
fn t6_pinch_and_pan_drag() {
    let mut session = editor();
    let center = Point::new(600.0, 100.0);
    let page = session.viewport().screen_to_page(center);
    session.handle_input(InputEvent::Pinch {
        scale: 2.0,
        center: [600.0, 100.0],
    });
    assert!(close(session.viewport().zoom, 2.0 * FIT, 1e-12));
    assert!((session.viewport().page_to_screen(page) - center).hypot() < 1e-9);
    let before = session.viewport().page_to_screen(Point::new(500.0, 250.0));
    session.handle_input(InputEvent::Pan {
        delta: [30.0, -20.0],
    });
    let after = session.viewport().page_to_screen(Point::new(500.0, 250.0));
    assert!((after - before - Vec2::new(30.0, -20.0)).hypot() < 1e-9);
}

#[test]
fn t6_pan_by_respects_the_limit() {
    let mut session = editor();
    session
        .dispatch(Command::PanBy { delta: [-1e6, 0.0] })
        .unwrap();
    let right = session
        .viewport()
        .page_to_screen(Point::new(1_000.0, 0.0))
        .x;
    assert!(close(right, PAN_KEEP, 1e-9));
}

#[test]
fn t6_resize_keeps_the_center_point() {
    let mut session = editor();
    let center = session
        .viewport()
        .screen_to_page(session.viewport().center());
    session.dispatch(canvas(500.0, 900.0, 1.5)).unwrap();
    let view = session.viewport();
    assert!((view.screen_to_page(view.center()) - center).hypot() < 1e-9);
    assert!(close(view.zoom, FIT, 1e-12));
    assert_eq!(view.pixel_size, (750, 1350));
}

#[test]
fn t6_zoom_commands() {
    let mut session = editor();
    session
        .dispatch(Command::ZoomStep {
            direction: ZoomDirection::In,
            anchor: None,
        })
        .unwrap();
    assert_eq!(session.viewport().zoom, 0.75);
    session
        .dispatch(Command::ZoomBy {
            factor: 2.0,
            anchor: Some([0.0, 0.0]),
        })
        .unwrap();
    assert_eq!(session.viewport().zoom, 1.5);
    session.dispatch(zoom_to(1.0)).unwrap();
    assert_eq!(session.viewport().zoom, 1.0);
    for bad in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        let error = session
            .dispatch(Command::ZoomBy {
                factor: bad,
                anchor: None,
            })
            .unwrap_err();
        assert_eq!(error.code, codes::MALFORMED_MESSAGE);
    }
    let error = session.dispatch(canvas(-1.0, 10.0, 1.0)).unwrap_err();
    assert_eq!(error.code, codes::MALFORMED_MESSAGE);
}

#[test]
fn t6_fit_commands() {
    let mut session = editor();
    let doc = session.document().unwrap();
    let artboard = doc.children(ParentRef::Page(doc.pages()[0]))[0];
    // A small node inside the artboard.
    let dot = session
        .dispatch(Command::InsertNode {
            node: NewNode {
                name: "Dot".to_owned(),
                transform: [1.0, 0.0, 0.0, 1.0, 100.0, 100.0],
                opacity: 1.0,
                blend_mode: BlendMode::Normal,
                visible: true,
                locked: false,
                kind: NodeKind::Shape(ShapeData::new(
                    ShapeGeometry::Rectangle {
                        corner_radii: [0.0; 4],
                    },
                    Size::new(10.0, 10.0),
                )),
                extensions: ExtensionMap::new(),
            },
            parent: ParentRef::Node(artboard),
            index: None,
        })
        .unwrap()
        .created[0];
    session
        .dispatch(Command::Select {
            ids: vec![dot],
            mode: SelectMode::Replace,
        })
        .unwrap();
    // Fit selection: capped at 100% first, uncapped when invoked again.
    session.dispatch(fit(FitTarget::Selection)).unwrap();
    assert_eq!(session.viewport().zoom, 1.0);
    let center = session.viewport().page_to_screen(Point::new(105.0, 105.0));
    assert!((center - Point::new(400.0, 300.0)).hypot() < 1e-9);
    session.dispatch(fit(FitTarget::Selection)).unwrap();
    assert!(close(session.viewport().zoom, 50.4, 1e-12));
    // Fit artboard without an ID: the selected node's artboard.
    session
        .dispatch(fit(FitTarget::Artboard { id: None }))
        .unwrap();
    assert!(close(session.viewport().zoom, FIT, 1e-12));
    // Fit all: the same here.
    session.dispatch(zoom_to(5.0)).unwrap();
    session.dispatch(fit(FitTarget::All)).unwrap();
    assert!(close(session.viewport().zoom, FIT, 1e-12));
    // An ID that is not an artboard.
    let error = session
        .dispatch(fit(FitTarget::Artboard { id: Some(dot) }))
        .unwrap_err();
    assert_eq!(error.code, "op.node_not_found");
    // An empty selection: nothing changes.
    session
        .dispatch(Command::Select {
            ids: vec![],
            mode: SelectMode::Replace,
        })
        .unwrap();
    let before = *session.viewport();
    session.dispatch(fit(FitTarget::Selection)).unwrap();
    assert_eq!(*session.viewport(), before);
}

#[test]
fn t6_the_viewport_model_is_sent_when_the_view_changes() {
    let mut session = editor();
    session
        .dispatch(Command::ZoomTo {
            zoom: 2.0,
            anchor: Some([0.0, 0.0]),
        })
        .unwrap();
    let patches = viewport_patches(&mut session);
    assert_eq!(patches.len(), 1);
    assert_eq!(patches[0].zoom, 2.0);
    assert_eq!(patches[0].canvas_size, [800.0, 600.0]);
    assert_eq!(patches[0].visible.width, 400.0);
    // No change, no patch.
    session.dispatch(zoom_to(2.0)).unwrap();
    assert!(viewport_patches(&mut session).is_empty());
    session.handle_input(InputEvent::Pan { delta: [1.0, 0.0] });
    assert_eq!(viewport_patches(&mut session).len(), 1);
}

#[test]
fn t6_the_viewport_is_editor_state() {
    // Allowed in read-only sessions, and not recorded.
    let mut session = session_with(SessionConfig {
        read_only: true,
        ..SessionConfig::default()
    });
    session.dispatch(zoom_to(2.0)).unwrap();
    assert_eq!(session.viewport().zoom, 2.0);
    assert!(!session.history().state().can_undo);
    // So is the theme's pasteboard (T-0172), without a renderer too.
    session
        .dispatch(Command::SetPasteboard {
            color: chromavel_core::Color::BLACK,
        })
        .unwrap();
    assert!(!session.history().state().can_undo);

    // An active interaction stays active.
    let mut session = editor();
    session
        .dispatch(Command::BeginInteraction { interaction: 1 })
        .unwrap();
    session
        .dispatch(Command::ZoomStep {
            direction: ZoomDirection::Out,
            anchor: None,
        })
        .unwrap();
    session
        .dispatch(Command::PanBy { delta: [5.0, 5.0] })
        .unwrap();
    session
        .dispatch(Command::SetPasteboard {
            color: chromavel_core::Color::WHITE,
        })
        .unwrap();
    session
        .dispatch(Command::CancelInteraction { interaction: 1 })
        .unwrap();
}

#[test]
fn t6_input_without_a_document_and_malformed_input() {
    let mut session = Session::new(SessionConfig::default(), Box::new(SequentialHost::new()));
    session.handle_input(InputEvent::Pan { delta: [5.0, 5.0] });
    assert_eq!(session.viewport().origin, Point::ORIGIN);
    session.dispatch(zoom_to(3.0)).unwrap();
    assert_eq!(session.viewport().zoom, 1.0);

    let mut session = editor();
    session.handle_input(InputEvent::Pinch {
        scale: f64::NAN,
        center: [0.0, 0.0],
    });
    let notices: Vec<_> = session
        .drain_events()
        .into_iter()
        .filter_map(|event| match event {
            EngineEvent::Notice { notice } => Some(notice.code),
            _ => None,
        })
        .collect();
    assert_eq!(notices, [codes::MALFORMED_MESSAGE]);
}
