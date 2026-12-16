//! Chromavel's headless command-line tool (M1.6).
//!
//! `chromavel render` exports an artboard of a document built by a command script
//! ([`script`]) to a PNG with native `wgpu`, without a browser (SPEC-RND-001), or draws
//! the M1.4 spike scene; project files replace scripts in M2.8. The binary in `main.rs`
//! only parses arguments and prints; everything else lives here so that tests can drive
//! it.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod golden;
pub mod image_file;
pub mod store;
pub use chromavel_engine::script;

use std::fmt;
use std::path::PathBuf;

use chromavel_engine::core::{Color, Document, NodeKind};
use chromavel_engine::host::LocalHost;
use chromavel_engine::imaging::Limits;
use chromavel_engine::jobs;
use chromavel_engine::protocol::{HostReply, HostRequest, Job};
use chromavel_engine::render::spike::{HeadlessRenderer, IntermediatePreference};
use chromavel_engine::render::{
    AdapterPreference, AssetImage, ExportArea, RenderError, RenderMode, RenderRequest, Renderer,
    RendererConfig,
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
    /// Export an artboard of a scripted document to a PNG, or render the spike scene.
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
    /// A command script (JSON) that builds the document to export; without it, the
    /// built-in `--scene` is rendered.
    pub script: Option<PathBuf>,
    /// Page to export from, numbered from 0.
    #[arg(long, default_value_t = 0)]
    pub page: usize,
    /// Artboard of the page to export, numbered from 0 in back-to-front order.
    #[arg(long, default_value_t = 0)]
    pub artboard: usize,
    /// Pixels per document unit.
    #[arg(long, default_value_t = 1.0)]
    pub scale: f64,
    /// Background behind the artboard, `RRGGBB` or `RRGGBBAA`; transparent without it.
    #[arg(long, value_parser = parse_hex_color)]
    pub background: Option<Color>,
    /// The built-in scene to render without a script.
    #[arg(long, value_enum, default_value_t = Scene::Spike)]
    pub scene: Scene,
    /// Scene time in seconds; the spike scene animates (spike only).
    #[arg(long, default_value_t = 0.0)]
    pub time: f32,
    /// Width in pixels (spike only).
    #[arg(long, default_value_t = 256, value_parser = clap::value_parser!(u32).range(1..))]
    pub width: u32,
    /// Height in pixels (spike only).
    #[arg(long, default_value_t = 256, value_parser = clap::value_parser!(u32).range(1..))]
    pub height: u32,
    /// Which GPU adapter to use; golden images use `software`.
    #[arg(long, value_enum, default_value_t = Adapter::Any)]
    pub adapter: Adapter,
    /// Format of the intermediate target (spike only).
    #[arg(long, value_enum, default_value_t = Intermediate::Auto)]
    pub intermediate: Intermediate,
    /// The PNG file to write.
    #[arg(long, short)]
    pub output: PathBuf,
}

/// `RRGGBB` or `RRGGBBAA` as a color.
fn parse_hex_color(text: &str) -> Result<Color, String> {
    let hex = text.strip_prefix('#').unwrap_or(text);
    let byte = |index: usize| {
        hex.get(index..index + 2)
            .and_then(|pair| u8::from_str_radix(pair, 16).ok())
    };
    match (hex.len(), byte(0), byte(2), byte(4)) {
        (6, Some(r), Some(g), Some(b)) => Ok(Color::from_rgba8(r, g, b, 0xFF)),
        (8, Some(r), Some(g), Some(b)) => byte(6)
            .map(|a| Color::from_rgba8(r, g, b, a))
            .ok_or_else(|| format!("`{text}` is not RRGGBB or RRGGBBAA")),
        _ => Err(format!("`{text}` is not RRGGBB or RRGGBBAA")),
    }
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
    /// A script could not be read or run.
    Script(script::ScriptError),
    /// The page or artboard asked for does not exist.
    NotFound(String),
}

impl fmt::Display for CliError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Render(error) => error.fmt(formatter),
            Self::Image(error) => error.fmt(formatter),
            Self::Mismatch(report) => write!(formatter, "image.mismatch: {report}"),
            Self::Script(error) => error.fmt(formatter),
            Self::NotFound(what) => write!(formatter, "cli.not_found: {what}"),
        }
    }
}

impl std::error::Error for CliError {}

impl From<RenderError> for CliError {
    fn from(error: RenderError) -> Self {
        Self::Render(error)
    }
}

