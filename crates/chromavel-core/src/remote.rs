//! Transactions from elsewhere (SPEC-COL-001 FR-7, FR-8, TR-3).
//!
//! A transaction that did not come from a local command arrives encoded. It is
//! decoded as a whole, so an unknown op kind or format version rejects it
//! before anything applies, and then applied in tolerant mode without
//! touching history. The session's `apply_remote` (M2.3) is these two steps.

use serde_json::Value;

use crate::document::Document;
use crate::id::IdGenerator;
use crate::transaction::{Applied, Transaction};
use crate::wire::OP_FORMAT_VERSION;

/// The op kinds of op format version 1, as written in `type`.
pub const OP_TYPES: [&str; 15] = [
    "set_props",
    "insert_subtree",
    "remove_node",
    "move_node",
    "edit_text",
    "set_page_props",
    "insert_page",
    "remove_page",
    "move_page",
    "set_document_props",
    "add_asset",
    "remove_asset",
    "insert_guide",
    "remove_guide",
    "set_guide_props",
];

/// Why an encoded transaction was rejected as a whole.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RejectReason {
    /// Its op format version is not [`OP_FORMAT_VERSION`].
    #[error("sync.version_mismatch")]
    VersionMismatch,
    /// It contains an op kind this build does not know.
    #[error("sync.unknown_op")]
    UnknownOp,
    /// It is not a transaction of this op format: invalid JSON, or a missing,
    /// extra or ill-typed member.
    #[error("sync.malformed: {0}")]
    Malformed(String),
    /// The session has no document to apply it to.
    #[error("session.no_document")]
    NoDocument,
}

impl RejectReason {
    /// Stable code, as in SPEC-COL-001 section 7.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::VersionMismatch => "sync.version_mismatch",
            Self::UnknownOp => "sync.unknown_op",
            Self::Malformed(_) => "sync.malformed",
            Self::NoDocument => "session.no_document",
        }
    }
}

/// Decodes a transaction in op format version 1 from JSON, all or nothing
/// (SPEC-COL-001 TR-3).
///
/// # Errors
///
/// The [`RejectReason`]: the version is checked first, then each op's kind,
/// then the members.
pub fn decode_transaction(json: &str) -> Result<Transaction, RejectReason> {
    let malformed = |error: serde_json::Error| RejectReason::Malformed(error.to_string());
    let value: Value = serde_json::from_str(json).map_err(malformed)?;
    match value.get("format").and_then(Value::as_u64) {
        Some(format) if format == u64::from(OP_FORMAT_VERSION) => {}
        Some(_) => return Err(RejectReason::VersionMismatch),
        None => return Err(RejectReason::Malformed("missing `format`".into())),
    }
    let ops = value.get("ops").and_then(Value::as_array);
    for op in ops.into_iter().flatten() {
        match op.get("type").and_then(Value::as_str) {
            Some(kind) if OP_TYPES.contains(&kind) => {}
            Some(_) => return Err(RejectReason::UnknownOp),
            None => return Err(RejectReason::Malformed("an op without `type`".into())),
        }
    }
    serde_json::from_value(value).map_err(malformed)
}

