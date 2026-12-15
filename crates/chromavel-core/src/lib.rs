//! Chromavel document model, ops, transactions and history.
//!
//! This crate has no I/O, GPU, clock, randomness or platform dependencies;
//! see `docs/architecture/system-overview.md#crate-dependency-rules`.
//! The document model is specified in
//! `docs/specifications/engine/document-model.md` (SPEC-ENG-001).

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod geometry;
pub mod id;
pub mod paint;

pub use geometry::{Affine, Point, Rect, Size, Vec2};
pub use id::{DocumentId, IdGenerator, NodeId, PageId, ParseIdError, SequentialIds};
pub use paint::{Color, LineCap, LineJoin, Paint, Stroke};
