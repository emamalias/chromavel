//! The session: one engine instance editing one document (SPEC-ENG-003
//! section 5, "Session (M2.3)").
//!
//! A [`Session`] owns the document and answers commands and queries. Hosts
//! reach it through the [`crate::protocol::Bridge`], which creates it on
//! `init`, or call it directly in-process (TR-5).

mod adjust;
pub mod arrange;
pub mod artboards;
#[cfg(feature = "test-hooks")]
mod capture;
pub mod clipboard;
pub mod creation;
mod errors;
mod export;
mod files;
mod fonts;
mod gestures;
mod grid;
mod guides;
mod host;
mod imports;
mod interactions;
mod naming;
mod pages;
pub mod params;
mod registry;
mod remote;
mod rendering;
mod resolvers;
mod rulers;
pub mod selection;
pub mod snap;
mod structure;
mod text_edit;
pub mod tools;
pub mod transform;
mod transform_commands;
mod view_models;
mod view_options;
pub mod viewport;

use std::collections::BTreeSet;

use chromavel_render::adjust::AdjustmentRegistry;
use chromavel_render::chromavel_text::Typesetter;

use chromavel_core::{
    ActorId, ApplyMode, ArtboardData, Document, History, HistoryError, Label, Node, NodeId,
    NodeKind, Op, Origin, OriginKind, Paint, ParentRef, Selections, SessionId, Size, Transaction,
    TransactionId,
};

#[cfg(feature = "test-hooks")]
pub use capture::Capture;
pub use export::ExportStep;
pub use files::format_error;
pub use host::{Host, SequentialHost};
pub use params::{ParamContext, ParamRead, ParamRegistry, ParamSet};
pub use registry::{CommandKind, CommandResolver, Registry, Resolution, ResolveContext};
pub use remote::TransactionObserver;
pub use resolvers::LABELS;
pub(crate) use resolvers::document_name;
pub use tools::{HandTool, SelectTool, Tool, ToolContext, ToolInput, ToolView, Trigger};

use self::errors::{no_document, op_error, read_only, unknown};
use self::host::HostIds;
use crate::protocol::{
    Command, CommandOutcome, EngineError, EngineEvent, EngineInfo, Query, QueryResult, SelectMode,
    SessionConfig, Severity,
};

/// One engine session.
#[derive(Debug)]
pub struct Session {
    config: SessionConfig,
    ids: HostIds,
    actor: ActorId,
    id: SessionId,
    document: Option<Document>,
    history: History<Vec<NodeId>>,
    /// In back-to-front document order; every ID exists.
    selection: Vec<NodeId>,
    registry: Registry,
    /// The parameter sets of the properties panel (SPEC-EDT-006).
    params: ParamRegistry,
    /// The output formats (SPEC-EXP-001 FR-14).
    exporters: crate::exporters::ExporterRegistry,
    /// The limits of an export (SPEC-EXP-001 FR-15, FR-22).
    export_limits: crate::exporters::ExportLimits,
    /// The running export task (SPEC-EXP-001 FR-19: at most one).
    export: Option<Box<export::ExportTask>>,
    /// A size above which the export's buffer is refused, as an allocator
    /// would refuse it; set by tests only (T-16).
    export_reserve_limit: Option<usize>,
    view_models: view_models::ViewModels,
    interaction: Option<interactions::Active>,
    /// Events not yet drained, in order.
    events: Vec<EngineEvent>,
    observers: remote::Observers,
    renderer: rendering::Attached,
    /// The view of the canvas (SPEC-EDT-001).
    navigation: viewport::Navigation,
    /// The active page and the viewport of each page (SPEC-EDT-012 FR-1, FR-8).
    pages: pages::Pages,
    /// The tools and the input pipeline (SPEC-EDT-003).
    tools: tools::Tools,
    /// The text node being edited (SPEC-TYP-002).
    text_edit: Option<text_edit::TextEdit>,
    /// The creation tools' last-used styles (SPEC-EDT-006 FR-33 – FR-35).
    styles: creation::Styles,
    imports: imports::Imports,
    /// Fonts and text layouts (SPEC-TYP-001 section 5).
    typesetter: Typesetter,
    /// The adjustment definitions, lent to the renderer (SPEC-IMG-001, ADR-027).
    adjustments: AdjustmentRegistry,
    /// The file format version the document was read from; the current one
    /// for a new document (SPEC-ENG-004).
    format_version: u32,
    /// The fragment pasted last and its number of `Auto` pastes
    /// (SPEC-EDT-008 FR-20): editor state, not undoable.
    pasted: Option<(u128, u32)>,
    /// Fragments copied so far, for their IDs (SPEC-EDT-008 section 6).
    copies: std::cell::Cell<u64>,
    /// What `DocumentDirty` compares against (SPEC-EDT-009 FR-12).
    dirty: Dirty,
    /// Whether `adjust.shader_failed` was sent (SPEC-IMG-001 FR-18): once per
    /// session.
    shader_failed_sent: bool,
    /// The image nodes drawn without their adjustments while the compare
    /// control is held (SPEC-IMG-001 FR-22): editor state, not saved.
    compare: BTreeSet<NodeId>,
    /// The view options (SPEC-EDT-011 FR-1): editor state, kept across
    /// documents.
    view_options: crate::protocol::ViewOptions,
    /// The guide drag in progress (SPEC-EDT-011 FR-26 – FR-29).
    guide_drag: Option<guides::GuideDrag>,
}

