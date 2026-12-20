//! Ops: the only way a document changes (SPEC-ENG-002).
//!
//! An op is validated against the current document before anything changes;
//! an invalid op is rejected with an [`OpError`] whose code is stable and
//! machine-readable (SPEC-ENG-002 section 7).

mod structure;
mod toplevel;

pub(crate) use toplevel::guides_valid;

use std::fmt;
use std::ops::Range;

use crate::adjust;
use crate::asset::{AssetHash, AssetRef};
use crate::change::{Change, ChangeKind, ChangeSet};
use crate::document::{Document, Page};
use crate::guide::{Guide, GuidePatch};
use crate::id::{GuideId, NodeId, PageId};
use crate::node::{Node, ParentRef};
use crate::patch::{DocumentPatch, KindPatch, PagePatch, PropPatch};
use crate::validate::{
    Subject, geometry, positive_size, size, valid_box_mode, valid_opacity, valid_paint,
    valid_stroke, valid_text_style, valid_transform,
};

/// One reversible, ID-addressed change to a document (SPEC-ENG-002 section 6).
///
/// Ops are deterministic: they carry every value they set, and contain no
/// clock, random value or environment lookup (SPEC-COL-001 FR-4).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Op {
    /// Sets the properties named by `patch` on node `id`.
    SetProps {
        /// The node to change.
        id: NodeId,
        /// The properties to set.
        patch: PropPatch,
    },
    /// Inserts a detached subtree under `parent` at `index`. `nodes` holds the
    /// root and all its descendants, linked by their parent fields and child
    /// lists; the root's parent field is `parent`.
    InsertSubtree {
        /// The root and its descendants, in any order.
        nodes: Vec<Node>,
        /// The root of the subtree.
        root: NodeId,
        /// Where to insert it.
        parent: ParentRef,
        /// Position in the parent's child list, `0..=len`.
        index: usize,
    },
    /// Removes a node with its whole subtree.
    RemoveNode {
        /// The root of the subtree to remove.
        id: NodeId,
    },
    /// Moves a node, with its subtree, to `index` in `parent`'s child list
    /// (counted after the node is taken out of its current list).
    MoveNode {
        /// The node to move.
        id: NodeId,
        /// The new parent.
        parent: ParentRef,
        /// Position in the new parent's child list.
        index: usize,
    },
    /// Replaces the bytes `range` of a text node's content with `insert`.
    /// Offsets are UTF-8 byte offsets on character boundaries; setting the whole
    /// content is an edit over the full range (SPEC-COL-001 FR-15).
    EditText {
        /// The text node.
        id: NodeId,
        /// Byte range to replace.
        #[serde(with = "crate::wire::range")]
        range: Range<usize>,
        /// Text to put in its place.
        insert: String,
    },
    /// Sets the properties named by `patch` on page `id`.
    SetPageProps {
        /// The page to change.
        id: PageId,
        /// The properties to set.
        patch: PagePatch,
    },
    /// Inserts a page with its nodes at `index` in the page list. `nodes` holds
    /// every node of the subtrees listed in the page's child list.
    InsertPage {
        /// The page, with its child list.
        page: Page,
        /// The nodes on the page, in any order.
        nodes: Vec<Node>,
        /// Position in the page list, `0..=len`.
        index: usize,
    },
    /// Removes a page with all its nodes. The last page cannot be removed.
    RemovePage {
        /// The page to remove.
        id: PageId,
    },
    /// Moves a page to `index` in the page list (counted after it is taken out).
    MovePage {
        /// The page to move.
        id: PageId,
        /// Its new position.
        index: usize,
    },
    /// Sets the document properties named by `patch`.
    SetDocumentProps {
        /// The properties to set.
        patch: DocumentPatch,
    },
    /// Adds an asset reference to the asset table.
    AddAsset {
        /// The reference; its hash must not be in the table.
        asset: AssetRef,
    },
    /// Removes an asset reference that no node uses.
    RemoveAsset {
        /// Hash of the asset.
        hash: AssetHash,
    },
    /// Inserts a guide at `index` in page `page`'s guide list (SPEC-EDT-011
    /// FR-18). Inverse: `RemoveGuide`.
    InsertGuide {
        /// The page.
        page: PageId,
        /// The guide; its ID must not be on the page.
        guide: Guide,
        /// Position in the guide list, `0..=len`.
        index: usize,
    },
    /// Removes guide `id` of page `page`. Inverse: `InsertGuide` with the
    /// removed guide at its index.
    RemoveGuide {
        /// The page.
        page: PageId,
        /// The guide.
        id: GuideId,
    },
    /// Sets the fields named by `patch` on guide `id` of page `page`. Inverse:
    /// `SetGuideProps` with the previous values.
    SetGuideProps {
        /// The page.
        page: PageId,
        /// The guide.
        id: GuideId,
        /// The fields to set.
        patch: GuidePatch,
    },
}

