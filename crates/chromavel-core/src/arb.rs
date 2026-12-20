//! Generators of random valid documents for property tests (SPEC-ENG-001
//! checklist step 9), reused by the op and history tests of M2.2.
//!
//! A [`DocPlan`] is a list of node specifications. Building it places each node
//! under a page or an earlier container chosen by an index, respecting every
//! invariant: artboards only on pages, depth within the limit, values in range,
//! and an asset entry for every image.

use std::f64::consts::PI;

use proptest::prelude::*;
use serde_json::json;

use crate::adjust::{AdjustmentId, AdjustmentInstance};
use crate::asset::{AssetHash, AssetRef};
use crate::document::{Document, Page};
use crate::extension::UnknownMembers;
use crate::geometry::{Affine, Size};
use crate::guide::{Guide, GuideAxis, GuidePatch};
use crate::id::{GuideId, IdGenerator, NodeId, PageId, SequentialIds};
use crate::node::{
    ArtboardData, BlendMode, GroupData, ImageData, Node, NodeKind, ParentRef, ShapeData,
    ShapeGeometry, TextAlign, TextBoxMode, TextData, TextStyle, UnknownKind,
};
use crate::op::Op;
use crate::paint::{Color, LineCap, LineJoin, Paint, Stroke};
use crate::patch::{
    ArtboardPatch, CommonPatch, DocumentPatch, ExtensionsPatch, ImagePatch, KindPatch, PagePatch,
    PropPatch, ShapePatch, TextPatch,
};

/// Deepest node a generated document contains; below the default limit.
pub(crate) const MAX_GENERATED_DEPTH: usize = 8;

/// One node to place.
#[derive(Debug, Clone)]
pub(crate) struct NodeSpec {
    parent_pick: usize,
    kind: NodeKind,
    transform: Affine,
    opacity: f32,
    visible: bool,
    locked: bool,
}

/// Everything needed to build one document.
#[derive(Debug, Clone)]
pub(crate) struct DocPlan {
    pages: usize,
    nodes: Vec<NodeSpec>,
    /// Guides to place, after the nodes: the page pick, vertical or not, the
    /// position, and whether it keeps an unknown member (SPEC-EDT-011 T-2).
    guides: Vec<(usize, bool, f64, bool)>,
}

impl DocPlan {
    /// Builds the document, drawing every ID from `ids`.
    pub(crate) fn build(&self, ids: &mut dyn IdGenerator) -> Document {
        let mut doc = Document::new(ids, "Generated", "Page 1");
        for index in 1..self.pages {
            doc.push_page(Page::new(
                PageId::generate(ids),
                format!("Page {}", index + 1),
            ));
        }
        let pages: Vec<ParentRef> = doc.pages().iter().map(|&p| ParentRef::Page(p)).collect();
        // Containers that may receive children, with their depth.
        let mut containers: Vec<(ParentRef, usize)> = Vec::new();
        for spec in &self.nodes {
            let (parent, depth) = if matches!(spec.kind, NodeKind::Artboard(_)) {
                (pages[spec.parent_pick % pages.len()], 1)
            } else {
                let open: Vec<(ParentRef, usize)> = pages
                    .iter()
                    .map(|&p| (p, 0))
                    .chain(
                        containers
                            .iter()
                            .copied()
                            .filter(|&(_, depth)| depth < MAX_GENERATED_DEPTH),
                    )
                    .collect();
                let (parent, parent_depth) = open[spec.parent_pick % open.len()];
                (parent, parent_depth + 1)
            };
            let id = NodeId::generate(ids);
            if let NodeKind::Image(image) = &spec.kind {
                doc.push_asset(AssetRef::new(image.asset(), "image/png", 64));
            }
            if matches!(
                spec.kind,
                NodeKind::Artboard(_) | NodeKind::Group(_) | NodeKind::Unknown(_)
            ) {
                containers.push((ParentRef::Node(id), depth));
            }
            doc.push_node(
                Node::new(id, parent, "Node", spec.kind.clone())
                    .with_transform(spec.transform)
                    .with_opacity(spec.opacity)
                    .with_visible(spec.visible)
                    .with_locked(spec.locked),
            );
        }
        let page_ids = doc.pages().to_vec();
        for &(pick, vertical, position, unknown) in &self.guides {
            let page = page_ids[pick % page_ids.len()];
            let axis = if vertical {
                GuideAxis::Vertical
            } else {
                GuideAxis::Horizontal
            };
            let mut guide = Guide::new(GuideId::generate(ids), axis, position);
            if unknown {
                guide = guide.with_unknown_members([("color".to_owned(), json!("#00ff00"))].into());
            }
            if let Some(data) = doc.page_data.get_mut(&page) {
                data.guides.push(guide);
            }
        }
        doc
    }
}