impl From<script::ScriptError> for CliError {
    fn from(error: script::ScriptError) -> Self {
        Self::Script(error)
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
    match &args.script {
        Some(path) => export(args, path),
        None => render_spike(args),
    }
}

/// Exports an artboard of the scripted document (SPEC-RND-001 FR-7).
fn export(args: &RenderArgs, path: &std::path::Path) -> Result<String, CliError> {
    let json = std::fs::read_to_string(path).map_err(|error| {
        CliError::Script(script::ScriptError::Format(format!(
            "{}: {error}",
            path.display()
        )))
    })?;
    let mut scripted = script::run(&json)?;
    let document = scripted
        .session
        .document()
        .ok_or_else(|| CliError::NotFound("the script creates no document".to_owned()))?;
    let page = *document
        .pages()
        .get(args.page)
        .ok_or_else(|| CliError::NotFound(format!("page {}", args.page)))?;
    let artboard = document
        .page(page)
        .map(|page| page.children().iter().copied())
        .into_iter()
        .flatten()
        .filter(|id| {
            document
                .node(*id)
                .is_some_and(|node| matches!(node.kind(), NodeKind::Artboard(_)))
        })
        .nth(args.artboard)
        .ok_or_else(|| {
            CliError::NotFound(format!("artboard {} of page {}", args.artboard, args.page))
        })?;
    let mut renderer = Renderer::headless(adapter(args.adapter), RendererConfig::default())?;
    upload_images(&mut renderer, document, &mut scripted.host)?;
    let image = renderer
        .render_to_image(&RenderRequest {
            document,
            page,
            mode: RenderMode::Export {
                area: ExportArea::Artboard(artboard),
                scale: args.scale,
                background: args.background,
            },
        })?
        .wait()?;
    image_file::write_png(&args.output, &image)?;
    let info = renderer.info();
    Ok(format!(
        "{} ({} × {}) on {} ({:?}, {})",
        args.output.display(),
        image.width,
        image.height,
        info.adapter,
        info.backend,
        info.driver,
    ))
}

/// Decodes every image asset of `document` from `host`'s store and uploads it, so that
/// exports show images rather than their placeholders (SPEC-AST-001).
///
/// # Errors
///
/// [`CliError::NotFound`] if an asset's bytes are missing or do not decode;
/// [`CliError::Render`] if an upload fails.
pub fn upload_images(
    renderer: &mut Renderer,
    document: &Document,
    host: &mut LocalHost,
) -> Result<(), CliError> {
    let max_dimension = Limits::WORKING_DIMENSION.min(renderer.info().max_texture_dimension_2d);
    for asset in document.assets().filter(|asset| asset.image().is_some()) {
        let request = HostRequest::Job {
            job: Job::DecodeImage {
                hash: asset.hash(),
                max_dimension,
            },
        };
        match jobs::run(request, &mut *host.store, &host.limits) {
            HostReply::Decoded { image } => renderer.upload_image(
                asset.hash(),
                &AssetImage {
                    width: image.width,
                    height: image.height,
                    levels: image.levels,
                    pixels: &image.pixels,
                },
            )?,
            HostReply::Failed { error } => {
                return Err(CliError::NotFound(format!(
                    "asset {}: {}",
                    asset.hash(),
                    error.code
                )));
            }
            HostReply::Imported { .. } => {}
        }
    }
    Ok(())
}

fn adapter(adapter: Adapter) -> AdapterPreference {
    match adapter {
        Adapter::Any => AdapterPreference::Any,
        Adapter::Software => AdapterPreference::Software,
    }
}

fn render_spike(args: &RenderArgs) -> Result<String, CliError> {
    let Scene::Spike = args.scene;
    let renderer = HeadlessRenderer::new(
        adapter(args.adapter),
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
    fn render_takes_a_script_with_page_artboard_scale_and_background() {
        let cli = Cli::try_parse_from([
            "chromavel",
            "render",
            "scene.json",
            "--page",
            "1",
            "--artboard",
            "2",
            "--scale",
            "2",
            "--background",
            "FF000080",
            "-o",
            "out.png",
        ])
        .unwrap();
        let Command::Render(args) = cli.command else {
            panic!("not render");
        };
        assert_eq!(args.script, Some(PathBuf::from("scene.json")));
        assert_eq!((args.page, args.artboard), (1, 2));
        assert!((args.scale - 2.0).abs() < f64::EPSILON);
        assert_eq!(args.background, Some(Color::from_rgba8(255, 0, 0, 0x80)));
        let defaults =
            Cli::try_parse_from(["chromavel", "render", "s.json", "-o", "o.png"]).unwrap();
        let Command::Render(args) = defaults.command else {
            panic!("not render");
        };
        assert_eq!((args.page, args.artboard, args.background), (0, 0, None));
    }

    #[test]
    fn hex_colors_need_six_or_eight_digits() {
        assert_eq!(
            parse_hex_color("#00FF00"),
            Ok(Color::from_rgba8(0, 255, 0, 255))
        );
        assert!(parse_hex_color("00FF0").is_err());
        assert!(parse_hex_color("GG0000").is_err());
    }

    #[test]
    fn render_rejects_a_zero_size_and_a_missing_output() {
        assert!(
            Cli::try_parse_from(["chromavel", "render", "-o", "a.png", "--width", "0"]).is_err()
        );
        assert!(Cli::try_parse_from(["chromavel", "render"]).is_err());
    }
}
