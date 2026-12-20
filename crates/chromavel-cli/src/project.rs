//! Project files in the CLI (SPEC-ENG-004 step 7): `validate`, `convert`, and
//! opening a `.chromavel` file for `render`.

use std::fmt::Write as _;
use std::fs::File;
use std::io::{BufReader, BufWriter, Cursor};
use std::path::{Path, PathBuf};

use chromavel_engine::assets::{AssetStore, MemoryStore};
use chromavel_engine::core::{Document, Node, NodeId, NodeKind, PageId};
use chromavel_engine::host::LocalHost;
use chromavel_engine::io::{
    self, FormatError, Limits, LoadReport, Manifest, document_to_json, read_project, write_project,
};
use chromavel_engine::protocol::{Command, SessionConfig};
use chromavel_engine::render::{
    AdapterPreference, ExportArea, RenderMode, RenderRequest, Renderer, RendererConfig,
};
use chromavel_engine::session::{SequentialHost, Session};

use crate::{CliError, image_file};

/// Longest side of a thumbnail, in pixels (SPEC-ENG-004 section 6).
pub const THUMBNAIL_SIZE: f64 = 512.0;

/// A project file opened in a session, with its assets in the host's store.
pub struct Opened {
    /// The session holding the document, with its fonts loaded.
    pub session: Session,
    /// The host, whose store holds the archive's assets.
    pub host: LocalHost,
    /// The manifest.
    pub manifest: Manifest,
    /// What loading noticed, with the missing fonts the session found.
    pub report: LoadReport,
    /// The archive's thumbnail.
    pub thumbnail: Option<Vec<u8>>,
}

fn format_error(path: &Path, error: &FormatError) -> CliError {
    CliError::Project(format!("{}: {}: {error}", path.display(), error.code()))
}

/// Opens the project file at `path`.
///
/// # Errors
///
/// [`CliError::Project`] with the `format.*` code when the file cannot be read.
pub fn open(path: &Path) -> Result<Opened, CliError> {
    let file = File::open(path)
        .map_err(|error| CliError::Project(format!("{}: {error}", path.display())))?;
    let mut project = read_project(BufReader::new(file), &Limits::default())
        .map_err(|e| format_error(path, &e))?;
    let mut store = MemoryStore::new();
    let hashes: Vec<_> = project.available_assets().collect();
    for hash in hashes {
        if let Some(bytes) = project.asset(hash).map_err(|e| format_error(path, &e))? {
            store
                .put(hash, &bytes)
                .map_err(|error| CliError::Project(format!("asset {hash}: {}", error.0)))?;
        }
    }
    let thumbnail = project.thumbnail().map_err(|e| format_error(path, &e))?;
    let bytes = document_to_json(&project.document)
        .map_err(|error| CliError::Project(error.to_string()))?;
    let mut host = LocalHost::new(Box::new(store));
    let mut session = Session::new(SessionConfig::default(), Box::new(SequentialHost::new()));
    let outcome = session
        .dispatch(Command::LoadDocument {
            bytes,
            format_version: None,
        })
        .map_err(|error| CliError::Project(format!("{}: {}", path.display(), error.code)))?;
    // The fonts the text asks for, from the host's font directory.
    host.run(&mut session);
    session.drain_events();
    let mut report = project.report;
    report.missing_fonts = outcome
        .report
        .map(|loaded| loaded.missing_fonts)
        .unwrap_or_default();
    Ok(Opened {
        session,
        host,
        manifest: project.manifest,
        report,
        thumbnail,
    })
}

/// `chromavel validate`: opens the file and describes what loading noticed.
///
/// # Errors
///
/// When the file is not a project this version reads.
pub fn validate(path: &Path) -> Result<String, CliError> {
    let opened = open(path)?;
    let document = opened
        .session
        .document()
        .ok_or_else(|| CliError::NotFound("the project's document".to_owned()))?;
    let mut out = format!(
        "{}: valid; format version {}, {} page(s), {} node(s), {} asset(s)",
        path.display(),
        opened.report.source_version,
        document.pages().len(),
        document.node_count(),
        document.assets().len(),
    );
    describe(&opened.report, &mut out);
    Ok(out)
}

/// One line per kind of thing the report noticed.
fn describe(report: &LoadReport, out: &mut String) {
    let mut line = |label: &str, items: Vec<String>| {
        if !items.is_empty() {
            let _ = write!(out, "\n{label}: {}", items.join(", "));
        }
    };
    line(
        "migrations from version",
        report.migrations.iter().map(ToString::to_string).collect(),
    );
    line(
        "unknown node kinds kept",
        report
            .unknown_kinds
            .iter()
            .map(|(id, kind)| format!("{kind} ({id})"))
            .collect(),
    );
    line(
        "unknown members kept",
        report
            .unknown_members
            .iter()
            .map(|(_, name)| name.clone())
            .collect(),
    );
    line(
        "values clamped",
        report
            .clamped
            .iter()
            .map(|(id, property)| format!("{property} of {id}"))
            .collect(),
    );
    line(
        "missing assets",
        report
            .missing_assets
            .iter()
            .map(ToString::to_string)
            .collect(),
    );
    line(
        "damaged assets",
        report
            .damaged_assets
            .iter()
            .map(ToString::to_string)
            .collect(),
    );
    line("missing fonts", report.missing_fonts.clone());
    line("ignored entries", report.ignored_entries.clone());
}