/// The document's revision at the last `DocumentDirty` or document open,
/// and whether an interaction was committed since: a commit records the
/// preview as a step without changing the content's revision.
#[derive(Debug, Default)]
struct Dirty {
    revision: Option<chromavel_core::Revision>,
    committed: bool,
}

/// The built-in adjustments, and with `test-hooks` the test adjustment
/// (SPEC-IMG-001 FR-16).
fn builtin_adjustments() -> AdjustmentRegistry {
    #[allow(unused_mut, reason = "changed with test-hooks")]
    let mut registry = chromavel_render::adjust::builtin();
    #[cfg(feature = "test-hooks")]
    {
        // The test adjustment is coherent; a refusal would be a bug caught by its tests.
        let _ = registry.register(std::sync::Arc::new(
            chromavel_render::adjust::testing::Invert,
        ));
    }
    registry
}

impl Session {
    /// A session with no document. Its own ID and the local actor's are drawn
    /// from the host's random source; the actor becomes the signed-in user in
    /// Phase 6.
    #[must_use]
    pub fn new(config: SessionConfig, host: Box<dyn Host>) -> Self {
        let mut ids = HostIds(host);
        let actor = ActorId::generate(&mut ids);
        let id = SessionId::generate(&mut ids);
        let mut registry = Registry::default();
        resolvers::register_builtin(&mut registry);
        let mut params = ParamRegistry::default();
        params::register_builtin(&mut params);
        let adjustments = builtin_adjustments();
        for def in adjustments.iter() {
            // Adjustment IDs never collide with the built-in sets' namespace.
            let _ = params.register(Box::new(adjust::AdjustmentSet::new(def.clone())));
        }
        let mut tools = tools::Tools::default();
        tools::register_builtin(&mut tools);
        Self {
            config,
            ids,
            actor,
            id,
            document: None,
            history: History::new(),
            selection: Vec::new(),
            registry,
            params,
            exporters: crate::exporters::builtin(),
            export_limits: crate::exporters::ExportLimits::default(),
            export: None,
            export_reserve_limit: None,
            view_models: view_models::ViewModels::new(tools.state()),
            interaction: None,
            events: Vec::new(),
            observers: remote::Observers::default(),
            renderer: rendering::Attached::default(),
            navigation: viewport::Navigation::default(),
            pages: pages::Pages::default(),
            tools,
            text_edit: None,
            styles: creation::Styles::default(),
            imports: imports::Imports::default(),
            typesetter: Typesetter::default(),
            adjustments,
            format_version: chromavel_io::FORMAT_VERSION,
            pasted: None,
            copies: std::cell::Cell::new(0),
            dirty: Dirty::default(),
            shader_failed_sent: false,
            compare: BTreeSet::new(),
            view_options: crate::protocol::ViewOptions::default(),
            guide_drag: None,
        }
    }

    /// The fonts and text layouts the session's bounds and the renderer use
    /// (SPEC-TYP-001 section 5).
    #[must_use]
    pub fn typesetter(&self) -> &Typesetter {
        &self.typesetter
    }

