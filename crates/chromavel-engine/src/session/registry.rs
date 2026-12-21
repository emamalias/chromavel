//! The command registry (SPEC-ENG-003 section 5, "Registries").
//!
//! Each document-changing command has a [`CommandResolver`]: a pure function
//! from the document, the selection and the command to a [`Resolution`]. The
//! session looks the resolver up by [`CommandKind`] and applies what it
//! returns, so a feature adds a command by registering a resolver.

use std::collections::BTreeMap;

use chromavel_core::{Document, IdGenerator, Label, NodeId, Op, PageId, TextExtents};

use crate::protocol::{Command, EngineError, Severity, codes};

/// The commands a resolver can be registered for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CommandKind {
    /// `InsertNode`.
    InsertNode,
    /// `DeleteNodes`.
    DeleteNodes,
    /// `SetProps`.
    SetProps,
    /// `Reorder`.
    Reorder,
    /// `Group`.
    Group,
    /// `Ungroup`.
    Ungroup,
    /// `Duplicate`.
    Duplicate,
    /// `EditText`.
    EditText,
    /// `MoveBy`.
    MoveBy,
    /// `ResizeTo`.
    ResizeTo,
    /// `ResizeBy`.
    ResizeBy,
    /// `RotateBy`.
    RotateBy,
    /// `Flip`.
    Flip,
    /// `SetTransform`.
    SetTransform,
    /// `SetParam` without `interaction` (SPEC-EDT-006).
    SetParam,
    /// `Align` (SPEC-EDT-007).
    Align,
    /// `Distribute` (SPEC-EDT-007).
    Distribute,
    /// `SetDocumentName` (SPEC-EDT-009).
    SetDocumentName,
    /// `AddAdjustment` (SPEC-IMG-001).
    AddAdjustment,
    /// `RemoveAdjustment` (SPEC-IMG-001).
    RemoveAdjustment,
    /// `ReorderAdjustment` (SPEC-IMG-001).
    ReorderAdjustment,
    /// `SetAdjustmentParams` without `interaction` (SPEC-IMG-001).
    SetAdjustmentParams,
    /// `SetAdjustmentEnabled` (SPEC-IMG-001).
    SetAdjustmentEnabled,
    /// `ResetAdjustments` (SPEC-IMG-001).
    ResetAdjustments,
    /// `AddGuide` (SPEC-EDT-011).
    AddGuide,
    /// `SetGuide` (SPEC-EDT-011).
    SetGuide,
    /// `RemoveGuides` (SPEC-EDT-011).
    RemoveGuides,
    /// `ClearGuides` (SPEC-EDT-011).
    ClearGuides,
    /// `AddPage` (SPEC-EDT-012).
    AddPage,
    /// `DuplicatePage` (SPEC-EDT-012).
    DuplicatePage,
    /// `RenamePage` (SPEC-EDT-012).
    RenamePage,
    /// `DeletePage` (SPEC-EDT-012).
    DeletePage,
    /// `ReorderPage` (SPEC-EDT-012).
    ReorderPage,
    /// `AddArtboard` (SPEC-EDT-012).
    AddArtboard,
}

