//! Invalidation from change sets (SPEC-RND-001 section 6, "Invalidation"; FR-10): what a
//! transaction's changes mean for the content cache and the next frame.

use chromavel_core::{Change, ChangeKind, NodeId, PropMask};

/// Properties whose change alters a node's pixels: its content is dropped.
const CONTENT: PropMask = PropMask::GEOMETRY
    .union(PropMask::PAINT)
    .union(PropMask::TEXT)
    .union(PropMask::ADJUSTMENTS);

/// Properties that change nothing on screen.
const INVISIBLE: PropMask = PropMask::NAME
    .union(PropMask::LOCK)
    .union(PropMask::EXTENSIONS);

/// What a change set asks of the renderer.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Invalidation {
    /// The next frame must be drawn.
    pub(crate) dirty: bool,
    /// Nodes whose cached content is dropped.
    pub(crate) drop: Vec<NodeId>,
}

impl Invalidation {
    /// The actions of `changes` (a change set's records), by the table of the
    /// specification.
    pub(crate) fn of(changes: impl IntoIterator<Item = Change>) -> Self {
        let mut invalidation = Self::default();
        for change in changes {
            let (dirty, drop) = match change.kind {
                ChangeKind::Inserted | ChangeKind::Moved => (true, false),
                ChangeKind::Removed => (true, change.node.is_some()),
                ChangeKind::Props(mask) => (
                    !INVISIBLE.contains(mask),
                    change.node.is_some() && mask.intersects(CONTENT),
                ),
                // The document's name, resolution and extensions are not drawn.
                ChangeKind::Document => (false, false),
                // No content depends on assets before images (M2.7); a frame is drawn.
                ChangeKind::Assets => (true, false),
            };
            invalidation.dirty |= dirty;
            if let (true, Some(node)) = (drop, change.node) {
                invalidation.drop.push(node);
            }
        }
        invalidation
    }
}

#[cfg(test)]
mod tests {
    use chromavel_core::PageId;

    use super::*;

    fn of(changes: &[Change]) -> Invalidation {
        Invalidation::of(changes.iter().copied())
    }

    fn node(kind: ChangeKind) -> Invalidation {
        of(&[Change::node(NodeId::from_raw(7), kind)])
    }

    const KEEP: Invalidation = Invalidation {
        dirty: true,
        drop: Vec::new(),
    };

    #[test]
    fn invalidation_table() {
        // SPEC-RND-001 T-8: each change kind and its action.
        let dropped = Invalidation {
            dirty: true,
            drop: vec![NodeId::from_raw(7)],
        };
        for mask in [
            PropMask::TRANSFORM,
            PropMask::OPACITY,
            PropMask::VISIBILITY,
            PropMask::ORDER,
        ] {
            assert_eq!(node(ChangeKind::Props(mask)), KEEP, "{mask:?}");
        }
        assert_eq!(node(ChangeKind::Moved), KEEP);
        assert_eq!(node(ChangeKind::Inserted), KEEP);
        for mask in [
            PropMask::GEOMETRY,
            PropMask::PAINT,
            PropMask::TEXT,
            PropMask::ADJUSTMENTS,
        ] {
            assert_eq!(node(ChangeKind::Props(mask)), dropped, "{mask:?}");
        }
        assert_eq!(node(ChangeKind::Removed), dropped);
        for mask in [PropMask::NAME, PropMask::LOCK, PropMask::EXTENSIONS] {
            assert_eq!(
                node(ChangeKind::Props(mask)),
                Invalidation::default(),
                "{mask:?}"
            );
        }
        // A mask with a drawn property among undrawn ones.
        assert_eq!(
            node(ChangeKind::Props(PropMask::NAME | PropMask::PAINT)),
            dropped
        );
        assert_eq!(of(&[Change::assets()]), KEEP);
        assert_eq!(of(&[Change::document()]), Invalidation::default());
        let page = PageId::from_raw(3);
        assert_eq!(of(&[Change::page(page, ChangeKind::Inserted)]), KEEP);
        assert_eq!(
            of(&[Change::page(page, ChangeKind::Props(PropMask::NAME))]),
            Invalidation::default()
        );
        assert_eq!(of(&[]), Invalidation::default());
    }
}
