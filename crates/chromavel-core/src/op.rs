//! Ops: the only way a document changes (SPEC-ENG-002).
//!
//! An op is validated against the current document before anything changes;
//! an invalid op is rejected with an [`OpError`] whose code is stable and
//! machine-readable (SPEC-ENG-002 section 7).

use std::fmt;

use crate::validate::Subject;

/// Why an op was rejected; each has a stable code (SPEC-ENG-002 section 7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OpErrorCode {
    /// The target node, page or asset does not exist.
    NodeNotFound,
    /// The parent does not exist.
    ParentNotFound,
    /// The parent cannot have children, or an artboard would be placed inside a node.
    InvalidParent,
    /// A node would be moved into its own subtree.
    WouldCreateCycle,
    /// An index is beyond the child or page count.
    IndexOutOfRange,
    /// An inserted node, page or asset has an ID that already exists.
    DuplicateId,
    /// A kind patch does not match the node's kind.
    KindMismatch,
    /// A value violates an invariant (non-finite, negative size, out-of-range
    /// opacity), or a text range is out of bounds or not on character boundaries.
    InvalidValue,
    /// An asset to remove is referenced by a node.
    AssetInUse,
    /// A node references an asset hash that has no asset reference.
    AssetMissing,
    /// The node count or depth limit would be exceeded.
    LimitExceeded,
}

impl OpErrorCode {
    /// Every code, in declaration order.
    pub const ALL: [Self; 11] = [
        Self::NodeNotFound,
        Self::ParentNotFound,
        Self::InvalidParent,
        Self::WouldCreateCycle,
        Self::IndexOutOfRange,
        Self::DuplicateId,
        Self::KindMismatch,
        Self::InvalidValue,
        Self::AssetInUse,
        Self::AssetMissing,
        Self::LimitExceeded,
    ];

    /// The stable code, such as `op.node_not_found`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NodeNotFound => "op.node_not_found",
            Self::ParentNotFound => "op.parent_not_found",
            Self::InvalidParent => "op.invalid_parent",
            Self::WouldCreateCycle => "op.would_create_cycle",
            Self::IndexOutOfRange => "op.index_out_of_range",
            Self::DuplicateId => "op.duplicate_id",
            Self::KindMismatch => "op.kind_mismatch",
            Self::InvalidValue => "op.invalid_value",
            Self::AssetInUse => "op.asset_in_use",
            Self::AssetMissing => "op.asset_missing",
            Self::LimitExceeded => "op.limit_exceeded",
        }
    }
}

impl fmt::Display for OpErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// An op was rejected; the document is unchanged.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{code}: {}", describe(*.subject))]
pub struct OpError {
    code: OpErrorCode,
    subject: Subject,
    op_index: Option<usize>,
}

/// Text form of a subject in an error message.
fn describe(subject: Subject) -> String {
    match subject {
        Subject::Document => "document".to_owned(),
        Subject::Page(id) => format!("page {id}"),
        Subject::Node(id) => format!("node {id}"),
        Subject::Asset(hash) => format!("asset {hash}"),
    }
}

impl OpError {
    /// An error with this code about this subject.
    #[must_use]
    pub const fn new(code: OpErrorCode, subject: Subject) -> Self {
        Self {
            code,
            subject,
            op_index: None,
        }
    }

    /// The same error, raised by the op at this index of a transaction.
    #[must_use]
    pub const fn at_op(mut self, index: usize) -> Self {
        self.op_index = Some(index);
        self
    }

    /// Why the op was rejected.
    #[must_use]
    pub const fn code(&self) -> OpErrorCode {
        self.code
    }

    /// The node, page, asset or document the error is about.
    #[must_use]
    pub const fn subject(&self) -> Subject {
        self.subject
    }

    /// Index of the failing op within its transaction, when it was applied as
    /// part of one.
    #[must_use]
    pub const fn op_index(&self) -> Option<usize> {
        self.op_index
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;
    use crate::asset::AssetHash;
    use crate::id::NodeId;

    #[test]
    fn codes_are_stable_and_distinct() {
        let codes: Vec<&str> = OpErrorCode::ALL.iter().map(|c| c.as_str()).collect();
        assert_eq!(
            codes,
            [
                "op.node_not_found",
                "op.parent_not_found",
                "op.invalid_parent",
                "op.would_create_cycle",
                "op.index_out_of_range",
                "op.duplicate_id",
                "op.kind_mismatch",
                "op.invalid_value",
                "op.asset_in_use",
                "op.asset_missing",
                "op.limit_exceeded",
            ]
        );
        assert_eq!(codes.iter().collect::<HashSet<_>>().len(), codes.len());
    }

    #[test]
    fn error_carries_code_subject_and_op_index() {
        let error = OpError::new(
            OpErrorCode::NodeNotFound,
            Subject::Node(NodeId::from_raw(1)),
        );
        assert_eq!(error.code(), OpErrorCode::NodeNotFound);
        assert_eq!(error.subject(), Subject::Node(NodeId::from_raw(1)));
        assert_eq!(error.op_index(), None);
        assert_eq!(
            error.to_string(),
            "op.node_not_found: node 00000000000000000000000000000001"
        );
        assert_eq!(error.at_op(2).op_index(), Some(2));

        let asset = OpError::new(
            OpErrorCode::AssetInUse,
            Subject::Asset(AssetHash::from_bytes([0xab; 32])),
        );
        assert_eq!(
            asset.to_string(),
            format!("op.asset_in_use: asset {}", "ab".repeat(32))
        );
        let doc = OpError::new(OpErrorCode::InvalidValue, Subject::Document);
        assert_eq!(doc.to_string(), "op.invalid_value: document");
    }
}
