//! The `.chromavel` container (SPEC-ENG-004 section 6): a ZIP archive with
//! `manifest.json` first, `document.json`, the assets named by their hash and
//! an optional thumbnail.

use std::collections::BTreeMap;
use std::io::{self, Read, Seek, Write};

use chromavel_core::{AssetHash, Document, DocumentId, NodeKind};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, DateTime, ZipArchive, ZipWriter};

use crate::FORMAT_VERSION;
use crate::error::FormatError;
use crate::json::{document_from_json_with, document_to_json, parse};
use crate::limits::Limits;
use crate::migrate::Migrations;
use crate::report::LoadReport;

/// The `format` value of every manifest.
pub const MANIFEST_FORMAT: &str = "chromavel";

const MANIFEST: &str = "manifest.json";
const DOCUMENT: &str = "document.json";
const THUMBNAIL: &str = "thumbnail.png";
const ASSETS: &str = "assets/";

/// `manifest.json`. Members this build does not know are ignored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    /// Always [`MANIFEST_FORMAT`].
    pub format: String,
    /// The format version of `document.json`.
    pub format_version: u32,
    /// The application that wrote the file.
    pub generator: Generator,
    /// The document's ID.
    pub document_id: DocumentId,
    /// When the project was created, RFC 3339 in UTC, such as `2026-12-15T10:00:00Z`.
    pub created: String,
    /// When the project was last saved, in the same form.
    pub modified: String,
}

/// The application that wrote a file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Generator {
    /// Its name.
    pub name: String,
    /// Its version.
    pub version: String,
}

impl Manifest {
    /// The manifest of `doc` written by this build, at the current format
    /// version. The times come from the caller, which has a clock.
    #[must_use]
    pub fn new(doc: &Document, created: impl Into<String>, modified: impl Into<String>) -> Self {
        Self {
            format: MANIFEST_FORMAT.into(),
            format_version: FORMAT_VERSION,
            generator: Generator {
                name: "Chromavel".into(),
                version: env!("CARGO_PKG_VERSION").into(),
            },
            document_id: doc.id(),
            created: created.into(),
            modified: modified.into(),
        }
    }
}

/// Where [`write_project`] gets asset bytes.
pub trait AssetSource {
    /// The bytes of `hash`, or `None` when they are not available.
    ///
    /// # Errors
    ///
    /// When they cannot be read; the write fails.
    fn asset(&mut self, hash: AssetHash) -> io::Result<Option<Vec<u8>>>;
}

impl<F: FnMut(AssetHash) -> io::Result<Option<Vec<u8>>>> AssetSource for F {
    fn asset(&mut self, hash: AssetHash) -> io::Result<Option<Vec<u8>>> {
        self(hash)
    }
}

/// What [`write_project`] could not include.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WriteSummary {
    /// Referenced assets whose bytes were not available: their references
    /// stay in the document (section 9), their entries are absent.
    pub missing_assets: Vec<AssetHash>,
}

/// The name of an asset's entry: its hash and an extension for the media
/// type, which readers ignore (open question 1).
#[must_use]
pub fn asset_entry_name(hash: AssetHash, media_type: &str) -> String {
    let extension = match media_type {
        "image/png" => "png",
        "image/jpeg" => "jpg",
        "image/webp" => "webp",
        "image/gif" => "gif",
        _ => "bin",
    };
    format!("{ASSETS}{hash}.{extension}")
}

/// Whether bytes of this media type are compressed already, so stored as they are.
fn precompressed(media_type: &str) -> bool {
    matches!(
        media_type,
        "image/png" | "image/jpeg" | "image/webp" | "image/gif"
    )
}

/// Writes a project archive to `writer`: `manifest.json` first, then
/// `document.json`, the thumbnail when given (a PNG of at most 512 px on its
/// longer side), and the referenced assets ordered by hash. The same inputs
/// give the same bytes. Write to a temporary target and rename it, so that an
/// error leaves any previous file untouched (FR-12).
///
/// # Errors
///
/// When `writer` or `assets` fails, or the document cannot be encoded.
pub fn write_project<W: Write + Seek>(
    doc: &Document,
    manifest: &Manifest,
    assets: &mut dyn AssetSource,
    thumbnail: Option<&[u8]>,
    writer: W,
) -> io::Result<(W, WriteSummary)> {
    let mut project = ProjectWriter::new(doc, manifest, thumbnail, writer)?;
    while let Some(&hash) = project.pending().first() {
        let bytes = assets.asset(hash)?;
        project.add_asset(hash, bytes.as_deref())?;
    }
    project.finish()
}

