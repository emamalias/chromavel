//! SPEC-ENG-004 T-5 and T-11, natively: the committed project files of every
//! format version open with this build, render to their golden images, and
//! save through the session to the bytes the WebAssembly build writes too.
//!
//! The fixtures in `tests/fixtures/format/v<N>/` are never rewritten: they are
//! what files of that version look like. `write_format_v1_fixture` made the
//! version 1 file once (`CHROMAVEL_FIXTURE_WRITE=1`); it refuses to replace it.
//! The rendering test needs Lavapipe and runs in `just test-golden`.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test helpers: a failure fails the test"
)]
// The fixture document is one deep `json!` literal.
#![recursion_limit = "256"]

include!("support/save.rs");

use std::path::{Path, PathBuf};

use chromavel_cli::golden::{Harness, Tolerance};
use chromavel_cli::project;
use chromavel_engine::core::{Document, NodeId, NodeKind};
use chromavel_engine::imaging;
use chromavel_engine::render::{
    AdapterPreference, ExportArea, RenderMode, RenderRequest, Renderer, RendererConfig,
};
use serde_json::{Value, json};

/// The version 1 fixture.
const V1: &str = "v1/all-kinds.chromavel";
/// The version 1 fixture with guides (SPEC-EDT-011 T-5): [`V1`]'s document with
/// guides on both pages, made by `write_format_v1_guides_fixture`. Its golden
/// image is `all-kinds.png`'s, since guides are never drawn.
const V1_GUIDES: &str = "v1/guides.chromavel";
/// The version 1 fixture with several pages and artboards (SPEC-EDT-012 T-13),
/// made by `write_format_v1_pages_fixture`.
const V1_PAGES: &str = "v1/pages.chromavel";
/// SHA-256 of the archive that saving the version 1 fixture writes with this
/// build, natively and in WebAssembly: the fixture itself, until the writer's
/// output changes (a new generator version, another compression); then this
/// file is updated, and the fixture stays.
const V1_WRITTEN: &str = "v1/all-kinds.written.sha256";

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/format")
}

/// Every `.chromavel` file under `tests/fixtures/format/`.
fn fixture_files() -> Vec<PathBuf> {
    let mut files = Vec::new();
    for version in std::fs::read_dir(fixtures()).unwrap() {
        for file in std::fs::read_dir(version.unwrap().path()).unwrap() {
            let path = file.unwrap().path();
            if path.extension().is_some_and(|e| e == "chromavel") {
                files.push(path);
            }
        }
    }
    files.sort();
    files
}

fn id(raw: u128) -> String {
    format!("{raw:032x}")
}

/// A 16 × 16 PNG: a red to blue gradient whose alpha falls from top to bottom.
fn gradient_png() -> Vec<u8> {
    let mut rgba = Vec::new();
    for y in 0..16u8 {
        for x in 0..16u8 {
            rgba.extend_from_slice(&[255 - x * 17, 64, x * 17, 255 - y * 8]);
        }
    }
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, 16, 16);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&rgba).unwrap();
    writer.finish().unwrap();
    bytes
}

fn solid(r: f64, g: f64, b: f64, a: f64) -> Value {
    json!({ "type": "solid", "color": [r, g, b, a] })
}

