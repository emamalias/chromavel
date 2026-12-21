//! Golden-image tests (M1.6; testing-strategy.md, "Golden image tests").
//!
//! Each test renders a scene on the software adapter (Lavapipe) and compares it with
//! its reference in `tests/golden/`. They need Lavapipe, so plain `cargo test` skips
//! them; `just test-golden` runs them, and `just golden-update <name>` rewrites the
//! named references. On failure, the images are in `target/golden/<name>/`.

#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "test helpers: a failure fails the test"
)]

use std::time::{Duration, Instant};

use chromavel_cli::golden::{self, Harness, Tolerance};
use chromavel_cli::{image_file, script};
use chromavel_engine::core::{Affine, Color, CommonPatch, NodeId, PropPatch};
use chromavel_engine::protocol::Command;
use chromavel_engine::render::{
    AdapterPreference, ExportArea, Image, RenderMode, RenderRequest, Renderer, RendererConfig,
};

/// Edge length of the performance check (phase file, M1.6 "Performance").
const LARGE_SIZE_PX: u32 = 1024;
/// Budget for rendering and comparing the large image once the adapter is ready.
const LARGE_BUDGET: Duration = Duration::from_secs(1);

#[path = "support/reference_images.rs"]
mod reference_images;

fn check_driver(adapter: &str, driver: &str) {
    eprintln!("golden adapter: {adapter} ({driver})");
    // CI names the pinned adapter, so that an unnoticed upgrade cannot change the references.
    if let Ok(expected) = std::env::var("CHROMAVEL_GOLDEN_DRIVER") {
        assert!(
            driver.contains(&expected),
            "golden adapter is {driver}, not the pinned {expected}"
        );
    }
}

/// Renders the scene script `tests/golden/scenes/<scene>.json` in screen mode on the
/// software adapter, `size_css_px` square at `device_pixel_ratio`.
fn render_scene(scene: &str, size_css_px: u32, device_pixel_ratio: f64) -> Image {
    render_scene_with(scene, size_css_px, device_pixel_ratio, false)
}

/// [`render_scene`], with the select tool's overlay for the script's selection when
/// `overlay` is set (SPEC-EDT-002 T-25).
fn render_scene_with(
    scene: &str,
    size_css_px: u32,
    device_pixel_ratio: f64,
    overlay: bool,
) -> Image {
    let path = format!(
        "{}/../../tests/golden/scenes/{scene}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let json = std::fs::read_to_string(&path).unwrap();
    render_script(&json, size_css_px, device_pixel_ratio, overlay)
}

/// [`render_scene_with`] for a script given as text.
fn render_script(json: &str, size_css_px: u32, device_pixel_ratio: f64, overlay: bool) -> Image {
    let mut scripted = script::run(json).unwrap();
    let document = scripted.session.document().unwrap();
    let mut renderer =
        Renderer::headless(AdapterPreference::Software, RendererConfig::default()).unwrap();
    let info = renderer.info();
    check_driver(&info.adapter, &info.driver);
    scripted
        .host
        .upload_images(&mut renderer, document)
        .unwrap();
    let size_px = (f64::from(size_css_px) * device_pixel_ratio).round();
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "small sizes"
    )]
    let size_px = size_px as u32;
    renderer.resize(size_px, size_px, device_pixel_ratio);
    if overlay {
        let view = scripted.view.unwrap();
        scripted.session.set_viewport(view);
        renderer.set_overlay(scripted.session.overlay().clone());
    }
    let document = scripted.session.document().unwrap();
    renderer
        .render_to_image(&RenderRequest {
            document,
            page: scripted.session.active_page().unwrap(),
            mode: RenderMode::Screen {
                viewport: scripted.view.unwrap(),
            },
            text: scripted.session.typesetter(),
            adjustments: scripted.session.adjustments(),
            unadjusted: chromavel_engine::render::NO_NODES,
        })
        .unwrap()
        .wait()
        .unwrap()
}

/// Renders `scene` and checks it against the reference `name`.
fn check_scene(name: &str, scene: &str, size_css_px: u32, device_pixel_ratio: f64) -> Image {
    check_scene_within(
        name,
        scene,
        size_css_px,
        device_pixel_ratio,
        Tolerance::SAME_BACKEND,
    )
}

/// [`check_scene`] with a given tolerance.
fn check_scene_within(
    name: &str,
    scene: &str,
    size_css_px: u32,
    device_pixel_ratio: f64,
    tolerance: Tolerance,
) -> Image {
    let image = render_scene(scene, size_css_px, device_pixel_ratio);
    if let Err(failure) = Harness::for_repository().check(name, &image, tolerance) {
        panic!("{name}: {failure}");
    }
    image
}

fn pixel(image: &Image, x: u32, y: u32) -> [u8; 4] {
    let offset = ((y * image.width + x) * 4) as usize;
    image.rgba[offset..offset + 4].try_into().unwrap()
}

/// Asserts that `actual` is within `tolerance` code values of `expected` per channel.
fn assert_near(actual: [u8; 4], expected: [u8; 4], tolerance: u8, what: &str) {
    assert!(
        actual
            .iter()
            .zip(expected)
            .all(|(a, e)| a.abs_diff(e) <= tolerance),
        "{what}: {actual:?}, expected {expected:?} ± {tolerance}"
    );
}

