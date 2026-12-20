//! The `document.json` encoding of the project file (SPEC-ENG-004 section 6).
//!
//! [`document_to_value`] writes a document as one JSON value: pages and
//! container nodes nest their children in `children` arrays, back to front,
//! and a node's parent is implied by where it is nested. Node members are those
//! of the op format (SPEC-ENG-002), without `parent`, so defaults are omitted
//! the same way. [`document_from_value`] reads such a value back.
//!
//! Members this build does not know are kept: on the document, on pages and on
//! nodes of known kinds in their unknown members, and on nodes of unknown
//! kinds in their [`UnknownKind`](crate::UnknownKind) data. Both are written
//! back as members of the same object. Out-of-range cosmetic values are
//! clamped and reported; structural problems fail validation (section 9).
//!
//! Conversion goes through [`serde_json::Value`], the tree that migrations
//! (`chromavel-io`) work on. Objects are ordered by key.

use std::collections::{BTreeMap, HashMap};
use std::fmt;

use serde_json::{Map, Value};

use crate::asset::{AssetHash, AssetRef};
use crate::document::{ColorSpace, Document, FixedState, Page, Revision};
use crate::extension::{ExtensionMap, UnknownMembers};
use crate::guide::{Guide, GuideAxis, MAX_GUIDES_PER_PAGE};
use crate::id::{DocumentId, GuideId, NodeId, PageId};
use crate::node::{Node, NodeKind, ParentRef, ShapeGeometry};
use crate::paint::{Color, Paint, Stroke};
use crate::validate::{Limits, Subject, ValidationError};

/// Members of every node object.
const COMMON_MEMBERS: &[&str] = &[
    "id",
    "name",
    "kind",
    "transform",
    "opacity",
    "blend_mode",
    "visible",
    "locked",
    "extensions",
];

/// The members of a node of a known kind besides [`COMMON_MEMBERS`], or `None`
/// for a kind this build does not know.
fn kind_members(kind: &str) -> Option<&'static [&'static str]> {
    match kind {
        "artboard" => Some(&["size", "background", "clip_content", "children"]),
        "group" => Some(&["children"]),
        "shape" => Some(&["geometry", "size", "fill", "stroke"]),
        "image" => Some(&["asset", "size", "adjustments"]),
        "text" => Some(&["content", "style", "box", "align"]),
        _ => None,
    }
}

/// The `color_space` value of sRGB.
const SRGB: &str = "srgb";

/// What [`document_from_value`] noticed while reading a valid document.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DecodeReport {
    /// Nodes of kinds this build does not know, with their `kind` tag, in tree order.
    pub unknown_kinds: Vec<(NodeId, String)>,
    /// Members this build does not know, kept for saving, with what they are on.
    pub unknown_members: Vec<(Subject, String)>,
    /// Cosmetic values that were out of range and were clamped: the node and
    /// the property.
    pub clamped: Vec<(NodeId, &'static str)>,
}

impl DecodeReport {
    /// Whether nothing was noticed.
    #[must_use]
    pub fn is_clean(&self) -> bool {
        self.unknown_kinds.is_empty() && self.unknown_members.is_empty() && self.clamped.is_empty()
    }
}

/// A document read by [`document_from_value`].
#[derive(Debug, Clone, PartialEq)]
pub struct Decoded {
    /// The document; it satisfies every invariant.
    pub document: Document,
    /// What was noticed on the way.
    pub report: DecodeReport,
}

/// Why a value is not a document.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum DecodeError {
    /// A member is missing or has the wrong type or form, or a limit is exceeded.
    #[error("{0}")]
    Schema(SchemaError),
    /// The document breaks invariants of SPEC-ENG-001.
    #[error(transparent)]
    Invalid(ValidationError),
}