impl CommandKind {
    /// The kind of `command`, if it is one a resolver handles.
    #[must_use]
    pub fn of(command: &Command) -> Option<Self> {
        match command {
            Command::InsertNode { .. } => Some(Self::InsertNode),
            Command::DeleteNodes { .. } => Some(Self::DeleteNodes),
            Command::SetProps { .. } => Some(Self::SetProps),
            Command::Reorder { .. } => Some(Self::Reorder),
            Command::Group { .. } => Some(Self::Group),
            Command::Ungroup { .. } => Some(Self::Ungroup),
            Command::Duplicate { .. } => Some(Self::Duplicate),
            Command::EditText { .. } => Some(Self::EditText),
            Command::MoveBy { .. } => Some(Self::MoveBy),
            Command::ResizeTo { .. } => Some(Self::ResizeTo),
            Command::ResizeBy { .. } => Some(Self::ResizeBy),
            Command::RotateBy { .. } => Some(Self::RotateBy),
            Command::Flip { .. } => Some(Self::Flip),
            Command::SetTransform { .. } => Some(Self::SetTransform),
            Command::SetParam { .. } => Some(Self::SetParam),
            Command::Align { .. } => Some(Self::Align),
            Command::Distribute { .. } => Some(Self::Distribute),
            Command::SetDocumentName { .. } => Some(Self::SetDocumentName),
            Command::AddAdjustment { .. } => Some(Self::AddAdjustment),
            Command::RemoveAdjustment { .. } => Some(Self::RemoveAdjustment),
            Command::ReorderAdjustment { .. } => Some(Self::ReorderAdjustment),
            Command::SetAdjustmentParams { .. } => Some(Self::SetAdjustmentParams),
            Command::SetAdjustmentEnabled { .. } => Some(Self::SetAdjustmentEnabled),
            Command::ResetAdjustments { .. } => Some(Self::ResetAdjustments),
            Command::AddGuide { .. } => Some(Self::AddGuide),
            Command::SetGuide { .. } => Some(Self::SetGuide),
            Command::RemoveGuides { .. } => Some(Self::RemoveGuides),
            Command::ClearGuides => Some(Self::ClearGuides),
            Command::AddPage { .. } => Some(Self::AddPage),
            Command::DuplicatePage { .. } => Some(Self::DuplicatePage),
            Command::RenamePage { .. } => Some(Self::RenamePage),
            Command::DeletePage { .. } => Some(Self::DeletePage),
            Command::ReorderPage { .. } => Some(Self::ReorderPage),
            Command::AddArtboard { .. } => Some(Self::AddArtboard),
            _ => None,
        }
    }
}

/// What a resolver has to work with.
pub struct ResolveContext<'a> {
    /// The document, as it is before the command.
    pub document: &'a Document,
    /// The active page (SPEC-EDT-012 FR-1).
    pub page: PageId,
    /// The selection, in back-to-front document order.
    pub selection: &'a [NodeId],
    /// Source of IDs for nodes the command creates.
    pub ids: &'a mut dyn IdGenerator,
    /// The laid-out size of text nodes, for their boxes (SPEC-EDT-002).
    pub text: &'a dyn TextExtents,
    /// The parameter sets (SPEC-EDT-006).
    pub params: &'a super::params::ParamRegistry,
    /// The adjustment definitions (SPEC-IMG-001).
    pub adjustments: &'a chromavel_render::adjust::AdjustmentRegistry,
}

/// What a command does: the ops of its transaction and what follows from it.
#[derive(Debug, Clone, PartialEq)]
pub struct Resolution {
    /// The ops, applied in order as one strict transaction. Empty when the
    /// command changes nothing.
    pub ops: Vec<Op>,
    /// The name of the undo step.
    pub label: Label,
    /// The selection after the command; `None` keeps it.
    pub selection: Option<Vec<NodeId>>,
    /// Nodes the command creates, in back-to-front document order; those of
    /// `Duplicate` in the order of their originals.
    pub created: Vec<NodeId>,
}

/// Turns one kind of command into a [`Resolution`]. It never changes the
/// document (SPEC-ENG-003 section 5).
pub trait CommandResolver {
    /// Resolves `command`, which is of the kind the resolver is registered for.
    ///
    /// # Errors
    ///
    /// The command's [`EngineError`] when it cannot apply.
    fn resolve(
        &self,
        cx: &mut ResolveContext<'_>,
        command: &Command,
    ) -> Result<Resolution, EngineError>;
}

/// The resolvers of a session, by command kind.
#[derive(Default)]
pub struct Registry {
    resolvers: BTreeMap<CommandKind, Box<dyn CommandResolver>>,
}

impl std::fmt::Debug for Registry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_set().entries(self.resolvers.keys()).finish()
    }
}

impl Registry {
    /// Registers `resolver` for `kind`, replacing any earlier one.
    pub fn register(&mut self, kind: CommandKind, resolver: Box<dyn CommandResolver>) {
        self.resolvers.insert(kind, resolver);
    }

    /// The resolver for `kind`.
    #[must_use]
    pub fn get(&self, kind: CommandKind) -> Option<&dyn CommandResolver> {
        self.resolvers.get(&kind).map(AsRef::as_ref)
    }
}

/// The error of a resolver given a command of another kind; a bug in
/// registration.
pub(crate) fn wrong_command() -> EngineError {
    EngineError::new(codes::UNKNOWN_COMMAND, Severity::Error)
        .with_debug("resolver got another command")
}
