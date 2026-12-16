//! Errors of the session as [`EngineError`]s (SPEC-ENG-003 section 7, "Errors").

use chromavel_core::{NodeId, OpError, OpErrorCode, PageId, Subject};

use crate::protocol::{EngineError, ErrorParam, Severity, codes};

/// An op error: its code, the index of the failing op as `opIndex`, and the
/// ID it is about as `node`, `page` or `asset`.
pub(crate) fn op_error(error: &OpError) -> EngineError {
    let mut engine = EngineError::new(error.code().as_str(), Severity::Error);
    if let Some(index) = error.op_index() {
        engine = engine.with_param("opIndex", ErrorParam::Number(index as f64));
    }
    match error.subject() {
        Subject::Document => engine,
        Subject::Page(id) => engine.with_param("page", ErrorParam::Text(id.to_string())),
        Subject::Node(id) => engine.with_param("node", ErrorParam::Text(id.to_string())),
        Subject::Asset(hash) => engine.with_param("asset", ErrorParam::Text(hash.to_string())),
    }
}

/// An op error about a node, found before any op applies.
pub(crate) fn node_error(code: OpErrorCode, id: NodeId) -> EngineError {
    op_error(&OpError::new(code, Subject::Node(id)))
}

/// An op error about a page, found before any op applies.
pub(crate) fn page_error(code: OpErrorCode, id: PageId) -> EngineError {
    op_error(&OpError::new(code, Subject::Page(id)))
}

/// `session.no_document`.
pub(crate) fn no_document() -> EngineError {
    EngineError::new(codes::NO_DOCUMENT, Severity::Error)
}

/// `session.read_only`.
pub(crate) fn read_only() -> EngineError {
    EngineError::new(codes::READ_ONLY, Severity::Error)
}

/// `session.nothing_selected`.
pub(crate) fn nothing_selected() -> EngineError {
    EngineError::new(codes::NOTHING_SELECTED, Severity::Error)
}

/// `bridge.unknown_command`.
pub(crate) fn unknown() -> EngineError {
    EngineError::new(codes::UNKNOWN_COMMAND, Severity::Error)
}
