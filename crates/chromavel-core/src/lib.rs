//! Chromavel document model, ops, transactions and history.
//!
//! This crate has no I/O, GPU, clock, randomness or platform dependencies;
//! see `docs/architecture/system-overview.md#crate-dependency-rules`.
//! The document model is specified in
//! `docs/specifications/engine/document-model.md` (SPEC-ENG-001).

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod id;

pub use id::{DocumentId, IdGenerator, NodeId, PageId, ParseIdError, SequentialIds};
