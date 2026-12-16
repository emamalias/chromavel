//! Chromavel's headless command-line tool (M1.6).
//!
//! `chromavel render` exports an artboard of a project file or of a document built by a
//! command script ([`script`]) to a PNG with native `wgpu`, without a browser
//! (SPEC-RND-001), or draws the M1.4 spike scene; `validate` and `convert` read and
//! rewrite project files ([`project`], SPEC-ENG-004). The binary in `main.rs`
//! only parses arguments and prints; everything else lives here so that tests can drive
//! it.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod golden;
pub mod image_file;
pub mod project;
pub mod store;
pub use chromavel_engine::script;

use std::fmt;
use std::path::PathBuf;

use chromavel_engine::core::{Color, NodeKind};
use chromavel_engine::render::spike::{HeadlessRenderer, IntermediatePreference};
use chromavel_engine::render::{
    AdapterPreference, ExportArea, RenderError, RenderMode, RenderRequest, Renderer, RendererConfig,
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
    /// Export an artboard of a project file or a scripted document to a PNG, or render
    /// the spike scene.
    Render(RenderArgs),
    /// Check that a project file opens, and report what loading noticed.
    Validate(ValidateArgs),
    /// Rewrite a project file at the current format version.
    Convert(ConvertArgs),
    /// Compare an image with a reference, as golden tests do; fails beyond the tolerance.
    Compare(CompareArgs),
}

/// Arguments of `chromavel validate`.
#[derive(Debug, clap::Args)]
pub struct ValidateArgs {
    /// The `.chromavel` file.
    pub file: PathBuf,
}

/// Arguments of `chromavel convert`.
#[derive(Debug, clap::Args)]
pub struct ConvertArgs {
    /// The `.chromavel` file to read.
    pub input: PathBuf,
    /// The `.chromavel` file to write; replaced only once it is complete.
    pub output: PathBuf,
    /// Which GPU adapter renders the new thumbnail.
    #[arg(long, value_enum, default_value_t = Adapter::Any)]
    pub adapter: Adapter,
    /// Keep the input's thumbnail instead of rendering one.
    #[arg(long)]
    pub no_thumbnail: bool,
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
    /// Another backend for the spike scene, whose edges are not anti-aliased (TD-35).
    UnaliasedEdges,
}

impl ToleranceClass {
    fn tolerance(self) -> golden::Tolerance {
        match self {
            Self::SameBackend => golden::Tolerance::SAME_BACKEND,
            Self::CrossBackend => golden::Tolerance::CROSS_BACKEND,
            Self::UnaliasedEdges => golden::Tolerance::UNALIASED_EDGES,
        }
    }
}

/// Arguments of `chromavel render`.
#[derive(Debug, clap::Args)]
pub struct RenderArgs {
    /// A project file (`.chromavel`) or a command script (JSON) that builds the document
    /// to export; without it, the built-in `--scene` is rendered.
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
    /// A project file could not be read or written; the message starts with the
    /// `format.*` code where there is one.
    Project(String),
}

impl fmt::Display for CliError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Render(error) => error.fmt(formatter),
            Self::Image(error) => error.fmt(formatter),
            Self::Mismatch(report) => write!(formatter, "image.mismatch: {report}"),
            Self::Script(error) => error.fmt(formatter),
            Self::NotFound(what) => write!(formatter, "cli.not_found: {what}"),
            Self::Project(message) => formatter.write_str(message),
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
        Command::Validate(args) => project::validate(&args.file),
        Command::Convert(args) => project::convert(
            &args.input,
            &args.output,
            (!args.no_thumbnail).then(|| adapter(args.adapter)),
        ),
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

/// Exports an artboard of the project file or scripted document (SPEC-RND-001 FR-7).
fn export(args: &RenderArgs, path: &std::path::Path) -> Result<String, CliError> {
    let (session, mut host) = if path
        .extension()
        .is_some_and(|extension| extension == "chromavel")
    {
        let opened = project::open(path)?;
        (opened.session, opened.host)
    } else {
        let json = std::fs::read_to_string(path).map_err(|error| {
            CliError::Script(script::ScriptError::Format(format!(
                "{}: {error}",
                path.display()
            )))
        })?;
        let scripted = script::run(&json)?;
        (scripted.session, scripted.host)
    };
    let document = session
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
    host.upload_images(&mut renderer, document)
        .map_err(|error| CliError::NotFound(format!("an image: {}", error.code)))?;
    let image = renderer
        .render_to_image(&RenderRequest {
            document,
            page,
            mode: RenderMode::Export {
                area: ExportArea::Artboard(artboard),
                scale: args.scale,
                background: args.background,
            },
            text: session.typesetter(),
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
    fn validate_and_convert_take_their_files() {
        let cli = Cli::try_parse_from(["chromavel", "validate", "a.chromavel"]).unwrap();
        let Command::Validate(args) = cli.command else {
            panic!("not validate");
        };
        assert_eq!(args.file, PathBuf::from("a.chromavel"));
        let cli = Cli::try_parse_from([
            "chromavel",
            "convert",
            "a.chromavel",
            "b.chromavel",
            "--no-thumbnail",
        ])
        .unwrap();
        let Command::Convert(args) = cli.command else {
            panic!("not convert");
        };
        assert_eq!(
            (args.input, args.output),
            (PathBuf::from("a.chromavel"), PathBuf::from("b.chromavel"))
        );
        assert!(args.no_thumbnail);
        assert_eq!(args.adapter, Adapter::Any);
        assert!(Cli::try_parse_from(["chromavel", "convert", "a.chromavel"]).is_err());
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
