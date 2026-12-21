//! UI-driven interactions through the session (SPEC-ENG-003 section 5,
//! "Interactions"; section 7, the interaction commands).
//!
//! At most one interaction is active. Its previews replace each other on top
//! of the state at begin; committing records one history step, cancelling
//! restores the state at begin. Any document-changing command, `Undo`, `Redo`
//! or `BeginInteraction` first commits the active interaction; `Select` and
//! queries do not.
//!
//! The interaction belongs either to a client, which names it by an ID of its
//! choosing, or to the tool driving a gesture (SPEC-EDT-003 FR-16), which acts
//! through its `ToolContext`.

use chromavel_core::{Interaction, NodeId, PropPatch, Transaction, TransactionId};

use super::errors::{no_document, op_error};
use super::{CommandKind, ResolveContext, Session};
use crate::protocol::{Command, CommandOutcome, EngineError, Severity, codes};

/// Who began the active interaction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Owner {
    /// A client, with the ID it chose.
    Client(u32),
    /// The tool driving the current gesture.
    Tool,
    /// The text editor's open burst (SPEC-TYP-002 FR-21).
    TextEdit,
}

/// The active interaction and its owner.
#[derive(Debug)]
pub(super) struct Active {
    owner: Owner,
    interaction: Interaction<Vec<NodeId>>,
    /// The targets and parameter of the last `SetParam` previewed in it,
    /// whose style is remembered if it commits (SPEC-EDT-006 FR-33).
    param: Option<(Option<Vec<NodeId>>, String)>,
}

impl Active {
    /// Re-evaluates the preview over a remote transaction (SPEC-COL-001
    /// FR-12): see [`Interaction::rebase`].
    pub(super) fn rebase<R>(
        &mut self,
        doc: &mut chromavel_core::Document,
        ids: &mut dyn chromavel_core::IdGenerator,
        apply: impl FnOnce(&mut chromavel_core::Document, &mut dyn chromavel_core::IdGenerator) -> R,
    ) -> (R, chromavel_core::ChangeSet, bool) {
        let (result, changes, rebased) = self.interaction.rebase(doc, ids, apply);
        (result, changes, rebased.is_ok())
    }

    /// Whether the tool driving the gesture owns it.
    pub(super) fn tool_owned(&self) -> bool {
        self.owner == Owner::Tool
    }

    /// Who owns it.
    pub(super) fn owner(&self) -> Owner {
        self.owner
    }

    /// Hands it to another owner: a creation becomes the text editor's burst
    /// (SPEC-TYP-002 FR-22).
    pub(super) fn set_owner(&mut self, owner: Owner) {
        self.owner = owner;
    }

