//! `chromavel render` end to end: arguments in, PNG out. Needs a GPU adapter (hardware or
//! Lavapipe), so it is ignored by `cargo test`; run it with `-- --ignored`.

use chromavel_cli::image_file::read_png;
use chromavel_cli::{Cli, run};
use clap::Parser;

#[test]
#[ignore = "needs a GPU adapter (hardware or Lavapipe)"]
fn render_writes_the_spike_scene_as_a_png_of_the_requested_size() {
    let output = std::env::temp_dir().join(format!("chromavel-render-{}.png", std::process::id()));
    let cli = Cli::try_parse_from([
        "chromavel",
        "render",
        "--time",
        "1.5",
        "--width",
        "96",
        "--height",
        "64",
        "--output",
        output.to_str().unwrap(),
    ])
    .unwrap();
    let report = run(&cli.command).unwrap();
    assert!(report.contains("96 × 64"), "{report}");

    let image = read_png(&output).unwrap();
    std::fs::remove_file(&output).unwrap();
    assert_eq!((image.width, image.height), (96, 64));
    // The backdrop is opaque, so every pixel is.
    assert!(
        image
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .all(|pixel| pixel[3] == 255)
    );
    let colours: std::collections::HashSet<_> = image.rgba.as_chunks::<4>().0.iter().collect();
    assert!(colours.len() > 50, "only {} colours", colours.len());
}
