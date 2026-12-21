//! Chromavel's headless command-line tool (M1.6).
//!
//! `chromavel render` exports an artboard of a project file or of a document built by a
//! command script ([`script`]) to a PNG with native `wgpu`, without a browser
//! (SPEC-RND-001), as the golden harness draws it; `export` exports it through the
//! session's export task in any registered format ([`export`], SPEC-EXP-001);
//! `validate` and `convert` read and
//! rewrite project files ([`project`], SPEC-ENG-004). The binary in `main.rs`
//! only parses arguments and prints; everything else lives here so that tests can drive
//! it.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod export;
pub mod golden;
pub mod image_file;
pub mod project;
pub mod store;
pub use chromavel_engine::script;

use std::fmt;
use std::path::PathBuf;

use chromavel_engine::core::{Color, NodeId, NodeKind, PageId};
use chromavel_engine::host::LocalHost;
use chromavel_engine::protocol::{EngineError, ErrorParam};
use chromavel_engine::render::{
    AdapterPreference, ExportArea, RenderError, RenderMode, RenderRequest, Renderer, RendererConfig,
};
use chromavel_engine::session::Session;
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
    /// Export an artboard of a project file or a scripted document to a PNG.
    Render(RenderArgs),
    /// Export an artboard through the export task, as the editor does (PNG, JPEG).
    Export(export::ExportArgs),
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
    /// The reference image, PNG or JPEG.
    pub expected: PathBuf,
    /// The image to check, PNG or JPEG.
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
    /// A project file (`.chromavel`) or a command script (JSON) that builds the document
    /// to export.
    pub script: PathBuf,
    /// Page to export from, numbered from 0; without it, the first page of a project
    /// file, or the page that is active when a script ends.
    #[arg(long)]
    pub page: Option<usize>,
    /// Artboard of the page to export, numbered from 0 in back-to-front order.
    #[arg(long, default_value_t = 0)]
    pub artboard: usize,
    /// Pixels per document unit.
    #[arg(long, default_value_t = 1.0)]
    pub scale: f64,
    /// Background behind the artboard, `RRGGBB` or `RRGGBBAA`; transparent without it.
    #[arg(long, value_parser = parse_hex_color)]
    pub background: Option<Color>,
    /// Which GPU adapter to use; golden images use `software`.
    #[arg(long, value_enum, default_value_t = Adapter::Any)]
    pub adapter: Adapter,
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

/// The `--adapter` choices.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum Adapter {
    /// The most capable adapter, hardware when there is one.
    Any,
    /// A software adapter only (Lavapipe).
    Software,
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
    /// The engine refused or failed the command; carries its error.
    Engine(EngineError),
}

/// What a command reports: its output, and warnings that do not fail it.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// Printed to standard output.
    pub output: String,
    /// Printed to standard error; the exit status stays success.
    pub warnings: Vec<String>,
}

impl From<String> for Report {
    fn from(output: String) -> Self {
        Self {
            output,
            warnings: Vec::new(),
        }
    }
}

