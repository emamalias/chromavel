//! The clipboard (SPEC-EDT-008): `SerializeSelection`, `Paste` and
//! `GetContextTarget`; the selection's picture.
//!
//! Copying writes the selection as a fragment: a one-page `document.json`
//! whose roots carry their page transforms, in the envelope of
//! `chromavel_io::clipboard`. Pasting reads a fragment as untrusted input,
//! asks the host which of its images the store holds (`CheckAssets`), and
//! inserts what remains with new IDs in one undoable transaction. Placement
//! (FR-12 – FR-18) is pure functions of the document, the fragment and the
//! view, so that it can be tested without a session.

use std::collections::{BTreeMap, BTreeSet};

use chromavel_core::{
    ActorId, Affine, ApplyMode, AssetHash, Document, DocumentId, HitOptions, IdGenerator, Label,
    Node, NodeId, NodeKind, Op, Origin, OriginKind, PageId, ParentRef, Point, Rect, SessionId,
    TextBoxMode, TextData, TextExtents, Transaction, TransactionId, Vec2, tolerance_from_screen,
};
use chromavel_io::{
    CLIPBOARD_MAX_BYTES, Fragment, FragmentError, FragmentSource, Limits, fragment_from_json,
    fragment_to_json,
};
use chromavel_render::{ExportArea, PendingReadback, RenderMode, RenderRequest};

use super::errors::{no_document, read_only};
use super::imports::Pending;
use super::naming::numbered;
use super::resolvers::{LABELS, counted};
use super::viewport::Viewport;
use super::{Session, arrange, creation, selection, structure};
use crate::protocol::{
    CommandOutcome, EngineError, EngineEvent, ErrorParam, HostReply, HostRequest, Job,
    PasteContent, PastePlacement, QueryResult, Severity, codes,
};

/// FR-14, FR-15: the step between repeated pastes, in page units on both axes.
pub const PASTE_OFFSET: f64 = 16.0;

/// History label of `Paste`.
const PASTE_LABEL: &str = LABELS[15];

/// A paste waiting for the host's answer to `CheckAssets`.
#[derive(Debug)]
pub(super) struct PendingPaste {
    ticket: u32,
    fragment: Fragment,
    placement: Placement,
    document: DocumentId,
}

/// A placement with its canvas point converted to a page point when the
/// command was submitted (FR-17).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Placement {
    /// FR-14, FR-15.
    Auto,
    /// FR-16.
    InPlace,
    /// FR-17: centered at this page point.
    At(Point),
}

/// FR-1 – FR-5: the fragment `id` of `selection` in `doc` as bytes, its
/// roots and its plain text. A fragment over `max_bytes` fails with
/// `clipboard.too_large` (FR-6).
///
/// # Errors
///
/// `selection.empty` for an empty selection, `clipboard.too_large`.
pub fn copy(
    doc: &Document,
    selection: &[NodeId],
    id: u128,
    max_bytes: usize,
) -> Result<(Vec<u8>, Vec<NodeId>, String), EngineError> {
    let selected: BTreeSet<NodeId> = selection
        .iter()
        .copied()
        .filter(|&id| doc.node(id).is_some())
        .collect();
    let roots: Vec<NodeId> = super::resolvers::document_order(doc)
        .into_iter()
        .filter(|&id| selected.contains(&id) && !doc.ancestors(id).any(|a| selected.contains(&a)))
        .collect();
    let Some(page) = roots.first().and_then(|&id| doc.page_of(id)) else {
        return Err(EngineError::new(codes::SELECTION_EMPTY, Severity::Info));
    };
    let fragment = Fragment {
        id,
        source: FragmentSource {
            document: doc.id(),
            page,
            parents: roots
                .iter()
                .map(|&id| match doc.parent(id) {
                    Some(ParentRef::Node(parent)) => Some(parent),
                    _ => None,
                })
                .collect(),
        },
        document: fragment_document(doc, page, &roots)?,
    };
    let bytes = fragment_to_json(&fragment).map_err(|error| fragment_error(&error))?;
    if bytes.len() > max_bytes {
        return Err(fragment_error(&FragmentError::TooLarge {
            bytes: bytes.len(),
        }));
    }
    let text = plain_text(&fragment.document, &roots);
    Ok((bytes, roots, text))
}