/// A member that is missing or has the wrong type or form, with where it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SchemaError {
    /// Innermost segment first.
    path: Vec<Segment>,
    message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Segment {
    Key(&'static str),
    Index(usize),
}

impl SchemaError {
    fn new(message: impl Into<String>) -> Self {
        Self {
            path: Vec::new(),
            message: message.into(),
        }
    }

    /// The error one level up, under the member `key`.
    fn at(mut self, key: &'static str) -> Self {
        self.path.push(Segment::Key(key));
        self
    }

    /// The error one level up, at array index `index`.
    fn at_index(mut self, index: usize) -> Self {
        self.path.push(Segment::Index(index));
        self
    }

    /// Where the problem is, such as `pages[0].children[2].size`; empty for
    /// the document object itself.
    #[must_use]
    pub fn path(&self) -> String {
        let mut out = String::new();
        for segment in self.path.iter().rev() {
            match segment {
                Segment::Key(key) => {
                    if !out.is_empty() {
                        out.push('.');
                    }
                    out.push_str(key);
                }
                Segment::Index(index) => {
                    out.push('[');
                    out.push_str(&index.to_string());
                    out.push(']');
                }
            }
        }
        out
    }

    /// What is wrong; not localized.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for SchemaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let path = self.path();
        if path.is_empty() {
            write!(f, "{}", self.message)
        } else {
            write!(f, "{path}: {}", self.message)
        }
    }
}

impl From<serde_json::Error> for SchemaError {
    fn from(error: serde_json::Error) -> Self {
        Self::new(error.to_string())
    }
}

/// Writes `doc` as the value of `document.json`.
///
/// # Errors
///
/// When a value cannot be represented in JSON; a document that satisfies its
/// invariants always can.
pub fn document_to_value(doc: &Document) -> Result<Value, serde_json::Error> {
    let mut map = members(&doc.unknown);
    map.insert("id".into(), serde_json::to_value(doc.id)?);
    map.insert("name".into(), Value::String(doc.name.clone()));
    let ColorSpace::Srgb = doc.color_space;
    map.insert("color_space".into(), Value::String(SRGB.into()));
    if doc.dpi.to_bits() != Document::DEFAULT_DPI.to_bits() {
        map.insert("dpi".into(), serde_json::to_value(doc.dpi)?);
    }
    if !doc.assets.is_empty() {
        let mut assets = Map::new();
        for (hash, asset) in &doc.assets {
            let mut entry = serde_json::to_value(asset)?;
            if let Value::Object(entry) = &mut entry {
                entry.remove("hash");
            }
            assets.insert(hash.to_string(), entry);
        }
        map.insert("assets".into(), Value::Object(assets));
    }
    let pages = doc
        .pages
        .iter()
        .filter_map(|id| doc.page_data.get(id))
        .map(|page| page_to_value(doc, page))
        .collect::<Result<Vec<_>, _>>()?;
    map.insert("pages".into(), Value::Array(pages));
    if !doc.extensions.is_empty() {
        map.insert("extensions".into(), serde_json::to_value(&doc.extensions)?);
    }
    Ok(Value::Object(map))
}

fn page_to_value(doc: &Document, page: &Page) -> Result<Value, serde_json::Error> {
    let mut map = members(&page.unknown);
    map.insert("id".into(), serde_json::to_value(page.id)?);
    map.insert("name".into(), Value::String(page.name.clone()));
    if !page.children.is_empty() {
        map.insert("children".into(), children_to_value(doc, &page.children)?);
    }
    if !page.guides.is_empty() {
        let guides = page
            .guides
            .iter()
            .map(guide_to_value)
            .collect::<Result<Vec<_>, _>>()?;
        map.insert("guides".into(), Value::Array(guides));
    }
    if !page.extensions.is_empty() {
        map.insert("extensions".into(), serde_json::to_value(&page.extensions)?);
    }
    Ok(Value::Object(map))
}

/// A guide object: its members, and the members this build does not know
/// (SPEC-EDT-011 FR-19).
fn guide_to_value(guide: &Guide) -> Result<Value, serde_json::Error> {
    let mut map = members(&guide.unknown);
    map.insert("id".into(), serde_json::to_value(guide.id)?);
    map.insert("axis".into(), serde_json::to_value(guide.axis)?);
    map.insert("position".into(), serde_json::to_value(guide.position)?);
    Ok(Value::Object(map))
}

