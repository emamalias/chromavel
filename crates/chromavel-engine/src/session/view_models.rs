//! The view-model builder (SPEC-ENG-003 section 6, "Rules for view models").
//!
//! It keeps the state last sent of each view model with its revision. After
//! each change the session asks it for patches: it rebuilds each model from
//! the document, the selection and history, and sends only what differs.

use std::collections::{BTreeMap, BTreeSet};

use chromavel_core::{
    AssetHash, Document, HistoryState, NodeId, NodeKind, PageId, ParentRef, Rect,
};

use chromavel_render::chromavel_text::Typesetter;

use crate::protocol::{
    ArtboardInfo, ArtboardLabelsState, DocumentInfo, EngineEvent, GuidesState, HistoryView,
    LayerRow, NodeKindTag, PageInfo, PagesState, RulersState, SelectionState, ToolState,
    ViewModelKind, ViewModelPatch, ViewOptions, ViewOptionsState, ViewRect, ViewportState,
};

/// The view models last sent, with their revisions.
#[derive(Debug, Default)]
pub(crate) struct ViewModels {
    layer_revision: u32,
    /// The page whose rows were sent.
    layer_page: Option<PageId>,
    rows: BTreeMap<NodeId, LayerRow>,
    order: Vec<NodeId>,
    selection_revision: u32,
    selection: SelectionState,
    history_revision: u32,
    history: HistoryView,
    info_revision: u32,
    info: Option<DocumentInfo>,
    viewport_revision: u32,
    viewport: ViewportState,
    tool_revision: u32,
    tool: ToolState,
    guides_revision: u32,
    guides: GuidesState,
    view_options_revision: u32,
    view_options: ViewOptionsState,
    rulers_revision: u32,
    rulers: Option<RulersState>,
    pages_revision: u32,
    pages: Option<PagesState>,
    labels_revision: u32,
    labels: ArtboardLabelsState,
}

/// What the view models are built from.
pub(crate) struct Sources<'a> {
    pub(crate) document: Option<&'a Document>,
    /// The active page (SPEC-EDT-012 FR-1).
    pub(crate) page: Option<PageId>,
    pub(crate) selection: &'a [NodeId],
    pub(crate) history: HistoryState,
    pub(crate) read_only: bool,
    pub(crate) missing_assets: &'a BTreeSet<AssetHash>,
    /// Text sizes for bounds.
    pub(crate) text: &'a Typesetter,
    /// The format version the document was read from.
    pub(crate) format_version: u32,
    /// The view of the canvas.
    pub(crate) viewport: ViewportState,
    /// The tools and the cursor.
    pub(crate) tool: ToolState,
    /// The parameter sets, for the selection's values.
    pub(crate) params: &'a super::params::ParamRegistry,
    /// The adjustment definitions, for the unknown IDs (SPEC-IMG-001 FR-11).
    pub(crate) adjustments: &'a chromavel_render::adjust::AdjustmentRegistry,
    /// The view, for the rulers (SPEC-EDT-011 FR-8).
    pub(crate) view: super::viewport::Viewport,
    /// The view options (SPEC-EDT-011 FR-1).
    pub(crate) view_options: &'a ViewOptions,
    /// The resolution that converts units (SPEC-EDT-011 FR-6).
    pub(crate) dpi: f64,
}

impl ViewModels {
    /// Models at revision 0, with the tools registered at session start, so that
    /// the first change sends no `Tool` patch, and the arrange commands
    /// unavailable for want of a selection (SPEC-EDT-007 FR-20), as the client
    /// starts.
    pub(crate) fn new(tool: ToolState) -> Self {
        let empty = Some(crate::protocol::codes::SELECTION_EMPTY.to_owned());
        Self {
            tool,
            selection: SelectionState {
                arrange: crate::protocol::ArrangeState {
                    align: empty.clone(),
                    distribute: empty,
                },
                ..SelectionState::default()
            },
            ..Self::default()
        }
    }