/// The version 1 fixture's `document.json`: every node kind, and every property
/// with a value other than its default somewhere.
fn v1_document(image_hash: &str, image_length: usize) -> Value {
    let stroke = |width: f64, cap: &str, join: &str| json!({ "paint": solid(0.1, 0.1, 0.2, 1.0), "width": width, "cap": cap, "join": join, "miter_limit": 2.5 });
    json!({
        "id": id(1), "name": "All kinds", "color_space": "srgb", "dpi": 144.0,
        "extensions": { "org.example.fixture": { "version": 1 } },
        "assets": { image_hash: {
            "media_type": "image/png", "byte_length": image_length, "name": "gradient.png",
            "image": { "width": 16, "height": 16, "has_alpha": true, "orientation": 1, "has_color_profile": false }
        } },
        "pages": [
            { "id": id(2), "name": "Page 1", "extensions": { "org.example.page": true }, "children": [
                { "id": id(10), "kind": "artboard", "name": "Card", "size": [320.0, 240.0], "clip_content": true,
                  "background": solid(0.96, 0.94, 0.9, 1.0), "children": [
                    { "id": id(11), "kind": "group", "name": "Shapes", "opacity": 0.8, "locked": true,
                      "transform": [1.0, 0.0, 0.0, 1.0, 16.0, 16.0],
                      "extensions": { "org.example.tags": ["fixture"] }, "children": [
                        { "id": id(12), "kind": "shape", "name": "Rectangle",
                          "geometry": { "type": "rectangle", "corner_radii": [12.0, 4.0, 12.0, 4.0] },
                          "size": [96.0, 64.0], "fill": solid(0.9, 0.3, 0.2, 1.0), "stroke": stroke(3.0, "butt", "round") },
                        { "id": id(13), "kind": "shape", "name": "Ellipse", "geometry": { "type": "ellipse" },
                          "size": [72.0, 48.0], "fill": solid(0.2, 0.6, 0.4, 0.75),
                          "transform": [0.866_025_403_784_438_7, 0.5, -0.5, 0.866_025_403_784_438_7, 150.0, 8.0] },
                        { "id": id(14), "kind": "shape", "name": "Hexagon", "geometry": { "type": "polygon", "sides": 6 },
                          "size": [64.0, 64.0], "fill": solid(0.3, 0.4, 0.9, 1.0),
                          "transform": [1.0, 0.0, 0.0, 1.0, 212.0, 0.0] },
                        { "id": id(15), "kind": "shape", "name": "Star",
                          "geometry": { "type": "star", "points": 5, "inner_ratio": 0.5 },
                          "size": [64.0, 64.0], "stroke": stroke(2.0, "round", "miter"),
                          "transform": [1.0, 0.0, 0.0, 1.0, 0.0, 80.0] },
                        { "id": id(16), "kind": "shape", "name": "Line", "geometry": { "type": "line" },
                          "size": [120.0, 10.0], "stroke": stroke(4.0, "square", "bevel"),
                          "transform": [1.0, 0.0, 0.0, 1.0, 80.0, 112.0] }
                    ] },
                    { "id": id(20), "kind": "image", "name": "Gradient", "asset": image_hash, "size": [64.0, 64.0],
                      "transform": [1.0, 0.0, 0.0, 1.0, 236.0, 96.0] },
                    { "id": id(21), "kind": "text", "name": "Title", "content": "Chromavel v1 ✓",
                      "style": { "family": "Inter", "weight": 700, "italic": false, "size": 28.0, "fill": solid(0.1, 0.1, 0.15, 1.0) },
                      "box": { "mode": "fixed_width", "width": 280.0 }, "align": "center",
                      "transform": [1.0, 0.0, 0.0, 1.0, 20.0, 176.0] },
                    { "id": id(22), "kind": "text", "name": "Hidden", "visible": false, "content": "not drawn",
                      "style": { "family": "JetBrains Mono", "weight": 400, "italic": true, "size": 12.0, "fill": solid(0.0, 0.0, 0.0, 1.0) },
                      "box": { "mode": "auto_width" }, "align": "start" }
                ] }
            ] },
            { "id": id(3), "name": "Second page" }
        ]
    })
}

#[test]
#[ignore = "made the committed version 1 fixture; run with CHROMAVEL_FIXTURE_WRITE=1"]
fn write_format_v1_fixture() {
    if std::env::var_os("CHROMAVEL_FIXTURE_WRITE").is_none() {
        return;
    }
    let path = fixtures().join(V1);
    assert!(
        !path.exists(),
        "{} exists; fixtures are never rewritten",
        path.display()
    );
    let png = gradient_png();
    let hash = imaging::hash(&png);
    let value = v1_document(&hash.to_string(), png.len());
    let document = chromavel_engine::core::document_from_value(
        value,
        &chromavel_engine::core::Limits::default(),
    )
    .unwrap()
    .document;
    let manifest = Manifest::new(&document, "2026-12-16T09:00:00Z", "2026-12-16T09:30:00Z");
    let mut source = |asked| Ok((asked == hash).then(|| png.clone()));
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let file = std::fs::File::create(&path).unwrap();
    write_project(&document, &manifest, &mut source, None, file).unwrap();
}

/// [`v1_document`] with guides of both axes on both pages.
fn v1_guides_document(image_hash: &str, image_length: usize) -> Value {
    let mut value = v1_document(image_hash, image_length);
    value["name"] = json!("Guides");
    value["pages"][0]["guides"] = json!([
        { "id": id(100), "axis": "vertical", "position": 160.0 },
        { "id": id(101), "axis": "horizontal", "position": 120.0 },
        { "id": id(102), "axis": "vertical", "position": -24.5 }
    ]);
    value["pages"][1]["guides"] = json!([
        { "id": id(103), "axis": "horizontal", "position": 0.0 }
    ]);
    value
}

