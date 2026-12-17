//! Interactions: previews that become one undo step (SPEC-ENG-002 FR-9,
//! section 7 "Interaction semantics").
//!
//! A drag or a slider movement updates the document many times. Each
//! [`Interaction::update`] replaces the previous preview, so the document is
//! always "state at begin + current preview"; [`Interaction::commit`] records
//! one history entry and [`Interaction::cancel`] restores the state at begin.
//! Committing the interaction before another local transaction applies is the
//! session's job (rule 5).

use crate::change::ChangeSet;
use crate::document::Document;
use crate::heap::HeapSize;
use crate::history::{History, Selections};
use crate::id::IdGenerator;
use crate::op::OpError;
use crate::transaction::{Applied, ApplyMode, ApplyOutcome, Transaction};

/// The current preview: what was applied on top of the state at begin, and
/// what reverts it.
#[derive(Debug, Clone, PartialEq)]
struct Preview {
    forward: Transaction,
    inverse: Transaction,
}

/// An interaction in progress.
#[derive(Debug, Clone, PartialEq)]
pub struct Interaction<S> {
    selection_before: S,
    preview: Option<Preview>,
    /// Everything any preview changed, for the history entry.
    changes: ChangeSet,
}

impl<S: Clone + HeapSize> Interaction<S> {
    /// Starts an interaction with an empty preview; `selection` is restored
    /// when the committed step is undone.
    #[must_use]
    pub fn begin(selection: S) -> Self {
        Self {
            selection_before: selection,
            preview: None,
            changes: ChangeSet::new(),
        }
    }

    /// Replaces the preview with `tx`, whose ops are resolved against the
    /// state at begin, and returns what changed. The revert and `tx` apply as
    /// one strict transaction, so the revision advances once.
    ///
    /// # Errors
    ///
    /// The error of the op of `tx` that failed, with its index in `tx`; the
    /// previous preview then stays applied.
    pub fn update(
        &mut self,
        doc: &mut Document,
        tx: Transaction,
        ids: &mut dyn IdGenerator,
    ) -> Result<ChangeSet, OpError> {
        let revert = self
            .preview
            .as_ref()
            .map_or(&[][..], |preview| &preview.inverse.ops[..]);
        let reverted = revert.len();
        let mut combined = tx.clone();
        combined.ops = revert.iter().chain(&tx.ops).cloned().collect();
        let applied = doc
            .apply_transaction(&combined, ApplyMode::Strict, ids)
            .map_err(|error| match error.op_index() {
                Some(index) if index >= reverted => error.at_op(index - reverted),
                _ => error,
            })?;
        // The combined inverse reverts `tx` first, then reapplies the old
        // preview; only the first part is the new preview's inverse.
        let mut inverse = applied.inverse;
        inverse.ops.truncate(tx.ops.len());
        self.changes.merge(&applied.changes);
        self.preview = Some(Preview {
            forward: tx,
            inverse,
        });
        Ok(applied.changes)
    }

    /// Ends the interaction and records one history entry: the last preview,
    /// with an inverse that restores the state at begin. Nothing is recorded
    /// if there was no preview or no preview changed anything (FR-10).
    ///
    /// Returns the last preview, if there was one: resolved against the
    /// state at begin, it is what a replica that saw no preview applies.
    pub fn commit(self, history: &mut History<S>, selection_after: S) -> Option<Transaction> {
        let Preview { forward, inverse } = self.preview?;
        let reported = forward.clone();
        let applied = Applied {
            inverse,
            changes: self.changes,
            outcome: ApplyOutcome::Applied,
        };
        history.commit(
            applied,
            forward,
            Selections {
                before: self.selection_before,
                after: selection_after,
            },
        );
        Some(reported)
    }