    /// Patches for every model that changed, in the order `DocumentInfo`,
    /// `LayerTree`, `Selection`, `History`, `Viewport`, `Tool`, `Guides`,
    /// `ViewOptions`, `Rulers`, `Pages`, `ArtboardLabels`. With `reset`, every model sends
    /// its full state and the layer tree a `reset`, as it does when another
    /// page is active (SPEC-EDT-012 FR-2).
    pub(crate) fn update(&mut self, sources: &Sources<'_>, reset: bool) -> Vec<EngineEvent> {
        let mut patches = Vec::new();
        let shown = sources.document.zip(sources.page);

        let info = sources.document.map(|doc| document_info(doc, sources));
        if reset || info != self.info {
            self.info = info;
            self.info_revision += 1;
            patches.push(self.snapshot(ViewModelKind::DocumentInfo));
        }

        let rows = shown
            .map(|(doc, page)| layer_rows(doc, page, sources.adjustments))
            .unwrap_or_default();
        let order: Vec<NodeId> = rows.iter().map(|row| row.id).collect();
        if reset || self.layer_page != sources.page {
            self.layer_page = sources.page;
            self.rows = rows.into_iter().map(|row| (row.id, row)).collect();
            self.order = order;
            self.layer_revision += 1;
            patches.push(self.snapshot(ViewModelKind::LayerTree));
        } else if let Some(patch) = self.diff_layers(rows, order) {
            patches.push(patch);
        }

        let selection = selection_state(sources);
        if reset || selection != self.selection {
            self.selection = selection;
            self.selection_revision += 1;
            patches.push(self.snapshot(ViewModelKind::Selection));
        }

        let history = HistoryView::from(sources.history.clone());
        if reset || history != self.history {
            self.history = history;
            self.history_revision += 1;
            patches.push(self.snapshot(ViewModelKind::History));
        }

        if reset || sources.viewport != self.viewport {
            self.viewport = sources.viewport;
            self.viewport_revision += 1;
            patches.push(self.snapshot(ViewModelKind::Viewport));
        }

        if reset || sources.tool != self.tool {
            self.tool = sources.tool.clone();
            self.tool_revision += 1;
            patches.push(self.snapshot(ViewModelKind::Tool));
        }

        let guides = super::guides::state(shown);
        if reset || guides != self.guides {
            self.guides = guides;
            self.guides_revision += 1;
            patches.push(self.snapshot(ViewModelKind::Guides));
        }

        let options = *sources.view_options;
        let view_options = ViewOptionsState {
            options,
            unit_size: super::rulers::unit_size(options.unit, sources.dpi),
        };
        if reset || view_options != self.view_options {
            self.view_options = view_options;
            self.view_options_revision += 1;
            patches.push(self.snapshot(ViewModelKind::ViewOptions));
        }

        // FR-8: absent while the rulers are off or no document is open.
        let rulers = (options.rulers && sources.document.is_some()).then(|| {
            let bounds = self
                .selection
                .bounds
                .map(|rect| Rect::new(rect.x, rect.y, rect.x + rect.width, rect.y + rect.height));
            super::rulers::scale(options.unit, sources.dpi, &sources.view, bounds)
        });
        if reset || rulers != self.rulers {
            self.rulers = rulers;
            self.rulers_revision += 1;
            patches.push(self.snapshot(ViewModelKind::Rulers));
        }

        let pages = shown.map(|(doc, page)| super::pages::state(doc, page, sources.selection));
        if reset || pages != self.pages {
            self.pages = pages;
            self.pages_revision += 1;
            patches.push(self.snapshot(ViewModelKind::Pages));
        }

        let labels = super::artboards::labels(shown, sources.selection, &sources.view);
        if reset || labels != self.labels {
            self.labels = labels;
            self.labels_revision += 1;
            patches.push(self.snapshot(ViewModelKind::ArtboardLabels));
        }

        patches
            .into_iter()
            .map(|patch| EngineEvent::ViewModel { patch })
            .collect()
    }