/// Yields the given IDs, then counts on from them; the fragment's document
/// draws none beyond its own and its page's.
struct Given(Vec<u128>, u128);

impl IdGenerator for Given {
    fn next_id(&mut self) -> u128 {
        if self.0.is_empty() {
            self.1 = self.1.wrapping_add(1);
            self.1
        } else {
            self.0.remove(0)
        }
    }
}

/// FR-2 – FR-4: a document with the source's ID and name and one page with
/// the source page's ID and name, holding the roots with their subtrees, each
/// root with its page transform, and the asset entries they reference.
fn fragment_document(
    doc: &Document,
    page: PageId,
    roots: &[NodeId],
) -> Result<Document, EngineError> {
    let page_name = doc.page(page).map_or("", |page| page.name());
    let mut ids = Given(vec![doc.id().raw(), page.raw()], 0);
    let mut fragment = Document::new(&mut ids, doc.name(), page_name);
    let mut inserts = Vec::new();
    let mut assets = BTreeSet::new();
    for (index, &root) in roots.iter().enumerate() {
        let mut nodes: Vec<Node> = std::iter::once(root)
            .chain(doc.descendants(root))
            .filter_map(|id| doc.node(id).cloned())
            .collect();
        for node in &nodes {
            if let NodeKind::Image(image) = node.kind() {
                assets.insert(image.asset());
            }
        }
        let transform = doc.local_to_page(root).unwrap_or(Affine::IDENTITY);
        if let Some(first) = nodes.first_mut() {
            *first = rebuilt(first, ParentRef::Page(page), transform);
        }
        inserts.push(Op::InsertSubtree {
            nodes,
            root,
            parent: ParentRef::Page(page),
            index,
        });
    }
    let mut ops: Vec<Op> = assets
        .into_iter()
        .filter_map(|hash| doc.asset(hash).cloned())
        .map(|asset| Op::AddAsset { asset })
        .collect();
    ops.extend(inserts);
    let tx = Transaction {
        id: TransactionId::from_raw(0),
        origin: Origin {
            actor: ActorId::from_raw(0),
            session: SessionId::from_raw(0),
            kind: OriginKind::System,
        },
        base_revision: fragment.revision(),
        ops,
        label: Label::new("command.copy"),
        undoable: false,
    };
    fragment
        .apply_transaction(&tx, ApplyMode::Strict, &mut ids)
        .map_err(|error| super::errors::op_error(&error))?;
    Ok(fragment)
}

/// `node` with another parent and transform; everything else kept.
fn rebuilt(node: &Node, parent: ParentRef, transform: Affine) -> Node {
    Node::new(node.id(), parent, node.name(), node.kind().clone())
        .with_transform(transform)
        .with_opacity(node.opacity())
        .with_blend_mode(node.blend_mode())
        .with_visible(node.visible())
        .with_locked(node.locked())
        .with_extensions(node.extensions().clone())
        .with_unknown_members(node.unknown_members().clone())
}

/// FR-5: the content of every text node in document order, one per line;
/// without text nodes, the roots' names.
fn plain_text(fragment: &Document, roots: &[NodeId]) -> String {
    let texts: Vec<&str> = roots
        .iter()
        .flat_map(|&root| std::iter::once(root).chain(fragment.descendants(root)))
        .filter_map(|id| match fragment.node(id).map(Node::kind) {
            Some(NodeKind::Text(text)) => Some(text.content()),
            _ => None,
        })
        .collect();
    if texts.is_empty() {
        roots
            .iter()
            .filter_map(|&id| fragment.node(id).map(Node::name))
            .collect::<Vec<_>>()
            .join("\n")
    } else {
        texts.join("\n")
    }
}

