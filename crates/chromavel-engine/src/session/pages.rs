//! The active page (SPEC-EDT-012 FR-1 – FR-9): the page of the document the
//! canvas shows and the tools, the panels and the commands act on, with the
//! viewport remembered for each page. Editor state: not in the document, not
//! undoable, not saved.

use std::collections::{BTreeSet, HashMap};

use chromavel_core::{ChangeKind, ChangeSet, Document, NodeId, NodeKind, PageId, ParentRef, Point};

use super::Session;
use super::errors::no_document;
use crate::protocol::{
    CommandOutcome, EngineError, ErrorParam, PageRow, PagesState, Severity, codes,
};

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
            return Err(EngineError::new(codes::PAGE_NOT_FOUND, Severity::Error)
                .with_param("page", ErrorParam::Text(page.to_string())));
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