    /// The `LayerTree` patch from the rows sent to `rows`, if anything changed.
    fn diff_layers(&mut self, rows: Vec<LayerRow>, order: Vec<NodeId>) -> Option<ViewModelPatch> {
        let present: BTreeSet<NodeId> = order.iter().copied().collect();
        let remove: Vec<NodeId> = self
            .order
            .iter()
            .copied()
            .filter(|id| !present.contains(id))
            .collect();
        let upsert: Vec<LayerRow> = rows
            .into_iter()
            .filter(|row| self.rows.get(&row.id) != Some(row))
            .collect();
        let order_changed = order != self.order;
        if upsert.is_empty() && remove.is_empty() && !order_changed {
            return None;
        }
        for id in &remove {
            self.rows.remove(id);
        }
        for row in &upsert {
            self.rows.insert(row.id, row.clone());
        }
        self.layer_revision += 1;
        let order = order_changed.then(|| {
            self.order = order;
            self.order.clone()
        });
        Some(ViewModelPatch::LayerTree {
            revision: self.layer_revision,
            reset: None,
            upsert: (!upsert.is_empty()).then_some(upsert),
            remove: (!remove.is_empty()).then_some(remove),
            order,
        })
    }

    /// The current state of one model at its current revision.
    pub(crate) fn snapshot(&self, kind: ViewModelKind) -> ViewModelPatch {
        match kind {
            ViewModelKind::LayerTree => ViewModelPatch::LayerTree {
                revision: self.layer_revision,
                reset: Some(
                    self.order
                        .iter()
                        .filter_map(|id| self.rows.get(id).cloned())
                        .collect(),
                ),
                upsert: None,
                remove: None,
                order: None,
            },
            ViewModelKind::Selection => ViewModelPatch::Selection {
                revision: self.selection_revision,
                state: self.selection.clone(),
            },
            ViewModelKind::History => ViewModelPatch::History {
                revision: self.history_revision,
                state: self.history.clone(),
            },
            ViewModelKind::DocumentInfo => ViewModelPatch::DocumentInfo {
                revision: self.info_revision,
                state: self.info.clone(),
            },
            ViewModelKind::Tool => ViewModelPatch::Tool {
                revision: self.tool_revision,
                state: self.tool.clone(),
            },
            ViewModelKind::Viewport => ViewModelPatch::Viewport {
                revision: self.viewport_revision,
                state: self.viewport,
            },
            ViewModelKind::Guides => ViewModelPatch::Guides {
                revision: self.guides_revision,
                state: self.guides.clone(),
            },
            ViewModelKind::ViewOptions => ViewModelPatch::ViewOptions {
                revision: self.view_options_revision,
                state: self.view_options,
            },
            ViewModelKind::Rulers => ViewModelPatch::Rulers {
                revision: self.rulers_revision,
                state: self.rulers,
            },
            ViewModelKind::Pages => ViewModelPatch::Pages {
                revision: self.pages_revision,
                state: self.pages.clone(),
            },
            ViewModelKind::ArtboardLabels => ViewModelPatch::ArtboardLabels {
                revision: self.labels_revision,
                state: self.labels.clone(),
            },
        }
    }
}

/// Every layer row of `page` in panel order: a pre-order walk listing each parent's children front to back.
fn layer_rows(
    doc: &Document,
    page: PageId,
    adjustments: &chromavel_render::adjust::AdjustmentRegistry,
) -> Vec<LayerRow> {
    let mut rows = Vec::with_capacity(doc.node_count());
    let mut stack: Vec<(ParentRef, usize, u32)> = Vec::new();
    push_children(doc, ParentRef::Page(page), 0, &mut stack);
    while let Some((parent, index, depth)) = stack.pop() {
        let Some(node) = doc.children(parent).get(index).and_then(|&id| doc.node(id)) else {
            continue;
        };
        rows.push(LayerRow {
            id: node.id(),
            parent,
            depth,
            index: u32::try_from(index).unwrap_or(u32::MAX),
            name: node.name().to_owned(),
            kind: kind_tag(node.kind()),
            visible: node.visible(),
            locked: node.locked(),
            has_children: !node.children().is_empty(),
            adjusted: match node.kind() {
                NodeKind::Image(image) => {
                    !chromavel_render::adjust::active(adjustments, image.adjustments()).is_empty()
                }
                _ => false,
            },
        });
        push_children(doc, ParentRef::Node(node.id()), depth + 1, &mut stack);
    }
    rows
}

