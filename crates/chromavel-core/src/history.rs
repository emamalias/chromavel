//! Undo and redo history (SPEC-ENG-002 FR-6 – FR-8, FR-10, FR-12).
//!
//! The session owns a [`History`] and records each transaction it applies.
//! `S` is the session's selection type: history stores it and gives it back
//! but never looks inside, so the core holds no editor state (SPEC-COL-001
//! FR-10).

use crate::change::ChangeSet;
use crate::document::Document;
use crate::id::IdGenerator;
use crate::transaction::{Applied, ApplyOutcome, Label, Transaction};

/// The selections around a transaction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selections<S> {
    /// Before it applied; restored by undo.
    pub before: S,
    /// After it applied; restored by redo.
    pub after: S,
}

/// One undo step.
#[derive(Debug, Clone, PartialEq)]
struct HistoryEntry<S> {
    /// What redo applies.
    forward: Transaction,
    /// What undo applies.
    inverse: Transaction,
    selections: Selections<S>,
}

/// Why undo or redo did nothing.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum HistoryError {
    /// The undo stack is empty.
    #[error("history.nothing_to_undo")]
    NothingToUndo,
    /// The redo stack is empty.
    #[error("history.nothing_to_redo")]
    NothingToRedo,
}

impl HistoryError {
    /// Stable code, as in SPEC-ENG-002 section 7.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::NothingToUndo => "history.nothing_to_undo",
            Self::NothingToRedo => "history.nothing_to_redo",
        }
    }
}

/// The result of an undo or redo.
#[derive(Debug, Clone, PartialEq)]
pub struct Undone<S> {
    /// What changed.
    pub changes: ChangeSet,
    /// The selection to restore: the one before the step for undo, after it
    /// for redo. It may name nodes that no longer exist; the session filters
    /// it.
    pub selection: S,
    /// Ops skipped or clamped because the document changed outside history.
    pub outcome: ApplyOutcome,
}

/// What the UI shows of the history.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct HistoryState {
    /// Whether there is a step to undo.
    pub can_undo: bool,
    /// Whether there is a step to redo.
    pub can_redo: bool,
    /// Label of the step undo would revert.
    pub undo_label: Option<Label>,
    /// Label of the step redo would reapply.
    pub redo_label: Option<Label>,
}

/// Undo and redo stacks of one session.
#[derive(Debug, Clone, PartialEq)]
pub struct History<S> {
    undo: Vec<HistoryEntry<S>>,
    redo: Vec<HistoryEntry<S>>,
}

impl<S: Clone> Default for History<S> {
    fn default() -> Self {
        Self::new()
    }
}

impl<S: Clone> History<S> {
    /// An empty history.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }

    /// Records `forward`, which `applied` is the result of, and returns its
    /// changes.
    ///
    /// - A remote transaction is neither recorded nor clears anything.
    /// - A non-undoable transaction clears history (FR-12).
    /// - A transaction that changed nothing is not recorded and keeps the
    ///   redo stack (FR-10).
    /// - Otherwise the step is recorded and the redo stack discarded (FR-8).
    pub fn commit(
        &mut self,
        applied: Applied,
        forward: Transaction,
        selections: Selections<S>,
    ) -> ChangeSet {
        let Applied {
            inverse, changes, ..
        } = applied;
        if !forward.origin.is_local() {
            return changes;
        }
        if !forward.undoable {
            self.clear();
            return changes;
        }
        // TODO(TD-32): a change made and reverted within one transaction
        // leaves a non-empty change set and is recorded.
        if changes.is_empty() {
            return changes;
        }
        self.redo.clear();
        self.undo.push(HistoryEntry {
            forward,
            inverse,
            selections,
        });
        changes
    }

    /// Reverts the last recorded step, in tolerant mode (FR-7).
    ///
    /// # Errors
    ///
    /// [`HistoryError::NothingToUndo`] when there is no step.
    pub fn undo(
        &mut self,
        doc: &mut Document,
        ids: &mut dyn IdGenerator,
    ) -> Result<Undone<S>, HistoryError> {
        let mut entry = self.undo.pop().ok_or(HistoryError::NothingToUndo)?;
        let applied = doc.apply_tolerant(&entry.inverse, ids);
        let selection = entry.selections.before.clone();
        entry.forward = applied.inverse;
        self.redo.push(entry);
        Ok(Undone {
            changes: applied.changes,
            selection,
            outcome: applied.outcome,
        })
    }

    /// Reapplies the last undone step, in tolerant mode (FR-7).
    ///
    /// # Errors
    ///
    /// [`HistoryError::NothingToRedo`] when there is no step.
    pub fn redo(
        &mut self,
        doc: &mut Document,
        ids: &mut dyn IdGenerator,
    ) -> Result<Undone<S>, HistoryError> {
        let mut entry = self.redo.pop().ok_or(HistoryError::NothingToRedo)?;
        let applied = doc.apply_tolerant(&entry.forward, ids);
        let selection = entry.selections.after.clone();
        entry.inverse = applied.inverse;
        self.undo.push(entry);
        Ok(Undone {
            changes: applied.changes,
            selection,
            outcome: applied.outcome,
        })
    }

