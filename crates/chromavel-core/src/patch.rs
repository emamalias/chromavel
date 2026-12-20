//! Typed property patches (SPEC-ENG-002 sections 5 and 6).
//!
//! A patch names only the properties it changes: every field that is `Some`
//! is set, every `None` is left alone. Patches are typed per node kind, so an
//! invalid combination of property and kind cannot be written, and concurrent
//! edits of different properties of one node touch different data
//! (SPEC-COL-001 FR-5).
//!
//! Applying a patch returns the patch of previous values of exactly the
//! properties that were set, which is its inverse, and the mask of the
//! properties whose value actually changed.

use serde::{Deserialize, Serialize};

use crate::adjust::AdjustmentInstance;
use crate::asset::AssetHash;
use crate::change::PropMask;
use crate::document::{Document, Page};
use crate::extension::{ExtensionMap, Value};
use crate::geometry::{Affine, Size};
use crate::node::{BlendMode, Node, NodeKind, ShapeGeometry, TextAlign, TextBoxMode, TextStyle};
use crate::paint::{Paint, Stroke};
use crate::wire;

/// Changes to extension data, applied in order: each namespace is set to a
/// value, or removed with `None`.
pub type ExtensionsPatch = Vec<(String, Option<Value>)>;

/// Changes to the properties of a node. Written as one flat object: the
/// common properties, `kind` with the kind's properties, and `extensions`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(as = "PropPatchRepr"))]
#[serde(into = "PropPatchRepr", try_from = "PropPatchRepr")]
pub struct PropPatch {
    /// Properties every node has.
    pub common: CommonPatch,
    /// Properties of the node's kind; must match it.
    pub kind: Option<KindPatch>,
    /// Extension data.
    pub extensions: ExtensionsPatch,
}

/// Changes to the properties every node has.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CommonPatch {
    /// Name.
    pub name: Option<String>,
    /// Local-to-parent transform; finite and invertible.
    pub transform: Option<Affine>,
    /// Opacity in `0.0..=1.0`.
    pub opacity: Option<f32>,
    /// Blend mode.
    pub blend_mode: Option<BlendMode>,
    /// Visible flag.
    pub visible: Option<bool>,
    /// Locked flag.
    pub locked: Option<bool>,
}

/// Changes to the properties of one node kind.
#[derive(Debug, Clone, PartialEq)]
pub enum KindPatch {
    /// For an artboard.
    Artboard(ArtboardPatch),
    /// For a shape.
    Shape(ShapePatch),
    /// For an image.
    Image(ImagePatch),
    /// For text. The content changes only through `EditText` (SPEC-COL-001 FR-15).
    Text(TextPatch),
}

/// Changes to an artboard.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ArtboardPatch {
    /// Size; positive.
    pub size: Option<Size>,
    /// Background; `Some(None)` makes it transparent.
    pub background: Option<Option<Paint>>,
    /// Whether content outside the artboard is hidden.
    pub clip_content: Option<bool>,
}

/// Changes to a shape.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ShapePatch {
    /// Geometry.
    pub geometry: Option<ShapeGeometry>,
    /// Size; non-negative.
    pub size: Option<Size>,
    /// Fill; `Some(None)` removes it.
    pub fill: Option<Option<Paint>>,
    /// Stroke; `Some(None)` removes it.
    pub stroke: Option<Option<Stroke>>,
}

/// Changes to an image.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ImagePatch {
    /// Asset; must be in the document's asset table.
    pub asset: Option<AssetHash>,
    /// Displayed size; non-negative.
    pub size: Option<Size>,
    /// The whole adjustment stack (SPEC-IMG-001 section 5, "Model"); it must
    /// satisfy FR-15.
    pub adjustments: Option<Vec<AdjustmentInstance>>,
}

/// Changes to a text node, except its content.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TextPatch {
    /// Style.
    pub style: Option<TextStyle>,
    /// Box mode.
    pub box_mode: Option<TextBoxMode>,
    /// Alignment.
    pub align: Option<TextAlign>,
}

/// Changes to the properties of a page.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PagePatch {
    /// Name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Extension data.
    #[serde(
        default,
        with = "wire::extension_edits",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub extensions: ExtensionsPatch,
}

