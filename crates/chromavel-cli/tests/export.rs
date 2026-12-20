//! `chromavel export` (SPEC-EXP-001 FR-13): T-8's CLI part and T-18. The
//! tests export, so they need a GPU adapter (hardware or Lavapipe) and are
//! ignored by `cargo test`; `just test-golden` runs them.

#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "test helpers: a failure fails the test"
)]

use std::collections::BTreeMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::Command as Process;

use chromavel_cli::{Cli, CliError, Report, project, run, script};
use chromavel_engine::host::LocalHost;
use chromavel_engine::io::{Manifest, write_project};
use chromavel_engine::protocol::{ExportRequest, ExportTarget, ParamValue, codes};
use chromavel_engine::render::{AdapterPreference, Renderer, RendererConfig};
use chromavel_engine::session::Session;
use clap::Parser;

fn repository(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path)
}

fn scene(name: &str) -> PathBuf {
    repository(&format!("tests/golden/scenes/{name}.json"))
}

fn fixture() -> PathBuf {
    repository("tests/fixtures/format/v1/all-kinds.chromavel")
}

fn temporary(name: &str) -> PathBuf {
    let directory = std::env::temp_dir().join(format!("chromavel-export-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    directory.join(name)
}

fn text(path: &Path) -> &str {
    path.to_str().unwrap()
}

fn cli(arguments: &[&str]) -> Result<Report, CliError> {
    let mut all = vec!["chromavel", "export"];
    all.extend_from_slice(arguments);
    run(&Cli::try_parse_from(all).unwrap().command)
}

/// The engine error code of a failed export.
fn code(result: Result<Report, CliError>) -> String {
    match result {
        Err(CliError::Engine(error)) => error.code,
        other => panic!("not an engine error: {other:?}"),
    }
}

/// What `LocalHost::run_export` gives for the first artboard of `path` at 2×.
fn reference(path: &Path, format: &str, options: BTreeMap<String, ParamValue>) -> Vec<u8> {
    let (mut session, mut host): (Session, LocalHost) =
        if path.extension().is_some_and(|e| e == "chromavel") {
            let opened = project::open(path).unwrap();
            (opened.session, opened.host)
        } else {
            let scripted = script::run(&std::fs::read_to_string(path).unwrap()).unwrap();
            (scripted.session, scripted.host)
        };
    let document = session.document().unwrap();
    let artboard = document.page(document.pages()[0]).unwrap().children()[0];
    session.attach_renderer(
        Renderer::headless(AdapterPreference::Software, RendererConfig::default()).unwrap(),
    );
    host.run_export(
        &mut session,
        ExportRequest {
            target: ExportTarget::Artboard { id: artboard },
            scale: 2.0,
            format: format.to_owned(),
            options,
        },
    )
    .unwrap()
    .bytes
}

#[test]
#[ignore = "needs a GPU adapter (hardware or Lavapipe); run with just test-golden"]
fn t8_export_writes_what_the_export_task_gives_for_the_same_request() {
    for input in [fixture(), scene("shapes")] {
        let png = temporary("t8.png");
        let report = cli(&[
            text(&input),
            "--scale",
            "2",
            "--transparent",
            "--compression",
            "fast",
            "--adapter",
            "software",
            "-o",
            text(&png),
        ])
        .unwrap();
        assert!(report.output.contains("image/png"), "{report:?}");
        let expected = reference(
            &input,
            "chromavel.export.png",
            BTreeMap::from([
                (
                    "chromavel.export.png.transparent".to_owned(),
                    ParamValue::Bool(true),
                ),
                (
                    "chromavel.export.png.compression".to_owned(),
                    ParamValue::Text("fast".to_owned()),
                ),
            ]),
        );
        assert!(std::fs::read(&png).unwrap() == expected, "{input:?} PNG");

        let jpeg = temporary("t8.jpg");
        cli(&[
            text(&input),
            "--scale",
            "2",
            "--quality",
            "70",
            "--background",
            "102030",
            "--adapter",
            "software",
            "-o",
            text(&jpeg),
        ])
        .unwrap();
        let expected = reference(
            &input,
            "chromavel.export.jpeg",
            BTreeMap::from([
                (
                    "chromavel.export.jpeg.quality".to_owned(),
                    ParamValue::Number(70.0),
                ),
                (
                    "chromavel.export.jpeg.background".to_owned(),
                    ParamValue::Color([16.0 / 255.0, 32.0 / 255.0, 48.0 / 255.0, 1.0]),
                ),
            ]),
        );
        assert!(std::fs::read(&jpeg).unwrap() == expected, "{input:?} JPEG");
    }
}

#[test]
#[ignore = "needs a GPU adapter (hardware or Lavapipe); run with just test-golden"]
fn t18_refusals_exit_with_the_code_and_write_no_file() {
    let input = scene("shapes");
    let output = temporary("refused.png");
    let _ = std::fs::remove_file(&output);
    let attempt = |extra: &[&str], out: &Path| {
        let mut arguments = vec![text(&input), "--adapter", "software", "-o", text(out)];
        arguments.extend_from_slice(extra);
        cli(&arguments)
    };
    assert_eq!(
        code(attempt(&["--quality", "80"], &output)),
        codes::EXPORT_INVALID_OPTIONS
    );
    let jpeg = temporary("refused.jpg");
    let _ = std::fs::remove_file(&jpeg);
    assert_eq!(
        code(attempt(&["--transparent"], &jpeg)),
        codes::EXPORT_INVALID_OPTIONS
    );
    assert_eq!(
        code(attempt(&["--format", "gif"], &output)),
        codes::EXPORT_UNKNOWN_FORMAT
    );
    let scale = code(attempt(&["--scale", "5"], &output));
    assert!(
        scale == codes::EXPORT_TOO_LARGE || scale == codes::EXPORT_INVALID_OPTIONS,
        "{scale}"
    );
    for (flag, value) in [("--page", "1"), ("--artboard", "3")] {
        let error = attempt(&[flag, value], &output).unwrap_err();
        assert!(error.to_string().starts_with("cli.not_found"), "{error}");
    }
    assert!(!output.exists() && !jpeg.exists(), "a refusal wrote a file");

    // The binary exits non-zero and prints the code.
    let process = Process::new(env!("CARGO_BIN_EXE_chromavel"))
        .args([
            "export",
            text(&input),
            "--scale",
            "5",
            "--adapter",
            "software",
        ])
        .args(["-o", text(&output)])
        .output()
        .unwrap();
    assert!(!process.status.success());
    assert!(
        String::from_utf8_lossy(&process.stderr).contains("chromavel: export."),
        "{process:?}"
    );
    assert!(!output.exists());
}

#[test]
#[ignore = "needs a GPU adapter (hardware or Lavapipe); run with just test-golden"]
fn t18_a_missing_image_writes_the_file_and_warns_on_standard_error() {
    let scripted = script::run(&std::fs::read_to_string(scene("image-100")).unwrap()).unwrap();
    let document = scripted.session.document().unwrap();
    let input = temporary("missing-image.chromavel");
    let mut none = |_| Ok(None);
    write_project(
        document,
        &Manifest::new(document, "2026-01-02T03:04:05Z", "2026-01-02T03:04:05Z"),
        &mut none,
        None,
        File::create(&input).unwrap(),
    )
    .unwrap();
    let output = temporary("missing-image.png");
    let _ = std::fs::remove_file(&output);
    let report = cli(&[text(&input), "--adapter", "software", "-o", text(&output)]).unwrap();
    assert!(
        report
            .warnings
            .iter()
            .any(|warning| warning.starts_with(codes::EXPORT_MISSING_ASSETS)),
        "{report:?}"
    );
    assert!(output.exists());

    std::fs::remove_file(&output).unwrap();
    let process = Process::new(env!("CARGO_BIN_EXE_chromavel"))
        .args(["export", text(&input), "--adapter", "software"])
        .args(["-o", text(&output)])
        .output()
        .unwrap();
    assert!(process.status.success(), "{process:?}");
    let stderr = String::from_utf8_lossy(&process.stderr);
    assert!(
        stderr.contains("chromavel: warning: export.missing_assets"),
        "{stderr}"
    );
    assert!(!String::from_utf8_lossy(&process.stdout).contains("warning"));
    assert!(output.exists());
}

#[test]
#[ignore = "needs a GPU adapter (hardware or Lavapipe); run with just test-golden"]
fn t18_compare_reads_two_jpeg_files() {
    let input = scene("shapes");
    let first = temporary("compare-a.jpg");
    let second = temporary("compare-b.jpg");
    for (path, quality) in [(&first, "90"), (&second, "20")] {
        cli(&[
            text(&input),
            "--quality",
            quality,
            "--adapter",
            "software",
            "-o",
            text(path),
        ])
        .unwrap();
    }
    let compare = |expected: &Path, actual: &Path| {
        run(
            &Cli::try_parse_from(["chromavel", "compare", text(expected), text(actual)])
                .unwrap()
                .command,
        )
    };
    assert!(compare(&first, &first).is_ok());
    // Different qualities differ: compare decoded both files and measured them.
    let different = compare(&first, &second).unwrap_err();
    assert!(
        different.to_string().starts_with("image.mismatch"),
        "{different}"
    );
}

#[test]
#[ignore = "needs a GPU adapter (hardware or Lavapipe); run with just test-golden"]
fn spec_edt_011_t16_aids_never_reach_an_export_a_thumbnail_or_the_selection_picture() {
    use chromavel_engine::core::GuideAxis;
    use chromavel_engine::protocol::{Command, ViewOptionsPatch};

    // SPEC-EDT-011 T-16, FR-14, FR-20: with every aid on, a guide of each
    // axis and the pixel grid's zoom, the pictures are byte-identical.
    let scripted = script::run(&std::fs::read_to_string(scene("selection")).unwrap()).unwrap();
    let (mut session, mut host) = (scripted.session, scripted.host);
    session.attach_renderer(
        Renderer::headless(AdapterPreference::Software, RendererConfig::default()).unwrap(),
    );
    let document = session.document().unwrap();
    let artboard = document.page(document.pages()[0]).unwrap().children()[0];
    let mut pictures = |session: &mut Session| {
        let export = host
            .run_export(
                session,
                ExportRequest {
                    target: ExportTarget::Artboard { id: artboard },
                    scale: 1.0,
                    format: "chromavel.export.png".to_owned(),
                    options: BTreeMap::new(),
                },
            )
            .unwrap()
            .bytes;
        let thumbnail = session.render_thumbnail(512).unwrap().wait().unwrap().rgba;
        let selection = session.render_selection(4096).unwrap().wait().unwrap().rgba;
        (export, thumbnail, selection)
    };
    let off = pictures(&mut session);
    for command in [
        Command::SetCanvasSize {
            size: [256.0, 256.0],
            device_pixel_ratio: 1.0,
            pixel_size: [256, 256],
        },
        Command::SetViewOptions {
            options: ViewOptionsPatch {
                rulers: Some(true),
                grid: Some(true),
                pixel_grid: Some(true),
                guides: Some(true),
                ..ViewOptionsPatch::default()
            },
        },
        Command::AddGuide {
            axis: GuideAxis::Horizontal,
            position: Some(40.0),
        },
        Command::AddGuide {
            axis: GuideAxis::Vertical,
            position: Some(60.0),
        },
        Command::ZoomTo {
            zoom: 16.0,
            anchor: None,
        },
    ] {
        session.dispatch(command).unwrap();
    }
    assert!(
        !session.overlay().items.is_empty(),
        "the aids are in the overlay"
    );
    let on = pictures(&mut session);
    assert!(off.0 == on.0, "the export is identical");
    assert!(off.1 == on.1, "the thumbnail is identical");
    assert!(off.2 == on.2, "the selection's picture is identical");
}