fn children_to_value(doc: &Document, children: &[NodeId]) -> Result<Value, serde_json::Error> {
    children
        .iter()
        .filter_map(|id| doc.nodes.get(id))
        .map(|node| node_to_value(doc, node))
        .collect::<Result<Vec<_>, _>>()
        .map(Value::Array)
}

fn node_to_value(doc: &Document, node: &Node) -> Result<Value, serde_json::Error> {
    // Preserved members first, so that a known member wins a clash.
    let mut map = members(&node.unknown);
    if let NodeKind::Unknown(kind) = &node.kind {
        map.extend(kind.data.iter().map(|(k, v)| (k.clone(), v.clone())));
    }
    if let Value::Object(own) = serde_json::to_value(node)? {
        for (key, value) in own {
            // Implied by nesting, written nested below, or merged above.
            if !matches!(
                key.as_str(),
                "parent" | "children" | "unknown" | "unknown_kind" | "data"
            ) {
                map.insert(key, value);
            }
        }
    }
    if let NodeKind::Unknown(kind) = &node.kind {
        map.insert("kind".into(), Value::String(kind.kind.clone()));
    }
    if !node.children().is_empty() {
        map.insert("children".into(), children_to_value(doc, node.children())?);
    }
    Ok(Value::Object(map))
}

fn members(preserved: &UnknownMembers) -> Map<String, Value> {
    preserved
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect()
}

/// Reads a document from the value of `document.json`, already migrated to
/// the current version, and validates it with `limits`.
///
/// # Errors
///
/// [`DecodeError::Schema`] when a member is missing or malformed, or when the
/// node depth or count exceeds `limits` (checked while reading, so that the
/// work stays bounded); [`DecodeError::Invalid`] when the document breaks its
/// invariants.
pub fn document_from_value(value: Value, limits: &Limits) -> Result<Decoded, DecodeError> {
    let mut reader = Reader {
        limits,
        nodes: HashMap::default(),
        report: DecodeReport::default(),
    };
    let document = reader.document(value).map_err(DecodeError::Schema)?;
    document
        .validate_with(limits)
        .map_err(DecodeError::Invalid)?;
    Ok(Decoded {
        document,
        report: reader.report,
    })
}

struct Reader<'a> {
    limits: &'a Limits,
    nodes: HashMap<NodeId, Node, FixedState>,
    report: DecodeReport,
}