fn color() -> impl Strategy<Value = Color> {
    (0.0f32..=1.0, 0.0f32..=1.0, 0.0f32..=1.0, 0.0f32..=1.0)
        .prop_map(|(r, g, b, a)| Color::new(r, g, b, a))
}

fn paint() -> impl Strategy<Value = Paint> {
    color().prop_map(Paint::Solid)
}

fn stroke() -> impl Strategy<Value = Stroke> {
    (
        paint(),
        0.0f64..50.0,
        prop_oneof![
            Just(LineCap::Butt),
            Just(LineCap::Round),
            Just(LineCap::Square)
        ],
        prop_oneof![
            Just(LineJoin::Miter),
            Just(LineJoin::Round),
            Just(LineJoin::Bevel)
        ],
        1.0f64..10.0,
    )
        .prop_map(|(paint, width, cap, join, miter)| {
            Stroke::new(paint, width)
                .with_cap(cap)
                .with_join(join)
                .with_miter_limit(miter)
        })
}

fn size(min: f64) -> impl Strategy<Value = Size> {
    (min..2000.0, min..2000.0).prop_map(|(w, h)| Size::new(w, h))
}

fn geometry() -> impl Strategy<Value = ShapeGeometry> {
    prop_oneof![
        prop::array::uniform4(0.0f64..100.0)
            .prop_map(|corner_radii| ShapeGeometry::Rectangle { corner_radii }),
        Just(ShapeGeometry::Ellipse),
        Just(ShapeGeometry::Line),
        (3u32..=64).prop_map(|sides| ShapeGeometry::Polygon { sides }),
        (3u32..=64, 0.05f64..=0.95).prop_map(|(points, inner_ratio)| ShapeGeometry::Star {
            points,
            inner_ratio
        }),
    ]
}

fn members() -> impl Strategy<Value = UnknownMembers> {
    prop::collection::btree_map(
        "[a-z]{1,8}",
        prop_oneof![
            any::<i32>().prop_map(|v| json!(v)),
            "[a-z ]{0,10}".prop_map(|v| json!(v)),
            any::<bool>().prop_map(|v| json!({ "flag": v, "list": [1, 2] })),
        ],
        0..3,
    )
}

fn kind() -> impl Strategy<Value = NodeKind> {
    prop_oneof![
        (size(1.0), proptest::option::of(paint()), any::<bool>()).prop_map(
            |(size, background, clip)| NodeKind::Artboard(
                ArtboardData::new(size)
                    .with_background(background)
                    .with_clip_content(clip)
            )
        ),
        Just(NodeKind::Group(GroupData::new())),
        Just(NodeKind::Group(GroupData::new())),
        (
            geometry(),
            size(0.0),
            proptest::option::of(paint()),
            proptest::option::of(stroke())
        )
            .prop_map(|(geometry, size, fill, stroke)| NodeKind::Shape(
                ShapeData::new(geometry, size)
                    .with_fill(fill)
                    .with_stroke(stroke)
            )),
        (0u8..4, size(0.0), adjustment_stack()).prop_map(|(asset, size, stack)| {
            NodeKind::Image(
                ImageData::new(AssetHash::from_bytes([asset; 32]), size).with_adjustments(stack),
            )
        }),
        (
            ".{0,40}",
            "[A-Za-z ]{1,20}",
            100u16..=900,
            any::<bool>(),
            1.0f64..=2000.0,
            paint(),
            proptest::option::of(1.0f64..2000.0),
            prop_oneof![
                Just(TextAlign::Start),
                Just(TextAlign::Center),
                Just(TextAlign::End),
                Just(TextAlign::Justify)
            ],
        )
            .prop_map(
                |(content, family, weight, italic, size, fill, width, align)| {
                    let style = TextStyle::new(family)
                        .with_weight(weight)
                        .with_italic(italic)
                        .with_size(size)
                        .with_fill(fill);
                    let box_mode = width.map_or(TextBoxMode::AutoWidth, |width| {
                        TextBoxMode::FixedWidth { width }
                    });
                    NodeKind::Text(
                        TextData::new(content, style)
                            .with_box_mode(box_mode)
                            .with_align(align),
                    )
                }
            ),
        ("[a-z]{3,10}", members())
            .prop_map(|(tag, data)| NodeKind::Unknown(UnknownKind::new(tag, data))),
    ]
}

