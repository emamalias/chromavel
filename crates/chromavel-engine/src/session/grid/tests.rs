//! The grids in the overlay and the session's overlay order (SPEC-EDT-011
//! step 12; T-16).

use chromavel_core::{Affine, CommonPatch, GuideAxis, NodeId, Point, PropPatch};
use chromavel_render::OverlayItem;

use super::{layout_color, major_color, pixel_color};
use crate::protocol::{Command, SelectMode, SessionConfig, ViewOptionsPatch};
use crate::render::Viewport;
use crate::session::guides::guide_color;
use crate::session::snap::{GRID_MIN_SPACING, PIXEL_GRID_ZOOM, layout_step};
use crate::session::tools::accent;
use crate::session::{SequentialHost, Session};

/// A 1000 × 1000 artboard at the origin on an 800 × 600 canvas at zoom 1.
fn session() -> (Session, NodeId) {
    let mut session = Session::new(SessionConfig::default(), Box::new(SequentialHost::new()));
    let artboard = session
        .dispatch(Command::NewDocument {
            name: "Grid".to_owned(),
            page_name: "Page 1".to_owned(),
            artboard_name: "Artboard".to_owned(),
            artboard_size: [1000.0, 1000.0],
            background: None,
        })
        .unwrap()
        .created[0];
    session
        .dispatch(Command::SetCanvasSize {
            size: [800.0, 600.0],
            device_pixel_ratio: 1.0,
            pixel_size: [800, 600],
        })
        .unwrap();
    session.set_viewport(Viewport::new(Point::ORIGIN, 1.0));
    (session, artboard)
}

fn options(session: &mut Session, patch: ViewOptionsPatch) {
    session
        .dispatch(Command::SetViewOptions { options: patch })
        .unwrap();
}

fn grid_on(session: &mut Session) {
    options(
        session,
        ViewOptionsPatch {
            grid: Some(true),
            ..ViewOptionsPatch::default()
        },
    );
}

fn zoom(session: &mut Session, zoom: f64) {
    session.set_viewport(Viewport::new(Point::ORIGIN, zoom));
}

/// The overlay's line colors, back to front.
fn colors(session: &Session) -> Vec<chromavel_core::Color> {
    session
        .overlay()
        .items
        .iter()
        .filter_map(|item| match item {
            OverlayItem::Line { color, .. } => Some(*color),
            _ => None,
        })
        .collect()
}

fn count(session: &Session, color: chromavel_core::Color) -> usize {
    colors(session).iter().filter(|&&c| c == color).count()
}

/// TR-5: at most (w + h) / 8 + 4 lines per visible artboard and kind.
const LIMIT: usize = (800 + 600) / 8 + 4;

#[test]
fn t16_density_follows_the_8_px_limits() {
    assert_eq!(GRID_MIN_SPACING, 8.0);
    assert_eq!(layout_step(10.0, 10, 0.8), Some(10.0));
    assert_eq!(layout_step(10.0, 10, 0.79), Some(100.0));
    assert_eq!(layout_step(10.0, 10, 0.08), Some(100.0));
    assert_eq!(layout_step(10.0, 10, 0.079), None);
    assert_eq!(
        layout_step(10.0, 1, 0.79),
        None,
        "gridMajor 1 has no major line"
    );

    let (mut session, _) = session();
    assert!(colors(&session).is_empty(), "the grid is off by default");
    grid_on(&mut session);
    // Zoom 1: every 10 units over 800 × 600 page units, a major every 100.
    assert_eq!(count(&session, layout_color()), 81 + 61 - 9 - 7);
    assert_eq!(count(&session, major_color()), 9 + 7);
    // Zoom 0.8 (8 px): still every line, clipped to the artboard.
    zoom(&mut session, 0.8);
    assert_eq!(
        count(&session, layout_color()) + count(&session, major_color()),
        101 + 76
    );
    assert!(colors(&session).len() <= LIMIT);
    // Just below: only the major lines, all drawn as major.
    zoom(&mut session, 0.79);
    assert_eq!(count(&session, layout_color()), 0);
    assert_eq!(count(&session, major_color()), 11 + 8);
    zoom(&mut session, 0.08);
    assert_eq!(count(&session, major_color()), 11 + 11);
    zoom(&mut session, 0.079);
    assert!(colors(&session).is_empty(), "too dense: none");
}

