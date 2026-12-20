//! Page, document and asset ops (SPEC-ENG-002 section 6): `SetPageProps`,
//! `InsertPage`, `RemovePage`, `MovePage`, `SetDocumentProps`, `AddAsset` and
//! `RemoveAsset`; and the guide ops of SPEC-EDT-011 (ADR-028): `InsertGuide`,
//! `RemoveGuide` and `SetGuideProps`.
//!
//! A missing page, asset or guide is reported with `op.node_not_found`, the
//! code for a target that does not exist. Guide errors are about their page.

use super::{Op, OpError, OpErrorCode};
use crate::asset::{AssetHash, AssetRef};
use crate::change::PropMask;
use crate::change::{Change, ChangeKind, ChangeSet};
use crate::document::{Document, Page};
use crate::guide::{Guide, GuidePatch, MAX_GUIDES_PER_PAGE, valid_position};
use crate::id::{GuideId, NodeId, PageId};
use crate::node::{Node, NodeKind, ParentRef};
use crate::patch::{DocumentPatch, PagePatch};
use crate::validate::{Limits, MAX_COORDINATE, Subject, in_range};

/// The inverse op and the change records of an applied op.
type Applied = Result<(Op, ChangeSet), OpError>;

fn page_error(code: OpErrorCode, id: PageId) -> OpError {
    OpError::new(code, Subject::Page(id))
}

fn asset_error(code: OpErrorCode, hash: AssetHash) -> OpError {
    OpError::new(code, Subject::Asset(hash))
}

/// Invariant I-13 for one page's guides: distinct IDs, at most
/// [`MAX_GUIDES_PER_PAGE`], valid positions.
pub(crate) fn guides_valid(guides: &[Guide]) -> bool {
    guides.len() <= MAX_GUIDES_PER_PAGE
        && guides.iter().all(|guide| valid_position(guide.position))
        && guides
            .iter()
            .enumerate()
            .all(|(i, guide)| guides[..i].iter().all(|other| other.id != guide.id))
}

/// The change record of a guide op: a page change with `GUIDES`.
fn guides_changed(page: PageId) -> ChangeSet {
    let mut changes = ChangeSet::new();
    changes.push(Change::page(page, ChangeKind::Props(PropMask::GUIDES)));
    changes
}

impl Document {
    pub(super) fn insert_guide(&mut self, page: PageId, guide: Guide, index: usize) -> Applied {
        let data = self
            .page_data
            .get_mut(&page)
            .ok_or_else(|| page_error(OpErrorCode::NodeNotFound, page))?;
        if data.guides.iter().any(|other| other.id == guide.id) {
            return Err(page_error(OpErrorCode::DuplicateId, page));
        }
        if index > data.guides.len() {
            return Err(page_error(OpErrorCode::IndexOutOfRange, page));
        }
        if !valid_position(guide.position) {
            return Err(page_error(OpErrorCode::InvalidValue, page));
        }
        if data.guides.len() >= MAX_GUIDES_PER_PAGE {
            return Err(page_error(OpErrorCode::LimitExceeded, page));
        }
        let id = guide.id;
        data.guides.insert(index, guide);
        Ok((Op::RemoveGuide { page, id }, guides_changed(page)))
    }

    pub(super) fn remove_guide(&mut self, page: PageId, id: GuideId) -> Applied {
        let data = self
            .page_data
            .get_mut(&page)
            .ok_or_else(|| page_error(OpErrorCode::NodeNotFound, page))?;
        let index = data
            .guides
            .iter()
            .position(|guide| guide.id == id)
            .ok_or_else(|| page_error(OpErrorCode::NodeNotFound, page))?;
        let guide = data.guides.remove(index);
        Ok((Op::InsertGuide { page, guide, index }, guides_changed(page)))
    }

    pub(super) fn set_guide_props(
        &mut self,
        page: PageId,
        id: GuideId,
        patch: GuidePatch,
    ) -> Applied {
        let data = self
            .page_data
            .get_mut(&page)
            .ok_or_else(|| page_error(OpErrorCode::NodeNotFound, page))?;
        let guide = data
            .guides
            .iter_mut()
            .find(|guide| guide.id == id)
            .ok_or_else(|| page_error(OpErrorCode::NodeNotFound, page))?;
        if patch.position.is_some_and(|p| !valid_position(p)) {
            return Err(page_error(OpErrorCode::InvalidValue, page));
        }
        let (previous, changed) = patch.apply_to(guide);
        let changes = if changed {
            guides_changed(page)
        } else {
            ChangeSet::new()
        };
        Ok((
            Op::SetGuideProps {
                page,
                id,
                patch: previous,
            },
            changes,
        ))
    }

