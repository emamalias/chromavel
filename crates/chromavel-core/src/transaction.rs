//! Transactions: ordered ops applied atomically (SPEC-ENG-002 FR-5, FR-14;
//! SPEC-COL-001 section 6).
//!
//! [`Document::apply_transaction`] is the way to change a document. In
//! [`ApplyMode::Strict`], used for local commands, an op that fails reverts the
//! ops already applied and the transaction fails. In [`ApplyMode::Tolerant`],
//! used for undo, redo and remote transactions, a failing op is skipped and an
//! out-of-range position is clamped; each such adjustment is reported
//! (SPEC-COL-001 FR-8).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::change::ChangeSet;
use crate::document::{Document, Revision};
use crate::extension::Value;
use crate::id::{ActorId, IdGenerator, SessionId, TaskId, TransactionId};
use crate::node::NodeKind;
use crate::op::{Op, OpError, OpErrorCode};
use crate::remote::RejectReason;

/// Identifies a plugin by its namespace, such as `com.example.plugin`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PluginId(String);

impl PluginId {
    /// The plugin with this namespace.
    #[must_use]
    pub fn new(namespace: impl Into<String>) -> Self {
        Self(namespace.into())
    }

    /// The namespace.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// What produced a transaction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(into = "OriginKindRepr", from = "OriginKindRepr")]
pub enum OriginKind {
    /// A command of the local user.
    User,
    /// Another participant (Phase 9).
    Remote,
    /// The engine itself: document load, migration.
    System,
    /// The result of an AI task.
    AiTask(TaskId),
    /// A plugin.
    Plugin(PluginId),
}

/// An [`OriginKind`] as written: a tagged union.
#[derive(Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
enum OriginKindRepr {
    User,
    Remote,
    System,
    AiTask { task: TaskId },
    Plugin { plugin: PluginId },
}

impl From<OriginKind> for OriginKindRepr {
    fn from(kind: OriginKind) -> Self {
        match kind {
            OriginKind::User => Self::User,
            OriginKind::Remote => Self::Remote,
            OriginKind::System => Self::System,
            OriginKind::AiTask(task) => Self::AiTask { task },
            OriginKind::Plugin(plugin) => Self::Plugin { plugin },
        }
    }
}

impl From<OriginKindRepr> for OriginKind {
    fn from(kind: OriginKindRepr) -> Self {
        match kind {
            OriginKindRepr::User => Self::User,
            OriginKindRepr::Remote => Self::Remote,
            OriginKindRepr::System => Self::System,
            OriginKindRepr::AiTask { task } => Self::AiTask(task),
            OriginKindRepr::Plugin { plugin } => Self::Plugin(plugin),
        }
    }
}

/// Who made a transaction, and through what (SPEC-COL-001 FR-6).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Origin {
    /// The user identity; the local user in the MVP.
    pub actor: ActorId,
    /// The editor instance.
    pub session: SessionId,
    /// What produced the transaction.
    pub kind: OriginKind,
}

impl Origin {
    /// Whether the transaction was made in this session, so that its history
    /// may record it: every kind except [`OriginKind::Remote`].
    #[must_use]
    pub fn is_local(&self) -> bool {
        !matches!(self.kind, OriginKind::Remote)
    }
}

/// The name of a transaction for the history: a message code such as
/// `transform.move`, and its parameters. The UI formats it through the
/// message catalog; it plays no part in applying the transaction.
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Label {
    /// Message code.
    pub code: String,
    /// Parameters of the message.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[cfg_attr(
        feature = "typescript",
        ts(as = "Option<BTreeMap<String, Value>>", optional)
    )]
    pub params: BTreeMap<String, Value>,
}

impl Label {
    /// A label with this code and no parameters.
    #[must_use]
    pub fn new(code: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            params: BTreeMap::new(),
        }
    }
}