/// The bridge error of a fragment that could not be written or read.
fn fragment_error(error: &FragmentError) -> EngineError {
    let base = EngineError::new(error.code(), Severity::Warning).with_debug(error.to_string());
    match error {
        FragmentError::TooNew { envelope, format } => base
            .with_param("envelopeVersion", number(*envelope))
            .with_param("formatVersion", number(*format))
            .with_param("supportedEnvelope", number(chromavel_io::CLIPBOARD_VERSION))
            .with_param("supportedFormat", number(chromavel_io::FORMAT_VERSION)),
        FragmentError::TooLarge { .. } | FragmentError::Unreadable(_) => base,
    }
}

fn number(value: u32) -> ErrorParam {
    ErrorParam::Number(f64::from(value))
}

#[allow(
    clippy::cast_precision_loss,
    reason = "a count of nodes, far below 2^52"
)]
fn count(value: usize) -> ErrorParam {
    ErrorParam::Number(value as f64)
}

/// FR-13: the parent root `index` of `fragment` returns to in `doc`, when it
/// has a home.
#[must_use]
pub fn home(doc: &Document, fragment: &Fragment, index: usize) -> Option<ParentRef> {
    if fragment.source.document != doc.id() {
        return None;
    }
    let root = *fragment.roots().get(index)?;
    let artboard = matches!(
        fragment.document.node(root).map(Node::kind),
        Some(NodeKind::Artboard(_))
    );
    match fragment.source.parents.get(index)? {
        None => doc
            .page(fragment.source.page)
            .map(|page| ParentRef::Page(page.id())),
        Some(_) if artboard => None,
        Some(parent) => {
            let node = doc.node(*parent)?;
            let container = matches!(node.kind(), NodeKind::Artboard(_) | NodeKind::Group(_));
            (container && selection::selectable(doc, *parent)).then_some(ParentRef::Node(*parent))
        }
    }
}

/// Where one root goes: its parent and its page transform.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    /// The new parent.
    pub parent: ParentRef,
    /// The root's page transform there.
    pub transform: Affine,
}

/// What placement needs to know besides the document and the fragment.
#[derive(Clone, Copy)]
pub struct View<'a> {
    /// The canvas's view.
    pub viewport: &'a Viewport,
    /// The active page (SPEC-EDT-012 FR-1).
    pub page: PageId,
    /// The selection, for the order of SPEC-EDT-004 FR-3.
    pub selection: &'a [NodeId],
    /// Text layouts of the fragment, for its bounds.
    pub text: &'a dyn TextExtents,
}

/// FR-12 – FR-17: where each root of `fragment` goes in `doc`, in the
/// fragment's order. `repeats` is the number of `Auto` pastes of this
/// fragment the session has already made.
#[must_use]
pub fn place(
    doc: &Document,
    fragment: &Fragment,
    placement: Placement,
    view: &View<'_>,
    repeats: u32,
) -> Vec<Placed> {
    let roots = fragment.roots();
    let transforms: Vec<Affine> = roots
        .iter()
        .map(|&id| {
            fragment
                .document
                .node(id)
                .map_or(Affine::IDENTITY, Node::transform)
        })
        .collect();
    let homes: Vec<Option<ParentRef>> = (0..roots.len())
        // A parent on another page than the active one is no home (SPEC-EDT-012 FR-35).
        .map(|index| {
            home(doc, fragment, index).filter(|&parent| match parent {
                ParentRef::Page(page) => page == view.page,
                ParentRef::Node(id) => doc.page_of(id) == Some(view.page),
            })
        })
        .collect();
    let bounds = fragment_bounds(fragment, view.text);
    let step = |n: u32| Vec2::new(PASTE_OFFSET, PASTE_OFFSET) * f64::from(n);
    match placement {
        Placement::Auto => {
            if homes.iter().all(Option::is_some) {
                let existing = roots.iter().any(|&id| doc.node(id).is_some());
                let offset = step(repeats + u32::from(existing));
                let visible = view.viewport.visible_page_rect();
                let shown = !has_canvas(view.viewport)
                    || bounds.is_none_or(|bounds| overlaps(bounds + offset, visible));
                if shown {
                    return homes
                        .iter()
                        .zip(&transforms)
                        .map(|(home, &transform)| Placed {
                            parent: home.unwrap_or(ParentRef::Page(fragment.source.page)),
                            transform: Affine::translate(offset) * transform,
                        })
                        .collect();
                }
            }
            let center = canvas_center(doc, view.page, view.viewport);
            centered(
                doc,
                fragment,
                &transforms,
                bounds,
                center,
                step(repeats),
                view,
            )
        }
        Placement::At(center) => {
            centered(doc, fragment, &transforms, bounds, center, Vec2::ZERO, view)
        }
        Placement::InPlace => roots
            .iter()
            .zip(homes)
            .zip(&transforms)
            .map(|((&root, home), &transform)| {
                let parent = home.unwrap_or_else(|| {
                    let center = arrange::bounds(&fragment.document, root, view.text)
                        .map_or(transform.translation().to_point(), |rect| rect.center());
                    target_parent(doc, fragment, root, center, view)
                });
                Placed { parent, transform }
            })
            .collect(),
    }
}