/// Changes to the properties of the document.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DocumentPatch {
    /// Name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Resolution; positive and finite.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dpi: Option<f64>,
    /// Extension data.
    #[serde(
        default,
        with = "wire::extension_edits",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub extensions: ExtensionsPatch,
}

impl PagePatch {
    /// Sets the named properties of `page`; returns the previous values and the
    /// mask of what changed (`NAME`, `EXTENSIONS`).
    pub(crate) fn apply_to(self, page: &mut Page) -> (Self, PropMask) {
        let mut mask = PropMask::EMPTY;
        let name = set(&mut page.name, self.name, PropMask::NAME, &mut mask);
        let extensions = apply_extensions(&mut page.extensions, self.extensions, &mut mask);
        (Self { name, extensions }, mask)
    }
}

impl DocumentPatch {
    /// Sets the named properties of `doc`; returns the previous values and
    /// whether anything changed.
    pub(crate) fn apply_to(self, doc: &mut Document) -> (Self, bool) {
        let mut mask = PropMask::EMPTY;
        // Any bit will do: the document has one kind of change record.
        let name = set(&mut doc.name, self.name, PropMask::NAME, &mut mask);
        let dpi = set(&mut doc.dpi, self.dpi, PropMask::NAME, &mut mask);
        let extensions = apply_extensions(&mut doc.extensions, self.extensions, &mut mask);
        (
            Self {
                name,
                dpi,
                extensions,
            },
            !mask.is_empty(),
        )
    }
}

impl PropPatch {
    /// Whether the patch sets nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.common == CommonPatch::default()
            && self.kind.as_ref().is_none_or(KindPatch::is_empty)
            && self.extensions.is_empty()
    }

    /// Sets every property of `node` that the patch names. Returns the patch of
    /// previous values of exactly those properties, and the mask of the
    /// properties whose value changed.
    ///
    /// The caller has checked the patch against the node (SPEC-ENG-002 FR-2);
    /// a kind patch that does not match the node's kind is not applied and has
    /// no previous values.
    pub(crate) fn apply_to(self, node: &mut Node) -> (Self, PropMask) {
        let mut mask = PropMask::EMPTY;
        let m = &mut mask;
        let c = self.common;
        let common = CommonPatch {
            name: set(&mut node.name, c.name, PropMask::NAME, m),
            transform: set(&mut node.transform, c.transform, PropMask::TRANSFORM, m),
            opacity: set(&mut node.opacity, c.opacity, PropMask::OPACITY, m),
            blend_mode: set(&mut node.blend_mode, c.blend_mode, PropMask::OPACITY, m),
            visible: set(&mut node.visible, c.visible, PropMask::VISIBILITY, m),
            locked: set(&mut node.locked, c.locked, PropMask::LOCK, m),
        };
        let kind = self
            .kind
            .and_then(|patch| apply_kind(&mut node.kind, patch, m));
        let extensions = apply_extensions(&mut node.extensions, self.extensions, m);
        (
            Self {
                common,
                kind,
                extensions,
            },
            mask,
        )
    }
}

impl KindPatch {
    /// Whether the patch sets nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        match self {
            Self::Artboard(p) => *p == ArtboardPatch::default(),
            Self::Shape(p) => *p == ShapePatch::default(),
            Self::Image(p) => *p == ImagePatch::default(),
            Self::Text(p) => *p == TextPatch::default(),
        }
    }

    /// Whether the patch is for this kind of node.
    #[must_use]
    pub fn matches(&self, kind: &NodeKind) -> bool {
        matches!(
            (self, kind),
            (Self::Artboard(_), NodeKind::Artboard(_))
                | (Self::Shape(_), NodeKind::Shape(_))
                | (Self::Image(_), NodeKind::Image(_))
                | (Self::Text(_), NodeKind::Text(_))
        )
    }
}

/// Sets `slot` to `value` if it is `Some`, adding `bit` to `mask` when the value
/// differs; returns the previous value.
fn set<T: PartialEq>(
    slot: &mut T,
    value: Option<T>,
    bit: PropMask,
    mask: &mut PropMask,
) -> Option<T> {
    let value = value?;
    if *slot != value {
        *mask |= bit;
    }
    Some(std::mem::replace(slot, value))
}

