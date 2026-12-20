//! Validation of the document invariants (SPEC-ENG-001 section 6, FR-10).
//!
//! [`Document::validate`] checks every invariant and reports every violation,
//! in a deterministic order: document-wide violations first, then nodes in tree
//! order (pages in order, each subtree back to front in pre-order), then nodes
//! that are not reachable from any page, by ID.

#[cfg(test)]
use std::collections::BTreeMap;
use std::collections::{HashMap, HashSet};
use std::fmt;

use crate::asset::AssetHash;
use crate::document::Document;
use crate::geometry::{Affine, Size};
use crate::id::{NodeId, PageId};
use crate::node::{Node, NodeKind, ParentRef, ShapeGeometry, TextBoxMode, TextStyle};
use crate::paint::{Color, Paint, Stroke};

/// Largest magnitude of any floating-point value in a document (I-6).
pub const MAX_COORDINATE: f64 = 1e9;

/// Structural limits checked by invariant I-10.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Deepest allowed node; a top-level node has depth 1.
    pub max_depth: usize,
    /// Most nodes a document may hold.
    pub max_nodes: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_depth: 64,
            max_nodes: 100_000,
        }
    }
}

/// What a violation or an op error is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Subject {
    /// The document as a whole.
    Document,
    /// A page.
    Page(PageId),
    /// A node (which may be missing from the document, for a dangling reference).
    Node(NodeId),
    /// An asset reference (op errors only; validation reports missing assets
    /// on the node that uses them).
    Asset(AssetHash),
}

/// One broken invariant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Violation {
    /// Invariant number, `1..=13` (I-1 to I-13).
    pub invariant: u8,
    /// What the violation is about.
    pub subject: Subject,
    /// Which check failed, for diagnostics; not localized.
    pub detail: &'static str,
}

impl fmt::Display for Violation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "I-{} ", self.invariant)?;
        match self.subject {
            Subject::Document => write!(f, "document")?,
            Subject::Page(id) => write!(f, "page {id}")?,
            Subject::Node(id) => write!(f, "node {id}")?,
            Subject::Asset(hash) => write!(f, "asset {hash}")?,
        }
        write!(f, ": {}", self.detail)
    }
}

/// The document violates invariants; error code `document.invalid`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("document.invalid: {} violation(s)", .violations.len())]
pub struct ValidationError {
    violations: Vec<Violation>,
}

impl ValidationError {
    /// Stable error code.
    pub const CODE: &'static str = "document.invalid";

    /// Every violation, in the order described in the module documentation.
    #[must_use]
    pub fn violations(&self) -> &[Violation] {
        &self.violations
    }
}

impl Document {
    /// Checks every invariant with the default [`Limits`].
    ///
    /// # Errors
    ///
    /// [`ValidationError`] with every violation found.
    pub fn validate(&self) -> Result<(), ValidationError> {
        self.validate_with(&Limits::default())
    }

    /// Checks every invariant with these limits.
    ///
    /// # Errors
    ///
    /// [`ValidationError`] with every violation found.
    pub fn validate_with(&self, limits: &Limits) -> Result<(), ValidationError> {
        let mut out = Vec::new();
        Validator {
            doc: self,
            limits,
            out: &mut out,
        }
        .run();
        if out.is_empty() {
            Ok(())
        } else {
            Err(ValidationError { violations: out })
        }
    }
}

struct Validator<'a> {
    doc: &'a Document,
    limits: &'a Limits,
    out: &'a mut Vec<Violation>,
}

