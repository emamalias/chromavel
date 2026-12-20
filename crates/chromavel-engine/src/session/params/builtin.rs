//! The built-in parameter sets (SPEC-EDT-006 section 6), in registration
//! order: `layout`, `appearance`, `rectangle`, `polygon`, `star`, `text`,
//! `fill`, `stroke`.

use std::collections::BTreeSet;

use chromavel_core::{
    Affine, ArtboardPatch, Color, CommonPatch, KindPatch, Label, LineCap, LineJoin, Node, NodeId,
    NodeKind, Op, Paint, Point, PropPatch, ShapeGeometry, ShapePatch, Size, Stroke, TextAlign,
    TextPatch, TextStyle,
};
use chromavel_render::chromavel_text::{
    BUNDLED_FONTS, Coverage, DEFAULT_FAMILY, FontRegistry, FontSource, bundled_family,
};

use super::super::creation;
use super::super::transform::{self, OrientedBox};
use super::super::transform_commands::set_transform;
use super::{ParamContext, ParamRead, ParamRegistry, ParamSet, invalid};
use crate::protocol::{EngineError, ParamKind, ParamSchema, ParamSpec, ParamUnit, ParamValue};

/// The prefix of the built-in set and parameter IDs.
const PREFIX: &str = "chromavel.props.";

/// Registers the built-in sets.
pub(crate) fn register_builtin(registry: &mut ParamRegistry) {
    let sets: [Box<dyn ParamSet>; 8] = [
        Box::new(Layout),
        Box::new(Appearance),
        Box::new(Rectangle),
        Box::new(Polygon),
        Box::new(Star),
        Box::new(Text),
        Box::new(Fill),
        Box::new(StrokeSet),
    ];
    for set in sets {
        // The built-in IDs are distinct (T-1).
        let _ = registry.register(set);
    }
}

/// The full ID of a built-in set or parameter.
fn id(name: &str) -> String {
    format!("{PREFIX}{name}")
}

/// `param` without the built-in prefix.
fn short(param: &str) -> &str {
    param.strip_prefix(PREFIX).unwrap_or(param)
}

fn number(name: &str, min: f64, max: f64, precision: u8, unit: ParamUnit) -> ParamSpec {
    ParamSpec {
        id: id(name),
        kind: ParamKind::Number {
            min,
            max,
            step: 1.0,
            precision,
            unit,
            slider: false,
        },
        wide: false,
        default: None,
    }
}

fn toggle(name: &str) -> ParamSpec {
    ParamSpec {
        id: id(name),
        kind: ParamKind::Toggle,
        wide: false,
        default: None,
    }
}

fn color(name: &str) -> ParamSpec {
    ParamSpec {
        id: id(name),
        kind: ParamKind::Color { alpha: true },
        wide: true,
        default: None,
    }
}

fn choice(name: &str, choices: &[&str], wide: bool) -> ParamSpec {
    ParamSpec {
        id: id(name),
        kind: ParamKind::Choice {
            choices: choices
                .iter()
                .map(|&choice| ParamValue::Text(choice.to_owned()))
                .collect(),
        },
        wide,
        default: None,
    }
}

fn schema(name: &str, params: Vec<ParamSpec>, switch: Option<&str>) -> ParamSchema {
    ParamSchema {
        id: id(name),
        params,
        switch: switch.map(id),
        group: None,
    }
}

fn node<'a>(cx: &ParamContext<'a>, id: NodeId) -> Option<&'a Node> {
    cx.document.node(id)
}

fn value_or_none(value: Option<ParamValue>) -> ParamRead {
    value.map_or(ParamRead::None, ParamRead::Value)
}

fn paint_value(paint: &Paint) -> ParamValue {
    match paint {
        Paint::Solid(color) => ParamValue::Color(color.components()),
    }
}

fn as_number(value: &ParamValue) -> Result<f64, EngineError> {
    match value {
        ParamValue::Number(number) => Ok(*number),
        _ => Err(invalid("not a number")),
    }
}

