//! `chromavel validate`, `convert` and `render` on project files (SPEC-ENG-004
//! step 7), also with several pages (SPEC-EDT-012 T-13). The tests that render need a GPU adapter (hardware or Lavapipe), so
//! they are ignored by `cargo test`; `just test-golden` runs them.

#![expect(clippy::unwrap_used, reason = "test helpers: a failure fails the test")]

use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};

use chromavel_cli::image_file::read_png;
use chromavel_cli::{Cli, run, script};
use chromavel_engine::io::{Limits, Manifest, read_project, write_project};
use clap::Parser;

const CREATED: &str = "2026-01-02T03:04:05Z";
const MODIFIED: &str = "2026-02-03T04:05:06Z";

fn scene(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/golden/scenes")
        .join(format!("{name}.json"))
}

fn temporary(name: &str) -> PathBuf {
    let directory = std::env::temp_dir().join(format!("chromavel-project-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    directory.join(name)
}

/// Saves the document `script` builds, with its assets.
fn save(script: &str, path: &Path) {
    let scripted = script::run(script).unwrap();
    let document = scripted.session.document().unwrap();
    let store = &scripted.host.store;
    let mut source = |hash| Ok(store.get(hash).unwrap());
    write_project(
        document,
        &Manifest::new(document, CREATED, MODIFIED),
        &mut source,
        None,
        File::create(path).unwrap(),
    )
    .unwrap();
}

/// Saves the document the golden scene script `name` builds.
fn save_scene(name: &str, path: &Path) {
    save(&std::fs::read_to_string(scene(name)).unwrap(), path);
}

fn cli(arguments: &[&str]) -> Result<String, chromavel_cli::CliError> {
    let mut all = vec!["chromavel"];
    all.extend_from_slice(arguments);
    run(&Cli::try_parse_from(all).unwrap().command).map(|report| report.output)
}

fn text(path: &Path) -> &str {
    path.to_str().unwrap()
}

#[test]
fn validate_describes_a_project_with_its_assets() {
    let path = temporary("validate.chromavel");
    save_scene("image-100", &path);
    let report = cli(&["validate", text(&path)]).unwrap();
    assert!(report.contains("valid; format version 1"), "{report}");
    assert!(report.contains("1 asset(s)"), "{report}");
    assert!(!report.contains("missing"), "{report}");
}

#[test]
fn validate_names_missing_fonts() {
    let path = temporary("missing-font.chromavel");
    save_scene("text-missing", &path);
    let report = cli(&["validate", text(&path)]).unwrap();
    assert!(report.contains("missing fonts: "), "{report}");
}

#[test]
fn validate_refuses_a_file_that_is_not_a_project() {
    let path = temporary("not-a-project.chromavel");
    std::fs::write(&path, b"plain text, not a ZIP archive").unwrap();
    let error = cli(&["validate", text(&path)]).unwrap_err().to_string();
    assert!(error.contains("format.not_a_project"), "{error}");
}

#[test]
fn convert_rewrites_deterministically_and_keeps_the_manifest_times() {
    let input = temporary("convert-in.chromavel");
    let first = temporary("convert-1.chromavel");
    let second = temporary("convert-2.chromavel");
    save_scene("image-100", &input);
    let report = cli(&["convert", text(&input), text(&first), "--no-thumbnail"]).unwrap();
    assert!(report.contains("-> "), "{report}");
    cli(&["convert", text(&first), text(&second), "--no-thumbnail"]).unwrap();
    assert_eq!(
        std::fs::read(&first).unwrap(),
        std::fs::read(&second).unwrap()
    );
    assert!(!temporary("convert-1.chromavel.partial").exists());

    let mut project = read_project(
        BufReader::new(File::open(&second).unwrap()),
        &Limits::default(),
    )
    .unwrap();
    assert_eq!(
        (
            project.manifest.created.as_str(),
            project.manifest.modified.as_str()
        ),
        (CREATED, MODIFIED)
    );
    assert!(project.report.is_clean(), "{:?}", project.report);
    let hashes: Vec<_> = project.available_assets().collect();
    assert_eq!(hashes.len(), 1);
    assert!(project.asset(hashes[0]).unwrap().is_some());
}

#[test]
fn convert_of_a_bad_file_leaves_the_output_untouched() {
    let input = temporary("bad.chromavel");
    let output = temporary("kept.chromavel");
    std::fs::write(&input, b"PK\x03\x04 truncated").unwrap();
    std::fs::write(&output, b"previous").unwrap();
    let error = cli(&["convert", text(&input), text(&output), "--no-thumbnail"])
        .unwrap_err()
        .to_string();
    assert!(error.contains("format."), "{error}");
    assert_eq!(std::fs::read(&output).unwrap(), b"previous");
    assert!(!temporary("kept.chromavel.partial").exists());
}

#[test]
#[ignore = "needs a GPU adapter (hardware or Lavapipe)"]
fn render_draws_a_project_as_it_draws_its_script() {
    for name in ["image-100", "text-latin", "shapes"] {
        let project = temporary(&format!("{name}.chromavel"));
        save_scene(name, &project);
        let from_script = temporary(&format!("{name}-script.png"));
        let from_project = temporary(&format!("{name}-project.png"));
        for (source, output) in [(scene(name), &from_script), (project, &from_project)] {
            cli(&[
                "render",
                text(&source),
                "--adapter",
                "software",
                "-o",
                text(output),
            ])
            .unwrap();
        }
        let (expected, actual) = (
            read_png(&from_script).unwrap(),
            read_png(&from_project).unwrap(),
        );
        assert_eq!(
            (expected.width, expected.height),
            (actual.width, actual.height)
        );
        assert!(expected.rgba == actual.rgba, "{name} differs");
    }
}

#[test]
#[ignore = "needs a GPU adapter (hardware or Lavapipe)"]
fn convert_renders_a_thumbnail_of_the_first_artboard_within_512_pixels() {
    let input = temporary("thumbnail-in.chromavel");
    let output = temporary("thumbnail-out.chromavel");
    save(
        r#"{ "steps": [{ "command": {
            "type": "NewDocument", "name": "Large", "pageName": "Page 1",
            "artboardName": "Artboard", "artboardSize": [1024, 768],
            "background": { "type": "solid", "color": [0, 0, 1, 1] }
        } }] }"#,
        &input,
    );
    cli(&[
        "convert",
        text(&input),
        text(&output),
        "--adapter",
        "software",
    ])
    .unwrap();
    let mut project = read_project(
        BufReader::new(File::open(&output).unwrap()),
        &Limits::default(),
    )
    .unwrap();
    let png = project.thumbnail().unwrap().expect("a thumbnail");
    let path = temporary("thumbnail.png");
    std::fs::write(&path, png).unwrap();
    let thumbnail = read_png(&path).unwrap();
    assert_eq!((thumbnail.width, thumbnail.height), (512, 384));
    // The artboard's blue background, opaque.
    assert_eq!(&thumbnail.rgba[..4], &[0, 0, 255, 255]);
}