    /// The adjustment definitions (SPEC-IMG-001, ADR-027).
    #[must_use]
    pub fn adjustments(&self) -> &AdjustmentRegistry {
        &self.adjustments
    }

    /// Registers an adjustment definition after the others (SPEC-IMG-001 section 7).
    ///
    /// # Errors
    ///
    /// `adjust.duplicate` for an ID already registered or a definition the registry
    /// refuses; the cause is the debug detail.
    pub fn register_adjustment(
        &mut self,
        def: std::sync::Arc<dyn chromavel_render::adjust::AdjustmentDef>,
    ) -> Result<(), EngineError> {
        let duplicate = |debug: String| {
            EngineError::new(
                crate::protocol::codes::ADJUST_DUPLICATE,
                crate::protocol::Severity::Error,
            )
            .with_debug(debug)
        };
        self.adjustments
            .register(def.clone())
            .map_err(|error| duplicate(error.to_string()))?;
        // Its parameter set (FR-17); the registry has refused duplicate IDs.
        self.params
            .register(Box::new(adjust::AdjustmentSet::new(def)))
            .map_err(|error| duplicate(error.debug.unwrap_or_default()))?;
        self.publish(false);
        // Content keys follow the registry, as they follow the fonts.
        self.fonts_changed();
        Ok(())
    }

    /// Registers an exporter after the built-in ones (SPEC-EXP-001 FR-14).
    ///
    /// # Errors
    ///
    /// `param.duplicate` when an exporter of its ID is registered.
    pub fn register_exporter(
        &mut self,
        exporter: Box<dyn crate::exporters::Exporter>,
    ) -> Result<(), EngineError> {
        self.exporters.register(exporter)
    }

    /// The session's exporters.
    #[must_use]
    pub fn exporters(&self) -> &crate::exporters::ExporterRegistry {
        &self.exporters
    }

    /// Replaces the limits of an export; tests make them small (SPEC-EXP-001
    /// section 6).
    pub fn set_export_limits(&mut self, limits: crate::exporters::ExportLimits) {
        self.export_limits = limits;
    }

    /// Registers a parameter set after the others (SPEC-EDT-006 FR-6); before
    /// the first document, as tools are.
    ///
    /// # Errors
    ///
    /// `param.duplicate` when its ID or a parameter ID is already registered.
    pub fn register_param_set(&mut self, set: Box<dyn ParamSet>) -> Result<(), EngineError> {
        self.params.register(set)?;
        self.publish(false);
        Ok(())
    }

    /// The settings the session was started with.
    #[must_use]
    pub fn config(&self) -> &SessionConfig {
        &self.config
    }

    /// The document, if one is open.
    #[must_use]
    pub fn document(&self) -> Option<&Document> {
        self.document.as_ref()
    }

    /// The selected nodes, in back-to-front document order.
    #[must_use]
    pub fn selection(&self) -> &[NodeId] {
        &self.selection
    }

    /// Undo and redo state.
    #[must_use]
    pub fn history(&self) -> &History<Vec<NodeId>> {
        &self.history
    }