fn as_bool(value: &ParamValue) -> Result<bool, EngineError> {
    match value {
        ParamValue::Bool(on) => Ok(*on),
        _ => Err(invalid("not a boolean")),
    }
}

fn as_text(value: &ParamValue) -> Result<&str, EngineError> {
    match value {
        ParamValue::Text(text) => Ok(text),
        _ => Err(invalid("not a string")),
    }
}

fn as_paint(value: &ParamValue) -> Result<Paint, EngineError> {
    match value {
        ParamValue::Color([r, g, b, a]) => Ok(Paint::Solid(Color::new(*r, *g, *b, *a))),
        _ => Err(invalid("not a color")),
    }
}

/// One `SetProps` op.
fn set(id: NodeId, common: CommonPatch, kind: Option<KindPatch>) -> Vec<Op> {
    vec![Op::SetProps {
        id,
        patch: PropPatch {
            common,
            kind,
            extensions: Vec::new(),
        },
    }]
}

fn set_kind(id: NodeId, kind: KindPatch) -> Vec<Op> {
    set(id, CommonPatch::default(), Some(kind))
}

fn unknown_param() -> EngineError {
    invalid("not a parameter of this set")
}

// Layout ------------------------------------------------------------------

/// FR-10 – FR-12: position, size and rotation of the node's box.
struct Layout;

/// The page transform of the artboard that contains `id` (not `id` itself);
/// identity for an artboard and for a node outside every artboard.
fn artboard_frame(cx: &ParamContext<'_>, id: NodeId) -> Affine {
    cx.document
        .ancestors(id)
        .find(|&ancestor| {
            node(cx, ancestor).is_some_and(|node| matches!(node.kind(), NodeKind::Artboard(_)))
        })
        .and_then(|artboard| cx.document.local_to_page(artboard))
        .filter(|frame| frame.determinant().abs() > f64::EPSILON)
        .unwrap_or(Affine::IDENTITY)
}

/// Degrees in (−180, 180].
fn normalized_degrees(degrees: f64) -> f64 {
    let turned = degrees.rem_euclid(360.0);
    if turned > 180.0 {
        turned - 360.0
    } else {
        turned
    }
}

fn node_box(cx: &ParamContext<'_>, id: NodeId) -> Option<OrientedBox> {
    transform::node_box(cx.document, id, cx.text)
}

impl ParamSet for Layout {
    fn schema(&self) -> ParamSchema {
        schema(
            "layout",
            vec![
                number("layout.x", -1e9, 1e9, 2, ParamUnit::Length),
                number("layout.y", -1e9, 1e9, 2, ParamUnit::Length),
                number("layout.width", 1.0, 1e9, 2, ParamUnit::Length),
                number("layout.height", 1.0, 1e9, 2, ParamUnit::Length),
                number("layout.rotation", -360.0, 360.0, 2, ParamUnit::Degrees),
            ],
            None,
        )
    }

    fn applies(&self, cx: &ParamContext<'_>, id: NodeId) -> bool {
        node_box(cx, id).is_some()
    }

    fn read(&self, cx: &ParamContext<'_>, id: NodeId, param: &str) -> ParamRead {
        let Some(bounds) = node_box(cx, id) else {
            return ParamRead::None;
        };
        let local = || artboard_frame(cx, id).inverse() * bounds.at(Point::ORIGIN);
        let value = match short(param) {
            "layout.x" => local().x,
            "layout.y" => local().y,
            "layout.width" => bounds.size.width,
            "layout.height" => bounds.size.height,
            "layout.rotation" => normalized_degrees(bounds.rotation().to_degrees()),
            _ => return ParamRead::None,
        };
        ParamRead::Value(ParamValue::Number(value))
    }

