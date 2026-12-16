//! The session: one engine instance editing one document (SPEC-ENG-003
//! section 5, "Session (M2.3)").
//!
//! A [`Session`] owns the document and answers commands and queries. Hosts
//! reach it through the [`crate::protocol::Bridge`], which creates it on
//! `init`, or call it directly in-process (TR-5).

mod host;
mod naming;

use chromavel_core::{
    ActorId, ApplyMode, ArtboardData, Document, Label, Node, NodeId, NodeKind, Op, OpError, Origin,
    OriginKind, Paint, ParentRef, SessionId, Size, Subject, Transaction, TransactionId,
};

pub use host::{Host, SequentialHost};

use self::host::HostIds;
use crate::protocol::{
    Command, CommandOutcome, EngineError, EngineInfo, ErrorParam, Query, QueryResult,
    SessionConfig, Severity, codes,
};

/// One engine session.
#[derive(Debug)]
pub struct Session {
    config: SessionConfig,
    ids: HostIds,
    actor: ActorId,
    id: SessionId,
    document: Option<Document>,
}

impl Session {
    /// A session with no document. Its own ID and the local actor's are drawn
    /// from the host's random source; the actor becomes the signed-in user in
    /// Phase 6.
    #[must_use]
    pub fn new(config: SessionConfig, host: Box<dyn Host>) -> Self {
        let mut ids = HostIds(host);
        let actor = ActorId::generate(&mut ids);
        let id = SessionId::generate(&mut ids);
        Self {
            config,
            ids,
            actor,
            id,
            document: None,
        }
    }

    /// The settings the session was started with.
    #[must_use]
    pub fn config(&self) -> &SessionConfig {
        &self.config
    }

    /// The document, if one is open.
    #[must_use]
    pub fn document(&self) -> Option<&Document> {
        self.document.as_ref()
    }

    /// Executes a command.
    ///
    /// # Errors
    ///
    /// The command's [`EngineError`]; a failed command changes nothing.
    pub fn dispatch(&mut self, command: Command) -> Result<CommandOutcome, EngineError> {
        match command {
            Command::NewDocument {
                name,
                page_name,
                artboard_name,
                artboard_size: [width, height],
                background,
            } => self.new_document(
                name,
                page_name,
                &artboard_name,
                Size::new(width, height),
                background,
            ),
            Command::Unregistered => Err(EngineError::new(codes::UNKNOWN_COMMAND, Severity::Error)),
        }
    }

    /// Answers a query.
    ///
    /// # Errors
    ///
    /// The query's [`EngineError`].
    ///
    /// # Panics
    ///
    /// Only on `Query::DebugPanic`, which exists with the `test-hooks` feature
    /// and is honoured in sessions started with [`SessionConfig::debug`].
    pub fn query(&self, query: &Query) -> Result<QueryResult, EngineError> {
        match query {
            Query::GetEngineInfo => Ok(QueryResult::EngineInfo(EngineInfo::current())),
            #[cfg(feature = "test-hooks")]
            Query::DebugPanic => self.debug_panic(),
            Query::Unregistered => Err(EngineError::new(codes::UNKNOWN_COMMAND, Severity::Error)),
        }
    }

    #[cfg(feature = "test-hooks")]
    #[allow(clippy::panic, reason = "the test hook exists to panic on purpose")]
    fn debug_panic(&self) -> Result<QueryResult, EngineError> {
        if self.config.debug {
            panic!("DebugPanic requested");
        }
        Err(EngineError::new(codes::UNKNOWN_COMMAND, Severity::Error))
    }

    /// The origin of a transaction made by this session.
    fn origin(&self, kind: OriginKind) -> Origin {
        Origin {
            actor: self.actor,
            session: self.id,
            kind,
        }
    }

    /// `NewDocument`: one page holding one artboard at the origin. The
    /// artboard is inserted by a non-undoable system transaction, so its
    /// values are validated like any op's.
    fn new_document(
        &mut self,
        name: String,
        page_name: String,
        artboard_base: &str,
        size: Size,
        background: Option<Paint>,
    ) -> Result<CommandOutcome, EngineError> {
        let mut doc = Document::new(&mut self.ids, name, page_name);
        // `Document::new` creates exactly one page.
        let page = doc.pages()[0];
        let artboard = NodeId::generate(&mut self.ids);
        let node = Node::new(
            artboard,
            ParentRef::Page(page),
            naming::numbered(&doc, page, artboard_base),
            NodeKind::Artboard(ArtboardData::new(size).with_background(background)),
        );
        let tx = Transaction {
            id: TransactionId::generate(&mut self.ids),
            origin: self.origin(OriginKind::System),
            base_revision: doc.revision(),
            ops: vec![Op::InsertSubtree {
                nodes: vec![node],
                root: artboard,
                parent: ParentRef::Page(page),
                index: 0,
            }],
            label: Label::new("command.new_document"),
            undoable: false,
        };
        doc.apply_transaction(&tx, ApplyMode::Strict, &mut self.ids)
            .map_err(|error| op_error(&error))?;
        self.document = Some(doc);
        Ok(CommandOutcome {
            created: vec![artboard],
        })
    }
}

/// An op error as an [`EngineError`]: its code, the index of the failing op
/// as `opIndex`, and the ID it is about as `node`, `page` or `asset`.
fn op_error(error: &OpError) -> EngineError {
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

#[cfg(test)]
mod tests;
