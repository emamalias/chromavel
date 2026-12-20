//! `LoadDocument` and `SerializeDocument`: the session's document as
//! `document.json` (SPEC-ENG-004 section 7). Archives are read and written by
//! `chromavel-io` where the files are; the session sees only the document and
//! takes asset bytes from its store as before.

use std::collections::BTreeSet;

use chromavel_core::{NodeKind, ParentRef};
use chromavel_io::{FORMAT_VERSION, FormatError, Limits, document_from_json, document_to_json};
use chromavel_render::{ExportArea, PendingReadback, RenderMode, RenderRequest};

use super::Session;
use super::errors::no_document;
use super::fonts::missing_fonts;
use crate::protocol::{
    CommandOutcome, EngineError, EngineEvent, ErrorParam, LoadReport, QueryResult, Severity, codes,
};

impl Session {
    /// `LoadDocument`: replaces the document with the one in `bytes`.
    pub(super) fn load_document(
        &mut self,
        bytes: &[u8],
        format_version: Option<u32>,
    ) -> Result<CommandOutcome, EngineError> {
        let version = format_version.unwrap_or(FORMAT_VERSION);
        let (mut document, loaded) =
            document_from_json(bytes, version, &Limits::default()).map_err(|e| format_error(&e))?;
        let unknown_kinds: BTreeSet<String> = loaded
            .unknown_kinds
            .iter()
            .map(|(_, kind)| kind.clone())
            .collect();
        // Known adjustments are stored with their effective values (SPEC-IMG-001
        // section 5, "Loading").
        let rewritten =
            super::adjust::apply_effective(&mut document, &self.adjustments, &mut self.ids);
        let report = LoadReport {
            source_version: loaded.source_version,
            migrations: loaded.migrations,
            unknown_kinds: unknown_kinds.into_iter().collect(),
            unknown_members: count(loaded.unknown_members.len()),
            clamped: count(loaded.clamped.len()).saturating_add(rewritten),
            missing_fonts: missing_fonts(&document, &self.typesetter.registry()),
            unknown_adjustments: super::adjust::unknown(&document, &self.adjustments),
        };
        self.document = Some(document);
        self.format_version = report.source_version;
        self.render_document();
        // An interaction is discarded with the old document.
        self.interaction = None;
        self.history.clear();
        self.selection.clear();
        if !report.is_clean() {
            let notice = EngineError::new(codes::FORMAT_LOAD_REPORT, Severity::Warning)
                .with_param(
                    "missingFonts",
                    ErrorParam::Number(f64::from(count(report.missing_fonts.len()))),
                )
                .with_param(
                    "unknownKinds",
                    ErrorParam::Number(f64::from(count(report.unknown_kinds.len()))),
                )
                .with_param("clamped", ErrorParam::Number(f64::from(report.clamped)))
                .with_param(
                    "unknownAdjustments",
                    ErrorParam::Number(f64::from(count(report.unknown_adjustments.len()))),
                );
            self.events.push(EngineEvent::Notice { notice });
        }
        Ok(CommandOutcome {
            report: Some(report),
            ..CommandOutcome::default()
        })
    }

    /// The thumbnail of a stored project (SPEC-EDT-009 FR-14): starts reading
    /// back the first artboard of the first page, with its background, scaled
    /// so that neither side exceeds `max_side` pixels and never enlarged.
    /// `None` without a document, an artboard or a renderer, and when the
    /// renderer refuses the export.
    pub fn render_thumbnail(&mut self, max_side: u32) -> Option<PendingReadback> {
        let document = self.document.as_ref()?;
        let page = *document.pages().first()?;
        let (artboard, size) = document
            .children(ParentRef::Page(page))
            .iter()
            .filter_map(|&id| document.node(id))
            .find_map(|node| match node.kind() {
                NodeKind::Artboard(artboard) => Some((node.id(), artboard.size())),
                _ => None,
            })?;
        let longest = size.width.max(size.height);
        let max_side = f64::from(max_side);
        let scale = if longest > max_side {
            max_side / longest
        } else {
            1.0
        };
        let renderer = self.renderer.renderer.as_mut()?;
        renderer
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
                text: &self.typesetter,
                adjustments: &self.adjustments,
                unadjusted: chromavel_render::NO_NODES,
            })
            .ok()
    }

    /// `SerializeDocument`.
    pub(super) fn serialize_document(&self) -> Result<QueryResult, EngineError> {
        let document = self.document.as_ref().ok_or_else(no_document)?;
        let bytes = document_to_json(document).map_err(|error| {
            EngineError::new(codes::ENGINE_PANIC, Severity::Error).with_debug(error.to_string())
        })?;
        Ok(QueryResult::Document {
            bytes,
            format_version: FORMAT_VERSION,
        })
    }
}

fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// The bridge error of a file that could not be read, with the parameters
/// the UI needs (section 8): both versions for `format.too_new`.
pub fn format_error(error: &FormatError) -> EngineError {
    let base = EngineError::new(error.code(), Severity::Error).with_debug(error.to_string());
    match error {
        FormatError::TooNew { file, supported } => base
            .with_param("fileVersion", ErrorParam::Number(f64::from(*file)))
            .with_param(
                "supportedVersion",
                ErrorParam::Number(f64::from(*supported)),
            ),
        FormatError::LimitExceeded { limit, .. } => {
            base.with_param("limit", ErrorParam::Text((*limit).to_owned()))
        }
        FormatError::MigrationFailed { version, .. } => {
            base.with_param("version", ErrorParam::Number(f64::from(*version)))
        }
        FormatError::NotAProject(_) | FormatError::Corrupt(_) | FormatError::InvalidDocument(_) => {
            base
        }
    }
}