#[test]
#[ignore = "needs a GPU adapter (hardware or Lavapipe)"]
fn a_hand_edited_file_renders_the_rest_and_keeps_unknown_data_on_convert() {
    // SPEC-ENG-004 acceptance: unknown members and an unknown node kind load,
    // the rest is displayed, and saving keeps the unknown data.
    let id = |raw: u128| format!("{raw:032x}");
    let value = serde_json::json!({
        "id": id(1), "name": "Hand edited", "color_space": "srgb", "future_document": [1, 2],
        "pages": [{ "id": id(2), "name": "Page 1", "children": [{
            "id": id(3), "kind": "artboard", "name": "A", "size": [100.0, 100.0], "clip_content": true,
            "background": { "type": "solid", "color": [1.0, 1.0, 1.0, 1.0] },
            "children": [
                { "id": id(4), "kind": "hyperpath", "name": "Mystery", "sides": 7 },
                { "id": id(5), "kind": "shape", "name": "Red", "future_member": "kept",
                  "geometry": { "type": "rectangle", "corner_radii": [0.0, 0.0, 0.0, 0.0] },
                  "size": [40.0, 40.0], "transform": [1.0, 0.0, 0.0, 1.0, 50.0, 50.0],
                  "fill": { "type": "solid", "color": [1.0, 0.0, 0.0, 1.0] } }
            ]
        }] }]
    });
    let document = chromavel_engine::core::document_from_value(
        value,
        &chromavel_engine::core::Limits::default(),
    )
    .unwrap()
    .document;
    let input = temporary("hand-edited.chromavel");
    let mut none = |_| Ok(None);
    write_project(
        &document,
        &Manifest::new(&document, CREATED, MODIFIED),
        &mut none,
        None,
        File::create(&input).unwrap(),
    )
    .unwrap();

    let report = cli(&["validate", text(&input)]).unwrap();
    assert!(
        report.contains("unknown node kinds kept: hyperpath"),
        "{report}"
    );
    let png = temporary("hand-edited.png");
    cli(&[
        "render",
        text(&input),
        "--adapter",
        "software",
        "-o",
        text(&png),
    ])
    .unwrap();
    let image = read_png(&png).unwrap();
    let at = |x: u32, y: u32| {
        let i = ((y * image.width + x) * 4) as usize;
        image.rgba[i..i + 4].to_vec()
    };
    assert_eq!(at(70, 70), [255, 0, 0, 255], "the known shape is drawn");
    assert_eq!(at(20, 80), [255, 255, 255, 255], "the background is drawn");

    let output = temporary("hand-edited-converted.chromavel");
    cli(&["convert", text(&input), text(&output), "--no-thumbnail"]).unwrap();
    let project = read_project(
        BufReader::new(File::open(&output).unwrap()),
        &Limits::default(),
    )
    .unwrap();
    let saved: serde_json::Value =
        serde_json::from_slice(&chromavel_engine::io::document_to_json(&project.document).unwrap())
            .unwrap();
    assert_eq!(saved["future_document"], serde_json::json!([1, 2]));
    let children = &saved["pages"][0]["children"][0]["children"];
    assert_eq!(
        children[0],
        serde_json::json!({ "id": id(4), "kind": "hyperpath", "name": "Mystery", "sides": 7 })
    );
    assert_eq!(children[1]["future_member"], "kept");
}

