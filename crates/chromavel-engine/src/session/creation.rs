//! Where new nodes go and what they look like (SPEC-EDT-004 FR-2 – FR-4,
//! FR-16, FR-19): pure functions shared by the creation tools and
//! `ImportImage`.

use chromavel_core::{
    Affine, Color, Document, Node, NodeId, NodeKind, PageId, Paint, ParentRef, Point, ShapeData,
    ShapeGeometry, Size, Stroke, TextBoxMode, TextData, TextStyle,
};
use chromavel_render::chromavel_text::DEFAULT_FAMILY;

/// Width and height of a node placed by a click or `Enter` (FR-14), and the
/// length of a placed line (FR-15).
pub const DEFAULT_SIZE: f64 = 100.0;

/// The smallest side of a drawn box and the shortest drawn line (FR-13, FR-15).
pub const MIN_SIZE: f64 = 1.0;

/// The placeholder content of a new text node (FR-19, KL-29).
pub const PLACEHOLDER_TEXT: &str = "Text";

/// FR-2, FR-3: the parent and child index for a node created at the page
/// point `at` of `page`: the frontmost visible, unlocked artboard containing
/// it, else the page; directly above the frontmost selected child of that
/// parent, else at its top.
#[must_use]
pub fn target(doc: &Document, page: PageId, at: Point, selection: &[NodeId]) -> (ParentRef, usize) {
    let parent = doc
        .children(ParentRef::Page(page))
        .iter()
        .rev()
        .copied()
        .find(|&id| artboard_contains(doc, id, at))
        .map_or(ParentRef::Page(page), ParentRef::Node);
    let children = doc.children(parent);
    let index = children
        .iter()
        .rposition(|child| selection.contains(child))
        .map_or(children.len(), |index| index + 1);
    (parent, index)
}

/// Whether `id` is a visible, unlocked artboard whose rectangle contains the
/// page point `at`.
fn artboard_contains(doc: &Document, id: NodeId, at: Point) -> bool {
    let Some(node) = doc.node(id) else {
        return false;
    };
    let NodeKind::Artboard(artboard) = node.kind() else {
        return false;
    };
    if !node.visible() || node.locked() {
        return false;
    }
    let Some(to_page) = doc.local_to_page(id).filter(invertible) else {
        return false;
    };
    let local = to_page.inverse() * at;
    let size = artboard.size();
    (0.0..=size.width).contains(&local.x) && (0.0..=size.height).contains(&local.y)
}

fn invertible(affine: &Affine) -> bool {
    affine.determinant().abs() > f64::EPSILON
}

/// FR-4: the local transform of a node in `parent` whose box the page-space
/// `frame` places.
#[must_use]
pub fn local_transform(doc: &Document, parent: ParentRef, frame: Affine) -> Affine {
    let to_page = match parent {
        ParentRef::Page(_) => Affine::IDENTITY,
        ParentRef::Node(id) => doc.local_to_page(id).unwrap_or(Affine::IDENTITY),
    };
    if invertible(&to_page) {
        to_page.inverse() * frame
    } else {
        frame
    }
}

/// FR-16: a shape of `geometry` and `size` with the default style: a solid
/// `#D9D9D9` fill, or for a line a 1-unit black stroke and no fill.
#[must_use]
pub fn default_shape(geometry: ShapeGeometry, size: Size) -> ShapeData {
    let line = matches!(geometry, ShapeGeometry::Line);
    let shape = ShapeData::new(geometry, size);
    if line {
        shape
            .with_fill(None)
            .with_stroke(Some(Stroke::new(Paint::Solid(Color::BLACK), 1.0)))
    } else {
        shape
            .with_fill(Some(Paint::Solid(Color::from_rgba8(
                0xD9, 0xD9, 0xD9, 0xFF,
            ))))
            .with_stroke(None)
    }
}

/// FR-19: placeholder text in the default family, regular, 32 units, black,
/// start-aligned, in `box_mode`.
#[must_use]
pub fn default_text(box_mode: TextBoxMode) -> TextData {
    TextData::new(PLACEHOLDER_TEXT, TextStyle::new(DEFAULT_FAMILY)).with_box_mode(box_mode)
}

/// A new node `id` named `name` in `parent`, with `kind`, its box placed on the
/// page by `frame` (FR-4).
#[must_use]
pub fn node(
    doc: &Document,
    id: NodeId,
    parent: ParentRef,
    name: &str,
    kind: NodeKind,
    frame: Affine,
) -> Node {
    Node::new(id, parent, name, kind).with_transform(local_transform(doc, parent, frame))
}

#[cfg(test)]
mod tests;