    /// Executes a command.
    ///
    /// # Errors
    ///
    /// The command's [`EngineError`]; a failed command changes nothing.
    /// A command answered later (`ImportImage`, `Paste`, `Export`) fails with
    /// `session.deferred_command`; pass it to [`Self::submit`].
    pub fn dispatch(&mut self, command: Command) -> Result<CommandOutcome, EngineError> {
        if matches!(
            command,
            Command::ImportImage { .. } | Command::Paste { .. } | Command::Export { .. }
        ) {
            return Err(EngineError::new(
                crate::protocol::codes::DEFERRED_COMMAND,
                Severity::Error,
            ));
        }
        let reset = matches!(
            command,
            Command::NewDocument { .. } | Command::LoadDocument { .. }
        );
        if self.config.read_only && changes_document(&command) {
            // Nothing runs, so nothing is published.
            return Err(read_only());
        }
        // Committing the active interaction first is a step of its own: it
        // stays committed if the command then fails, and its history patch
        // is sent either way.
        if !matches!(
            command,
            Command::NewDocument { .. }
                | Command::LoadDocument { .. }
                | Command::Select { .. }
                | Command::SelectAll
                | Command::UpdateInteraction { .. }
                | Command::CommitInteraction { .. }
                | Command::CancelInteraction { .. }
                | Command::SetCanvasSize { .. }
                | Command::ZoomBy { .. }
                | Command::ZoomTo { .. }
                | Command::ZoomStep { .. }
                | Command::ZoomToFit { .. }
                | Command::PanBy { .. }
                | Command::SetPasteboard { .. }
                | Command::SetTool { .. }
                | Command::SetToolLock { .. }
                | Command::SetComparePreview { .. }
                | Command::SetViewOptions { .. }
                | Command::SetActivePage { .. }
                | Command::GoToArtboard { .. }
                | Command::CancelTask { .. }
                | Command::BeginTextEdit { .. }
                | Command::EndTextEdit
                | Command::SetParam {
                    interaction: Some(_),
                    ..
                }
                | Command::SetAdjustmentParams {
                    interaction: Some(_),
                    ..
                }
                | Command::Unregistered
        ) {
            // A gesture in progress ends with its interaction (SPEC-EDT-003 FR-18).
            self.interrupt_gesture();
            self.commit_active();
        }
        if reset {
            // The interaction is discarded with the old document.
            self.interrupt_gesture();
        }
        let result = self.execute(command);
        if reset && result.is_ok() {
            self.document_opened();
        }
        self.publish(reset && result.is_ok());
        result
    }

    /// Events queued since the last call, in order: the view-model patches of
    /// each successful command (FR-4).
    pub fn drain_events(&mut self) -> Vec<EngineEvent> {
        std::mem::take(&mut self.events)
    }

    /// Queues a patch for each view model that changed; with `reset`, a full
    /// state of every model.
    pub(super) fn publish(&mut self, reset: bool) {
        self.sync_text_edit();
        if let Some(document) = &self.document {
            self.typesetter.retain(document);
        }
        self.navigation.document_changed();
        self.request_fonts();
        let sources = view_models::Sources {
            document: self.document.as_ref(),
            page: self.active_page(),
            selection: &self.selection,
            history: self.history.state(),
            read_only: self.config.read_only,
            missing_assets: &self.imports.missing,
            text: &self.typesetter,
            format_version: self.format_version,
            viewport: self.navigation.view().state(),
            tool: self.tool_state(),
            params: &self.params,
            adjustments: &self.adjustments,
            view: *self.navigation.view(),
            view_options: &self.view_options,
            dpi: self.dpi(),
        };
        let events = self.view_models.update(&sources, reset);
        self.events.extend(events);
        self.mark_dirty(reset);
        self.refresh_overlay();
    }

    /// Notes that an interaction was committed as a history step (FR-12).
    pub(super) fn mark_committed(&mut self) {
        self.dirty.committed = true;
    }

    /// Queues `DocumentDirty` when the content changed since the last one
    /// (FR-12); a newly opened document is the new baseline.
    fn mark_dirty(&mut self, reset: bool) {
        let revision = self.document.as_ref().map(Document::revision);
        let committed = std::mem::take(&mut self.dirty.committed);
        if reset || revision.is_none() {
            self.dirty.revision = revision;
            return;
        }
        if revision != self.dirty.revision || committed {
            self.dirty.revision = revision;
            if let Some(revision) = revision {
                self.events.push(EngineEvent::DocumentDirty {
                    revision: revision.0.to_string(),
                });
            }
        }
    }

