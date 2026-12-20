//! Chromavel document model, ops, transactions and history.
//!
//! This crate has no I/O, GPU, clock, randomness or platform dependencies;
//! see `docs/architecture/system-overview.md#crate-dependency-rules`.
//! The document model is specified in
//! `docs/specifications/engine/document-model.md` (SPEC-ENG-001).

#![forbid(unsafe_code)]
#![warn(missing_docs)]

#[cfg(test)]
mod arb;
// Lets test code shared with integration tests (`tests/support/`) name this
// crate the way they do.
#[cfg(test)]
extern crate self as chromavel_core;
pub mod adjust;
pub mod asset;
pub mod bounds;
pub mod change;
pub mod document;
pub mod extension;
pub mod format;
pub mod geometry;
pub mod guide;
pub mod heap;
pub mod history;
pub mod hit;
pub mod id;
pub mod interaction;
pub mod node;
pub mod op;
mod outline;
pub mod paint;
pub mod patch;
#[cfg(test)]
mod perf;
pub mod remote;
pub mod transaction;
pub mod tree;
pub mod validate;
pub mod wire;

pub use adjust::{AdjustmentId, AdjustmentInstance, AdjustmentParams, InvalidAdjustmentId};
pub use asset::{AssetHash, AssetRef, ImageMeta, InvalidHash};
pub use bounds::{NoTextExtents, TextExtents};
pub use change::{Change, ChangeKind, ChangeSet, PropMask};
pub use document::{ColorSpace, Document, Page, Revision};
pub use extension::{ExtensionMap, UnknownMembers, Value};
pub use format::{
    DecodeError, DecodeReport, Decoded, SchemaError, document_from_value, document_to_value,
};
pub use geometry::{Affine, BezPath, PathEl, Point, Rect, Size, Vec2};
pub use guide::{Guide, GuideAxis, GuidePatch, MAX_GUIDES_PER_PAGE};
pub use heap::HeapSize;
pub use history::{History, HistoryError, HistoryState, Selections, Undone};
pub use hit::{HitOptions, HitScope, RectMode, tolerance_from_screen};
pub use id::{
    ActorId, DocumentId, GuideId, IdGenerator, NodeId, PageId, ParseIdError, SequentialIds,
    SessionId, TaskId, TransactionId,
};
pub use interaction::Interaction;
pub use node::{
    ArtboardData, BlendMode, GroupData, ImageData, Node, NodeKind, ParentRef, ShapeData,
    ShapeGeometry, TextAlign, TextBoxMode, TextData, TextStyle, UnknownKind,
};
pub use op::{Op, OpError, OpErrorCode};
pub use outline::clamp_corner_radii;
pub use paint::{Color, LineCap, LineJoin, Paint, Stroke};
pub use patch::{
    ArtboardPatch, CommonPatch, DocumentPatch, ExtensionsPatch, ImagePatch, KindPatch, PagePatch,
    PropPatch, ShapePatch, TextPatch,
};
pub use remote::{OP_TYPES, RejectReason, decode_transaction};
pub use transaction::{
    Adjustment, AdjustmentKind, Applied, ApplyMode, ApplyOutcome, Label, Origin, OriginKind,
    PluginId, Transaction,
};
pub use tree::{Ancestors, Descendants};
pub use validate::{Limits, Subject, ValidationError, Violation};
pub use wire::OP_FORMAT_VERSION;
