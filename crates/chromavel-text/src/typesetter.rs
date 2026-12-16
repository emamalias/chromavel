//! The typesetter (SPEC-TYP-001 section 5): the font registry and a layout cache keyed
//! by node, which the session owns and the renderer reads. A layout is recomputed only
//! when its content, style, box, alignment or the registered fonts change (TR-2).

use std::cell::{Ref, RefCell};
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::rc::Rc;
use std::sync::Arc;

use chromavel_core::{
    BezPath, Document, NodeId, NodeKind, Point, Rect, Size, TextBoxMode, TextData, TextExtents,
};
use skrifa::instance::{LocationRef, NormalizedCoord, Size as FontSize};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::{FontRef, GlyphId, MetadataProvider};

use crate::bundled::BundledFont;
use crate::error::TextError;
use crate::layout::{TextLayout, layout};
use crate::registry::{FontFaceInfo, FontRegistry, FontSource};

/// One cached layout and what it was made from.
struct Entry {
    key: u64,
    layout: Rc<TextLayout>,
    outline: Option<Rc<BezPath>>,
}

struct Inner {
    registry: FontRegistry,
    entries: HashMap<NodeId, Entry>,
    /// Bundled files layouts asked for since the last [`Typesetter::take_wanted`].
    wanted: Vec<&'static BundledFont>,
    /// Layouts computed, for tests of the cache.
    computed: u64,
}

/// The font registry and the layouts of a document's text nodes.
///
/// It is shared by reference between the session's queries and the renderer, so its
/// cache sits behind a `RefCell`; it is not `Sync`, like the session.
pub struct Typesetter {
    inner: RefCell<Inner>,
}

impl std::fmt::Debug for Typesetter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let inner = self.inner.borrow();
        f.debug_struct("Typesetter")
            .field("registry", &inner.registry)
            .field("layouts", &inner.entries.len())
            .finish_non_exhaustive()
    }
}

impl Default for Typesetter {
    fn default() -> Self {
        Self::new(FontRegistry::default())
    }
}

/// Feeds every input of a layout to `state`, as exact bits.
fn hash_inputs(text: &TextData, revision: u64, state: &mut impl Hasher) {
    let style = text.style();
    text.content().hash(state);
    style.family().hash(state);
    style.weight().hash(state);
    style.italic().hash(state);
    style.size().to_bits().hash(state);
    match text.box_mode() {
        TextBoxMode::AutoWidth => state.write_u8(0),
        TextBoxMode::FixedWidth { width } => {
            state.write_u8(1);
            state.write_u64(width.to_bits());
        }
    }
    state.write_u8(text.align() as u8);
    revision.hash(state);
}

impl Typesetter {
    /// A typesetter over `registry`.
    #[must_use]
    pub fn new(registry: FontRegistry) -> Self {
        Self {
            inner: RefCell::new(Inner {
                registry,
                entries: HashMap::new(),
                wanted: Vec::new(),
                computed: 0,
            }),
        }
    }

    /// A key that changes whenever the layout of `text` would change: its inputs and the
    /// registry's revision.
    #[must_use]
    pub fn key(&self, text: &TextData) -> u64 {
        let mut state = std::hash::DefaultHasher::new();
        hash_inputs(text, self.inner.borrow().registry.revision(), &mut state);
        state.finish()
    }

    /// The layout of text node `id` with data `text`, from the cache when its inputs are
    /// unchanged (TR-2).
    pub fn layout(&self, id: NodeId, text: &TextData) -> Rc<TextLayout> {
        let key = self.key(text);
        let mut inner = self.inner.borrow_mut();
        if let Some(entry) = inner.entries.get(&id)
            && entry.key == key
        {
            return Rc::clone(&entry.layout);
        }
        let laid_out = Rc::new(layout(&mut inner.registry, text));
        inner.computed += 1;
        for &font in &laid_out.wanted {
            if !inner.wanted.contains(&font) {
                inner.wanted.push(font);
            }
        }
        inner.entries.insert(
            id,
            Entry {
                key,
                layout: Rc::clone(&laid_out),
                outline: None,
            },
        );
        laid_out
    }

    /// The glyph outlines of text node `id` in its local units, with a box outline for
    /// each missing glyph (FR-10, FR-13): one path for one fill.
    pub fn outline(&self, id: NodeId, text: &TextData) -> Rc<BezPath> {
        let laid_out = self.layout(id, text);
        let mut inner = self.inner.borrow_mut();
        if let Some(outline) = inner
            .entries
            .get(&id)
            .and_then(|entry| entry.outline.clone())
        {
            return outline;
        }
        let outline = Rc::new(outline_of(&laid_out));
        if let Some(entry) = inner.entries.get_mut(&id) {
            entry.outline = Some(Rc::clone(&outline));
        }
        outline
    }

    /// Registers the faces in `bytes`; every layout is recomputed at its next use.
    ///
    /// # Errors
    ///
    /// As [`FontRegistry::register`].
    pub fn register(
        &self,
        bytes: Arc<Vec<u8>>,
        source: FontSource,
    ) -> Result<Vec<FontFaceInfo>, TextError> {
        self.inner.borrow_mut().registry.register(bytes, source)
    }