/// `chromavel convert`: writes the project at the current format version, to
/// a temporary file renamed over `output` (FR-12). The manifest keeps its
/// times. The thumbnail is rendered again with `adapter` when one is given
/// and renders; otherwise the old one is kept.
///
/// # Errors
///
/// When the input is not a project this version reads, or the output cannot
/// be written.
pub fn convert(
    input: &Path,
    output: &Path,
    adapter: Option<AdapterPreference>,
) -> Result<String, CliError> {
    let mut opened = open(input)?;
    let document = opened
        .session
        .document()
        .ok_or_else(|| CliError::NotFound("the project's document".to_owned()))?;
    let mut note = String::new();
    let thumbnail = match adapter {
        Some(adapter) => match thumbnail(&mut opened.host, &opened.session, document, adapter) {
            Ok(Some(bytes)) => Some(bytes),
            Ok(None) => opened.thumbnail.clone(),
            Err(error) => {
                let _ = write!(note, "\nthumbnail kept, not rendered: {error}");
                opened.thumbnail.clone()
            }
        },
        None => opened.thumbnail.clone(),
    };
    let manifest = Manifest::new(
        document,
        opened.manifest.created.clone(),
        opened.manifest.modified.clone(),
    );
    let temporary = temporary_path(output);
    let store = &opened.host.store;
    let write = || -> std::io::Result<io::WriteSummary> {
        let file = BufWriter::new(File::create(&temporary)?);
        let mut source = |hash| {
            store
                .get(hash)
                .map_err(|error| std::io::Error::other(error.0))
        };
        let (writer, summary) =
            write_project(document, &manifest, &mut source, thumbnail.as_deref(), file)?;
        writer
            .into_inner()
            .map_err(std::io::IntoInnerError::into_error)?
            .sync_all()?;
        std::fs::rename(&temporary, output)?;
        Ok(summary)
    };
    let summary = write().map_err(|error| {
        let _ = std::fs::remove_file(&temporary);
        CliError::Project(format!("{}: {error}", output.display()))
    })?;
    let mut out = format!(
        "{} (format version {}) -> {} (format version {})",
        input.display(),
        opened.report.source_version,
        output.display(),
        io::FORMAT_VERSION,
    );
    if !summary.missing_assets.is_empty() {
        let missing: Vec<String> = summary
            .missing_assets
            .iter()
            .map(ToString::to_string)
            .collect();
        let _ = write!(
            out,
            "\nassets kept as references without bytes: {}",
            missing.join(", ")
        );
    }
    out.push_str(&note);
    Ok(out)
}

fn temporary_path(output: &Path) -> PathBuf {
    let mut name = output.file_name().unwrap_or_default().to_owned();
    name.push(".partial");
    output.with_file_name(name)
}

/// The first artboard of the first page that has one.
#[must_use]
pub fn first_artboard(document: &Document) -> Option<(PageId, NodeId)> {
    document.pages().iter().find_map(|&page| {
        let children = document.page(page)?.children();
        children
            .iter()
            .copied()
            .find(|&id| {
                document
                    .node(id)
                    .is_some_and(|node| matches!(node.kind(), NodeKind::Artboard(_)))
            })
            .map(|id| (page, id))
    })
}

/// The thumbnail (section 6): the first artboard, scaled down to fit
/// [`THUMBNAIL_SIZE`], as PNG bytes; `None` when there is no artboard.
///
/// # Errors
///
/// When there is no adapter or rendering fails.
pub fn thumbnail(
    host: &mut LocalHost,
    session: &Session,
    document: &Document,
    adapter: AdapterPreference,
) -> Result<Option<Vec<u8>>, CliError> {
    let Some((page, artboard)) = first_artboard(document) else {
        return Ok(None);
    };
    let Some(NodeKind::Artboard(data)) = document.node(artboard).map(Node::kind) else {
        return Ok(None);
    };
    let size = data.size();
    let scale = (THUMBNAIL_SIZE / size.width.max(size.height)).min(1.0);
    let mut renderer = Renderer::headless(adapter, RendererConfig::default())?;
    host.upload_images(&mut renderer, document)
        .map_err(|error| CliError::NotFound(format!("an image: {}", error.code)))?;
    let image = renderer
        .render_to_image(&RenderRequest {
            document,
            page,
            mode: RenderMode::Export {
                area: ExportArea::Artboard(artboard),
                scale,
                background: None,
                omit_artboard_background: false,
                tile: None,
            },
            text: session.typesetter(),
            adjustments: session.adjustments(),
            unadjusted: chromavel_engine::render::NO_NODES,
        })?
        .wait()?;
    let mut bytes = Cursor::new(Vec::new());
    image_file::encode_png(&mut bytes, &image)
        .map_err(|error| CliError::Project(format!("thumbnail: {error}")))?;
    Ok(Some(bytes.into_inner()))
}
