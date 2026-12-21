//! The active page (SPEC-EDT-012 FR-1 – FR-9): the page of the document the
//! canvas shows and the tools, the panels and the commands act on, with the
//! viewport remembered for each page. Editor state: not in the document, not
//! undoable, not saved.

use std::collections::{BTreeSet, HashMap};

use chromavel_core::{
    ArtboardData, ChangeKind, ChangeSet, Document, Guide, GuideId, Label, Node, NodeId, NodeKind,
    Op, Page, PageId, PagePatch, ParentRef, Point,
};

use super::Session;
use super::errors::no_document;
use super::naming::unused;
use super::registry::{
    CommandKind, CommandResolver, Registry, Resolution, ResolveContext, wrong_command,
};
use super::resolvers::{self, LABELS};
use super::structure::copy_subtree;
use crate::protocol::{
    Command, CommandOutcome, EngineError, ErrorParam, PageRow, PagesState, Severity, codes,
};

/// The most pages `AddPage` and `DuplicatePage` make (FR-15): a limit of the
/// commands, not of the model.
pub(super) const MAX_PAGES: usize = 1_000;
/// The longest page name `RenamePage` takes, in characters (FR-12).
const MAX_NAME: usize = 255;

/// Registers the five page commands.
pub(super) fn register(registry: &mut Registry) {
    registry.register(CommandKind::AddPage, Box::new(AddPage));
    registry.register(CommandKind::DuplicatePage, Box::new(DuplicatePage));
    registry.register(CommandKind::RenamePage, Box::new(RenamePage));
    registry.register(CommandKind::DeletePage, Box::new(DeletePage));
    registry.register(CommandKind::ReorderPage, Box::new(ReorderPage));
}

fn error(code: &str) -> EngineError {
    EngineError::new(code, Severity::Error)
}

fn not_found(page: PageId) -> EngineError {
    error(codes::PAGE_NOT_FOUND).with_param("page", ErrorParam::Text(page.to_string()))
}

/// The page a command names, or the active one (FR-15), and its index.
fn target<'a>(
    cx: &ResolveContext<'a>,
    page: Option<PageId>,
) -> Result<(&'a Page, usize), EngineError> {
    let id = page.unwrap_or(cx.page);
    let index = cx.document.pages().iter().position(|&other| other == id);
    cx.document.page(id).zip(index).ok_or_else(|| not_found(id))
}

/// FR-15: refuses a page more than [`MAX_PAGES`].
fn check_limit(doc: &Document) -> Result<(), EngineError> {
    if doc.pages().len() >= MAX_PAGES {
        return Err(error(codes::PAGE_LIMIT));
    }
    Ok(())
}

fn resolution(ops: Vec<Op>, label: &str) -> Resolution {
    Resolution {
        ops,
        label: Label::new(label),
        selection: None,
        created: Vec::new(),
    }
}

/// `AddPage` (FR-10): a page after the active one, with an artboard like the
/// current artboard, if any.
struct AddPage;

impl CommandResolver for AddPage {
    fn resolve(
        &self,
        cx: &mut ResolveContext<'_>,
        command: &Command,
    ) -> Result<Resolution, EngineError> {
        let Command::AddPage {
            name,
            artboard_name,
        } = command
        else {
            return Err(wrong_command());
        };
        let doc = cx.document;
        let (_, index) = target(cx, None)?;
        check_limit(doc)?;
        let id = PageId::generate(cx.ids);
        let names = doc.pages().iter().filter_map(|&page| doc.page(page));
        let mut page = Page::new(id, unused(name, names.map(Page::name)));
        let mut nodes = Vec::new();
        let current = current_artboard(doc, cx.page, cx.selection).and_then(|id| doc.node(id));
        if let Some(NodeKind::Artboard(like)) = current.map(Node::kind) {
            let artboard = NodeId::generate(cx.ids);
            nodes.push(Node::new(
                artboard,
                ParentRef::Page(id),
                // The page has no other node to number it against.
                unused(artboard_name, std::iter::empty()),
                NodeKind::Artboard(
                    ArtboardData::new(like.size()).with_background(like.background().cloned()),
                ),
            ));
            page = page.with_children(vec![artboard]);
        }
        let created = page.children().to_vec();
        Ok(Resolution {
            selection: Some(Vec::new()),
            created,
            ..resolution(
                vec![Op::InsertPage {
                    page,
                    nodes,
                    index: index + 1,
                }],
                LABELS[27],
            )
        })
    }
}

