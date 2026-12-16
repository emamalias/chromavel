//! Chromavel's headless command-line tool (M1.6).
//!
//! `chromavel render` draws a built-in test scene to a PNG with native `wgpu`, without a
//! browser; loading documents arrives with M2.4 and M2.8. The binary in `main.rs` only
//! parses arguments and prints; everything else lives here so that tests can drive it.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod golden;
pub mod image_file;
pub mod script;

use std::fmt;
use std::path::PathBuf;

use chromavel_engine::render::spike::{
    AdapterPreference, HeadlessRenderer, IntermediatePreference, RenderError,
};
use clap::{Parser, Subcommand, ValueEnum};

/// The command line.
#[derive(Debug, Parser)]
#[command(name = "chromavel", version, about = "Chromavel headless tool")]
pub struct Cli {
    /// What to do.
    #[command(subcommand)]
    pub command: Command,
}

/// The subcommands.
#[derive(Debug, Subcommand)]
pub enum Command {
    /// Render a built-in test scene to a PNG.
    Render(RenderArgs),
    /// Compare an image with a reference, as golden tests do; fails beyond the tolerance.
    Compare(CompareArgs),
}

/// Arguments of `chromavel compare`.
#[derive(Debug, clap::Args)]
pub struct CompareArgs {
    /// The reference PNG.
    pub expected: PathBuf,
    /// The PNG to check.
    pub actual: PathBuf,
    /// Which tolerance class applies (testing-strategy.md, "Golden image tests").
    #[arg(long, value_enum, default_value_t = ToleranceClass::SameBackend)]
    pub tolerance: ToleranceClass,
    /// Where to write a difference image when the comparison fails.
    #[arg(long)]
    pub difference: Option<PathBuf>,
}

/// The `--tolerance` choices.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum ToleranceClass {
    /// Same backend and adapter as the reference: identical.
    SameBackend,
    /// Another backend, adapter or browser.
    CrossBackend,
}

impl ToleranceClass {
    fn tolerance(self) -> golden::Tolerance {
        match self {
            Self::SameBackend => golden::Tolerance::SAME_BACKEND,
            Self::CrossBackend => golden::Tolerance::CROSS_BACKEND,
        }
    }
}

/// Arguments of `chromavel render`.
#[derive(Debug, clap::Args)]
pub struct RenderArgs {
    /// The scene to render.
    #[arg(long, value_enum, default_value_t = Scene::Spike)]
    pub scene: Scene,
    /// Scene time in seconds; the spike scene animates.
    #[arg(long, default_value_t = 0.0)]
    pub time: f32,
    /// Width in pixels.
    #[arg(long, default_value_t = 256, value_parser = clap::value_parser!(u32).range(1..))]
    pub width: u32,
    /// Height in pixels.
    #[arg(long, default_value_t = 256, value_parser = clap::value_parser!(u32).range(1..))]
    pub height: u32,
    /// Which GPU adapter to use; golden images use `software`.
    #[arg(long, value_enum, default_value_t = Adapter::Any)]
    pub adapter: Adapter,
    /// Format of the intermediate target.
    #[arg(long, value_enum, default_value_t = Intermediate::Auto)]
    pub intermediate: Intermediate,
    /// The PNG file to write.
    #[arg(long, short)]
    pub output: PathBuf,
}

/// Built-in scenes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum Scene {
    /// The M1.4 rendering-spike scene: textured, transformed, semi-transparent quads.
    Spike,
}

/// The `--adapter` choices.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum Adapter {
    /// The most capable adapter, hardware when there is one.
    Any,
    /// A software adapter only (Lavapipe).
    Software,
}

/// The `--intermediate` choices.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum Intermediate {
    /// 16-bit float where the device can render to it, else 8-bit.
    Auto,
    /// 8-bit, the fallback (OQ-06).
    Unorm8,
}

/// Why a command failed.
#[derive(Debug)]
pub enum CliError {
    /// Rendering failed; carries the renderer's error code.
    Render(RenderError),
    /// An image file could not be read or written.
    Image(image_file::ImageFileError),
    /// `compare` found the images different beyond the tolerance; the report says how.
    Mismatch(String),
}

impl fmt::Display for CliError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Render(error) => error.fmt(formatter),
            Self::Image(error) => error.fmt(formatter),
            Self::Mismatch(report) => write!(formatter, "image.mismatch: {report}"),
        }
    }
}

impl std::error::Error for CliError {}

impl From<RenderError> for CliError {
    fn from(error: RenderError) -> Self {
        Self::Render(error)
    }
}