    /// Re-evaluates the preview over a transaction from elsewhere
    /// (SPEC-COL-001 FR-12): reverts the preview, runs `apply` (which applies
    /// that transaction) and applies the same preview again, so the state
    /// after `apply` becomes the state at begin. Returns what `apply`
    /// returned and everything that changed.
    ///
    /// # Errors
    ///
    /// The error of the op of the preview that no longer applies, such as one
    /// whose node was deleted; the interaction then has no preview applied,
    /// and the caller cancels it. The changes are returned with the error.
    pub fn rebase<R>(
        &mut self,
        doc: &mut Document,
        ids: &mut dyn IdGenerator,
        apply: impl FnOnce(&mut Document, &mut dyn IdGenerator) -> R,
    ) -> (R, ChangeSet, Result<(), OpError>) {
        let Some(preview) = self.preview.take() else {
            return (apply(doc, ids), ChangeSet::new(), Ok(()));
        };
        let mut changes = doc.apply_tolerant(&preview.inverse, ids).changes;
        let result = apply(doc, ids);
        match doc.apply_transaction(&preview.forward, ApplyMode::Strict, ids) {
            Ok(applied) => {
                changes.merge(&applied.changes);
                self.changes.merge(&applied.changes);
                self.preview = Some(Preview {
                    forward: preview.forward,
                    inverse: applied.inverse,
                });
                (result, changes, Ok(()))
            }
            Err(error) => (result, changes, Err(error)),
        }
    }

    /// The selection given at begin, restored when the committed step is undone.
    #[must_use]
    pub fn selection_before(&self) -> &S {
        &self.selection_before
    }

