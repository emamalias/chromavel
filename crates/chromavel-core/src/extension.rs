//! Data the model keeps without understanding it (SPEC-ENG-001 FR-11).
//!
//! Plugin and future data lives in an [`ExtensionMap`] keyed by namespace;
//! object members that this build does not know live in [`UnknownMembers`].
//! Both hold `serde_json` values, the representation the project file loader
//! (M2.8) parses, so preserved data is returned as it was read. Maps are ordered
//! by key, so members are written back in sorted order: equal as JSON, not
//! byte for byte.

use std::collections::BTreeMap;

pub use serde_json::Value;

/// Plugin and future data by namespace, such as `com.example.plugin`.
pub type ExtensionMap = BTreeMap<String, Value>;

/// Object members that this build does not know, by member name.
pub type UnknownMembers = BTreeMap<String, Value>;

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::bounds::NoTextExtents;
    use crate::document::{Document, Page};
    use crate::geometry::{Affine, Size};
    use crate::id::{NodeId, PageId, SequentialIds};
    use crate::node::{GroupData, ImageData, Node, NodeKind, ParentRef, UnknownKind};
    use crate::{AssetHash, AssetRef};

    fn members(pairs: &[(&str, Value)]) -> UnknownMembers {
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect()
    }

    // T-10: unknown kinds, unknown members and extensions are kept and compare equal.
    #[test]
    fn t10_node_keeps_extensions_and_unknown_members() {
        let extensions = members(&[("com.example.plugin", json!({ "tags": ["a", 1, null] }))]);
        let unknown = members(&[("future_member", json!(3.5))]);
        let node = Node::new(
            NodeId::from_raw(1),
            ParentRef::Page(PageId::from_raw(2)),
            "Group",
            NodeKind::Group(GroupData::new()),
        )
        .with_extensions(extensions.clone())
        .with_unknown_members(unknown.clone());
        assert_eq!(node.extensions(), &extensions);
        assert_eq!(node.unknown_members(), &unknown);
        assert_eq!(node.clone(), node);
        let changed = node
            .clone()
            .with_unknown_members(members(&[("future_member", json!(4))]));
        assert_ne!(changed, node);
    }

    #[test]
    fn t10_page_and_document_hold_preserved_data() {
        let mut ids = SequentialIds::new();
        let doc = Document::new(&mut ids, "Doc", "Page 1");
        assert!(doc.extensions().is_empty());
        assert!(doc.unknown_members().is_empty());
        let page = Page::new(PageId::generate(&mut ids), "Page 2")
            .with_extensions(members(&[("org.example", json!("x"))]))
            .with_unknown_members(members(&[("grid", json!({ "size": 8 }))]));
        assert_eq!(page.extensions().get("org.example"), Some(&json!("x")));
        assert_eq!(
            page.unknown_members().get("grid"),
            Some(&json!({ "size": 8 }))
        );
        assert_eq!(page.clone(), page);
    }

    #[test]
    fn t10_unknown_kind_keeps_its_tag_members_and_children() {
        let mut ids = SequentialIds::new();
        let mut doc = Document::new(&mut ids, "Doc", "Page 1");
        let page = doc.pages()[0];
        let unknown = NodeId::generate(&mut ids);
        let data = members(&[("sides", json!(7)), ("curve", json!([0.1, 0.2]))]);
        doc.push_node(Node::new(
            unknown,
            ParentRef::Page(page),
            "Mystery",
            NodeKind::Unknown(UnknownKind::new("hyperpath", data.clone())),
        ));
        let hash = AssetHash::from_bytes([5; 32]);
        doc.push_asset(AssetRef::new(hash, "image/png", 1));
        let child = NodeId::generate(&mut ids);
        doc.push_node(
            Node::new(
                child,
                ParentRef::Node(unknown),
                "Image",
                NodeKind::Image(ImageData::new(hash, Size::new(10.0, 20.0))),
            )
            .with_transform(Affine::translate((5.0, 5.0))),
        );

        let NodeKind::Unknown(kind) = doc.node(unknown).expect("unknown").kind() else {
            panic!("kind changed");
        };
        assert_eq!(kind.kind(), "hyperpath");
        assert_eq!(kind.data(), &data);
        assert_eq!(kind.member("sides"), Some(&json!(7)));
        assert_eq!(kind.children(), &[child]);
        // Its children stay in the tree: queries, bounds and validation see them.
        assert_eq!(doc.descendants(unknown).collect::<Vec<_>>(), [child]);
        assert_eq!(doc.page_of(child), Some(page));
        assert_eq!(
            doc.visual_bounds(unknown, &NoTextExtents)
                .map(|r| (r.x0, r.y0, r.x1, r.y1)),
            Some((5.0, 5.0, 15.0, 25.0))
        );
        assert_eq!(doc.validate(), Ok(()));
    }
}