    fn execute(&mut self, command: Command) -> Result<CommandOutcome, EngineError> {
        match command {
            Command::NewDocument {
                name,
                page_name,
                artboard_name,
                artboard_size: [width, height],
                background,
            } => self.new_document(
                name,
                page_name,
                &artboard_name,
                Size::new(width, height),
                background,
            ),
            Command::Select { ids, mode } => self.select(&ids, mode),
            Command::SelectAll => {
                self.select_all();
                Ok(CommandOutcome::default())
            }
            Command::BeginInteraction { interaction } => self.begin_interaction(interaction),
            Command::UpdateInteraction {
                interaction,
                ids,
                patch,
            } => self.update_interaction(interaction, ids, patch),
            Command::CommitInteraction { interaction } => self.commit_interaction(interaction),
            Command::CancelInteraction { interaction } => self.cancel_interaction(interaction),
            Command::SetParam {
                ids,
                param,
                value,
                interaction: Some(interaction),
            } => self.preview_param(interaction, ids.as_deref(), &param, &value),
            Command::SetAdjustmentParams {
                ids,
                at,
                params,
                interaction: Some(interaction),
            } => self.preview_adjustment(interaction, ids.as_deref(), &at, &params),
            Command::RegisterFont { bytes } => self.register_font(bytes),
            Command::LoadDocument {
                bytes,
                format_version,
            } => self.load_document(&bytes, format_version),
            Command::SetCanvasSize {
                size,
                device_pixel_ratio,
                pixel_size,
            } => self.set_canvas_size(size, device_pixel_ratio, pixel_size),
            Command::ZoomBy { factor, anchor } => self.zoom_by(factor, anchor),
            Command::ZoomTo { zoom, anchor } => self.zoom_to(zoom, anchor),
            Command::ZoomStep { direction, anchor } => self.zoom_step(direction, anchor),
            Command::ZoomToFit { target } => self.zoom_to_fit(target),
            Command::PanBy { delta } => self.pan_command(delta),
            Command::SetPasteboard { color } => Ok(self.set_pasteboard(color)),
            Command::SetTool { tool } => self.set_tool(&tool).map(|()| CommandOutcome::default()),
            Command::SetToolLock { locked } => {
                self.tools.locked = locked;
                Ok(CommandOutcome::default())
            }
            Command::SetComparePreview { ids, show_original } => self
                .set_compare_preview(ids.as_deref(), show_original)
                .map(|()| CommandOutcome::default()),
            Command::BeginTextEdit { id, range } => self.begin_text_edit_command(id, range),
            Command::EndTextEdit => {
                self.end_text_edit();
                Ok(CommandOutcome::default())
            }
            Command::CancelTask { task } => Ok(self.cancel_task(task)),
            Command::SetViewOptions { options } => self.set_view_options(&options),
            Command::SetActivePage { page } => self.set_active_page(page),
            Command::AddPage { .. } | Command::DuplicatePage { .. } => self.insert_page(&command),
            Command::AddArtboard { .. } => self.add_artboard(&command),
            Command::GoToArtboard { direction } => self.go_to_artboard(direction),
            Command::AddGuide { axis, position } => {
                let position = position.unwrap_or_else(|| {
                    guides::default_position(
                        self.navigation.view(),
                        axis,
                        self.view_options.unit,
                        self.dpi(),
                    )
                });
                let outcome = self.resolve(&Command::AddGuide {
                    axis,
                    position: Some(position),
                })?;
                // An added guide is shown (FR-21).
                self.view_options.guides = true;
                Ok(outcome)
            }
            Command::Undo => self.step(true),
            Command::Redo => self.step(false),
            Command::Unregistered => Err(unknown()),
            Command::SetParam {
                ref ids,
                ref param,
                interaction: None,
                ..
            } => {
                let resolution = self.resolution(&command)?;
                let recorded = !resolution.ops.is_empty();
                let outcome = resolvers::outcome(&resolution);
                self.commit_user(resolution.ops, resolution.label, resolution.selection)?;
                if recorded {
                    self.remember_styles(ids.as_deref(), param);
                }
                Ok(outcome)
            }
            command => self.resolve(&command),
        }
    }

    /// SPEC-EDT-006 FR-33: after a recorded `SetParam` of `param` on `ids`
    /// (default: the selection), remembers the style of its targets.
    pub(super) fn remember_styles(&mut self, ids: Option<&[NodeId]>, param: &str) {
        let Some((doc, page)) = self.document.as_ref().zip(self.active_page()) else {
            return;
        };
        let text = self.typesetter.extents(doc);
        let targets = self.params.style_targets(
            &ResolveContext {
                document: doc,
                page,
                selection: &self.selection,
                ids: &mut self.ids,
                text: &text,
                params: &self.params,
                adjustments: &self.adjustments,
            },
            ids,
            param,
        );
        self.styles.remember(doc, &targets);
    }