/// `DuplicatePage` (FR-11): the page's nodes and guides under new IDs.
struct DuplicatePage;

impl CommandResolver for DuplicatePage {
    fn resolve(
        &self,
        cx: &mut ResolveContext<'_>,
        command: &Command,
    ) -> Result<Resolution, EngineError> {
        let Command::DuplicatePage { page, name } = command else {
            return Err(wrong_command());
        };
        let doc = cx.document;
        let (source, index) = target(cx, *page)?;
        check_limit(doc)?;
        let id = PageId::generate(cx.ids);
        let mut nodes = Vec::new();
        let mut children = Vec::new();
        for &top in source.children() {
            let (root, copies) = copy_subtree(doc, top, ParentRef::Page(id), cx.ids, &|_| true);
            children.push(root);
            nodes.extend(copies);
        }
        let guides = source
            .guides()
            .iter()
            .map(|guide| {
                Guide::new(GuideId::generate(cx.ids), guide.axis(), guide.position())
                    .with_unknown_members(guide.unknown_members().clone())
            })
            .collect();
        let copy = Page::new(id, name)
            .with_children(children.clone())
            .with_guides(guides)
            .with_extensions(source.extensions().clone())
            .with_unknown_members(source.unknown_members().clone());
        Ok(Resolution {
            selection: Some(Vec::new()),
            created: children,
            ..resolution(
                vec![Op::InsertPage {
                    page: copy,
                    nodes,
                    index: index + 1,
                }],
                LABELS[28],
            )
        })
    }
}

/// `RenamePage` (FR-12).
struct RenamePage;

impl CommandResolver for RenamePage {
    fn resolve(
        &self,
        cx: &mut ResolveContext<'_>,
        command: &Command,
    ) -> Result<Resolution, EngineError> {
        let Command::RenamePage { page, name } = command else {
            return Err(wrong_command());
        };
        let (page, _) = target(cx, *page)?;
        let name = name.trim();
        if name.is_empty() || name.chars().count() > MAX_NAME {
            return Err(error(codes::PAGE_INVALID_NAME));
        }
        let mut ops = Vec::new();
        if name != page.name() {
            ops.push(Op::SetPageProps {
                id: page.id(),
                patch: PagePatch {
                    name: Some(name.to_owned()),
                    ..PagePatch::default()
                },
            });
        }
        Ok(resolution(ops, LABELS[29]))
    }
}

/// `DeletePage` (FR-13).
struct DeletePage;

impl CommandResolver for DeletePage {
    fn resolve(
        &self,
        cx: &mut ResolveContext<'_>,
        command: &Command,
    ) -> Result<Resolution, EngineError> {
        let Command::DeletePage { page } = command else {
            return Err(wrong_command());
        };
        let (page, _) = target(cx, *page)?;
        if cx.document.pages().len() == 1 {
            return Err(error(codes::PAGE_LAST));
        }
        let id = page.id();
        Ok(Resolution {
            selection: (id == cx.page).then(Vec::new),
            ..resolution(vec![Op::RemovePage { id }], LABELS[30])
        })
    }
}

/// `ReorderPage` (FR-14).
struct ReorderPage;

impl CommandResolver for ReorderPage {
    fn resolve(
        &self,
        cx: &mut ResolveContext<'_>,
        command: &Command,
    ) -> Result<Resolution, EngineError> {
        let Command::ReorderPage { page, index } = command else {
            return Err(wrong_command());
        };
        let (page, from) = target(cx, *page)?;
        let last = cx.document.pages().len() - 1;
        let to = usize::try_from(*index).unwrap_or(last).min(last);
        let mut ops = Vec::new();
        if to != from {
            ops.push(Op::MovePage {
                id: page.id(),
                index: to,
            });
        }
        Ok(resolution(ops, LABELS[31]))
    }
}