/// [`write_project`] in steps, for hosts whose asset reads are asynchronous
/// (SPEC-EDT-009 FR-18): [`Self::new`] writes the manifest, the document and
/// the thumbnail; each [`Self::add_asset`] adds the next referenced asset;
/// [`Self::finish`] closes the archive. The bytes are those of
/// [`write_project`] for the same inputs.
pub struct ProjectWriter<W: Write + Seek> {
    zip: ZipWriter<W>,
    /// Referenced assets still to add, ascending, with their media types.
    pending: Vec<AssetHash>,
    media_types: BTreeMap<AssetHash, String>,
    next: usize,
    summary: WriteSummary,
}

impl<W: Write + Seek> std::fmt::Debug for ProjectWriter<W> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProjectWriter")
            .field("pending", &self.pending())
            .field("summary", &self.summary)
            .finish_non_exhaustive()
    }
}

fn deflated() -> SimpleFileOptions {
    SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .last_modified_time(DateTime::default())
        .unix_permissions(0o644)
}

fn stored() -> SimpleFileOptions {
    deflated().compression_method(CompressionMethod::Stored)
}

impl<W: Write + Seek> ProjectWriter<W> {
    /// Starts an archive of `doc` on `writer`.
    ///
    /// # Errors
    ///
    /// When `writer` fails or the document cannot be encoded.
    pub fn new(
        doc: &Document,
        manifest: &Manifest,
        thumbnail: Option<&[u8]>,
        writer: W,
    ) -> io::Result<Self> {
        let mut zip = ZipWriter::new(writer);
        zip.start_file(MANIFEST, deflated())
            .map_err(io::Error::from)?;
        serde_json::to_writer_pretty(&mut zip, manifest)?;
        zip.start_file(DOCUMENT, deflated())
            .map_err(io::Error::from)?;
        zip.write_all(&document_to_json(doc)?)?;
        if let Some(thumbnail) = thumbnail {
            zip.start_file(THUMBNAIL, stored())
                .map_err(io::Error::from)?;
            zip.write_all(thumbnail)?;
        }
        let media_types: BTreeMap<AssetHash, String> = doc
            .assets()
            .filter(|asset| referenced(doc, asset.hash()))
            .map(|asset| (asset.hash(), asset.media_type().to_owned()))
            .collect();
        Ok(Self {
            zip,
            pending: media_types.keys().copied().collect(),
            media_types,
            next: 0,
            summary: WriteSummary::default(),
        })
    }

    /// The referenced assets still to add, ascending by hash.
    #[must_use]
    pub fn pending(&self) -> &[AssetHash] {
        &self.pending[self.next..]
    }

    /// Adds the next pending asset, `hash`, or records it as missing when
    /// `bytes` is `None`.
    ///
    /// # Errors
    ///
    /// `InvalidInput` when `hash` is not the next pending asset; when the
    /// writer fails.
    pub fn add_asset(&mut self, hash: AssetHash, bytes: Option<&[u8]>) -> io::Result<()> {
        if self.pending().first() != Some(&hash) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("{hash} is not the next asset to add"),
            ));
        }
        self.next += 1;
        let Some(bytes) = bytes else {
            self.summary.missing_assets.push(hash);
            return Ok(());
        };
        let media_type = &self.media_types[&hash];
        let options = if precompressed(media_type) {
            stored()
        } else {
            deflated()
        }
        .large_file(bytes.len() as u64 >= u64::from(u32::MAX));
        self.zip
            .start_file(asset_entry_name(hash, media_type), options)
            .map_err(io::Error::from)?;
        self.zip.write_all(bytes)
    }

    /// Closes the archive. Assets still pending are recorded as missing.
    ///
    /// # Errors
    ///
    /// When the writer fails.
    pub fn finish(mut self) -> io::Result<(W, WriteSummary)> {
        let rest = self.pending().to_vec();
        self.summary.missing_assets.extend(rest);
        let writer = self.zip.finish().map_err(io::Error::from)?;
        Ok((writer, self.summary))
    }
}