/// An invertible transform: translation, rotation and a non-zero scale, possibly flipped.
fn transform() -> impl Strategy<Value = Affine> {
    (
        -1e4f64..1e4,
        -1e4f64..1e4,
        -PI..PI,
        0.1f64..10.0,
        0.1f64..10.0,
        any::<bool>(),
    )
        .prop_map(|(x, y, angle, sx, sy, flip)| {
            let sx = if flip { -sx } else { sx };
            Affine::translate((x, y)) * Affine::rotate(angle) * Affine::scale_non_uniform(sx, sy)
        })
}

fn node_spec() -> impl Strategy<Value = NodeSpec> {
    (
        any::<usize>(),
        kind(),
        transform(),
        0.0f32..=1.0,
        prop::bool::weighted(0.85),
        any::<bool>(),
    )
        .prop_map(
            |(parent_pick, kind, transform, opacity, visible, locked)| NodeSpec {
                parent_pick,
                kind,
                transform,
                opacity,
                visible,
                locked,
            },
        )
}

/// Plans for documents with 1 to 3 pages and up to `max_nodes` nodes.
pub(crate) fn doc_plan(max_nodes: usize) -> impl Strategy<Value = DocPlan> {
    (
        1usize..=3,
        prop::collection::vec(node_spec(), 0..=max_nodes),
        prop::collection::vec(guide_spec(), 0..=4),
    )
        .prop_map(|(pages, nodes, guides)| DocPlan {
            pages,
            nodes,
            guides,
        })
}

/// A guide's page pick, axis, position and unknown member.
fn guide_spec() -> impl Strategy<Value = (usize, bool, f64, bool)> {
    (
        any::<usize>(),
        any::<bool>(),
        -1e9f64..=1e9,
        prop::bool::weighted(0.2),
    )
}

/// Random valid documents with up to 60 nodes, built with sequential IDs.
pub(crate) fn document() -> impl Strategy<Value = Document> {
    doc_plan(60).prop_map(|plan| plan.build(&mut SequentialIds::new()))
}

/// Random valid documents like [`document`], but with about one node in ten
/// locked, so that queries that skip locked subtrees see most of the tree
/// (SPEC-ENG-005 T-12).
pub(crate) fn document_few_locked() -> impl Strategy<Value = Document> {
    (
        doc_plan(60),
        prop::collection::vec(prop::bool::weighted(0.1), 60),
    )
        .prop_map(|(mut plan, locks)| {
            for (spec, locked) in plan.nodes.iter_mut().zip(locks) {
                spec.locked = locked;
            }
            plan.build(&mut SequentialIds::new())
        })
}

/// Every node of `doc` in tree order: pages in order, each subtree back to
/// front in pre-order.
pub(crate) fn all_nodes(doc: &Document) -> Vec<NodeId> {
    doc.pages()
        .iter()
        .flat_map(|&page| doc.children(ParentRef::Page(page)).to_vec())
        .flat_map(|top| std::iter::once(top).chain(doc.descendants(top)))
        .collect()
}

/// Valid values for a patch of each kind; [`PatchPlan::for_node`] keeps the
/// one that matches a node.
#[derive(Debug, Clone)]
pub(crate) struct PatchPlan {
    common: CommonPatch,
    kind: Option<KindChoices>,
    extensions: ExtensionsPatch,
}

#[derive(Debug, Clone)]
struct KindChoices {
    artboard: ArtboardPatch,
    shape: ShapePatch,
    image_size: Option<Size>,
    image_asset: Option<usize>,
    image_adjustments: Option<Vec<AdjustmentInstance>>,
    text: TextPatch,
}

impl PatchPlan {
    /// The patch for `node`: the common and extension changes, and the kind
    /// patch matching its kind. An image's asset is picked from the document's
    /// asset table.
    pub(crate) fn for_node(&self, doc: &Document, node: &Node) -> PropPatch {
        let kind = self.kind.as_ref().and_then(|k| match node.kind() {
            NodeKind::Artboard(_) => Some(KindPatch::Artboard(k.artboard.clone())),
            NodeKind::Shape(_) => Some(KindPatch::Shape(k.shape.clone())),
            NodeKind::Image(_) => {
                let assets: Vec<AssetHash> = doc.assets().map(AssetRef::hash).collect();
                let asset = k
                    .image_asset
                    .and_then(|pick| assets.get(pick % assets.len().max(1)).copied());
                Some(KindPatch::Image(ImagePatch {
                    asset,
                    size: k.image_size,
                    adjustments: k.image_adjustments.clone(),
                }))
            }
            NodeKind::Text(_) => Some(KindPatch::Text(k.text.clone())),
            NodeKind::Group(_) | NodeKind::Unknown(_) => None,
        });
        PropPatch {
            common: self.common.clone(),
            kind,
            extensions: self.extensions.clone(),
        }
    }
}

