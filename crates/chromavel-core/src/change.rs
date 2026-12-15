//! Change records: what an applied op or transaction changed (SPEC-ENG-002
//! sections 5 and 6).
//!
//! Change records are the only notification mechanism: the renderer, view
//! models, autosave and later collaboration read them instead of observing
//! properties. They are derived from the ops that were applied, never from the
//! command that issued them (SPEC-COL-001 FR-13).
//!
//! A [`ChangeSet`] merges the records of a transaction per node and page: at
//! most one structural record ([`ChangeKind::Inserted`], [`ChangeKind::Removed`]
//! or [`ChangeKind::Moved`]) and one [`ChangeKind::Props`] record with the
//! combined mask.

use std::collections::BTreeMap;
use std::fmt;
use std::ops::{BitOr, BitOrAssign};

use crate::id::{NodeId, PageId};

/// The classes of properties a change touched, so that consumers do only the
/// work a change needs: renaming a layer does not re-render it.
///
/// | Bit | Properties |
/// | --- | --- |
/// | `TRANSFORM` | A node's transform |
/// | `GEOMETRY` | Sizes, shape geometry, an artboard's clipping |
/// | `PAINT` | Fills, strokes, an artboard's background, an image's asset |
/// | `TEXT` | Text content, style, box mode and alignment |
/// | `OPACITY` | Opacity and blend mode |
/// | `VISIBILITY` | Visible flag |
/// | `LOCK` | Locked flag |
/// | `NAME` | Name of a node or page |
/// | `ADJUSTMENTS` | Adjustment stacks (from M4.1) |
/// | `ORDER` | The child list of a node or page |
/// | `EXTENSIONS` | Extension data |
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct PropMask(u16);

impl PropMask {
    /// No property.
    pub const EMPTY: Self = Self(0);
    /// A node's transform.
    pub const TRANSFORM: Self = Self(1 << 0);
    /// Sizes, shape geometry, an artboard's clipping.
    pub const GEOMETRY: Self = Self(1 << 1);
    /// Fills, strokes, an artboard's background, an image's asset.
    pub const PAINT: Self = Self(1 << 2);
    /// Text content, style, box mode and alignment.
    pub const TEXT: Self = Self(1 << 3);
    /// Opacity and blend mode.
    pub const OPACITY: Self = Self(1 << 4);
    /// Visible flag.
    pub const VISIBILITY: Self = Self(1 << 5);
    /// Locked flag.
    pub const LOCK: Self = Self(1 << 6);
    /// Name of a node or page.
    pub const NAME: Self = Self(1 << 7);
    /// Adjustment stacks.
    pub const ADJUSTMENTS: Self = Self(1 << 8);
    /// The child list of a node or page.
    pub const ORDER: Self = Self(1 << 9);
    /// Extension data.
    pub const EXTENSIONS: Self = Self(1 << 10);

    /// Every bit with its name, for formatting.
    const NAMES: [(Self, &'static str); 11] = [
        (Self::TRANSFORM, "TRANSFORM"),
        (Self::GEOMETRY, "GEOMETRY"),
        (Self::PAINT, "PAINT"),
        (Self::TEXT, "TEXT"),
        (Self::OPACITY, "OPACITY"),
        (Self::VISIBILITY, "VISIBILITY"),
        (Self::LOCK, "LOCK"),
        (Self::NAME, "NAME"),
        (Self::ADJUSTMENTS, "ADJUSTMENTS"),
        (Self::ORDER, "ORDER"),
        (Self::EXTENSIONS, "EXTENSIONS"),
    ];

    /// The raw bits.
    #[must_use]
    pub const fn bits(self) -> u16 {
        self.0
    }

    /// Whether no bit is set.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Whether every bit of `other` is set.
    #[must_use]
    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    /// Whether any bit of `other` is set.
    #[must_use]
    pub const fn intersects(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }

    /// The bits set in either mask.
    #[must_use]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

impl BitOr for PropMask {
    type Output = Self;

    fn bitor(self, other: Self) -> Self {
        self.union(other)
    }
}

impl BitOrAssign for PropMask {
    fn bitor_assign(&mut self, other: Self) {
        *self = self.union(other);
    }
}

impl fmt::Debug for PropMask {
    /// Writes the names of the set bits, such as `PropMask(NAME | ORDER)`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "PropMask(")?;
        let mut first = true;
        for (bit, name) in Self::NAMES {
            if self.contains(bit) {
                if !first {
                    write!(f, " | ")?;
                }
                write!(f, "{name}")?;
                first = false;
            }
        }
        write!(f, ")")
    }
}

/// What happened to the subject of a [`Change`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeKind {
    /// The node or page exists after the transaction and must be read afresh,
    /// with everything it holds. Within one transaction it may also have been
    /// removed first.
    Inserted,
    /// The node or page no longer exists.
    Removed,
    /// The node has another parent or position, or the page another position.
    Moved,
    /// Properties of the node or page changed.
    Props(PropMask),
    /// Properties of the document (name, resolution, extensions) changed.
    Document,
    /// The document's asset table changed.
    Assets,
}