/// Ops applied together, all or none, with what is needed to record and
/// later transmit them.
#[derive(Debug, Clone, PartialEq)]
pub struct Transaction {
    /// Unique ID, from the session's ID generator.
    pub id: TransactionId,
    /// Who made it.
    pub origin: Origin,
    /// The revision the ops were resolved against.
    pub base_revision: Revision,
    /// The ops, applied in order.
    pub ops: Vec<Op>,
    /// Name for the history.
    pub label: Label,
    /// Whether history records it; `false` for document load and migration
    /// (SPEC-ENG-002 FR-12).
    pub undoable: bool,
}

/// How strictly a transaction is applied.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApplyMode {
    /// Any failing op fails the transaction, which then changes nothing. For
    /// local commands.
    Strict,
    /// A failing op is skipped and an out-of-range position clamped; each is
    /// reported. For undo, redo and remote transactions.
    Tolerant,
}

/// What tolerant application did differently from the op as given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdjustmentKind {
    /// The op was not applied, for this reason; for example its target no
    /// longer exists.
    Skipped(OpErrorCode),
    /// A position or text range beyond the end was clamped to the end, or a
    /// text range moved back to character boundaries.
    Clamped,
}

/// One adjustment made by tolerant application.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Adjustment {
    /// Index of the op in its transaction.
    pub op_index: usize,
    /// What was done.
    pub kind: AdjustmentKind,
}

/// How a transaction was applied (SPEC-COL-001 section 6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApplyOutcome {
    /// Every op as given.
    Applied,
    /// Applied in tolerant mode, with these adjustments in op order.
    AppliedWithAdjustments(Vec<Adjustment>),
    /// Not applied at all; nothing changed.
    Rejected(RejectReason),
}

/// The result of applying a transaction.
#[derive(Debug, Clone, PartialEq)]
pub struct Applied {
    /// The transaction that reverts this one: the inverses of the applied ops
    /// in reverse order, with the same origin, label and undoable flag, a new
    /// ID, and the new revision as its base.
    pub inverse: Transaction,
    /// What changed, merged per node and page.
    pub changes: ChangeSet,
    /// Whether anything was adjusted; always [`ApplyOutcome::Applied`] in
    /// strict mode.
    pub outcome: ApplyOutcome,
}

impl Document {
    /// Applies `tx` atomically and advances the revision by one
    /// (SPEC-ENG-002 FR-5, FR-14). `ids` provides the inverse transaction's
    /// ID.
    ///
    /// # Errors
    ///
    /// In strict mode, the error of the first op that fails, with its index;
    /// the ops before it are reverted and the document and its revision are
    /// unchanged. Tolerant mode does not fail.
    pub fn apply_transaction(
        &mut self,
        tx: &Transaction,
        mode: ApplyMode,
        ids: &mut dyn IdGenerator,
    ) -> Result<Applied, OpError> {
        match mode {
            ApplyMode::Strict => self.apply_strict(tx, ids),
            ApplyMode::Tolerant => Ok(self.apply_tolerant(tx, ids)),
        }
    }

    fn apply_strict(
        &mut self,
        tx: &Transaction,
        ids: &mut dyn IdGenerator,
    ) -> Result<Applied, OpError> {
        let mut inverses = Vec::with_capacity(tx.ops.len());
        let mut changes = ChangeSet::new();
        for (index, op) in tx.ops.iter().enumerate() {
            match self.apply(op.clone()) {
                Ok((inverse, op_changes)) => {
                    inverses.push(inverse);
                    changes.merge(&op_changes);
                }
                Err(error) => {
                    self.roll_back(inverses);
                    return Err(error.at_op(index));
                }
            }
        }
        Ok(self.finish(tx, inverses, changes, Vec::new(), ids))
    }