/// Whether a node of `doc` uses the asset `hash`. Unreferenced assets are not
/// written (section 9).
fn referenced(doc: &Document, hash: AssetHash) -> bool {
    doc.pages().iter().any(|&page| {
        doc.children(chromavel_core::ParentRef::Page(page))
            .iter()
            .flat_map(|&top| std::iter::once(top).chain(doc.descendants(top)))
            .filter_map(|id| doc.node(id))
            .any(|node| matches!(node.kind(), NodeKind::Image(image) if image.asset() == hash))
    })
}

/// A project read by [`read_project`]: its manifest, document and report, and
/// the archive, from which assets are read on demand.
#[derive(Debug)]
pub struct LoadedProject<R> {
    /// The manifest.
    pub manifest: Manifest,
    /// The document, migrated and validated.
    pub document: Document,
    /// What the load noticed.
    pub report: LoadReport,
    archive: ZipArchive<R>,
    /// Entry index of each referenced asset whose bytes match its hash.
    assets: BTreeMap<AssetHash, usize>,
    thumbnail: Option<usize>,
    limits: Limits,
}

impl<R: Read + Seek> LoadedProject<R> {
    /// The bytes of a referenced asset whose entry matched its hash on load;
    /// `None` for missing and damaged assets.
    ///
    /// # Errors
    ///
    /// When the archive cannot be read again or exceeds a limit.
    pub fn asset(&mut self, hash: AssetHash) -> Result<Option<Vec<u8>>, FormatError> {
        let Some(&index) = self.assets.get(&hash) else {
            return Ok(None);
        };
        let bytes = read_entry(
            &mut self.archive,
            index,
            self.limits.max_asset_bytes,
            "max_asset_bytes",
            &self.limits,
        )?;
        Ok((sha256(&bytes) == hash).then_some(bytes))
    }

    /// The hashes of the assets [`Self::asset`] returns, ascending.
    pub fn available_assets(&self) -> impl Iterator<Item = AssetHash> + '_ {
        self.assets.keys().copied()
    }

    /// The thumbnail's bytes, if the archive has one.
    ///
    /// # Errors
    ///
    /// When the archive cannot be read again or exceeds a limit.
    pub fn thumbnail(&mut self) -> Result<Option<Vec<u8>>, FormatError> {
        self.thumbnail
            .map(|index| {
                read_entry(
                    &mut self.archive,
                    index,
                    self.limits.max_asset_bytes,
                    "max_asset_bytes",
                    &self.limits,
                )
            })
            .transpose()
    }
}

/// Reads a project archive with the built-in migrations.
///
/// # Errors
///
/// See [`read_project_with`].
pub fn read_project<R: Read + Seek>(
    reader: R,
    limits: &Limits,
) -> Result<LoadedProject<R>, FormatError> {
    read_project_with(reader, limits, &Migrations::builtin())
}