/// What is remembered of a page's viewport (FR-8).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct PageView {
    pub(super) zoom: f64,
    /// The page point at the center of the canvas.
    pub(super) center: Point,
}

/// The active page and the viewports of the pages shown before.
#[derive(Debug, Default)]
pub(super) struct Pages {
    active: Option<PageId>,
    /// Where the active page was in the page list, for the page that takes
    /// its place when it is removed (FR-6).
    index: usize,
    /// Kept for removed pages too, which an undo may bring back.
    views: HashMap<PageId, PageView>,
}

impl Pages {
    /// The active page of `doc`; when that page was removed, the page now at
    /// its index, or the last one (FR-6).
    fn current(&self, doc: &Document) -> Option<PageId> {
        self.active
            .filter(|&page| doc.page(page).is_some())
            .or_else(|| {
                let pages = doc.pages();
                pages.get(self.index).or_else(|| pages.last()).copied()
            })
    }
}

/// The pages a step changed, for FR-7: those that hold a changed node, and
/// those inserted or with changed properties or guides. A page that only
/// moved is not one. A removed node changes the child list of its parent,
/// which names the page.
fn changed_pages(doc: &Document, changes: &ChangeSet) -> BTreeSet<PageId> {
    changes
        .iter()
        .filter_map(|change| match (change.node, change.page) {
            (Some(node), _) => doc.page_of(node),
            (None, Some(page)) => {
                matches!(change.kind, ChangeKind::Inserted | ChangeKind::Props(_))
                    .then_some(page)
                    .filter(|&page| doc.page(page).is_some())
            }
            (None, None) => None,
        })
        .collect()
}

/// FR-7: the page an undone or redone step moves to, if any: the first
/// changed page in document order, unless the active page changed too.
fn page_to_follow(doc: &Document, changes: &ChangeSet, active: PageId) -> Option<PageId> {
    let changed = changed_pages(doc, changes);
    if changed.contains(&active) {
        return None;
    }
    doc.pages()
        .iter()
        .copied()
        .find(|page| changed.contains(page))
}

/// The artboards of `page`, in its child order.
fn artboards(doc: &Document, page: PageId) -> impl Iterator<Item = NodeId> {
    doc.children(ParentRef::Page(page))
        .iter()
        .copied()
        .filter(|&id| {
            doc.node(id)
                .is_some_and(|node| matches!(node.kind(), NodeKind::Artboard(_)))
        })
}

/// The first artboard of `page` (section 3).
pub(super) fn first_artboard(doc: &Document, page: PageId) -> Option<NodeId> {
    artboards(doc, page).next()
}

/// The current artboard (FR-9): the selected one, or the one holding the
/// first selected node, else the first of `page`.
pub(super) fn current_artboard(
    doc: &Document,
    page: PageId,
    selection: &[NodeId],
) -> Option<NodeId> {
    selection
        .first()
        .and_then(|&id| doc.artboard_of(id))
        .or_else(|| first_artboard(doc, page))
}

/// The `Pages` view model (FR-9).
pub(super) fn state(doc: &Document, active: PageId, selection: &[NodeId]) -> PagesState {
    PagesState {
        pages: doc
            .pages()
            .iter()
            .filter_map(|&id| doc.page(id))
            .map(|page| PageRow {
                id: page.id(),
                name: page.name().to_owned(),
                artboards: u32::try_from(artboards(doc, page.id()).count()).unwrap_or(u32::MAX),
            })
            .collect(),
        active,
        current_artboard: current_artboard(doc, active, selection),
    }
}

impl Session {
    /// The page the session shows and acts on (FR-1); `None` without a
    /// document.
    #[must_use]
    pub fn active_page(&self) -> Option<PageId> {
        self.pages.current(self.document.as_ref()?)
    }