    pub(super) fn set_page_props(&mut self, id: PageId, patch: PagePatch) -> Applied {
        let page = self
            .page_data
            .get_mut(&id)
            .ok_or_else(|| page_error(OpErrorCode::NodeNotFound, id))?;
        let (previous, mask) = patch.apply_to(page);
        let mut changes = ChangeSet::new();
        changes.push(Change::page(id, ChangeKind::Props(mask)));
        Ok((
            Op::SetPageProps {
                id,
                patch: previous,
            },
            changes,
        ))
    }

    pub(super) fn insert_page(&mut self, page: Page, nodes: Vec<Node>, index: usize) -> Applied {
        let id = page.id;
        if self.page_data.contains_key(&id) || self.pages.contains(&id) {
            return Err(page_error(OpErrorCode::DuplicateId, id));
        }
        if !guides_valid(&page.guides) {
            return Err(page_error(OpErrorCode::InvalidValue, id));
        }
        if index > self.pages.len() {
            return Err(page_error(OpErrorCode::IndexOutOfRange, id));
        }
        let limits = Limits::default();
        let height = self.check_subtrees(&nodes, &page.children, ParentRef::Page(id))?;
        if self.node_count() + nodes.len() > limits.max_nodes || height > limits.max_depth {
            return Err(page_error(OpErrorCode::LimitExceeded, id));
        }
        let mut changes = ChangeSet::new();
        changes.push(Change::page(id, ChangeKind::Inserted));
        for node in nodes {
            changes.push(Change::node(node.id(), ChangeKind::Inserted));
            self.put_node(node);
        }
        self.pages.insert(index, id);
        self.page_data.insert(id, page);
        Ok((Op::RemovePage { id }, changes))
    }

    pub(super) fn remove_page(&mut self, id: PageId) -> Applied {
        let index = self
            .pages
            .iter()
            .position(|&page| page == id)
            .ok_or_else(|| page_error(OpErrorCode::NodeNotFound, id))?;
        if self.pages.len() == 1 {
            // A document always has a page (I-9).
            return Err(page_error(OpErrorCode::InvalidValue, id));
        }
        let page = self
            .page_data
            .remove(&id)
            .ok_or_else(|| page_error(OpErrorCode::NodeNotFound, id))?;
        self.pages.remove(index);
        let ids: Vec<NodeId> = page
            .children
            .iter()
            .flat_map(|&top| std::iter::once(top).chain(self.descendants(top)))
            .collect();
        let mut changes = ChangeSet::new();
        changes.push(Change::page(id, ChangeKind::Removed));
        let mut nodes = Vec::with_capacity(ids.len());
        for removed in ids {
            if let Some(node) = self.take_node(removed) {
                changes.push(Change::node(removed, ChangeKind::Removed));
                nodes.push(node);
            }
        }
        Ok((Op::InsertPage { page, nodes, index }, changes))
    }

    pub(super) fn move_page(&mut self, id: PageId, index: usize) -> Applied {
        let old_index = self
            .pages
            .iter()
            .position(|&page| page == id)
            .ok_or_else(|| page_error(OpErrorCode::NodeNotFound, id))?;
        if index >= self.pages.len() {
            return Err(page_error(OpErrorCode::IndexOutOfRange, id));
        }
        let mut changes = ChangeSet::new();
        if index != old_index {
            self.pages.remove(old_index);
            self.pages.insert(index, id);
            changes.push(Change::page(id, ChangeKind::Moved));
        }
        let inverse = Op::MovePage {
            id,
            index: old_index,
        };
        Ok((inverse, changes))
    }

    pub(super) fn set_document_props(&mut self, patch: DocumentPatch) -> Applied {
        if patch
            .dpi
            .is_some_and(|dpi| !in_range(dpi, f64::MIN_POSITIVE, MAX_COORDINATE))
        {
            return Err(OpError::new(OpErrorCode::InvalidValue, Subject::Document));
        }
        let (previous, changed) = patch.apply_to(self);
        let mut changes = ChangeSet::new();
        if changed {
            changes.push(Change::document());
        }
        Ok((Op::SetDocumentProps { patch: previous }, changes))
    }

