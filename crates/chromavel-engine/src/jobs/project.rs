//! The project job functions (SPEC-EDT-009 FR-15 – FR-17): stored documents
//! made, rewritten and summarized by the engine's own code, for the browser's
//! job worker, which keeps projects but has no editor session. TypeScript
//! never reads `document.json` (FR-4, TR-7).

use chromavel_core::{
    ActorId, ApplyMode, Document, DocumentId, DocumentPatch, IdGenerator, Label, NodeKind, Op,
    Origin, OriginKind, ParentRef, SessionId, Transaction, TransactionId,
};
use chromavel_io::{Limits, document_from_json, document_to_json};

use crate::protocol::{
    Command, DocumentSummary, EngineError, NewDocumentParams, Query, QueryResult, RewriteParams,
    SessionConfig, Severity, codes,
};
use crate::session::{Host, Session, document_name, format_error};

/// The `document.json` bytes of the document `NewDocument` creates from
/// `params`, made by a session of its own on `host`, which supplies the IDs.
///
/// # Errors
///
/// The errors of `NewDocument`.
pub fn new_document(
    params: &NewDocumentParams,
    host: Box<dyn Host>,
) -> Result<Vec<u8>, EngineError> {
    let mut session = Session::new(SessionConfig::default(), host);
    session.dispatch(Command::NewDocument {
        name: params.name.clone(),
        page_name: params.page_name.clone(),
        artboard_name: params.artboard_name.clone(),
        artboard_size: params.artboard_size,
        background: params.background.clone(),
    })?;
    match session.query(&Query::SerializeDocument)? {
        QueryResult::Document { bytes, .. } => Ok(bytes),
        _ => Err(internal("SerializeDocument answered with another result")),
    }
}

fn internal(debug: impl Into<String>) -> EngineError {
    EngineError::new(codes::ENGINE_PANIC, Severity::Error).with_debug(debug)
}

fn read(bytes: &[u8], format_version: u32) -> Result<(Document, u32), EngineError> {
    let (document, report) = document_from_json(bytes, format_version, &Limits::default())
        .map_err(|e| format_error(&e))?;
    Ok((document, report.source_version))
}

/// Reads `bytes` of `format_version` (migrated, validated), applies
/// `params`, and answers with the bytes at the current format version. What
/// `params` does not name is written back as read, unknown data included.
///
/// # Errors
///
/// The `format.*` codes of SPEC-ENG-004; `document.invalid_name`.
pub fn rewrite_document(
    bytes: &[u8],
    format_version: u32,
    params: &RewriteParams,
    ids: &mut dyn IdGenerator,
) -> Result<Vec<u8>, EngineError> {
    let (mut document, _) = read(bytes, format_version)?;
    if let Some(name) = &params.name {
        let name = document_name(name)?;
        if name != document.name() {
            let tx = Transaction {
                id: TransactionId::generate(ids),
                origin: Origin {
                    actor: ActorId::generate(ids),
                    session: SessionId::generate(ids),
                    kind: OriginKind::System,
                },
                base_revision: document.revision(),
                ops: vec![Op::SetDocumentProps {
                    patch: DocumentPatch {
                        name: Some(name.to_owned()),
                        ..DocumentPatch::default()
                    },
                }],
                label: Label::new("command.set_document_name"),
                undoable: false,
            };
            document
                .apply_transaction(&tx, ApplyMode::Strict, ids)
                .map_err(|error| internal(format!("{error:?}")))?;
        }
    }
    if params.new_id {
        document = document.with_id(DocumentId::generate(ids));
    }
    document_to_json(&document).map_err(|error| internal(error.to_string()))
}

/// What the project index caches of `bytes` of `format_version` (FR-17).
///
/// # Errors
///
/// The `format.*` codes of SPEC-ENG-004.
pub fn document_summary(bytes: &[u8], format_version: u32) -> Result<DocumentSummary, EngineError> {
    let (document, source_version) = read(bytes, format_version)?;
    let artboard = document.pages().first().and_then(|&page| {
        document
            .children(ParentRef::Page(page))
            .iter()
            .filter_map(|&id| document.node(id))
            .find_map(|node| match node.kind() {
                NodeKind::Artboard(artboard) => {
                    let size = artboard.size();
                    Some([size.width, size.height])
                }
                _ => None,
            })
    });
    Ok(DocumentSummary {
        document_id: document.id(),
        name: document.name().to_owned(),
        format_version: source_version,
        artboard,
        assets: document
            .assets()
            .map(chromavel_core::AssetRef::hash)
            .collect(),
    })
}

#[cfg(test)]
mod tests;