/// Two pages. The first holds two artboards, a plain one in front of
/// [`v1_document`]'s, and an ellipse on the page outside them; the second an
/// artboard and guides.
fn v1_pages_document(image_hash: &str, image_length: usize) -> Value {
    let mut value = v1_document(image_hash, image_length);
    value["name"] = json!("Pages");
    let mut card = value["pages"][0]["children"][0].take();
    card["transform"] = json!([1.0, 0.0, 0.0, 1.0, 340.0, 0.0]);
    let rectangle = |raw: u128, name: &str, size: [f64; 2], fill: Value, at: [f64; 2]| {
        json!({ "id": id(raw), "kind": "shape", "name": name,
                "geometry": { "type": "rectangle", "corner_radii": [0.0, 0.0, 0.0, 0.0] },
                "size": size, "fill": fill, "transform": [1.0, 0.0, 0.0, 1.0, at[0], at[1]] })
    };
    value["pages"][0]["children"] = json!([
        { "id": id(30), "kind": "artboard", "name": "Cover", "size": [240.0, 160.0], "clip_content": true,
          "background": solid(1.0, 1.0, 1.0, 1.0), "children": [
            rectangle(31, "Band", [240.0, 48.0], solid(0.2, 0.3, 0.8, 1.0), [0.0, 40.0]),
            rectangle(32, "Overhang", [80.0, 80.0], solid(0.9, 0.5, 0.1, 1.0), [200.0, 120.0])
        ] },
        card,
        { "id": id(33), "kind": "shape", "name": "On the page", "geometry": { "type": "ellipse" },
          "size": [60.0, 40.0], "fill": solid(0.5, 0.1, 0.5, 1.0),
          "transform": [1.0, 0.0, 0.0, 1.0, -90.0, 20.0] }
    ]);
    value["pages"][1]["children"] = json!([
        { "id": id(40), "kind": "artboard", "name": "Inside", "size": [160.0, 240.0], "clip_content": false,
          "children": [rectangle(41, "Block", [64.0, 64.0], solid(0.1, 0.6, 0.3, 1.0), [16.0, 16.0])] }
    ]);
    value["pages"][1]["guides"] = json!([
        { "id": id(100), "axis": "vertical", "position": 80.0 },
        { "id": id(101), "axis": "horizontal", "position": 120.0 }
    ]);
    value
}

#[test]
#[ignore = "made the committed version 1 pages fixture; run with CHROMAVEL_FIXTURE_WRITE=1"]
fn write_format_v1_pages_fixture() {
    if std::env::var_os("CHROMAVEL_FIXTURE_WRITE").is_none() {
        return;
    }
    let path = fixtures().join(V1_PAGES);
    assert!(
        !path.exists(),
        "{} exists; fixtures are never rewritten",
        path.display()
    );
    let png = gradient_png();
    let hash = imaging::hash(&png);
    let value = v1_pages_document(&hash.to_string(), png.len());
    let document = chromavel_engine::core::document_from_value(
        value,
        &chromavel_engine::core::Limits::default(),
    )
    .unwrap()
    .document;
    let manifest = Manifest::new(&document, "2026-12-22T09:00:00Z", "2026-12-22T09:30:00Z");
    let mut source = |asked| Ok((asked == hash).then(|| png.clone()));
    let file = std::fs::File::create(&path).unwrap();
    write_project(&document, &manifest, &mut source, None, file).unwrap();
}

// SPEC-EDT-012 T-13: the pages fixture opens with its pages, artboards and
// guides, and is written back with the same `document.json`.
#[test]
fn t13_pages_fixture_opens_and_is_written_back_unchanged() {
    let path = fixtures().join(V1_PAGES);
    let opened = project::open(&path).unwrap();
    let document = opened.session.document().unwrap();
    assert_eq!(opened.session.active_page(), Some(document.pages()[0]));
    let shape: Vec<_> = document
        .pages()
        .iter()
        .map(|&page| {
            let page = document.page(page).unwrap();
            let names: Vec<_> = page
                .children()
                .iter()
                .map(|&id| document.node(id).unwrap().name())
                .collect();
            (page.name(), names, page.guides().len())
        })
        .collect();
    assert_eq!(
        shape,
        [
            ("Page 1", vec!["Cover", "Card", "On the page"], 0),
            ("Second page", vec!["Inside"], 2)
        ]
    );
    let fixture = std::fs::read(&path).unwrap();
    let written = save_through_session(&fixture);
    let json = |file: &[u8]| {
        let project = read_project(Cursor::new(file.to_vec()), &Limits::default()).unwrap();
        document_to_json(&project.document).unwrap()
    };
    assert_eq!(json(&written), json(&fixture));
}

#[test]
#[ignore = "made the committed version 1 guides fixture; run with CHROMAVEL_FIXTURE_WRITE=1"]
fn write_format_v1_guides_fixture() {
    if std::env::var_os("CHROMAVEL_FIXTURE_WRITE").is_none() {
        return;
    }
    let path = fixtures().join(V1_GUIDES);
    assert!(
        !path.exists(),
        "{} exists; fixtures are never rewritten",
        path.display()
    );
    let png = gradient_png();
    let hash = imaging::hash(&png);
    let value = v1_guides_document(&hash.to_string(), png.len());
    let document = chromavel_engine::core::document_from_value(
        value,
        &chromavel_engine::core::Limits::default(),
    )
    .unwrap()
    .document;
    let manifest = Manifest::new(&document, "2026-12-20T09:00:00Z", "2026-12-20T09:30:00Z");
    let mut source = |asked| Ok((asked == hash).then(|| png.clone()));
    let file = std::fs::File::create(&path).unwrap();
    write_project(&document, &manifest, &mut source, None, file).unwrap();
}