    fn write(
        &self,
        cx: &ParamContext<'_>,
        id: NodeId,
        param: &str,
        value: &ParamValue,
    ) -> Result<Vec<Op>, EngineError> {
        let value = as_number(value)?;
        let Some(bounds) = node_box(cx, id) else {
            return Ok(Vec::new());
        };
        let image = node(cx, id).is_some_and(|node| matches!(node.kind(), NodeKind::Image(_)));
        let (width, height) = (bounds.size.width, bounds.size.height);
        let (mut position, mut size, mut rotation) = (None, None, None);
        match short(param) {
            name @ ("layout.x" | "layout.y") => {
                let frame = artboard_frame(cx, id);
                let mut local = frame.inverse() * bounds.at(Point::ORIGIN);
                if name == "layout.x" {
                    local.x = value;
                } else {
                    local.y = value;
                }
                position = Some(frame * local);
            }
            "layout.width" => {
                let scaled = if image && width > 0.0 {
                    height * value / width
                } else {
                    height
                };
                size = Some(Size::new(value, scaled));
            }
            "layout.height" => {
                let scaled = if image && height > 0.0 {
                    width * value / height
                } else {
                    width
                };
                size = Some(Size::new(scaled, value));
            }
            "layout.rotation" => rotation = Some(normalized_degrees(value)),
            _ => return Err(unknown_param()),
        }
        Ok(set_transform(cx.document, cx.text, &[id], position, size, rotation).0)
    }

    fn transforms(&self) -> bool {
        true
    }

    fn label(&self, param: &str) -> &'static str {
        let labels = super::super::resolvers::LABELS;
        match short(param) {
            "layout.width" | "layout.height" => labels[10],
            "layout.rotation" => labels[11],
            _ => labels[9],
        }
    }
}

// Appearance --------------------------------------------------------------

/// Opacity, in percent.
struct Appearance;

impl ParamSet for Appearance {
    fn schema(&self) -> ParamSchema {
        let mut opacity = number("appearance.opacity", 0.0, 100.0, 0, ParamUnit::Percent);
        if let ParamKind::Number { slider, .. } = &mut opacity.kind {
            *slider = true;
        }
        opacity.wide = true;
        schema("appearance", vec![opacity], None)
    }

    fn applies(&self, cx: &ParamContext<'_>, id: NodeId) -> bool {
        node(cx, id).is_some()
    }

    fn read(&self, cx: &ParamContext<'_>, id: NodeId, param: &str) -> ParamRead {
        match (node(cx, id), short(param)) {
            (Some(node), "appearance.opacity") => {
                ParamRead::Value(ParamValue::Number(f64::from(node.opacity()) * 100.0))
            }
            _ => ParamRead::None,
        }
    }

    fn write(
        &self,
        _cx: &ParamContext<'_>,
        id: NodeId,
        param: &str,
        value: &ParamValue,
    ) -> Result<Vec<Op>, EngineError> {
        if short(param) != "appearance.opacity" {
            return Err(unknown_param());
        }
        #[allow(
            clippy::cast_possible_truncation,
            reason = "a percentage in 0 – 100 is a fraction in 0 – 1"
        )]
        let opacity = (as_number(value)? / 100.0) as f32;
        Ok(set(
            id,
            CommonPatch {
                opacity: Some(opacity.clamp(0.0, 1.0)),
                ..CommonPatch::default()
            },
            None,
        ))
    }
}

// Shape parameters --------------------------------------------------------

fn geometry(cx: &ParamContext<'_>, id: NodeId) -> Option<ShapeGeometry> {
    match node(cx, id)?.kind() {
        NodeKind::Shape(shape) => Some(shape.geometry()),
        _ => None,
    }
}

fn set_geometry(id: NodeId, geometry: ShapeGeometry) -> Vec<Op> {
    set_kind(
        id,
        KindPatch::Shape(ShapePatch {
            geometry: Some(geometry),
            ..ShapePatch::default()
        }),
    )
}

