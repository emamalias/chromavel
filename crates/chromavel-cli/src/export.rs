//! `chromavel export` (SPEC-EXP-001 FR-13): an artboard of a project file or of
//! a scripted document, through the session's export task, as the browser
//! exports it.
//!
//! The command holds no list of formats and no option of one: `--format`
//! names an exporter of the registry by the last part of its ID or by its
//! extension, and each option flag sets the option of the chosen exporter's
//! schema whose ID ends in the flag's name.

use std::path::{Path, PathBuf};

use chromavel_engine::exporters::{Exporter, ExporterRegistry, Params};
use chromavel_engine::protocol::{
    EngineError, ErrorParam, ExportRequest, ExportTarget, ParamKind, ParamValue, Severity, codes,
};
use chromavel_engine::render::{Renderer, RendererConfig};

use crate::{Adapter, CliError, Report, adapter, describe, find_artboard, open_document};

/// Arguments of `chromavel export`.
#[derive(Debug, clap::Args)]
pub struct ExportArgs {
    /// A project file (`.chromavel`) or a command script (JSON) that builds the
    /// document to export.
    pub file: PathBuf,
    /// The format: the last part of an exporter's ID or its extension (`png`,
    /// `jpeg`, `jpg`); from the extension of the output file without it.
    #[arg(long)]
    pub format: Option<String>,
    /// Pixels per document unit, from 0.5 to 4.
    #[arg(long, default_value_t = 1.0)]
    pub scale: f64,
    /// The format's quality option, where it has one (JPEG: 1 – 100).
    #[arg(long)]
    pub quality: Option<String>,
    /// The format's background option, `RRGGBB`, where it has one (JPEG).
    #[arg(long)]
    pub background: Option<String>,
    /// Sets the format's transparency option, where it has one (PNG).
    #[arg(long)]
    pub transparent: bool,
    /// The format's compression option, where it has one (PNG: `fast`,
    /// `balanced`, `small`).
    #[arg(long)]
    pub compression: Option<String>,
    /// Page to export from, numbered from 0.
    #[arg(long, default_value_t = 0)]
    pub page: usize,
    /// Artboard of the page to export, numbered from 0 in back-to-front order.
    #[arg(long, default_value_t = 0)]
    pub artboard: usize,
    /// Which GPU adapter to use.
    #[arg(long, value_enum, default_value_t = Adapter::Any)]
    pub adapter: Adapter,
    /// The file to write; written only when the export succeeds.
    #[arg(long, short)]
    pub output: PathBuf,
}

impl ExportArgs {
    /// The option flags that were given, by name, with their text.
    fn option_flags(&self) -> Vec<(&'static str, &str)> {
        [
            ("quality", self.quality.as_deref()),
            ("background", self.background.as_deref()),
            ("compression", self.compression.as_deref()),
            ("transparent", self.transparent.then_some("true")),
        ]
        .into_iter()
        .filter_map(|(name, value)| value.map(|value| (name, value)))
        .collect()
    }
}

/// The exporter `format` names, or the one of `output`'s extension.
///
/// # Errors
///
/// `export.unknown_format` when no exporter has that name or extension.
pub fn find_exporter<'r>(
    registry: &'r ExporterRegistry,
    format: Option<&str>,
    output: &Path,
) -> Result<&'r dyn Exporter, EngineError> {
    let name = format
        .map(str::to_owned)
        .or_else(|| {
            output
                .extension()
                .and_then(|extension| extension.to_str())
                .map(str::to_owned)
        })
        .unwrap_or_default()
        .to_ascii_lowercase();
    registry
        .iter()
        .find(|exporter| {
            exporter.id().rsplit('.').next() == Some(name.as_str()) || exporter.extension() == name
        })
        .ok_or_else(|| {
            EngineError::new(codes::EXPORT_UNKNOWN_FORMAT, Severity::Error)
                .with_param("format", ErrorParam::Text(name))
        })
}