impl Reader<'_> {
    fn document(&mut self, value: Value) -> Result<Document, SchemaError> {
        let mut map = object(value, "the document must be an object")?;
        let id: DocumentId = required(&mut map, "id")?;
        let name: String = required(&mut map, "name")?;
        let color_space = match map.remove("color_space") {
            None => ColorSpace::Srgb,
            Some(Value::String(text)) if text == SRGB => ColorSpace::Srgb,
            Some(_) => {
                return Err(SchemaError::new("unsupported color space").at("color_space"));
            }
        };
        let dpi: f64 = optional(&mut map, "dpi")?.unwrap_or(Document::DEFAULT_DPI);
        let assets = match map.remove("assets") {
            None => BTreeMap::new(),
            Some(value) => assets(value).map_err(|e| e.at("assets"))?,
        };
        let extensions: ExtensionMap = optional(&mut map, "extensions")?.unwrap_or_default();
        let Some(pages_value) = map.remove("pages") else {
            return Err(SchemaError::new("missing member `pages`"));
        };
        let Value::Array(list) = pages_value else {
            return Err(SchemaError::new("expected an array").at("pages"));
        };
        let mut pages = Vec::with_capacity(list.len());
        let mut page_data = HashMap::default();
        for (index, value) in list.into_iter().enumerate() {
            let page = self
                .page(value)
                .map_err(|e| e.at_index(index).at("pages"))?;
            pages.push(page.id);
            // A page listed twice keeps its first data; validation reports it.
            page_data.entry(page.id).or_insert(page);
        }
        self.note_unknown(Subject::Document, &map);
        Ok(Document {
            id,
            revision: Revision::default(),
            name,
            color_space,
            dpi,
            pages,
            page_data,
            nodes: std::mem::take(&mut self.nodes),
            assets,
            extensions,
            unknown: map.into_iter().collect(),
        })
    }

    fn page(&mut self, value: Value) -> Result<Page, SchemaError> {
        let mut map = object(value, "a page must be an object")?;
        let id: PageId = required(&mut map, "id")?;
        let name: String = required(&mut map, "name")?;
        let extensions: ExtensionMap = optional(&mut map, "extensions")?.unwrap_or_default();
        let children = match map.remove("children") {
            None => Vec::new(),
            Some(value) => self
                .children(value, ParentRef::Page(id), 1)
                .map_err(|e| e.at("children"))?,
        };
        let guides = match map.remove("guides") {
            None => Vec::new(),
            Some(value) => guides(value).map_err(|e| e.at("guides"))?,
        };
        self.note_unknown(Subject::Page(id), &map);
        Ok(Page {
            id,
            name,
            children,
            guides,
            extensions,
            unknown: map.into_iter().collect(),
        })
    }

    /// Reads a `children` array whose nodes have depth `depth`.
    fn children(
        &mut self,
        value: Value,
        parent: ParentRef,
        depth: usize,
    ) -> Result<Vec<NodeId>, SchemaError> {
        let Value::Array(list) = value else {
            return Err(SchemaError::new("expected an array"));
        };
        if depth > self.limits.max_depth {
            return Err(SchemaError::new(format!(
                "nodes nested deeper than {}",
                self.limits.max_depth
            )));
        }
        let mut ids = Vec::with_capacity(list.len());
        for (index, value) in list.into_iter().enumerate() {
            let id = self
                .node(value, parent, depth)
                .map_err(|e| e.at_index(index))?;
            ids.push(id);
        }
        Ok(ids)
    }

    fn node(
        &mut self,
        value: Value,
        parent: ParentRef,
        depth: usize,
    ) -> Result<NodeId, SchemaError> {
        if self.nodes.len() >= self.limits.max_nodes {
            return Err(SchemaError::new(format!(
                "more than {} nodes",
                self.limits.max_nodes
            )));
        }
        let mut map = object(value, "a node must be an object")?;
        let id: NodeId = required_ref(&map, "id")?;
        let tag = match map.get("kind") {
            Some(Value::String(tag)) => tag.clone(),
            Some(_) => return Err(SchemaError::new("expected a string").at("kind")),
            None => return Err(SchemaError::new("missing member `kind`")),
        };
        let known = kind_members(&tag);
        let mut own = Map::new();
        for &member in COMMON_MEMBERS.iter().chain(known.unwrap_or(&[])) {
            if member != "children"
                && let Some(value) = map.remove(member)
            {
                own.insert(member.into(), value);
            }
        }
        // An unknown kind has nodes in `children` only when it is an array of objects.
        let children_value = match known {
            Some(members) if members.contains(&"children") => map.remove("children"),
            Some(_) => None,
            None => match map.get("children") {
                Some(Value::Array(list)) if list.iter().all(Value::is_object) => {
                    map.remove("children")
                }
                _ => None,
            },
        };
        let children = match children_value {
            None => Vec::new(),
            Some(value) => self
                .children(value, ParentRef::Node(id), depth + 1)
                .map_err(|e| e.at("children"))?,
        };
        own.insert("parent".into(), serde_json::to_value(parent)?);
        own.insert("children".into(), serde_json::to_value(&children)?);
        if known.is_none() {
            own.insert("kind".into(), Value::String("unknown".into()));
            own.insert("unknown_kind".into(), Value::String(tag.clone()));
            own.insert("data".into(), Value::Object(std::mem::take(&mut map)));
        }
        let mut node: Node = serde_json::from_value(Value::Object(own))?;
        if let NodeKind::Image(image) = &node.kind
            && let Some(problem) = crate::adjust::stack_problem(image.adjustments())
        {
            return Err(SchemaError::new(problem).at("adjustments"));
        }
        if known.is_some() {
            self.note_unknown(Subject::Node(id), &map);
            node.unknown = map.into_iter().collect();
        } else {
            self.report.unknown_kinds.push((id, tag));
        }
        self.clamp(&mut node);
        // A node listed twice keeps its first data; validation reports it.
        self.nodes.entry(id).or_insert(node);
        Ok(id)
    }

    fn note_unknown(&mut self, subject: Subject, map: &Map<String, Value>) {
        self.report
            .unknown_members
            .extend(map.keys().map(|key| (subject, key.clone())));
    }

    /// Clamps the cosmetic values of `node` into range, reporting each property.
    fn clamp(&mut self, node: &mut Node) {
        let id = node.id;
        let mut clamped = Vec::new();
        if let Some(opacity) = clamp_f32(node.opacity, 0.0, 1.0) {
            node.opacity = opacity;
            clamped.push("opacity");
        }
        match &mut node.kind {
            NodeKind::Artboard(artboard) => {
                if artboard.background.as_mut().is_some_and(clamp_paint) {
                    clamped.push("background");
                }
            }
            NodeKind::Shape(shape) => {
                if clamp_geometry(&mut shape.geometry) {
                    clamped.push("geometry");
                }
                if shape.fill.as_mut().is_some_and(clamp_paint) {
                    clamped.push("fill");
                }
                if shape.stroke.as_mut().is_some_and(clamp_stroke) {
                    clamped.push("stroke");
                }
            }
            NodeKind::Text(text) => {
                let style = &mut text.style;
                let weight = style.weight().clamp(100, 900);
                if weight != style.weight() {
                    *style = style.clone().with_weight(weight);
                    clamped.push("style.weight");
                }
                if let Some(size) = clamp_f64(style.size(), 1.0, 2000.0) {
                    *style = style.clone().with_size(size);
                    clamped.push("style.size");
                }
                let mut fill = style.fill().clone();
                if clamp_paint(&mut fill) {
                    *style = style.clone().with_fill(fill);
                    clamped.push("style.fill");
                }
            }
            NodeKind::Group(_) | NodeKind::Image(_) | NodeKind::Unknown(_) => {}
        }
        self.report
            .clamped
            .extend(clamped.into_iter().map(|property| (id, property)));
    }
}

