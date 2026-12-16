//! UI-driven interactions through the session (SPEC-ENG-003 section 5,
//! "Interactions"; section 7, the interaction commands).
//!
//! At most one interaction is active. Its previews replace each other on top
//! of the state at begin; committing records one history step, cancelling
//! restores the state at begin. Any document-changing command, `Undo`, `Redo`
//! or `BeginInteraction` first commits the active interaction; `Select` and
//! queries do not.

use chromavel_core::{Interaction, NodeId, PropPatch, Transaction, TransactionId};

use super::errors::{no_document, op_error};
use super::{CommandKind, ResolveContext, Session};
use crate::protocol::{Command, CommandOutcome, EngineError, Severity, codes};

/// The active interaction and the ID the client chose for it.
#[derive(Debug)]
pub(super) struct Active {
    id: u32,
    interaction: Interaction<Vec<NodeId>>,
}

impl Active {
    /// Reverts the preview; records nothing. Returns what changed.
    pub(super) fn cancel(
        self,
        doc: &mut chromavel_core::Document,
        ids: &mut dyn chromavel_core::IdGenerator,
    ) -> chromavel_core::ChangeSet {
        self.interaction.cancel(doc, ids)
    }
}

fn no_interaction() -> EngineError {
    EngineError::new(codes::NO_INTERACTION, Severity::Error)
}

impl Session {
    /// Commits the active interaction, if any (rule 5 of SPEC-ENG-002
    /// interaction semantics).
    pub(super) fn commit_active(&mut self) {
        if let Some(active) = self.interaction.take()
            && let Some(tx) = active
                .interaction
                .commit(&mut self.history, self.selection.clone())
        {
            self.observers.notify(&tx);
        }
    }

    /// `BeginInteraction`: commits the active interaction, then starts one
    /// with an empty preview.
    pub(super) fn begin_interaction(&mut self, id: u32) -> Result<CommandOutcome, EngineError> {
        if self.document.is_none() {
            return Err(no_document());
        }
        self.commit_active();
        self.interaction = Some(Active {
            id,
            interaction: Interaction::begin(self.selection.clone()),
        });
        Ok(CommandOutcome::default())
    }

    /// `UpdateInteraction`: replaces the preview with `SetProps` of `patch`
    /// on `ids` (absent: the selection). On failure the previous preview
    /// stays applied.
    pub(super) fn update_interaction(
        &mut self,
        id: u32,
        ids: Option<Vec<NodeId>>,
        patch: PropPatch,
    ) -> Result<CommandOutcome, EngineError> {
        let active = self
            .interaction
            .as_mut()
            .filter(|active| active.id == id)
            .ok_or_else(no_interaction)?;
        let doc = self.document.as_mut().ok_or_else(no_document)?;
        let resolver = self
            .registry
            .get(CommandKind::SetProps)
            .ok_or_else(super::errors::unknown)?;
        let resolution = resolver.resolve(
            &mut ResolveContext {
                document: doc,
                selection: &self.selection,
                ids: &mut self.ids,
            },
            &Command::SetProps { ids, patch },
        )?;
        let tx = Transaction {
            id: TransactionId::generate(&mut self.ids),
            origin: chromavel_core::Origin {
                actor: self.actor,
                session: self.id,
                kind: chromavel_core::OriginKind::User,
            },
            base_revision: doc.revision(),
            ops: resolution.ops,
            label: resolution.label,
            undoable: true,
        };
        let changes = active
            .interaction
            .update(doc, tx, &mut self.ids)
            .map_err(|error| op_error(&error))?;
        self.render_changes(&changes);
        Ok(CommandOutcome::default())
    }

    /// `CommitInteraction`: one history step with the last preview.
    pub(super) fn commit_interaction(&mut self, id: u32) -> Result<CommandOutcome, EngineError> {
        if let Some(tx) = self
            .take_active(id)?
            .interaction
            .commit(&mut self.history, self.selection.clone())
        {
            self.observers.notify(&tx);
        }
        Ok(CommandOutcome::default())
    }

    /// `CancelInteraction`: reverts the preview; records nothing.
    pub(super) fn cancel_interaction(&mut self, id: u32) -> Result<CommandOutcome, EngineError> {
        let active = self.take_active(id)?;
        if let Some(doc) = self.document.as_mut() {
            let changes = active.cancel(doc, &mut self.ids);
            self.render_changes(&changes);
        }
        Ok(CommandOutcome::default())
    }

    /// The active interaction if it is `id`, removed from the session.
    fn take_active(&mut self, id: u32) -> Result<Active, EngineError> {
        match self.interaction.take() {
            Some(active) if active.id == id => Ok(active),
            other => {
                self.interaction = other;
                Err(no_interaction())
            }
        }
    }
}