/// A count parameter as a whole number.
fn count(value: &ParamValue) -> Result<u32, EngineError> {
    let value = as_number(value)?.round();
    if (0.0..=f64::from(u32::MAX)).contains(&value) {
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "checked to be a whole number in range"
        )]
        Ok(value as u32)
    } else {
        Err(invalid("not a count"))
    }
}

/// The corner radius of rectangles.
struct Rectangle;

impl ParamSet for Rectangle {
    fn style(&self) -> bool {
        true
    }

    fn schema(&self) -> ParamSchema {
        schema(
            "rectangle",
            vec![number(
                "rectangle.cornerRadius",
                0.0,
                1e9,
                2,
                ParamUnit::Length,
            )],
            None,
        )
    }

    fn applies(&self, cx: &ParamContext<'_>, id: NodeId) -> bool {
        matches!(geometry(cx, id), Some(ShapeGeometry::Rectangle { .. }))
    }

    fn read(&self, cx: &ParamContext<'_>, id: NodeId, param: &str) -> ParamRead {
        match (geometry(cx, id), short(param)) {
            (Some(ShapeGeometry::Rectangle { corner_radii }), "rectangle.cornerRadius") => {
                if corner_radii
                    .iter()
                    .all(|radius| radius.total_cmp(&corner_radii[0]).is_eq())
                {
                    ParamRead::Value(ParamValue::Number(corner_radii[0]))
                } else {
                    ParamRead::Mixed
                }
            }
            _ => ParamRead::None,
        }
    }

    fn write(
        &self,
        _cx: &ParamContext<'_>,
        id: NodeId,
        param: &str,
        value: &ParamValue,
    ) -> Result<Vec<Op>, EngineError> {
        if short(param) != "rectangle.cornerRadius" {
            return Err(unknown_param());
        }
        let radius = as_number(value)?;
        Ok(set_geometry(
            id,
            ShapeGeometry::Rectangle {
                corner_radii: [radius; 4],
            },
        ))
    }
}

/// The sides of polygons.
struct Polygon;

impl ParamSet for Polygon {
    fn style(&self) -> bool {
        true
    }

    fn schema(&self) -> ParamSchema {
        schema(
            "polygon",
            vec![number("polygon.sides", 3.0, 64.0, 0, ParamUnit::None)],
            None,
        )
    }

    fn applies(&self, cx: &ParamContext<'_>, id: NodeId) -> bool {
        matches!(geometry(cx, id), Some(ShapeGeometry::Polygon { .. }))
    }

    fn read(&self, cx: &ParamContext<'_>, id: NodeId, param: &str) -> ParamRead {
        match (geometry(cx, id), short(param)) {
            (Some(ShapeGeometry::Polygon { sides }), "polygon.sides") => {
                ParamRead::Value(ParamValue::Number(f64::from(sides)))
            }
            _ => ParamRead::None,
        }
    }

    fn write(
        &self,
        _cx: &ParamContext<'_>,
        id: NodeId,
        param: &str,
        value: &ParamValue,
    ) -> Result<Vec<Op>, EngineError> {
        if short(param) != "polygon.sides" {
            return Err(unknown_param());
        }
        Ok(set_geometry(
            id,
            ShapeGeometry::Polygon {
                sides: count(value)?,
            },
        ))
    }
}

/// The points and inner ratio of stars.
struct Star;

impl ParamSet for Star {
    fn style(&self) -> bool {
        true
    }

    fn schema(&self) -> ParamSchema {
        schema(
            "star",
            vec![
                number("star.points", 3.0, 64.0, 0, ParamUnit::None),
                number("star.innerRatio", 5.0, 95.0, 1, ParamUnit::Percent),
            ],
            None,
        )
    }

    fn applies(&self, cx: &ParamContext<'_>, id: NodeId) -> bool {
        matches!(geometry(cx, id), Some(ShapeGeometry::Star { .. }))
    }