fn text_style() -> impl Strategy<Value = TextStyle> {
    (
        "[A-Za-z ]{1,20}",
        100u16..=900,
        any::<bool>(),
        1.0f64..=2000.0,
        paint(),
    )
        .prop_map(|(family, weight, italic, size, fill)| {
            TextStyle::new(family)
                .with_weight(weight)
                .with_italic(italic)
                .with_size(size)
                .with_fill(fill)
        })
}

fn common_patch() -> impl Strategy<Value = CommonPatch> {
    use proptest::option::of;
    (
        of("[A-Za-z0-9 ]{0,12}"),
        of(transform()),
        of(0.0f32..=1.0),
        of(Just(BlendMode::Normal)),
        of(any::<bool>()),
        of(any::<bool>()),
    )
        .prop_map(
            |(name, transform, opacity, blend_mode, visible, locked)| CommonPatch {
                name,
                transform,
                opacity,
                blend_mode,
                visible,
                locked,
            },
        )
}

fn kind_choices() -> impl Strategy<Value = KindChoices> {
    use proptest::option::of;
    let artboard = (of(size(1.0)), of(of(paint())), of(any::<bool>())).prop_map(
        |(size, background, clip_content)| ArtboardPatch {
            size,
            background,
            clip_content,
        },
    );
    let shape = (
        of(geometry()),
        of(size(0.0)),
        of(of(paint())),
        of(of(stroke())),
    )
        .prop_map(|(geometry, size, fill, stroke)| ShapePatch {
            geometry,
            size,
            fill,
            stroke,
        });
    let text = (
        of(text_style()),
        of(prop_oneof![
            Just(TextBoxMode::AutoWidth),
            (1.0f64..2000.0).prop_map(|width| TextBoxMode::FixedWidth { width }),
        ]),
        of(prop_oneof![
            Just(TextAlign::Start),
            Just(TextAlign::Justify)
        ]),
    )
        .prop_map(|(style, box_mode, align)| TextPatch {
            style,
            box_mode,
            align,
        });
    (
        artboard,
        shape,
        of(size(0.0)),
        of(any::<usize>()),
        of(adjustment_stack()),
        text,
    )
        .prop_map(
            |(artboard, shape, image_size, image_asset, image_adjustments, text)| KindChoices {
                artboard,
                shape,
                image_size,
                image_asset,
                image_adjustments,
                text,
            },
        )
}

/// Valid adjustment stacks (SPEC-IMG-001 FR-15): known-looking and other IDs,
/// with parameters of any JSON kind.
pub(crate) fn adjustment_stack() -> impl Strategy<Value = Vec<AdjustmentInstance>> {
    let id = prop_oneof![
        Just("chromavel.test.invert"),
        Just("chromavel.adjust.exposure"),
        Just("org.example.future-thing"),
    ]
    .prop_map(|id| AdjustmentId::new(id).expect("valid ID"));
    let value = prop_oneof![
        (-10.0f64..10.0).prop_map(|v| json!(v)),
        any::<bool>().prop_map(|v| json!(v)),
        "[a-z]{0,4}".prop_map(|v| json!(v)),
        Just(json!({ "nested": [1, null] })),
    ];
    let params = prop::collection::btree_map("[a-z]{1,6}", value, 0..4);
    prop::collection::vec(
        (id, any::<bool>(), params).prop_map(|(id, enabled, params)| {
            AdjustmentInstance::new(id)
                .with_enabled(enabled)
                .with_params(params)
        }),
        0..4,
    )
}

fn extensions_patch() -> impl Strategy<Value = ExtensionsPatch> {
    prop::collection::vec(
        (
            prop_oneof![Just("org.a".to_owned()), Just("org.b".to_owned())],
            proptest::option::of(any::<i32>().prop_map(|v| json!(v))),
        ),
        0..3,
    )
}

/// Plans for valid patches.
pub(crate) fn patch_plan() -> impl Strategy<Value = PatchPlan> {
    (
        common_patch(),
        proptest::option::of(kind_choices()),
        extensions_patch(),
    )
        .prop_map(|(common, kind, extensions)| PatchPlan {
            common,
            kind,
            extensions,
        })
}