/// Reads a project archive: checks its structure and limits, reads the
/// manifest and the document, and checks every referenced asset's bytes
/// against its hash, streaming them. Missing and damaged assets are reported,
/// not fatal (FR-10).
///
/// # Errors
///
/// The codes of SPEC-ENG-004 section 7: `format.not_a_project`,
/// `format.too_new`, `format.corrupt`, `format.limit_exceeded`,
/// `format.migration_failed` and `format.invalid_document`.
pub fn read_project_with<R: Read + Seek>(
    reader: R,
    limits: &Limits,
    migrations: &Migrations,
) -> Result<LoadedProject<R>, FormatError> {
    let mut archive = ZipArchive::new(reader)
        .map_err(|error| FormatError::NotAProject(format!("not a ZIP archive: {error}")))?;
    if archive.len() > limits.max_entries {
        return Err(FormatError::LimitExceeded {
            limit: "max_entries",
            max: limits.max_entries as u64,
        });
    }
    // Duplicate names, and local headers that disagree with the central
    // directory, would let two readers see different files.
    archive
        .validate_header_consistency()
        .map_err(|error| FormatError::Corrupt(error.to_string()))?;
    let entries = entry_index(&mut archive, limits)?;
    if entries.first().map(|(name, _)| name.as_str()) != Some(MANIFEST) {
        return Err(FormatError::NotAProject(format!(
            "`{MANIFEST}` is not the first entry"
        )));
    }
    let mut budget = Budget::new(limits);
    let manifest_bytes = budget.read(
        &mut archive,
        0,
        limits.max_manifest_bytes,
        "max_manifest_bytes",
    )?;
    let manifest = read_manifest(&manifest_bytes, limits)?;

    let mut report_ignored = Vec::new();
    let mut document_entry = None;
    let mut thumbnail = None;
    let mut asset_entries: BTreeMap<AssetHash, usize> = BTreeMap::new();
    for (index, (name, _)) in entries.iter().enumerate().skip(1) {
        match classify(name) {
            Entry::Document => document_entry = Some(index),
            Entry::Thumbnail => thumbnail = Some(index),
            Entry::Asset(hash) => {
                // `assets/<hash>.png` and `assets/<hash>`: the first one counts.
                asset_entries.entry(hash).or_insert(index);
            }
            Entry::Manifest | Entry::Other => report_ignored.push(name.clone()),
        }
    }
    let Some(document_entry) = document_entry else {
        return Err(FormatError::Corrupt(format!("`{DOCUMENT}` is missing")));
    };
    let document_bytes = budget.read(
        &mut archive,
        document_entry,
        limits.max_document_bytes,
        "max_document_bytes",
    )?;
    let (document, mut report) =
        document_from_json_with(&document_bytes, manifest.format_version, limits, migrations)?;
    drop(document_bytes);
    report.ignored_entries = report_ignored;

    let mut assets = BTreeMap::new();
    for asset in document.assets() {
        let hash = asset.hash();
        if !referenced(&document, hash) {
            continue;
        }
        let Some(&index) = asset_entries.get(&hash) else {
            report.missing_assets.push(hash);
            continue;
        };
        match budget.hash(&mut archive, index) {
            Ok(actual) if actual == hash => {
                assets.insert(hash, index);
            }
            Ok(_) => report.damaged_assets.push(hash),
            Err(error @ FormatError::LimitExceeded { .. }) => return Err(error),
            Err(_) => report.damaged_assets.push(hash),
        }
    }
    Ok(LoadedProject {
        manifest,
        document,
        report,
        archive,
        assets,
        thumbnail,
        limits: *limits,
    })
}

fn read_manifest(bytes: &[u8], limits: &Limits) -> Result<Manifest, FormatError> {
    let value = parse(bytes, limits.max_json_depth)
        .map_err(|_| FormatError::NotAProject(format!("`{MANIFEST}` is not JSON")))?;
    // The format and its version first, so that a newer manifest with other
    // members is refused as too new rather than as malformed.
    if value.get("format").and_then(serde_json::Value::as_str) != Some(MANIFEST_FORMAT) {
        return Err(FormatError::NotAProject(format!(
            "`{MANIFEST}` does not name the format `{MANIFEST_FORMAT}`"
        )));
    }
    let version = value
        .get("format_version")
        .and_then(serde_json::Value::as_u64)
        .ok_or_else(|| FormatError::Corrupt(format!("`{MANIFEST}` has no `format_version`")))?;
    let supported = u64::from(FORMAT_VERSION);
    if version > supported {
        return Err(FormatError::TooNew {
            file: u32::try_from(version).unwrap_or(u32::MAX),
            supported: FORMAT_VERSION,
        });
    }
    serde_json::from_value(value)
        .map_err(|error| FormatError::Corrupt(format!("`{MANIFEST}`: {error}")))
}

/// The names of the entries, in archive order, with their declared sizes;
/// fails on declared sizes beyond the limits before anything is decompressed.
fn entry_index<R: Read + Seek>(
    archive: &mut ZipArchive<R>,
    limits: &Limits,
) -> Result<Vec<(String, u64)>, FormatError> {
    let mut entries = Vec::with_capacity(archive.len());
    let mut total = 0u64;
    for index in 0..archive.len() {
        let file = archive
            .by_index_raw(index)
            .map_err(|error| FormatError::Corrupt(error.to_string()))?;
        let name = file
            .name()
            .map_err(|error| FormatError::Corrupt(error.to_string()))?
            .into_owned();
        let size = file.size();
        total = total.saturating_add(size);
        if total > limits.max_total_bytes {
            return Err(FormatError::LimitExceeded {
                limit: "max_total_bytes",
                max: limits.max_total_bytes,
            });
        }
        entries.push((name, size));
    }
    Ok(entries)
}