    fn read(&self, cx: &ParamContext<'_>, id: NodeId, param: &str) -> ParamRead {
        let Some(ShapeGeometry::Star {
            points,
            inner_ratio,
        }) = geometry(cx, id)
        else {
            return ParamRead::None;
        };
        match short(param) {
            "star.points" => ParamRead::Value(ParamValue::Number(f64::from(points))),
            "star.innerRatio" => ParamRead::Value(ParamValue::Number(inner_ratio * 100.0)),
            _ => ParamRead::None,
        }
    }

    fn write(
        &self,
        cx: &ParamContext<'_>,
        id: NodeId,
        param: &str,
        value: &ParamValue,
    ) -> Result<Vec<Op>, EngineError> {
        let Some(ShapeGeometry::Star {
            mut points,
            mut inner_ratio,
        }) = geometry(cx, id)
        else {
            return Ok(Vec::new());
        };
        match short(param) {
            "star.points" => points = count(value)?,
            "star.innerRatio" => inner_ratio = as_number(value)? / 100.0,
            _ => return Err(unknown_param()),
        }
        Ok(set_geometry(
            id,
            ShapeGeometry::Star {
                points,
                inner_ratio,
            },
        ))
    }
}

// Text --------------------------------------------------------------------

/// The style and alignment of text.
struct Text;

const ALIGNS: [(&str, TextAlign); 4] = [
    ("start", TextAlign::Start),
    ("center", TextAlign::Center),
    ("end", TextAlign::End),
    ("justify", TextAlign::Justify),
];

fn text_data<'a>(cx: &ParamContext<'a>, id: NodeId) -> Option<&'a chromavel_core::TextData> {
    match node(cx, id)?.kind() {
        NodeKind::Text(text) => Some(text),
        _ => None,
    }
}

/// Whether `family` is registered or bundled.
fn available(registry: &FontRegistry, family: &str) -> bool {
    registry.has_family(family) || bundled_family(family).next().is_some()
}

/// The families offered, as `ListFonts` offers them: registered faces and
/// bundled families, without fallback-only fonts, in name order.
fn families(registry: &FontRegistry) -> BTreeSet<String> {
    let mut names: BTreeSet<String> = registry
        .faces()
        .iter()
        .filter(|face| match face.source {
            FontSource::Bundled(font) => font.coverage == Coverage::Family,
            FontSource::Registered => true,
        })
        .map(|face| face.family.clone())
        .collect();
    names.extend(
        BUNDLED_FONTS
            .iter()
            .filter(|font| font.coverage == Coverage::Family)
            .map(|font| font.family.to_owned()),
    );
    names
}

/// The multiples of 100 that a face of `family` covers; none when no face of
/// it is registered yet.
fn weights(registry: &FontRegistry, family: &str) -> BTreeSet<u16> {
    registry
        .faces()
        .iter()
        .filter(|face| face.family == family)
        .flat_map(|face| {
            (1..=9)
                .map(|step| step * 100)
                .filter(move |&weight| face.weight.0 <= weight && weight <= face.weight.1)
        })
        .collect()
}

impl ParamSet for Text {
    fn style(&self) -> bool {
        true
    }

    fn schema(&self) -> ParamSchema {
        schema(
            "text",
            vec![
                choice("text.family", &[], true),
                choice("text.weight", &[], false),
                number("text.size", 1.0, 2000.0, 2, ParamUnit::Length),
                toggle("text.italic"),
                choice("text.align", &ALIGNS.map(|(name, _)| name), false),
                color("text.color"),
            ],
            None,
        )
    }

    fn applies(&self, cx: &ParamContext<'_>, id: NodeId) -> bool {
        text_data(cx, id).is_some()
    }

