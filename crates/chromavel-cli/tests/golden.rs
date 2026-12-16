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
use chromavel_cli::{image_file, script, upload_images};
use chromavel_engine::core::{Color, Point};
use chromavel_engine::render::spike::{HeadlessRenderer, IntermediatePreference};
use chromavel_engine::render::{
    AdapterPreference, ExportArea, Image, RenderMode, RenderRequest, Renderer, RendererConfig,
    Viewport,
};

/// Scene time of the spike scene's reference frame; the browser test reads the same.
const SPIKE_TIME_SECONDS: f32 = 1.5;
/// Edge length of the spike scene's reference.
const SPIKE_SIZE_PX: u32 = 256;
/// Edge length of the performance check (phase file, M1.6 "Performance").
const LARGE_SIZE_PX: u32 = 1024;
/// Budget for rendering and comparing the large image once the adapter is ready.
const LARGE_BUDGET: Duration = Duration::from_secs(1);

fn software_renderer() -> HeadlessRenderer {
    let renderer = HeadlessRenderer::new(AdapterPreference::Software, IntermediatePreference::Auto)
        .unwrap_or_else(|error| {
            panic!("no software adapter; install Lavapipe (mesa-vulkan-drivers or vulkan-swrast): {error}")
        });
    let info = renderer.info();
    check_driver(&info.adapter, &info.driver);
    renderer
}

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
    render_scene_in(scene, size_css_px, device_pixel_ratio, None)
}

/// As [`render_scene`], in `view` rather than the script's view if given.
fn render_scene_in(
    scene: &str,
    size_css_px: u32,
    device_pixel_ratio: f64,
    view: Option<Viewport>,
) -> Image {
    let path = format!(
        "{}/../../tests/golden/scenes/{scene}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let json = std::fs::read_to_string(&path).unwrap();
    let mut scripted = script::run(&json).unwrap();
    let document = scripted.session.document().unwrap();
    let mut renderer =
        Renderer::headless(AdapterPreference::Software, RendererConfig::default()).unwrap();
    let info = renderer.info();
    check_driver(&info.adapter, &info.driver);
    upload_images(&mut renderer, document, &mut scripted.host).unwrap();
    let size_px = (f64::from(size_css_px) * device_pixel_ratio).round();
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "small sizes"
    )]
    let size_px = size_px as u32;
    renderer.resize(size_px, size_px, device_pixel_ratio);
    renderer
        .render_to_image(&RenderRequest {
            document,
            page: document.pages()[0],
            mode: RenderMode::Screen {
                viewport: view.or(scripted.view).unwrap(),
            },
        })
        .unwrap()
        .wait()
        .unwrap()
}

/// Renders `scene` and checks it against the reference `name`.
fn check_scene(name: &str, scene: &str, size_css_px: u32, device_pixel_ratio: f64) -> Image {
    let image = render_scene(scene, size_css_px, device_pixel_ratio);
    if let Err(failure) = Harness::for_repository().check(name, &image, Tolerance::SAME_BACKEND) {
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

/// Renders the image scene in `view` and checks it against the reference `name`.
fn check_image(name: &str, view: Viewport, tolerance: Tolerance) -> Image {
    let image = render_scene_in("image", SCENE_SIZE_PX, 1.0, Some(view));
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
    let image = check_image(
        "image-100",
        Viewport::new(Point::new(-28.0, -28.0), 1.0),
        Tolerance::SAME_BACKEND,
    );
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
    let image = check_image(
        "image-25",
        Viewport::new(Point::new(-412.0, -412.0), 0.25),
        Tolerance::SAME_BACKEND,
    );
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
    let image = check_image(
        "image-400",
        Viewport::new(Point::new(68.0, 68.0), 4.0),
        magnified,
    );
    assert_eq!(pixel(&image, 1, 1), BLACK);
    assert_eq!(pixel(&image, 200, 30), IMAGE_RED);
    assert_eq!(pixel(&image, 200, 160), IMAGE_BLUE);
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn spike_scene() {
    let image = software_renderer()
        .render(SPIKE_TIME_SECONDS, SPIKE_SIZE_PX, SPIKE_SIZE_PX)
        .unwrap();
    if let Err(failure) =
        Harness::for_repository().check("spike-scene", &image, Tolerance::SAME_BACKEND)
    {
        panic!("spike-scene: {failure}");
    }
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn rendering_and_comparing_1024_pixels_takes_under_a_second() {
    let renderer = software_renderer();
    let reference = renderer
        .render(SPIKE_TIME_SECONDS, LARGE_SIZE_PX, LARGE_SIZE_PX)
        .unwrap();
    let path =
        std::env::temp_dir().join(format!("chromavel-golden-large-{}.png", std::process::id()));
    image_file::write_png(&path, &reference).unwrap();

    // What a golden test does: render, read the reference, compare.
    let start = Instant::now();
    let image = renderer
        .render(SPIKE_TIME_SECONDS, LARGE_SIZE_PX, LARGE_SIZE_PX)
        .unwrap();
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
            },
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