/// Whether the canvas's size is known.
fn has_canvas(viewport: &Viewport) -> bool {
    viewport.canvas_size.width > 0.0 && viewport.canvas_size.height > 0.0
}

/// Whether two rectangles share any point; a degenerate one counts.
fn overlaps(a: Rect, b: Rect) -> bool {
    a.x0 <= b.x1 && b.x0 <= a.x1 && a.y0 <= b.y1 && b.y0 <= a.y1
}

/// The union of the roots' bounds (FR-12); `None` when none has a box.
fn fragment_bounds(fragment: &Fragment, text: &dyn TextExtents) -> Option<Rect> {
    fragment
        .roots()
        .iter()
        .filter_map(|&id| arrange::bounds(&fragment.document, id, text))
        .reduce(|a, b| a.union(b))
}

/// FR-15's `C`: the page point at the canvas's center; without a canvas
/// size, the center of the first artboard of `page`; else the origin.
fn canvas_center(doc: &Document, page: PageId, viewport: &Viewport) -> Point {
    if has_canvas(viewport) {
        return viewport.screen_to_page(viewport.center());
    }
    doc.children(ParentRef::Page(page))
        .iter()
        .find_map(|&id| match doc.node(id).map(Node::kind) {
            Some(NodeKind::Artboard(artboard)) => {
                let size = artboard.size();
                Some(
                    doc.local_to_page(id).unwrap_or(Affine::IDENTITY)
                        * Point::new(size.width / 2.0, size.height / 2.0),
                )
            }
            _ => None,
        })
        .unwrap_or(Point::ORIGIN)
}

/// FR-15, FR-17: every root into the target at `center`, the fragment's
/// bounds centered there, then moved by `offset`; artboards onto the page.
fn centered(
    doc: &Document,
    fragment: &Fragment,
    transforms: &[Affine],
    bounds: Option<Rect>,
    center: Point,
    offset: Vec2,
    view: &View<'_>,
) -> Vec<Placed> {
    let from = bounds.map_or_else(
        || {
            transforms
                .first()
                .map_or(Point::ORIGIN, |t| t.translation().to_point())
        },
        |rect| rect.center(),
    );
    let delta = Affine::translate(center - from + offset);
    fragment
        .roots()
        .iter()
        .zip(transforms)
        .map(|(&root, &transform)| Placed {
            parent: target_parent(doc, fragment, root, center, view),
            transform: delta * transform,
        })
        .collect()
}