/// IDs for nodes that ops insert, far above those of generated documents.
#[derive(Debug, Clone)]
pub(crate) struct FreshIds(u128);

impl Default for FreshIds {
    fn default() -> Self {
        Self(1 << 64)
    }
}

impl FreshIds {
    /// IDs above `start`, for a second generator whose IDs must not collide
    /// with those of the default one.
    pub(crate) const fn starting_at(start: u128) -> Self {
        Self(start)
    }
}

impl IdGenerator for FreshIds {
    fn next_id(&mut self) -> u128 {
        self.0 += 1;
        self.0
    }
}

/// Random choices for one valid node op, resolved against a document by
/// [`OpPlan::build`].
#[derive(Debug, Clone)]
pub(crate) struct OpPlan {
    choice: u8,
    picks: [usize; 3],
    patch: PatchPlan,
    leaves: Vec<NodeKind>,
    text: String,
}

/// Leaf kinds that need no asset.
fn leaf_kind() -> impl Strategy<Value = NodeKind> {
    prop_oneof![
        (geometry(), size(0.0)).prop_map(|(g, s)| NodeKind::Shape(ShapeData::new(g, s))),
        ".{0,8}".prop_map(|t| NodeKind::Text(TextData::new(t, TextStyle::new("Inter")))),
    ]
}

/// A valid guide position derived from `pick`, sometimes fractional.
fn guide_position(pick: usize) -> f64 {
    f64::from(u32::try_from(pick % 100_000).unwrap_or(0)) / 4.0 - 10_000.0
}

/// The item at `at`, wrapping around; `None` for an empty list.
fn pick<T: Copy>(list: &[T], at: usize) -> Option<T> {
    list.get(at % list.len().max(1)).copied()
}

/// Plans for valid ops of every kind.
pub(crate) fn op_plan() -> impl Strategy<Value = OpPlan> {
    (
        0u8..15,
        any::<[usize; 3]>(),
        patch_plan(),
        prop::collection::vec(leaf_kind(), 0..4),
        ".{0,6}",
    )
        .prop_map(|(choice, picks, patch, leaves, text)| OpPlan {
            choice,
            picks,
            patch,
            leaves,
            text,
        })
}

impl OpPlan {
    /// A valid op on `doc`. Falls back to inserting at a page when the chosen
    /// kind of op has no target (no nodes, no text).
    pub(crate) fn build(&self, doc: &Document, ids: &mut dyn IdGenerator) -> Op {
        let [a, b, c] = self.picks;
        let nodes = all_nodes(doc);
        let built = match self.choice {
            0 => pick(&nodes, a).and_then(|id| {
                let node = doc.node(id)?;
                Some(Op::SetProps {
                    id,
                    patch: self.patch.for_node(doc, node),
                })
            }),
            1 => None,
            2 => pick(&nodes, a).map(|id| Op::RemoveNode { id }),
            3 => pick(&nodes, a).and_then(|id| self.move_op(doc, id, b, c)),
            4 => {
                let texts: Vec<NodeId> = nodes
                    .iter()
                    .copied()
                    .filter(|&id| matches!(doc.node(id).map(Node::kind), Some(NodeKind::Text(_))))
                    .collect();
                pick(&texts, a).and_then(|id| self.edit_op(doc, id, b, c))
            }
            5 => pick(doc.pages(), a).map(|id| Op::SetPageProps {
                id,
                patch: PagePatch {
                    name: self.patch.common.name.clone(),
                    extensions: self.patch.extensions.clone(),
                },
            }),
            6 => {
                let id = PageId::generate(ids);
                let mut page = Page::new(id, "Inserted page");
                let mut nodes = Vec::new();
                if b.is_multiple_of(2) {
                    let (root, subtree) = self.subtree(ParentRef::Page(id), ids, c);
                    page.children.push(root);
                    nodes = subtree;
                }
                Some(Op::InsertPage {
                    page,
                    nodes,
                    index: a % (doc.pages().len() + 1),
                })
            }
            7 if doc.pages().len() > 1 => pick(doc.pages(), a).map(|id| Op::RemovePage { id }),
            8 => pick(doc.pages(), a).map(|id| Op::MovePage {
                id,
                index: b % doc.pages().len(),
            }),
            9 => Some(Op::SetDocumentProps {
                patch: DocumentPatch {
                    name: self.patch.common.name.clone(),
                    dpi: b
                        .is_multiple_of(2)
                        .then_some(72.0 + f64::from(u16::try_from(b % 600).unwrap_or(0))),
                    extensions: self.patch.extensions.clone(),
                },
            }),
            10 => {
                let raw = ids.next_id().to_le_bytes();
                let mut bytes = [0xA5; 32];
                bytes[..16].copy_from_slice(&raw);
                Some(Op::AddAsset {
                    asset: AssetRef::new(AssetHash::from_bytes(bytes), "image/png", 1),
                })
            }
            11 => {
                let unused: Vec<AssetHash> = doc
                    .assets()
                    .map(AssetRef::hash)
                    .filter(|&hash| {
                        !nodes.iter().any(|&id| {
                            matches!(doc.node(id).map(Node::kind), Some(NodeKind::Image(i)) if i.asset() == hash)
                        })
                    })
                    .collect();
                unused
                    .get(a % unused.len().max(1))
                    .map(|&hash| Op::RemoveAsset { hash })
            }
            12 => pick(doc.pages(), a).and_then(|page| {
                let len = doc.page(page)?.guides().len();
                (len < crate::guide::MAX_GUIDES_PER_PAGE).then(|| Op::InsertGuide {
                    page,
                    guide: Guide::new(
                        GuideId::generate(ids),
                        if b.is_multiple_of(2) {
                            GuideAxis::Horizontal
                        } else {
                            GuideAxis::Vertical
                        },
                        guide_position(c),
                    ),
                    index: b % (len + 1),
                })
            }),
            13 => self
                .guide(doc, a, b)
                .map(|(page, id)| Op::RemoveGuide { page, id }),
            14 => self.guide(doc, a, b).map(|(page, id)| Op::SetGuideProps {
                page,
                id,
                patch: GuidePatch {
                    position: (!c.is_multiple_of(3)).then(|| guide_position(c)),
                },
            }),
            _ => None,
        };
        built.unwrap_or_else(|| self.insert_op(doc, ids, a, b, c))
    }