    /// Ends the interaction, reverting the preview, and returns what changed.
    /// Nothing is recorded.
    pub fn cancel(self, doc: &mut Document, ids: &mut dyn IdGenerator) -> ChangeSet {
        self.preview.map_or_else(ChangeSet::new, |preview| {
            doc.apply_tolerant(&preview.inverse, ids).changes
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arb::FreshIds;
    use crate::document::Revision;
    use crate::geometry::Affine;
    use crate::id::{ActorId, NodeId, SequentialIds, SessionId, TransactionId};
    use crate::node::{GroupData, Node, NodeKind, ParentRef};
    use crate::op::{Op, OpErrorCode};
    use crate::patch::PropPatch;
    use crate::transaction::{Label, Origin, OriginKind};

    type Sel = Vec<NodeId>;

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
            label: Label::new("transform.move"),
            undoable: true,
        }
    }

    /// Moving `id` to `x`, and renaming it on odd steps so that previews
    /// differ in which properties they touch.
    fn drag(id: NodeId, x: u32) -> Transaction {
        let mut patch = PropPatch::default();
        patch.common.transform = Some(Affine::translate((f64::from(x), 0.0)));
        if x % 2 == 1 {
            patch.common.name = Some(format!("Dragged {x}"));
        }
        tx(vec![Op::SetProps { id, patch }])
    }

    // T-6: 500 updates then commit give one entry; undo restores the state
    // at begin and redo the last preview.
    #[test]
    fn t6_updates_then_commit_give_one_entry() {
        let (mut doc, group) = fixture();
        let start = doc.clone();
        let mut ids = FreshIds::default();
        let mut history = History::<Sel>::new();
        let mut interaction = Interaction::<Sel>::begin(vec![]);
        for x in 1..=500 {
            interaction
                .update(&mut doc, drag(group, x), &mut ids)
                .expect("valid preview");
            let mut expected = start.clone();
            expected
                .apply_transaction(&drag(group, x), ApplyMode::Strict, &mut ids)
                .expect("valid");
            assert_eq!(doc, expected, "begin state plus the current preview");
        }
        assert_eq!(doc.revision(), Revision(500), "one revision per update");
        let end = doc.clone();
        interaction.commit(&mut history, vec![group]);

        let state = history.state();
        assert!(state.can_undo);
        assert_eq!(state.undo_label, Some(Label::new("transform.move")));
        let undone = history.undo(&mut doc, &mut ids).expect("one step");
        assert_eq!(doc, start);
        assert_eq!(undone.selection, Vec::<NodeId>::new());
        assert!(!history.state().can_undo, "exactly one entry");
        let redone = history.redo(&mut doc, &mut ids).expect("one step");
        assert_eq!(doc, end);
        assert_eq!(redone.selection, vec![group]);
    }

    /// A transaction from elsewhere that renames `id`.
    fn rename(id: NodeId) -> Transaction {
        let mut patch = PropPatch::default();
        patch.common.name = Some("Renamed elsewhere".to_owned());
        tx(vec![Op::SetProps { id, patch }])
    }

    // SPEC-COL-001 T-7 (FR-12): a remote transaction mid-interaction keeps
    // the preview, now over the new state, which undo restores.
    #[test]
    fn rebase_reapplies_the_preview_over_the_new_state() {
        let (mut doc, group) = fixture();
        let mut ids = FreshIds::default();
        let mut history = History::<Sel>::new();
        let mut interaction = Interaction::<Sel>::begin(vec![]);
        interaction
            .update(&mut doc, drag(group, 10), &mut ids)
            .expect("valid preview");
        let mut remote_state = None;
        let (outcome, changes, result) = interaction.rebase(&mut doc, &mut ids, |doc, ids| {
            let applied = doc.apply_tolerant(&rename(group), ids);
            remote_state = Some(doc.clone());
            applied.outcome
        });
        assert_eq!(outcome, ApplyOutcome::Applied);
        result.expect("the preview still applies");
        assert!(!changes.is_empty());
        let node = doc.node(group).expect("kept");
        assert_eq!(node.name(), "Renamed elsewhere");
        assert_eq!(node.transform(), Affine::translate((10.0, 0.0)));
        // Later previews resolve against the new state too.
        interaction
            .update(&mut doc, drag(group, 20), &mut ids)
            .expect("valid preview");
        interaction.commit(&mut history, vec![group]);
        history.undo(&mut doc, &mut ids).expect("one step");
        assert_eq!(
            Some(&doc),
            remote_state.as_ref(),
            "undo keeps the remote change"
        );
    }

    // SPEC-COL-001 T-7 (FR-12): a preview whose node was deleted elsewhere
    // no longer applies; nothing of it stays.
    #[test]
    fn rebase_fails_when_the_preview_target_was_deleted() {
        let (mut doc, group) = fixture();
        let mut ids = FreshIds::default();
        let mut interaction = Interaction::<Sel>::begin(vec![]);
        interaction
            .update(&mut doc, drag(group, 10), &mut ids)
            .expect("valid preview");
        let (_, _, result) = interaction.rebase(&mut doc, &mut ids, |doc, ids| {
            doc.apply_tolerant(&tx(vec![Op::RemoveNode { id: group }]), ids)
        });
        assert_eq!(
            result.expect_err("the node is gone").code(),
            OpErrorCode::NodeNotFound
        );
        assert!(doc.node(group).is_none());
        let after = doc.clone();
        assert!(interaction.cancel(&mut doc, &mut ids).is_empty());
        assert_eq!(doc, after);
    }

    // T-6: cancel after 500 updates restores the state at begin and records
    // nothing.
    #[test]
    fn t6_cancel_restores_the_state_at_begin() {
        let (mut doc, group) = fixture();
        let start = doc.clone();
        let mut ids = FreshIds::default();
        let history = History::<Sel>::new();
        let mut interaction = Interaction::<Sel>::begin(vec![]);
        for x in 1..=500 {
            interaction
                .update(&mut doc, drag(group, x), &mut ids)
                .expect("valid preview");
        }
        let changes = interaction.cancel(&mut doc, &mut ids);
        assert!(!changes.is_empty());
        assert_eq!(doc, start);
        assert_eq!(
            doc.revision(),
            Revision(501),
            "the revert is one transaction"
        );
        assert!(history.state() == History::<Sel>::new().state());
    }

    #[test]
    fn a_failing_update_keeps_the_previous_preview() {
        let (mut doc, group) = fixture();
        let mut ids = FreshIds::default();
        let mut interaction = Interaction::<Sel>::begin(vec![]);
        interaction
            .update(&mut doc, drag(group, 3), &mut ids)
            .expect("valid");
        let previewed = doc.clone();
        let bad = tx(vec![
            drag(group, 4).ops.remove(0),
            Op::RemoveNode {
                id: NodeId::from_raw(999),
            },
        ]);
        let error = interaction
            .update(&mut doc, bad, &mut ids)
            .expect_err("missing node");
        assert_eq!(error.code(), OpErrorCode::NodeNotFound);
        assert_eq!(error.op_index(), Some(1), "index within the update");
        assert_eq!(doc, previewed);
        let mut history = History::new();
        interaction.commit(&mut history, vec![]);
        history.undo(&mut doc, &mut ids).expect("one step");
        assert_eq!(doc.node(group).map(Node::name), Some("Group"));
    }

    #[test]
    fn commit_without_effect_records_nothing() {
        let (mut doc, _) = fixture();
        let mut ids = FreshIds::default();
        let mut history = History::<Sel>::new();
        Interaction::begin(vec![]).commit(&mut history, vec![]);
        let mut interaction = Interaction::<Sel>::begin(vec![]);
        interaction
            .update(&mut doc, tx(vec![]), &mut ids)
            .expect("empty preview");
        interaction.commit(&mut history, vec![]);
        assert!(!history.state().can_undo);
    }
}