impl Validator<'_> {
    fn report(&mut self, invariant: u8, subject: Subject, detail: &'static str) {
        self.out.push(Violation {
            invariant,
            subject,
            detail,
        });
    }

    fn run(&mut self) {
        self.document_checks();
        let (order, depths) = self.tree_order();
        let occurrences = self.occurrences();
        let pages: Vec<PageId> = self.unique_pages();
        for page in pages {
            self.page_checks(page);
        }
        for id in order {
            let depth = depths.get(&id).copied();
            let count = occurrences.get(&id).copied().unwrap_or(0);
            if let Some(node) = self.doc.node(id) {
                self.node_checks(node, depth, count);
            }
        }
    }

    /// I-6 (dpi), I-9, I-10 (count), I-11.
    fn document_checks(&mut self) {
        let doc = self.doc;
        if !in_range(doc.dpi(), f64::MIN_POSITIVE, MAX_COORDINATE) {
            self.report(6, Subject::Document, "dpi");
        }
        if doc.pages().is_empty() {
            self.report(9, Subject::Document, "no pages");
        }
        if doc.node_count() > self.limits.max_nodes {
            self.report(10, Subject::Document, "node count");
        }
        let mut listed = HashSet::new();
        for &page in doc.pages() {
            if !listed.insert(page) {
                self.report(11, Subject::Page(page), "listed twice");
            }
            if doc.page(page).is_none() {
                self.report(11, Subject::Page(page), "listed without page data");
            }
        }
        let mut unlisted: Vec<PageId> = doc
            .page_ids_unordered()
            .filter(|page| !listed.contains(page))
            .collect();
        unlisted.sort_unstable();
        for page in unlisted {
            self.report(11, Subject::Page(page), "page data not listed");
        }
    }

    /// Pages in list order, each once, that have page data.
    fn unique_pages(&self) -> Vec<PageId> {
        let mut seen = HashSet::new();
        self.doc
            .pages()
            .iter()
            .copied()
            .filter(|&page| seen.insert(page) && self.doc.page(page).is_some())
            .collect()
    }

    /// Every node once: reachable nodes in tree order with their depth, then
    /// the others by ID.
    fn tree_order(&self) -> (Vec<NodeId>, HashMap<NodeId, usize>) {
        let mut order = Vec::with_capacity(self.doc.node_count());
        let mut depths = HashMap::new();
        for page in self.unique_pages() {
            let mut stack: Vec<(NodeId, usize)> = self
                .doc
                .children(ParentRef::Page(page))
                .iter()
                .rev()
                .map(|&id| (id, 1))
                .collect();
            while let Some((id, depth)) = stack.pop() {
                let Some(node) = self.doc.node(id) else {
                    continue;
                };
                if depths.contains_key(&id) {
                    continue;
                }
                depths.insert(id, depth);
                order.push(id);
                stack.extend(
                    node.children()
                        .iter()
                        .rev()
                        .map(|&child| (child, depth + 1)),
                );
            }
        }
        let mut rest: Vec<NodeId> = self
            .doc
            .nodes_unordered()
            .map(Node::id)
            .filter(|id| !depths.contains_key(id))
            .collect();
        rest.sort_unstable();
        order.extend(rest);
        (order, depths)
    }

    /// How many child lists (of pages with data, and of nodes) hold each ID.
    fn occurrences(&self) -> HashMap<NodeId, usize> {
        let mut counts = HashMap::new();
        let page_lists = self
            .doc
            .page_ids_unordered()
            .map(|page| self.doc.children(ParentRef::Page(page)));
        let node_lists = self.doc.nodes_unordered().map(Node::children);
        for list in page_lists.chain(node_lists) {
            for &id in list {
                *counts.entry(id).or_insert(0) += 1;
            }
        }
        counts
    }

    /// I-1 for a page's child list.
    fn page_checks(&mut self, page: PageId) {
        for &child in self.doc.children(ParentRef::Page(page)) {
            self.child_link(ParentRef::Page(page), child);
        }
        // I-13 (SPEC-EDT-011): distinct guide IDs, the limit, valid positions.
        if let Some(data) = self.doc.page(page)
            && !crate::op::guides_valid(data.guides())
        {
            self.report(13, Subject::Page(page), "guides");
        }
    }

    /// I-1: the child exists and points back to `owner`.
    fn child_link(&mut self, owner: ParentRef, child: NodeId) {
        match self.doc.node(child) {
            None => self.report(1, Subject::Node(child), "child missing"),
            Some(node) if node.parent() != owner => {
                self.report(1, Subject::Node(child), "parent does not list it");
            }
            Some(_) => {}
        }
    }

    fn node_checks(&mut self, node: &Node, depth: Option<usize>, occurrences: usize) {
        let id = node.id();
        let subject = Subject::Node(id);
        for &child in node.children() {
            self.child_link(ParentRef::Node(id), child);
        }
        if occurrences != 1 {
            self.report(2, subject, "not in exactly one child list");
        }
        if self.in_cycle(id) {
            self.report(3, subject, "parent cycle");
        }
        let parent_node = match node.parent() {
            ParentRef::Node(parent) => self.doc.node(parent),
            ParentRef::Page(_) => None,
        };
        if parent_node.is_some_and(|parent| {
            matches!(
                parent.kind(),
                NodeKind::Shape(_) | NodeKind::Image(_) | NodeKind::Text(_)
            )
        }) {
            self.report(4, subject, "parent cannot have children");
        }
        if matches!(node.kind(), NodeKind::Artboard(_))
            && !matches!(node.parent(), ParentRef::Page(_))
        {
            self.report(5, subject, "artboard not on a page");
        }
        self.value_checks(node);
        if !invertible(node.transform()) {
            self.report(7, subject, "transform not invertible");
        }
        if let NodeKind::Image(image) = node.kind()
            && self.doc.asset(image.asset()).is_none()
        {
            self.report(8, subject, "asset missing");
        }
        if let NodeKind::Image(image) = node.kind()
            && let Some(detail) = crate::adjust::stack_problem(image.adjustments())
        {
            self.report(12, subject, detail);
        }
        if depth == Some(self.limits.max_depth + 1) {
            self.report(10, subject, "depth");
        }
    }

    /// Whether following parents from `id` revisits a node.
    fn in_cycle(&self, id: NodeId) -> bool {
        let mut seen = HashSet::new();
        let mut current = id;
        while seen.insert(current) {
            match self.doc.parent(current) {
                Some(ParentRef::Node(parent)) => current = parent,
                Some(ParentRef::Page(_)) | None => return false,
            }
        }
        true
    }

    /// I-6 for one node.
    fn value_checks(&mut self, node: &Node) {
        let subject = Subject::Node(node.id());
        if !node.transform().as_coeffs().iter().all(|&v| finite(v)) {
            self.report(6, subject, "transform");
        }
        if !(0.0..=1.0).contains(&node.opacity()) {
            self.report(6, subject, "opacity");
        }
        let problem = kind_problem(node.kind());
        if let Some(detail) = problem {
            self.report(6, subject, detail);
        }
    }
}