/// The options that `flags` set, each on the option of `exporter`'s schema
/// whose ID ends in the flag's name, as a value of that option's kind.
///
/// # Errors
///
/// `export.invalid_options` naming the flag when the schema has no such
/// option, or naming the option when the text is not a value of its kind.
pub fn flag_options(
    exporter: &dyn Exporter,
    flags: &[(&str, &str)],
) -> Result<Params, EngineError> {
    let schema = exporter.options_schema();
    let mut options = Params::new();
    for &(name, text) in flags {
        let suffix = format!(".{name}");
        let spec = schema
            .params
            .iter()
            .find(|spec| spec.id.ends_with(&suffix))
            .ok_or_else(|| invalid_option(name))?;
        let value = parse_value(&spec.kind, text).ok_or_else(|| invalid_option(&spec.id))?;
        options.insert(spec.id.clone(), value);
    }
    Ok(options)
}

fn invalid_option(option: &str) -> EngineError {
    EngineError::new(codes::EXPORT_INVALID_OPTIONS, Severity::Error)
        .with_param("option", ErrorParam::Text(option.to_owned()))
}

/// `text` as a value of `kind`; the engine checks its range.
fn parse_value(kind: &ParamKind, text: &str) -> Option<ParamValue> {
    match kind {
        ParamKind::Number { .. } => text.parse().ok().map(ParamValue::Number),
        ParamKind::Toggle => text.parse().ok().map(ParamValue::Bool),
        ParamKind::Color { alpha } => parse_color(text, *alpha).map(ParamValue::Color),
        ParamKind::Choice { .. } => Some(ParamValue::Text(text.to_owned())),
    }
}

/// `RRGGBB`, or `RRGGBBAA` where the option has alpha, as sRGB from 0 to 1.
fn parse_color(text: &str, alpha: bool) -> Option<[f32; 4]> {
    let hex = text.strip_prefix('#').unwrap_or(text);
    if !(hex.len() == 6 || (alpha && hex.len() == 8)) {
        return None;
    }
    let mut color = [1.0; 4];
    for (index, channel) in color.iter_mut().enumerate().take(hex.len() / 2) {
        let pair = hex.get(index * 2..index * 2 + 2)?;
        *channel = f32::from(u8::from_str_radix(pair, 16).ok()?) / 255.0;
    }
    Some(color)
}