    pub(super) fn add_asset(&mut self, asset: AssetRef) -> Applied {
        let hash = asset.hash();
        if self.assets.contains_key(&hash) {
            return Err(asset_error(OpErrorCode::DuplicateId, hash));
        }
        self.assets.insert(hash, asset);
        let mut changes = ChangeSet::new();
        changes.push(Change::assets());
        Ok((Op::RemoveAsset { hash }, changes))
    }

    pub(super) fn remove_asset(&mut self, hash: AssetHash) -> Applied {
        if !self.assets.contains_key(&hash) {
            return Err(asset_error(OpErrorCode::NodeNotFound, hash));
        }
        let in_use = self
            .nodes
            .values()
            .any(|node| matches!(node.kind(), NodeKind::Image(image) if image.asset() == hash));
        if in_use {
            return Err(asset_error(OpErrorCode::AssetInUse, hash));
        }
        let asset = self
            .assets
            .remove(&hash)
            .ok_or_else(|| asset_error(OpErrorCode::NodeNotFound, hash))?;
        let mut changes = ChangeSet::new();
        changes.push(Change::assets());
        Ok((Op::AddAsset { asset }, changes))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::change::PropMask;
    use crate::geometry::Size;
    use crate::guide::GuideAxis;
    use crate::id::SequentialIds;
    use crate::node::{ArtboardData, GroupData, ImageData};

    /// Two pages; the first holds an artboard with an image and a group.
    struct Fixture {
        doc: Document,
        first: PageId,
        second: PageId,
        artboard: NodeId,
        image: NodeId,
    }

    const USED: AssetHash = AssetHash::from_bytes([1; 32]);
    const UNUSED: AssetHash = AssetHash::from_bytes([2; 32]);

    fn fixture() -> Fixture {
        let mut ids = SequentialIds::new();
        let mut doc = Document::new(&mut ids, "Doc", "Page 1");
        let first = doc.pages()[0];
        let second = PageId::generate(&mut ids);
        doc.push_page(Page::new(second, "Page 2"));
        doc.push_asset(AssetRef::new(USED, "image/png", 4));
        doc.push_asset(AssetRef::new(UNUSED, "image/jpeg", 8));
        let artboard = NodeId::generate(&mut ids);
        doc.push_node(Node::new(
            artboard,
            ParentRef::Page(first),
            "Artboard",
            NodeKind::Artboard(ArtboardData::new(Size::new(10.0, 10.0))),
        ));
        let image = NodeId::generate(&mut ids);
        doc.push_node(Node::new(
            image,
            ParentRef::Node(artboard),
            "Image",
            NodeKind::Image(ImageData::new(USED, Size::new(1.0, 1.0))),
        ));
        doc.push_node(Node::new(
            NodeId::generate(&mut ids),
            ParentRef::Node(artboard),
            "Group",
            NodeKind::Group(GroupData::new()),
        ));
        Fixture {
            doc,
            first,
            second,
            artboard,
            image,
        }
    }

    /// Applies `op`, its inverse, and the inverse of that, checking the states;
    /// returns the records of `op`.
    fn round_trip(doc: &mut Document, op: &Op) -> ChangeSet {
        let before = doc.clone();
        let (inverse, changes) = doc.apply(op.clone()).expect("valid op");
        assert_eq!(doc.validate(), Ok(()), "{op:?}");
        let after = doc.clone();
        let (redo, _) = doc.apply(inverse).expect("valid inverse");
        assert_eq!(doc, &before, "{op:?}");
        doc.apply(redo).expect("valid redo");
        assert_eq!(doc, &after, "{op:?}");
        changes
    }

    fn assert_rejected(doc: &mut Document, op: &Op, code: OpErrorCode) {
        let before = doc.clone();
        let result = doc.apply(op.clone());
        assert_eq!(
            result.map(|_| ()).map_err(|e| e.code()),
            Err(code),
            "{op:?}"
        );
        assert_eq!(doc, &before, "a rejected op changes nothing: {op:?}");
    }

    #[test]
    fn page_props_set_name_and_extensions() {
        let Fixture {
            mut doc, second, ..
        } = fixture();
        let op = Op::SetPageProps {
            id: second,
            patch: PagePatch {
                name: Some("Cover".into()),
                extensions: vec![("org.example".into(), Some(json!(1)))],
            },
        };
        let changes = round_trip(&mut doc, &op);
        assert_eq!(
            changes.iter().collect::<Vec<_>>(),
            [Change::page(
                second,
                ChangeKind::Props(PropMask::NAME | PropMask::EXTENSIONS)
            )]
        );
    }

    #[test]
    fn removing_a_page_takes_its_nodes_and_inserting_restores_them() {
        let Fixture {
            mut doc,
            first,
            artboard,
            image,
            ..
        } = fixture();
        let changes = round_trip(&mut doc, &Op::RemovePage { id: first });
        assert_eq!(changes.page_structure(first), Some(ChangeKind::Removed));
        assert_eq!(changes.node_structure(artboard), Some(ChangeKind::Removed));
        assert_eq!(changes.node_structure(image), Some(ChangeKind::Removed));
        assert_eq!(changes.len(), 4);
        // A new page with an artboard, inserted first.
        let page_id = PageId::from_raw(500);
        let mut page = Page::new(page_id, "New");
        page.children.push(NodeId::from_raw(501));
        let nodes = vec![Node::new(
            NodeId::from_raw(501),
            ParentRef::Page(page_id),
            "Artboard",
            NodeKind::Artboard(ArtboardData::new(Size::new(5.0, 5.0))),
        )];
        let changes = round_trip(
            &mut doc,
            &Op::InsertPage {
                page,
                nodes,
                index: 0,
            },
        );
        assert_eq!(
            changes.iter().collect::<Vec<_>>(),
            [
                Change::page(page_id, ChangeKind::Inserted),
                Change::node(NodeId::from_raw(501), ChangeKind::Inserted),
            ]
        );
        assert_eq!(doc.pages()[0], page_id);
    }

    #[test]
    fn pages_move_and_document_and_assets_change() {
        let Fixture {
            mut doc,
            first,
            second,
            ..
        } = fixture();
        let changes = round_trip(
            &mut doc,
            &Op::MovePage {
                id: first,
                index: 1,
            },
        );
        assert_eq!(
            changes.iter().collect::<Vec<_>>(),
            [Change::page(first, ChangeKind::Moved)]
        );
        assert_eq!(doc.pages(), [second, first]);
        let (_, changes) = doc
            .apply(Op::MovePage {
                id: first,
                index: 1,
            })
            .expect("valid");
        assert!(changes.is_empty());

        let rename = Op::SetDocumentProps {
            patch: DocumentPatch {
                name: Some("Poster".into()),
                dpi: Some(300.0),
                extensions: vec![],
            },
        };
        let changes = round_trip(&mut doc, &rename);
        assert_eq!(changes.iter().collect::<Vec<_>>(), [Change::document()]);
        assert_eq!(doc.name(), "Poster");
        assert!((doc.dpi() - 300.0).abs() < f64::EPSILON);

        let changes = round_trip(&mut doc, &Op::RemoveAsset { hash: UNUSED });
        assert_eq!(changes.iter().collect::<Vec<_>>(), [Change::assets()]);
        let fresh = AssetRef::new(AssetHash::from_bytes([3; 32]), "image/webp", 2);
        round_trip(&mut doc, &Op::AddAsset { asset: fresh });
        // The unused asset stayed removed; the new one was added.
        assert_eq!(doc.assets().len(), 2);
    }

    // T-4 (page, document and asset ops): each error code from a minimal case.
    #[test]
    fn t4_page_document_and_asset_ops_reject_invalid_input() {
        let Fixture {
            mut doc,
            first,
            second,
            artboard,
            ..
        } = fixture();
        let doc = &mut doc;
        let missing = PageId::from_raw(999);
        assert_rejected(
            doc,
            &Op::SetPageProps {
                id: missing,
                patch: PagePatch::default(),
            },
            E::NodeNotFound,
        );
        assert_rejected(doc, &Op::RemovePage { id: missing }, E::NodeNotFound);
        assert_rejected(
            doc,
            &Op::MovePage {
                id: missing,
                index: 0,
            },
            E::NodeNotFound,
        );
        assert_rejected(
            doc,
            &Op::MovePage {
                id: first,
                index: 2,
            },
            E::IndexOutOfRange,
        );

        let page_id = PageId::from_raw(500);
        let empty_page = |id, index| Op::InsertPage {
            page: Page::new(id, "P"),
            nodes: vec![],
            index,
        };
        assert_rejected(doc, &empty_page(second, 0), E::DuplicateId);
        assert_rejected(doc, &empty_page(page_id, 3), E::IndexOutOfRange);
        // Nodes that the page's child list does not reach, or that reuse an ID.
        let group = |id| {
            Node::new(
                id,
                ParentRef::Page(page_id),
                "Group",
                NodeKind::Group(GroupData::new()),
            )
        };
        assert_rejected(
            doc,
            &Op::InsertPage {
                page: Page::new(page_id, "P"),
                nodes: vec![group(NodeId::from_raw(501))],
                index: 0,
            },
            E::InvalidValue,
        );
        let mut page = Page::new(page_id, "P");
        page.children.push(artboard);
        assert_rejected(
            doc,
            &Op::InsertPage {
                page,
                nodes: vec![group(artboard)],
                index: 0,
            },
            E::DuplicateId,
        );

        for bad in [0.0, -1.0, f64::NAN, 2e9] {
            assert_rejected(
                doc,
                &Op::SetDocumentProps {
                    patch: DocumentPatch {
                        dpi: Some(bad),
                        ..DocumentPatch::default()
                    },
                },
                E::InvalidValue,
            );
        }

        assert_rejected(
            doc,
            &Op::AddAsset {
                asset: AssetRef::new(USED, "image/png", 4),
            },
            E::DuplicateId,
        );
        assert_rejected(
            doc,
            &Op::RemoveAsset {
                hash: AssetHash::from_bytes([9; 32]),
            },
            E::NodeNotFound,
        );
        assert_rejected(doc, &Op::RemoveAsset { hash: USED }, E::AssetInUse);

        // The last page cannot be removed (I-9).
        doc.apply(Op::RemovePage { id: second }).expect("valid");
        assert_rejected(doc, &Op::RemovePage { id: first }, E::InvalidValue);
        assert_eq!(doc.validate(), Ok(()));
    }

    use OpErrorCode as E;

    fn guide(raw: u128, axis: GuideAxis, position: f64) -> Guide {
        Guide::new(GuideId::from_raw(raw), axis, position)
    }

    fn insert(page: PageId, guide: Guide, index: usize) -> Op {
        Op::InsertGuide { page, guide, index }
    }

    // SPEC-EDT-011 T-1: each guide op applies, its inverse restores the
    // document, and each reports a page change with `GUIDES`.
    #[test]
    fn t1_guide_ops_apply_invert_and_report_guides() {
        let Fixture { mut doc, first, .. } = fixture();
        let only_guides = |changes: &ChangeSet| {
            assert_eq!(
                changes.iter().collect::<Vec<_>>(),
                [Change::page(first, ChangeKind::Props(PropMask::GUIDES))]
            );
        };
        let a = guide(100, GuideAxis::Horizontal, 120.0);
        let b = guide(101, GuideAxis::Vertical, -40.5);
        only_guides(&round_trip(&mut doc, &insert(first, a.clone(), 0)));
        only_guides(&round_trip(&mut doc, &insert(first, b.clone(), 0)));
        let page = doc.page(first).expect("page");
        assert_eq!(page.guides(), [b.clone(), a.clone()]);
        assert_eq!(doc.guide(first, a.id()), Some(&a));

        let set = Op::SetGuideProps {
            page: first,
            id: a.id(),
            patch: GuidePatch {
                position: Some(300.0),
            },
        };
        only_guides(&round_trip(&mut doc, &set));
        doc.apply(Op::SetGuideProps {
            page: first,
            id: a.id(),
            patch: GuidePatch {
                position: Some(120.0),
            },
        })
        .expect("valid");
        let (inverse, _) = doc.apply(set.clone()).expect("valid");
        assert_eq!(
            inverse,
            Op::SetGuideProps {
                page: first,
                id: a.id(),
                patch: GuidePatch {
                    position: Some(120.0)
                },
            }
        );
        // Setting the value a guide has changes nothing.
        let (_, changes) = doc.apply(set).expect("valid");
        assert!(changes.is_empty());

        // Removing restores the guide at its index.
        let remove = Op::RemoveGuide {
            page: first,
            id: b.id(),
        };
        let before = doc.clone();
        let (inverse, changes) = doc.apply(remove).expect("valid");
        only_guides(&changes);
        assert_eq!(inverse, insert(first, b, 0));
        assert_eq!(doc.validate(), Ok(()));
        doc.apply(inverse).expect("valid");
        assert_eq!(doc, before);
    }

    // SPEC-EDT-011 T-1: errors for a repeated ID, a missing page or guide, an
    // index past the end, the limit and positions that are not valid.
    #[test]
    fn t1_guide_ops_reject_invalid_ops() {
        let Fixture { mut doc, first, .. } = fixture();
        let doc = &mut doc;
        let a = guide(100, GuideAxis::Horizontal, 1.0);
        doc.apply(insert(first, a.clone(), 0)).expect("valid");
        let missing_page = PageId::from_raw(999);
        let missing = GuideId::from_raw(998);
        assert_rejected(doc, &insert(first, a.clone(), 0), E::DuplicateId);
        assert_rejected(
            doc,
            &insert(missing_page, guide(5, GuideAxis::Vertical, 0.0), 0),
            E::NodeNotFound,
        );
        assert_rejected(
            doc,
            &insert(first, guide(5, GuideAxis::Vertical, 0.0), 2),
            E::IndexOutOfRange,
        );
        for bad in [f64::NAN, f64::INFINITY, 1e9 + 1.0, -2e9] {
            assert_rejected(
                doc,
                &insert(first, guide(5, GuideAxis::Vertical, bad), 0),
                E::InvalidValue,
            );
            assert_rejected(
                doc,
                &Op::SetGuideProps {
                    page: first,
                    id: a.id(),
                    patch: GuidePatch {
                        position: Some(bad),
                    },
                },
                E::InvalidValue,
            );
        }
        assert_rejected(
            doc,
            &Op::RemoveGuide {
                page: first,
                id: missing,
            },
            E::NodeNotFound,
        );
        assert_rejected(
            doc,
            &Op::RemoveGuide {
                page: missing_page,
                id: a.id(),
            },
            E::NodeNotFound,
        );
        assert_rejected(
            doc,
            &Op::SetGuideProps {
                page: first,
                id: missing,
                patch: GuidePatch::default(),
            },
            E::NodeNotFound,
        );
        // The limit of FR-17.
        for raw in 1..MAX_GUIDES_PER_PAGE {
            let raw = 10_000 + u128::try_from(raw).expect("small");
            doc.apply(insert(first, guide(raw, GuideAxis::Vertical, 0.0), 0))
                .expect("within the limit");
        }
        assert_eq!(
            doc.page(first).expect("page").guides().len(),
            MAX_GUIDES_PER_PAGE
        );
        assert_rejected(
            doc,
            &insert(first, guide(5, GuideAxis::Vertical, 0.0), 0),
            E::LimitExceeded,
        );
        assert_eq!(doc.validate(), Ok(()));
    }

    // SPEC-EDT-011 T-1: pages removed and inserted carry their guides, and an
    // inserted page whose guides break I-13 is rejected.
    #[test]
    fn t1_pages_carry_their_guides() {
        let Fixture {
            mut doc,
            first,
            second,
            ..
        } = fixture();
        doc.apply(insert(second, guide(100, GuideAxis::Vertical, 8.0), 0))
            .expect("valid");
        let before = doc.clone();
        let (inverse, _) = doc.apply(Op::RemovePage { id: second }).expect("valid");
        assert!(matches!(&inverse, Op::InsertPage { page, .. } if page.guides().len() == 1));
        doc.apply(inverse).expect("valid");
        assert_eq!(doc, before);

        let twice = Page::new(PageId::from_raw(700), "Twice").with_guides(vec![
            guide(1, GuideAxis::Vertical, 0.0),
            guide(1, GuideAxis::Horizontal, 0.0),
        ]);
        assert_rejected(
            &mut doc,
            &Op::InsertPage {
                page: twice,
                nodes: Vec::new(),
                index: 0,
            },
            E::InvalidValue,
        );
        let _ = first;
    }
}