/// Why an op was rejected; each has a stable code (SPEC-ENG-002 section 7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OpErrorCode {
    /// The target node, page or asset does not exist.
    NodeNotFound,
    /// The parent does not exist.
    ParentNotFound,
    /// The parent cannot have children, or an artboard would be placed inside a node.
    InvalidParent,
    /// A node would be moved into its own subtree.
    WouldCreateCycle,
    /// An index is beyond the child or page count.
    IndexOutOfRange,
    /// An inserted node, page or asset has an ID that already exists.
    DuplicateId,
    /// A kind patch does not match the node's kind.
    KindMismatch,
    /// A value violates an invariant (non-finite, negative size, out-of-range
    /// opacity), or a text range is out of bounds or not on character boundaries.
    InvalidValue,
    /// An asset to remove is referenced by a node.
    AssetInUse,
    /// A node references an asset hash that has no asset reference.
    AssetMissing,
    /// The node count or depth limit would be exceeded.
    LimitExceeded,
}

impl OpErrorCode {
    /// Every code, in declaration order.
    pub const ALL: [Self; 11] = [
        Self::NodeNotFound,
        Self::ParentNotFound,
        Self::InvalidParent,
        Self::WouldCreateCycle,
        Self::IndexOutOfRange,
        Self::DuplicateId,
        Self::KindMismatch,
        Self::InvalidValue,
        Self::AssetInUse,
        Self::AssetMissing,
        Self::LimitExceeded,
    ];

    /// The stable code, such as `op.node_not_found`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NodeNotFound => "op.node_not_found",
            Self::ParentNotFound => "op.parent_not_found",
            Self::InvalidParent => "op.invalid_parent",
            Self::WouldCreateCycle => "op.would_create_cycle",
            Self::IndexOutOfRange => "op.index_out_of_range",
            Self::DuplicateId => "op.duplicate_id",
            Self::KindMismatch => "op.kind_mismatch",
            Self::InvalidValue => "op.invalid_value",
            Self::AssetInUse => "op.asset_in_use",
            Self::AssetMissing => "op.asset_missing",
            Self::LimitExceeded => "op.limit_exceeded",
        }
    }
}

impl fmt::Display for OpErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// An op was rejected; the document is unchanged.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{code}: {}", describe(*.subject))]
pub struct OpError {
    code: OpErrorCode,
    subject: Subject,
    op_index: Option<usize>,
}

/// Text form of a subject in an error message.
fn describe(subject: Subject) -> String {
    match subject {
        Subject::Document => "document".to_owned(),
        Subject::Page(id) => format!("page {id}"),
        Subject::Node(id) => format!("node {id}"),
        Subject::Asset(hash) => format!("asset {hash}"),
    }
}

impl OpError {
    /// An error with this code about this subject.
    #[must_use]
    pub const fn new(code: OpErrorCode, subject: Subject) -> Self {
        Self {
            code,
            subject,
            op_index: None,
        }
    }

