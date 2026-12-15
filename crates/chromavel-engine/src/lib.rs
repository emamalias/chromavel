//! Chromavel engine.
//!
//! In M1.3 this crate holds only the bridge protocol ([`protocol`]): the message
//! envelope exchanged with hosts and the dispatcher that answers it. The session,
//! commands, tools and view models arrive in M2.3. Specification:
//! `docs/specifications/engine/engine-bridge.md` (SPEC-ENG-003).

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod protocol;