    fn read(&self, cx: &ParamContext<'_>, id: NodeId, param: &str) -> ParamRead {
        let Some(text) = text_data(cx, id) else {
            return ParamRead::None;
        };
        let style = text.style();
        value_or_none(match short(param) {
            "text.family" => Some(ParamValue::Text(style.family().to_owned())),
            "text.weight" => Some(ParamValue::Number(f64::from(style.weight()))),
            "text.size" => Some(ParamValue::Number(style.size())),
            "text.italic" => Some(ParamValue::Bool(style.italic())),
            "text.align" => ALIGNS
                .iter()
                .find(|(_, align)| *align == text.align())
                .map(|(name, _)| ParamValue::Text((*name).to_owned())),
            "text.color" => Some(paint_value(style.fill())),
            _ => None,
        })
    }

    fn write(
        &self,
        cx: &ParamContext<'_>,
        id: NodeId,
        param: &str,
        value: &ParamValue,
    ) -> Result<Vec<Op>, EngineError> {
        let Some(text) = text_data(cx, id) else {
            return Ok(Vec::new());
        };
        let style = text.style();
        let mut family = style.family().to_owned();
        let (mut weight, mut italic, mut size, mut fill) = (
            style.weight(),
            style.italic(),
            style.size(),
            style.fill().clone(),
        );
        match short(param) {
            "text.align" => {
                let name = as_text(value)?;
                let (_, align) = ALIGNS
                    .iter()
                    .find(|(other, _)| *other == name)
                    .ok_or_else(|| invalid("not an alignment"))?;
                return Ok(set_kind(
                    id,
                    KindPatch::Text(TextPatch {
                        align: Some(*align),
                        ..TextPatch::default()
                    }),
                ));
            }
            "text.family" => {
                let name = as_text(value)?;
                if name.trim().is_empty() {
                    return Err(invalid("empty family"));
                }
                name.clone_into(&mut family);
            }
            "text.weight" => {
                let number = as_number(value)?.round();
                if !(1.0..=1000.0).contains(&number) {
                    return Err(invalid("weight out of range"));
                }
                #[allow(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "checked to be in 1 – 1000"
                )]
                {
                    weight = number as u16;
                }
            }
            "text.size" => size = as_number(value)?,
            "text.italic" => italic = as_bool(value)?,
            "text.color" => fill = as_paint(value)?,
            _ => return Err(unknown_param()),
        }
        let style = TextStyle::new(family)
            .with_weight(weight)
            .with_italic(italic)
            .with_size(size)
            .with_fill(fill);
        Ok(set_kind(
            id,
            KindPatch::Text(TextPatch {
                style: Some(style),
                ..TextPatch::default()
            }),
        ))
    }

    fn choices(
        &self,
        cx: &ParamContext<'_>,
        ids: &[NodeId],
        param: &str,
    ) -> Option<Vec<ParamValue>> {
        let registry = cx.fonts?;
        match short(param) {
            "text.family" => Some(
                families(registry)
                    .into_iter()
                    .map(ParamValue::Text)
                    .collect(),
            ),
            "text.weight" => {
                let mut shared: Option<BTreeSet<u16>> = None;
                for &id in ids {
                    let family = text_data(cx, id)?.style().family();
                    let family = if available(registry, family) {
                        family
                    } else {
                        DEFAULT_FAMILY
                    };
                    let covered = weights(registry, family);
                    if covered.is_empty() {
                        continue;
                    }
                    shared = Some(match shared {
                        None => covered,
                        Some(before) => before.intersection(&covered).copied().collect(),
                    });
                }
                let shared = shared.unwrap_or_else(|| (1..=9).map(|step| step * 100).collect());
                Some(
                    shared
                        .into_iter()
                        .map(|weight| ParamValue::Number(f64::from(weight)))
                        .collect(),
                )
            }
            _ => None,
        }
    }

    fn note(&self, cx: &ParamContext<'_>, ids: &[NodeId], param: &str) -> Option<Label> {
        if short(param) != "text.family" {
            return None;
        }
        let registry = cx.fonts?;
        let missing = ids.iter().any(|&id| {
            text_data(cx, id).is_some_and(|text| !available(registry, text.style().family()))
        });
        missing.then(|| {
            let mut label = Label::new("font.substituted");
            label
                .params
                .insert("family".to_owned(), DEFAULT_FAMILY.into());
            label
        })
    }
}