/// The target of SPEC-EDT-004 FR-2 at `at` on the shown page; the page for
/// an artboard.
fn target_parent(
    doc: &Document,
    fragment: &Fragment,
    root: NodeId,
    at: Point,
    view: &View<'_>,
) -> ParentRef {
    if matches!(
        fragment.document.node(root).map(Node::kind),
        Some(NodeKind::Artboard(_))
    ) {
        return ParentRef::Page(view.page);
    }
    creation::target(doc, view.page, at, view.selection).0
}

/// SPEC-EDT-004 FR-3: directly above the frontmost selected child of
/// `parent`, else at its top.
fn insert_index(doc: &Document, parent: ParentRef, selection: &[NodeId]) -> usize {
    let children = doc.children(parent);
    children
        .iter()
        .rposition(|child| selection.contains(child))
        .map_or(children.len(), |index| index + 1)
}

/// FR-11: the image nodes of `fragment` whose asset neither `doc` nor the
/// store (`present`) has, with the containers left empty by leaving them
/// out; and the number of those image nodes.
fn left_out(
    doc: &Document,
    fragment: &Fragment,
    present: &BTreeSet<AssetHash>,
) -> (BTreeSet<NodeId>, usize) {
    struct Walk<'a> {
        fragment: &'a Document,
        missing: &'a dyn Fn(AssetHash) -> bool,
        out: BTreeSet<NodeId>,
        images: usize,
    }
    impl Walk<'_> {
        /// Whether `id` is kept. Depth is bounded by the document's limits.
        fn visit(&mut self, id: NodeId) -> bool {
            let Some(node) = self.fragment.node(id) else {
                return false;
            };
            if let NodeKind::Image(image) = node.kind()
                && (self.missing)(image.asset())
            {
                self.images += 1;
                self.out.insert(id);
                return false;
            }
            let children = node.children();
            let mut kept = 0;
            for &child in children {
                if self.visit(child) {
                    kept += 1;
                }
            }
            if !children.is_empty() && kept == 0 {
                self.out.insert(id);
                return false;
            }
            true
        }
    }
    let missing = |hash: AssetHash| doc.asset(hash).is_none() && !present.contains(&hash);
    let mut walk = Walk {
        fragment: &fragment.document,
        missing: &missing,
        out: BTreeSet::new(),
        images: 0,
    };
    for &root in fragment.roots() {
        walk.visit(root);
    }
    (walk.out, walk.images)
}

/// The assets the fragment's image nodes reference that `doc`'s table lacks.
fn unknown_assets(doc: &Document, fragment: &Fragment) -> Vec<AssetHash> {
    let mut hashes = BTreeSet::new();
    for &root in fragment.roots() {
        for id in std::iter::once(root).chain(fragment.document.descendants(root)) {
            if let Some(NodeKind::Image(image)) = fragment.document.node(id).map(Node::kind)
                && doc.asset(image.asset()).is_none()
            {
                hashes.insert(image.asset());
            }
        }
    }
    hashes.into_iter().collect()
}

/// FR-11: missing image files, as an error when nothing remains or a notice.
fn assets_missing(images: usize) -> EngineError {
    EngineError::new(codes::CLIPBOARD_ASSETS_MISSING, Severity::Warning)
        .with_param("count", count(images))
}

/// FR-19: the text of a `Paste { content: Text }`, normalized as typed text,
/// one final line break removed.
fn pasted_text(text: &str) -> Result<String, EngineError> {
    if text.len() > super::text_edit::MAX_TEXT_INPUT {
        return Err(EngineError::new(codes::TEXT_TOO_LONG, Severity::Error));
    }
    let mut text = super::text_edit::normalize(text);
    if text.ends_with('\n') {
        text.pop();
    }
    if text.trim().is_empty() {
        return Err(EngineError::new(codes::CLIPBOARD_EMPTY, Severity::Info));
    }
    Ok(text)
}