impl Document {
    /// Applies a transaction that did not come from a local command: in
    /// tolerant mode, so that a missing target is skipped and an out-of-range
    /// position clamped (SPEC-COL-001 FR-8). The caller does not record it in
    /// history; [`crate::History::commit`] ignores remote origins.
    pub fn apply_remote(&mut self, tx: &Transaction, ids: &mut dyn IdGenerator) -> Applied {
        self.apply_tolerant(tx, ids)
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;
    use crate::arb::{FreshIds, cases, document, op_plan, valid_ops};
    use crate::document::Revision;
    use crate::history::{History, Selections};
    use crate::id::{ActorId, NodeId, SequentialIds, SessionId, TransactionId};
    use crate::node::{GroupData, Node, NodeKind, ParentRef};
    use crate::op::{Op, OpErrorCode};
    use crate::patch::PropPatch;
    use crate::transaction::ApplyMode;
    use crate::transaction::{Adjustment, AdjustmentKind, ApplyOutcome, Label, Origin, OriginKind};

    type Sel = Vec<NodeId>;

    fn tx(kind: OriginKind, code: &str, ops: Vec<Op>) -> Transaction {
        Transaction {
            id: TransactionId::from_raw(7),
            origin: Origin {
                actor: ActorId::from_raw(1),
                session: SessionId::from_raw(2),
                kind,
            },
            base_revision: Revision(0),
            ops,
            label: Label::new(code),
            undoable: true,
        }
    }

    fn local(ops: Vec<Op>) -> Transaction {
        tx(OriginKind::User, "local", ops)
    }

    fn remote(ops: Vec<Op>) -> Transaction {
        tx(OriginKind::Remote, "remote", ops)
    }

    fn no_selection() -> Selections<Sel> {
        Selections {
            before: vec![],
            after: vec![],
        }
    }

    /// A page with two groups, `a` and `b`.
    fn fixture() -> (Document, NodeId, NodeId) {
        let mut ids = SequentialIds::new();
        let mut doc = Document::new(&mut ids, "Doc", "Page 1");
        let page = ParentRef::Page(doc.pages()[0]);
        let a = NodeId::generate(&mut ids);
        let b = NodeId::generate(&mut ids);
        for (id, name) in [(a, "A"), (b, "B")] {
            doc.push_node(Node::new(id, page, name, NodeKind::Group(GroupData::new())));
        }
        (doc, a, b)
    }

    fn group(id: NodeId, parent: ParentRef) -> Node {
        Node::new(id, parent, "New", NodeKind::Group(GroupData::new()))
    }

    fn rename(id: NodeId, name: &str) -> Op {
        let mut patch = PropPatch::default();
        patch.common.name = Some(name.into());
        Op::SetProps { id, patch }
    }

    fn name(doc: &Document, id: NodeId) -> Option<&str> {
        doc.node(id).map(Node::name)
    }

    fn skipped(op_index: usize, code: OpErrorCode) -> ApplyOutcome {
        ApplyOutcome::AppliedWithAdjustments(vec![Adjustment {
            op_index,
            kind: AdjustmentKind::Skipped(code),
        }])
    }

    // SPEC-COL-001 T-7, section 9: local undo after a remote change to the
    // same property restores the locally recorded value (last writer wins).
    #[test]
    fn t7_undo_after_a_remote_change_to_the_same_property() {
        let (mut doc, a, _) = fixture();
        let mut ids = FreshIds::default();
        let mut history = History::<Sel>::new();
        let edit = local(vec![rename(a, "Local")]);
        let applied = doc
            .apply_transaction(&edit, ApplyMode::Strict, &mut ids)
            .expect("valid");
        history.commit(applied, edit, no_selection());
        doc.apply_remote(&remote(vec![rename(a, "Remote")]), &mut ids);
        history.undo(&mut doc, &mut ids).expect("a step");
        assert_eq!(name(&doc, a), Some("A"));
        assert_eq!(doc.validate(), Ok(()));
    }

    // Section 9: undo of "create node" after a remote edit to it deletes it.
    #[test]
    fn t7_undo_of_create_after_a_remote_edit() {
        let (mut doc, _, _) = fixture();
        let page = ParentRef::Page(doc.pages()[0]);
        let mut ids = FreshIds::default();
        let mut history = History::<Sel>::new();
        let new = NodeId::generate(&mut ids);
        let create = local(vec![Op::InsertSubtree {
            nodes: vec![group(new, page)],
            root: new,
            parent: page,
            index: 0,
        }]);
        let applied = doc
            .apply_transaction(&create, ApplyMode::Strict, &mut ids)
            .expect("valid");
        history.commit(applied, create, no_selection());
        doc.apply_remote(&remote(vec![rename(new, "Edited")]), &mut ids);
        let undone = history.undo(&mut doc, &mut ids).expect("a step");
        assert_eq!(undone.outcome, ApplyOutcome::Applied);
        assert!(doc.node(new).is_none());
        assert_eq!(doc.validate(), Ok(()));
    }

    // Section 9: undo of "delete node" when its parent was deleted remotely
    // does not restore it, reports it, and leaves the document valid.
    #[test]
    fn t7_undo_of_delete_when_the_parent_was_deleted_remotely() {
        let (mut doc, a, b) = fixture();
        let mut ids = FreshIds::default();
        let mut history = History::<Sel>::new();
        let child = NodeId::generate(&mut ids);
        doc.apply_remote(
            &remote(vec![Op::InsertSubtree {
                nodes: vec![group(child, ParentRef::Node(a))],
                root: child,
                parent: ParentRef::Node(a),
                index: 0,
            }]),
            &mut ids,
        );
        let delete = local(vec![Op::RemoveNode { id: child }]);
        let applied = doc
            .apply_transaction(&delete, ApplyMode::Strict, &mut ids)
            .expect("valid");
        history.commit(applied, delete, no_selection());
        doc.apply_remote(&remote(vec![Op::RemoveNode { id: a }]), &mut ids);
        let undone = history.undo(&mut doc, &mut ids).expect("a step");
        assert_eq!(undone.outcome, skipped(0, OpErrorCode::ParentNotFound));
        assert!(doc.node(child).is_none());
        assert!(doc.node(b).is_some());
        assert_eq!(doc.validate(), Ok(()));
    }

    // Section 9: a remote insert beyond the end is clamped to the end.
    #[test]
    fn t7_remote_insert_beyond_the_end_is_clamped() {
        let (mut doc, a, b) = fixture();
        let page = ParentRef::Page(doc.pages()[0]);
        let mut ids = FreshIds::default();
        let new = NodeId::generate(&mut ids);
        let applied = doc.apply_remote(
            &remote(vec![Op::InsertSubtree {
                nodes: vec![group(new, page)],
                root: new,
                parent: page,
                index: 99,
            }]),
            &mut ids,
        );
        assert_eq!(
            applied.outcome,
            ApplyOutcome::AppliedWithAdjustments(vec![Adjustment {
                op_index: 0,
                kind: AdjustmentKind::Clamped,
            }])
        );
        assert_eq!(doc.children(page), [a, b, new]);
    }

    // Section 9: a remote reparent that would create a cycle is rejected for
    // that op; the other ops apply and the tree is otherwise unchanged.
    #[test]
    fn t7_remote_reparent_into_a_cycle_is_skipped() {
        let (mut doc, a, b) = fixture();
        let mut ids = FreshIds::default();
        let applied = doc.apply_remote(
            &remote(vec![
                Op::MoveNode {
                    id: b,
                    parent: ParentRef::Node(a),
                    index: 0,
                },
                Op::MoveNode {
                    id: a,
                    parent: ParentRef::Node(b),
                    index: 0,
                },
            ]),
            &mut ids,
        );
        assert_eq!(applied.outcome, skipped(1, OpErrorCode::WouldCreateCycle));
        assert_eq!(doc.parent(b), Some(ParentRef::Node(a)));
        assert_eq!(doc.validate(), Ok(()));
    }

    // Section 9 and TR-3: an unknown op kind rejects the whole transaction
    // before anything applies; so do another format version and malformed
    // input.
    #[test]
    fn t7_unknown_ops_versions_and_malformed_input_are_rejected() {
        let (_, a, _) = fixture();
        let valid = serde_json::to_string(&remote(vec![rename(a, "X"), rename(a, "Y")]))
            .expect("serializable");
        let decoded = decode_transaction(&valid).expect("valid");
        assert_eq!(decoded.ops.len(), 2);

        let mut value: Value = serde_json::from_str(&valid).expect("JSON");
        value["ops"][1]["type"] = "teleport_node".into();
        let unknown = decode_transaction(&value.to_string()).expect_err("unknown op");
        assert_eq!(unknown, RejectReason::UnknownOp);
        assert_eq!(unknown.code(), "sync.unknown_op");

        let mut value: Value = serde_json::from_str(&valid).expect("JSON");
        value["format"] = 2.into();
        let version = decode_transaction(&value.to_string()).expect_err("version 2");
        assert_eq!(version.code(), "sync.version_mismatch");

        for bad in [
            "",
            "[]",
            "{\"format\": 1}",
            &valid.replace("\"ops\"", "\"opz\""),
        ] {
            let error = decode_transaction(bad).expect_err("malformed");
            assert_eq!(error.code(), "sync.malformed", "{bad}");
        }
    }

    #[test]
    fn op_types_are_those_of_the_op_enum() {
        let (_, a, _) = fixture();
        let written = serde_json::to_value(local(vec![rename(a, "X")])).expect("serializable");
        assert_eq!(written["ops"][0]["type"], OP_TYPES[0]);
        let mut sorted = OP_TYPES.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), OP_TYPES.len());
    }

    /// The T-3 replay and dump, shared with the native and WebAssembly tests.
    mod determinism {
        include!("../tests/support/determinism.rs");
    }

    /// Writes the T-3 fixtures: 150 random valid transactions, generated
    /// from a fixed seed, and the document they produce.
    #[test]
    #[ignore = "rewrites the SPEC-COL-001 T-3 fixtures"]
    fn write_determinism_fixtures() {
        use proptest::strategy::ValueTree;
        use proptest::test_runner::{Config, RngAlgorithm, TestRng, TestRunner};

        let mut runner = TestRunner::new_with_rng(
            Config::default(),
            TestRng::deterministic_rng(RngAlgorithm::ChaCha),
        );
        let steps = prop::collection::vec(prop::collection::vec(op_plan(), 1..4), 150)
            .new_tree(&mut runner)
            .expect("a value")
            .current();
        let mut doc = determinism::initial_document();
        let mut ids = FreshIds::default();
        let mut log = String::new();
        for plans in &steps {
            let mut forward = local(valid_ops(&doc, plans, &mut ids));
            forward.id = TransactionId::generate(&mut ids);
            forward.base_revision = doc.revision();
            doc.apply_transaction(&forward, ApplyMode::Strict, &mut ids)
                .expect("valid");
            log += &serde_json::to_string(&forward).expect("serializable");
            log.push('\n');
        }
        assert_eq!(determinism::replay(&log), doc);
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/determinism");
        std::fs::write(dir.join("log.jsonl"), log).expect("writable");
        std::fs::write(dir.join("final-state.json"), determinism::dump(&doc)).expect("writable");
    }

    /// One step of the interleaving in T-6.
    #[derive(Debug, Clone)]
    enum Step {
        Local(Vec<crate::arb::OpPlan>),
        Remote(Vec<crate::arb::OpPlan>),
        Undo,
        Redo,
    }

    fn step() -> impl Strategy<Value = Step> {
        prop_oneof![
            prop::collection::vec(op_plan(), 1..4).prop_map(Step::Local),
            prop::collection::vec(op_plan(), 1..4).prop_map(Step::Remote),
            Just(Step::Undo),
            Just(Step::Redo),
        ]
    }

    /// One replica of the T-5 simulation: its document, the local
    /// transactions the server has not yet ordered back to it (each with the
    /// inverse of its current application), and how much of the server's log
    /// it has received.
    struct Replica {
        doc: Document,
        ids: FreshIds,
        pending: Vec<(Transaction, Transaction)>,
        received: usize,
    }

    impl Replica {
        /// Applies a local command and sends it to the server's log.
        fn command(
            &mut self,
            plans: &[crate::arb::OpPlan],
            log: &mut Vec<(usize, Transaction)>,
            me: usize,
        ) {
            let forward = local(valid_ops(&self.doc, plans, &mut self.ids));
            let applied = self
                .doc
                .apply_transaction(&forward, ApplyMode::Strict, &mut self.ids)
                .expect("valid local command");
            log.push((me, forward.clone()));
            self.pending.push((forward, applied.inverse));
        }

        /// Receives the next transaction of the server's log, if any. Its own
        /// transactions arrive in the order it sent them and are confirmed;
        /// another replica's is applied under the pending ones, which are
        /// reverted and then reapplied on top (a client rebase).
        fn receive(&mut self, log: &[(usize, Transaction)], me: usize) -> bool {
            let Some((from, tx)) = log.get(self.received) else {
                return false;
            };
            self.received += 1;
            if *from == me {
                let (confirmed, _) = self.pending.remove(0);
                assert_eq!(&confirmed, tx, "own transactions return in order");
                return true;
            }
            for (_, inverse) in self.pending.iter().rev() {
                self.doc.apply_remote(inverse, &mut self.ids);
            }
            self.doc.apply_remote(tx, &mut self.ids);
            for (forward, inverse) in &mut self.pending {
                *inverse = self.doc.apply_remote(forward, &mut self.ids).inverse;
            }
            true
        }
    }

    /// One step of the T-5 simulation.
    #[derive(Debug, Clone)]
    enum SimStep {
        Command(usize, Vec<crate::arb::OpPlan>),
        Receive(usize),
    }

    fn sim_step() -> impl Strategy<Value = SimStep> {
        prop_oneof![
            (0..2_usize, prop::collection::vec(op_plan(), 1..3))
                .prop_map(|(replica, plans)| SimStep::Command(replica, plans)),
            (0..2_usize).prop_map(SimStep::Receive),
        ]
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(cases(256)))]

        // SPEC-COL-001 T-5: two replicas start from one document and edit it
        // concurrently; a server stub orders every transaction, and each
        // replica rebases its pending ones over what it receives. Nothing
        // panics, both documents stay valid, and once everything is delivered
        // they are equal.
        #[test]
        fn t5_two_replicas_converge(
            doc in document(),
            steps in prop::collection::vec(sim_step(), 1..30),
        ) {
            let mut replicas = [
                Replica { doc: doc.clone(), ids: FreshIds::default(), pending: Vec::new(), received: 0 },
                Replica { doc, ids: FreshIds::starting_at(1 << 100), pending: Vec::new(), received: 0 },
            ];
            let mut log = Vec::new();
            for step in &steps {
                match step {
                    SimStep::Command(r, plans) => replicas[*r].command(plans, &mut log, *r),
                    SimStep::Receive(r) => {
                        replicas[*r].receive(&log, *r);
                    }
                }
                for replica in &replicas {
                    prop_assert_eq!(replica.doc.validate(), Ok(()));
                }
            }
            for (r, replica) in replicas.iter_mut().enumerate() {
                while replica.receive(&log, r) {}
                prop_assert!(replica.pending.is_empty());
                prop_assert_eq!(replica.doc.validate(), Ok(()));
            }
            prop_assert_eq!(&replicas[0].doc, &replicas[1].doc);
        }

        // SPEC-COL-001 T-8: apply_remote produces the same document and change
        // records as a local apply of the same ops.
        #[test]
        fn t8_remote_change_records_equal_local_ones(
            doc in document(),
            plans in prop::collection::vec(op_plan(), 0..6),
        ) {
            let mut ids = FreshIds::default();
            let ops = valid_ops(&doc, &plans, &mut ids);
            let mut local_doc = doc.clone();
            let local_applied = local_doc
                .apply_transaction(&local(ops.clone()), ApplyMode::Strict, &mut ids)
                .expect("valid");
            let mut remote_doc = doc;
            let remote_applied = remote_doc.apply_remote(&remote(ops), &mut ids);
            prop_assert_eq!(&remote_applied.outcome, &ApplyOutcome::Applied);
            prop_assert_eq!(&remote_applied.changes, &local_applied.changes);
            prop_assert_eq!(&remote_doc, &local_doc);
        }

        // SPEC-COL-001 T-6: local undo and redo interleaved with remote
        // transactions keep the document valid and never record or revert a
        // remote transaction.
        #[test]
        fn t6_undo_and_redo_interleaved_with_remote_transactions(
            doc in document(),
            steps in prop::collection::vec(step(), 1..12),
        ) {
            let mut doc = doc;
            let mut ids = FreshIds::default();
            let mut history = History::<Sel>::new();
            for step in steps {
                match step {
                    Step::Local(plans) => {
                        let forward = local(valid_ops(&doc, &plans, &mut ids));
                        let applied = doc
                            .apply_transaction(&forward, ApplyMode::Strict, &mut ids)
                            .expect("valid");
                        history.commit(applied, forward, no_selection());
                    }
                    Step::Remote(plans) => {
                        let before = history.state();
                        let forward = remote(valid_ops(&doc, &plans, &mut ids));
                        let applied = doc.apply_remote(&forward, &mut ids);
                        history.commit(applied, forward, no_selection());
                        prop_assert_eq!(history.state(), before, "remote steps leave history");
                    }
                    Step::Undo => {
                        let _ = history.undo(&mut doc, &mut ids);
                    }
                    Step::Redo => {
                        let _ = history.redo(&mut doc, &mut ids);
                    }
                }
                prop_assert_eq!(doc.validate(), Ok(()));
                let state = history.state();
                let remote_label = Some(Label::new("remote"));
                prop_assert!(state.undo_label != remote_label && state.redo_label != remote_label);
            }
        }
    }
}