    /// Drops every step.
    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }

    /// Whether undo and redo are available, and their labels.
    #[must_use]
    pub fn state(&self) -> HistoryState {
        HistoryState {
            can_undo: !self.undo.is_empty(),
            can_redo: !self.redo.is_empty(),
            undo_label: self.undo.last().map(|e| e.forward.label.clone()),
            redo_label: self.redo.last().map(|e| e.forward.label.clone()),
        }
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;
    use crate::arb::{FreshIds, document, op_plan, valid_ops};
    use crate::document::Revision;
    use crate::id::{ActorId, NodeId, SequentialIds, SessionId, TransactionId};
    use crate::node::{GroupData, Node, NodeKind, ParentRef};
    use crate::op::Op;
    use crate::patch::{CommonPatch, PropPatch};
    use crate::transaction::{ApplyMode, Origin, OriginKind};

    type Sel = Vec<NodeId>;

    fn tx(code: &str, ops: Vec<Op>) -> Transaction {
        Transaction {
            id: TransactionId::from_raw(1),
            origin: Origin {
                actor: ActorId::from_raw(1),
                session: SessionId::from_raw(2),
                kind: OriginKind::User,
            },
            base_revision: Revision(0),
            ops,
            label: Label::new(code),
            undoable: true,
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

    fn sel(before: &[NodeId], after: &[NodeId]) -> Selections<Sel> {
        Selections {
            before: before.to_vec(),
            after: after.to_vec(),
        }
    }

    /// A document with one group named "Group" on its page.
    fn fixture() -> (Document, NodeId) {
        let mut ids = SequentialIds::new();
        let mut doc = Document::new(&mut ids, "Doc", "Page 1");
        let group = NodeId::generate(&mut ids);
        doc.push_node(Node::new(
            group,
            ParentRef::Page(doc.pages()[0]),
            "Group",
            NodeKind::Group(GroupData::new()),
        ));
        (doc, group)
    }

    /// Applies `tx` strictly and commits it.
    fn run(
        doc: &mut Document,
        history: &mut History<Sel>,
        ids: &mut FreshIds,
        tx: Transaction,
        selections: Selections<Sel>,
    ) -> ChangeSet {
        let applied = doc
            .apply_transaction(&tx, ApplyMode::Strict, ids)
            .expect("valid");
        history.commit(applied, tx, selections)
    }

    fn name(doc: &Document, id: NodeId) -> &str {
        doc.node(id).map_or("", Node::name)
    }

    #[test]
    fn undo_and_redo_restore_documents_and_selections() {
        let (mut doc, group) = fixture();
        let original = doc.clone();
        let mut history = History::new();
        let mut ids = FreshIds::default();
        run(
            &mut doc,
            &mut history,
            &mut ids,
            tx("edit.rename", vec![rename(group, "A")]),
            sel(&[], &[group]),
        );
        let renamed = doc.clone();
        assert_eq!(
            history.state(),
            HistoryState {
                can_undo: true,
                can_redo: false,
                undo_label: Some(Label::new("edit.rename")),
                redo_label: None,
            }
        );

        let undone = history.undo(&mut doc, &mut ids).expect("a step");
        assert_eq!(doc, original);
        assert_eq!(undone.selection, Vec::<NodeId>::new());
        assert_eq!(undone.outcome, ApplyOutcome::Applied);
        assert!(!undone.changes.is_empty());
        assert_eq!(history.state().redo_label, Some(Label::new("edit.rename")));

        let redone = history.redo(&mut doc, &mut ids).expect("a step");
        assert_eq!(doc, renamed);
        assert_eq!(redone.selection, vec![group]);
        assert_eq!(
            doc.revision(),
            Revision(3),
            "undo and redo are transactions"
        );

        history.undo(&mut doc, &mut ids).expect("a step");
        assert_eq!(doc, original, "undo after redo uses the redo's inverse");
    }

    #[test]
    fn empty_stacks_report_their_codes() {
        let (mut doc, _) = fixture();
        let mut history = History::<Sel>::new();
        let mut ids = FreshIds::default();
        let undo = history.undo(&mut doc, &mut ids).expect_err("empty");
        assert_eq!(undo, HistoryError::NothingToUndo);
        assert_eq!(undo.code(), "history.nothing_to_undo");
        let redo = history.redo(&mut doc, &mut ids).expect_err("empty");
        assert_eq!(redo.code(), "history.nothing_to_redo");
        assert_eq!(doc.revision(), Revision(0));
        assert_eq!(history.state(), HistoryState::default());
    }

    #[test]
    fn a_new_commit_discards_the_redo_stack() {
        let (mut doc, group) = fixture();
        let mut history = History::new();
        let mut ids = FreshIds::default();
        let first = tx("edit.rename", vec![rename(group, "A")]);
        run(&mut doc, &mut history, &mut ids, first, sel(&[], &[]));
        history.undo(&mut doc, &mut ids).expect("a step");
        assert!(history.state().can_redo);
        let second = tx("edit.rename", vec![rename(group, "B")]);
        run(&mut doc, &mut history, &mut ids, second, sel(&[], &[]));
        assert!(!history.state().can_redo);
        history.undo(&mut doc, &mut ids).expect("a step");
        assert_eq!(name(&doc, group), "Group");
        assert!(!history.state().can_undo);
    }

    // T-7: a transaction without effect records nothing and keeps redo.
    #[test]
    fn t7_no_op_transaction_creates_no_entry() {
        let (mut doc, group) = fixture();
        let mut history = History::new();
        let mut ids = FreshIds::default();
        let rename_a = tx("edit.rename", vec![rename(group, "A")]);
        run(&mut doc, &mut history, &mut ids, rename_a, sel(&[], &[]));
        history.undo(&mut doc, &mut ids).expect("a step");

        let empty = tx("edit.nothing", vec![]);
        let same_value = tx("edit.rename", vec![rename(group, "Group")]);
        for no_op in [empty, same_value] {
            let changes = run(&mut doc, &mut history, &mut ids, no_op, sel(&[], &[]));
            assert!(changes.is_empty());
            assert_eq!(
                history.state(),
                HistoryState {
                    can_undo: false,
                    can_redo: true,
                    undo_label: None,
                    redo_label: Some(Label::new("edit.rename")),
                }
            );
        }
    }

    #[test]
    fn system_transactions_clear_and_remote_ones_leave_history() {
        let (mut doc, group) = fixture();
        let mut history = History::new();
        let mut ids = FreshIds::default();
        let local = |code: &str| tx(code, vec![rename(group, code)]);
        run(&mut doc, &mut history, &mut ids, local("a"), sel(&[], &[]));
        run(&mut doc, &mut history, &mut ids, local("b"), sel(&[], &[]));
        history.undo(&mut doc, &mut ids).expect("a step");

        let mut remote = local("remote");
        remote.origin.kind = OriginKind::Remote;
        let changes = run(&mut doc, &mut history, &mut ids, remote, sel(&[], &[]));
        assert!(
            !changes.is_empty(),
            "the changes are returned to the caller"
        );
        let state = history.state();
        assert_eq!(state.undo_label, Some(Label::new("a")));
        assert_eq!(state.redo_label, Some(Label::new("b")));

        let mut load = local("document.load");
        load.origin.kind = OriginKind::System;
        load.undoable = false;
        run(&mut doc, &mut history, &mut ids, load, sel(&[], &[]));
        assert_eq!(history.state(), HistoryState::default());
    }

    #[test]
    fn undo_reports_adjustments_after_an_outside_removal() {
        let (mut doc, group) = fixture();
        let mut history = History::new();
        let mut ids = FreshIds::default();
        let rename_a = tx("edit.rename", vec![rename(group, "A")]);
        run(
            &mut doc,
            &mut history,
            &mut ids,
            rename_a,
            sel(&[group], &[group]),
        );
        let mut remote = tx("remote", vec![Op::RemoveNode { id: group }]);
        remote.origin.kind = OriginKind::Remote;
        run(&mut doc, &mut history, &mut ids, remote, sel(&[], &[]));

        let undone = history.undo(&mut doc, &mut ids).expect("tolerant");
        assert!(matches!(
            undone.outcome,
            ApplyOutcome::AppliedWithAdjustments(_)
        ));
        assert_eq!(undone.selection, vec![group], "the session filters it");
        assert_eq!(doc.validate(), Ok(()));
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(256))]

        // T-2: undo restores the original document and redo the applied one.
        #[test]
        fn t2_undo_then_redo_equals_applied_state(
            doc in document(),
            plans in prop::collection::vec(op_plan(), 1..6),
        ) {
            let mut ids = FreshIds::default();
            let ops = valid_ops(&doc, &plans, &mut ids);
            let mut history = History::new();
            let mut changed = doc.clone();
            let changes = run(&mut changed, &mut history, &mut ids, tx("t2", ops), sel(&[], &[]));
            let applied = changed.clone();
            if changes.is_empty() {
                prop_assert!(!history.state().can_undo);
                return Ok(());
            }
            let undone = history.undo(&mut changed, &mut ids).expect("a step");
            prop_assert_eq!(&undone.outcome, &ApplyOutcome::Applied);
            prop_assert_eq!(&changed, &doc);
            let redone = history.redo(&mut changed, &mut ids).expect("a step");
            prop_assert_eq!(&redone.outcome, &ApplyOutcome::Applied);
            prop_assert_eq!(&changed, &applied);
            history.undo(&mut changed, &mut ids).expect("a step");
            prop_assert_eq!(&changed, &doc);
            prop_assert_eq!(changed.validate(), Ok(()));
        }
    }
}