    /// `SetActivePage` (FR-4). Naming the active page does nothing, not even
    /// end a gesture.
    pub(super) fn set_active_page(&mut self, page: PageId) -> Result<CommandOutcome, EngineError> {
        let doc = self.document.as_ref().ok_or_else(no_document)?;
        if doc.page(page).is_none() {
            return Err(not_found(page));
        }
        if self.active_page() == Some(page) {
            return Ok(CommandOutcome::default());
        }
        self.interrupt_gesture();
        self.end_text_edit();
        self.commit_active();
        self.show_page(page);
        Ok(CommandOutcome::default())
    }

    /// `AddPage` and `DuplicatePage`: one step, after which the new page is
    /// active; a copy starts at its source's viewport (FR-8). A text edit ends
    /// first, since it leaves its page.
    pub(super) fn insert_page(&mut self, command: &Command) -> Result<CommandOutcome, EngineError> {
        self.end_text_edit();
        let resolution = self.resolution(command)?;
        let outcome = resolvers::outcome(&resolution);
        let inserted = resolution.ops.iter().find_map(|op| match op {
            Op::InsertPage { page, .. } => Some(page.id()),
            _ => None,
        });
        let view = match command {
            Command::DuplicatePage { page, .. } => self.view_of(*page),
            _ => None,
        };
        self.commit_user(resolution.ops, resolution.label, resolution.selection)?;
        if let Some(page) = inserted {
            if let Some(view) = view {
                self.pages.views.insert(page, view);
            }
            self.show_page(page);
        }
        Ok(outcome)
    }

    /// The viewport of `page`, or of the active page: the current one, or the
    /// one remembered.
    fn view_of(&self, page: Option<PageId>) -> Option<PageView> {
        match page.filter(|&page| Some(page) != self.active_page()) {
            None => self.navigation.leave(),
            Some(page) => self.pages.views.get(&page).copied(),
        }
    }

    /// Makes `page` active: remembers the viewport of the page left, clears
    /// the selection and shows the page as it was left (FR-8).
    fn show_page(&mut self, page: PageId) {
        if let Some(left) = self.pages.active
            && let Some(view) = self.navigation.leave()
        {
            self.pages.views.insert(left, view);
        }
        self.pages.active = Some(page);
        self.selection.clear();
        self.note_page_index();
        let view = self.pages.views.get(&page).copied();
        self.enter_page(view);
        self.request_frame_if_attached();
    }

    /// Where the active page is now, for FR-6.
    fn note_page_index(&mut self) {
        if let Some(doc) = &self.document
            && let Some(index) = doc
                .pages()
                .iter()
                .position(|&page| Some(page) == self.pages.active)
        {
            self.pages.index = index;
        }
    }

    /// A document was opened: its first page is active and no viewport is
    /// remembered (FR-1, FR-8).
    pub(super) fn reset_pages(&mut self) {
        self.pages = Pages {
            active: self
                .document
                .as_ref()
                .and_then(|doc| doc.pages().first().copied()),
            ..Pages::default()
        };
    }

    /// After the document changed: when the active page was removed, shows
    /// the page that takes its place (FR-6) and ends a gesture on the
    /// removed one. Returns whether it did.
    pub(super) fn follow_removed_page(&mut self) -> bool {
        let current = self.active_page();
        let Some(page) = current.filter(|_| current != self.pages.active) else {
            self.note_page_index();
            return false;
        };
        self.show_page(page);
        self.cancel_gesture_in_progress();
        self.selection.clear();
        true
    }

    /// FR-7: after `Undo` or `Redo`, shows the page the step changed.
    pub(super) fn follow_step(&mut self, changes: &ChangeSet) {
        let page = self
            .document
            .as_ref()
            .zip(self.active_page())
            .and_then(|(doc, active)| page_to_follow(doc, changes, active));
        if let Some(page) = page {
            self.show_page(page);
        }
    }
}