/// One change record. `node` is set for node changes, `page` for page changes;
/// both are `None` for [`ChangeKind::Document`] and [`ChangeKind::Assets`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Change {
    /// The node that changed.
    pub node: Option<NodeId>,
    /// The page that changed.
    pub page: Option<PageId>,
    /// What changed.
    pub kind: ChangeKind,
}

impl Change {
    /// A change of a node.
    #[must_use]
    pub const fn node(id: NodeId, kind: ChangeKind) -> Self {
        Self {
            node: Some(id),
            page: None,
            kind,
        }
    }

    /// A change of a page.
    #[must_use]
    pub const fn page(id: PageId, kind: ChangeKind) -> Self {
        Self {
            node: None,
            page: Some(id),
            kind,
        }
    }

    /// A change of the document's own properties.
    #[must_use]
    pub const fn document() -> Self {
        Self {
            node: None,
            page: None,
            kind: ChangeKind::Document,
        }
    }

    /// A change of the asset table.
    #[must_use]
    pub const fn assets() -> Self {
        Self {
            node: None,
            page: None,
            kind: ChangeKind::Assets,
        }
    }
}

/// Subject of a record in a [`ChangeSet`]; its order is the order of iteration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Subject {
    Document,
    Assets,
    Page(PageId),
    Node(NodeId),
}

/// The merged records of one subject.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Entry {
    /// `Inserted`, `Removed` or `Moved`.
    structure: Option<ChangeKind>,
    props: PropMask,
}

/// The change records of an op or a transaction, merged per node and page.
///
/// Iteration is in a fixed order: the document, the asset table, pages by ID,
/// then nodes by ID; for each subject the structural record comes before the
/// property record.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ChangeSet {
    entries: BTreeMap<Subject, Entry>,
}

impl ChangeSet {
    /// An empty change set.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether nothing changed.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Number of records.
    #[must_use]
    pub fn len(&self) -> usize {
        self.iter().count()
    }