    /// [`Document::apply_transaction`] in tolerant mode, which cannot fail.
    pub(crate) fn apply_tolerant(
        &mut self,
        tx: &Transaction,
        ids: &mut dyn IdGenerator,
    ) -> Applied {
        let mut inverses = Vec::with_capacity(tx.ops.len());
        let mut changes = ChangeSet::new();
        let mut adjustments = Vec::new();
        for (index, op) in tx.ops.iter().enumerate() {
            let (op, clamped) = self.clamp(op.clone());
            let kind = match self.apply(op) {
                Ok((inverse, op_changes)) => {
                    inverses.push(inverse);
                    changes.merge(&op_changes);
                    clamped.then_some(AdjustmentKind::Clamped)
                }
                Err(error) => Some(AdjustmentKind::Skipped(error.code())),
            };
            if let Some(kind) = kind {
                adjustments.push(Adjustment {
                    op_index: index,
                    kind,
                });
            }
        }
        self.finish(tx, inverses, changes, adjustments, ids)
    }

    /// Advances the revision and builds the result of applying `tx`.
    fn finish(
        &mut self,
        tx: &Transaction,
        mut inverses: Vec<Op>,
        changes: ChangeSet,
        adjustments: Vec<Adjustment>,
        ids: &mut dyn IdGenerator,
    ) -> Applied {
        self.advance_revision();
        inverses.reverse();
        let inverse = Transaction {
            id: TransactionId::generate(ids),
            origin: tx.origin.clone(),
            base_revision: self.revision(),
            ops: inverses,
            label: tx.label.clone(),
            undoable: tx.undoable,
        };
        let outcome = if adjustments.is_empty() {
            ApplyOutcome::Applied
        } else {
            ApplyOutcome::AppliedWithAdjustments(adjustments)
        };
        Applied {
            inverse,
            changes,
            outcome,
        }
    }

    /// Reverts applied ops by applying their inverses, last first. The inverse
    /// of an op just applied always applies (SPEC-ENG-002 FR-4).
    fn roll_back(&mut self, inverses: Vec<Op>) {
        for inverse in inverses.into_iter().rev() {
            let result = self.apply(inverse);
            debug_assert!(result.is_ok(), "an inverse failed: {result:?}");
        }
    }

