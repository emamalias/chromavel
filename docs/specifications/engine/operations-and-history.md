# SPEC-ENG-002 — Operations and History

| | |
| --- | --- |
| **Status** | Implemented (2026-12-16, T-0129) |
| **Milestone** | [M2.2](../../roadmap/phase-02-core-engine.md#m22--ops-transactions-and-history) |
| **Features** | ED-10 |
| **Priority** | P0 |
| **Owner crates and packages** | `chromavel-core` |
| **Last updated** | 2026-12-16 |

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
| FR-2 | `Document::apply(op)` must validate the op against the current document before changing anything and reject invalid ops with a specific error. This strict mode is used for transactions from local commands. Undo, redo and remote transactions use the tolerant mode of [SPEC-COL-001](../collaboration/collaboration-readiness.md) FR-8: a missing target is skipped and an out-of-range position is clamped, and each such adjustment is reported. |
| FR-3 | A successful `apply` must return the inverse op and the change records. |
| FR-4 | Applying an op and then its inverse must restore a document structurally equal to the original. |
| FR-5 | A transaction must apply all its ops in order or none: on failure, ops already applied are reverted. |
| FR-6 | History must record each committed transaction with its inverse, label, origin, and the selection before and after. Only local-origin transactions are recorded (SPEC-COL-001 FR-9). |
| FR-7 | Undo must apply the stored inverse transaction in tolerant mode and restore the "before" selection. Redo must apply the inverse produced by that undo, also in tolerant mode, and restore the "after" selection. Without intervening external changes, this reapplies exactly the original transaction. |
| FR-8 | Committing a new transaction must discard the redo stack. |
| FR-9 | An interaction must allow repeated preview updates and result in exactly one history entry on commit, and no entry and no document change on cancel. |
| FR-10 | An empty transaction, or one whose net effect is no change, must not create a history entry. |
| FR-11 | History must be bounded by a memory budget; when exceeded, the oldest entries are dropped. |
| FR-12 | Transactions marked non-undoable (document load, migration; origin `System`) must apply without creating a history entry and must clear history. Remote transactions neither create an entry nor clear history. |
| FR-13 | Ops and transactions must serialize and deserialize losslessly. |
| FR-14 | Every successfully applied transaction (local, undo, redo, interaction preview, remote) must advance the document's `revision` by one. A failed transaction leaves it unchanged. Structural equality of documents (SPEC-ENG-001 FR-12) ignores `revision`. |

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
- History is owned by the session (in `chromavel-engine`), but its data types and the transaction machinery live in `chromavel-core` so they are testable without a session. `History` is generic over the selection type, which the session supplies, so `chromavel-core` holds no editor state ([SPEC-COL-001](../collaboration/collaboration-readiness.md) FR-10).
- `Transaction`, `Origin` and `Revision` have the shape fixed in [SPEC-COL-001](../collaboration/collaboration-readiness.md) section 6, plus the `undoable` flag of FR-12. `Revision` lives on the `Document`, is stored in the project file (SPEC-COL-001 FR-16), and is not part of structural equality, so that apply followed by its inverse still compares equal.
- **Text content** changes through the ranged `EditText` op, not through `TextPatch`, so that a sequence-aware merge can be introduced later ([SPEC-COL-001](../collaboration/collaboration-readiness.md) FR-15). Setting the whole content programmatically is an `EditText` over the full range. Offsets are UTF-8 byte offsets on character boundaries.
- **Tolerant mode** (FR-2, FR-7) produces the `ApplyOutcome` of SPEC-COL-001 section 6. In a single-user session it never adjusts anything; it exists so that undo after a remote change and `apply_remote` (T-0043) are defined outcomes rather than errors.

## 6. Data structures

```rust
pub enum Op {
    InsertSubtree { nodes: Vec<Node>, root: NodeId, parent: ParentRef, index: usize },
    RemoveNode    { id: NodeId },
    MoveNode      { id: NodeId, parent: ParentRef, index: usize },
    SetProps      { id: NodeId, patch: PropPatch },
    EditText      { id: NodeId, range: Range<usize>, insert: String }, // UTF-8 byte offsets
    SetPageProps  { id: PageId, patch: PagePatch },
    InsertPage    { page: Page, nodes: Vec<Node>, index: usize }, // nodes: the page's subtrees
    RemovePage    { id: PageId },
    MovePage      { id: PageId, index: usize },
    SetDocumentProps { patch: DocumentPatch },
    AddAsset      { asset: AssetRef },
    RemoveAsset   { hash: AssetHash },
    // From M3.13 (SPEC-EDT-011 section 6, ADR-028); errors are about the page.
    InsertGuide   { page: PageId, guide: Guide, index: usize },
    RemoveGuide   { page: PageId, id: GuideId },
    SetGuideProps { page: PageId, id: GuideId, patch: GuidePatch }, // GuidePatch: position
}

/// Only fields that are Some are changed.
pub struct PropPatch {
    pub common: CommonPatch,      // name, transform, opacity, blend_mode, visible, locked
    pub kind: Option<KindPatch>,  // must match the node's kind
    pub extensions: Vec<(Namespace, Option<Value>)>,
}

pub enum KindPatch {
    Artboard(ArtboardPatch), Shape(ShapePatch), Image(ImagePatch), Text(TextPatch),
}   // TextPatch: style, box_mode, align; content changes only through EditText
    // ImagePatch: asset, size, adjustments (the whole stack, from M4.1: SPEC-IMG-001 section 5)

pub struct Transaction {          // as SPEC-COL-001 section 6, plus `undoable`
    pub id: TransactionId,        // 128-bit, from the IdGenerator
    pub origin: Origin,           // { actor, session, kind: User | Remote | System | AiTask | Plugin }
    pub base_revision: Revision,  // document revision the ops were resolved against
    pub ops: Vec<Op>,
    pub label: Label,             // { code: "transform.move", params }
    pub undoable: bool,
}

pub struct Revision(pub u64);     // on the Document; +1 per applied transaction (FR-14)
pub enum ApplyMode { Strict, Tolerant }

pub struct Applied {
    pub inverse: Transaction,
    pub changes: ChangeSet,
    pub outcome: ApplyOutcome,    // SPEC-COL-001; always Applied in strict mode
}

pub struct Change { pub node: Option<NodeId>, pub page: Option<PageId>, pub kind: ChangeKind }

pub enum ChangeKind {
    Inserted, Removed, Moved,
    Props(PropMask),              // bit set: TRANSFORM, GEOMETRY, PAINT, TEXT, OPACITY,
                                  // VISIBILITY, LOCK, NAME, ADJUSTMENTS, ORDER, EXTENSIONS,
                                  // GUIDES (a page's guides, from M3.13)
    Document, Assets,
}

pub struct HistoryEntry<S> {      // S: the session's selection type
    forward: Transaction,
    inverse: Transaction,
    selection_before: S,
    selection_after: S,
    bytes: usize,
}
```

`ChangeSet` merges records per node within a transaction (several patches to one node yield one record with a combined mask). Each node and page has at most one structural record and one `Props` record: `Inserted` absorbs later moves and property changes, `Removed` replaces them, and `Inserted` followed by `Removed` cancels out.

Properties map to mask bits as follows: the transform to `TRANSFORM`; sizes, shape geometry and an artboard's clipping to `GEOMETRY`; fills, strokes, an artboard's background and an image's asset to `PAINT`; text content, style, box mode and alignment to `TEXT`; opacity and blend mode to `OPACITY`; the visible and locked flags to `VISIBILITY` and `LOCK`; names to `NAME`; a node's or page's child list to `ORDER`; extension data to `EXTENSIONS`.

### Op format

Ops and transactions serialize with `serde` (FR-13, [SPEC-COL-001](../collaboration/collaboration-readiness.md) FR-3) in op format version 1, `OP_FORMAT_VERSION`. The encoding follows the rules of [SPEC-ENG-004](project-file-format.md#encoding-rules) where they apply. The snapshot `crates/chromavel-core/tests/op-format-v1.json` holds one op of every kind and is the reference.

| Topic | Rule |
| --- | --- |
| Transaction | `{ "format": 1, "id", "origin", "base_revision", "label", "undoable", "ops" }`; another `format` does not deserialize |
| Origin | `{ "actor", "session", "kind": { "type": "user" \| "remote" \| "system" \| "ai_task" (with `task`) \| "plugin" (with `plugin`) } }` |
| Label | `{ "code", "params" }`; `params` omitted when empty |
| Ops | Tagged unions with `type` in `snake_case`: `set_props`, `insert_subtree`, `remove_node`, `move_node`, `edit_text`, `set_page_props`, `insert_page`, `remove_page`, `move_page`, `set_document_props`, `add_asset`, `remove_asset`; members as in the Rust definition; unknown members are errors |
| Parents | `{ "page": id }` or `{ "node": id }` |
| Text ranges | `[start, end]`, UTF-8 byte offsets |
| Nodes in ops | Flat: the file format's node encoding plus `parent`, with `children` as ID arrays; an unknown kind is `"kind": "unknown"` with `unknown_kind` and `data`; unknown members of a node or page in `unknown` |
| Property patches | One flat object: the common properties, then `kind` and that kind's properties (`size`, `background`, `clip_content`; `geometry`, `size`, `fill`, `stroke`; `asset`, `size`; `style`, `box`, `align`). An absent member is unchanged; `null` clears `background`, `fill` or `stroke`. A kind property without the matching `kind` is an error |
| Extension edits | `[{ "namespace", "value" }]` in order; without `value` the namespace is removed, so that setting JSON `null` stays distinct |
| Numbers | Parsed exactly (`serde_json` with `float_roundtrip`), so a round trip is lossless |

Adding a member with a default is compatible; any other change raises the version, which `apply_remote` reports as `sync.version_mismatch` (SPEC-COL-001).

**File-format impact:** none (ops are not stored in files).

## 7. API or engine interfaces

| Interface | Kind | Description |
| --- | --- | --- |
| `Document::apply(&mut self, op) -> Result<(Op, ChangeSet), OpError>` | Core | The only mutator; crate-visible, called through transactions |
| `Document::apply_transaction(&mut self, tx, mode: ApplyMode, ids: &mut dyn IdGenerator) -> Result<Applied, OpError>` | Core | Atomic application; in tolerant mode `Applied` also carries the `ApplyOutcome`; `ids` gives the inverse transaction its ID |
| `History<S>::commit(applied, forward, selections)` | Core | Record an entry |
| `History::undo(&mut self, doc) -> Result<Undone, HistoryError>` | Core | Returns the transaction as applied, the change set and the selection to restore |
| `History::redo(…)` | Core | Symmetric |
| `History::state() -> HistoryState` | Core | `can_undo`, `can_redo`, labels of next undo and redo |
| `Interaction::begin(selection)`, `update(doc, tx, ids)`, `commit(history, selection_after) -> Option<Transaction>`, `cancel(doc, ids)` | Core | Preview mechanics; `commit` returns the last preview, for observers |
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
| `op.node_not_found` | Target ID does not exist (node, page or asset) |
| `op.parent_not_found` | Parent does not exist |
| `op.invalid_parent` | Parent kind cannot have children, or artboard placed inside a node |
| `op.would_create_cycle` | Move into own subtree |
| `op.index_out_of_range` | Index beyond the child count |
| `op.duplicate_id` | Insert with an existing ID (node, page or asset hash) |
| `op.kind_mismatch` | `KindPatch` does not match the node kind |
| `op.invalid_value` | Value violates an invariant (non-finite, negative size, out-of-range opacity), or a text range is out of bounds or not on character boundaries |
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
| T-12 | Unit | Revision advances once per applied transaction, not on failure; structural equality ignores it | FR-14 |
| T-13 | Unit | Undo after the target was removed outside history skips that op and reports it; the document validates | FR-7 |
| T-11 | Performance | 1,000-node move transaction and undo within budget | TR-1, TR-2 |

Property tests run at least 10,000 cases in CI and use the document generators from SPEC-ENG-001.

## 11. Acceptance criteria

- [x] No public API other than transactions can mutate a document.
- [x] Property tests T-1, T-2, T-3 and T-9 pass in CI at the stated case counts.
- [x] Every error code in section 7 has a test.
- [x] An interaction with many updates yields exactly one history entry.
- [x] History memory stays within its budget in a stress test, and undo remains correct after eviction.
- [x] Change masks are minimal and correct for each property class.

## 12. Dependencies

| Kind | Item |
| --- | --- |
| Requires | SPEC-ENG-001 (M2.1) |
| Requires (decisions) | ADR-007 |
| Third-party libraries | None new. Test-only: `proptest` |
| Enables | SPEC-ENG-003, every editing feature, collaboration |

## 13. Implementation checklist

- [x] 1. `OpError` and error codes; `Change`, `PropMask`, `ChangeSet` with merging; `Revision` on the document (T-12).
- [x] 2. `PropPatch` types per kind; apply-patch with previous-value capture.
- [x] 3. `SetProps` with validation and inverse; tests T-1 (restricted to `SetProps`), T-10.
- [x] 4. `InsertSubtree`, `RemoveNode`, `MoveNode` with validation and inverses; `EditText`.
- [x] 5. Page, document and asset ops.
- [x] 6. `Transaction`, `Origin` and application with rollback, strict and tolerant modes; tests T-5, T-13.
- [x] 7. `History` with commit, undo, redo, state; tests T-2, T-7.
- [x] 8. Memory accounting and eviction; test T-8.
- [x] 9. `Interaction`; test T-6.
- [x] 10. Serialization of ops and transactions; test T-9.
- [x] 11. Full property suite T-3; performance test T-11.
- [x] 12. Update specification status, backlog and milestone.

## Open questions

| # | Question | Needed by | Resolution |
| --- | --- | --- | --- |
| 1 | Should text content changes be a range-based op from the start rather than replacing the string in `TextPatch`? | M3.6 at the latest; collaboration needs it | Proposed in T-0040: `EditText { id, range, insert }` is in the op set from M2.2 and `TextPatch` has no `content`, because SPEC-COL-001 FR-15 rules out whole-string replacement; programmatic sets use a full-range `EditText`. Decided by the maintainer in T-0040 |
| 2 | Index-based positions versus position keys | M9.1 | [OQ-18](../../architecture/open-questions.md#oq-18-child-ordering-representation) |

## Change log

| Date | Change |
| --- | --- |
| 2026-12-15 | Created |
| 2026-12-16 | Reviewed against SPEC-COL-001 (T-0040): `Transaction`, `Origin` and `Revision` take that specification's shape; FR-14 and `revision` on the document; strict and tolerant apply modes, with undo and redo tolerant; only local-origin transactions recorded; remote transactions neither recorded nor clearing history; `History` generic over the selection type; `InsertPage` carries its nodes; `EditText` added and content removed from `TextPatch`; tests T-12 and T-13 |
| 2026-12-16 | Approved by the maintainer; open question 1 resolved with `EditText` |
| 2026-12-16 | Step 12 (T-0129): every acceptance criterion verified; status Implemented |
| 2026-12-16 | Step 10 (T-0127): op format version 1 in section 6, approved by the maintainer; `serde` added to `chromavel-core`, and `serde_json` with exact float parsing |
| 2026-12-16 | Step 11 (T-0128): the property tests read their case count from `CHROMAVEL_PROPTEST_CASES`; `just test-rust`, which CI runs, sets 10,000 for a release run of `chromavel-core` that also runs the performance tests. T-9 joins at the same count with step 10 |
| 2026-12-16 | Step 9 (T-0126): `Interaction` signatures in section 7; an update applies the revert of the previous preview and the new preview as one strict transaction, so it is atomic, advances the revision once, and on failure leaves the previous preview applied; the committed entry's change set is everything any preview changed (an interaction that ends where it began is recorded, TD-32) |
| 2026-12-16 | Step 8 (T-0125): the selection type implements `HeapSize`, which estimates heap bytes for the budget; the default budget is 64 MiB; eviction drops the oldest undo steps, then the redo steps furthest from the current state; a step larger than the whole budget is applied, not recorded, and clears history, since earlier steps no longer lead to the current state, and `HistoryState::last_step_unrecorded` reports it |
| 2026-12-16 | Step 7 (T-0124): `History::commit(applied, forward, selections)` returns the change set it was given, so the session keeps it after recording; a no-op transaction keeps the redo stack; FR-10's net no-op is detected from the merged change set (TD-32) |
| 2026-12-16 | Step 6 (T-0123): `apply_transaction` takes the session's `IdGenerator`, because the inverse transaction needs a fresh `TransactionId` and the core has no randomness; tolerant mode clamps an index beyond the end to the end and a text range to the content, moved back to character boundaries |
| 2026-12-16 | Step 5 (T-0122): `op.node_not_found` and `op.duplicate_id` named as covering pages and assets as well as nodes |
| 2026-12-16 | Step 1 (T-0118): clarified how `ChangeSet` merges structural records and which mask bit each property sets (blend mode with opacity, an artboard's clipping with geometry, an image's asset with paint) |
| 2026-12-16 | Section 7 (T-0142): `Undone` carries the transaction as applied, and `Interaction::commit` returns the last preview, so that the session reports both to its transaction observers (SPEC-ENG-003 section 5) |
| 2026-12-20 | `ImagePatch.adjustments`, a whole-stack replacement reported as `Props(ADJUSTMENTS)`, with the optional `adjustments` member of an image patch in op format version 1 and in its snapshot (SPEC-IMG-001, T-0245) |
| 2026-12-20 | The guide ops `InsertGuide`, `RemoveGuide` and `SetGuideProps` of [SPEC-EDT-011](../editor/rulers-guides-snapping.md) (ADR-028), reported as a page change with `Props(GUIDES)`; in tolerant mode an insert index past the end is clamped and the other failures are skipped; in op format version 1 and its snapshot; the property-test generators make guides and guide ops (T-0256) |