    /// A guide of a page of `doc`, picked by `a` and `b`.
    fn guide(&self, doc: &Document, a: usize, b: usize) -> Option<(PageId, GuideId)> {
        let page = pick(doc.pages(), a)?;
        let guides = doc.page(page)?.guides();
        let guide = guides.get(b % guides.len().max(1))?;
        Some((page, guide.id()))
    }

    /// A detached subtree under `parent`: a group with the plan's leaves, a
    /// single leaf, or (on a page, sometimes) an artboard with the leaves.
    fn subtree(
        &self,
        parent: ParentRef,
        ids: &mut dyn IdGenerator,
        c: usize,
    ) -> (NodeId, Vec<Node>) {
        let root = NodeId::generate(ids);
        let artboard = matches!(parent, ParentRef::Page(_)) && c.is_multiple_of(4);
        let root_kind = match (&self.leaves[..], artboard) {
            (_, true) => NodeKind::Artboard(ArtboardData::new(Size::new(100.0, 100.0))),
            ([single], false) => single.clone(),
            _ => NodeKind::Group(GroupData::new()),
        };
        let mut root_node = Node::new(root, parent, "Inserted", root_kind);
        let mut nodes = Vec::new();
        if root_node.kind().is_container() {
            for kind in &self.leaves {
                let child = NodeId::generate(ids);
                nodes.push(Node::new(
                    child,
                    ParentRef::Node(root),
                    "Leaf",
                    kind.clone(),
                ));
                if let Some(children) = root_node.children_mut() {
                    children.push(child);
                }
            }
        }
        nodes.push(root_node);
        (root, nodes)
    }

    /// Inserts a [`Self::subtree`] into a page or container.
    fn insert_op(
        &self,
        doc: &Document,
        ids: &mut dyn IdGenerator,
        a: usize,
        b: usize,
        c: usize,
    ) -> Op {
        let mut parents: Vec<ParentRef> = doc.pages().iter().map(|&p| ParentRef::Page(p)).collect();
        parents.extend(
            all_nodes(doc)
                .into_iter()
                .filter(|&id| doc.node(id).is_some_and(|n| n.kind().is_container()))
                .map(ParentRef::Node),
        );
        let parent = parents[a % parents.len()];
        let index = b % (doc.children(parent).len() + 1);
        let (root, nodes) = self.subtree(parent, ids, c);
        Op::InsertSubtree {
            nodes,
            root,
            parent,
            index,
        }
    }