/// The first I-6 problem with the kind-specific values of a node, if any.
pub(crate) fn kind_problem(kind: &NodeKind) -> Option<&'static str> {
    match kind {
        NodeKind::Artboard(artboard) => {
            if !positive_size(artboard.size()) {
                Some("artboard size")
            } else if !artboard.background().is_none_or(valid_paint) {
                Some("background")
            } else {
                None
            }
        }
        NodeKind::Group(_) | NodeKind::Unknown(_) => None,
        NodeKind::Shape(shape) => {
            if !size(shape.size()) {
                Some("shape size")
            } else if !geometry(shape.geometry()) {
                Some("geometry")
            } else if !shape.fill().is_none_or(valid_paint) {
                Some("fill")
            } else if !shape.stroke().is_none_or(valid_stroke) {
                Some("stroke")
            } else {
                None
            }
        }
        NodeKind::Image(image) => (!size(image.size())).then_some("image size"),
        NodeKind::Text(text) => {
            let style = text.style();
            let fixed_width = match text.box_mode() {
                TextBoxMode::FixedWidth { width } => Some(width),
                TextBoxMode::AutoWidth => None,
            };
            if fixed_width.is_some_and(|w| !in_range(w, f64::MIN_POSITIVE, MAX_COORDINATE)) {
                Some("text width")
            } else if !(100..=900).contains(&style.weight()) {
                Some("text weight")
            } else if !in_range(style.size(), 1.0, 2000.0) {
                Some("text size")
            } else if !valid_paint(style.fill()) {
                Some("text fill")
            } else {
                None
            }
        }
    }
}

/// Whether a node's common and kind values satisfy I-6 and its transform I-7.
pub(crate) fn node_values_valid(node: &Node) -> bool {
    valid_transform(node.transform())
        && valid_opacity(node.opacity())
        && kind_problem(node.kind()).is_none()
}

/// A text box mode with a positive, finite width (I-6).
pub(crate) fn valid_box_mode(mode: TextBoxMode) -> bool {
    match mode {
        TextBoxMode::FixedWidth { width } => in_range(width, f64::MIN_POSITIVE, MAX_COORDINATE),
        TextBoxMode::AutoWidth => true,
    }
}

/// A text style with weight, size and fill in range (I-6).
pub(crate) fn valid_text_style(style: &TextStyle) -> bool {
    (100..=900).contains(&style.weight())
        && in_range(style.size(), 1.0, 2000.0)
        && valid_paint(style.fill())
}

/// Opacity in `0.0..=1.0` (I-6).
pub(crate) fn valid_opacity(opacity: f32) -> bool {
    (0.0..=1.0).contains(&opacity)
}