// Fill and stroke ---------------------------------------------------------

/// The fill of shapes other than lines, and the background of artboards.
struct Fill;

/// FR-14: the fill a node gets when its fill is turned on: its creation
/// tool's, or white for an artboard.
fn default_fill(node: &Node) -> Paint {
    match node.kind() {
        NodeKind::Shape(shape) => creation::default_shape(shape.geometry(), shape.size())
            .fill()
            .cloned()
            .unwrap_or(Paint::Solid(Color::WHITE)),
        _ => Paint::Solid(Color::WHITE),
    }
}

/// The fill of a node the set applies to: `Some(None)` when it has none.
fn current_fill(node: &Node) -> Option<Option<&Paint>> {
    match node.kind() {
        NodeKind::Shape(shape) if shape.geometry() != ShapeGeometry::Line => Some(shape.fill()),
        NodeKind::Artboard(artboard) => Some(artboard.background()),
        _ => None,
    }
}

fn write_fill(node: &Node, paint: Option<Paint>) -> Vec<Op> {
    let kind = match node.kind() {
        NodeKind::Artboard(_) => KindPatch::Artboard(ArtboardPatch {
            background: Some(paint),
            ..ArtboardPatch::default()
        }),
        _ => KindPatch::Shape(ShapePatch {
            fill: Some(paint),
            ..ShapePatch::default()
        }),
    };
    set_kind(node.id(), kind)
}

impl ParamSet for Fill {
    fn style(&self) -> bool {
        true
    }

    fn schema(&self) -> ParamSchema {
        schema(
            "fill",
            vec![toggle("fill.enabled"), color("fill.color")],
            Some("fill.enabled"),
        )
    }

    fn applies(&self, cx: &ParamContext<'_>, id: NodeId) -> bool {
        node(cx, id).and_then(current_fill).is_some()
    }

    fn read(&self, cx: &ParamContext<'_>, id: NodeId, param: &str) -> ParamRead {
        let Some(current) = node(cx, id).and_then(current_fill) else {
            return ParamRead::None;
        };
        value_or_none(match short(param) {
            "fill.enabled" => Some(ParamValue::Bool(current.is_some())),
            "fill.color" => current.map(paint_value),
            _ => None,
        })
    }

    fn write(
        &self,
        cx: &ParamContext<'_>,
        id: NodeId,
        param: &str,
        value: &ParamValue,
    ) -> Result<Vec<Op>, EngineError> {
        let Some(node) = node(cx, id) else {
            return Ok(Vec::new());
        };
        let has_fill = current_fill(node).flatten().is_some();
        let paint = match short(param) {
            "fill.enabled" => {
                if as_bool(value)? {
                    if has_fill {
                        return Ok(Vec::new());
                    }
                    Some(default_fill(node))
                } else {
                    None
                }
            }
            "fill.color" => Some(as_paint(value)?),
            _ => return Err(unknown_param()),
        };
        Ok(write_fill(node, paint))
    }
}

/// The stroke of shapes.
struct StrokeSet;

const CAPS: [(&str, LineCap); 3] = [
    ("butt", LineCap::Butt),
    ("round", LineCap::Round),
    ("square", LineCap::Square),
];

const JOINS: [(&str, LineJoin); 3] = [
    ("miter", LineJoin::Miter),
    ("round", LineJoin::Round),
    ("bevel", LineJoin::Bevel),
];

/// FR-14: the stroke a shape gets when its stroke is turned on: its creation
/// tool's, else solid black, 1 unit, butt caps, miter joins.
fn default_stroke(geometry: ShapeGeometry, size: Size) -> Stroke {
    creation::default_shape(geometry, size)
        .stroke()
        .cloned()
        .unwrap_or_else(|| Stroke::new(Paint::Solid(Color::BLACK), 1.0))
}

