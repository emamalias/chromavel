//! Transactions that cross the session boundary (SPEC-ENG-003 section 5,
//! "Remote transactions" and "Observers"; SPEC-COL-001 section 7). Neither is
//! exposed over the bridge in the MVP (FR-14).

use std::fmt;

use chromavel_core::{ApplyOutcome, RejectReason, Transaction, decode_transaction};

use super::Session;
use super::interactions::Active;

/// A callback for committed local transactions.
pub type TransactionObserver = Box<dyn FnMut(&Transaction)>;

/// The registered observers, called in registration order.
#[derive(Default)]
pub(super) struct Observers(Vec<TransactionObserver>);

impl Observers {
    pub(super) fn notify(&mut self, tx: &Transaction) {
        for observer in &mut self.0 {
            observer(tx);
        }
    }
}

impl fmt::Debug for Observers {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Observers({})", self.0.len())
    }
}

impl Session {
    /// Applies a transaction that did not come from this session, encoded in
    /// op format version 1: in tolerant mode, without a history entry. An
    /// active interaction keeps its preview, applied again over the new state,
    /// unless it no longer applies: then the tool whose gesture it is previews
    /// it anew, or else the interaction is cancelled, with the tool's gesture
    /// (SPEC-COL-001 FR-12); deleted nodes
    /// leave the selection; the view-model patches are queued for
    /// [`Session::drain_events`]. Allowed in read-only sessions.
    ///
    /// A transaction that does not decode, or arrives without a document, is
    /// [`ApplyOutcome::Rejected`] and changes nothing.
    pub fn apply_remote(&mut self, encoded: &str) -> ApplyOutcome {
        let tx = match decode_transaction(encoded) {
            Ok(tx) => tx,
            Err(reason) => return ApplyOutcome::Rejected(reason),
        };
        let Some(doc) = self.document.as_mut() else {
            return ApplyOutcome::Rejected(RejectReason::NoDocument);
        };
        self.tools.remote_changed();
        // An active interaction's preview is re-evaluated over the
        // transaction (SPEC-COL-001 FR-12); one that no longer applies ends,
        // and so does the tool's gesture, unless the tool finds a preview that
        // does: a drag whose target artboard is gone, not one whose node is.
        let (applied, rebased) = match self.interaction.as_mut() {
            Some(active) => {
                let (applied, changes, kept) =
                    active.rebase(doc, &mut self.ids, |doc, ids| doc.apply_remote(&tx, ids));
                (applied, Some((changes, kept)))
            }
            None => (doc.apply_remote(&tx, &mut self.ids), None),
        };
        if let Some((changes, kept)) = rebased {
            self.render_changes(&changes);
            let owned = self.interaction.as_ref().is_some_and(Active::tool_owned);
            if !kept
                && !(owned && self.rebase_gesture())
                && let Some(active) = self.interaction.take()
            {
                if active.tool_owned() {
                    self.interrupt_gesture();
                }
                if let Some(doc) = self.document.as_mut() {
                    let changes = active.cancel(doc, &mut self.ids);
                    self.render_changes(&changes);
                }
            }
        }
        self.render_changes(&applied.changes);
        self.filter_selection();
        self.publish(false);
        applied.outcome
    }

    /// Registers `observer`, called in order with every local transaction
    /// the session applies and keeps: each command's transaction, each undo
    /// and redo transaction as applied, and the last preview of each
    /// committed interaction. Previews, cancelled interactions, remote
    /// transactions and the document `NewDocument` opens are not reported,
    /// so a replica that starts from the opened document and applies the
    /// reported transactions with `apply_remote`, in order, stays equal to
    /// the session's document.
    pub fn subscribe_transactions(&mut self, observer: TransactionObserver) {
        self.observers.0.push(observer);
    }
}