/// Runs `chromavel export`.
///
/// # Errors
///
/// [`CliError::Engine`] with the export's error (nothing is written then);
/// [`CliError::NotFound`] for a page or artboard that does not exist; the
/// errors of opening the file and of writing the output.
pub fn export(args: &ExportArgs) -> Result<Report, CliError> {
    let (mut session, mut host) = open_document(&args.file)?;
    let document = session
        .document()
        .ok_or_else(|| CliError::NotFound("the script creates no document".to_owned()))?;
    let (_, artboard) = find_artboard(document, args.page, args.artboard)?;
    let exporter = find_exporter(&host.exporters, args.format.as_deref(), &args.output)
        .map_err(CliError::Engine)?;
    let options = flag_options(exporter, &args.option_flags()).map_err(CliError::Engine)?;
    let request = ExportRequest {
        target: ExportTarget::Artboard { id: artboard },
        scale: args.scale,
        format: exporter.id().to_owned(),
        options,
    };
    let renderer = Renderer::headless(adapter(args.adapter), RendererConfig::default())?;
    let info = renderer.info();
    let adapter_line = format!("{} ({:?}, {})", info.adapter, info.backend, info.driver);
    session.attach_renderer(renderer);
    let exported = host
        .run_export(&mut session, request)
        .map_err(CliError::Engine)?;
    std::fs::write(&args.output, &exported.bytes).map_err(|error| {
        CliError::Image(crate::image_file::ImageFileError::Io {
            path: args.output.clone(),
            source: error,
        })
    })?;
    Ok(Report {
        output: format!(
            "{} ({} × {}, {}) on {adapter_line}",
            args.output.display(),
            exported.size[0],
            exported.size[1],
            exported.media_type,
        ),
        warnings: exported.warnings.iter().map(describe).collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use chromavel_engine::exporters::builtin;

    fn id_of(format: Option<&str>, output: &str) -> Result<String, String> {
        let registry = builtin();
        find_exporter(&registry, format, Path::new(output))
            .map(|exporter| exporter.id().to_owned())
            .map_err(|error| error.code)
    }

    #[test]
    fn t18_the_format_comes_from_format_or_the_extension() {
        let png = "chromavel.export.png".to_owned();
        let jpeg = "chromavel.export.jpeg".to_owned();
        assert_eq!(id_of(Some("png"), "out.bin"), Ok(png.clone()));
        assert_eq!(id_of(Some("jpeg"), "out.png"), Ok(jpeg.clone()));
        assert_eq!(id_of(Some("JPG"), "out"), Ok(jpeg.clone()));
        assert_eq!(id_of(None, "out.png"), Ok(png));
        assert_eq!(id_of(None, "dir/out.jpg"), Ok(jpeg.clone()));
        assert_eq!(id_of(None, "out.jpeg"), Ok(jpeg));
        assert_eq!(
            id_of(None, "out"),
            Err(codes::EXPORT_UNKNOWN_FORMAT.to_owned())
        );
        assert_eq!(
            id_of(Some("gif"), "out.png"),
            Err(codes::EXPORT_UNKNOWN_FORMAT.to_owned())
        );
    }

    fn options(format: &str, flags: &[(&str, &str)]) -> Result<Params, EngineError> {
        let registry = builtin();
        let exporter = registry.get(format).unwrap();
        flag_options(exporter, flags)
    }

    #[test]
    fn t18_flags_set_the_options_whose_ids_end_in_their_names() {
        let png = options(
            "chromavel.export.png",
            &[("transparent", "true"), ("compression", "small")],
        )
        .unwrap();
        assert_eq!(
            png.get("chromavel.export.png.transparent"),
            Some(&ParamValue::Bool(true))
        );
        assert_eq!(
            png.get("chromavel.export.png.compression"),
            Some(&ParamValue::Text("small".to_owned()))
        );
        let jpeg = options(
            "chromavel.export.jpeg",
            &[("quality", "60"), ("background", "#FF8000")],
        )
        .unwrap();
        assert_eq!(
            jpeg.get("chromavel.export.jpeg.quality"),
            Some(&ParamValue::Number(60.0))
        );
        assert_eq!(
            jpeg.get("chromavel.export.jpeg.background"),
            Some(&ParamValue::Color([1.0, 128.0 / 255.0, 0.0, 1.0]))
        );
    }

    #[test]
    fn t18_a_flag_the_format_does_not_have_is_refused() {
        let quality = options("chromavel.export.png", &[("quality", "80")]).unwrap_err();
        assert_eq!(quality.code, codes::EXPORT_INVALID_OPTIONS);
        assert_eq!(
            quality.params.unwrap().get("option"),
            Some(&ErrorParam::Text("quality".to_owned()))
        );
        let transparent = options("chromavel.export.jpeg", &[("transparent", "true")]).unwrap_err();
        assert_eq!(transparent.code, codes::EXPORT_INVALID_OPTIONS);
        for bad in [
            ("quality", "high"),
            ("background", "FF80"),
            ("background", "FF800080"),
        ] {
            let error = options("chromavel.export.jpeg", &[bad]).unwrap_err();
            assert_eq!(error.code, codes::EXPORT_INVALID_OPTIONS, "{bad:?}");
        }
    }

    #[test]
    fn export_takes_its_file_flags_and_output() {
        use crate::{Cli, Command};
        use clap::Parser;
        let cli = Cli::try_parse_from([
            "chromavel",
            "export",
            "a.chromavel",
            "--format",
            "jpeg",
            "--scale",
            "2",
            "--quality",
            "70",
            "--background",
            "000000",
            "--page",
            "1",
            "--artboard",
            "2",
            "-o",
            "out.jpg",
        ])
        .unwrap();
        let Command::Export(args) = cli.command else {
            panic!("not export");
        };
        assert_eq!(args.format.as_deref(), Some("jpeg"));
        assert!((args.scale - 2.0).abs() < f64::EPSILON);
        assert_eq!((args.page, args.artboard), (1, 2));
        assert_eq!(
            args.option_flags(),
            [("quality", "70"), ("background", "000000")]
        );
        assert!(Cli::try_parse_from(["chromavel", "export", "a.chromavel"]).is_err());
    }
}