    /// Moves `id` to a page or to a container outside its own subtree.
    fn move_op(&self, doc: &Document, id: NodeId, b: usize, c: usize) -> Option<Op> {
        let node = doc.node(id)?;
        let mut parents: Vec<ParentRef> = doc.pages().iter().map(|&p| ParentRef::Page(p)).collect();
        if !matches!(node.kind(), NodeKind::Artboard(_)) {
            parents.extend(
                all_nodes(doc)
                    .into_iter()
                    .filter(|&target| {
                        target != id
                            && doc.node(target).is_some_and(|n| n.kind().is_container())
                            && !doc.ancestors(target).any(|ancestor| ancestor == id)
                    })
                    .map(ParentRef::Node),
            );
        }
        let parent = parents[b % parents.len()];
        let len = doc.children(parent).len() - usize::from(parent == node.parent());
        Some(Op::MoveNode {
            id,
            parent,
            index: c % (len + 1),
        })
    }

    /// Replaces a range between two character boundaries of a text node.
    fn edit_op(&self, doc: &Document, id: NodeId, b: usize, c: usize) -> Option<Op> {
        let NodeKind::Text(text) = doc.node(id)?.kind() else {
            return None;
        };
        let content = text.content();
        let bounds: Vec<usize> = content
            .char_indices()
            .map(|(i, _)| i)
            .chain(std::iter::once(content.len()))
            .collect();
        let (x, y) = (bounds[b % bounds.len()], bounds[c % bounds.len()]);
        Some(Op::EditText {
            id,
            range: x.min(y)..x.max(y),
            insert: self.text.clone(),
        })
    }
}

/// A sequence of ops that apply in order to `doc`: each is built against the
/// document as the ops before it left it.
pub(crate) fn valid_ops(doc: &Document, plans: &[OpPlan], ids: &mut dyn IdGenerator) -> Vec<Op> {
    let mut scratch = doc.clone();
    let mut ops = Vec::with_capacity(plans.len());
    for plan in plans {
        let op = plan.build(&scratch, ids);
        scratch.apply(op.clone()).expect("generated op is valid");
        ops.push(op);
    }
    ops
}

/// Property-test cases: `default`, or `CHROMAVEL_PROPTEST_CASES` when set.
/// `just test-rust` sets it to 10,000 for the release run (SPEC-ENG-002
/// section 10).
pub(crate) fn cases(default: u32) -> u32 {
    std::env::var("CHROMAVEL_PROPTEST_CASES")
        .ok()
        .and_then(|cases| cases.parse().ok())
        .unwrap_or(default)
}

/// How [`InvalidPlan`] breaks an op.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Breakage {
    /// The op as built.
    None,
    /// Its target or parent replaced by an ID that does not exist.
    MissingId,
    /// Its index far beyond the end.
    Index,
    /// A non-finite or out-of-range value in a patch.
    Value,
    /// A move into the node's own subtree.
    Cycle,
    /// A text range beyond the content or reversed.
    TextRange,
}

/// An op that is often invalid: a valid one from [`OpPlan`], then broken.
#[derive(Debug, Clone)]
pub(crate) struct InvalidPlan {
    plan: OpPlan,
    breakage: Breakage,
    pick: usize,
}

/// Plans for ops of every kind, about five in six of them broken.
pub(crate) fn invalid_plan() -> impl Strategy<Value = InvalidPlan> {
    let breakage = prop_oneof![
        Just(Breakage::None),
        Just(Breakage::MissingId),
        Just(Breakage::Index),
        Just(Breakage::Value),
        Just(Breakage::Cycle),
        Just(Breakage::TextRange),
    ];
    (op_plan(), breakage, any::<usize>()).prop_map(|(plan, breakage, pick)| InvalidPlan {
        plan,
        breakage,
        pick,
    })
}