enum Entry {
    Manifest,
    Document,
    Thumbnail,
    Asset(AssetHash),
    Other,
}

/// What an entry name means; names are matched, never used as paths (TR-2).
fn classify(name: &str) -> Entry {
    match name {
        MANIFEST => Entry::Manifest,
        DOCUMENT => Entry::Document,
        THUMBNAIL => Entry::Thumbnail,
        _ => name
            .strip_prefix(ASSETS)
            .and_then(|rest| {
                let (hash, extension) = rest.split_once('.').unwrap_or((rest, "png"));
                let extension_ok = !extension.is_empty()
                    && extension.len() <= 8
                    && extension
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
                extension_ok.then(|| hash.parse().ok()).flatten()
            })
            .map_or(Entry::Other, Entry::Asset),
    }
}

/// Bytes decompressed so far, against the total limit.
struct Budget<'a> {
    limits: &'a Limits,
    used: u64,
}

impl<'a> Budget<'a> {
    fn new(limits: &'a Limits) -> Self {
        Self { limits, used: 0 }
    }

    /// Reads entry `index` whole, at most `max` bytes.
    fn read<R: Read + Seek>(
        &mut self,
        archive: &mut ZipArchive<R>,
        index: usize,
        max: u64,
        limit: &'static str,
    ) -> Result<Vec<u8>, FormatError> {
        let mut out = Vec::new();
        self.stream(archive, index, max, limit, &mut |chunk| {
            out.extend_from_slice(chunk);
        })?;
        Ok(out)
    }

    /// The SHA-256 of entry `index`, streamed.
    fn hash<R: Read + Seek>(
        &mut self,
        archive: &mut ZipArchive<R>,
        index: usize,
    ) -> Result<AssetHash, FormatError> {
        let mut hasher = Sha256::new();
        self.stream(
            archive,
            index,
            self.limits.max_asset_bytes,
            "max_asset_bytes",
            &mut |chunk| {
                hasher.update(chunk);
            },
        )?;
        Ok(AssetHash::from_bytes(hasher.finalize().into()))
    }

    fn stream<R: Read + Seek>(
        &mut self,
        archive: &mut ZipArchive<R>,
        index: usize,
        max: u64,
        limit: &'static str,
        sink: &mut dyn FnMut(&[u8]),
    ) -> Result<(), FormatError> {
        let limits = self.limits;
        let mut file = archive
            .by_index(index)
            .map_err(|error| FormatError::Corrupt(error.to_string()))?;
        if file.size() > max {
            return Err(FormatError::LimitExceeded { limit, max });
        }
        let ratio_cap = file
            .compressed_size()
            .saturating_mul(limits.max_ratio)
            .max(limits.ratio_floor);
        let mut read = 0u64;
        let mut buffer = [0u8; 64 * 1024];
        loop {
            let n = file
                .read(&mut buffer)
                .map_err(|error| FormatError::Corrupt(format!("entry {index}: {error}")))?;
            if n == 0 {
                return Ok(());
            }
            read += n as u64;
            self.used += n as u64;
            if read > max {
                return Err(FormatError::LimitExceeded { limit, max });
            }
            if read > ratio_cap {
                return Err(FormatError::LimitExceeded {
                    limit: "max_ratio",
                    max: limits.max_ratio,
                });
            }
            if self.used > limits.max_total_bytes {
                return Err(FormatError::LimitExceeded {
                    limit: "max_total_bytes",
                    max: limits.max_total_bytes,
                });
            }
            sink(buffer.get(..n).unwrap_or_default());
        }
    }
}

/// Reads entry `index` again after loading, with the same limits.
fn read_entry<R: Read + Seek>(
    archive: &mut ZipArchive<R>,
    index: usize,
    max: u64,
    limit: &'static str,
    limits: &Limits,
) -> Result<Vec<u8>, FormatError> {
    Budget::new(limits).read(archive, index, max, limit)
}

fn sha256(bytes: &[u8]) -> AssetHash {
    AssetHash::from_bytes(Sha256::digest(bytes).into())
}

#[cfg(test)]
mod tests;