/// Applies a kind patch; `None` if it does not match the kind.
fn apply_kind(kind: &mut NodeKind, patch: KindPatch, m: &mut PropMask) -> Option<KindPatch> {
    Some(match (kind, patch) {
        (NodeKind::Artboard(data), KindPatch::Artboard(p)) => KindPatch::Artboard(ArtboardPatch {
            size: set(&mut data.size, p.size, PropMask::GEOMETRY, m),
            background: set(&mut data.background, p.background, PropMask::PAINT, m),
            clip_content: set(
                &mut data.clip_content,
                p.clip_content,
                PropMask::GEOMETRY,
                m,
            ),
        }),
        (NodeKind::Shape(data), KindPatch::Shape(p)) => KindPatch::Shape(ShapePatch {
            geometry: set(&mut data.geometry, p.geometry, PropMask::GEOMETRY, m),
            size: set(&mut data.size, p.size, PropMask::GEOMETRY, m),
            fill: set(&mut data.fill, p.fill, PropMask::PAINT, m),
            stroke: set(&mut data.stroke, p.stroke, PropMask::PAINT, m),
        }),
        (NodeKind::Image(data), KindPatch::Image(p)) => KindPatch::Image(ImagePatch {
            asset: set(&mut data.asset, p.asset, PropMask::PAINT, m),
            size: set(&mut data.size, p.size, PropMask::GEOMETRY, m),
            adjustments: set(
                &mut data.adjustments,
                p.adjustments,
                PropMask::ADJUSTMENTS,
                m,
            ),
        }),
        (NodeKind::Text(data), KindPatch::Text(p)) => KindPatch::Text(TextPatch {
            style: set(&mut data.style, p.style, PropMask::TEXT, m),
            box_mode: set(&mut data.box_mode, p.box_mode, PropMask::TEXT, m),
            align: set(&mut data.align, p.align, PropMask::TEXT, m),
        }),
        _ => return None,
    })
}