impl InvalidPlan {
    /// The op, resolved against `doc` and then broken.
    pub(crate) fn build(&self, doc: &Document, ids: &mut dyn IdGenerator) -> Op {
        let mut op = self.plan.build(doc, ids);
        let missing = NodeId::from_raw(u128::MAX - 1);
        match (self.breakage, &mut op) {
            (
                Breakage::MissingId,
                Op::SetProps { id, .. } | Op::RemoveNode { id } | Op::EditText { id, .. },
            ) => {
                *id = missing;
            }
            (
                Breakage::MissingId,
                Op::InsertSubtree { parent, .. } | Op::MoveNode { parent, .. },
            ) => {
                *parent = ParentRef::Node(missing);
            }
            (
                Breakage::MissingId,
                Op::SetPageProps { id, .. } | Op::RemovePage { id } | Op::MovePage { id, .. },
            ) => {
                *id = PageId::from_raw(u128::MAX - 2);
            }
            (Breakage::MissingId, Op::RemoveGuide { id, .. } | Op::SetGuideProps { id, .. }) => {
                *id = GuideId::from_raw(u128::MAX - 3);
            }
            (Breakage::MissingId, Op::InsertGuide { page, .. }) => {
                *page = PageId::from_raw(u128::MAX - 2);
            }
            (
                Breakage::Index,
                Op::InsertSubtree { index, .. }
                | Op::MoveNode { index, .. }
                | Op::InsertPage { index, .. }
                | Op::MovePage { index, .. }
                | Op::InsertGuide { index, .. },
            ) => *index = index.saturating_add(1000),
            (Breakage::Value, Op::InsertGuide { guide, .. }) => guide.position = f64::NAN,
            (Breakage::Value, Op::SetGuideProps { patch, .. }) => {
                patch.position = Some(if self.pick.is_multiple_of(2) {
                    f64::INFINITY
                } else {
                    2e9
                });
            }
            (Breakage::Value, Op::SetProps { patch, .. }) => match self.pick % 3 {
                0 => patch.common.opacity = Some(f32::NAN),
                1 => patch.common.opacity = Some(1.5),
                _ => {
                    patch.common.transform =
                        Some(Affine::new([f64::INFINITY, 0.0, 0.0, 1.0, 0.0, 0.0]));
                }
            },
            (Breakage::Value, Op::SetDocumentProps { patch }) => patch.dpi = Some(-1.0),
            (Breakage::Cycle, _) => {
                let containers: Vec<NodeId> = all_nodes(doc)
                    .into_iter()
                    .filter(|&id| doc.node(id).is_some_and(|n| n.kind().is_container()))
                    .collect();
                if let Some(id) = pick(&containers, self.pick) {
                    let inside = doc.descendants(id).collect::<Vec<_>>();
                    let target = pick(&inside, self.pick / 7).unwrap_or(id);
                    op = Op::MoveNode {
                        id,
                        parent: ParentRef::Node(target),
                        index: 0,
                    };
                }
            }
            (Breakage::TextRange, Op::EditText { range, .. }) => {
                *range = if self.pick.is_multiple_of(2) {
                    range.start..range.end + 1000
                } else {
                    range.end + 1..range.start
                };
            }
            _ => {}
        }
        op
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    /// Reference pre-order of the subtree below `id`, back to front.
    fn reference_descendants(doc: &Document, id: NodeId, out: &mut Vec<NodeId>) {
        for &child in doc.node(id).map(Node::children).unwrap_or_default() {
            out.push(child);
            reference_descendants(doc, child, out);
        }
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(512))]

        // T-5: randomly generated valid trees pass validate().
        #[test]
        fn t5_generated_documents_are_valid(doc in document()) {
            prop_assert_eq!(doc.validate(), Ok(()));
        }

        // T-6: descendants visit each node once, in back-to-front pre-order.
        #[test]
        fn t6_descendants_visit_each_node_once_in_pre_order(doc in document()) {
            let mut seen = HashSet::new();
            for &page in doc.pages() {
                for &top in doc.children(ParentRef::Page(page)) {
                    let mut expected = Vec::new();
                    reference_descendants(&doc, top, &mut expected);
                    let actual: Vec<NodeId> = doc.descendants(top).collect();
                    prop_assert_eq!(&actual, &expected);
                    prop_assert!(seen.insert(top));
                    for id in actual {
                        prop_assert!(seen.insert(id), "visited twice: {}", id);
                    }
                }
            }
            prop_assert_eq!(seen.len(), doc.node_count());
        }

        // FR-12: equality is structural and deterministic.
        #[test]
        fn equal_plans_build_equal_documents(plan in doc_plan(30)) {
            let a = plan.build(&mut SequentialIds::new());
            let b = plan.build(&mut SequentialIds::new());
            prop_assert_eq!(&a, &b);
            prop_assert_eq!(a.clone(), a);
        }
    }

    #[test]
    fn documents_with_different_content_are_not_equal() {
        let mut ids = SequentialIds::new();
        let a = Document::new(&mut ids, "Doc", "Page 1");
        let mut b = a.clone();
        b.push_page(Page::new(PageId::from_raw(99), "Page 2"));
        assert_ne!(a, b);
        let mut c = a.clone();
        c.set_dpi(72.0);
        assert_ne!(a, c);
    }
}