/// A transform with finite coefficients (I-6) that is invertible (I-7).
pub(crate) fn valid_transform(transform: Affine) -> bool {
    transform.as_coeffs().iter().all(|&v| finite(v)) && invertible(transform)
}

pub(crate) fn finite(v: f64) -> bool {
    v.is_finite() && v.abs() <= MAX_COORDINATE
}

/// `v` is finite and within `min..=max` (which lie within ±1e9).
pub(crate) fn in_range(v: f64, min: f64, max: f64) -> bool {
    finite(v) && (min..=max).contains(&v)
}

pub(crate) fn size(s: Size) -> bool {
    in_range(s.width, 0.0, MAX_COORDINATE) && in_range(s.height, 0.0, MAX_COORDINATE)
}

pub(crate) fn positive_size(s: Size) -> bool {
    in_range(s.width, f64::MIN_POSITIVE, MAX_COORDINATE)
        && in_range(s.height, f64::MIN_POSITIVE, MAX_COORDINATE)
}

pub(crate) fn valid_color(color: Color) -> bool {
    color.components().iter().all(|c| (0.0..=1.0).contains(c))
}

pub(crate) fn valid_paint(paint: &Paint) -> bool {
    match paint {
        Paint::Solid(color) => valid_color(*color),
    }
}

pub(crate) fn valid_stroke(stroke: &Stroke) -> bool {
    valid_paint(stroke.paint())
        && in_range(stroke.width(), 0.0, MAX_COORDINATE)
        && in_range(stroke.miter_limit(), 1.0, MAX_COORDINATE)
}

pub(crate) fn geometry(geometry: ShapeGeometry) -> bool {
    match geometry {
        ShapeGeometry::Rectangle { corner_radii } => corner_radii
            .iter()
            .all(|&r| in_range(r, 0.0, MAX_COORDINATE)),
        ShapeGeometry::Ellipse | ShapeGeometry::Line => true,
        ShapeGeometry::Polygon { sides } => (3..=64).contains(&sides),
        ShapeGeometry::Star {
            points,
            inner_ratio,
        } => (3..=64).contains(&points) && in_range(inner_ratio, 0.05, 0.95),
    }
}

/// I-7: a non-zero determinant and a finite inverse.
pub(crate) fn invertible(transform: Affine) -> bool {
    let det = transform.determinant();
    det != 0.0
        && det.is_finite()
        && transform
            .inverse()
            .as_coeffs()
            .iter()
            .all(|v| v.is_finite())
}