    /// The same error, raised by the op at this index of a transaction.
    #[must_use]
    pub const fn at_op(mut self, index: usize) -> Self {
        self.op_index = Some(index);
        self
    }

    /// Why the op was rejected.
    #[must_use]
    pub const fn code(&self) -> OpErrorCode {
        self.code
    }

    /// The node, page, asset or document the error is about.
    #[must_use]
    pub const fn subject(&self) -> Subject {
        self.subject
    }

    /// Index of the failing op within its transaction, when it was applied as
    /// part of one.
    #[must_use]
    pub const fn op_index(&self) -> Option<usize> {
        self.op_index
    }
}

impl Document {
    /// Applies one op: validates it against the current document, then changes
    /// the document. Returns the inverse op and the change records. On error
    /// nothing has changed (SPEC-ENG-002 FR-2, FR-3).
    ///
    /// This is the only function that changes a document. It is crate-visible:
    /// everything outside the crate changes a document through transactions.
    // Removed in step 6, when transactions call it; `expect` would not keep its
    // callees alive.
    pub(crate) fn apply(&mut self, op: Op) -> Result<(Op, ChangeSet), OpError> {
        match op {
            Op::SetProps { id, patch } => self.set_props(id, patch),
            Op::InsertSubtree {
                nodes,
                root,
                parent,
                index,
            } => self.insert_subtree(nodes, root, parent, index),
            Op::RemoveNode { id } => self.remove_node(id),
            Op::MoveNode { id, parent, index } => self.move_node(id, parent, index),
            Op::EditText { id, range, insert } => self.edit_text(id, range, &insert),
            Op::SetPageProps { id, patch } => self.set_page_props(id, patch),
            Op::InsertPage { page, nodes, index } => self.insert_page(page, nodes, index),
            Op::RemovePage { id } => self.remove_page(id),
            Op::MovePage { id, index } => self.move_page(id, index),
            Op::SetDocumentProps { patch } => self.set_document_props(patch),
            Op::AddAsset { asset } => self.add_asset(asset),
            Op::RemoveAsset { hash } => self.remove_asset(hash),
            Op::InsertGuide { page, guide, index } => self.insert_guide(page, guide, index),
            Op::RemoveGuide { page, id } => self.remove_guide(page, id),
            Op::SetGuideProps { page, id, patch } => self.set_guide_props(page, id, patch),
        }
    }

    fn set_props(&mut self, id: NodeId, patch: PropPatch) -> Result<(Op, ChangeSet), OpError> {
        let not_found = || OpError::new(OpErrorCode::NodeNotFound, Subject::Node(id));
        let node = self.node(id).ok_or_else(not_found)?;
        self.check_patch(node, &patch)?;
        let node = self.node_mut(id).ok_or_else(not_found)?;
        let (previous, mask) = patch.apply_to(node);
        let mut changes = ChangeSet::new();
        changes.push(Change::node(id, ChangeKind::Props(mask)));
        Ok((
            Op::SetProps {
                id,
                patch: previous,
            },
            changes,
        ))
    }