/// Edge of the compositor scenes' targets; the scenes' views put the page origin at 28.
const SCENE_SIZE_PX: u32 = 256;
/// The page-to-pixel offset of the scenes' views.
const SCENE_OFFSET_PX: u32 = 28;
/// The default pasteboard, `#E5E5E5`.
const PASTEBOARD: [u8; 4] = [0xE5, 0xE5, 0xE5, 0xFF];

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn compositor_order() {
    // SPEC-RND-001 T-1.
    check_scene("order", "order", SCENE_SIZE_PX, 1.0);
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn the_page_active_when_a_script_ends_is_drawn() {
    // SPEC-EDT-012 T-16: the second page, whose square is blue, not the first.
    let image = check_scene("page-second", "page-second", SCENE_SIZE_PX, 1.0);
    // The first page's red square is at 48 – 148, the blue one at 108 – 208.
    assert_eq!(pixel(&image, 60, 60), [255; 4]);
    assert_near(pixel(&image, 200, 200), [38, 77, 230, 255], 1, "blue");
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn a_node_dragged_into_a_rotated_artboard_is_clipped_by_it() {
    // SPEC-EDT-012 T-16: the rectangle is at (103, 69) – (163, 109), its center
    // inside the second artboard, turned by 90 degrees, at (125, 30) – (205, 150).
    let image = check_scene(
        "artboards-reparent",
        "artboards-reparent",
        SCENE_SIZE_PX,
        1.0,
    );
    let at = |x: u32, y: u32| pixel(&image, x + SCENE_OFFSET_PX, y + SCENE_OFFSET_PX);
    assert_near(at(155, 90), [242, 140, 26, 255], 1, "inside the second");
    // The pasteboard, in the artboard's shadow.
    let [red, green, blue, _] = at(122, 90);
    assert!(red == green && green == blue, "clipped by the second");
    assert_eq!(at(45, 100), [255; 4], "gone from the first");
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn compositor_nested_transforms() {
    // SPEC-RND-001 T-2.
    check_scene("nested-transforms", "nested-transforms", SCENE_SIZE_PX, 1.0);
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn compositor_clipping() {
    // SPEC-RND-001 T-3: the child reaches past both artboards' right edges.
    let image = check_scene("clipping", "clipping", SCENE_SIZE_PX, 1.0);
    let at = |x: u32, y: u32| pixel(&image, x + SCENE_OFFSET_PX, y + SCENE_OFFSET_PX);
    assert_eq!(at(100, 100), PASTEBOARD, "clip on: cut at the artboard");
    assert_eq!(at(70, 100)[..3], [0xE6, 0x26, 0x1A], "clip on: inside");
    assert_eq!(
        at(210, 100)[..3],
        [0xE6, 0x26, 0x1A],
        "clip off: beyond the edge"
    );
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn compositor_group_opacity() {
    // SPEC-RND-001 T-4: in the group the green covers the red and then the whole fades;
    // separately, the red shows through the green.
    let image = check_scene("group-opacity", "group-opacity", SCENE_SIZE_PX, 1.0);
    let at = |x: u32, y: u32| pixel(&image, x + SCENE_OFFSET_PX, y + SCENE_OFFSET_PX);
    // Green (26, 179, 64) at 50% over white.
    let flattened = at(55, 85);
    assert_near(flattened, [140, 217, 160, 255], 2, "group at 50%");
    // Red (230, 38, 26) at 50% over white, then green at 50% over that.
    let separate = at(155, 85);
    assert_near(separate, [134, 163, 103, 255], 2, "children at 50%");
    assert!(
        flattened[1].abs_diff(separate[1]) > 40,
        "{flattened:?} vs {separate:?}"
    );
    // Where only the red lies, both are red at 50% over white.
    assert_eq!(at(20, 50), at(120, 50));
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn compositor_premultiplied_gamma_space() {
    // SPEC-RND-001 T-5: red (1, 0, 0) at 50% over blue (0, 0, 1) is (0.5, 0, 0.5) in
    // gamma-encoded values: 127.5 rounds to 127 or 128 per channel.
    let image = check_scene("premultiplied", "premultiplied", SCENE_SIZE_PX, 1.0);
    let at = |x: u32, y: u32| pixel(&image, x + SCENE_OFFSET_PX, y + SCENE_OFFSET_PX);
    assert_eq!(at(30, 100), [0, 0, 255, 255], "blue");
    assert_near(at(65, 100), [128, 0, 128, 255], 1, "50% opacity");
    assert_near(at(135, 100), [128, 0, 128, 255], 1, "50% alpha");
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn shapes_fill_stroke_and_both() {
    // SPEC-VEC-001 T-4: five geometries in three rows.
    let image = check_scene("shapes", "shapes", SCENE_SIZE_PX, 1.0);
    let at = |x: u32, y: u32| pixel(&image, x + SCENE_OFFSET_PX, y + SCENE_OFFSET_PX);
    let (orange, blue, white) = ([242, 140, 26, 255], [26, 51, 153, 255], [255; 4]);
    // Row 1, fill only: the ellipse's center, and the line's empty cell.
    assert_near(at(62, 28), orange, 1, "filled ellipse");
    assert_eq!(at(102, 28), white, "a line is never filled");
    // Row 2, stroke only: the rectangle's left edge is blue, its middle white.
    assert_near(at(6, 92), blue, 1, "stroked rectangle edge");
    assert_eq!(at(22, 92), white, "unfilled rectangle");
    // Row 3, both: the stroke over the fill.
    assert_near(at(6, 156), blue, 1, "stroke over fill");
    assert_near(at(22, 156), orange, 1, "fill");
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn shapes_caps_and_joins() {
    // SPEC-VEC-001 T-5.
    let image = check_scene("caps-joins", "caps-joins", SCENE_SIZE_PX, 1.0);
    let at = |x: u32, y: u32| pixel(&image, x + SCENE_OFFSET_PX, y + SCENE_OFFSET_PX);
    let blue = [26, 51, 153, 255];
    // Butt caps end at x = 40; square caps reach 35.
    assert_eq!(at(37, 20), [255; 4], "butt cap");
    assert_near(at(37, 68), blue, 1, "square cap");
    // A round cap covers the point on its axis but not the corner beyond.
    assert_near(at(36, 44), blue, 1, "round cap");
    assert_eq!(at(35, 39), [255; 4], "round cap corner");
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn shapes_edge_cases() {
    // SPEC-VEC-001 T-6.
    let image = check_scene("shape-edges", "shape-edges", SCENE_SIZE_PX, 1.0);
    let at = |x: u32, y: u32| pixel(&image, x + SCENE_OFFSET_PX, y + SCENE_OFFSET_PX);
    // A zero-width rectangle with a 4 px stroke is a 4 px line.
    assert_near(at(30, 70), [26, 51, 153, 255], 1, "degenerate rectangle");
    // Radii beyond half the side: a circle, whose box corner stays white.
    assert_near(at(150, 50), [26, 153, 140, 255], 1, "circle center");
    assert_eq!(at(122, 22), [255; 4], "circle corner");
    // The shape under one pixel is still faintly visible.
    let tiny = at(60, 150);
    assert!(tiny[0] < 255 && tiny[0] > 200, "{tiny:?}");
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn shapes_rotated_and_flipped() {
    // SPEC-VEC-001 T-7. Lavapipe versions sample the rotated and flipped atlas content
    // differently: Mesa 24.0.5 (the pinned reference) and 26.3 differ by one code value
    // on 132 of 65,536 pixels, so one code value per channel does not count here.
    let sampled = Tolerance {
        channel: 1,
        ..Tolerance::SAME_BACKEND
    };
    check_scene_within(
        "shape-transforms",
        "shape-transforms",
        SCENE_SIZE_PX,
        1.0,
        sampled,
    );
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn compositor_device_pixel_ratios() {
    // SPEC-RND-001 T-6: the same 128 CSS px view at ratios 1, 1.5 and 2.
    for (name, ratio) in [("hidpi-1x", 1.0), ("hidpi-1.5x", 1.5), ("hidpi-2x", 2.0)] {
        let image = check_scene(name, "hidpi", 128, ratio);
        let expected = render_scene("hidpi", 128, ratio);
        assert_eq!(
            (image.width, image.height),
            (expected.width, expected.height)
        );
        assert_eq!(f64::from(image.width), 128.0 * ratio);
    }
}

/// Darkness of a pixel over white: 0 (white) to 255 (black), from its green channel.
fn ink(image: &Image, x: u32, y: u32) -> u8 {
    255 - pixel(image, x, y)[1]
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn text_latin_paragraphs() {
    // SPEC-TYP-001 T-6: alignment, both box modes and the bundled families.
    let image = check_scene("text-latin", "text-latin", 400, 1.0);
    // Pixels of the scene are page units + 10. Every text draws ink in its box.
    let inked = |x0: u32, y0: u32, x1: u32, y1: u32| {
        (y0..y1).any(|y| (x0..x1).any(|x| ink(&image, x, y) > 128))
    };
    assert!(inked(26, 22, 250, 60), "heading");
    // Start-aligned lines begin at the box's left edge, end-aligned lines end at its
    // right edge; the centered paragraph's first line has margins on both sides.
    assert!(inked(26, 70, 30, 84), "start: left edge");
    assert!(inked(192, 150, 196, 164), "end: right edge");
    assert!(
        !inked(206, 70, 209, 84) && inked(209, 70, 376, 84),
        "center"
    );
    assert!(inked(26, 230, 200, 250), "serif");
    assert!(inked(206, 230, 376, 250), "mono");
    // Auto width never wraps: the first line runs past 150 units.
    assert!(inked(150, 260, 200, 276), "auto width");
    // Outside the texts, the artboard stays white.
    assert_eq!(pixel(&image, 380, 300), WHITE);
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn text_scripts() {
    // SPEC-TYP-001 T-7: each line draws ink through its bundled fallback.
    let image = check_scene("text-scripts", "text-scripts", 400, 1.0);
    let inked = |x0: u32, y0: u32, x1: u32, y1: u32| {
        (y0..y1).any(|y| (x0..x1).any(|x| ink(&image, x, y) > 128))
    };
    for (name, top) in [
        ("arabic", 22),
        ("hebrew", 62),
        ("devanagari", 102),
        ("cjk", 150),
        ("mixed", 200),
        ("emoji", 250),
    ] {
        assert!(inked(26, top, 300, top + 30), "{name}");
    }
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn text_missing_family_and_glyph() {
    // SPEC-TYP-001 T-8: the missing family draws in Inter; the uncovered character
    // is a hollow box between "A" and "B".
    let image = check_scene("text-missing", "text-missing", SCENE_SIZE_PX, 1.0);
    let row = 62 + 18;
    let inked: Vec<u32> = (26..140).filter(|&x| ink(&image, x, row) > 128).collect();
    assert!(inked.len() > 6, "the line draws: {inked:?}");
    assert!(
        (22..50).any(|y| ink(&image, 40, y) > 128),
        "missing family in Inter"
    );
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn text_at_25_percent() {
    // SPEC-TYP-001 T-9: small text is drawn at its own scale, smooth and present.
    let image = check_scene("text-zoom-25", "text-zoom-25", SCENE_SIZE_PX, 1.0);
    let darkest = (118..140)
        .flat_map(|y| (118..140).map(move |x| (x, y)))
        .map(|(x, y)| ink(&image, x, y))
        .max()
        .unwrap();
    assert!(darkest > 100, "the glyphs show: {darkest}");
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn text_at_800_percent_is_sharp() {
    // SPEC-TYP-001 T-9, FR-13: magnified 8×, edges are re-rasterized, so a scanline
    // crosses from white to full ink within about two pixels, as at 100%.
    let image = check_scene("text-zoom-800", "text-zoom-800", SCENE_SIZE_PX, 1.0);
    let mut edges = 0;
    for y in [100, 140, 180] {
        let row: Vec<u8> = (0..SCENE_SIZE_PX).map(|x| ink(&image, x, y)).collect();
        // The ink color's green is 0.12: full coverage is 224.
        assert!(row.iter().any(|&v| v >= 220), "solid ink on row {y}");
        // Every run of partial coverage between white and ink is at most 3 pixels.
        let mut partial = 0;
        for &v in &row {
            if (16..208).contains(&v) {
                partial += 1;
                assert!(partial <= 3, "soft edge on row {y}: {row:?}");
            } else {
                if partial > 0 {
                    edges += 1;
                }
                partial = 0;
            }
        }
    }
    assert!(edges >= 4, "edges crossed: {edges}");
}

/// Renders the image scene `name` and checks it against its reference.
fn check_image(name: &str, tolerance: Tolerance) -> Image {
    let image = render_scene(name, SCENE_SIZE_PX, 1.0);
    if let Err(failure) = Harness::for_repository().check(name, &image, tolerance) {
        panic!("{name}: {failure}");
    }
    image
}

const BLACK: [u8; 4] = [0, 0, 0, 255];
const WHITE: [u8; 4] = [255, 255, 255, 255];
const IMAGE_RED: [u8; 4] = [230, 40, 30, 255];
const IMAGE_BLUE: [u8; 4] = [40, 80, 230, 255];

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn image_at_100_percent() {
    // SPEC-AST-001 T-5: texel for pixel; the image spans 96 – 160.
    let image = check_image("image-100", Tolerance::SAME_BACKEND);
    assert_eq!(pixel(&image, 96, 96), BLACK);
    assert_eq!(pixel(&image, 97, 96), WHITE);
    assert_eq!(pixel(&image, 127, 127), BLACK);
    assert_eq!(pixel(&image, 140, 100), IMAGE_RED);
    assert_eq!(pixel(&image, 159, 140), IMAGE_BLUE);
    // The half-transparent yellow band over the white artboard, premultiplied.
    assert_near(pixel(&image, 140, 150), [252, 232, 137, 255], 2, "yellow");
    assert_eq!(pixel(&image, 94, 94), WHITE);
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn image_at_25_percent_is_not_aliased() {
    // SPEC-AST-001 T-5, FR-11: at a quarter, the checkerboard samples its mip chain
    // and shows an even gray; the image spans 120 – 136.
    let image = check_image("image-25", Tolerance::SAME_BACKEND);
    for y in 120..136 {
        for x in 120..128 {
            assert_near(pixel(&image, x, y), [128, 128, 128, 255], 6, "checkerboard");
        }
    }
    assert_near(pixel(&image, 132, 121), IMAGE_RED, 2, "red");
    assert_near(pixel(&image, 132, 130), IMAGE_BLUE, 2, "blue");
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn image_at_400_percent() {
    // SPEC-AST-001 T-5: magnified with bilinear filtering; the image fills the target.
    // Lavapipe versions round bilinear weights differently: Mesa 24.0.5 (the pinned
    // reference) and 26.3 differ by one code value on 889 of 65,536 pixels, so one code
    // value per channel does not count here.
    let magnified = Tolerance {
        channel: 1,
        ..Tolerance::SAME_BACKEND
    };
    let image = check_image("image-400", magnified);
    assert_eq!(pixel(&image, 1, 1), BLACK);
    assert_eq!(pixel(&image, 200, 30), IMAGE_RED);
    assert_eq!(pixel(&image, 200, 160), IMAGE_BLUE);
}

/// The image scene `scene` without its pixels: every image asset marked missing, or
/// still loading; in screen mode, or exported at `export` scale (SPEC-EDT-009 T-19).
fn render_unloaded(scene: &str, missing: bool, export: Option<f64>) -> Image {
    let path = format!(
        "{}/../../tests/golden/scenes/{scene}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let scripted = script::run(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let document = scripted.session.document().unwrap();
    let mut renderer =
        Renderer::headless(AdapterPreference::Software, RendererConfig::default()).unwrap();
    let info = renderer.info();
    check_driver(&info.adapter, &info.driver);
    if missing {
        for asset in document.assets() {
            renderer.set_asset_missing(asset.hash(), true);
        }
    }
    let page = document.pages()[0];
    let mode = match export {
        Some(scale) => RenderMode::Export {
            area: ExportArea::Artboard(document.page(page).unwrap().children()[0]),
            scale,
            background: None,
            omit_artboard_background: false,
            tile: None,
        },
        None => {
            renderer.resize(SCENE_SIZE_PX, SCENE_SIZE_PX, 1.0);
            RenderMode::Screen {
                viewport: scripted.view.unwrap(),
            }
        }
    };
    renderer
        .render_to_image(&RenderRequest {
            document,
            page,
            mode,
            text: scripted.session.typesetter(),
            adjustments: scripted.session.adjustments(),
            unadjusted: chromavel_engine::render::NO_NODES,
        })
        .unwrap()
        .wait()
        .unwrap()
}

/// The placeholder's fill (SPEC-AST-001 FR-10) and the icon's ink over it.
const PLACEHOLDER: [u8; 4] = [196, 196, 196, 255];
const ICON_INK: [u8; 4] = [96, 96, 96, 255];

fn check_unloaded(name: &str, image: &Image) {
    if let Err(failure) = Harness::for_repository().check(name, image, Tolerance::SAME_BACKEND) {
        panic!("{name}: {failure}");
    }
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn a_missing_image_carries_the_icon() {
    // SPEC-EDT-009 T-19, FR-74: the 64 × 64 node at 96 – 160 shows the icon at half its
    // side, 32 px, centered: the diagonal through the center, the placeholder around it.
    let image = render_unloaded("image-100", true, None);
    check_unloaded("image-missing", &image);
    assert_near(
        pixel(&image, 128, 128),
        ICON_INK,
        8,
        "the diagonal at the center",
    );
    assert_eq!(pixel(&image, 100, 100), PLACEHOLDER);
    assert_eq!(pixel(&image, 110, 150), PLACEHOLDER);
    // Nothing of the icon outside its 32 px square.
    for y in 96..160 {
        for x in [96, 97, 110, 145, 158, 159] {
            assert_eq!(pixel(&image, x, y), PLACEHOLDER, "({x}, {y})");
        }
    }
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn a_small_missing_image_carries_a_small_icon() {
    // SPEC-EDT-009 T-19: at 25 % the node is 16 px (120 – 136) and its icon 8 px.
    let image = render_unloaded("image-25", true, None);
    check_unloaded("image-missing-small", &image);
    assert_eq!(pixel(&image, 121, 121), PLACEHOLDER);
    assert_eq!(pixel(&image, 134, 134), PLACEHOLDER);
    let center = pixel(&image, 128, 128);
    assert!(
        center[0] < PLACEHOLDER[0],
        "the icon at the center: {center:?}"
    );
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn a_missing_image_carries_the_icon_in_export() {
    // SPEC-EDT-009 T-19: exported at 4×, the 256 px node's icon is 48 px, its limit:
    // the image spans 272 – 528 of the 800 px artboard, its center at 400.
    let image = render_unloaded("image-100", true, Some(4.0));
    check_unloaded("image-missing-export", &image);
    assert_eq!((image.width, image.height), (800, 800));
    assert_near(
        pixel(&image, 400, 400),
        ICON_INK,
        8,
        "the diagonal at the center",
    );
    assert_eq!(pixel(&image, 400 - 30, 400 + 30), PLACEHOLDER);
    assert_eq!(pixel(&image, 300, 300), PLACEHOLDER);
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn a_loading_image_shows_the_plain_placeholder() {
    // SPEC-EDT-009 T-19: an image still loading draws no icon.
    let image = render_unloaded("image-100", false, None);
    for y in 96..160 {
        for x in 96..160 {
            assert_eq!(pixel(&image, x, y), PLACEHOLDER, "({x}, {y})");
        }
    }
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn rendering_and_comparing_1024_pixels_takes_under_a_second() {
    // The shapes scene at 4×: 1024 × 1024 device pixels.
    let path = format!(
        "{}/../../tests/golden/scenes/shapes.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let scripted = script::run(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let document = scripted.session.document().unwrap();
    let mut renderer =
        Renderer::headless(AdapterPreference::Software, RendererConfig::default()).unwrap();
    let info = renderer.info();
    check_driver(&info.adapter, &info.driver);
    renderer.resize(LARGE_SIZE_PX, LARGE_SIZE_PX, 4.0);
    let request = RenderRequest {
        document,
        page: document.pages()[0],
        mode: RenderMode::Screen {
            viewport: scripted.view.unwrap(),
        },
        text: scripted.session.typesetter(),
        adjustments: scripted.session.adjustments(),
        unadjusted: chromavel_engine::render::NO_NODES,
    };
    let mut render = || {
        // Each frame draws everything again, as a golden test's fresh renderer does.
        renderer.invalidate();
        renderer.render_to_image(&request).unwrap().wait().unwrap()
    };
    let reference = render();
    let path =
        std::env::temp_dir().join(format!("chromavel-golden-large-{}.png", std::process::id()));
    image_file::write_png(&path, &reference).unwrap();

    // What a golden test does: render, read the reference, compare.
    let start = Instant::now();
    let image = render();
    let expected = image_file::read_png(&path).unwrap();
    let difference = golden::compare(&expected, &image, Tolerance::SAME_BACKEND).unwrap();
    let elapsed = start.elapsed();
    std::fs::remove_file(&path).unwrap();

    eprintln!("1024 × 1024 render and compare: {elapsed:?}");
    assert!(difference.passes(Tolerance::SAME_BACKEND), "{difference}");
    assert!(elapsed < LARGE_BUDGET, "took {elapsed:?}");
}

/// Exports the first artboard of `scene` at `scale` on the software adapter.
fn export_scene(scene: &str, scale: f64, background: Option<Color>) -> Image {
    let path = format!(
        "{}/../../tests/golden/scenes/{scene}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let scripted = script::run(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let document = scripted.session.document().unwrap();
    let page = document.pages()[0];
    let artboard = document.page(page).unwrap().children()[0];
    let mut renderer =
        Renderer::headless(AdapterPreference::Software, RendererConfig::default()).unwrap();
    let info = renderer.info();
    check_driver(&info.adapter, &info.driver);
    renderer
        .render_to_image(&RenderRequest {
            document,
            page,
            mode: RenderMode::Export {
                area: ExportArea::Artboard(artboard),
                scale,
                background,
                omit_artboard_background: false,
                tile: None,
            },
            text: scripted.session.typesetter(),
            adjustments: scripted.session.adjustments(),
            unadjusted: chromavel_engine::render::NO_NODES,
        })
        .unwrap()
        .wait()
        .unwrap()
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn compositor_export_transparent() {
    // SPEC-RND-001 T-7: the artboard alone, at twice its size, with a transparent
    // background; the pixels are premultiplied.
    let image = export_scene("export", 2.0, None);
    assert_eq!((image.width, image.height), (200, 200));
    if let Err(failure) =
        Harness::for_repository().check("export-transparent", &image, Tolerance::SAME_BACKEND)
    {
        panic!("export-transparent: {failure}");
    }
    let at = |x: u32, y: u32| pixel(&image, x * 2 + 1, y * 2 + 1);
    assert_eq!(at(2, 2), [0, 0, 0, 0], "transparent background");
    assert_eq!(at(15, 15), [0, 0, 255, 255], "opaque blue");
    assert_near(at(90, 50), [128, 0, 0, 128], 1, "red at 50% alone");
    assert_near(at(40, 40), [128, 0, 128, 255], 1, "red at 50% over blue");
    // The other artboard overlaps the exported one's bottom right, and is left out.
    assert_eq!(at(95, 95), [0, 0, 0, 0], "other artboard");
    // With a background color, transparent areas take it.
    let filled = export_scene("export", 1.0, Some(Color::WHITE));
    assert_eq!((filled.width, filled.height), (100, 100));
    assert_eq!(pixel(&filled, 2, 2), [255, 255, 255, 255]);
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn viewport_at_37_percent() {
    // SPEC-EDT-001 T-9: a zoom between stops draws the whole scene, scaled and smooth;
    // the filled ellipse at page (62, 28) is at ((62 + 246) × 0.37, (28 + 246) × 0.37).
    let image = check_scene("viewport-37", "viewport-37", SCENE_SIZE_PX, 1.0);
    assert_near(
        pixel(&image, 114, 101),
        [242, 140, 26, 255],
        2,
        "filled ellipse",
    );
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn viewport_at_333_percent_is_sharp() {
    // SPEC-EDT-001 T-9: magnified 3.33×, the filled ellipse at page (62, 28) is at
    // ((62 − 50) × 3.33, (28 − 10) × 3.33), and its edge is re-rasterized: a row
    // through it crosses from white to orange within about two pixels.
    let image = check_scene("viewport-333", "viewport-333", SCENE_SIZE_PX, 1.0);
    assert_near(
        pixel(&image, 40, 60),
        [242, 140, 26, 255],
        1,
        "filled ellipse",
    );
    let blue: Vec<u8> = (0..SCENE_SIZE_PX)
        .map(|x| pixel(&image, x, 60)[2])
        .collect();
    let partial = blue.iter().filter(|&&v| (40..=240).contains(&v)).count();
    assert!(partial <= 6, "soft edges on row 60: {blue:?}");
}

/// Renders `scene` with the select tool's overlay and checks it against the
/// reference of the same name.
fn check_overlay_scene(scene: &str) {
    let image = render_scene_with(scene, SCENE_SIZE_PX, 1.0, true);
    if let Err(failure) = Harness::for_repository().check(scene, &image, Tolerance::SAME_BACKEND) {
        panic!("{scene}: {failure}");
    }
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn overlay_of_a_rotated_node() {
    // SPEC-EDT-002 T-25.
    check_overlay_scene("overlay-rotated");
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn overlay_of_a_multi_selection() {
    // SPEC-EDT-002 T-25.
    check_overlay_scene("overlay-multi");
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn overlay_of_a_small_selection_hides_edge_handles() {
    // SPEC-EDT-002 T-25, FR-34.
    check_overlay_scene("overlay-small");
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn overlay_after_resizing_a_multi_selection_with_a_rotated_member() {
    // SPEC-EDT-002 T-25, FR-23.
    check_overlay_scene("overlay-resize");
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn overlay_of_a_snapped_move_in_progress() {
    // SPEC-EDT-011 T-15, FR-39: smart guides, a matched guide and the
    // equal-spacing markers above the selection's overlay.
    check_overlay_scene("overlay-snap");
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn overlay_of_the_layout_grid() {
    // SPEC-EDT-011 T-15, FR-11, FR-12, FR-14: none on a turned artboard.
    check_overlay_scene("overlay-grid");
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn overlay_of_the_pixel_grid_at_1600_percent() {
    // SPEC-EDT-011 T-15, FR-13, FR-14.
    check_overlay_scene("overlay-pixel-grid");
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn overlay_of_guides_with_one_hovered() {
    // SPEC-EDT-011 T-15, FR-25, FR-29.
    check_overlay_scene("overlay-guides");
}

// SPEC-EDT-005 T-9 and T-11: the layers panel's commands against exported images. The
// images are compared with each other, not with references.

/// A white 200 × 200 artboard holding, back to front: a red square, a rotated green
/// square, a blue and a yellow square overlapping it.
const LAYERS_SCRIPT: &str = r#"{
  "steps": [
    { "command": { "type": "NewDocument", "name": "Layers", "pageName": "Page 1",
        "artboardName": "Artboard", "artboardSize": [200, 200],
        "background": { "type": "solid", "color": [1, 1, 1, 1] } }, "bind": ["artboard"] },
    { "command": { "type": "InsertNode", "parent": { "node": "@artboard" }, "node": {
        "name": "Red", "kind": "shape", "geometry": { "type": "rectangle", "corner_radii": [0, 0, 0, 0] },
        "size": [80, 80], "fill": { "type": "solid", "color": [0.9, 0.15, 0.1, 1] },
        "transform": [1, 0, 0, 1, 10, 10] } } },
    { "command": { "type": "InsertNode", "parent": { "node": "@artboard" }, "node": {
        "name": "Green", "kind": "shape", "geometry": { "type": "rectangle", "corner_radii": [0, 0, 0, 0] },
        "size": [70, 70], "fill": { "type": "solid", "color": [0.1, 0.7, 0.25, 1] },
        "transform": [0.8660254, 0.5, -0.5, 0.8660254, 80, 30] } } },
    { "command": { "type": "InsertNode", "parent": { "node": "@artboard" }, "node": {
        "name": "Blue", "kind": "shape", "geometry": { "type": "ellipse" },
        "size": [70, 50], "fill": { "type": "solid", "color": [0.15, 0.3, 0.9, 0.8] },
        "transform": [1, 0, 0, 1, 60, 70] } } },
    { "command": { "type": "InsertNode", "parent": { "node": "@artboard" }, "node": {
        "name": "Yellow", "kind": "shape", "geometry": { "type": "rectangle", "corner_radii": [6, 6, 6, 6] },
        "size": [60, 60], "fill": { "type": "solid", "color": [0.95, 0.8, 0.1, 1] },
        "transform": [1, 0, 0, 1, 120, 120] } } }
  ]
}"#;

fn layers_session() -> script::Scripted {
    script::run(LAYERS_SCRIPT).unwrap()
}

/// The artboard's children, back to front.
fn layers(scripted: &script::Scripted) -> Vec<NodeId> {
    let document = scripted.session.document().unwrap();
    let page = document.pages()[0];
    let artboard = document.page(page).unwrap().children()[0];
    document.node(artboard).unwrap().children().to_vec()
}

fn dispatch(scripted: &mut script::Scripted, command: Command) {
    scripted.session.dispatch(command).unwrap();
}

fn export_session(renderer: &mut Renderer, scripted: &script::Scripted) -> Image {
    let document = scripted.session.document().unwrap();
    let page = document.pages()[0];
    let artboard = document.page(page).unwrap().children()[0];
    renderer
        .render_to_image(&RenderRequest {
            document,
            page,
            mode: RenderMode::Export {
                area: ExportArea::Artboard(artboard),
                scale: 1.0,
                background: None,
                omit_artboard_background: false,
                tile: None,
            },
            text: scripted.session.typesetter(),
            adjustments: scripted.session.adjustments(),
            unadjusted: chromavel_engine::render::NO_NODES,
        })
        .unwrap()
        .wait()
        .unwrap()
}

fn layers_renderer() -> Renderer {
    let renderer =
        Renderer::headless(AdapterPreference::Software, RendererConfig::default()).unwrap();
    let info = renderer.info();
    check_driver(&info.adapter, &info.driver);
    renderer
}

fn flags(ids: Vec<NodeId>, visible: bool) -> Command {
    Command::SetProps {
        ids: Some(ids),
        patch: PropPatch {
            common: CommonPatch {
                visible: Some(visible),
                ..CommonPatch::default()
            },
            ..PropPatch::default()
        },
    }
}

fn group(scripted: &mut script::Scripted, ids: Vec<NodeId>) -> NodeId {
    dispatch(
        scripted,
        Command::Group {
            ids: Some(ids),
            name: "Group".to_owned(),
        },
    );
    scripted.session.selection()[0]
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn layers_hidden_nodes_do_not_export() {
    // SPEC-EDT-005 T-9, FR-34: hiding a node, then a group, exports as if they were gone.
    let mut renderer = layers_renderer();
    let mut scripted = layers_session();
    let original = export_session(&mut renderer, &scripted);
    let [red, green, blue, yellow] = layers(&scripted)[..] else {
        panic!("four layers")
    };
    let pair = group(&mut scripted, vec![blue, yellow]);
    assert_eq!(export_session(&mut renderer, &scripted), original);

    let mut without = layers_session();
    dispatch(
        &mut without,
        Command::DeleteNodes {
            ids: Some(vec![red]),
        },
    );
    dispatch(&mut scripted, flags(vec![red], false));
    let hidden = export_session(&mut renderer, &scripted);
    assert_ne!(hidden, original, "the red square was visible");
    assert_eq!(hidden, export_session(&mut renderer, &without));

    dispatch(
        &mut without,
        Command::DeleteNodes {
            ids: Some(vec![blue, yellow]),
        },
    );
    dispatch(&mut scripted, flags(vec![pair], false));
    assert_eq!(
        export_session(&mut renderer, &scripted),
        export_session(&mut renderer, &without)
    );
    assert_eq!(layers(&without), vec![green]);

    dispatch(&mut scripted, flags(vec![red, pair], true));
    assert_eq!(export_session(&mut renderer, &scripted), original);
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn layers_grouping_and_ungrouping_export_identically() {
    // SPEC-EDT-005 T-11, FR-30: grouping adjacent siblings, plain and rotated, and
    // ungrouping a rotated, scaled group leave the exported image as it was.
    let mut renderer = layers_renderer();
    let mut scripted = layers_session();
    let original = export_session(&mut renderer, &scripted);
    let [red, green, blue, yellow] = layers(&scripted)[..] else {
        panic!("four layers")
    };
    let plain = group(&mut scripted, vec![blue, green]);
    assert_eq!(layers(&scripted), vec![red, plain, yellow]);
    assert_eq!(export_session(&mut renderer, &scripted), original);
    let rotated = group(&mut scripted, vec![plain, yellow]);
    assert_eq!(layers(&scripted), vec![red, rotated]);
    assert_eq!(export_session(&mut renderer, &scripted), original);
    dispatch(&mut scripted, Command::Undo);
    dispatch(&mut scripted, Command::Undo);
    assert_eq!(layers(&scripted), vec![red, green, blue, yellow]);
    assert_eq!(export_session(&mut renderer, &scripted), original);

    // A rotated, scaled group: the image it gives is kept by ungrouping.
    let pair = group(&mut scripted, vec![green, blue]);
    dispatch(
        &mut scripted,
        Command::SetProps {
            ids: Some(vec![pair]),
            patch: PropPatch {
                common: CommonPatch {
                    transform: Some(
                        Affine::translate((150.0, 10.0))
                            * Affine::rotate(0.6)
                            * Affine::scale_non_uniform(0.75, 1.25),
                    ),
                    ..CommonPatch::default()
                },
                ..PropPatch::default()
            },
        },
    );
    let transformed = export_session(&mut renderer, &scripted);
    assert_ne!(transformed, original);
    dispatch(
        &mut scripted,
        Command::Ungroup {
            ids: Some(vec![pair]),
        },
    );
    assert_eq!(layers(&scripted), vec![red, green, blue, yellow]);
    assert_eq!(export_session(&mut renderer, &scripted), transformed);
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "small positive sizes and offsets"
)]
fn selection_picture() {
    // SPEC-EDT-008 T-13: `Session::render_selection` through `ExportArea::Nodes`.
    let path = format!(
        "{}/../../tests/golden/scenes/selection.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let mut scripted = script::run(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let renderer =
        Renderer::headless(AdapterPreference::Software, RendererConfig::default()).unwrap();
    let info = renderer.info();
    check_driver(&info.adapter, &info.driver);
    let session = &mut scripted.session;
    session.attach_renderer(renderer);
    let image = session.render_selection(4096).unwrap().wait().unwrap();
    // Whole pixels of the union of the three visible nodes' visual bounds.
    let document = session.document().unwrap();
    let text = session.typesetter().extents(document);
    let ids = session.selection().to_vec();
    let bounds = ids[..3]
        .iter()
        .map(|&id| document.visual_bounds(id, &text).unwrap())
        .reduce(|a, b| a.union(b))
        .unwrap();
    assert_eq!(
        (image.width, image.height),
        (bounds.width().ceil() as u32, bounds.height().ceil() as u32)
    );
    if let Err(failure) =
        Harness::for_repository().check("selection", &image, Tolerance::SAME_BACKEND)
    {
        panic!("selection: {failure}");
    }
    let at = |x: f64, y: f64| pixel(&image, (x - bounds.x0) as u32, (y - bounds.y0) as u32);
    assert_eq!(at(30.0, 30.0), [0, 0, 255, 255], "blue");
    assert_eq!(at(140.0, 45.0), [0, 153, 51, 255], "green, turned");
    // Neither the artboard's white background, nor the unselected red
    // rectangle, nor the hidden yellow one.
    assert_eq!(at(100.0, 70.0), [0, 0, 0, 0], "red is not selected");
    assert_eq!(at(110.0, 40.0), [0, 0, 0, 0], "transparent");
    // Scaled down to `max_side`.
    let small = session.render_selection(50).unwrap().wait().unwrap();
    assert_eq!(small.width.max(small.height), 50);
    // Nothing to draw.
    let hidden = ids[3];
    session
        .dispatch(Command::Select {
            ids: vec![hidden],
            mode: chromavel_engine::protocol::SelectMode::Replace,
        })
        .unwrap();
    assert!(session.render_selection(4096).is_none());
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn thumbnail() {
    // SPEC-EDT-009 T-5: `Session::render_thumbnail` of the first artboard.
    let path = format!(
        "{}/../../tests/golden/scenes/thumbnail.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let mut scripted = script::run(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let session = &mut scripted.session;
    assert!(session.render_thumbnail(512).is_none(), "no renderer");
    let renderer =
        Renderer::headless(AdapterPreference::Software, RendererConfig::default()).unwrap();
    let info = renderer.info();
    check_driver(&info.adapter, &info.driver);
    session.attach_renderer(renderer);
    let image = session.render_thumbnail(512).unwrap().wait().unwrap();
    assert_eq!((image.width, image.height), (512, 288));
    if let Err(failure) =
        Harness::for_repository().check("thumbnail", &image, Tolerance::SAME_BACKEND)
    {
        panic!("thumbnail: {failure}");
    }
    assert_eq!(pixel(&image, 2, 2)[3], 255, "the background is drawn");
    // Never enlarged.
    let full = session.render_thumbnail(4096).unwrap().wait().unwrap();
    assert_eq!((full.width, full.height), (1920, 1080));
    // No artboard: a document of one empty page.
    let empty = chromavel_engine::jobs::new_document(
        &chromavel_engine::protocol::NewDocumentParams {
            name: "Empty".to_owned(),
            page_name: "Page 1".to_owned(),
            artboard_name: "Artboard".to_owned(),
            artboard_size: [10.0, 10.0],
            background: None,
        },
        Box::new(chromavel_engine::session::SequentialHost::new()),
    )
    .unwrap();
    session
        .dispatch(Command::LoadDocument {
            bytes: empty,
            format_version: None,
        })
        .unwrap();
    let artboard = session
        .document()
        .unwrap()
        .children(chromavel_engine::core::ParentRef::Page(
            session.document().unwrap().pages()[0],
        ))[0];
    session
        .dispatch(Command::DeleteNodes {
            ids: Some(vec![artboard]),
        })
        .unwrap();
    assert!(session.render_thumbnail(512).is_none(), "no artboard");
}

// SPEC-EXP-001: the export task on the golden scenes (T-1 natively, T-2's golden
// part, T-5).

/// The scene script `tests/golden/scenes/<scene>.json` run, with a software
/// renderer attached to its session.
fn scene_with_renderer(scene: &str) -> script::Scripted {
    let path = format!(
        "{}/../../tests/golden/scenes/{scene}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let mut scripted = script::run(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let renderer =
        Renderer::headless(AdapterPreference::Software, RendererConfig::default()).unwrap();
    let info = renderer.info();
    check_driver(&info.adapter, &info.driver);
    scripted.session.attach_renderer(renderer);
    scripted
}

fn first_artboard(scripted: &script::Scripted) -> NodeId {
    let document = scripted.session.document().unwrap();
    document.page(document.pages()[0]).unwrap().children()[0]
}

/// Exports the first artboard through the export task as a PNG and decodes it,
/// premultiplied.
fn export_png(scripted: &mut script::Scripted, scale: f64, transparent: bool) -> Image {
    use chromavel_engine::protocol::{ExportRequest, ExportTarget, ParamValue};
    let artboard = first_artboard(scripted);
    let mut options = std::collections::BTreeMap::new();
    options.insert(
        "chromavel.export.png.transparent".to_owned(),
        ParamValue::Bool(transparent),
    );
    let exported = scripted
        .host
        .run_export(
            &mut scripted.session,
            ExportRequest {
                target: ExportTarget::Artboard { id: artboard },
                scale,
                format: "chromavel.export.png".to_owned(),
                options,
            },
        )
        .unwrap();
    assert!(exported.warnings.is_empty(), "{:?}", exported.warnings);
    let path = std::env::temp_dir().join(format!(
        "chromavel-export-{}-{scale}.png",
        std::process::id()
    ));
    std::fs::write(&path, &exported.bytes).unwrap();
    let image = image_file::read_png(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    assert_eq!([image.width, image.height], exported.size);
    image
}

/// `image` without its outermost ring of pixels, where screen mode draws the
/// artboard's outline.
fn inner(image: &Image) -> Image {
    let (width, height) = (image.width - 2, image.height - 2);
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for y in 1..=height {
        let start = ((y * image.width + 1) * 4) as usize;
        rgba.extend_from_slice(&image.rgba[start..start + (width * 4) as usize]);
    }
    Image {
        width,
        height,
        rgba,
    }
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn export_task_matches_the_screen_at_the_same_zoom() {
    // SPEC-EXP-001 T-1, TR-2: at 1× and 2×, the exported PNG equals the canvas at
    // 100% and 200% over the artboard within the "export versus screen" tolerance,
    // leaving out the border where the canvas draws the artboard's outline.
    for scene in [
        "shapes",
        "text-latin",
        "image-100",
        "clipping",
        "group-opacity",
    ] {
        for scale in [1.0, 2.0] {
            let mut scripted = scene_with_renderer(scene);
            let exported = export_png(&mut scripted, scale, false);
            let artboard = first_artboard(&scripted);
            let document = scripted.session.document().unwrap();
            let size = document.node(artboard).unwrap();
            let chromavel_engine::core::NodeKind::Artboard(data) = size.kind() else {
                panic!("not an artboard");
            };
            let mut renderer =
                Renderer::headless(AdapterPreference::Software, RendererConfig::default()).unwrap();
            scripted
                .host
                .upload_images(&mut renderer, document)
                .unwrap();
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "small sizes"
            )]
            renderer.resize(
                (data.size().width * scale) as u32,
                (data.size().height * scale) as u32,
                1.0,
            );
            let screen = renderer
                .render_to_image(&RenderRequest {
                    document,
                    page: document.pages()[0],
                    mode: RenderMode::Screen {
                        viewport: chromavel_engine::render::Viewport::new(
                            chromavel_engine::core::Point::new(0.0, 0.0),
                            scale,
                        ),
                    },
                    text: scripted.session.typesetter(),
                    adjustments: scripted.session.adjustments(),
                    unadjusted: chromavel_engine::render::NO_NODES,
                })
                .unwrap()
                .wait()
                .unwrap();
            let difference =
                golden::compare(&inner(&screen), &inner(&exported), Tolerance::CROSS_BACKEND)
                    .unwrap();
            eprintln!("{scene} at {scale}×: {difference}");
            assert!(
                difference.passes(Tolerance::CROSS_BACKEND),
                "{scene} at {scale}×: {difference}"
            );
        }
    }
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn export_task_transparent_png_has_straight_alpha() {
    // SPEC-EXP-001 T-2: with `transparent`, the artboard's background is left out and
    // the decoded file, premultiplied again, is the renderer's picture within one code
    // value: no darker fringe at edges. Without it, the white background is opaque.
    for scene in ["premultiplied", "shape-edges"] {
        let mut scripted = scene_with_renderer(scene);
        let artboard = first_artboard(&scripted);
        let clear = export_png(&mut scripted, 1.0, true);
        let document = scripted.session.document().unwrap();
        let mut renderer =
            Renderer::headless(AdapterPreference::Software, RendererConfig::default()).unwrap();
        let reference = renderer
            .render_to_image(&RenderRequest {
                document,
                page: document.pages()[0],
                mode: RenderMode::Export {
                    area: ExportArea::Artboard(artboard),
                    scale: 1.0,
                    background: None,
                    omit_artboard_background: true,
                    tile: None,
                },
                text: scripted.session.typesetter(),
                adjustments: scripted.session.adjustments(),
                unadjusted: chromavel_engine::render::NO_NODES,
            })
            .unwrap()
            .wait()
            .unwrap();
        let within_one = Tolerance {
            channel: 1,
            pixel_share: 0.0,
            max_channel: 1,
        };
        let difference = golden::compare(&reference, &clear, within_one).unwrap();
        assert!(difference.passes(within_one), "{scene}: {difference}");
        assert!(
            clear.rgba.as_chunks::<4>().0.iter().any(|p| p[3] == 0),
            "{scene}: the background is left out"
        );
        let opaque = export_png(&mut scripted, 1.0, false);
        assert!(
            opaque.rgba.as_chunks::<4>().0.iter().all(|p| p[3] == 255),
            "{scene}: the background is drawn"
        );
    }
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn export_task_tiles_match_a_single_tile() {
    // SPEC-EXP-001 T-5: with tiles of 64 px, the scenes of T-1 and a 2× export of
    // `text-zoom-800` equal the single-tile export of the same request on the same
    // adapter.
    for (scene, scale) in [
        ("shapes", 1.0),
        ("text-latin", 1.0),
        ("image-100", 2.0),
        ("clipping", 1.5),
        ("group-opacity", 1.0),
        ("text-zoom-800", 2.0),
    ] {
        let mut scripted = scene_with_renderer(scene);
        let whole = export_png(&mut scripted, scale, false);
        scripted
            .session
            .set_export_limits(chromavel_engine::exporters::ExportLimits {
                tile: 64,
                ..chromavel_engine::exporters::ExportLimits::default()
            });
        let tiled = export_png(&mut scripted, scale, false);
        let difference = golden::compare(&whole, &tiled, Tolerance::SAME_BACKEND).unwrap();
        assert!(
            difference.passes(Tolerance::SAME_BACKEND),
            "{scene} at {scale}×: {difference}"
        );
    }
}

/// The adjusted image scenes and the export of adjusted images (SPEC-IMG-001 T-10's
/// native part, T-17): the test adjustment is registered in test-hooks builds only.
#[cfg(feature = "test-hooks")]
mod adjusted {
    use chromavel_engine::core::Point;
    use chromavel_engine::exporters::ExportLimits;
    use chromavel_engine::protocol::{ExportRequest, ExportTarget, ParamValue, Query, QueryResult};
    use chromavel_engine::render::Viewport;

    use super::*;

    /// `invert` at 0.6 of a code value: `c + (255 − 2c) × 0.6`.
    fn inverted(value: u8) -> u8 {
        let c = f64::from(value);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "0 – 255"
        )]
        let out = (c + (255.0 - 2.0 * c) * 0.6).round() as u8;
        out
    }

    fn invert_rgb([r, g, b, a]: [u8; 4]) -> [u8; 4] {
        [inverted(r), inverted(g), inverted(b), a]
    }

    #[test]
    #[ignore = "needs Lavapipe; run with just test-golden"]
    fn image_inverted_at_100_percent() {
        // SPEC-IMG-001 T-10: the image-100 scene with `invert` at 0.6, texel for pixel.
        let image = check_image("image-invert", Tolerance::SAME_BACKEND);
        assert_near(pixel(&image, 96, 96), invert_rgb(BLACK), 1, "black");
        assert_near(pixel(&image, 97, 96), invert_rgb(WHITE), 1, "white");
        assert_near(pixel(&image, 140, 100), invert_rgb(IMAGE_RED), 1, "red");
        assert_near(pixel(&image, 159, 140), invert_rgb(IMAGE_BLUE), 1, "blue");
        assert_eq!(pixel(&image, 94, 94), WHITE);
    }

    #[test]
    #[ignore = "needs Lavapipe; run with just test-golden"]
    fn image_inverted_at_25_percent_from_its_mip_level() {
        // SPEC-IMG-001 T-10, T-6: at a quarter the chain runs on mip level 2, so the
        // checkerboard is an even gray and the bands keep their inverted colours.
        let image = check_image("image-invert-25", Tolerance::SAME_BACKEND);
        for y in 120..136 {
            for x in 120..128 {
                assert_near(pixel(&image, x, y), [128, 128, 128, 255], 6, "checkerboard");
            }
        }
        assert_near(pixel(&image, 132, 121), invert_rgb(IMAGE_RED), 2, "red");
        assert_near(pixel(&image, 132, 130), invert_rgb(IMAGE_BLUE), 2, "blue");
    }

    /// The first artboard of `scripted`'s document on screen at `zoom`, over the
    /// artboard, through a renderer of its own.
    fn screen(scripted: &mut script::Scripted, zoom: f64) -> Image {
        let document = scripted.session.document().unwrap();
        let mut renderer =
            Renderer::headless(AdapterPreference::Software, RendererConfig::default()).unwrap();
        scripted
            .host
            .upload_images(&mut renderer, document)
            .unwrap();
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "small"
        )]
        let side = (200.0 * zoom) as u32;
        renderer.resize(side, side, 1.0);
        renderer
            .render_to_image(&RenderRequest {
                document,
                page: document.pages()[0],
                mode: RenderMode::Screen {
                    viewport: Viewport::new(Point::new(0.0, 0.0), zoom),
                },
                text: scripted.session.typesetter(),
                adjustments: scripted.session.adjustments(),
                unadjusted: chromavel_engine::render::NO_NODES,
            })
            .unwrap()
            .wait()
            .unwrap()
    }

    fn export_bytes(scripted: &mut script::Scripted, scale: f64) -> Vec<u8> {
        let artboard = first_artboard(scripted);
        let mut options = std::collections::BTreeMap::new();
        options.insert(
            "chromavel.export.png.transparent".to_owned(),
            ParamValue::Bool(false),
        );
        scripted
            .host
            .run_export(
                &mut scripted.session,
                ExportRequest {
                    target: ExportTarget::Artboard { id: artboard },
                    scale,
                    format: "chromavel.export.png".to_owned(),
                    options,
                },
            )
            .unwrap()
            .bytes
    }

    #[test]
    #[ignore = "needs Lavapipe; run with just test-golden"]
    fn adjusted_images_export_as_drawn_tiled_or_not_and_after_a_reload() {
        // SPEC-IMG-001 T-17: `invert` at 0.6 exported at 1×, 2× and 0.5× (mip level 1)
        // equals the canvas at 100%, 200% and 50% within the "export versus screen"
        // tolerance, leaving out the artboard's outline.
        for scale in [1.0, 2.0, 0.5] {
            let mut scripted = scene_with_renderer("image-invert");
            let exported = export_png(&mut scripted, scale, false);
            let screen = screen(&mut scripted, scale);
            let difference =
                golden::compare(&inner(&screen), &inner(&exported), Tolerance::CROSS_BACKEND)
                    .unwrap();
            eprintln!("image-invert at {scale}×: {difference}");
            assert!(
                difference.passes(Tolerance::CROSS_BACKEND),
                "image-invert at {scale}×: {difference}"
            );
        }

        // With 64-pixel tiles the file is the untiled one, byte for byte.
        let mut scripted = scene_with_renderer("image-invert");
        let untiled = export_bytes(&mut scripted, 2.0);
        scripted.session.set_export_limits(ExportLimits {
            tile: 64,
            ..ExportLimits::default()
        });
        assert!(export_bytes(&mut scripted, 2.0) == untiled, "tiled export");

        // Saved and loaded again, the stack renders the same frame.
        let before = screen(&mut scripted, 1.0);
        let Ok(QueryResult::Document { bytes, .. }) =
            scripted.session.query(&Query::SerializeDocument)
        else {
            panic!("no document");
        };
        assert!(String::from_utf8_lossy(&bytes).contains("chromavel.test.invert"));
        scripted
            .session
            .dispatch(Command::LoadDocument {
                bytes,
                format_version: None,
            })
            .unwrap();
        assert!(
            screen(&mut scripted, 1.0).rgba == before.rgba,
            "after a reload"
        );
    }

    #[test]
    #[ignore = "needs Lavapipe; run with just test-golden"]
    fn the_saved_project_exports_through_the_cli_as_through_the_export_task() {
        // SPEC-IMG-001 T-17, CLI part: `chromavel export` of the saved project gives the
        // bytes `LocalHost::run_export` gives for the session that saved it.
        use chromavel_engine::io::{Manifest, write_project};

        let mut scripted = scene_with_renderer("image-invert");
        let expected = export_bytes(&mut scripted, 1.0);
        let directory =
            std::env::temp_dir().join(format!("chromavel-adjusted-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let input = directory.join("inverted.chromavel");
        let output = directory.join("inverted.png");
        let document = scripted.session.document().unwrap();
        let store = &scripted.host.store;
        let mut source = |hash| {
            store
                .get(hash)
                .map_err(|error| std::io::Error::other(error.0))
        };
        write_project(
            document,
            &Manifest::new(document, "2026-12-20T00:00:00Z", "2026-12-20T00:00:00Z"),
            &mut source,
            None,
            std::fs::File::create(&input).unwrap(),
        )
        .unwrap();
        let arguments = [
            "chromavel",
            "export",
            input.to_str().unwrap(),
            "--adapter",
            "software",
            "-o",
            output.to_str().unwrap(),
        ];
        let cli = <chromavel_cli::Cli as clap::Parser>::try_parse_from(arguments).unwrap();
        chromavel_cli::run(&cli.command).unwrap();
        assert!(std::fs::read(&output).unwrap() == expected, "CLI export");
        std::fs::remove_dir_all(&directory).unwrap();
    }
}

/// The six basic adjustments on the reference images (SPEC-IMG-001 T-2).
mod basic_adjustments {
    use serde_json::{Value, json};

    use super::*;

    use super::reference_images;

    /// Each T-2 scene: its name, the adjustment, the parameter and its four values.
    const SCENES: [(&str, &str, &str, [f64; 4]); 7] = [
        (
            "adjust-exposure",
            "exposure",
            "stops",
            [-5.0, -2.5, 2.5, 5.0],
        ),
        (
            "adjust-temperature",
            "temperature",
            "temperature",
            [-100.0, -50.0, 50.0, 100.0],
        ),
        (
            "adjust-tint",
            "temperature",
            "tint",
            [-100.0, -50.0, 50.0, 100.0],
        ),
        (
            "adjust-contrast",
            "contrast",
            "amount",
            [-100.0, -50.0, 50.0, 100.0],
        ),
        (
            "adjust-brightness",
            "brightness",
            "amount",
            [-100.0, -50.0, 50.0, 100.0],
        ),
        (
            "adjust-saturation",
            "saturation",
            "amount",
            [-100.0, -50.0, 50.0, 100.0],
        ),
        ("adjust-hue", "hue", "degrees", [-180.0, -90.0, 90.0, 180.0]),
    ];

    /// Edge of the T-2 frames: the 552 × 216 artboard and the scenes' margin of 28.
    const SIZE_PX: u32 = 608;

    fn scene_path(name: &str) -> String {
        format!(
            "{}/../../tests/golden/scenes/{name}.json",
            env!("CARGO_MANIFEST_DIR")
        )
    }

    /// The script of a T-2 scene: one white 552 × 216 artboard with the chart in the
    /// top row and the scene below, four columns 8 px apart, one value per column.
    fn script(suffix: &str, param: &str, values: [f64; 4]) -> Value {
        let images = [
            ("chart", reference_images::png(&reference_images::chart())),
            ("scene", reference_images::png(&reference_images::scene())),
        ];
        let mut steps = vec![json!({
            "command": {
                "type": "NewDocument",
                "name": "Golden",
                "pageName": "Page 1",
                "artboardName": "Artboard",
                "artboardSize": [552, 216],
                "background": { "type": "solid", "color": [1, 1, 1, 1] }
            },
            "bind": ["artboard"]
        })];
        for (row, (name, bytes)) in images.iter().enumerate() {
            let encoded = reference_images::base64(bytes);
            for column in 0..4 {
                steps.push(json!({
                    "command": {
                        "type": "ImportImage",
                        "bytes": encoded,
                        "name": format!("{name}.png"),
                        "at": [72 + 136 * column, 56 + 104 * row]
                    },
                    "bind": [format!("{name}{column}")]
                }));
            }
        }
        for (column, value) in values.into_iter().enumerate() {
            steps.push(json!({
                "command": {
                    "type": "SetProps",
                    "ids": [format!("@chart{column}"), format!("@scene{column}")],
                    "patch": {
                        "kind": "image",
                        "adjustments": [{
                            "id": format!("chromavel.adjust.{suffix}"),
                            "params": { param: value }
                        }]
                    }
                }
            }));
        }
        json!({
            "description": format!(
                "SPEC-IMG-001 T-2: `chromavel.adjust.{suffix}` with `{param}` at {values:?}, \
                 left to right, on the reference chart (top) and scene (bottom); drawn at \
                 100%. Generated by crates/chromavel-cli/tests/golden.rs \
                 (CHROMAVEL_SCENES_UPDATE=1 rewrites it)."
            ),
            "view": { "origin": [-28, -28], "zoom": 1 },
            "steps": steps
        })
    }

    #[test]
    fn t2_scenes_embed_the_reference_images() {
        // The scenes are the generator's output, so the embedded images are its pixels.
        let update = std::env::var_os("CHROMAVEL_SCENES_UPDATE").is_some();
        for (name, suffix, param, values) in SCENES {
            let expected = script(suffix, param, values);
            let path = scene_path(name);
            if update {
                // Prettier formats the file afterwards (`just fmt`); the check compares values.
                let text = serde_json::to_string_pretty(&expected).unwrap() + "\n";
                std::fs::write(&path, text).unwrap();
            }
            let actual: Value = std::fs::read_to_string(&path)
                .ok()
                .and_then(|text| serde_json::from_str(&text).ok())
                .unwrap_or(Value::Null);
            assert!(
                actual == expected,
                "{name} differs from its generator; CHROMAVEL_SCENES_UPDATE=1 rewrites it"
            );
        }
        // And the PNG bytes decode to the generator's pixels.
        let chart = reference_images::chart();
        assert_eq!(
            reference_images::decode(&reference_images::png(&chart)),
            chart
        );
        let scene = reference_images::scene();
        assert_eq!(
            reference_images::decode(&reference_images::png(&scene)),
            scene
        );
    }

    /// The basic parameters of `adjust-order`'s first image, in canonical order.
    const ORDER: [(&str, &str, f64); 6] = [
        ("exposure", "stops", 0.5),
        ("temperature", "temperature", 30.0),
        ("contrast", "amount", 40.0),
        ("brightness", "amount", -10.0),
        ("saturation", "amount", 30.0),
        ("hue", "degrees", 45.0),
    ];

    /// Edge of the `adjust-order` frame: the 416 × 112 artboard and the margin of 28.
    const ORDER_PX: u32 = 472;

    fn add(column: usize, suffix: &str, index: u32, param: &str, value: f64) -> Value {
        json!({
            "command": {
                "type": "AddAdjustment",
                "ids": [format!("@scene{column}")],
                "adjustment": format!("chromavel.adjust.{suffix}"),
                "index": index,
                "params": { param: value }
            }
        })
    }

    /// The script of `adjust-order` (SPEC-IMG-001 T-7): three `scene` images; (a) the
    /// six set through `SetParam`, in reverse order unless `canonical`; (b) contrast
    /// +50 then exposure +1, and (c) exposure +1 then contrast +50, by `AddAdjustment`
    /// with indexes.
    fn order_script(canonical: bool) -> Value {
        let encoded = reference_images::base64(&reference_images::png(&reference_images::scene()));
        let mut steps = vec![json!({
            "command": {
                "type": "NewDocument",
                "name": "Golden",
                "pageName": "Page 1",
                "artboardName": "Artboard",
                "artboardSize": [416, 112],
                "background": { "type": "solid", "color": [1, 1, 1, 1] }
            },
            "bind": ["artboard"]
        })];
        for column in 0..3 {
            steps.push(json!({
                "command": {
                    "type": "ImportImage",
                    "bytes": encoded,
                    "name": "scene.png",
                    "at": [72 + 136 * column, 56]
                },
                "bind": [format!("scene{column}")]
            }));
        }
        let mut order = ORDER.to_vec();
        if !canonical {
            order.reverse();
        }
        for (suffix, param, value) in order {
            steps.push(json!({
                "command": {
                    "type": "SetParam",
                    "ids": ["@scene0"],
                    "param": format!("chromavel.adjust.{suffix}.{param}"),
                    "value": value
                }
            }));
        }
        steps.push(add(1, "contrast", 0, "amount", 50.0));
        steps.push(add(1, "exposure", 1, "stops", 1.0));
        steps.push(add(2, "exposure", 0, "stops", 1.0));
        steps.push(add(2, "contrast", 1, "amount", 50.0));
        json!({
            "description": "SPEC-IMG-001 T-7: the reference scene three times: the six basic \
                adjustments set through `SetParam` in reverse order (left), contrast +50 then \
                exposure +1 (middle), exposure +1 then contrast +50 (right); drawn at 100%. \
                Generated by crates/chromavel-cli/tests/golden.rs (CHROMAVEL_SCENES_UPDATE=1 \
                rewrites it).",
            "view": { "origin": [-28, -28], "zoom": 1 },
            "steps": steps
        })
    }

    #[test]
    fn t7_the_order_scene_is_its_generator_output() {
        let expected = order_script(false);
        let path = scene_path("adjust-order");
        if std::env::var_os("CHROMAVEL_SCENES_UPDATE").is_some() {
            let text = serde_json::to_string_pretty(&expected).unwrap() + "\n";
            std::fs::write(&path, text).unwrap();
        }
        let actual: Value = std::fs::read_to_string(&path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or(Value::Null);
        assert!(
            actual == expected,
            "adjust-order differs from its generator; CHROMAVEL_SCENES_UPDATE=1 rewrites it"
        );
    }

    /// The pixels of `image` in the columns `x0 .. x1`, row by row.
    fn columns(image: &Image, x0: u32, x1: u32) -> Vec<u8> {
        (0..image.height)
            .flat_map(|y| {
                let row = (y * image.width) as usize * 4;
                image.rgba[row + x0 as usize * 4..row + x1 as usize * 4].to_vec()
            })
            .collect()
    }

    #[test]
    #[ignore = "needs Lavapipe; run with just test-golden"]
    fn t7_the_canonical_order_is_kept_and_order_matters() {
        let image = check_scene("adjust-order", "adjust-order", ORDER_PX, 1.0);
        let canonical = render_script(&order_script(true).to_string(), ORDER_PX, 1.0, false);
        assert_eq!(image.rgba, canonical.rgba, "(a) equals the canonical order");
        // The images sit at 36 – 164, 172 – 300 and 308 – 436 in the frame.
        assert_ne!(
            columns(&image, 172, 300),
            columns(&image, 308, 436),
            "(b) differs from (c)"
        );
    }

    #[test]
    #[ignore = "needs Lavapipe; run with just test-golden"]
    fn t2_the_six_on_the_reference_images() {
        for (name, ..) in SCENES {
            check_scene(name, name, SIZE_PX, 1.0);
        }
    }
}