/// Violations grouped by invariant number, for tests.
#[cfg(test)]
fn numbers(result: &Result<(), ValidationError>) -> BTreeMap<u8, usize> {
    let mut map = BTreeMap::new();
    if let Err(error) = result {
        for violation in error.violations() {
            *map.entry(violation.invariant).or_insert(0) += 1;
        }
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::asset::{AssetHash, AssetRef};
    use crate::document::Page;
    use crate::id::SequentialIds;
    use crate::node::{ArtboardData, GroupData, ImageData, ShapeData, TextData, TextStyle};

    struct Fixture {
        ids: SequentialIds,
        doc: Document,
        page: PageId,
    }

    impl Fixture {
        fn new() -> Self {
            let mut ids = SequentialIds::new();
            let doc = Document::new(&mut ids, "Doc", "Page 1");
            let page = doc.pages()[0];
            Self { ids, doc, page }
        }

        fn id(&mut self) -> NodeId {
            NodeId::generate(&mut self.ids)
        }

        fn group(&mut self, parent: ParentRef) -> NodeId {
            let id = self.id();
            self.doc.push_node(Node::new(
                id,
                parent,
                "Group",
                NodeKind::Group(GroupData::new()),
            ));
            id
        }

        fn shape(&mut self, parent: ParentRef, data: ShapeData) -> NodeId {
            let id = self.id();
            self.doc
                .push_node(Node::new(id, parent, "Shape", NodeKind::Shape(data)));
            id
        }

        fn on_page(&self) -> ParentRef {
            ParentRef::Page(self.page)
        }

        /// Exactly these invariant numbers, each with this many violations.
        fn assert_only(&self, expected: &[(u8, usize)]) {
            let result = self.doc.validate();
            assert_eq!(
                numbers(&result),
                expected.iter().copied().collect::<BTreeMap<_, _>>(),
                "{result:?}"
            );
        }

        fn assert_includes(&self, invariant: u8) {
            let result = self.doc.validate();
            assert!(numbers(&result).contains_key(&invariant), "{result:?}");
        }
    }

    fn rect(w: f64, h: f64) -> ShapeData {
        ShapeData::new(
            ShapeGeometry::Rectangle {
                corner_radii: [0.0; 4],
            },
            Size::new(w, h),
        )
    }

    #[test]
    fn a_valid_document_passes() {
        let mut f = Fixture::new();
        let artboard = f.id();
        f.doc.push_node(Node::new(
            artboard,
            f.on_page(),
            "Artboard",
            NodeKind::Artboard(ArtboardData::new(Size::new(100.0, 100.0))),
        ));
        let group = f.group(ParentRef::Node(artboard));
        f.shape(ParentRef::Node(group), rect(10.0, 0.0));
        let hash = AssetHash::from_bytes([1; 32]);
        f.doc.push_asset(AssetRef::new(hash, "image/png", 1));
        let image = f.id();
        f.doc.push_node(Node::new(
            image,
            f.on_page(),
            "Image",
            NodeKind::Image(ImageData::new(hash, Size::new(5.0, 5.0))),
        ));
        assert_eq!(f.doc.validate(), Ok(()));
    }

    // T-4: each invariant violated in isolation is reported with its number.
    #[test]
    fn t4_i1_child_whose_parent_points_elsewhere() {
        let mut f = Fixture::new();
        let other = PageId::generate(&mut f.ids);
        f.doc.push_page(Page::new(other, "Page 2"));
        let id = f.group(f.on_page());
        let moved = f
            .doc
            .node(id)
            .cloned()
            .expect("node")
            .with_parent(ParentRef::Page(other));
        f.doc.insert_unlinked(moved);
        f.assert_only(&[(1, 1)]);
    }

    #[test]
    fn t4_i1_dangling_child_id() {
        let mut f = Fixture::new();
        let group = f.group(f.on_page());
        let ghost = f.group(ParentRef::Node(group));
        f.doc.remove_unlinked(ghost);
        f.assert_only(&[(1, 1)]);
    }

    #[test]
    fn t4_i2_node_listed_twice_or_not_at_all() {
        let mut f = Fixture::new();
        let twice = f.group(f.on_page());
        let node = f.doc.node(twice).cloned().expect("node");
        f.doc.push_node(node);
        f.assert_only(&[(2, 1)]);

        let mut f = Fixture::new();
        let orphan = f.id();
        f.doc.insert_unlinked(Node::new(
            orphan,
            f.on_page(),
            "Orphan",
            NodeKind::Group(GroupData::new()),
        ));
        f.assert_only(&[(2, 1)]);
    }

    #[test]
    fn t4_i3_parent_cycle() {
        let mut f = Fixture::new();
        let a = f.group(f.on_page());
        let b = f.group(ParentRef::Node(a));
        let a_under_b = f
            .doc
            .node(a)
            .cloned()
            .expect("a")
            .with_parent(ParentRef::Node(b));
        f.doc.push_node(a_under_b);
        f.assert_includes(3);
    }

    #[test]
    fn t4_i4_child_of_a_leaf() {
        let mut f = Fixture::new();
        let leaf = f.shape(f.on_page(), rect(1.0, 1.0));
        let child = f.id();
        f.doc.insert_unlinked(Node::new(
            child,
            ParentRef::Node(leaf),
            "Child",
            NodeKind::Group(GroupData::new()),
        ));
        f.assert_includes(4);
    }

    #[test]
    fn t4_i5_nested_artboard() {
        let mut f = Fixture::new();
        let group = f.group(f.on_page());
        let artboard = f.id();
        f.doc.push_node(Node::new(
            artboard,
            ParentRef::Node(group),
            "Artboard",
            NodeKind::Artboard(ArtboardData::new(Size::new(1.0, 1.0))),
        ));
        f.assert_only(&[(5, 1)]);
    }

    #[test]
    fn t4_i6_values_out_of_range() {
        type Case = Box<dyn Fn(&mut Fixture)>;
        let cases: Vec<Case> = vec![
            Box::new(|f| f.doc.set_dpi(0.0)),
            Box::new(|f| {
                let p = f.on_page();
                f.shape(p, rect(f64::NAN, 1.0));
            }),
            Box::new(|f| {
                let p = f.on_page();
                f.shape(p, rect(-1.0, 1.0));
            }),
            Box::new(|f| {
                let id = f.id();
                let p = f.on_page();
                f.doc.push_node(
                    Node::new(id, p, "G", NodeKind::Group(GroupData::new()))
                        .with_transform(Affine::translate((2e9, 0.0))),
                );
            }),
            Box::new(|f| {
                let id = f.id();
                let p = f.on_page();
                f.doc.push_node(
                    Node::new(id, p, "G", NodeKind::Group(GroupData::new())).with_opacity(1.5),
                );
            }),
            Box::new(|f| {
                let id = f.id();
                let p = f.on_page();
                f.doc.push_node(Node::new(
                    id,
                    p,
                    "A",
                    NodeKind::Artboard(ArtboardData::new(Size::new(0.0, 10.0))),
                ));
            }),
            Box::new(|f| {
                let p = f.on_page();
                f.shape(
                    p,
                    ShapeData::new(ShapeGeometry::Polygon { sides: 2 }, Size::new(1.0, 1.0)),
                );
            }),
            Box::new(|f| {
                let p = f.on_page();
                let star = ShapeGeometry::Star {
                    points: 5,
                    inner_ratio: 0.99,
                };
                f.shape(p, ShapeData::new(star, Size::new(1.0, 1.0)));
            }),
            Box::new(|f| {
                let p = f.on_page();
                let radii = ShapeGeometry::Rectangle {
                    corner_radii: [0.0, -1.0, 0.0, 0.0],
                };
                f.shape(p, ShapeData::new(radii, Size::new(1.0, 1.0)));
            }),
            Box::new(|f| {
                let p = f.on_page();
                let bad = Paint::Solid(Color::new(1.2, 0.0, 0.0, 1.0));
                f.shape(p, rect(1.0, 1.0).with_fill(Some(bad)));
            }),
            Box::new(|f| {
                let p = f.on_page();
                let stroke = Stroke::new(Paint::Solid(Color::BLACK), 1.0).with_miter_limit(0.5);
                f.shape(p, rect(1.0, 1.0).with_stroke(Some(stroke)));
            }),
            Box::new(|f| {
                let id = f.id();
                let p = f.on_page();
                let text = TextData::new("Hi", TextStyle::new("Inter").with_weight(950));
                f.doc.push_node(Node::new(id, p, "T", NodeKind::Text(text)));
            }),
            Box::new(|f| {
                let id = f.id();
                let p = f.on_page();
                let text = TextData::new("Hi", TextStyle::new("Inter"))
                    .with_box_mode(TextBoxMode::FixedWidth { width: 0.0 });
                f.doc.push_node(Node::new(id, p, "T", NodeKind::Text(text)));
            }),
        ];
        for (index, case) in cases.iter().enumerate() {
            let mut f = Fixture::new();
            case(&mut f);
            let result = f.doc.validate();
            assert_eq!(
                numbers(&result),
                BTreeMap::from([(6, 1)]),
                "case {index}: {result:?}"
            );
        }
    }

    #[test]
    fn t4_i7_singular_transform() {
        let mut f = Fixture::new();
        let id = f.id();
        let p = f.on_page();
        f.doc.push_node(
            Node::new(id, p, "G", NodeKind::Group(GroupData::new()))
                .with_transform(Affine::scale(0.0)),
        );
        f.assert_only(&[(7, 1)]);
    }

    #[test]
    fn t4_i8_missing_asset() {
        let mut f = Fixture::new();
        let id = f.id();
        let p = f.on_page();
        let image = ImageData::new(AssetHash::from_bytes([3; 32]), Size::new(1.0, 1.0));
        f.doc
            .push_node(Node::new(id, p, "Image", NodeKind::Image(image)));
        f.assert_only(&[(8, 1)]);
    }

    // SPEC-IMG-001 T-15: a stack that breaks FR-15 is I-12.
    #[test]
    fn t15_i12_adjustment_stack_structure() {
        use crate::adjust::{AdjustmentId, AdjustmentInstance, MAX_ADJUSTMENTS};
        let mut f = Fixture::new();
        let hash = AssetHash::from_bytes([3; 32]);
        f.doc
            .push_asset(crate::asset::AssetRef::new(hash, "image/png", 1));
        let id = f.id();
        let p = f.on_page();
        let one = AdjustmentInstance::new(AdjustmentId::new("a.b").unwrap());
        let image =
            ImageData::new(hash, Size::new(1.0, 1.0))
                .with_adjustments(vec![one; MAX_ADJUSTMENTS + 1]);
        f.doc
            .push_node(Node::new(id, p, "Image", NodeKind::Image(image)));
        f.assert_only(&[(12, 1)]);
    }

    // SPEC-EDT-011 T-1: a repeated guide ID, too many guides and a position
    // out of range are I-13, once per page.
    #[test]
    fn t1_i13_guides() {
        use crate::guide::{Guide, GuideAxis, MAX_GUIDES_PER_PAGE};
        use crate::id::GuideId;
        let one = |raw, position| Guide::new(GuideId::from_raw(raw), GuideAxis::Vertical, position);
        let cases = [
            vec![one(1, 0.0), one(1, 5.0)],
            vec![one(1, f64::NAN)],
            vec![one(1, 2e9)],
            (0..=MAX_GUIDES_PER_PAGE)
                .map(|i| one(u128::try_from(i).expect("small") + 1, 0.0))
                .collect(),
        ];
        for guides in cases {
            let mut f = Fixture::new();
            f.doc.page_data.get_mut(&f.page).expect("page").guides = guides;
            f.assert_only(&[(13, 1)]);
        }
        let mut f = Fixture::new();
        f.doc.page_data.get_mut(&f.page).expect("page").guides =
            vec![one(1, 0.0), one(2, 0.0), one(3, -1e9)];
        f.assert_only(&[]);
    }

    #[test]
    fn t4_i9_no_pages() {
        let mut f = Fixture::new();
        f.doc.clear_pages();
        f.assert_only(&[(9, 1)]);
    }

    #[test]
    fn t4_i10_depth_and_count_limits() {
        let mut f = Fixture::new();
        let a = f.group(f.on_page());
        let b = f.group(ParentRef::Node(a));
        f.group(ParentRef::Node(b));
        let shallow = Limits {
            max_depth: 2,
            max_nodes: 100,
        };
        let few = Limits {
            max_depth: 64,
            max_nodes: 2,
        };
        assert_eq!(
            numbers(&f.doc.validate_with(&shallow)),
            BTreeMap::from([(10, 1)])
        );
        assert_eq!(
            numbers(&f.doc.validate_with(&few)),
            BTreeMap::from([(10, 1)])
        );
        assert_eq!(f.doc.validate(), Ok(()));
    }

    #[test]
    fn t4_i11_page_list_and_page_data_disagree() {
        let mut f = Fixture::new();
        let page = f.doc.page(f.page).cloned().expect("page");
        f.doc.push_page(page);
        f.assert_only(&[(11, 1)]);

        let mut f = Fixture::new();
        let second = PageId::generate(&mut f.ids);
        f.doc.push_page(Page::new(second, "Page 2"));
        f.doc.remove_page_data(second);
        f.assert_only(&[(11, 1)]);
    }

    #[test]
    fn t4_several_violations_are_all_reported_in_a_deterministic_order() {
        let mut f = Fixture::new();
        f.doc.set_dpi(-1.0);
        let group = f.group(f.on_page());
        let artboard = f.id();
        f.doc.push_node(
            Node::new(
                artboard,
                ParentRef::Node(group),
                "Artboard",
                NodeKind::Artboard(ArtboardData::new(Size::new(1.0, 1.0))),
            )
            .with_opacity(-1.0),
        );
        let orphan_low = NodeId::from_raw(1000);
        let orphan_high = NodeId::from_raw(2000);
        for orphan in [orphan_high, orphan_low] {
            f.doc.insert_unlinked(Node::new(
                orphan,
                f.on_page(),
                "Orphan",
                NodeKind::Group(GroupData::new()),
            ));
        }
        let first = f.doc.validate().expect_err("invalid");
        let again = f.doc.validate().expect_err("invalid");
        assert_eq!(first, again);
        let summary: Vec<(u8, Subject)> = first
            .violations()
            .iter()
            .map(|v| (v.invariant, v.subject))
            .collect();
        assert_eq!(
            summary,
            [
                (6, Subject::Document),
                (5, Subject::Node(artboard)),
                (6, Subject::Node(artboard)),
                (2, Subject::Node(orphan_low)),
                (2, Subject::Node(orphan_high)),
            ]
        );
        assert_eq!(ValidationError::CODE, "document.invalid");
        assert_eq!(first.to_string(), "document.invalid: 5 violation(s)");
    }
}
