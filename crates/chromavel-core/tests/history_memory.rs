//! SPEC-ENG-002 TR-3: history's memory accounting is within 10% of the heap
//! it actually holds, measured by a counting global allocator.
//!
//! The test is alone in its binary so that no other test allocates while it
//! measures.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

use chromavel_core::{
    ActorId, ApplyMode, Document, ExtensionMap, GroupData, History, IdGenerator, Label, Node,
    NodeId, NodeKind, Op, Origin, OriginKind, ParentRef, PropPatch, Revision, Selections,
    SequentialIds, SessionId, TextData, TextStyle, Transaction, TransactionId, Value,
};

/// The system allocator, counting the bytes currently allocated.
struct Counting;

static LIVE: AtomicUsize = AtomicUsize::new(0);

// SAFETY: every method forwards to `System` with the caller's arguments
// unchanged, so `System`'s guarantees hold; the counter only observes sizes.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        LIVE.fetch_add(layout.size(), Ordering::Relaxed);
        // SAFETY: forwarded unchanged; the caller upholds `alloc`'s contract.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Ordering::Relaxed);
        // SAFETY: forwarded unchanged; `ptr` came from this allocator with
        // `layout`.
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        LIVE.fetch_add(new_size, Ordering::Relaxed);
        LIVE.fetch_sub(layout.size(), Ordering::Relaxed);
        // SAFETY: forwarded unchanged; the caller upholds `realloc`'s
        // contract.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn tx(ops: Vec<Op>) -> Transaction {
    Transaction {
        id: TransactionId::from_raw(1),
        origin: Origin {
            actor: ActorId::from_raw(1),
            session: SessionId::from_raw(2),
            kind: OriginKind::User,
        },
        base_revision: Revision(0),
        ops,
        label: Label::new("test.step"),
        undoable: true,
    }
}

/// Ops inserting a group of `leaves` text nodes, each with some extension
/// data: the group first, then each leaf into it.
fn insert_group(ids: &mut dyn IdGenerator, parent: ParentRef, leaves: usize) -> (NodeId, Vec<Op>) {
    let root = NodeId::generate(ids);
    let group = Node::new(
        root,
        parent,
        "Group of texts",
        NodeKind::Group(GroupData::new()),
    );
    let mut ops = vec![Op::InsertSubtree {
        nodes: vec![group],
        root,
        parent,
        index: 0,
    }];
    for i in 0..leaves {
        let mut extensions = ExtensionMap::new();
        extensions.insert(
            "com.example.notes".into(),
            serde_json::json!({ "author": "someone", "tags": ["a", "bb", "ccc"], "n": i }),
        );
        let id = NodeId::generate(ids);
        let leaf = Node::new(
            id,
            ParentRef::Node(root),
            format!("Text {i}"),
            NodeKind::Text(TextData::new(
                "Lorem ipsum dolor sit amet, consectetur adipiscing elit",
                TextStyle::new("Inter"),
            )),
        )
        .with_extensions(extensions);
        ops.push(Op::InsertSubtree {
            nodes: vec![leaf],
            root: id,
            parent: ParentRef::Node(root),
            index: i,
        });
    }
    (root, ops)
}

fn set_props(id: NodeId, edit: impl FnOnce(&mut PropPatch)) -> Op {
    let mut patch = PropPatch::default();
    edit(&mut patch);
    Op::SetProps { id, patch }
}

#[test]
fn tr3_history_accounting_is_within_10_percent_of_heap_use() {
    let mut ids = SequentialIds::new();
    let mut doc = Document::new(&mut ids, "Doc", "Page");
    let page = ParentRef::Page(doc.pages()[0]);
    let mut history: History<Vec<NodeId>> = History::new();
    let mut roots = Vec::new();

    for step in 0..300_usize {
        let ops = match (step % 4, roots.last().copied()) {
            // Insert: a large forward transaction, a small inverse.
            (0, _) | (_, None) => {
                let (root, ops) = insert_group(&mut ids, page, 1 + step % 7);
                roots.push(root);
                ops
            }
            // Remove: the inverse carries the whole subtree.
            (1, Some(id)) => {
                roots.pop();
                vec![Op::RemoveNode { id }]
            }
            // Rename, with names of varying length.
            (2, Some(id)) => vec![set_props(id, |p| p.common.name = Some("x".repeat(step)))],
            // Extension data.
            (_, Some(id)) => vec![set_props(id, |p| {
                p.extensions.push((
                    "com.example.meta".into(),
                    Some(Value::String("y".repeat(step % 50))),
                ));
            })],
        };
        let forward = tx(ops);
        let applied = doc
            .apply_transaction(&forward, ApplyMode::Strict, &mut ids)
            .expect("valid step");
        let selection: Vec<NodeId> = roots.iter().rev().take(3).copied().collect();
        history.commit(
            applied,
            forward,
            Selections {
                before: selection.clone(),
                after: selection,
            },
        );
    }

    let accounted = history.memory();
    let before = LIVE.load(Ordering::SeqCst);
    drop(history);
    let actual = before - LIVE.load(Ordering::SeqCst);
    #[expect(clippy::cast_precision_loss, reason = "byte counts far below 2^52")]
    let error = accounted.abs_diff(actual) as f64 / actual as f64;
    assert!(
        error <= 0.10,
        "accounted {accounted} bytes, actual {actual} bytes: {:.1}% off",
        error * 100.0
    );
}