    /// Clamps the position of `op` to the current document: an index beyond
    /// the end becomes the end, and a text range is cut to the content and
    /// moved back to character boundaries. Returns whether anything changed.
    /// An op whose target or parent is missing is returned unchanged, to fail
    /// when applied.
    fn clamp(&self, mut op: Op) -> (Op, bool) {
        fn clamp_to(index: &mut usize, max: usize) -> bool {
            let changed = *index > max;
            *index = (*index).min(max);
            changed
        }
        let clamped = match &mut op {
            Op::InsertSubtree { parent, index, .. } => {
                clamp_to(index, self.children(*parent).len())
            }
            Op::MoveNode { id, parent, index } => {
                let len = self.children(*parent).len();
                let within = self.node(*id).is_some_and(|n| n.parent() == *parent);
                clamp_to(index, len.saturating_sub(usize::from(within)))
            }
            Op::InsertPage { index, .. } => clamp_to(index, self.pages().len()),
            Op::InsertGuide { page, index, .. } => match self.page(*page) {
                Some(data) => clamp_to(index, data.guides().len()),
                None => false,
            },
            Op::MovePage { index, .. } => clamp_to(index, self.pages().len().saturating_sub(1)),
            Op::EditText { id, range, .. } => {
                let Some(NodeKind::Text(text)) = self.node(*id).map(crate::node::Node::kind) else {
                    return (op, false);
                };
                let content = text.content();
                let floor = |at: usize| {
                    let mut at = at.min(content.len());
                    while !content.is_char_boundary(at) {
                        at -= 1;
                    }
                    at
                };
                let end = floor(range.end);
                let start = floor(range.start).min(end);
                let changed = start != range.start || end != range.end;
                *range = start..end;
                changed
            }
            Op::SetProps { .. }
            | Op::RemoveNode { .. }
            | Op::SetPageProps { .. }
            | Op::RemovePage { .. }
            | Op::SetDocumentProps { .. }
            | Op::AddAsset { .. }
            | Op::RemoveAsset { .. }
            | Op::RemoveGuide { .. }
            | Op::SetGuideProps { .. } => false,
        };
        (op, clamped)
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;
    use crate::arb::{FreshIds, cases, document, invalid_plan, op_plan, valid_ops};
    use crate::change::{Change, ChangeKind, PropMask};
    use crate::geometry::Size;
    use crate::id::{NodeId, SequentialIds};
    use crate::node::{GroupData, Node, ParentRef, ShapeData, ShapeGeometry, TextData, TextStyle};
    use crate::patch::{CommonPatch, PropPatch};

    fn tx(ops: Vec<Op>) -> Transaction {
        Transaction {
            id: TransactionId::from_raw(1),
            origin: Origin {
                actor: ActorId::from_raw(1),
                session: SessionId::from_raw(2),
                kind: OriginKind::User,
            },
            base_revision: Revision(0),
            ops,
            label: Label::new("test.edit"),
            undoable: true,
        }
    }

    /// A page holding a group with a shape, then a text node.
    struct Fixture {
        doc: Document,
        group: NodeId,
        shape: NodeId,
        text: NodeId,
    }

    fn fixture() -> Fixture {
        let mut ids = SequentialIds::new();
        let mut doc = Document::new(&mut ids, "Doc", "Page 1");
        let page = ParentRef::Page(doc.pages()[0]);
        let group = NodeId::generate(&mut ids);
        doc.push_node(Node::new(
            group,
            page,
            "Group",
            NodeKind::Group(GroupData::new()),
        ));
        let shape = NodeId::generate(&mut ids);
        doc.push_node(Node::new(
            shape,
            ParentRef::Node(group),
            "Shape",
            NodeKind::Shape(ShapeData::new(ShapeGeometry::Ellipse, Size::new(5.0, 5.0))),
        ));
        let text = NodeId::generate(&mut ids);
        doc.push_node(Node::new(
            text,
            page,
            "Text",
            NodeKind::Text(TextData::new("añb", TextStyle::new("Inter"))),
        ));
        Fixture {
            doc,
            group,
            shape,
            text,
        }
    }

    fn rename(id: NodeId, name: &str) -> Op {
        Op::SetProps {
            id,
            patch: PropPatch {
                common: CommonPatch {
                    name: Some(name.into()),
                    ..CommonPatch::default()
                },
                ..PropPatch::default()
            },
        }
    }

    // T-5: a failing op reverts the ops before it; nothing changes.
    #[test]
    fn t5_failing_op_reverts_earlier_ops() {
        let Fixture {
            mut doc,
            group,
            shape,
            ..
        } = fixture();
        let before = doc.clone();
        let page = ParentRef::Page(doc.pages()[0]);
        let mut ids = FreshIds::default();
        for failing_at in [1, 2, 3] {
            let mut ops = vec![
                rename(shape, "A"),
                Op::MoveNode {
                    id: shape,
                    parent: page,
                    index: 0,
                },
                Op::RemoveNode { id: group },
            ];
            ops.insert(
                failing_at,
                Op::RemoveNode {
                    id: NodeId::from_raw(999),
                },
            );
            let error = doc
                .apply_transaction(&tx(ops), ApplyMode::Strict, &mut ids)
                .expect_err("the transaction must fail");
            assert_eq!(error.code(), OpErrorCode::NodeNotFound);
            assert_eq!(error.op_index(), Some(failing_at));
            assert_eq!(doc, before);
            assert_eq!(doc.revision(), Revision(0), "a failure keeps the revision");
            assert_eq!(doc.validate(), Ok(()));
        }
    }

    #[test]
    fn inverse_transaction_reverts_and_keeps_the_metadata() {
        let Fixture {
            mut doc,
            group,
            shape,
            text,
        } = fixture();
        let before = doc.clone();
        let page = doc.pages()[0];
        let mut ids = FreshIds::default();
        let forward = tx(vec![
            rename(shape, "A"),
            rename(text, "B"),
            Op::RemoveNode { id: group },
        ]);
        let applied = doc
            .apply_transaction(&forward, ApplyMode::Strict, &mut ids)
            .expect("valid");
        assert_eq!(applied.outcome, ApplyOutcome::Applied);
        assert_eq!(
            applied.changes.iter().collect::<Vec<_>>(),
            [
                Change::page(page, ChangeKind::Props(PropMask::ORDER)),
                Change::node(group, ChangeKind::Removed),
                Change::node(shape, ChangeKind::Removed),
                Change::node(text, ChangeKind::Props(PropMask::NAME)),
            ],
            "the rename of the removed shape merges into its removal"
        );
        let inverse = &applied.inverse;
        assert_eq!(inverse.ops.len(), 3);
        assert!(matches!(inverse.ops[0], Op::InsertSubtree { .. }));
        assert_eq!(inverse.origin, forward.origin);
        assert_eq!(inverse.label, forward.label);
        assert!(inverse.undoable);
        assert_eq!(inverse.base_revision, Revision(1));
        assert_ne!(inverse.id, forward.id);

        let undone = doc
            .apply_transaction(inverse, ApplyMode::Strict, &mut ids)
            .expect("valid inverse");
        assert_eq!(doc, before);
        assert_eq!(doc.revision(), Revision(2));
        assert_eq!(undone.inverse.ops, forward.ops);
    }

    // T-12: the revision advances once per applied transaction, in either
    // mode and for an empty one, and not on failure.
    #[test]
    fn t12_revision_advances_once_per_applied_transaction() {
        let Fixture { mut doc, shape, .. } = fixture();
        let mut ids = FreshIds::default();
        let two = tx(vec![rename(shape, "A"), rename(shape, "B")]);
        doc.apply_transaction(&two, ApplyMode::Strict, &mut ids)
            .expect("valid");
        assert_eq!(doc.revision(), Revision(1));
        doc.apply_transaction(&tx(vec![]), ApplyMode::Strict, &mut ids)
            .expect("valid");
        assert_eq!(doc.revision(), Revision(2));
        let failing = tx(vec![rename(NodeId::from_raw(999), "X")]);
        assert!(
            doc.apply_transaction(&failing, ApplyMode::Strict, &mut ids)
                .is_err()
        );
        assert_eq!(doc.revision(), Revision(2));
        doc.apply_transaction(&failing, ApplyMode::Tolerant, &mut ids)
            .expect("tolerant mode does not fail");
        assert_eq!(doc.revision(), Revision(3));
    }

    // T-13: an inverse applied after its target was removed elsewhere skips
    // that op, reports it, and leaves a valid document.
    #[test]
    fn t13_tolerant_inverse_skips_a_removed_target() {
        let Fixture {
            mut doc,
            shape,
            text,
            ..
        } = fixture();
        let mut ids = FreshIds::default();
        let edit = doc
            .apply_transaction(
                &tx(vec![rename(shape, "A"), rename(text, "B")]),
                ApplyMode::Strict,
                &mut ids,
            )
            .expect("valid");
        let mut remote = tx(vec![Op::RemoveNode { id: shape }]);
        remote.origin.kind = OriginKind::Remote;
        assert!(!remote.origin.is_local());
        doc.apply_transaction(&remote, ApplyMode::Tolerant, &mut ids)
            .expect("remote removal");
        assert!(
            doc.apply_transaction(&edit.inverse, ApplyMode::Strict, &mut ids)
                .is_err()
        );
        let undone = doc
            .apply_transaction(&edit.inverse, ApplyMode::Tolerant, &mut ids)
            .expect("tolerant");
        assert_eq!(
            undone.outcome,
            ApplyOutcome::AppliedWithAdjustments(vec![Adjustment {
                op_index: 1,
                kind: AdjustmentKind::Skipped(OpErrorCode::NodeNotFound),
            }])
        );
        assert_eq!(doc.node(text).map(Node::name), Some("Text"));
        assert_eq!(
            undone.inverse.ops.len(),
            1,
            "only applied ops have inverses"
        );
        assert_eq!(doc.validate(), Ok(()));
    }

    #[test]
    fn tolerant_mode_clamps_positions_and_ranges() {
        let Fixture {
            mut doc,
            group,
            shape,
            text,
        } = fixture();
        let page = ParentRef::Page(doc.pages()[0]);
        let mut ids = FreshIds::default();
        let ops = vec![
            Op::MoveNode {
                id: shape,
                parent: page,
                index: 50,
            },
            Op::MovePage {
                id: doc.pages()[0],
                index: 7,
            },
            // "añb": ñ is bytes 1..3, so 2 is inside it; 9 is beyond the end.
            Op::EditText {
                id: text,
                range: 2..9,
                insert: "!".into(),
            },
            Op::MoveNode {
                id: group,
                parent: page,
                index: 0,
            },
        ];
        let applied = doc
            .apply_transaction(&tx(ops), ApplyMode::Tolerant, &mut ids)
            .expect("tolerant");
        let clamped = |op_index| Adjustment {
            op_index,
            kind: AdjustmentKind::Clamped,
        };
        assert_eq!(
            applied.outcome,
            ApplyOutcome::AppliedWithAdjustments(vec![clamped(0), clamped(1), clamped(2)])
        );
        assert_eq!(doc.children(page), [group, text, shape]);
        assert!(
            matches!(doc.node(text).map(Node::kind), Some(NodeKind::Text(t)) if t.content() == "a!")
        );
        assert_eq!(doc.validate(), Ok(()));
    }

    // SPEC-EDT-011 T-4: in tolerant mode, guide ops on a missing page or guide,
    // a repeated ID and an insert past the limit are skipped and reported; an
    // index past the end is clamped; undoing a removal after a remote change
    // restores the guide.
    #[test]
    fn t4_tolerant_guide_ops() {
        use crate::guide::{Guide, GuideAxis, GuidePatch, MAX_GUIDES_PER_PAGE};
        use crate::id::{GuideId, PageId};
        let Fixture { mut doc, .. } = fixture();
        let page = doc.pages()[0];
        let mut ids = FreshIds::default();
        let guide = |raw| Guide::new(GuideId::from_raw(raw), GuideAxis::Horizontal, 10.0);
        let missing_page = PageId::from_raw(u128::MAX - 7);
        let ops = vec![
            Op::InsertGuide {
                page,
                guide: guide(1),
                index: 9,
            },
            Op::InsertGuide {
                page,
                guide: guide(1),
                index: 0,
            },
            Op::InsertGuide {
                page: missing_page,
                guide: guide(2),
                index: 0,
            },
            Op::RemoveGuide {
                page,
                id: GuideId::from_raw(3),
            },
            Op::SetGuideProps {
                page,
                id: GuideId::from_raw(3),
                patch: GuidePatch::default(),
            },
        ];
        let applied = doc
            .apply_transaction(&tx(ops), ApplyMode::Tolerant, &mut ids)
            .expect("tolerant");
        let adjusted = |op_index, kind| Adjustment { op_index, kind };
        assert_eq!(
            applied.outcome,
            ApplyOutcome::AppliedWithAdjustments(vec![
                adjusted(0, AdjustmentKind::Clamped),
                adjusted(1, AdjustmentKind::Skipped(OpErrorCode::DuplicateId)),
                adjusted(2, AdjustmentKind::Skipped(OpErrorCode::NodeNotFound)),
                adjusted(3, AdjustmentKind::Skipped(OpErrorCode::NodeNotFound)),
                adjusted(4, AdjustmentKind::Skipped(OpErrorCode::NodeNotFound)),
            ])
        );
        assert_eq!(doc.page(page).map(|p| p.guides().len()), Some(1));

        // A local removal, a remote insert before it, then undo.
        let removal = doc
            .apply_transaction(
                &tx(vec![Op::RemoveGuide {
                    page,
                    id: GuideId::from_raw(1),
                }]),
                ApplyMode::Strict,
                &mut ids,
            )
            .expect("valid");
        let mut remote = tx(vec![Op::InsertGuide {
            page,
            guide: guide(5),
            index: 0,
        }]);
        remote.origin.kind = OriginKind::Remote;
        doc.apply_transaction(&remote, ApplyMode::Tolerant, &mut ids)
            .expect("remote");
        doc.apply_transaction(&removal.inverse, ApplyMode::Tolerant, &mut ids)
            .expect("undo");
        let order: Vec<u128> = doc
            .page(page)
            .expect("page")
            .guides()
            .iter()
            .map(|g| g.id().raw())
            .collect();
        assert_eq!(order, [1, 5]);

        // The limit: an insert past it is skipped.
        let fill: Vec<Op> = (doc.page(page).expect("page").guides().len()..MAX_GUIDES_PER_PAGE)
            .map(|i| Op::InsertGuide {
                page,
                guide: guide(1000 + u128::try_from(i).expect("small")),
                index: 0,
            })
            .chain([Op::InsertGuide {
                page,
                guide: guide(9),
                index: 0,
            }])
            .collect();
        let count = fill.len();
        let applied = doc
            .apply_transaction(&tx(fill), ApplyMode::Tolerant, &mut ids)
            .expect("tolerant");
        assert_eq!(
            applied.outcome,
            ApplyOutcome::AppliedWithAdjustments(vec![adjusted(
                count - 1,
                AdjustmentKind::Skipped(OpErrorCode::LimitExceeded)
            )])
        );
        assert_eq!(doc.validate(), Ok(()));
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(cases(256)))]