impl Session {
    /// `SerializeSelection` (FR-1 – FR-7). The fragment's ID is the
    /// session's ID with the number of copies in its low 64 bits: new for
    /// every copy, and the same for the same steps natively and in
    /// WebAssembly (TR-6). A query changes nothing else.
    pub(super) fn serialize_selection(&self) -> Result<QueryResult, EngineError> {
        let doc = self.document.as_ref().ok_or_else(no_document)?;
        let copies = self.copies.get().wrapping_add(1);
        self.copies.set(copies);
        let id = (self.id.raw() & !u128::from(u64::MAX)) | u128::from(copies);
        let (bytes, ids, text) = copy(doc, &self.selection, id, CLIPBOARD_MAX_BYTES)?;
        Ok(QueryResult::Fragment { bytes, ids, text })
    }

    /// `Paste`, submitted: answered now when no asset needs checking, else
    /// when the host answers `CheckAssets` (`None`).
    pub(super) fn submit_paste(
        &mut self,
        ticket: u32,
        content: PasteContent,
        placement: PastePlacement,
    ) -> Option<Result<CommandOutcome, EngineError>> {
        if self.config.read_only {
            return Some(Err(read_only()));
        }
        let Some(doc) = self.document.as_ref() else {
            return Some(Err(no_document()));
        };
        let document = doc.id();
        // The canvas point is taken now, in the view the user saw (FR-17).
        let placement = match placement {
            PastePlacement::Auto => Placement::Auto,
            PastePlacement::InPlace => Placement::InPlace,
            PastePlacement::At { canvas } => {
                match super::viewport::finite_point(canvas, "canvas") {
                    Ok(point) => Placement::At(self.navigation.view().screen_to_page(point)),
                    Err(error) => return Some(Err(error)),
                }
            }
        };
        let fragment = match content {
            PasteContent::Text { text } => {
                let result = pasted_text(&text).and_then(|text| {
                    self.begin_paste();
                    self.paste_text(text, placement)
                });
                self.publish(false);
                return Some(result);
            }
            PasteContent::Fragment { bytes } => {
                match fragment_from_json(&bytes, &Limits::default()) {
                    Ok(fragment) if fragment.roots().is_empty() => {
                        return Some(Err(EngineError::new(
                            codes::CLIPBOARD_EMPTY,
                            Severity::Info,
                        )));
                    }
                    Ok(fragment) => fragment,
                    Err(error) => return Some(Err(fragment_error(&error))),
                }
            }
        };
        self.begin_paste();
        let hashes = match self.document.as_ref() {
            Some(doc) => unknown_assets(doc, &fragment),
            None => return Some(Err(no_document())),
        };
        if hashes.is_empty() {
            let result = self.finish_paste(&fragment, placement, &BTreeSet::new());
            self.publish(false);
            return Some(result);
        }
        let id = self.imports.request(HostRequest::Job {
            job: Job::CheckAssets { hashes },
        });
        self.imports.pending.insert(
            id,
            Pending::Paste(Box::new(PendingPaste {
                ticket,
                fragment,
                placement,
                document,
            })),
        );
        // The committed interaction's history patch goes out now.
        self.publish(false);
        None
    }

    /// Ends a gesture and commits the active interaction, as every
    /// document-changing command first does (FR-20).
    fn begin_paste(&mut self) {
        self.interrupt_gesture();
        self.commit_active();
    }

    /// The host's answer to the `CheckAssets` of a paste.
    pub(super) fn paste_checked(&mut self, paste: &PendingPaste, reply: HostReply) {
        let present: BTreeSet<AssetHash> = match reply {
            HostReply::AssetsChecked { present } => present.into_iter().collect(),
            // FR-11: a failed check counts every asked asset as missing.
            _ => BTreeSet::new(),
        };
        let same = self
            .document
            .as_ref()
            .is_some_and(|doc| doc.id() == paste.document);
        let result = if !same {
            Err(no_document())
        } else if self.config.read_only {
            Err(read_only())
        } else {
            self.begin_paste();
            self.finish_paste(&paste.fragment, paste.placement, &present)
        };
        self.publish(false);
        self.imports.completed.push((paste.ticket, result));
    }

