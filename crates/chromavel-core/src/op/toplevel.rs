//! Page, document and asset ops (SPEC-ENG-002 section 6): `SetPageProps`,
//! `InsertPage`, `RemovePage`, `MovePage`, `SetDocumentProps`, `AddAsset` and
//! `RemoveAsset`.
//!
//! A missing page or asset is reported with `op.node_not_found`, the code for a
//! target that does not exist.

use super::{Op, OpError, OpErrorCode};
use crate::asset::{AssetHash, AssetRef};
use crate::change::{Change, ChangeKind, ChangeSet};
use crate::document::{Document, Page};
use crate::id::{NodeId, PageId};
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

impl Document {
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
        use OpErrorCode as E;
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
}