    /// The registry.
    #[must_use]
    pub fn registry(&self) -> Ref<'_, FontRegistry> {
        Ref::map(self.inner.borrow(), |inner| &inner.registry)
    }

    /// Bundled files that layouts asked for since the last call, each once (FR-2).
    #[must_use]
    pub fn take_wanted(&self) -> Vec<&'static BundledFont> {
        std::mem::take(&mut self.inner.borrow_mut().wanted)
    }

    /// Drops the layouts of nodes that are no longer text nodes of `document`.
    pub fn retain(&self, document: &Document) {
        self.inner.borrow_mut().entries.retain(|&id, _| {
            document
                .node(id)
                .is_some_and(|node| matches!(node.kind(), NodeKind::Text(_)))
        });
    }

    /// Layouts computed since creation; a cache hit computes none.
    #[must_use]
    pub fn layouts_computed(&self) -> u64 {
        self.inner.borrow().computed
    }

    /// The laid-out sizes of `document`'s text nodes, for bounds queries.
    #[must_use]
    pub fn extents<'a>(&'a self, document: &'a Document) -> DocumentText<'a> {
        DocumentText {
            typesetter: self,
            document,
        }
    }
}

/// [`TextExtents`] of one document through a [`Typesetter`].
#[derive(Clone, Copy, Debug)]
pub struct DocumentText<'a> {
    typesetter: &'a Typesetter,
    document: &'a Document,
}

impl TextExtents for DocumentText<'_> {
    fn text_size(&self, id: NodeId) -> Option<Size> {
        match self.document.node(id)?.kind() {
            NodeKind::Text(text) => Some(self.typesetter.layout(id, text).size),
            _ => None,
        }
    }
}

/// Appends a glyph's outline, drawn in font units scaled to its size with y up, to a
/// path in local units with y down, at the glyph's origin.
struct Pen<'a> {
    path: &'a mut BezPath,
    origin: Point,
}

impl Pen<'_> {
    fn point(&self, x: f32, y: f32) -> Point {
        Point::new(self.origin.x + f64::from(x), self.origin.y - f64::from(y))
    }
}

impl OutlinePen for Pen<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        let p = self.point(x, y);
        self.path.move_to(p);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let p = self.point(x, y);
        self.path.line_to(p);
    }

    fn quad_to(&mut self, cx0: f32, cy0: f32, x: f32, y: f32) {
        let (c, p) = (self.point(cx0, cy0), self.point(x, y));
        self.path.quad_to(c, p);
    }

    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        let (c0, c1, p) = (self.point(cx0, cy0), self.point(cx1, cy1), self.point(x, y));
        self.path.curve_to(c0, c1, p);
    }

    fn close(&mut self) {
        self.path.close_path();
    }
}

/// The outlines of a layout: each run's glyphs at its size and variation (section 5),
/// and the missing-glyph boxes.
fn outline_of(laid_out: &TextLayout) -> BezPath {
    let mut path = BezPath::new();
    for run in &laid_out.runs {
        // Registered fonts parsed once already; a face that fails here draws nothing.
        let Ok(font) = FontRef::from_index(run.font.bytes(), run.font.index()) else {
            continue;
        };
        let glyphs = font.outline_glyphs();
        let coords: Vec<NormalizedCoord> = run
            .coords
            .iter()
            .map(|&bits| NormalizedCoord::from_bits(bits))
            .collect();
        for glyph in &run.glyphs {
            let Some(outline) = glyphs.get(GlyphId::new(glyph.id)) else {
                continue;
            };
            let settings =
                DrawSettings::unhinted(FontSize::new(run.size), LocationRef::new(&coords));
            let mut pen = Pen {
                path: &mut path,
                origin: Point::new(f64::from(glyph.x), f64::from(glyph.y)),
            };
            // A glyph that fails to draw is left out rather than failing the text.
            let _ = outline.draw(settings, &mut pen);
        }
    }
    for &missing in &laid_out.missing {
        missing_box(&mut path, missing);
    }
    path
}

/// A box outline inside `cell` (advance × cap height): an outer rectangle clockwise and
/// an inner one counter-clockwise, so the non-zero fill leaves the inside empty.
fn missing_box(path: &mut BezPath, cell: Rect) {
    let inset = cell.width() * 0.1;
    let outer = Rect::new(cell.x0 + inset, cell.y0, cell.x1 - inset, cell.y1);
    let thickness = (cell.height() * 0.08).max(0.5);
    if !(outer.width() > 2.0 * thickness && outer.height() > 2.0 * thickness) {
        return;
    }
    let inner = outer.inset(-thickness);
    path.move_to((outer.x0, outer.y0));
    path.line_to((outer.x1, outer.y0));
    path.line_to((outer.x1, outer.y1));
    path.line_to((outer.x0, outer.y1));
    path.close_path();
    path.move_to((inner.x0, inner.y0));
    path.line_to((inner.x0, inner.y1));
    path.line_to((inner.x1, inner.y1));
    path.line_to((inner.x1, inner.y0));
    path.close_path();
}

#[cfg(test)]
mod tests;