/// An engine error as one line: its code, its parameters and its detail.
#[must_use]
pub fn describe(error: &EngineError) -> String {
    let mut line = error.code.clone();
    for (name, value) in error.params.iter().flatten() {
        let value = match value {
            ErrorParam::Bool(value) => value.to_string(),
            ErrorParam::Number(value) => value.to_string(),
            ErrorParam::Text(value) => value.clone(),
        };
        line.push_str(&format!(" {name}={value}"));
    }
    if let Some(debug) = &error.debug {
        line.push_str(&format!(" ({debug})"));
    }
    line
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
            Self::Engine(error) => formatter.write_str(&describe(error)),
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
pub fn run(command: &Command) -> Result<Report, CliError> {
    match command {
        Command::Render(args) => render(args).map(Report::from),
        Command::Export(args) => export::export(args),
        Command::Compare(args) => compare(args).map(Report::from),
        Command::Validate(args) => project::validate(&args.file).map(Report::from),
        Command::Convert(args) => project::convert(
            &args.input,
            &args.output,
            (!args.no_thumbnail).then(|| adapter(args.adapter)),
        )
        .map(Report::from),
    }
}

fn compare(args: &CompareArgs) -> Result<String, CliError> {
    let expected = image_file::read_image(&args.expected)?;
    let actual = image_file::read_image(&args.actual)?;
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
    export(args, &args.script)
}

/// The session and host of a project file (`.chromavel`) or of the document a
/// command script builds.
pub(crate) fn open_document(path: &std::path::Path) -> Result<(Session, LocalHost), CliError> {
    if path
        .extension()
        .is_some_and(|extension| extension == "chromavel")
    {
        let opened = project::open(path)?;
        return Ok((opened.session, opened.host));
    }
    let json = std::fs::read_to_string(path).map_err(|error| {
        CliError::Script(script::ScriptError::Format(format!(
            "{}: {error}",
            path.display()
        )))
    })?;
    let scripted = script::run(&json)?;
    Ok((scripted.session, scripted.host))
}

/// The page numbered `page`, or the active page, and its artboard numbered
/// `artboard`, from 0. An opened project file's active page is its first
/// (SPEC-EDT-012 FR-1).
pub(crate) fn find_artboard(
    session: &Session,
    page: Option<usize>,
    artboard: usize,
) -> Result<(PageId, NodeId), CliError> {
    let document = session
        .document()
        .ok_or_else(|| CliError::NotFound("the script creates no document".to_owned()))?;
    let page_name = page.map_or_else(
        || "the active page".to_owned(),
        |page| format!("page {page}"),
    );
    let page_id = match page {
        Some(page) => document.pages().get(page).copied(),
        None => session.active_page(),
    }
    .ok_or_else(|| CliError::NotFound(page_name.clone()))?;
    let artboard_id = document
        .page(page_id)
        .map(|page| page.children().iter().copied())
        .into_iter()
        .flatten()
        .filter(|id| {
            document
                .node(*id)
                .is_some_and(|node| matches!(node.kind(), NodeKind::Artboard(_)))
        })
        .nth(artboard)
        .ok_or_else(|| CliError::NotFound(format!("artboard {artboard} of {page_name}")))?;
    Ok((page_id, artboard_id))
}

/// Exports an artboard of the project file or scripted document (SPEC-RND-001 FR-7).
fn export(args: &RenderArgs, path: &std::path::Path) -> Result<String, CliError> {
    let (session, mut host) = open_document(path)?;
    let document = session
        .document()
        .ok_or_else(|| CliError::NotFound("the script creates no document".to_owned()))?;
    let (page, artboard) = find_artboard(&session, args.page, args.artboard)?;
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
                omit_artboard_background: false,
                tile: None,
            },
            text: session.typesetter(),
            adjustments: session.adjustments(),
            unadjusted: chromavel_engine::render::NO_NODES,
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

pub(crate) fn adapter(adapter: Adapter) -> AdapterPreference {
    match adapter {
        Adapter::Any => AdapterPreference::Any,
        Adapter::Software => AdapterPreference::Software,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_needs_a_file() {
        assert!(Cli::try_parse_from(["chromavel", "render", "-o", "out.png"]).is_err());
        let cli = Cli::try_parse_from([
            "chromavel",
            "render",
            "s.json",
            "--adapter",
            "software",
            "-o",
            "out.png",
        ])
        .unwrap();
        let Command::Render(args) = cli.command else {
            panic!("not render");
        };
        assert_eq!(args.adapter, Adapter::Software);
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
        assert_eq!(args.script, PathBuf::from("scene.json"));
        assert_eq!((args.page, args.artboard), (Some(1), 2));
        assert!((args.scale - 2.0).abs() < f64::EPSILON);
        assert_eq!(args.background, Some(Color::from_rgba8(255, 0, 0, 0x80)));
        let defaults =
            Cli::try_parse_from(["chromavel", "render", "s.json", "-o", "o.png"]).unwrap();
        let Command::Render(args) = defaults.command else {
            panic!("not render");
        };
        assert_eq!((args.page, args.artboard, args.background), (None, 0, None));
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