    /// A registered command: resolves it, then applies its ops as one strict,
    /// undoable user transaction. A command that resolves to no ops succeeds
    /// without a transaction.
    fn resolve(&mut self, command: &Command) -> Result<CommandOutcome, EngineError> {
        let resolution = self.resolution(command)?;
        let outcome = resolvers::outcome(&resolution);
        let Resolution {
            ops,
            label,
            selection,
            ..
        } = resolution;
        self.commit_user(ops, label, selection)?;
        Ok(outcome)
    }

    /// What the registered resolver of `command` would do, without applying it.
    pub(super) fn resolution(&mut self, command: &Command) -> Result<Resolution, EngineError> {
        let kind = CommandKind::of(command).ok_or_else(unknown)?;
        let resolver = self.registry.get(kind).ok_or_else(unknown)?;
        let page = self.active_page().ok_or_else(no_document)?;
        let doc = self.document.as_ref().ok_or_else(no_document)?;
        let text = self.typesetter.extents(doc);
        resolver.resolve(
            &mut ResolveContext {
                document: doc,
                page,
                selection: &self.selection,
                ids: &mut self.ids,
                text: &text,
                params: &self.params,
                adjustments: &self.adjustments,
            },
            command,
        )
    }

    /// Applies `ops` as one strict, undoable user transaction labeled
    /// `label`, then sets the selection (`None` keeps it). No ops: nothing.
    fn commit_user(
        &mut self,
        ops: Vec<Op>,
        label: Label,
        selection: Option<Vec<NodeId>>,
    ) -> Result<(), EngineError> {
        if ops.is_empty() {
            return Ok(());
        }
        let doc = self.document.as_mut().ok_or_else(no_document)?;
        let tx = Transaction {
            id: TransactionId::generate(&mut self.ids),
            origin: Origin {
                actor: self.actor,
                session: self.id,
                kind: OriginKind::User,
            },
            base_revision: doc.revision(),
            ops,
            label,
            undoable: true,
        };
        let applied = doc
            .apply_transaction(&tx, ApplyMode::Strict, &mut self.ids)
            .map_err(|error| op_error(&error))?;
        self.observers.notify(&tx);
        self.render_changes(&applied.changes);
        let before = self.selection.clone();
        let after = selection.unwrap_or_else(|| before.clone());
        self.history.commit(
            applied,
            tx,
            Selections {
                before,
                after: after.clone(),
            },
        );
        self.selection = after;
        self.filter_selection();
        Ok(())
    }

    /// `Undo` (when `undo`) or `Redo`: shows the page the step changed
    /// (SPEC-EDT-012 FR-7) and restores the selection of the step, without
    /// nodes that are not on it. When the step removed the active page,
    /// nothing is selected (FR-6).
    fn step(&mut self, undo: bool) -> Result<CommandOutcome, EngineError> {
        let doc = self.document.as_mut().ok_or_else(no_document)?;
        let done = if undo {
            self.history.undo(doc, &mut self.ids)
        } else {
            self.history.redo(doc, &mut self.ids)
        }
        .map_err(|error: HistoryError| EngineError::new(error.code(), Severity::Error))?;
        self.observers.notify(&done.transaction);
        self.render_changes(&done.changes);
        if !self.follow_removed_page() {
            self.follow_step(&done.changes);
            self.selection = done.selection;
            self.filter_selection();
        }
        self.text_after_step(&done.transaction);
        Ok(CommandOutcome::default())
    }

    /// `Select`: changes the selection, kept in document order. Every ID must
    /// exist, and those of nodes on another page than the active one are
    /// ignored (SPEC-EDT-012 FR-5); with no document only an empty `ids`
    /// succeeds.
    fn select(&mut self, ids: &[NodeId], mode: SelectMode) -> Result<CommandOutcome, EngineError> {
        let Some(doc) = self.document.as_ref() else {
            return if ids.is_empty() {
                Ok(CommandOutcome::default())
            } else {
                Err(no_document())
            };
        };
        if let Some(&missing) = ids.iter().find(|&&id| doc.node(id).is_none()) {
            return Err(errors::node_error(
                chromavel_core::OpErrorCode::NodeNotFound,
                missing,
            ));
        }
        self.change_selection(ids, mode);
        Ok(CommandOutcome::default())
    }

