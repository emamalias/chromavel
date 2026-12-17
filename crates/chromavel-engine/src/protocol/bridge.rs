//! The message dispatcher: answers [`ToEngine`] messages with [`FromEngine`] messages.

use super::{
    Capabilities, Command, EngineError, EngineInfo, ErrorParam, FromEngine, PROTOCOL_VERSION,
    Query, RequestId, SessionConfig, Severity, ToEngine, codes,
};
use crate::session::{Host, Session};

/// Answers protocol messages for one session.
///
/// Hosts decode each incoming message into a [`ToEngine`], pass it to
/// [`Bridge::handle`], and send every returned message in order. A message that
/// fails to decode is answered with [`Bridge::malformed`] instead. The bridge
/// creates its [`Session`] on `init` and passes it every command and query.
#[derive(Debug)]
pub struct Bridge {
    state: State,
}

#[derive(Debug)]
enum State {
    /// Holds the host for the session that `init` creates.
    AwaitingInit(Box<dyn Host>),
    Ready(Box<Session>),
    /// After a fatal error or `dispose`: requests are rejected.
    Closed,
}

impl Bridge {
    /// A bridge waiting for [`ToEngine::Init`]; `host` serves the session it
    /// then creates.
    #[must_use]
    pub fn new(host: Box<dyn Host>) -> Self {
        Self {
            state: State::AwaitingInit(host),
        }
    }

    /// The session, once `init` has created it and until it ends.
    #[must_use]
    pub fn session(&self) -> Option<&Session> {
        match &self.state {
            State::Ready(session) => Some(session),
            State::AwaitingInit(_) | State::Closed => None,
        }
    }

    /// Handles one message and returns the messages to send, in order.
    ///
    /// # Panics
    ///
    /// Only on `Query::DebugPanic`, which exists with the `test-hooks` feature and
    /// is honoured in sessions started with [`SessionConfig::debug`].
    pub fn handle(&mut self, message: ToEngine) -> Vec<FromEngine> {
        let result = match message {
            ToEngine::Init { protocol, config } => Some(self.init(protocol, config)),
            ToEngine::Command { id, command } => self.command(id, *command),
            ToEngine::Query { id, query } => Some(self.query(id, &query)),
            ToEngine::HostReply { id, reply } => {
                if let State::Ready(session) = &mut self.state {
                    session.host_reply(id, reply);
                }
                None
            }
            ToEngine::Input { event, time } => {
                if let State::Ready(session) = &mut self.state {
                    session.handle_input_at(event, time);
                }
                None
            }
            ToEngine::Dispose => {
                self.state = State::Closed;
                None
            }
        };
        match &mut self.state {
            State::Ready(session) => outgoing(session, result),
            State::AwaitingInit(_) | State::Closed => result.into_iter().collect(),
        }
    }

    /// Runs `f` on the session and returns its value with the messages to
    /// send, as [`Self::handle`] does for a message: for host calls that are
    /// not protocol messages, such as attaching a renderer and drawing a frame
    /// (SPEC-EDT-001 section 5). `None` before `init` and after the session ended.
    pub fn with_session<R>(
        &mut self,
        f: impl FnOnce(&mut Session) -> R,
    ) -> Option<(R, Vec<FromEngine>)> {
        match &mut self.state {
            State::Ready(session) => {
                let value = f(session);
                Some((value, outgoing(session, None)))
            }
            State::AwaitingInit(_) | State::Closed => None,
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
        let host = match std::mem::replace(&mut self.state, State::Closed) {
            State::AwaitingInit(host) => host,
            ready @ State::Ready(_) => {
                self.state = ready;
                return Self::malformed(None, "duplicate init");
            }
            State::Closed => return FromEngine::notice(poisoned()),
        };
        if protocol != PROTOCOL_VERSION {
            return FromEngine::Fatal {
                error: EngineError::new(codes::PROTOCOL_MISMATCH, Severity::Fatal)
                    .with_param("engine", ErrorParam::Number(f64::from(PROTOCOL_VERSION)))
                    .with_param("client", ErrorParam::Number(f64::from(protocol))),
            };
        }
        let capabilities = Capabilities {
            test_hooks: cfg!(feature = "test-hooks") && config.debug,
        };
        self.state = State::Ready(Box::new(Session::new(config, host)));
        FromEngine::Ready {
            protocol: PROTOCOL_VERSION,
            info: EngineInfo::current(),
            capabilities,
        }
    }

    /// The command's result, or `None` for one answered later.
    fn command(&mut self, id: RequestId, command: Command) -> Option<FromEngine> {
        match &mut self.state {
            State::Ready(session) => session.submit(id.0, command).map(|result| match result {
                Ok(outcome) => FromEngine::ok(id, outcome),
                Err(error) => FromEngine::err(id, error),
            }),
            State::AwaitingInit(_) => Some(Self::malformed(Some(id), "request before init")),
            State::Closed => Some(FromEngine::err(id, poisoned())),
        }
    }

    fn query(&self, id: RequestId, query: &Query) -> FromEngine {
        match &self.state {
            State::Ready(session) => match session.query(query) {
                Ok(result) => FromEngine::ok(id, result),
                Err(error) => FromEngine::err(id, error),
            },
            State::AwaitingInit(_) => Self::malformed(Some(id), "request before init"),
            State::Closed => FromEngine::err(id, poisoned()),
        }
    }
}

/// The messages to send after the session handled something: its events,
/// then `result`, then the results completed by host replies, then its host
/// requests.
fn outgoing(session: &mut Session, result: Option<FromEngine>) -> Vec<FromEngine> {
    let mut replies: Vec<FromEngine> = session
        .drain_events()
        .into_iter()
        .map(|event| FromEngine::Event { event })
        .collect();
    // Events caused by a command go before its result (FR-4).
    replies.extend(result);
    replies.extend(
        session
            .take_completed()
            .into_iter()
            .map(|(ticket, outcome)| match outcome {
                Ok(outcome) => FromEngine::ok(RequestId(ticket), outcome),
                Err(error) => FromEngine::err(RequestId(ticket), error),
            }),
    );
    replies.extend(
        session
            .take_host_requests()
            .into_iter()
            .map(|(id, request)| FromEngine::HostRequest { id, request }),
    );
    replies
}

fn poisoned() -> EngineError {
    EngineError::new(codes::SESSION_POISONED, Severity::Error)
}