/// Applies extension changes in order, adding `EXTENSIONS` to `mask` when the
/// map differs afterwards. Returns the previous values in reverse order, so
/// applying them restores the map even when a namespace appears twice.
pub(crate) fn apply_extensions(
    map: &mut ExtensionMap,
    changes: ExtensionsPatch,
    mask: &mut PropMask,
) -> ExtensionsPatch {
    let mut previous: ExtensionsPatch = changes
        .into_iter()
        .map(|(namespace, value)| {
            let old = match value {
                Some(value) => map.insert(namespace.clone(), value),
                None => map.remove(&namespace),
            };
            (namespace, old)
        })
        .collect();
    previous.reverse();
    // After the reversal, the last entry for a namespace holds its value from
    // before the patch.
    let changed = previous
        .iter()
        .enumerate()
        .filter(|(i, (namespace, _))| !previous[i + 1..].iter().any(|(n, _)| n == namespace))
        .any(|(_, (namespace, before))| map.get(namespace) != before.as_ref());
    if changed {
        *mask |= PropMask::EXTENSIONS;
    }
    previous
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::id::{NodeId, PageId};
    use crate::node::{ArtboardData, ImageData, ParentRef, ShapeData, TextData};
    use crate::paint::Color;

    fn node(kind: NodeKind) -> Node {
        Node::new(
            NodeId::from_raw(1),
            ParentRef::Page(PageId::from_raw(2)),
            "Node",
            kind,
        )
    }

    fn rect() -> Node {
        node(NodeKind::Shape(ShapeData::new(
            ShapeGeometry::Rectangle {
                corner_radii: [0.0; 4],
            },
            Size::new(10.0, 10.0),
        )))
    }

    fn kind_patch(kind: KindPatch) -> PropPatch {
        PropPatch {
            kind: Some(kind),
            ..PropPatch::default()
        }
    }

    fn common(common: CommonPatch) -> PropPatch {
        PropPatch {
            common,
            ..PropPatch::default()
        }
    }

    /// Applies `patch`, then its inverse; checks the round trip and returns the
    /// mask of the first application.
    fn round_trip(original: &Node, patch: PropPatch) -> PropMask {
        let mut changed = original.clone();
        let (previous, mask) = patch.apply_to(&mut changed);
        let mut restored = changed;
        let (_, back_mask) = previous.apply_to(&mut restored);
        assert_eq!(&restored, original);
        assert_eq!(back_mask, mask, "the inverse changes the same properties");
        mask
    }

    #[test]
    fn common_patch_sets_only_named_properties_and_captures_previous_values() {
        let original = rect();
        let mut changed = original.clone();
        let (previous, mask) = common(CommonPatch {
            name: Some("Banner".into()),
            opacity: Some(0.5),
            ..CommonPatch::default()
        })
        .apply_to(&mut changed);
        assert_eq!(changed.name(), "Banner");
        assert!((changed.opacity() - 0.5).abs() < f32::EPSILON);
        assert_eq!(changed.transform(), original.transform());
        assert_eq!(mask, PropMask::NAME | PropMask::OPACITY);
        assert_eq!(
            previous,
            common(CommonPatch {
                name: Some("Node".into()),
                opacity: Some(1.0),
                ..CommonPatch::default()
            })
        );
    }

    #[test]
    fn each_property_sets_its_mask_bit() {
        let shape = rect();
        let cases = [
            (
                common(CommonPatch {
                    transform: Some(Affine::translate((1.0, 2.0))),
                    ..CommonPatch::default()
                }),
                PropMask::TRANSFORM,
            ),
            (
                common(CommonPatch {
                    visible: Some(false),
                    ..CommonPatch::default()
                }),
                PropMask::VISIBILITY,
            ),
            (
                common(CommonPatch {
                    locked: Some(true),
                    ..CommonPatch::default()
                }),
                PropMask::LOCK,
            ),
            (
                kind_patch(KindPatch::Shape(ShapePatch {
                    geometry: Some(ShapeGeometry::Ellipse),
                    size: Some(Size::new(3.0, 4.0)),
                    ..ShapePatch::default()
                })),
                PropMask::GEOMETRY,
            ),
            (
                kind_patch(KindPatch::Shape(ShapePatch {
                    fill: Some(None),
                    stroke: Some(Some(Stroke::new(Paint::Solid(Color::BLACK), 1.0))),
                    ..ShapePatch::default()
                })),
                PropMask::PAINT,
            ),
            (
                PropPatch {
                    extensions: vec![("org.example".into(), Some(json!(1)))],
                    ..PropPatch::default()
                },
                PropMask::EXTENSIONS,
            ),
        ];
        for (patch, expected) in cases {
            assert_eq!(round_trip(&shape, patch.clone()), expected, "{patch:?}");
        }

        let artboard = node(NodeKind::Artboard(ArtboardData::new(Size::new(5.0, 5.0))));
        let clip = kind_patch(KindPatch::Artboard(ArtboardPatch {
            clip_content: Some(false),
            ..ArtboardPatch::default()
        }));
        assert_eq!(round_trip(&artboard, clip), PropMask::GEOMETRY);
        let background = kind_patch(KindPatch::Artboard(ArtboardPatch {
            background: Some(None),
            ..ArtboardPatch::default()
        }));
        assert_eq!(round_trip(&artboard, background), PropMask::PAINT);

        let image = node(NodeKind::Image(ImageData::new(
            AssetHash::from_bytes([1; 32]),
            Size::new(5.0, 5.0),
        )));
        let asset = kind_patch(KindPatch::Image(ImagePatch {
            asset: Some(AssetHash::from_bytes([2; 32])),
            size: None,
            adjustments: None,
        }));
        assert_eq!(round_trip(&image, asset), PropMask::PAINT);

        let text = node(NodeKind::Text(TextData::new("Hi", TextStyle::new("Inter"))));
        let text_patch = kind_patch(KindPatch::Text(TextPatch {
            align: Some(TextAlign::Center),
            box_mode: Some(TextBoxMode::FixedWidth { width: 100.0 }),
            style: Some(TextStyle::new("Inter").with_size(12.0)),
        }));
        assert_eq!(round_trip(&text, text_patch), PropMask::TEXT);
    }

    #[test]
    fn equal_values_are_captured_but_change_nothing() {
        let shape = rect();
        let patch = common(CommonPatch {
            name: Some("Node".into()),
            visible: Some(true),
            ..CommonPatch::default()
        });
        let mut changed = shape.clone();
        let (previous, mask) = patch.clone().apply_to(&mut changed);
        assert!(mask.is_empty());
        assert_eq!(changed, shape);
        assert_eq!(previous, patch);
    }

    #[test]
    fn mismatched_kind_patch_is_not_applied() {
        let shape = rect();
        let patch = KindPatch::Image(ImagePatch {
            size: Some(Size::new(1.0, 1.0)),
            ..ImagePatch::default()
        });
        assert!(!patch.matches(shape.kind()));
        assert!(KindPatch::Shape(ShapePatch::default()).matches(shape.kind()));
        let mut changed = shape.clone();
        let (previous, mask) = kind_patch(patch).apply_to(&mut changed);
        assert_eq!(
            (changed, previous.kind, mask),
            (shape, None, PropMask::EMPTY)
        );
    }

    #[test]
    fn repeated_namespaces_restore_in_reverse() {
        let shape = rect().with_extensions([("a".to_owned(), json!("orig"))].into_iter().collect());
        let patch = PropPatch {
            extensions: vec![
                ("a".into(), Some(json!(1))),
                ("b".into(), Some(json!(2))),
                ("a".into(), None),
            ],
            ..PropPatch::default()
        };
        assert_eq!(round_trip(&shape, patch), PropMask::EXTENSIONS);
    }

    #[test]
    fn extensions_set_and_removed_again_change_nothing() {
        let shape = rect();
        let mut changed = shape.clone();
        let (_, mask) = PropPatch {
            extensions: vec![("a".into(), Some(json!(1))), ("a".into(), None)],
            ..PropPatch::default()
        }
        .apply_to(&mut changed);
        assert_eq!((changed, mask), (shape, PropMask::EMPTY));
    }

    #[test]
    fn emptiness() {
        assert!(PropPatch::default().is_empty());
        assert!(kind_patch(KindPatch::Text(TextPatch::default())).is_empty());
        assert!(
            !common(CommonPatch {
                locked: Some(false),
                ..CommonPatch::default()
            })
            .is_empty()
        );
    }
}

