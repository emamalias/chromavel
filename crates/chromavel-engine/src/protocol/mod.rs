//! Bridge protocol: the messages a host exchanges with the engine (SPEC-ENG-003).
//!
//! The types here are the single definition of the wire format; TypeScript types
//! are generated from them. They are encoded with `serde`, so any host can carry
//! them: `chromavel-wasm` converts them to structured-clone-compatible JavaScript
//! values, native tests use JSON. [`Bridge`] answers them.
//!
//! M1.3 implements only the handshake, [`Query::GetEngineInfo`], `dispose` and the
//! panic test hook; every other command or query is rejected with
//! [`codes::UNKNOWN_COMMAND`] until the milestone that adds it.

mod bridge;

use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

pub use bridge::Bridge;

/// Version of the protocol. Increases on any incompatible change to the envelope or
/// an existing message; additive variants and defaulted fields do not change it.
pub const PROTOCOL_VERSION: u32 = 1;

/// Correlates a request with its result. Chosen by the client, echoed by the engine.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RequestId(pub u32);

/// A message from the host to the engine.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ToEngine {
    /// First message: starts the session. Answered by [`FromEngine::Ready`], or by
    /// [`FromEngine::Fatal`] on a protocol mismatch.
    Init {
        /// The client's [`PROTOCOL_VERSION`].
        protocol: u32,
        /// Session settings.
        config: SessionConfig,
    },
    /// User intent; answered by exactly one [`FromEngine::Result`].
    Command {
        /// Correlation ID.
        id: RequestId,
        /// The command.
        // No command can be sent before M2.3.
        #[cfg_attr(test, ts(type = "never"))]
        command: Command,
    },
    /// A read-only question; answered by exactly one [`FromEngine::Result`].
    Query {
        /// Correlation ID.
        id: RequestId,
        /// The query.
        query: Query,
    },
    /// Ends the session. Later requests are rejected with [`codes::SESSION_POISONED`].
    Dispose,
}

/// Session settings sent with [`ToEngine::Init`]. Missing fields take their defaults,
/// so fields can be added without changing [`PROTOCOL_VERSION`].
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SessionConfig {
    /// BCP 47 language tag, for engine-side formatting only; the engine never sends display text.
    pub locale: String,
    /// Development build: enables test hooks when they are compiled in.
    pub debug: bool,
}

impl Default for SessionConfig {
    fn default() -> Self {
        Self {
            locale: "en".to_owned(),
            debug: false,
        }
    }
}

/// Commands. None exist before M2.3; any command decodes as [`Command::Unregistered`].
/// Not declared in TypeScript until it has a variant a client can send.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type")]
#[non_exhaustive]
pub enum Command {
    /// A command this build does not know. Rejected with [`codes::UNKNOWN_COMMAND`].
    #[serde(other)]
    Unregistered,
}

/// Queries.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type")]
#[non_exhaustive]
pub enum Query {
    /// Version and build information; answered with [`QueryResult::EngineInfo`].
    GetEngineInfo,
    /// Test hook: panics on purpose. Exists only with the `test-hooks` feature and
    /// is honoured only when [`SessionConfig::debug`] is set.
    #[cfg(feature = "test-hooks")]
    DebugPanic,
    /// A query this build does not know. Rejected with [`codes::UNKNOWN_COMMAND`].
    #[serde(other)]
    #[cfg_attr(test, ts(skip))]
    Unregistered,
}

/// A message from the engine to the host.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FromEngine {
    /// Answer to a successful [`ToEngine::Init`].
    Ready {
        /// The engine's [`PROTOCOL_VERSION`].
        protocol: u32,
        /// Version and build information.
        info: EngineInfo,
        /// Optional features of this build and session.
        capabilities: Capabilities,
    },
    /// Answer to a command or query: `{ kind, id, ok: true, value }` or
    /// `{ kind, id, ok: false, error }`.
    Result {
        /// The request's correlation ID.
        id: RequestId,
        /// Success or error.
        #[serde(flatten)]
        outcome: Outcome,
    },
    /// Something happened that is not the answer to a request.
    Event {
        /// The event.
        event: EngineEvent,
    },
    /// The session failed and accepts no further messages.
    Fatal {
        /// Why; severity [`Severity::Fatal`].
        error: EngineError,
    },
}

impl FromEngine {
    /// A successful result.
    #[must_use]
    pub fn ok(id: RequestId, value: QueryResult) -> Self {
        Self::Result {
            id,
            outcome: Outcome::Ok { ok: Bool, value },
        }
    }

    /// A failed result.
    #[must_use]
    pub fn err(id: RequestId, error: EngineError) -> Self {
        Self::Result {
            id,
            outcome: Outcome::Err { ok: Bool, error },
        }
    }

    /// An [`EngineEvent::Notice`] event.
    #[must_use]
    pub fn notice(notice: EngineError) -> Self {
        Self::Event {
            event: EngineEvent::Notice { notice },
        }
    }
}