    /// FR-8 – FR-18: inserts what remains of `fragment` once `present` names
    /// the store's assets.
    fn finish_paste(
        &mut self,
        fragment: &Fragment,
        placement: Placement,
        present: &BTreeSet<AssetHash>,
    ) -> Result<CommandOutcome, EngineError> {
        let doc = self.document.as_ref().ok_or_else(no_document)?;
        let (out, images) = left_out(doc, fragment, present);
        if fragment.roots().iter().all(|id| out.contains(id)) {
            return Err(assets_missing(images));
        }
        let repeats = match self.pasted {
            Some((id, count)) if id == fragment.id => count,
            _ => 0,
        };
        let text = self.typesetter.extents(&fragment.document);
        let placed = place(
            doc,
            fragment,
            placement,
            &View {
                viewport: self.navigation.view(),
                page: self.active_page().ok_or_else(no_document)?,
                selection: &self.selection,
                text: &text,
            },
            repeats,
        );
        let mut assets = BTreeSet::new();
        for &root in fragment.roots() {
            for id in std::iter::once(root).chain(fragment.document.descendants(root)) {
                if let Some(NodeKind::Image(image)) = fragment.document.node(id).map(Node::kind)
                    && !out.contains(&id)
                    && doc.asset(image.asset()).is_none()
                {
                    assets.insert(image.asset());
                }
            }
        }
        let mut ops: Vec<Op> = assets
            .into_iter()
            .filter_map(|hash| fragment.document.asset(hash).cloned())
            .map(|asset| Op::AddAsset { asset })
            .collect();
        let mut next: BTreeMap<ParentRef, usize> = BTreeMap::new();
        let mut created = Vec::new();
        let keep = |id: NodeId| !out.contains(&id);
        for (&root, placed) in fragment.roots().iter().zip(&placed) {
            if out.contains(&root) {
                continue;
            }
            let parent = placed.parent;
            let (copy, mut nodes) =
                structure::copy_subtree(&fragment.document, root, parent, &mut self.ids, &keep);
            if let Some(first) = nodes.first_mut() {
                let local = creation::local_transform(doc, parent, placed.transform);
                *first = first.clone().with_transform(local);
            }
            let index = next
                .entry(parent)
                .or_insert_with(|| insert_index(doc, parent, &self.selection));
            ops.push(Op::InsertSubtree {
                nodes,
                root: copy,
                parent,
                index: *index,
            });
            *index += 1;
            created.push(copy);
        }
        let label = counted(PASTE_LABEL, created.len());
        self.commit_user(ops, label, Some(created))?;
        let auto = u32::from(placement == Placement::Auto);
        self.pasted = Some(match self.pasted {
            Some((id, count)) if id == fragment.id => (id, count + auto),
            _ => (fragment.id, auto),
        });
        if images > 0 {
            self.events.push(EngineEvent::Notice {
                notice: assets_missing(images),
            });
        }
        Ok(CommandOutcome {
            created: self.selection.clone(),
            ..CommandOutcome::default()
        })
    }

    /// FR-19: one auto-width text node holding `text`.
    fn paste_text(
        &mut self,
        text: String,
        placement: Placement,
    ) -> Result<CommandOutcome, EngineError> {
        let doc = self.document.as_ref().ok_or_else(no_document)?;
        let page = self.active_page().ok_or_else(no_document)?;
        let center = match placement {
            Placement::At(point) => point,
            Placement::Auto | Placement::InPlace => {
                canvas_center(doc, page, self.navigation.view())
            }
        };
        let style = self.styles.text(TextBoxMode::AutoWidth);
        let data = TextData::new(text, style.style().clone())
            .with_box_mode(TextBoxMode::AutoWidth)
            .with_align(style.align());
        let id = NodeId::generate(&mut self.ids);
        let size = self.typesetter.layout(id, &data).size;
        let (parent, index) = creation::target(doc, page, center, &self.selection);
        let frame = Affine::translate(center.to_vec2() - Vec2::new(size.width, size.height) / 2.0);
        let name = numbered(doc, page, "Text");
        let node = creation::node(doc, id, parent, &name, NodeKind::Text(data), frame);
        self.commit_user(
            vec![Op::InsertSubtree {
                nodes: vec![node],
                root: id,
                parent,
                index,
            }],
            counted(PASTE_LABEL, 1),
            Some(vec![id]),
        )?;
        Ok(CommandOutcome {
            created: vec![id],
            ..CommandOutcome::default()
        })
    }