/// `value` clamped into `min..=max`, or `None` when it is already in range.
fn clamp_f32(value: f32, min: f32, max: f32) -> Option<f32> {
    let clamped = value.clamp(min, max);
    (clamped.to_bits() != value.to_bits()).then_some(clamped)
}

/// `value` clamped into `min..=max`, or `None` when it is already in range.
fn clamp_f64(value: f64, min: f64, max: f64) -> Option<f64> {
    let clamped = value.clamp(min, max);
    (clamped.to_bits() != value.to_bits()).then_some(clamped)
}

/// Clamps the color components of `paint` into `0.0..=1.0`; whether any changed.
fn clamp_paint(paint: &mut Paint) -> bool {
    match paint {
        Paint::Solid(color) => {
            let components = color.components();
            let clamped = components.map(|c| c.clamp(0.0, 1.0));
            if clamped.map(f32::to_bits) == components.map(f32::to_bits) {
                return false;
            }
            let [r, g, b, a] = clamped;
            *color = Color::new(r, g, b, a);
            true
        }
    }
}

/// Clamps the paint, a negative width and a miter limit below 1; whether any changed.
fn clamp_stroke(stroke: &mut Stroke) -> bool {
    let mut paint = stroke.paint().clone();
    let paint_changed = clamp_paint(&mut paint);
    let width = clamp_f64(stroke.width(), 0.0, f64::MAX);
    let miter = clamp_f64(stroke.miter_limit(), 1.0, f64::MAX);
    if !paint_changed && width.is_none() && miter.is_none() {
        return false;
    }
    *stroke = Stroke::new(paint, width.unwrap_or(stroke.width()))
        .with_cap(stroke.cap())
        .with_join(stroke.join())
        .with_miter_limit(miter.unwrap_or(stroke.miter_limit()));
    true
}

