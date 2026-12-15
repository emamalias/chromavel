//! The message dispatcher: answers [`ToEngine`] messages with [`FromEngine`] messages.

use super::{
    Capabilities, Command, EngineError, EngineInfo, ErrorParam, FromEngine, PROTOCOL_VERSION,
    Query, QueryResult, RequestId, SessionConfig, Severity, ToEngine, codes,
};

/// Answers protocol messages for one session.
///
/// Hosts decode each incoming message into a [`ToEngine`], pass it to
/// [`Bridge::handle`], and send every returned message in order. A message that
/// fails to decode is answered with [`Bridge::malformed`] instead. In M2.3 the
/// bridge gains a `Session`; until then it answers the M1.3 subset of SPEC-ENG-003.
#[derive(Debug, Default)]
pub struct Bridge {
    state: State,
}

#[derive(Debug, Default)]
enum State {
    #[default]
    AwaitingInit,
    #[cfg_attr(
        not(feature = "test-hooks"),
        expect(
            dead_code,
            reason = "read by test hooks now and by the session from M2.3"
        )
    )]
    Ready(SessionConfig),
    /// After a fatal error or `dispose`: requests are rejected.
    Closed,
}

impl Bridge {
    /// A bridge waiting for [`ToEngine::Init`].
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Handles one message and returns the messages to send, in order.
    ///
    /// # Panics
    ///
    /// Only on `Query::DebugPanic`, which exists with the `test-hooks` feature and
    /// is honoured in sessions started with [`SessionConfig::debug`].
    pub fn handle(&mut self, message: ToEngine) -> Vec<FromEngine> {
        match message {
            ToEngine::Init { protocol, config } => vec![self.init(protocol, config)],
            ToEngine::Command { id, command } => vec![self.command(id, &command)],
            ToEngine::Query { id, query } => vec![self.query(id, &query)],
            ToEngine::Dispose => {
                self.state = State::Closed;
                Vec::new()
            }
        }
    }

    /// The answer to a message that failed to decode: a failed result if the host
    /// could read its request ID, otherwise a notice. The session continues.
    #[must_use]
    pub fn malformed(id: Option<RequestId>, detail: impl Into<String>) -> FromEngine {
        let error = EngineError::new(codes::MALFORMED_MESSAGE, Severity::Error).with_debug(detail);
        match id {
            Some(id) => FromEngine::err(id, error),
            None => FromEngine::notice(error),
        }
    }

    fn init(&mut self, protocol: u32, config: SessionConfig) -> FromEngine {
        match self.state {
            State::AwaitingInit => {}
            State::Ready(_) => return Self::malformed(None, "duplicate init"),
            State::Closed => return FromEngine::notice(poisoned()),
        }
        if protocol != PROTOCOL_VERSION {
            self.state = State::Closed;
            return FromEngine::Fatal {
                error: EngineError::new(codes::PROTOCOL_MISMATCH, Severity::Fatal)
                    .with_param("engine", ErrorParam::Number(f64::from(PROTOCOL_VERSION)))
                    .with_param("client", ErrorParam::Number(f64::from(protocol))),
            };
        }
        let capabilities = Capabilities {
            test_hooks: cfg!(feature = "test-hooks") && config.debug,
        };
        self.state = State::Ready(config);
        FromEngine::Ready {
            protocol: PROTOCOL_VERSION,
            info: EngineInfo::current(),
            capabilities,
        }
    }

    fn command(&mut self, id: RequestId, command: &Command) -> FromEngine {
        if let Some(rejection) = self.reject_if_not_ready(id) {
            return rejection;
        }
        match command {
            Command::Unregistered => FromEngine::err(id, unknown()),
        }
    }

    fn query(&mut self, id: RequestId, query: &Query) -> FromEngine {
        if let Some(rejection) = self.reject_if_not_ready(id) {
            return rejection;
        }
        match query {
            Query::GetEngineInfo => {
                FromEngine::ok(id, QueryResult::EngineInfo(EngineInfo::current()))
            }
            #[cfg(feature = "test-hooks")]
            Query::DebugPanic => self.debug_panic(id),
            Query::Unregistered => FromEngine::err(id, unknown()),
        }
    }

    #[cfg(feature = "test-hooks")]
    #[allow(clippy::panic, reason = "the test hook exists to panic on purpose")]
    fn debug_panic(&self, id: RequestId) -> FromEngine {
        match &self.state {
            State::Ready(config) if config.debug => panic!("DebugPanic requested"),
            _ => FromEngine::err(id, unknown()),
        }
    }

    fn reject_if_not_ready(&self, id: RequestId) -> Option<FromEngine> {
        match self.state {
            State::Ready(_) => None,
            State::AwaitingInit => Some(Self::malformed(Some(id), "request before init")),
            State::Closed => Some(FromEngine::err(id, poisoned())),
        }
    }
}

fn unknown() -> EngineError {
    EngineError::new(codes::UNKNOWN_COMMAND, Severity::Error)
}

fn poisoned() -> EngineError {
    EngineError::new(codes::SESSION_POISONED, Severity::Error)
}