// SPEC-EDT-011 T-5: the version 1 fixture has no guides, and the guides
// fixture opens with its guides, in their order.
#[test]
fn t5_guides_fixture_holds_its_guides() {
    let opened = project::open(&fixtures().join(V1)).unwrap();
    let document = opened.session.document().unwrap();
    for &page in document.pages() {
        assert!(document.page(page).unwrap().guides().is_empty());
    }
    let opened = project::open(&fixtures().join(V1_GUIDES)).unwrap();
    let document = opened.session.document().unwrap();
    let positions: Vec<Vec<f64>> = document
        .pages()
        .iter()
        .map(|&page| {
            let guides = document.page(page).unwrap().guides();
            guides
                .iter()
                .map(chromavel_engine::core::Guide::position)
                .collect()
        })
        .collect();
    assert_eq!(positions, [vec![160.0, 120.0, -24.5], vec![0.0]]);
}

/// The kinds of the nodes under `ids` and their descendants.
fn collect_kinds(document: &Document, ids: &[NodeId], kinds: &mut Vec<&'static str>) {
    for &id in ids {
        let kind = document.node(id).unwrap().kind();
        kinds.push(match kind {
            NodeKind::Artboard(_) => "artboard",
            NodeKind::Group(_) => "group",
            NodeKind::Shape(_) => "shape",
            NodeKind::Image(_) => "image",
            NodeKind::Text(_) => "text",
            NodeKind::Unknown(_) => "unknown",
        });
        collect_kinds(document, kind.children(), kinds);
    }
}

fn kinds(document: &Document) -> Vec<&'static str> {
    let mut kinds = Vec::new();
    for &page in document.pages() {
        collect_kinds(
            document,
            document.page(page).unwrap().children(),
            &mut kinds,
        );
    }
    kinds.sort_unstable();
    kinds.dedup();
    kinds
}

#[test]
fn t5_every_fixture_opens_with_a_clean_report() {
    let files = fixture_files();
    assert!(files.contains(&fixtures().join(V1)), "{files:?}");
    assert!(files.contains(&fixtures().join(V1_GUIDES)), "{files:?}");
    assert!(files.contains(&fixtures().join(V1_PAGES)), "{files:?}");
    for path in files {
        let opened = project::open(&path).unwrap();
        assert!(
            opened.report.is_clean(),
            "{}: {:?}",
            path.display(),
            opened.report
        );
        let document = opened.session.document().unwrap();
        assert_eq!(
            kinds(document),
            ["artboard", "group", "image", "shape", "text"],
            "{}",
            path.display()
        );
    }
}

#[test]
fn t11_saving_the_v1_fixture_through_the_session_writes_the_recorded_bytes() {
    let fixture = std::fs::read(fixtures().join(V1)).unwrap();
    let written = save_through_session(&fixture);
    let recorded = std::fs::read_to_string(fixtures().join(V1_WRITTEN)).unwrap();
    assert_eq!(imaging::hash(&written).to_string(), recorded.trim());
    // While the writer is unchanged, that is the fixture itself.
    assert_eq!(imaging::hash(&fixture).to_string(), recorded.trim());
}

#[test]
#[ignore = "needs Lavapipe; run with just test-golden"]
fn t5_every_fixture_renders_to_its_golden_image() {
    let mut failures = Vec::new();
    for path in fixture_files() {
        let mut opened = project::open(&path).unwrap();
        let document = opened.session.document().unwrap();
        let (page, artboard) = project::first_artboard(document).unwrap();
        let mut renderer =
            Renderer::headless(AdapterPreference::Software, RendererConfig::default()).unwrap();
        opened.host.upload_images(&mut renderer, document).unwrap();
        let image = renderer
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
                text: opened.session.typesetter(),
                adjustments: opened.session.adjustments(),
                unadjusted: chromavel_engine::render::NO_NODES,
            })
            .unwrap()
            .wait()
            .unwrap();
        // The reference sits beside the fixture: `all-kinds.png`.
        let mut harness = Harness::for_repository();
        harness.references = path.parent().unwrap().to_owned();
        let name = path.file_stem().unwrap().to_str().unwrap();
        if let Err(failure) = harness.check(name, &image, Tolerance::SAME_BACKEND) {
            failures.push(format!("{}: {failure}", path.display()));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
