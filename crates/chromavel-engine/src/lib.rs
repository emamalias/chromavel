//! Chromavel engine.
//!
//! This crate holds the bridge protocol ([`protocol`]): the message envelope
//! exchanged with hosts and the dispatcher that answers it; and, for the M1.4
//! spike, a re-export of the renderer ([`render`]). The session,
//! commands, tools and view models arrive in M2.3. Specification:
//! `docs/specifications/engine/engine-bridge.md` (SPEC-ENG-003).

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod protocol;

/// The renderer, re-exported for the WebAssembly adapter's rendering spike (M1.4)
/// until the session owns the renderer (M2.4).
pub use chromavel_render as render;
