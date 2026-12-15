//! Chromavel's headless command-line tool (M1.6).
//!
//! `chromavel render` draws a built-in test scene to a PNG with native `wgpu`, without a
//! browser; loading documents arrives with M2.4 and M2.8. The binary in `main.rs` only
//! parses arguments and prints; everything else lives here so that tests can drive it.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod image_file;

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
}

impl fmt::Display for CliError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Render(error) => error.fmt(formatter),
            Self::Image(error) => error.fmt(formatter),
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
/// [`CliError`] if rendering or writing the output fails.
pub fn run(command: &Command) -> Result<String, CliError> {
    match command {
        Command::Render(args) => render(args),
    }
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
        let Command::Render(args) = cli.command;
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
        let Command::Render(args) = cli.command;
        assert!((args.time - 1.5).abs() < f32::EPSILON);
        assert_eq!((args.width, args.height), (64, 32));
        assert_eq!(args.adapter, Adapter::Software);
        assert_eq!(args.intermediate, Intermediate::Unorm8);
    }

    #[test]
    fn render_rejects_a_zero_size_and_a_missing_output() {
        assert!(
            Cli::try_parse_from(["chromavel", "render", "-o", "a.png", "--width", "0"]).is_err()
        );
        assert!(Cli::try_parse_from(["chromavel", "render"]).is_err());
    }
}
