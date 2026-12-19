//! Chromavel engine.
//!
//! This crate holds the bridge protocol ([`protocol`]): the message envelope
//! exchanged with hosts and the dispatcher that answers it; the [`session`]
//! that owns the document and executes commands; and re-exports of the document
//! model ([`core`]) and the renderer ([`render`]); the [`assets`] stores, the
//! [`jobs`] and the in-process [`host`] of SPEC-AST-001; with the `script` feature, command scripts. Tools arrive in M3.2. Specification:
//! `docs/specifications/engine/engine-bridge.md` (SPEC-ENG-003).

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod assets;
pub mod exporters;
pub mod host;
pub mod jobs;
pub mod protocol;
#[cfg(feature = "script")]
pub mod script;
pub mod session;

/// The document model, re-exported so that hosts (the CLI, the WebAssembly adapter) name
/// its types without depending on it directly.
pub use chromavel_core as core;
/// Image hashing, probing and decoding, re-exported for hosts that run jobs.
pub use chromavel_imaging as imaging;
/// Project files (SPEC-ENG-004).
pub use chromavel_io as io;
/// The renderer, re-exported for hosts that create surfaces or render offscreen.
pub use chromavel_render as render;