/// The kinds a [`PropPatch`] can address.
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum PatchKind {
    Artboard,
    Shape,
    Image,
    Text,
}

/// A [`PropPatch`] as written: every member optional, and the kind's members
/// allowed only with the matching `kind`.
#[derive(Default, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(rename = "PropPatch"))]
#[serde(deny_unknown_fields)]
struct PropPatchRepr {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional))]
    name: Option<String>,
    #[serde(
        default,
        with = "wire::opt_affine",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "typescript", ts(as = "Option<[f64; 6]>", optional))]
    transform: Option<Affine>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional))]
    opacity: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional))]
    blend_mode: Option<BlendMode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional))]
    visible: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional))]
    locked: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional, inline))]
    kind: Option<PatchKind>,
    #[serde(
        default,
        with = "wire::opt_size",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "typescript", ts(as = "Option<[f64; 2]>", optional))]
    size: Option<Size>,
    #[serde(
        default,
        deserialize_with = "wire::double",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "typescript", ts(as = "Option<Paint>", optional = nullable))]
    background: Option<Option<Paint>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional))]
    clip_content: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional))]
    geometry: Option<ShapeGeometry>,
    #[serde(
        default,
        deserialize_with = "wire::double",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "typescript", ts(as = "Option<Paint>", optional = nullable))]
    fill: Option<Option<Paint>>,
    #[serde(
        default,
        deserialize_with = "wire::double",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "typescript", ts(as = "Option<Stroke>", optional = nullable))]
    stroke: Option<Option<Stroke>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional))]
    asset: Option<AssetHash>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional))]
    adjustments: Option<Vec<AdjustmentInstance>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional))]
    style: Option<TextStyle>,
    #[serde(rename = "box", default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional))]
    box_mode: Option<TextBoxMode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional))]
    align: Option<TextAlign>,
    #[serde(
        default,
        with = "wire::extension_edits",
        skip_serializing_if = "Vec::is_empty"
    )]
    #[cfg_attr(
        feature = "typescript",
        ts(as = "Option<Vec<ExtensionEdit>>", optional, inline)
    )]
    extensions: ExtensionsPatch,
}