    /// The records, in the order described on the type.
    pub fn iter(&self) -> impl Iterator<Item = Change> + '_ {
        self.entries.iter().flat_map(|(&subject, entry)| {
            let first = match subject {
                Subject::Document => Some(Change::document()),
                Subject::Assets => Some(Change::assets()),
                Subject::Page(id) => entry.structure.map(|kind| Change::page(id, kind)),
                Subject::Node(id) => entry.structure.map(|kind| Change::node(id, kind)),
            };
            let props = (!entry.props.is_empty()).then(|| {
                let kind = ChangeKind::Props(entry.props);
                match subject {
                    Subject::Page(id) => Change::page(id, kind),
                    Subject::Node(id) => Change::node(id, kind),
                    Subject::Document | Subject::Assets => Change::document(),
                }
            });
            first.into_iter().chain(props)
        })
    }

    /// The merged property mask of a node; empty if its properties did not
    /// change or it was inserted or removed.
    #[must_use]
    pub fn node_props(&self, id: NodeId) -> PropMask {
        self.entries
            .get(&Subject::Node(id))
            .map_or(PropMask::EMPTY, |e| e.props)
    }

    /// The structural record of a node, if any.
    #[must_use]
    pub fn node_structure(&self, id: NodeId) -> Option<ChangeKind> {
        self.entries
            .get(&Subject::Node(id))
            .and_then(|e| e.structure)
    }

    /// The merged property mask of a page.
    #[must_use]
    pub fn page_props(&self, id: PageId) -> PropMask {
        self.entries
            .get(&Subject::Page(id))
            .map_or(PropMask::EMPTY, |e| e.props)
    }

    /// The structural record of a page, if any.
    #[must_use]
    pub fn page_structure(&self, id: PageId) -> Option<ChangeKind> {
        self.entries
            .get(&Subject::Page(id))
            .and_then(|e| e.structure)
    }

    /// Whether the document's own properties changed.
    #[must_use]
    pub fn document_changed(&self) -> bool {
        self.entries.contains_key(&Subject::Document)
    }

    /// Whether the asset table changed.
    #[must_use]
    pub fn assets_changed(&self) -> bool {
        self.entries.contains_key(&Subject::Assets)
    }

    /// Adds a record, merging it with the subject's earlier records:
    ///
    /// - property masks combine; an empty mask adds nothing;
    /// - `Inserted` absorbs later `Moved` and property records;
    /// - `Removed` replaces earlier `Moved` and property records;
    /// - `Inserted` then `Removed` cancel out: the subject did not exist before
    ///   or after;
    /// - `Removed` then `Inserted` is `Inserted`.
    ///
    /// A node or page record without its ID adds nothing.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "called by the ops of SPEC-ENG-002 step 3")
    )]
    pub(crate) fn push(&mut self, change: Change) {
        let subject = match (change.kind, change.node, change.page) {
            (ChangeKind::Document, _, _) => Subject::Document,
            (ChangeKind::Assets, _, _) => Subject::Assets,
            (ChangeKind::Props(mask), _, _) if mask.is_empty() => return,
            (_, Some(node), _) => Subject::Node(node),
            (_, None, Some(page)) => Subject::Page(page),
            (_, None, None) => return,
        };
        let entry = self.entries.entry(subject).or_default();
        match change.kind {
            ChangeKind::Document | ChangeKind::Assets => {}
            ChangeKind::Props(mask) => {
                if !matches!(
                    entry.structure,
                    Some(ChangeKind::Inserted | ChangeKind::Removed)
                ) {
                    entry.props |= mask;
                }
            }
            ChangeKind::Inserted => {
                entry.structure = Some(ChangeKind::Inserted);
                entry.props = PropMask::EMPTY;
            }
            ChangeKind::Moved => {
                if entry.structure.is_none() {
                    entry.structure = Some(ChangeKind::Moved);
                }
            }
            ChangeKind::Removed => {
                if entry.structure == Some(ChangeKind::Inserted) {
                    self.entries.remove(&subject);
                } else {
                    entry.structure = Some(ChangeKind::Removed);
                    entry.props = PropMask::EMPTY;
                }
            }
        }
    }

    /// Adds every record of `other`, in its order, merging as [`Self::push`] does.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "called by the ops of SPEC-ENG-002 step 3")
    )]
    pub(crate) fn merge(&mut self, other: &Self) {
        for change in other.iter() {
            self.push(change);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(raw: u128) -> NodeId {
        NodeId::from_raw(raw)
    }

    fn set(changes: &[Change]) -> ChangeSet {
        let mut set = ChangeSet::new();
        for &change in changes {
            set.push(change);
        }
        set
    }

    #[test]
    fn mask_operations_and_debug_names() {
        let mask = PropMask::NAME | PropMask::ORDER;
        assert!(mask.contains(PropMask::NAME));
        assert!(!mask.contains(PropMask::NAME | PropMask::PAINT));
        assert!(mask.intersects(PropMask::ORDER | PropMask::PAINT));
        assert!(!mask.intersects(PropMask::PAINT));
        assert!(PropMask::EMPTY.is_empty());
        assert_eq!(format!("{mask:?}"), "PropMask(NAME | ORDER)");
        assert_eq!(format!("{:?}", PropMask::EMPTY), "PropMask()");
        let mut all = PropMask::EMPTY;
        for (bit, _) in PropMask::NAMES {
            assert!(!all.intersects(bit), "bits are distinct");
            all |= bit;
        }
        assert_eq!(all.bits(), (1 << 11) - 1);
    }

    #[test]
    fn several_patches_to_one_node_yield_one_record_with_a_combined_mask() {
        let changes = set(&[
            Change::node(node(1), ChangeKind::Props(PropMask::NAME)),
            Change::node(node(1), ChangeKind::Props(PropMask::TRANSFORM)),
            Change::node(node(2), ChangeKind::Props(PropMask::PAINT)),
            Change::node(node(1), ChangeKind::Props(PropMask::EMPTY)),
        ]);
        assert_eq!(
            changes.iter().collect::<Vec<_>>(),
            [
                Change::node(
                    node(1),
                    ChangeKind::Props(PropMask::NAME | PropMask::TRANSFORM)
                ),
                Change::node(node(2), ChangeKind::Props(PropMask::PAINT)),
            ]
        );
        assert_eq!(changes.len(), 2);
        assert_eq!(
            changes.node_props(node(1)),
            PropMask::NAME | PropMask::TRANSFORM
        );
    }

    #[test]
    fn empty_masks_and_subjectless_records_are_ignored() {
        let changes = set(&[
            Change::node(node(1), ChangeKind::Props(PropMask::EMPTY)),
            Change {
                node: None,
                page: None,
                kind: ChangeKind::Moved,
            },
        ]);
        assert!(changes.is_empty());
        assert_eq!(changes.len(), 0);
    }

    #[test]
    fn structural_records_merge_per_node() {
        // Inserted absorbs later moves and property changes.
        let changes = set(&[
            Change::node(node(1), ChangeKind::Inserted),
            Change::node(node(1), ChangeKind::Moved),
            Change::node(node(1), ChangeKind::Props(PropMask::NAME)),
        ]);
        assert_eq!(
            changes.iter().collect::<Vec<_>>(),
            [Change::node(node(1), ChangeKind::Inserted)]
        );

        // Inserted then removed: the node never existed outside the transaction.
        let changes = set(&[
            Change::node(node(1), ChangeKind::Inserted),
            Change::node(node(1), ChangeKind::Removed),
        ]);
        assert!(changes.is_empty());

        // Removed replaces earlier moves and property changes.
        let changes = set(&[
            Change::node(node(1), ChangeKind::Props(PropMask::NAME)),
            Change::node(node(1), ChangeKind::Moved),
            Change::node(node(1), ChangeKind::Removed),
        ]);
        assert_eq!(
            changes.iter().collect::<Vec<_>>(),
            [Change::node(node(1), ChangeKind::Removed)]
        );

        // Removed then inserted again: read it afresh.
        let changes = set(&[
            Change::node(node(1), ChangeKind::Removed),
            Change::node(node(1), ChangeKind::Inserted),
        ]);
        assert_eq!(changes.node_structure(node(1)), Some(ChangeKind::Inserted));

        // A move keeps its property changes, structural record first.
        let changes = set(&[
            Change::node(node(1), ChangeKind::Props(PropMask::LOCK)),
            Change::node(node(1), ChangeKind::Moved),
        ]);
        assert_eq!(
            changes.iter().collect::<Vec<_>>(),
            [
                Change::node(node(1), ChangeKind::Moved),
                Change::node(node(1), ChangeKind::Props(PropMask::LOCK)),
            ]
        );
    }

    #[test]
    fn iteration_order_is_document_assets_pages_then_nodes() {
        let page = PageId::from_raw(5);
        let changes = set(&[
            Change::node(node(9), ChangeKind::Removed),
            Change::node(node(3), ChangeKind::Inserted),
            Change::page(page, ChangeKind::Props(PropMask::ORDER)),
            Change::assets(),
            Change::document(),
            Change::document(),
        ]);
        assert_eq!(
            changes.iter().collect::<Vec<_>>(),
            [
                Change::document(),
                Change::assets(),
                Change::page(page, ChangeKind::Props(PropMask::ORDER)),
                Change::node(node(3), ChangeKind::Inserted),
                Change::node(node(9), ChangeKind::Removed),
            ]
        );
        assert_eq!(changes.len(), 5);
        assert!(changes.document_changed() && changes.assets_changed());
        assert_eq!(changes.page_props(page), PropMask::ORDER);
        assert_eq!(changes.page_structure(page), None);
    }

    #[test]
    fn merge_combines_two_sets() {
        let mut a = set(&[Change::node(node(1), ChangeKind::Props(PropMask::NAME))]);
        let b = set(&[
            Change::node(node(1), ChangeKind::Props(PropMask::LOCK)),
            Change::node(node(2), ChangeKind::Inserted),
        ]);
        a.merge(&b);
        assert_eq!(a.node_props(node(1)), PropMask::NAME | PropMask::LOCK);
        assert_eq!(a.node_structure(node(2)), Some(ChangeKind::Inserted));
        assert_eq!(a.node_structure(node(1)), None);
    }
}
