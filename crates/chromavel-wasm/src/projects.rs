//! The job worker's project functions (SPEC-EDT-009 FR-15 – FR-19, section 7):
//! `chromavel_engine::jobs::project` and the `.chromavel` container of
//! `chromavel-io` over memory, for the worker that keeps local projects. The
//! worker does the storage I/O; these functions make, rewrite, summarize, pack
//! and read the bytes. Failures throw an `EngineError` value.

use std::cell::RefCell;
use std::io::Cursor;
use std::rc::Rc;

use chromavel_engine::core::AssetHash;
use chromavel_engine::io::{
    FORMAT_VERSION, Limits, LoadedProject, Manifest, ProjectWriter, document_from_json,
    document_to_json, read_project,
};
use chromavel_engine::jobs;
use chromavel_engine::protocol::{
    DocumentSummary, EngineError, NewDocumentParams, RewriteParams, Severity, codes,
};
use chromavel_engine::session::{Host, format_error};
use js_sys::Uint8Array;
use serde::Serialize;
use wasm_bindgen::prelude::*;

use crate::{BrowserHost, to_js_value};

#[wasm_bindgen(typescript_custom_section)]
const PROJECT_TYPES: &str = r#"import type { DocumentSummary, NewDocumentParams, RewriteParams } from "../src/generated/protocol";

/** What `ProjectArchive.manifest` gives (SPEC-ENG-004 section 6). */
export interface ProjectManifest {
  formatVersion: number;
  documentId: string;
  created: string;
  modified: string;
}

/** What reading a project file noticed (SPEC-EDT-009 FR-53). */
export interface ArchiveReport {
  sourceVersion: number;
  migrations: number[];
  missingAssets: string[];
  damagedAssets: string[];
  clean: boolean;
}

/** A finished project file and the referenced assets it lacks. */
export interface PackedProject {
  file: Uint8Array;
  missing: string[];
}"#;

/// The largest project file the browser builds or reads (FR-18, FR-19; KL-44).
pub const MAX_PROJECT_FILE: u64 = 1 << 30;

fn thrown(error: &EngineError) -> JsValue {
    to_js_value(error)
}

fn internal(debug: impl Into<String>) -> JsValue {
    thrown(&EngineError::new(codes::ENGINE_PANIC, Severity::Error).with_debug(debug))
}

fn too_large() -> JsValue {
    thrown(&EngineError::new(codes::PROJECT_TOO_LARGE, Severity::Error))
}

fn malformed(debug: impl Into<String>) -> JsValue {
    thrown(&EngineError::new(codes::MALFORMED_MESSAGE, Severity::Error).with_debug(debug))
}

fn from_js<T: serde::de::DeserializeOwned>(value: JsValue) -> Result<T, JsValue> {
    serde_wasm_bindgen::from_value(value).map_err(|error| malformed(error.to_string()))
}

fn host() -> Result<BrowserHost, JsValue> {
    BrowserHost::new(Rc::new(RefCell::new(None))).map_err(|error| internal(format!("{error:?}")))
}

/// The `document.json` bytes of a new document (FR-15), with IDs from
/// `crypto.getRandomValues`.
///
/// # Errors
///
/// The errors of `NewDocument`.
#[wasm_bindgen(js_name = newDocument)]
pub fn new_document(
    #[wasm_bindgen(unchecked_param_type = "NewDocumentParams")] params: JsValue,
) -> Result<Vec<u8>, JsValue> {
    let params: NewDocumentParams = from_js(params)?;
    jobs::new_document(&params, Box::new(host()?)).map_err(|error| thrown(&error))
}

/// IDs from the browser host's random source.
struct HostIds(BrowserHost);

impl chromavel_engine::core::IdGenerator for HostIds {
    fn next_id(&mut self) -> u128 {
        self.0.random_u128()
    }
}

/// `bytes` of `formatVersion` rewritten at the current version with `params`
/// applied (FR-16).
///
/// # Errors
///
/// The `format.*` codes; `document.invalid_name`.
#[wasm_bindgen(js_name = rewriteDocument)]
pub fn rewrite_document(
    bytes: &[u8],
    format_version: u32,
    #[wasm_bindgen(unchecked_param_type = "RewriteParams")] params: JsValue,
) -> Result<Vec<u8>, JsValue> {
    let params: RewriteParams = from_js(params)?;
    let mut ids = HostIds(host()?);
    jobs::rewrite_document(bytes, format_version, &params, &mut ids).map_err(|error| thrown(&error))
}