        // A random valid transaction, then its inverse, restores the
        // document; an empty change set means nothing changed.
        #[test]
        fn transaction_then_inverse_restores_the_document(
            doc in document(),
            plans in prop::collection::vec(op_plan(), 0..6),
        ) {
            let mut ids = FreshIds::default();
            let ops = valid_ops(&doc, &plans, &mut ids);
            let mut changed = doc.clone();
            let applied = changed
                .apply_transaction(&tx(ops), ApplyMode::Strict, &mut ids)
                .expect("generated transaction is valid");
            prop_assert_eq!(changed.validate(), Ok(()));
            if applied.changes.is_empty() {
                prop_assert_eq!(&changed, &doc);
            }
            changed
                .apply_transaction(&applied.inverse, ApplyMode::Strict, &mut ids)
                .expect("inverse is valid");
            prop_assert_eq!(&changed, &doc);
            prop_assert_eq!(changed.revision(), Revision(2));
        }

        // T-9: a random valid transaction, of any op kinds, serializes to
        // JSON and back unchanged (FR-13).
        #[test]
        fn t9_transactions_round_trip_through_json(
            doc in document(),
            plans in prop::collection::vec(op_plan(), 0..6),
        ) {
            let mut ids = FreshIds::default();
            let transaction = tx(valid_ops(&doc, &plans, &mut ids));
            let json = serde_json::to_string(&transaction).expect("serializable");
            let back: Transaction = serde_json::from_str(&json).expect("deserializable");
            prop_assert_eq!(&back, &transaction, "{}", json);
        }