/// Pushes `parent`'s children so that the front-most is popped first.
fn push_children(
    doc: &Document,
    parent: ParentRef,
    depth: u32,
    stack: &mut Vec<(ParentRef, usize, u32)>,
) {
    let count = doc.children(parent).len();
    stack.extend((0..count).map(|index| (parent, index, depth)));
}

fn kind_tag(kind: &NodeKind) -> NodeKindTag {
    match kind {
        NodeKind::Artboard(_) => NodeKindTag::Artboard,
        NodeKind::Group(_) => NodeKindTag::Group,
        NodeKind::Shape(_) => NodeKindTag::Shape,
        NodeKind::Image(_) => NodeKindTag::Image,
        NodeKind::Text(_) => NodeKindTag::Text,
        NodeKind::Unknown(_) => NodeKindTag::Unknown,
    }
}

/// The selection with its page-space bounds: the union of the selected
/// nodes' visual bounds, text with its laid-out size.
fn selection_state(sources: &Sources<'_>) -> SelectionState {
    let (doc, selection, text) = (sources.document, sources.selection, sources.text);
    let bounds = doc.and_then(|doc| {
        let first = doc.page_of(*selection.first()?);
        if selection.iter().any(|&id| doc.page_of(id) != first) {
            return None;
        }
        selection
            .iter()
            .filter_map(|&id| doc.visual_bounds(id, &text.extents(doc)))
            .reduce(|a, b| a.union(b))
            .map(view_rect)
    });
    let values = doc
        .map(|doc| {
            let extents = text.extents(doc);
            let mut cx = super::params::ParamContext {
                document: doc,
                text: &extents,
                fonts: None,
                adjustments: sources.adjustments,
            };
            let mut values = sources.params.selection_values(&cx, selection);
            let fonts = text.registry();
            cx.fonts = Some(&fonts);
            sources
                .params
                .selection_choices(&cx, selection, &mut values);
            values
        })
        .unwrap_or_default();
    let arrange = match doc {
        Some(doc) => super::arrange::availability(
            Some(doc),
            selection,
            &text.extents(doc),
            sources.read_only,
        ),
        None => super::arrange::availability(
            None,
            selection,
            &chromavel_core::NoTextExtents,
            sources.read_only,
        ),
    };
    SelectionState {
        ids: selection.to_vec(),
        bounds,
        schemas: values.schemas,
        common: values.common,
        mixed: values.mixed,
        choices: values.choices,
        notes: values.notes,
        arrange,
        unknown_adjustments: doc
            .map(|doc| super::adjust::unknown_in(doc, selection, sources.adjustments))
            .unwrap_or_default(),
    }
}

fn view_rect(rect: Rect) -> ViewRect {
    ViewRect {
        x: rect.x0,
        y: rect.y0,
        width: rect.width(),
        height: rect.height(),
    }
}

fn document_info(doc: &Document, sources: &Sources<'_>) -> DocumentInfo {
    let read_only = sources.read_only;
    let missing = sources.missing_assets;
    let mut artboards = Vec::new();
    for &page in doc.pages() {
        for &id in doc.children(ParentRef::Page(page)) {
            if let Some(node) = doc.node(id)
                && let NodeKind::Artboard(data) = node.kind()
            {
                let size = data.size();
                artboards.push(ArtboardInfo {
                    id,
                    page,
                    name: node.name().to_owned(),
                    size: [size.width, size.height],
                });
            }
        }
    }
    DocumentInfo {
        id: doc.id(),
        name: doc.name().to_owned(),
        revision: doc.revision().0.to_string(),
        read_only,
        pages: doc
            .pages()
            .iter()
            .filter_map(|&id| doc.page(id))
            .map(|page| PageInfo {
                id: page.id(),
                name: page.name().to_owned(),
            })
            .collect(),
        artboards,
        format_version: sources.format_version,
        missing_assets: missing
            .iter()
            .copied()
            .filter(|&hash| doc.asset(hash).is_some())
            .collect(),
        missing_fonts: super::fonts::missing_fonts(doc, &sources.text.registry()),
        unknown_adjustments: super::adjust::unknown(doc, sources.adjustments),
    }
}
