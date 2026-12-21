//! Names of new nodes (SPEC-ENG-003 FR-13): a base name from the client,
//! numbered with the lowest number not yet used with that base on the page
//! (SPEC-ENG-001, "Defaults for new nodes").

use std::collections::BTreeSet;

use chromavel_core::{Document, Node, PageId, ParentRef};

/// `"{base} {n}"` with the lowest `n >= 1` that no node on `page` uses with
/// this base.
pub(crate) fn numbered(doc: &Document, page: PageId, base: &str) -> String {
    let nodes = doc
        .children(ParentRef::Page(page))
        .iter()
        .flat_map(|&top| std::iter::once(top).chain(doc.descendants(top)));
    unused(base, nodes.filter_map(|id| doc.node(id)).map(Node::name))
}

/// `"{base} {n}"` with the lowest `n >= 1` that none of `names` uses with
/// this base.
pub(super) fn unused<'a>(base: &str, names: impl Iterator<Item = &'a str>) -> String {
    let prefix = format!("{base} ");
    let used: BTreeSet<u64> = names
        .filter_map(|name| name.strip_prefix(&prefix))
        .filter(|digits| !digits.starts_with('0'))
        .filter_map(|digits| digits.parse().ok())
        .collect();
    let lowest = (1..).find(|n| !used.contains(n)).unwrap_or(1);
    format!("{base} {lowest}")
}

#[cfg(test)]
mod tests {
    use chromavel_core::{
        ActorId, ApplyMode, GroupData, Label, Node, NodeId, NodeKind, Op, Origin, OriginKind,
        Revision, SequentialIds, SessionId, Transaction, TransactionId,
    };

    use super::*;

    /// A document whose page holds groups with these names, the last one
    /// nested in the first.
    fn page_with(names: &[&str]) -> (Document, PageId) {
        let mut ids = SequentialIds::new();
        let mut doc = Document::new(&mut ids, "Doc", "Page 1");
        let page = doc.pages()[0];
        let mut ops = Vec::new();
        let first = NodeId::from_raw(100);
        for (i, name) in names.iter().enumerate() {
            let id = NodeId::from_raw(100 + i as u128);
            let parent = if i + 1 == names.len() && i > 0 {
                ParentRef::Node(first)
            } else {
                ParentRef::Page(page)
            };
            let node = Node::new(id, parent, *name, NodeKind::Group(GroupData::new()));
            let index = if parent == ParentRef::Page(page) {
                i
            } else {
                0
            };
            ops.push(Op::InsertSubtree {
                nodes: vec![node],
                root: id,
                parent,
                index,
            });
        }
        let tx = Transaction {
            id: TransactionId::from_raw(1),
            origin: Origin {
                actor: ActorId::from_raw(1),
                session: SessionId::from_raw(1),
                kind: OriginKind::User,
            },
            base_revision: Revision(0),
            ops,
            label: Label::new("test"),
            undoable: true,
        };
        doc.apply_transaction(&tx, ApplyMode::Strict, &mut ids)
            .unwrap();
        (doc, page)
    }

    #[test]
    fn fr13_the_first_name_is_numbered_one() {
        let (doc, page) = page_with(&[]);
        assert_eq!(numbered(&doc, page, "Group"), "Group 1");
    }

    #[test]
    fn fr13_the_lowest_unused_number_is_taken_including_nested_nodes() {
        let (doc, page) = page_with(&["Group 1", "Group 3", "Group 2"]);
        assert_eq!(numbered(&doc, page, "Group"), "Group 4");
        let (doc, page) = page_with(&["Group 1", "Group 3"]);
        assert_eq!(numbered(&doc, page, "Group"), "Group 2");
    }

    #[test]
    fn fr13_other_bases_and_non_numbers_do_not_count() {
        let (doc, page) = page_with(&["Groupe 1", "Group", "Group 01", "Group x", "Group 1a"]);
        assert_eq!(numbered(&doc, page, "Group"), "Group 1");
    }
}