/// The name of `wanted` in `pairs`.
fn name_of<T: PartialEq + Copy>(pairs: &[(&str, T)], wanted: T) -> Option<ParamValue> {
    pairs
        .iter()
        .find(|(_, value)| *value == wanted)
        .map(|(name, _)| ParamValue::Text((*name).to_owned()))
}

/// The value named by `value` in `pairs`.
fn named<T: Copy>(pairs: &[(&str, T)], value: &ParamValue) -> Result<T, EngineError> {
    let wanted = as_text(value)?;
    pairs
        .iter()
        .find(|(name, _)| *name == wanted)
        .map(|(_, value)| *value)
        .ok_or_else(|| invalid("not one of the choices"))
}

impl ParamSet for StrokeSet {
    fn style(&self) -> bool {
        true
    }

    fn schema(&self) -> ParamSchema {
        schema(
            "stroke",
            vec![
                toggle("stroke.enabled"),
                color("stroke.color"),
                number("stroke.width", 0.0, 1000.0, 2, ParamUnit::Length),
                choice("stroke.cap", &CAPS.map(|(name, _)| name), false),
                choice("stroke.join", &JOINS.map(|(name, _)| name), false),
            ],
            Some("stroke.enabled"),
        )
    }

    fn applies(&self, cx: &ParamContext<'_>, id: NodeId) -> bool {
        geometry(cx, id).is_some()
    }

    fn read(&self, cx: &ParamContext<'_>, id: NodeId, param: &str) -> ParamRead {
        let Some(NodeKind::Shape(shape)) = node(cx, id).map(Node::kind) else {
            return ParamRead::None;
        };
        let stroke = shape.stroke();
        value_or_none(match short(param) {
            "stroke.enabled" => Some(ParamValue::Bool(stroke.is_some())),
            "stroke.color" => stroke.map(|stroke| paint_value(stroke.paint())),
            "stroke.width" => stroke.map(|stroke| ParamValue::Number(stroke.width())),
            "stroke.cap" => stroke.and_then(|stroke| name_of(&CAPS, stroke.cap())),
            "stroke.join" => stroke.and_then(|stroke| name_of(&JOINS, stroke.join())),
            _ => None,
        })
    }

    fn write(
        &self,
        cx: &ParamContext<'_>,
        id: NodeId,
        param: &str,
        value: &ParamValue,
    ) -> Result<Vec<Op>, EngineError> {
        let Some(NodeKind::Shape(shape)) = node(cx, id).map(Node::kind) else {
            return Ok(Vec::new());
        };
        let current = shape.stroke();
        let base = current
            .cloned()
            .unwrap_or_else(|| default_stroke(shape.geometry(), shape.size()));
        let (mut paint, mut width, mut cap, mut join) =
            (base.paint().clone(), base.width(), base.cap(), base.join());
        let stroke = match short(param) {
            "stroke.enabled" => {
                if !as_bool(value)? {
                    None
                } else if current.is_some() {
                    return Ok(Vec::new());
                } else {
                    Some(base)
                }
            }
            other => {
                match other {
                    "stroke.color" => paint = as_paint(value)?,
                    "stroke.width" => width = as_number(value)?,
                    "stroke.cap" => cap = named(&CAPS, value)?,
                    "stroke.join" => join = named(&JOINS, value)?,
                    _ => return Err(unknown_param()),
                }
                Some(
                    Stroke::new(paint, width)
                        .with_cap(cap)
                        .with_join(join)
                        .with_miter_limit(base.miter_limit()),
                )
            }
        };
        Ok(set_kind(
            id,
            KindPatch::Shape(ShapePatch {
                stroke: Some(stroke),
                ..ShapePatch::default()
            }),
        ))
    }
}