    /// The selection's picture (FR-24, TR-10): starts reading back the
    /// selected nodes on a transparent background, at one pixel per page unit,
    /// scaled down so that neither side exceeds `max_side` pixels. Hidden
    /// nodes are not drawn. `None` without a renderer or a document, when
    /// nothing is left to draw, and when the renderer refuses the export.
    pub fn render_selection(&mut self, max_side: u32) -> Option<PendingReadback> {
        let document = self.document.as_ref()?;
        let page = document.page_of(*self.selection.first()?)?;
        let text = self.typesetter.extents(document);
        let bounds = self
            .selection
            .iter()
            .filter(|&&id| document.node(id).is_some_and(Node::visible))
            .filter_map(|&id| document.visual_bounds(id, &text))
            .reduce(|a, b| a.union(b))?;
        let longest = bounds.width().max(bounds.height());
        let max_side = f64::from(max_side);
        let scale = if longest > max_side {
            max_side / longest
        } else {
            1.0
        };
        let renderer = self.renderer.renderer.as_mut()?;
        renderer
            .render_to_image(&RenderRequest {
                document,
                page,
                mode: RenderMode::Export {
                    area: ExportArea::Nodes(&self.selection),
                    scale,
                    background: None,
                    omit_artboard_background: false,
                    tile: None,
                },
                text: &self.typesetter,
                adjustments: &self.adjustments,
                unadjusted: chromavel_render::NO_NODES,
            })
            .ok()
    }

    /// `GetContextTarget` (FR-46): the select tool's click rules at the
    /// canvas point, or for the keyboard the selection's center.
    pub(super) fn context_target(
        &self,
        canvas: Option<[f64; 2]>,
    ) -> Result<QueryResult, EngineError> {
        let doc = self.document.as_ref().ok_or_else(no_document)?;
        let view = self.navigation.view();
        let extents = self.typesetter.extents(doc);
        let Some(canvas) = canvas else {
            let size = view.canvas_size;
            let center = self
                .selection
                .iter()
                .filter_map(|&id| arrange::bounds(doc, id, &extents))
                .reduce(|a, b| a.union(b))
                .map_or_else(
                    || view.center(),
                    |rect| {
                        let p = view.page_to_screen(rect.center());
                        Point::new(
                            p.x.clamp(0.0, size.width.max(0.0)),
                            p.y.clamp(0.0, size.height.max(0.0)),
                        )
                    },
                );
            return Ok(QueryResult::ContextTarget {
                select: None,
                anchor: [center.x, center.y],
            });
        };
        let point = super::viewport::finite_point(canvas, "canvas")?;
        let target = self.active_page().and_then(|page| {
            let scope = selection::hit_scope(doc, &self.selection, false);
            let options = HitOptions::new(
                tolerance_from_screen(super::tools::HIT_TOLERANCE, view.zoom),
                scope,
            );
            let front = *doc
                .hit_point(page, view.screen_to_page(point), options, &extents)
                .first()?;
            (!selection::is_artboard(doc, front)).then_some(front)
        });
        let select = match target {
            Some(id)
                if self.selection.contains(&id)
                    || doc.ancestors(id).any(|a| self.selection.contains(&a)) =>
            {
                None
            }
            Some(id) => Some(vec![id]),
            None if self.selection.is_empty() => None,
            None => Some(Vec::new()),
        };
        Ok(QueryResult::ContextTarget {
            select,
            anchor: canvas,
        })
    }
}

#[cfg(test)]
mod tests;