    /// Changes the selection by `mode` (SPEC-EDT-002 FR-2): a node and its
    /// ancestor are never both selected, the nodes given winning. Unknown IDs
    /// and nodes that are not on the active page are dropped.
    pub(super) fn change_selection(&mut self, ids: &[NodeId], mode: SelectMode) {
        let Some(doc) = self.document.as_ref() else {
            self.selection.clear();
            return;
        };
        let given: BTreeSet<NodeId> = ids.iter().copied().collect();
        self.selection = match mode {
            SelectMode::Replace => selection::normalize(doc, &[], ids),
            SelectMode::Add => selection::normalize(doc, &self.selection, ids),
            SelectMode::Remove => self
                .selection
                .iter()
                .copied()
                .filter(|id| !given.contains(id))
                .collect(),
            SelectMode::Toggle => {
                let (removed, added): (Vec<NodeId>, Vec<NodeId>) = given
                    .iter()
                    .copied()
                    .partition(|id| self.selection.contains(id));
                let kept: Vec<NodeId> = self
                    .selection
                    .iter()
                    .copied()
                    .filter(|id| !removed.contains(id))
                    .collect();
                selection::normalize(doc, &kept, &added)
            }
        };
        self.filter_selection();
    }

    /// `SelectAll` (SPEC-EDT-002 FR-13): every selectable node at the scope
    /// on the active page.
    fn select_all(&mut self) {
        let Some((doc, page)) = self.document.as_ref().zip(self.active_page()) else {
            return;
        };
        let all = selection::select_all(doc, page, &self.selection);
        self.change_selection(&all, SelectMode::Replace);
    }

    /// Drops selected IDs that are not on the active page (SPEC-EDT-012 FR-5),
    /// which may have been removed (FR-6), and puts the rest in document order.
    fn filter_selection(&mut self) {
        self.follow_removed_page();
        let Some((doc, page)) = self.document.as_ref().zip(self.active_page()) else {
            self.selection.clear();
            return;
        };
        let selected: BTreeSet<NodeId> = self.selection.iter().copied().collect();
        self.selection = resolvers::page_order(doc, page)
            .filter(|id| selected.contains(id))
            .collect();
    }

    /// Answers a query.
    ///
    /// # Errors
    ///
    /// The query's [`EngineError`].
    ///
    /// # Panics
    ///
    /// Only on `Query::DebugPanic`, which exists with the `test-hooks` feature
    /// and is honoured in sessions started with [`SessionConfig::debug`].
    pub fn query(&self, query: &Query) -> Result<QueryResult, EngineError> {
        match query {
            Query::GetEngineInfo => Ok(QueryResult::EngineInfo(EngineInfo::current())),
            Query::GetViewModel { model } => Ok(QueryResult::ViewModel {
                patch: self.view_models.snapshot(*model),
            }),
            Query::GetNodeProps { id } => {
                let doc = self.document.as_ref().ok_or_else(no_document)?;
                let node = doc.node(*id).ok_or_else(|| {
                    errors::node_error(chromavel_core::OpErrorCode::NodeNotFound, *id)
                })?;
                Ok(QueryResult::NodeProps {
                    node: Box::new(node.clone()),
                })
            }
            Query::GetMemoryStats => Ok(self.memory_stats()),
            Query::ListFonts => Ok(self.list_fonts()),
            Query::SerializeDocument => self.serialize_document(),
            Query::GetParamSchemas => Ok(QueryResult::ParamSchemas {
                schemas: self.params.schemas().to_vec(),
            }),
            Query::SerializeSelection => self.serialize_selection(),
            Query::GetContextTarget { canvas } => self.context_target(*canvas),
            Query::ListExporters => Ok(self.exporters.list()),
            Query::ListAdjustments => Ok(QueryResult::Adjustments {
                adjustments: adjust::list(&self.adjustments),
            }),
            Query::EstimateExport { request } => {
                let document = self.document.as_ref().ok_or_else(no_document)?;
                Ok(self
                    .exporters
                    .estimate(request, document, &self.export_limits))
            }
            #[cfg(feature = "test-hooks")]
            Query::DebugPanic => self.debug_panic(),
            Query::Unregistered => Err(unknown()),
        }
    }

