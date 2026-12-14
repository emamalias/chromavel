# SPEC-ENG-002 — Operations and History

| | |
| --- | --- |
| **Status** | Draft |
| **Milestone** | [M2.2](../../roadmap/phase-02-core-engine.md#m22--ops-transactions-and-history) |
| **Features** | ED-10 |
| **Priority** | P0 |
| **Owner crates and packages** | `chromavel-core` |
| **Last updated** | 2026-12-15 |

## 1. Feature overview

Defines the only way a document changes: reversible **ops**, grouped into atomic **transactions**, recorded in a **history** that provides undo and redo. It also defines **change records** that notify other subsystems, and the **interaction** mechanism that turns a continuous gesture into one history entry.

Out of scope: the commands that produce transactions (specified per feature), pixel ops (Phase 8), synchronization (Phase 9).

## 2. User stories

- **US-1:** As a user, I want to undo and redo any change so that I can experiment safely.
- **US-2:** As a user, I want one drag or one slider movement to be one undo step.
- **US-3:** As an engine developer, I want a single mutation path so that rendering, saving, plugins and collaboration observe every change.

## 3. Functional requirements

| ID | Requirement |
| --- | --- |
| FR-1 | The op set in section 6 must be sufficient to express every document change in the MVP. |
| FR-2 | `Document::apply(op)` must validate the op against the current document before changing anything and reject invalid ops with a specific error. |
| FR-3 | A successful `apply` must return the inverse op and the change records. |
| FR-4 | Applying an op and then its inverse must restore a document structurally equal to the original. |
| FR-5 | A transaction must apply all its ops in order or none: on failure, ops already applied are reverted. |
| FR-6 | History must record each committed transaction with its inverse, label, origin, and the selection before and after. |
| FR-7 | Undo must apply the inverse transaction and restore the "before" selection; redo must reapply and restore the "after" selection. |
| FR-8 | Committing a new transaction must discard the redo stack. |
| FR-9 | An interaction must allow repeated preview updates and result in exactly one history entry on commit, and no entry and no document change on cancel. |
| FR-10 | An empty transaction, or one whose net effect is no change, must not create a history entry. |
| FR-11 | History must be bounded by a memory budget; when exceeded, the oldest entries are dropped. |
| FR-12 | Transactions marked non-undoable (for example document load, migration) must apply without creating a history entry and must clear history. |
| FR-13 | Ops and transactions must serialize and deserialize losslessly. |

## 4. Technical requirements

| ID | Requirement |
| --- | --- |
| TR-1 | Undo or redo of a typical edit completes within [NFR-05](../../product/non-functional-requirements.md#interaction). |
| TR-2 | Applying a transaction moving 1,000 nodes completes in under 2 ms. |
| TR-3 | Memory accounting for history entries is within 10% of actual heap use. |
| TR-4 | After any sequence of successful or failed applies, `Document::validate()` succeeds. |
| TR-5 | No operation here panics on any input; invalid input is an error value. |

## 5. Architecture considerations

- Layering of command → transaction → op: [rust-engine-architecture.md](../../architecture/rust-engine-architecture.md#commands-transactions-ops).
- Ops are **property-level and ID-addressed**, never "replace the document", so they can later be transmitted and merged ([SPEC-COL-001](../collaboration/collaboration-readiness.md)).
- `SetProps` carries a typed patch. Its inverse is a patch containing the previous values of exactly the properties that were set.
- `RemoveNode` removes a node and its whole subtree; its inverse is a single `InsertSubtree` carrying the removed nodes so the inverse is one op.
- Change records are the only notification mechanism; there are no observers on individual properties.
- History is owned by the session (in `chromavel-engine`), but its data types and the transaction machinery live in `chromavel-core` so they are testable without a session.

## 6. Data structures

```rust
pub enum Op {
    InsertSubtree { nodes: Vec<Node>, root: NodeId, parent: ParentRef, index: usize },
    RemoveNode    { id: NodeId },
    MoveNode      { id: NodeId, parent: ParentRef, index: usize },
    SetProps      { id: NodeId, patch: PropPatch },
    SetPageProps  { id: PageId, patch: PagePatch },
    InsertPage    { page: Page, index: usize },
    RemovePage    { id: PageId },
    MovePage      { id: PageId, index: usize },
    SetDocumentProps { patch: DocumentPatch },
    AddAsset      { asset: AssetRef },
    RemoveAsset   { hash: AssetHash },
}

/// Only fields that are Some are changed.
pub struct PropPatch {
    pub common: CommonPatch,      // name, transform, opacity, blend_mode, visible, locked
    pub kind: Option<KindPatch>,  // must match the node's kind
    pub extensions: Vec<(Namespace, Option<Value>)>,
}

pub enum KindPatch {
    Artboard(ArtboardPatch), Shape(ShapePatch), Image(ImagePatch), Text(TextPatch),
}

pub struct Transaction {
    pub ops: Vec<Op>,
    pub label: Label,             // { code: "transform.move", params }
    pub origin: Origin,           // User | Plugin(id) | Remote(client) | System
    pub undoable: bool,
}

pub struct Applied {
    pub inverse: Transaction,
    pub changes: ChangeSet,
}

pub struct Change { pub node: Option<NodeId>, pub page: Option<PageId>, pub kind: ChangeKind }

pub enum ChangeKind {
    Inserted, Removed, Moved,
    Props(PropMask),              // bit set: TRANSFORM, GEOMETRY, PAINT, TEXT, OPACITY,
                                  // VISIBILITY, LOCK, NAME, ADJUSTMENTS, ORDER, EXTENSIONS
    Document, Assets,
}

pub struct HistoryEntry {
    forward: Transaction,
    inverse: Transaction,
    selection_before: Selection,
    selection_after: Selection,
    bytes: usize,
}
```

`ChangeSet` merges records per node within a transaction (several patches to one node yield one record with a combined mask).

**File-format impact:** none (ops are not stored in files).

## 7. API or engine interfaces

| Interface | Kind | Description |
| --- | --- | --- |
| `Document::apply(&mut self, op) -> Result<(Op, ChangeSet), OpError>` | Core | The only mutator; crate-visible, called through transactions |
| `Document::apply_transaction(&mut self, tx) -> Result<Applied, OpError>` | Core | Atomic application |
| `History::commit(applied, forward, selections)` | Core | Record an entry |
| `History::undo(&mut self, doc) -> Result<Undone, HistoryError>` | Core | Returns change set and selection to restore |
| `History::redo(…)` | Core | Symmetric |
| `History::state() -> HistoryState` | Core | `can_undo`, `can_redo`, labels of next undo and redo |
| `Interaction::begin(doc)`, `update(tx)`, `commit()`, `cancel()` | Core | Preview mechanics |
| `Undo`, `Redo` | Command | Session-level commands wrapping history |

### Interaction semantics

1. `begin` records the selection and starts with an empty preview.
2. `update(tx)` reverts the previous preview transaction (by applying its inverse), then applies `tx`. The document therefore always equals "state at begin + current preview".
3. `commit` records one history entry whose forward transaction is the last preview and whose inverse restores the state at begin.
4. `cancel` reverts the preview and records nothing.
5. Any other transaction arriving while an interaction is active first commits the interaction, unless its origin is `Remote` (Phase 9 defines the rebase).

### Errors

| Code | When |
| --- | --- |
| `op.node_not_found` | Target ID does not exist |
| `op.parent_not_found` | Parent does not exist |
| `op.invalid_parent` | Parent kind cannot have children, or artboard placed inside a node |
| `op.would_create_cycle` | Move into own subtree |
| `op.index_out_of_range` | Index beyond the child count |
| `op.duplicate_id` | Insert with an existing ID |
| `op.kind_mismatch` | `KindPatch` does not match the node kind |
| `op.invalid_value` | Value violates an invariant (non-finite, negative size, out-of-range opacity) |
| `op.asset_in_use` | `RemoveAsset` while referenced |
| `op.asset_missing` | Node references a hash without an `AssetRef` |
| `op.limit_exceeded` | Node count or depth limit |
| `history.nothing_to_undo`, `history.nothing_to_redo` | Empty stacks |

## 8. UI requirements

Indirect. Undo and redo appear in the menu bar and respond to the standard shortcuts; their menu items show the label of the step ("Undo Move"), built by the UI from `Label` through the message catalog. They are disabled when unavailable. The live region announces "Undid: Move". Label codes are listed in the catalog and must exist for every command.

## 9. Edge cases

| Case | Expected behavior |
| --- | --- |
| Transaction's third op fails | First two are reverted; document unchanged; error returned; no history entry |
| `SetProps` sets a value equal to the current value | Succeeds; if the whole transaction is a net no-op, no history entry (FR-10) |
| Undo when selection refers to nodes that undo removes | Selection restored from `selection_before`, filtered to existing nodes |
| Removing a node that is selected | Command resolver updates selection; history stores both |
| Removing the last page | Rejected with `op.invalid_value` (I-9) |
| History budget smaller than one entry | The entry is applied but not recorded; `HistoryState` reports that the step cannot be undone, and the UI warns before such operations where predictable |
| Interaction cancelled after 500 updates | Document equals state at begin; no entry |
| Redo stack after a new commit | Cleared and its memory released |
| Insert subtree with internal dangling references | Rejected by validation before any change |

## 10. Testing scenarios

| ID | Level | Scenario | Covers |
| --- | --- | --- | --- |
| T-1 | Property | Random document, random valid op: apply then inverse equals original | FR-3, FR-4 |
| T-2 | Property | Random valid transaction: undo then redo equals applied state | FR-6 – FR-8 |
| T-3 | Property | Random op sequences including invalid ops: document always validates | FR-2, TR-4, TR-5 |
| T-4 | Unit | Each error code produced by a minimal failing case | FR-2 |
| T-5 | Unit | Transaction atomicity with a failing middle op | FR-5 |
| T-6 | Unit | Interaction: 500 updates then commit gives one entry; cancel gives none | FR-9 |
| T-7 | Unit | No-op transaction creates no entry | FR-10 |
| T-8 | Unit | Budget eviction keeps later undo steps valid | FR-11 |
| T-9 | Property | Serialization round trip for every op variant | FR-13 |
| T-10 | Unit | Change masks: rename yields only `NAME`; move yields only `TRANSFORM` | FR-3 |
| T-11 | Performance | 1,000-node move transaction and undo within budget | TR-1, TR-2 |

Property tests run at least 10,000 cases in CI and use the document generators from SPEC-ENG-001.

## 11. Acceptance criteria

- [ ] No public API other than transactions can mutate a document.
- [ ] Property tests T-1, T-2, T-3 and T-9 pass in CI at the stated case counts.
- [ ] Every error code in section 7 has a test.
- [ ] An interaction with many updates yields exactly one history entry.
- [ ] History memory stays within its budget in a stress test, and undo remains correct after eviction.
- [ ] Change masks are minimal and correct for each property class.

## 12. Dependencies

| Kind | Item |
| --- | --- |
| Requires | SPEC-ENG-001 (M2.1) |
| Requires (decisions) | ADR-007 |
| Third-party libraries | None new. Test-only: `proptest` |
| Enables | SPEC-ENG-003, every editing feature, collaboration |

## 13. Implementation checklist

- [ ] 1. `OpError` and error codes; `Change`, `PropMask`, `ChangeSet` with merging.
- [ ] 2. `PropPatch` types per kind; apply-patch with previous-value capture.
- [ ] 3. `SetProps` with validation and inverse; tests T-1 (restricted to `SetProps`), T-10.
- [ ] 4. `InsertSubtree`, `RemoveNode`, `MoveNode` with validation and inverses.
- [ ] 5. Page, document and asset ops.
- [ ] 6. `Transaction` application with rollback; tests T-5.
- [ ] 7. `History` with commit, undo, redo, state; tests T-2, T-7.
- [ ] 8. Memory accounting and eviction; test T-8.
- [ ] 9. `Interaction`; test T-6.
- [ ] 10. Serialization of ops and transactions; test T-9.
- [ ] 11. Full property suite T-3; performance test T-11.
- [ ] 12. Update specification status, backlog and milestone.

## Open questions

| # | Question | Needed by | Resolution |
| --- | --- | --- | --- |
| 1 | Should text content changes be a range-based op from the start rather than replacing the string in `TextPatch`? | M3.6 at the latest; collaboration needs it | Leaning: introduce `EditText { id, range, insert }` in M3.6; keep whole-string patch for programmatic sets |
| 2 | Index-based positions versus position keys | M9.1 | [OQ-18](../../architecture/open-questions.md#oq-18-child-ordering-representation) |

## Change log

| Date | Change |
| --- | --- |
| 2026-12-15 | Created |
