//! `chromavel render` end to end: arguments in, PNG out. Needs a GPU adapter (hardware or
//! Lavapipe), so it is ignored by `cargo test`; run it with `-- --ignored`.

use chromavel_cli::{Cli, run};
use clap::Parser;

#[test]
#[ignore = "needs a GPU adapter (hardware or Lavapipe)"]
fn render_exports_an_artboard_of_a_script_with_straight_alpha() {
    // SPEC-RND-001 T-7 through the CLI: the PNG holds straight alpha.
    let output = std::env::temp_dir().join(format!("chromavel-export-{}.png", std::process::id()));
    let script = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/golden/scenes/export.json"
    );
    let cli = Cli::try_parse_from([
        "chromavel",
        "render",
        script,
        "--scale",
        "2",
        "--output",
        output.to_str().unwrap(),
    ])
    .unwrap();
    let report = run(&cli.command).unwrap().output;
    assert!(report.contains("200 × 200"), "{report}");
    let bytes = std::fs::read(&output).unwrap();
    std::fs::remove_file(&output).unwrap();
    let decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    let mut reader = decoder.read_info().unwrap();
    let mut rgba = vec![0; reader.output_buffer_size().unwrap()];
    reader.next_frame(&mut rgba).unwrap();
    let at = |x: usize, y: usize| &rgba[(y * 200 + x) * 4..(y * 200 + x) * 4 + 4];
    assert_eq!(at(4, 4), [0, 0, 0, 0]);
    // Red at 50% alone: straight (255, 0, 0) at alpha 128.
    let red = at(181, 101);
    assert!(
        red[0] >= 254 && red[1] == 0 && red[2] == 0 && red[3].abs_diff(128) <= 1,
        "{red:?}"
    );

    let missing = Cli::try_parse_from([
        "chromavel",
        "render",
        script,
        "--artboard",
        "5",
        "-o",
        output.to_str().unwrap(),
    ])
    .unwrap();
    assert!(
        run(&missing.command)
            .unwrap_err()
            .to_string()
            .starts_with("cli.not_found")
    );
}