    /// `GetMemoryStats`.
    fn memory_stats(&self) -> QueryResult {
        QueryResult::MemoryStats {
            history_bytes: self.history.memory() as u64,
            history_budget: self.history.budget() as u64,
            node_count: self.document.as_ref().map_or(0, Document::node_count) as u64,
            heap_bytes: heap_bytes(),
        }
    }

    #[cfg(feature = "test-hooks")]
    #[allow(clippy::panic, reason = "the test hook exists to panic on purpose")]
    fn debug_panic(&self) -> Result<QueryResult, EngineError> {
        if self.config.debug {
            panic!("DebugPanic requested");
        }
        Err(unknown())
    }

    /// The origin of a transaction made by this session.
    fn origin(&self, kind: OriginKind) -> Origin {
        Origin {
            actor: self.actor,
            session: self.id,
            kind,
        }
    }

    /// `NewDocument`: one page holding one artboard at the origin. The
    /// artboard is inserted by a non-undoable system transaction, so its
    /// values are validated like any op's.
    fn new_document(
        &mut self,
        name: String,
        page_name: String,
        artboard_base: &str,
        size: Size,
        background: Option<Paint>,
    ) -> Result<CommandOutcome, EngineError> {
        let mut doc = Document::new(&mut self.ids, name, page_name);
        // `Document::new` creates exactly one page.
        let page = doc.pages()[0];
        let artboard = NodeId::generate(&mut self.ids);
        let node = Node::new(
            artboard,
            ParentRef::Page(page),
            naming::numbered(&doc, page, artboard_base),
            NodeKind::Artboard(ArtboardData::new(size).with_background(background)),
        );
        let tx = Transaction {
            id: TransactionId::generate(&mut self.ids),
            origin: self.origin(OriginKind::System),
            base_revision: doc.revision(),
            ops: vec![Op::InsertSubtree {
                nodes: vec![node],
                root: artboard,
                parent: ParentRef::Page(page),
                index: 0,
            }],
            label: Label::new("command.new_document"),
            undoable: false,
        };
        doc.apply_transaction(&tx, ApplyMode::Strict, &mut self.ids)
            .map_err(|error| op_error(&error))?;
        self.document = Some(doc);
        self.format_version = chromavel_io::FORMAT_VERSION;
        self.render_document();
        // An interaction is discarded with the old document.
        self.interaction = None;
        self.history.clear();
        self.selection.clear();
        Ok(CommandOutcome {
            created: vec![artboard],
            fonts: Vec::new(),
            report: None,
            exported: None,
        })
    }
}

/// Whether a command changes the document, and so fails in a read-only
/// session (FR-12): every registered command, `Undo`, `Redo` and the
/// interaction commands. `NewDocument` opens a document rather than change
/// one; `Select` changes only the selection.
fn changes_document(command: &Command) -> bool {
    CommandKind::of(command).is_some()
        || matches!(
            command,
            Command::Undo
                | Command::Redo
                | Command::ImportImage { .. }
                | Command::Paste { .. }
                | Command::BeginInteraction { .. }
                | Command::UpdateInteraction { .. }
                | Command::CommitInteraction { .. }
                | Command::CancelInteraction { .. }
        )
}

/// Size of WebAssembly linear memory in bytes.
#[cfg(target_arch = "wasm32")]
fn heap_bytes() -> Option<u64> {
    const PAGE: u64 = 65_536;
    Some(core::arch::wasm32::memory_size::<0>() as u64 * PAGE)
}

/// Natively there is no linear memory to report.
#[cfg(not(target_arch = "wasm32"))]
const fn heap_bytes() -> Option<u64> {
    None
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod command_tests;

#[cfg(test)]
mod adjust_tests;

#[cfg(test)]
mod structure_tests;

#[cfg(test)]
mod view_model_tests;

#[cfg(test)]
mod interaction_tests;

#[cfg(test)]
mod read_only_tests;

#[cfg(test)]
mod layers_tests;

#[cfg(test)]
mod pages_tests;

#[cfg(test)]
mod artboards_tests;

#[cfg(test)]
mod remote_tests;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod rendering_tests;

#[cfg(test)]
mod import_tests;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod font_tests;

#[cfg(test)]
mod file_tests;

#[cfg(test)]
mod document_tests;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod export_tests;

#[cfg(test)]
mod guides_tests;