#[test]
fn t16_grid_major_one_draws_no_major_line() {
    let (mut session, _) = session();
    options(
        &mut session,
        ViewOptionsPatch {
            grid: Some(true),
            grid_major: Some(1),
            grid_spacing: Some(50.0),
            ..ViewOptionsPatch::default()
        },
    );
    assert_eq!(count(&session, major_color()), 0);
    assert_eq!(count(&session, layout_color()), 17 + 13);
}

#[test]
fn t16_the_pixel_grid_from_zoom_8_and_not_just_below() {
    let (mut session, _) = session();
    zoom(&mut session, PIXEL_GRID_ZOOM - 0.01);
    assert_eq!(count(&session, pixel_color()), 0);
    zoom(&mut session, PIXEL_GRID_ZOOM);
    // 100 × 75 page units: a line at every whole unit.
    assert_eq!(count(&session, pixel_color()), 101 + 76);
    assert!(count(&session, pixel_color()) <= LIMIT);
    options(
        &mut session,
        ViewOptionsPatch {
            pixel_grid: Some(false),
            ..ViewOptionsPatch::default()
        },
    );
    assert_eq!(count(&session, pixel_color()), 0);
}

#[test]
fn t16_no_grid_on_a_rotated_artboard_or_outside_artboards() {
    let (mut session, artboard) = session();
    grid_on(&mut session);
    // Panned so that the artboard covers the left half of the canvas.
    session.set_viewport(Viewport::new(Point::new(600.0, 0.0), 1.0));
    let lines = count(&session, layout_color()) + count(&session, major_color());
    assert_eq!(lines, 41 + 61, "clipped to the artboard");
    session
        .dispatch(Command::SetProps {
            ids: Some(vec![artboard]),
            patch: PropPatch {
                common: CommonPatch {
                    transform: Some(Affine::rotate(0.3)),
                    ..CommonPatch::default()
                },
                ..PropPatch::default()
            },
        })
        .unwrap();
    session
        .dispatch(Command::Select {
            ids: Vec::new(),
            mode: SelectMode::Replace,
        })
        .unwrap();
    assert!(colors(&session).is_empty(), "not upright: no grid");
}

#[test]
fn t16_the_overlay_order_pixel_grid_layout_grid_guides_then_the_tool() {
    let (mut session, artboard) = session();
    grid_on(&mut session);
    session
        .dispatch(Command::AddGuide {
            axis: GuideAxis::Horizontal,
            position: Some(5.5),
        })
        .unwrap();
    session
        .dispatch(Command::Select {
            ids: vec![artboard],
            mode: SelectMode::Replace,
        })
        .unwrap();
    zoom(&mut session, PIXEL_GRID_ZOOM);
    let rank = |color| {
        if color == pixel_color() {
            0
        } else if color == layout_color() || color == major_color() {
            1
        } else if color == guide_color() {
            2
        } else {
            3
        }
    };
    let ranks: Vec<u8> = colors(&session).into_iter().map(rank).collect();
    assert!(ranks.is_sorted(), "back to front: {ranks:?}");
    assert!(ranks.contains(&0) && ranks.contains(&1) && ranks.contains(&2));
    assert!(
        colors(&session).contains(&accent()),
        "the selection's outline last"
    );
    // Guides hidden by the option.
    options(
        &mut session,
        ViewOptionsPatch {
            guides: Some(false),
            ..ViewOptionsPatch::default()
        },
    );
    assert_eq!(count(&session, guide_color()), 0);
    assert!(count(&session, pixel_color()) > 0);
}