/// One extension edit as written, for the TypeScript types only: `value`
/// absent removes the extension.
#[cfg(feature = "typescript")]
#[derive(ts_rs::TS)]
#[allow(
    dead_code,
    reason = "describes the wire form of `wire::extension_edits`"
)]
struct ExtensionEdit {
    namespace: String,
    #[ts(optional)]
    value: Option<Value>,
}

impl From<PropPatch> for PropPatchRepr {
    fn from(patch: PropPatch) -> Self {
        let CommonPatch {
            name,
            transform,
            opacity,
            blend_mode,
            visible,
            locked,
        } = patch.common;
        let mut repr = Self {
            name,
            transform,
            opacity,
            blend_mode,
            visible,
            locked,
            extensions: patch.extensions,
            ..Self::default()
        };
        match patch.kind {
            None => {}
            Some(KindPatch::Artboard(p)) => {
                repr.kind = Some(PatchKind::Artboard);
                repr.size = p.size;
                repr.background = p.background;
                repr.clip_content = p.clip_content;
            }
            Some(KindPatch::Shape(p)) => {
                repr.kind = Some(PatchKind::Shape);
                repr.geometry = p.geometry;
                repr.size = p.size;
                repr.fill = p.fill;
                repr.stroke = p.stroke;
            }
            Some(KindPatch::Image(p)) => {
                repr.kind = Some(PatchKind::Image);
                repr.asset = p.asset;
                repr.size = p.size;
                repr.adjustments = p.adjustments;
            }
            Some(KindPatch::Text(p)) => {
                repr.kind = Some(PatchKind::Text);
                repr.style = p.style;
                repr.box_mode = p.box_mode;
                repr.align = p.align;
            }
        }
        repr
    }
}

impl TryFrom<PropPatchRepr> for PropPatch {
    type Error = String;

    fn try_from(repr: PropPatchRepr) -> Result<Self, Self::Error> {
        let present = |set: &[(&'static str, bool)]| -> Vec<&'static str> {
            set.iter()
                .filter(|(_, is)| *is)
                .map(|(name, _)| *name)
                .collect()
        };
        let members = [
            ("size", repr.size.is_some()),
            ("background", repr.background.is_some()),
            ("clip_content", repr.clip_content.is_some()),
            ("geometry", repr.geometry.is_some()),
            ("fill", repr.fill.is_some()),
            ("stroke", repr.stroke.is_some()),
            ("asset", repr.asset.is_some()),
            ("adjustments", repr.adjustments.is_some()),
            ("style", repr.style.is_some()),
            ("box", repr.box_mode.is_some()),
            ("align", repr.align.is_some()),
        ];
        let allowed: &[&str] = match repr.kind {
            None => &[],
            Some(PatchKind::Artboard) => &["size", "background", "clip_content"],
            Some(PatchKind::Shape) => &["geometry", "size", "fill", "stroke"],
            Some(PatchKind::Image) => &["asset", "size", "adjustments"],
            Some(PatchKind::Text) => &["style", "box", "align"],
        };
        if let Some(member) = present(&members).into_iter().find(|m| !allowed.contains(m)) {
            return Err(format!("patch member `{member}` needs a matching `kind`"));
        }
        let kind = repr.kind.map(|kind| match kind {
            PatchKind::Artboard => KindPatch::Artboard(ArtboardPatch {
                size: repr.size,
                background: repr.background,
                clip_content: repr.clip_content,
            }),
            PatchKind::Shape => KindPatch::Shape(ShapePatch {
                geometry: repr.geometry,
                size: repr.size,
                fill: repr.fill,
                stroke: repr.stroke,
            }),
            PatchKind::Image => KindPatch::Image(ImagePatch {
                asset: repr.asset,
                size: repr.size,
                adjustments: repr.adjustments,
            }),
            PatchKind::Text => KindPatch::Text(TextPatch {
                style: repr.style,
                box_mode: repr.box_mode,
                align: repr.align,
            }),
        });
        Ok(Self {
            common: CommonPatch {
                name: repr.name,
                transform: repr.transform,
                opacity: repr.opacity,
                blend_mode: repr.blend_mode,
                visible: repr.visible,
                locked: repr.locked,
            },
            kind,
            extensions: repr.extensions,
        })
    }
}