/// The format version of the bytes `newDocument`, `rewriteDocument` and
/// `ProjectArchive.document` give: the current one (SPEC-ENG-004).
#[wasm_bindgen(js_name = formatVersion)]
#[must_use]
pub fn format_version() -> u32 {
    FORMAT_VERSION
}

/// What the project index caches of `bytes` of `formatVersion` (FR-17).
///
/// # Errors
///
/// The `format.*` codes.
#[wasm_bindgen(js_name = documentSummary, unchecked_return_type = "DocumentSummary")]
pub fn document_summary(bytes: &[u8], format_version: u32) -> Result<JsValue, JsValue> {
    let summary: DocumentSummary =
        jobs::document_summary(bytes, format_version).map_err(|error| thrown(&error))?;
    Ok(to_js_value(&summary))
}

fn parse_hash(text: &str) -> Result<AssetHash, JsValue> {
    text.parse()
        .map_err(|_| malformed(format!("not an asset hash: {text}")))
}

fn hashes<'a>(hashes: impl IntoIterator<Item = &'a AssetHash>) -> Vec<String> {
    hashes.into_iter().map(ToString::to_string).collect()
}

/// A project file built one asset at a time (FR-18): `chromavel_io::ProjectWriter`
/// over memory.
#[wasm_bindgen]
pub struct ProjectPacker {
    writer: Option<ProjectWriter<Cursor<Vec<u8>>>>,
    /// Bytes written so far.
    written: u64,
}

#[wasm_bindgen]
impl ProjectPacker {
    /// Starts a file of `document` (`document.json` bytes of `formatVersion`)
    /// with a manifest of `created` and `modified` (RFC 3339, UTC) and the
    /// thumbnail when given.
    ///
    /// # Errors
    ///
    /// The `format.*` codes; `project.too_large`.
    #[wasm_bindgen(constructor)]
    #[allow(
        clippy::needless_pass_by_value,
        reason = "wasm-bindgen takes an optional Uint8Array only by value"
    )]
    pub fn new(
        document: &[u8],
        format_version: u32,
        created: &str,
        modified: &str,
        thumbnail: Option<Vec<u8>>,
    ) -> Result<Self, JsValue> {
        let (doc, _) = document_from_json(document, format_version, &Limits::default())
            .map_err(|error| thrown(&format_error(&error)))?;
        let manifest = Manifest::new(&doc, created, modified);
        let start = (document.len() + thumbnail.as_ref().map_or(0, Vec::len)) as u64;
        if start > MAX_PROJECT_FILE {
            return Err(too_large());
        }
        let writer = ProjectWriter::new(
            &doc,
            &manifest,
            thumbnail.as_deref(),
            Cursor::new(Vec::new()),
        )
        .map_err(|error| internal(error.to_string()))?;
        Ok(Self {
            writer: Some(writer),
            written: start,
        })
    }

    fn writer(&mut self) -> Result<&mut ProjectWriter<Cursor<Vec<u8>>>, JsValue> {
        self.writer
            .as_mut()
            .ok_or_else(|| internal("the packer has finished"))
    }

    /// The referenced assets still to add, ascending.
    ///
    /// # Errors
    ///
    /// After `finish`.
    pub fn pending(&mut self) -> Result<Vec<String>, JsValue> {
        Ok(hashes(self.writer()?.pending()))
    }

    /// Adds the next pending asset, or records it as missing without `bytes`.
    ///
    /// # Errors
    ///
    /// When `hash` is not the next pending asset; `project.too_large`.
    #[wasm_bindgen(js_name = addAsset)]
    #[allow(
        clippy::needless_pass_by_value,
        reason = "wasm-bindgen takes an optional Uint8Array only by value"
    )]
    pub fn add_asset(&mut self, hash: &str, bytes: Option<Vec<u8>>) -> Result<(), JsValue> {
        let hash = parse_hash(hash)?;
        let size = bytes.as_ref().map_or(0, Vec::len) as u64;
        if self.written.saturating_add(size) > MAX_PROJECT_FILE {
            return Err(too_large());
        }
        self.writer()?
            .add_asset(hash, bytes.as_deref())
            .map_err(|error| internal(error.to_string()))?;
        self.written += size;
        Ok(())
    }

    /// Closes the file.
    ///
    /// # Errors
    ///
    /// After `finish`; `project.too_large`.
    #[wasm_bindgen(unchecked_return_type = "PackedProject")]
    pub fn finish(&mut self) -> Result<JsValue, JsValue> {
        let writer = self
            .writer
            .take()
            .ok_or_else(|| internal("the packer has finished"))?;
        let (cursor, summary) = writer
            .finish()
            .map_err(|error| internal(error.to_string()))?;
        let file = cursor.into_inner();
        if file.len() as u64 > MAX_PROJECT_FILE {
            return Err(too_large());
        }
        let result = js_sys::Object::new();
        let set = |key: &str, value: &JsValue| {
            js_sys::Reflect::set(&result, &JsValue::from_str(key), value)
                .map(|_| ())
                .map_err(|_| internal("could not build the result"))
        };
        set("file", &Uint8Array::from(file.as_slice()).into())?;
        set("missing", &to_js_value(&hashes(&summary.missing_assets)))?;
        Ok(result.into())
    }
}