/// The fixture with several pages and artboards (SPEC-EDT-012 T-13).
fn pages_fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/format/v1/pages.chromavel")
}

#[test]
fn validate_and_convert_accept_a_project_with_several_pages() {
    let input = pages_fixture();
    let report = cli(&["validate", text(&input)]).unwrap();
    assert!(report.contains("2 page(s)"), "{report}");
    let output = temporary("pages.chromavel");
    cli(&["convert", text(&input), text(&output), "--no-thumbnail"]).unwrap();
    let document = |path: &Path| {
        let file = BufReader::new(File::open(path).unwrap());
        read_project(file, &Limits::default()).unwrap().document
    };
    assert_eq!(document(&input), document(&output));
}

#[test]
#[ignore = "needs a GPU adapter (hardware or Lavapipe)"]
fn render_draws_the_page_a_script_ends_on_and_the_one_asked_for() {
    let script = scene("page-second");
    let project = temporary("page-second.chromavel");
    save_scene("page-second", &project);
    let output = temporary("page.png");
    let render = |input: &Path, page: Option<&str>| {
        let mut arguments = vec!["render", text(input), "--adapter", "software"];
        arguments.extend(page.into_iter().flat_map(|page| ["--page", page]));
        arguments.extend(["-o", text(&output)]);
        cli(&arguments).unwrap();
        let image = read_png(&output).unwrap();
        // Inside the square of the first page only, and of the second only.
        let at = |x: u32, y: u32| image.rgba[((y * image.width + x) * 4) as usize];
        (at(30, 30), at(170, 170))
    };
    let (first, second) = ((230, 255), (255, 38));
    let near = |actual: (u8, u8), expected: (u8, u8)| {
        assert!(
            actual.0.abs_diff(expected.0) <= 1 && actual.1.abs_diff(expected.1) <= 1,
            "{actual:?}, expected {expected:?}"
        );
    };
    near(render(&script, None), second);
    near(render(&script, Some("0")), first);
    near(render(&script, Some("1")), second);
    // A project file opens on its first page.
    near(render(&project, None), first);
}