/// The body of a [`FromEngine::Result`], discriminated by its `ok` field.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Outcome {
    /// The request succeeded.
    Ok {
        /// Always `true` on the wire.
        #[cfg_attr(test, ts(type = "true"))]
        ok: Bool<true>,
        /// The answer.
        value: QueryResult,
    },
    /// The request failed and changed nothing.
    Err {
        /// Always `false` on the wire.
        #[cfg_attr(test, ts(type = "false"))]
        ok: Bool<false>,
        /// Why.
        error: EngineError,
    },
}

/// A boolean that can only hold `B`: it serializes as `B` and refuses to decode
/// anything else. Lets [`Outcome`] be discriminated by a literal `ok` field.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Bool<const B: bool>;

impl<const B: bool> Serialize for Bool<B> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_bool(B)
    }
}

impl<'de, const B: bool> Deserialize<'de> for Bool<B> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        if bool::deserialize(deserializer)? == B {
            Ok(Self)
        } else {
            Err(serde::de::Error::custom(format_args!("expected `{B}`")))
        }
    }
}

/// Successful answers to queries.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type")]
#[non_exhaustive]
pub enum QueryResult {
    /// Answer to [`Query::GetEngineInfo`].
    EngineInfo(EngineInfo),
}

/// Version and build information.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineInfo {
    /// Version of `chromavel-engine`, for example `0.1.0`.
    pub version: String,
    /// Git commit of the build; `unknown` when the build did not set `CHROMAVEL_BUILD_HASH`.
    pub build_hash: String,
    /// The engine's [`PROTOCOL_VERSION`].
    pub protocol: u32,
    /// The graphics backend in use.
    pub graphics_backend: GraphicsBackend,
}

impl EngineInfo {
    /// Information about this build.
    #[must_use]
    pub fn current() -> Self {
        Self {
            version: env!("CARGO_PKG_VERSION").to_owned(),
            build_hash: option_env!("CHROMAVEL_BUILD_HASH")
                .unwrap_or("unknown")
                .to_owned(),
            protocol: PROTOCOL_VERSION,
            // No renderer before M1.4.
            graphics_backend: GraphicsBackend::None,
        }
    }
}

/// The graphics backend in use.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GraphicsBackend {
    /// WebGPU.
    WebGpu,
    /// WebGL2.
    WebGl2,
    /// A CPU software adapter.
    Software,
    /// No renderer.
    None,
}

/// Optional features of this build and session.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Capabilities {
    /// Test hooks such as `DebugPanic` are available: the build has the
    /// `test-hooks` feature and the session was started with [`SessionConfig::debug`].
    pub test_hooks: bool,
}

/// Events.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
#[non_exhaustive]
pub enum EngineEvent {
    /// A non-fatal problem not tied to a request.
    Notice {
        /// What happened.
        notice: EngineError,
    },
}

/// An error or notice. The engine sends codes and parameters, never display text;
/// the UI maps `code` to a localized message.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EngineError {
    /// Stable, namespaced code from [`codes`], for example `bridge.unknown_command`.
    pub code: String,
    /// Values for the localized message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub params: Option<BTreeMap<String, ErrorParam>>,
    /// How serious it is.
    pub severity: Severity,
    /// Developer detail, never shown to users as-is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub debug: Option<String>,
}

impl EngineError {
    /// An error with the given code and severity and no parameters.
    #[must_use]
    pub fn new(code: &str, severity: Severity) -> Self {
        Self {
            code: code.to_owned(),
            params: None,
            severity,
            debug: None,
        }
    }

    /// Adds developer detail.
    #[must_use]
    pub fn with_debug(mut self, debug: impl Into<String>) -> Self {
        self.debug = Some(debug.into());
        self
    }

    /// Adds a parameter.
    #[must_use]
    pub fn with_param(mut self, name: &str, value: ErrorParam) -> Self {
        self.params
            .get_or_insert_with(BTreeMap::new)
            .insert(name.to_owned(), value);
        self
    }
}

/// A parameter value of an [`EngineError`].
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ErrorParam {
    /// A boolean.
    Bool(bool),
    /// A number.
    Number(f64),
    /// A string that is data (a name, an identifier), not display text.
    Text(String),
}

/// How serious an [`EngineError`] is.
#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    /// Informational.
    Info,
    /// Something may not be as the user expects.
    Warning,
    /// The request failed.
    Error,
    /// The session is unusable.
    Fatal,
}

/// Error codes used by the protocol (SPEC-ENG-003, section 7, "Errors").
pub mod codes {
    /// Client and engine protocol versions differ.
    pub const PROTOCOL_MISMATCH: &str = "bridge.protocol_mismatch";
    /// A message failed to decode, or arrived when it is not allowed.
    pub const MALFORMED_MESSAGE: &str = "bridge.malformed_message";
    /// The command or query is not registered in this build.
    pub const UNKNOWN_COMMAND: &str = "bridge.unknown_command";
    /// A message arrived after a fatal error or after `dispose`.
    pub const SESSION_POISONED: &str = "bridge.session_poisoned";
    /// The engine panicked; the panic message is in `debug`.
    pub const ENGINE_PANIC: &str = "engine.panic";
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod typescript;