impl From<image_file::ImageFileError> for CliError {
    fn from(error: image_file::ImageFileError) -> Self {
        Self::Image(error)
    }
}

/// Runs `command` and returns the report to print.
///
/// # Errors
///
/// [`CliError`] if rendering fails, a file cannot be read or written, or `compare`
/// finds the images different beyond the tolerance.
pub fn run(command: &Command) -> Result<String, CliError> {
    match command {
        Command::Render(args) => render(args),
        Command::Compare(args) => compare(args),
    }
}

fn compare(args: &CompareArgs) -> Result<String, CliError> {
    let expected = image_file::read_png(&args.expected)?;
    let actual = image_file::read_png(&args.actual)?;
    let tolerance = args.tolerance.tolerance();
    let Some(difference) = golden::compare(&expected, &actual, tolerance) else {
        return Err(CliError::Mismatch(format!(
            "sizes differ: {} × {} expected, {} × {} actual",
            expected.width, expected.height, actual.width, actual.height
        )));
    };
    if difference.passes(tolerance) {
        return Ok(difference.to_string());
    }
    if let Some(path) = &args.difference {
        image_file::write_png(
            path,
            &golden::difference_image(&expected, &actual, tolerance),
        )?;
    }
    Err(CliError::Mismatch(difference.to_string()))
}

fn render(args: &RenderArgs) -> Result<String, CliError> {
    let Scene::Spike = args.scene;
    let renderer = HeadlessRenderer::new(
        match args.adapter {
            Adapter::Any => AdapterPreference::Any,
            Adapter::Software => AdapterPreference::Software,
        },
        match args.intermediate {
            Intermediate::Auto => IntermediatePreference::Auto,
            Intermediate::Unorm8 => IntermediatePreference::Unorm8,
        },
    )?;
    let image = renderer.render(args.time, args.width, args.height)?;
    image_file::write_png(&args.output, &image)?;
    let info = renderer.info();
    Ok(format!(
        "{} ({} × {}) on {} ({:?}, {}), intermediate {:?}",
        args.output.display(),
        image.width,
        image.height,
        info.adapter,
        info.backend,
        info.driver,
        info.intermediate_format,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_defaults_to_the_spike_scene_at_256_pixels() {
        let cli = Cli::try_parse_from(["chromavel", "render", "-o", "out.png"]).unwrap();
        let Command::Render(args) = cli.command else {
            panic!("not render");
        };
        assert_eq!(args.scene, Scene::Spike);
        assert_eq!((args.width, args.height), (256, 256));
        assert_eq!(args.adapter, Adapter::Any);
        assert_eq!(args.intermediate, Intermediate::Auto);
    }

    #[test]
    fn render_takes_size_time_adapter_and_intermediate() {
        let cli = Cli::try_parse_from([
            "chromavel",
            "render",
            "--time",
            "1.5",
            "--width",
            "64",
            "--height",
            "32",
            "--adapter",
            "software",
            "--intermediate",
            "unorm8",
            "--output",
            "out.png",
        ])
        .unwrap();
        let Command::Render(args) = cli.command else {
            panic!("not render");
        };
        assert!((args.time - 1.5).abs() < f32::EPSILON);
        assert_eq!((args.width, args.height), (64, 32));
        assert_eq!(args.adapter, Adapter::Software);
        assert_eq!(args.intermediate, Intermediate::Unorm8);
    }

    #[test]
    fn compare_takes_two_images_a_tolerance_and_a_difference_path() {
        let cli = Cli::try_parse_from([
            "chromavel",
            "compare",
            "a.png",
            "b.png",
            "--tolerance",
            "cross-backend",
            "--difference",
            "d.png",
        ])
        .unwrap();
        let Command::Compare(args) = cli.command else {
            panic!("not compare");
        };
        assert_eq!(args.tolerance, ToleranceClass::CrossBackend);
        assert_eq!(args.difference, Some(PathBuf::from("d.png")));
        let defaults = Cli::try_parse_from(["chromavel", "compare", "a.png", "b.png"]).unwrap();
        let Command::Compare(args) = defaults.command else {
            panic!("not compare");
        };
        assert_eq!(args.tolerance, ToleranceClass::SameBackend);
    }

    #[test]
    fn render_rejects_a_zero_size_and_a_missing_output() {
        assert!(
            Cli::try_parse_from(["chromavel", "render", "-o", "a.png", "--width", "0"]).is_err()
        );
        assert!(Cli::try_parse_from(["chromavel", "render"]).is_err());
    }
}