/// A project file read with the limits of SPEC-ENG-004 (FR-19).
#[wasm_bindgen]
pub struct ProjectArchive {
    project: LoadedProject<Cursor<Vec<u8>>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ManifestView {
    format_version: u32,
    document_id: String,
    created: String,
    modified: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ReportView {
    source_version: u32,
    migrations: Vec<u32>,
    missing_assets: Vec<String>,
    damaged_assets: Vec<String>,
    clean: bool,
}

#[wasm_bindgen]
impl ProjectArchive {
    /// Reads the file `bytes`: manifest, migrated document and report.
    ///
    /// # Errors
    ///
    /// `project.too_large` over 1 GiB; the `format.*` codes.
    pub fn open(bytes: Vec<u8>) -> Result<Self, JsValue> {
        if bytes.len() as u64 > MAX_PROJECT_FILE {
            return Err(too_large());
        }
        let project = read_project(Cursor::new(bytes), &Limits::default())
            .map_err(|error| thrown(&format_error(&error)))?;
        Ok(Self { project })
    }

    /// The manifest.
    #[wasm_bindgen(unchecked_return_type = "ProjectManifest")]
    #[must_use]
    pub fn manifest(&self) -> JsValue {
        let manifest = &self.project.manifest;
        to_js_value(&ManifestView {
            format_version: manifest.format_version,
            document_id: manifest.document_id.to_string(),
            created: manifest.created.clone(),
            modified: manifest.modified.clone(),
        })
    }

    /// The document as `document.json` bytes at the current format version.
    ///
    /// # Errors
    ///
    /// When it cannot be encoded.
    pub fn document(&self) -> Result<Vec<u8>, JsValue> {
        document_to_json(&self.project.document).map_err(|error| internal(error.to_string()))
    }

    /// The format version of `document`: the current one.
    #[wasm_bindgen(js_name = documentVersion)]
    #[must_use]
    pub fn document_version(&self) -> u32 {
        FORMAT_VERSION
    }

    /// What the load noticed.
    #[wasm_bindgen(unchecked_return_type = "ArchiveReport")]
    #[must_use]
    pub fn report(&self) -> JsValue {
        let report = &self.project.report;
        to_js_value(&ReportView {
            source_version: report.source_version,
            migrations: report.migrations.clone(),
            missing_assets: hashes(&report.missing_assets),
            damaged_assets: hashes(&report.damaged_assets),
            clean: report.is_clean(),
        })
    }

    /// The thumbnail's PNG bytes, if the file has one.
    ///
    /// # Errors
    ///
    /// The `format.*` codes.
    pub fn thumbnail(&mut self) -> Result<Option<Vec<u8>>, JsValue> {
        self.project
            .thumbnail()
            .map_err(|error| thrown(&format_error(&error)))
    }

    /// The referenced assets whose entries matched their hashes, ascending.
    #[must_use]
    pub fn assets(&self) -> Vec<String> {
        self.project
            .available_assets()
            .map(|hash| hash.to_string())
            .collect()
    }

    /// The bytes of an available asset.
    ///
    /// # Errors
    ///
    /// A malformed hash; the `format.*` codes.
    pub fn asset(&mut self, hash: &str) -> Result<Option<Vec<u8>>, JsValue> {
        let hash = parse_hash(hash)?;
        self.project
            .asset(hash)
            .map_err(|error| thrown(&format_error(&error)))
    }
}