    /// Checks that `patch` can be applied to `node`: its kind patch matches,
    /// every value it sets keeps the invariants, and an image asset it sets is
    /// in the asset table.
    fn check_patch(&self, node: &Node, patch: &PropPatch) -> Result<(), OpError> {
        let error = |code| OpError::new(code, Subject::Node(node.id()));
        let common = &patch.common;
        let common_ok = common.transform.is_none_or(valid_transform)
            && common.opacity.is_none_or(valid_opacity);
        if !common_ok {
            return Err(error(OpErrorCode::InvalidValue));
        }
        let Some(kind) = &patch.kind else {
            return Ok(());
        };
        if !kind.matches(node.kind()) {
            return Err(error(OpErrorCode::KindMismatch));
        }
        let paint_ok = |paint: &Option<Option<_>>| {
            paint
                .as_ref()
                .is_none_or(|paint: &Option<_>| paint.as_ref().is_none_or(valid_paint))
        };
        let kind_ok = match kind {
            KindPatch::Artboard(p) => p.size.is_none_or(positive_size) && paint_ok(&p.background),
            KindPatch::Shape(p) => {
                p.geometry.is_none_or(geometry)
                    && p.size.is_none_or(size)
                    && paint_ok(&p.fill)
                    && p.stroke
                        .as_ref()
                        .is_none_or(|stroke| stroke.as_ref().is_none_or(valid_stroke))
            }
            KindPatch::Image(p) => {
                p.size.is_none_or(size)
                    && p.adjustments
                        .as_deref()
                        .is_none_or(|stack| adjust::stack_problem(stack).is_none())
            }
            KindPatch::Text(p) => {
                p.style.as_ref().is_none_or(valid_text_style)
                    && p.box_mode.is_none_or(valid_box_mode)
            }
        };
        if !kind_ok {
            return Err(error(OpErrorCode::InvalidValue));
        }
        if let KindPatch::Image(p) = kind
            && p.asset.is_some_and(|hash| self.asset(hash).is_none())
        {
            return Err(error(OpErrorCode::AssetMissing));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;
    use crate::asset::AssetHash;
    use crate::id::NodeId;

    #[test]
    fn codes_are_stable_and_distinct() {
        let codes: Vec<&str> = OpErrorCode::ALL.iter().map(|c| c.as_str()).collect();
        assert_eq!(
            codes,
            [
                "op.node_not_found",
                "op.parent_not_found",
                "op.invalid_parent",
                "op.would_create_cycle",
                "op.index_out_of_range",
                "op.duplicate_id",
                "op.kind_mismatch",
                "op.invalid_value",
                "op.asset_in_use",
                "op.asset_missing",
                "op.limit_exceeded",
            ]
        );
        assert_eq!(codes.iter().collect::<HashSet<_>>().len(), codes.len());
    }

    #[test]
    fn error_carries_code_subject_and_op_index() {
        let error = OpError::new(
            OpErrorCode::NodeNotFound,
            Subject::Node(NodeId::from_raw(1)),
        );
        assert_eq!(error.code(), OpErrorCode::NodeNotFound);
        assert_eq!(error.subject(), Subject::Node(NodeId::from_raw(1)));
        assert_eq!(error.op_index(), None);
        assert_eq!(
            error.to_string(),
            "op.node_not_found: node 00000000000000000000000000000001"
        );
        assert_eq!(error.at_op(2).op_index(), Some(2));

        let asset = OpError::new(
            OpErrorCode::AssetInUse,
            Subject::Asset(AssetHash::from_bytes([0xab; 32])),
        );
        assert_eq!(
            asset.to_string(),
            format!("op.asset_in_use: asset {}", "ab".repeat(32))
        );
        let doc = OpError::new(OpErrorCode::InvalidValue, Subject::Document);
        assert_eq!(doc.to_string(), "op.invalid_value: document");
    }
}

#[cfg(test)]
mod apply_tests {
    use super::*;
    use crate::asset::{AssetHash, AssetRef};
    use crate::change::PropMask;
    use crate::geometry::{Affine, Size};
    use crate::id::SequentialIds;
    use crate::node::{
        ArtboardData, ImageData, NodeKind, ParentRef, ShapeData, ShapeGeometry, TextBoxMode,
        TextData, TextStyle,
    };
    use crate::paint::{Color, Paint, Stroke};
    use crate::patch::{ArtboardPatch, CommonPatch, ImagePatch, KindPatch, ShapePatch, TextPatch};

    struct Fixture {
        doc: Document,
        artboard: NodeId,
        shape: NodeId,
        image: NodeId,
        text: NodeId,
    }

    const ASSET: AssetHash = AssetHash::from_bytes([3; 32]);

    fn fixture() -> Fixture {
        let mut ids = SequentialIds::new();
        let mut doc = Document::new(&mut ids, "Doc", "Page 1");
        let page = doc.pages()[0];
        let mut add = |doc: &mut Document, parent, kind| {
            let id = NodeId::generate(&mut ids);
            doc.push_node(Node::new(id, parent, "Node", kind));
            id
        };
        let artboard = add(
            &mut doc,
            ParentRef::Page(page),
            NodeKind::Artboard(ArtboardData::new(Size::new(100.0, 100.0))),
        );
        let inside = ParentRef::Node(artboard);
        let shape = add(
            &mut doc,
            inside,
            NodeKind::Shape(ShapeData::new(
                ShapeGeometry::Ellipse,
                Size::new(10.0, 10.0),
            )),
        );
        doc.push_asset(AssetRef::new(ASSET, "image/png", 8));
        let image = add(
            &mut doc,
            inside,
            NodeKind::Image(ImageData::new(ASSET, Size::new(4.0, 4.0))),
        );
        let text = add(
            &mut doc,
            inside,
            NodeKind::Text(TextData::new("Hello", TextStyle::new("Inter"))),
        );
        Fixture {
            doc,
            artboard,
            shape,
            image,
            text,
        }
    }

    fn set(id: NodeId, patch: PropPatch) -> Op {
        Op::SetProps { id, patch }
    }

    fn common(common: CommonPatch) -> PropPatch {
        PropPatch {
            common,
            ..PropPatch::default()
        }
    }

    fn kind(kind: KindPatch) -> PropPatch {
        PropPatch {
            kind: Some(kind),
            ..PropPatch::default()
        }
    }

    /// Applies `op`, expecting `code`, and checks that nothing changed.
    fn assert_rejected(doc: &mut Document, op: &Op, code: OpErrorCode) {
        let before = doc.clone();
        let error = doc.apply(op.clone()).expect_err("op must be rejected");
        assert_eq!(error.code(), code, "{op:?}");
        assert_eq!(doc, &before, "a rejected op changes nothing");
    }

    // T-4 (SetProps): each error code from a minimal failing case.
    #[test]
    fn t4_set_props_rejects_invalid_ops_with_specific_codes() {
        let Fixture {
            mut doc,
            artboard,
            shape,
            image,
            text,
        } = fixture();
        let doc = &mut doc;
        assert_rejected(
            doc,
            &set(NodeId::from_raw(999), PropPatch::default()),
            OpErrorCode::NodeNotFound,
        );
        assert_rejected(
            doc,
            &set(shape, kind(KindPatch::Text(TextPatch::default()))),
            OpErrorCode::KindMismatch,
        );
        let invalid = [
            (
                shape,
                common(CommonPatch {
                    opacity: Some(1.5),
                    ..CommonPatch::default()
                }),
            ),
            (
                shape,
                common(CommonPatch {
                    transform: Some(Affine::scale(0.0)),
                    ..CommonPatch::default()
                }),
            ),
            (
                shape,
                common(CommonPatch {
                    transform: Some(Affine::translate((f64::NAN, 0.0))),
                    ..CommonPatch::default()
                }),
            ),
            (
                shape,
                kind(KindPatch::Shape(ShapePatch {
                    size: Some(Size::new(-1.0, 1.0)),
                    ..ShapePatch::default()
                })),
            ),
            (
                shape,
                kind(KindPatch::Shape(ShapePatch {
                    geometry: Some(ShapeGeometry::Polygon { sides: 2 }),
                    ..ShapePatch::default()
                })),
            ),
            (
                shape,
                kind(KindPatch::Shape(ShapePatch {
                    stroke: Some(Some(
                        Stroke::new(Paint::Solid(Color::BLACK), 1.0).with_miter_limit(0.5),
                    )),
                    ..ShapePatch::default()
                })),
            ),
            (
                shape,
                kind(KindPatch::Shape(ShapePatch {
                    fill: Some(Some(Paint::Solid(Color::new(2.0, 0.0, 0.0, 1.0)))),
                    ..ShapePatch::default()
                })),
            ),
            (
                artboard,
                kind(KindPatch::Artboard(ArtboardPatch {
                    size: Some(Size::new(0.0, 10.0)),
                    ..ArtboardPatch::default()
                })),
            ),
            (
                image,
                kind(KindPatch::Image(ImagePatch {
                    size: Some(Size::new(f64::INFINITY, 1.0)),
                    ..ImagePatch::default()
                })),
            ),
            (
                text,
                kind(KindPatch::Text(TextPatch {
                    style: Some(TextStyle::new("Inter").with_weight(50)),
                    ..TextPatch::default()
                })),
            ),
            (
                text,
                kind(KindPatch::Text(TextPatch {
                    box_mode: Some(TextBoxMode::FixedWidth { width: 0.0 }),
                    ..TextPatch::default()
                })),
            ),
        ];
        for (id, patch) in invalid {
            assert_rejected(doc, &set(id, patch), OpErrorCode::InvalidValue);
        }
        assert_rejected(
            doc,
            &set(
                image,
                kind(KindPatch::Image(ImagePatch {
                    asset: Some(AssetHash::from_bytes([9; 32])),
                    ..ImagePatch::default()
                })),
            ),
            OpErrorCode::AssetMissing,
        );
        assert_eq!(doc.validate(), Ok(()));
    }

    // SPEC-IMG-001 T-15: a stack patch applies, reports `ADJUSTMENTS`, inverts to
    // the previous stack, and a stack that breaks FR-15 is `InvalidValue`.
    #[test]
    fn t15_adjustment_stacks_apply_and_invert() {
        use crate::adjust::{AdjustmentId, AdjustmentInstance, MAX_ADJUSTMENTS};
        let Fixture { mut doc, image, .. } = fixture();
        let instance = AdjustmentInstance::new(AdjustmentId::new("chromavel.test.invert").unwrap())
            .with_params([("amount".to_owned(), serde_json::json!(1))].into());
        let stack = |adjustments: Vec<AdjustmentInstance>| {
            kind(KindPatch::Image(ImagePatch {
                adjustments: Some(adjustments),
                ..ImagePatch::default()
            }))
        };
        let before = doc.clone();
        let (inverse, changes) = doc
            .apply(set(image, stack(vec![instance.clone(); 2])))
            .expect("valid op");
        assert_eq!(
            changes.iter().collect::<Vec<_>>(),
            vec![Change::node(
                image,
                ChangeKind::Props(PropMask::ADJUSTMENTS)
            )]
        );
        assert_eq!(inverse, set(image, stack(Vec::new())));
        let Some(NodeKind::Image(data)) = doc.node(image).map(Node::kind) else {
            panic!("image")
        };
        assert_eq!(data.adjustments().len(), 2);
        assert_eq!(doc.validate(), Ok(()));
        doc.apply(inverse).expect("inverse applies");
        assert_eq!(doc, before);
        assert_rejected(
            &mut doc,
            &set(image, stack(vec![instance.clone(); MAX_ADJUSTMENTS + 1])),
            OpErrorCode::InvalidValue,
        );
        let unnamed = instance.with_params([(String::new(), serde_json::json!(1))].into());
        assert_rejected(
            &mut doc,
            &set(image, stack(vec![unnamed])),
            OpErrorCode::InvalidValue,
        );
    }

    /// Applies `patch` to `id` and returns the records.
    fn changes(doc: &mut Document, id: NodeId, patch: PropPatch) -> Vec<Change> {
        let (_, changes) = doc.apply(set(id, patch)).expect("valid op");
        changes.iter().collect()
    }

    // T-10: change masks are minimal: a rename yields only NAME, a move only TRANSFORM.
    #[test]
    fn t10_change_masks_are_minimal_per_property_class() {
        let Fixture {
            mut doc,
            artboard,
            shape,
            image,
            text,
        } = fixture();
        let only = |id, mask| vec![Change::node(id, ChangeKind::Props(mask))];
        let rename = common(CommonPatch {
            name: Some("Banner".into()),
            ..CommonPatch::default()
        });
        assert_eq!(
            changes(&mut doc, shape, rename),
            only(shape, PropMask::NAME)
        );
        let moved = common(CommonPatch {
            transform: Some(Affine::translate((10.0, 0.0))),
            ..CommonPatch::default()
        });
        assert_eq!(
            changes(&mut doc, shape, moved),
            only(shape, PropMask::TRANSFORM)
        );
        let cases = [
            (
                shape,
                common(CommonPatch {
                    opacity: Some(0.5),
                    ..CommonPatch::default()
                }),
                PropMask::OPACITY,
            ),
            (
                shape,
                common(CommonPatch {
                    visible: Some(false),
                    ..CommonPatch::default()
                }),
                PropMask::VISIBILITY,
            ),
            (
                shape,
                common(CommonPatch {
                    locked: Some(true),
                    ..CommonPatch::default()
                }),
                PropMask::LOCK,
            ),
            (
                shape,
                kind(KindPatch::Shape(ShapePatch {
                    size: Some(Size::new(20.0, 5.0)),
                    ..ShapePatch::default()
                })),
                PropMask::GEOMETRY,
            ),
            (
                shape,
                kind(KindPatch::Shape(ShapePatch {
                    fill: Some(None),
                    ..ShapePatch::default()
                })),
                PropMask::PAINT,
            ),
            (
                artboard,
                kind(KindPatch::Artboard(ArtboardPatch {
                    clip_content: Some(false),
                    ..ArtboardPatch::default()
                })),
                PropMask::GEOMETRY,
            ),
            (
                image,
                kind(KindPatch::Image(ImagePatch {
                    size: Some(Size::new(8.0, 8.0)),
                    ..ImagePatch::default()
                })),
                PropMask::GEOMETRY,
            ),
            (
                text,
                kind(KindPatch::Text(TextPatch {
                    style: Some(TextStyle::new("Inter").with_size(12.0)),
                    ..TextPatch::default()
                })),
                PropMask::TEXT,
            ),
            (
                text,
                PropPatch {
                    extensions: vec![("org.example".into(), Some(serde_json::json!(true)))],
                    ..PropPatch::default()
                },
                PropMask::EXTENSIONS,
            ),
        ];
        for (id, patch, mask) in cases {
            assert_eq!(
                changes(&mut doc, id, patch.clone()),
                only(id, mask),
                "{patch:?}"
            );
        }
        assert_eq!(doc.validate(), Ok(()));
    }

    #[test]
    fn setting_equal_values_succeeds_without_change_records() {
        let Fixture { mut doc, shape, .. } = fixture();
        let before = doc.clone();
        let patch = common(CommonPatch {
            name: Some("Node".into()),
            opacity: Some(1.0),
            ..CommonPatch::default()
        });
        let (inverse, changes) = doc.apply(set(shape, patch.clone())).expect("valid op");
        assert!(changes.is_empty());
        assert_eq!(inverse, set(shape, patch));
        assert_eq!(doc, before);
    }

    #[test]
    fn group_accepts_common_patches_but_no_kind_patch() {
        let Fixture {
            mut doc, artboard, ..
        } = fixture();
        let group = NodeId::from_raw(1000);
        doc.push_node(Node::new(
            group,
            ParentRef::Node(artboard),
            "Group",
            NodeKind::Group(crate::node::GroupData::new()),
        ));
        let rename = common(CommonPatch {
            name: Some("G".into()),
            ..CommonPatch::default()
        });
        assert_eq!(
            changes(&mut doc, group, rename),
            [Change::node(group, ChangeKind::Props(PropMask::NAME))]
        );
        assert_rejected(
            &mut doc,
            &set(group, kind(KindPatch::Shape(ShapePatch::default()))),
            OpErrorCode::KindMismatch,
        );
    }
}