/// Clamps negative radii, side and point counts and the star ratio; whether any changed.
fn clamp_geometry(geometry: &mut ShapeGeometry) -> bool {
    let before = *geometry;
    match geometry {
        ShapeGeometry::Rectangle { corner_radii } => {
            for radius in corner_radii.iter_mut() {
                *radius = radius.max(0.0);
            }
        }
        ShapeGeometry::Ellipse | ShapeGeometry::Line => {}
        ShapeGeometry::Polygon { sides } => *sides = (*sides).clamp(3, 64),
        ShapeGeometry::Star {
            points,
            inner_ratio,
        } => {
            *points = (*points).clamp(3, 64);
            *inner_ratio = inner_ratio.clamp(0.05, 0.95);
        }
    }
    *geometry != before
}

fn assets(value: Value) -> Result<BTreeMap<AssetHash, AssetRef>, SchemaError> {
    let map = object(value, "expected an object")?;
    let mut out = BTreeMap::new();
    for (key, value) in map {
        let hash: AssetHash = key
            .parse()
            .map_err(|_| SchemaError::new(format!("asset key `{key}` is not a SHA-256 hash")))?;
        let mut entry = object(value, "an asset entry must be an object")?;
        entry.insert("hash".into(), Value::String(key));
        let asset: AssetRef = serde_json::from_value(Value::Object(entry))?;
        out.insert(hash, asset);
    }
    Ok(out)
}

/// Reads a page's `guides` array (SPEC-EDT-011 FR-17, FR-19, TR-7). A guide
/// keeps members this build does not know; a repeated ID, a position that is
/// not finite or beyond 1e9, an unknown axis and more than
/// [`MAX_GUIDES_PER_PAGE`] guides are schema errors.
fn guides(value: Value) -> Result<Vec<Guide>, SchemaError> {
    let Value::Array(list) = value else {
        return Err(SchemaError::new("expected an array"));
    };
    if list.len() > MAX_GUIDES_PER_PAGE {
        return Err(SchemaError::new(format!(
            "more than {MAX_GUIDES_PER_PAGE} guides"
        )));
    }
    let mut guides: Vec<Guide> = Vec::with_capacity(list.len());
    for (index, value) in list.into_iter().enumerate() {
        let guide = (|| {
            let mut map = object(value, "a guide must be an object")?;
            let id: GuideId = required(&mut map, "id")?;
            let axis: GuideAxis = required(&mut map, "axis")?;
            let position: f64 = required(&mut map, "position")?;
            if !crate::guide::valid_position(position) {
                return Err(SchemaError::new("position out of range").at("position"));
            }
            if guides.iter().any(|other| other.id == id) {
                return Err(SchemaError::new("guide ID listed twice").at("id"));
            }
            Ok(Guide::new(id, axis, position).with_unknown_members(map.into_iter().collect()))
        })()
        .map_err(|e: SchemaError| e.at_index(index))?;
        guides.push(guide);
    }
    Ok(guides)
}

fn object(value: Value, message: &str) -> Result<Map<String, Value>, SchemaError> {
    match value {
        Value::Object(map) => Ok(map),
        _ => Err(SchemaError::new(message)),
    }
}

/// Removes and reads the member `key`, which must be present.
fn required<T: serde::de::DeserializeOwned>(
    map: &mut Map<String, Value>,
    key: &'static str,
) -> Result<T, SchemaError> {
    let Some(value) = map.remove(key) else {
        return Err(SchemaError::new(format!("missing member `{key}`")));
    };
    serde_json::from_value(value).map_err(|e| SchemaError::from(e).at(key))
}

/// Reads the member `key`, which must be present, leaving it in place.
fn required_ref<T: serde::de::DeserializeOwned>(
    map: &Map<String, Value>,
    key: &'static str,
) -> Result<T, SchemaError> {
    let Some(value) = map.get(key) else {
        return Err(SchemaError::new(format!("missing member `{key}`")));
    };
    T::deserialize(value).map_err(|e| SchemaError::from(e).at(key))
}

/// Removes and reads the member `key`, if present.
fn optional<T: serde::de::DeserializeOwned>(
    map: &mut Map<String, Value>,
    key: &'static str,
) -> Result<Option<T>, SchemaError> {
    map.remove(key)
        .map(|value| serde_json::from_value(value).map_err(|e| SchemaError::from(e).at(key)))
        .transpose()
}

#[cfg(test)]
mod tests;