        // T-3: random sequences of transactions, most ops in them broken, in
        // either mode: nothing panics, the document always validates, and a
        // failed strict transaction changes nothing (TR-4, TR-5).
        #[test]
        fn t3_any_op_sequence_leaves_a_valid_document(
            doc in document(),
            batches in prop::collection::vec(
                (prop::collection::vec(invalid_plan(), 0..4), any::<bool>()),
                1..8,
            ),
        ) {
            let mut doc = doc;
            let mut ids = FreshIds::default();
            for (plans, tolerant) in &batches {
                let ops = plans.iter().map(|plan| plan.build(&doc, &mut ids)).collect();
                let before = doc.clone();
                let mode = if *tolerant { ApplyMode::Tolerant } else { ApplyMode::Strict };
                let revision = doc.revision();
                match doc.apply_transaction(&tx(ops), mode, &mut ids) {
                    Ok(_) => prop_assert_eq!(doc.revision(), revision.next()),
                    Err(error) => {
                        prop_assert_eq!(mode, ApplyMode::Strict);
                        prop_assert!(error.op_index().is_some());
                        prop_assert_eq!(&doc, &before);
                        prop_assert_eq!(doc.revision(), revision);
                    }
                }
                prop_assert_eq!(doc.validate(), Ok(()));
            }
        }
    }
}