    /// The selection when it began.
    pub(super) fn selection_before(&self) -> &[NodeId] {
        self.interaction.selection_before()
    }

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
        if let Some(active) = self.interaction.take() {
            self.commit(active);
        }
    }

    /// Commits `active` as one history step, if it changed anything, and
    /// remembers the style its parameter edit gave (SPEC-EDT-006 FR-33).
    fn commit(&mut self, active: Active) {
        let Active {
            interaction, param, ..
        } = active;
        if let Some(tx) = interaction.commit(&mut self.history, self.selection.clone()) {
            self.mark_committed();
            self.observers.notify(&tx);
            if let Some((ids, param)) = param {
                self.remember_styles(ids.as_deref(), &param);
            }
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
            owner: Owner::Client(id),
            interaction: Interaction::begin(self.selection.clone()),
            param: None,
        });
        Ok(CommandOutcome::default())
    }

    /// A tool begins its interaction: commits the active one first. Fails
    /// without a document and in read-only sessions.
    pub(super) fn begin_tool_interaction(&mut self) -> Result<(), EngineError> {
        self.begin_owned_interaction(Owner::Tool)
    }

    /// Begins an interaction owned by a tool or the text editor.
    pub(super) fn begin_owned_interaction(&mut self, owner: Owner) -> Result<(), EngineError> {
        if self.document.is_none() {
            return Err(no_document());
        }
        if self.config.read_only {
            return Err(super::errors::read_only());
        }
        self.commit_active();
        self.interaction = Some(Active {
            owner,
            interaction: Interaction::begin(self.selection.clone()),
            param: None,
        });
        Ok(())
    }

    /// Replaces the preview of the tool's interaction with `ops`.
    pub(super) fn preview_tool_interaction(
        &mut self,
        ops: Vec<chromavel_core::Op>,
        label: chromavel_core::Label,
    ) -> Result<(), EngineError> {
        self.preview_owned_interaction(Owner::Tool, ops, label)
    }

    /// Replaces the preview of the interaction `owner` owns with `ops`.
    pub(super) fn preview_owned_interaction(
        &mut self,
        owner: Owner,
        ops: Vec<chromavel_core::Op>,
        label: chromavel_core::Label,
    ) -> Result<(), EngineError> {
        let active = self
            .interaction
            .as_mut()
            .filter(|active| active.owner == owner)
            .ok_or_else(no_interaction)?;
        let doc = self.document.as_mut().ok_or_else(no_document)?;
        let tx = Transaction {
            id: TransactionId::generate(&mut self.ids),
            origin: chromavel_core::Origin {
                actor: self.actor,
                session: self.id,
                kind: chromavel_core::OriginKind::User,
            },
            base_revision: doc.revision(),
            ops,
            label,
            undoable: true,
        };
        let changes = active
            .interaction
            .update(doc, tx, &mut self.ids)
            .map_err(|error| op_error(&error))?;
        self.render_changes(&changes);
        Ok(())
    }

    /// Whether the active interaction is a tool's.
    pub(super) fn tool_interaction_active(&self) -> bool {
        self.interaction
            .as_ref()
            .is_some_and(|active| active.owner == Owner::Tool)
    }

    /// Commits the tool's interaction, if it is active: one history step.
    pub(super) fn commit_tool_interaction(&mut self) {
        if self.tool_interaction_active() {
            self.commit_active();
        }
    }

    /// Reverts the tool's interaction, if it is active; records nothing
    /// (SPEC-EDT-003 FR-17).
    pub(super) fn cancel_tool_interaction(&mut self) {
        if !self.tool_interaction_active() {
            return;
        }
        if let (Some(active), Some(doc)) = (self.interaction.take(), self.document.as_mut()) {
            let changes = active.cancel(doc, &mut self.ids);
            self.render_changes(&changes);
        }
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
        let page = self.active_page();
        let active = self
            .interaction
            .as_mut()
            .filter(|active| active.owner == Owner::Client(id))
            .ok_or_else(no_interaction)?;
        let doc = self.document.as_mut().ok_or_else(no_document)?;
        let page = page.ok_or_else(no_document)?;
        let resolver = self
            .registry
            .get(CommandKind::SetProps)
            .ok_or_else(super::errors::unknown)?;
        let text = self.typesetter.extents(doc);
        let resolution = resolver.resolve(
            &mut ResolveContext {
                document: doc,
                page,
                selection: &self.selection,
                ids: &mut self.ids,
                text: &text,
                params: &self.params,
                adjustments: &self.adjustments,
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

    /// `SetParam` with `interaction` (SPEC-EDT-006 section 7): replaces the
    /// preview of that client interaction with the parameter's ops, resolved
    /// against the state at begin. On failure the previous preview stays
    /// applied.
    pub(super) fn preview_param(
        &mut self,
        id: u32,
        ids: Option<&[NodeId]>,
        param: &str,
        value: &crate::protocol::ParamValue,
    ) -> Result<CommandOutcome, EngineError> {
        self.preview(id, |cx| cx.params.resolve(cx, ids, param, value, true))?;
        if let Some(active) = self.interaction.as_mut() {
            active.param = Some((ids.map(<[NodeId]>::to_vec), param.to_owned()));
        }
        Ok(CommandOutcome::default())
    }

    /// `SetAdjustmentParams` with `interaction` (SPEC-IMG-001 FR-13): as
    /// [`Self::preview_param`].
    pub(super) fn preview_adjustment(
        &mut self,
        id: u32,
        ids: Option<&[NodeId]>,
        at: &crate::protocol::AdjustmentRef,
        values: &std::collections::BTreeMap<String, crate::protocol::ParamValue>,
    ) -> Result<CommandOutcome, EngineError> {
        self.preview(id, |cx| super::adjust::resolve_params(cx, ids, at, values))?;
        Ok(CommandOutcome::default())
    }

    /// Replaces the preview of client interaction `id` with the ops `resolve`
    /// gives, resolved against the state at begin. On failure the previous
    /// preview stays applied.
    fn preview(
        &mut self,
        id: u32,
        resolve: impl FnOnce(&ResolveContext<'_>) -> Result<super::registry::Resolution, EngineError>,
    ) -> Result<(), EngineError> {
        let page = self.active_page();
        let active = self
            .interaction
            .as_mut()
            .filter(|active| active.owner == Owner::Client(id))
            .ok_or_else(no_interaction)?;
        let doc = self.document.as_mut().ok_or_else(no_document)?;
        let page = page.ok_or_else(no_document)?;
        let (selection, typesetter, params, adjustments) = (
            &self.selection,
            &self.typesetter,
            &self.params,
            &self.adjustments,
        );
        // The preview is reverted while the command resolves, then put back.
        // Reapplying cannot fail on the document it was reverted from.
        let (resolution, changes, _) = active.rebase(doc, &mut self.ids, |doc, generator| {
            let text = typesetter.extents(doc);
            resolve(&ResolveContext {
                document: doc,
                page,
                selection,
                ids: generator,
                text: &text,
                params,
                adjustments,
            })
        });
        self.render_changes(&changes);
        let resolution = resolution?;
        let doc = self.document.as_mut().ok_or_else(no_document)?;
        let active = self.interaction.as_mut().ok_or_else(no_interaction)?;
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
        Ok(())
    }

    /// `CommitInteraction`: one history step with the last preview.
    pub(super) fn commit_interaction(&mut self, id: u32) -> Result<CommandOutcome, EngineError> {
        let active = self.take_active(id)?;
        self.commit(active);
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
            Some(active) if active.owner == Owner::Client(id) => Ok(active),
            other => {
                self.interaction = other;
                Err(no_interaction())
            }
        }
    }
}
