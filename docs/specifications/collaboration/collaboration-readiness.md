# SPEC-COL-001 — Collaboration Readiness

| | |
| --- | --- |
| **Status** | Approved for the M2.1 and M2.2 scope, checklist steps 1 – 5 (2026-12-16, T-0040), and for the M2.3 scope, the session part of step 4 and step 6, with [SPEC-ENG-003](../engine/engine-bridge.md) section 5 (2026-12-16, T-0044); Draft for later steps |
| **Milestone** | Constraint on [M2.1](../../roadmap/phase-02-core-engine.md), M2.2, M2.3 and M2.8; input to [M9.1](../../roadmap/phase-09-collaboration.md#m91--sync-model-decision-and-prototype) |
| **Features** | Foundation for CO-03, CO-04, CO-05, CO-08 |
| **Priority** | P0 for the constraints (they shape MVP code); the collaboration features themselves are P1 – P2 after the MVP |
| **Owner crates and packages** | `chromavel-core`, `chromavel-engine` |
| **Last updated** | 2026-12-16 |

## 1. Feature overview

Chromavel ships no collaboration before v1.x, and the sync model is deliberately undecided ([OQ-10](../../architecture/open-questions.md#oq-10-collaboration-model)). This specification lists what the engine must do **from the MVP onward** so that real-time collaboration can be added later without rewriting the document model, the op set or the file format. It delivers no user-visible feature. It is a set of rules that MVP milestones are reviewed against, plus a test suite that keeps them true.

Out of scope: the sync protocol, conflict resolution, presence, comments, the relay server. Those are specified after M9.1 (SPEC-COL-005 and others).

The readiness rules are intentionally neutral between the two candidate models (server-ordered ops with rebasing, or a CRDT). Anything that would only help one of them is left out.

## 2. User stories

- **US-1:** As a future collaborator, I can join a document that was created in v0.1 without it being converted in a lossy way.
- **US-2:** As a maintainer implementing M9.5, I can send ops over a network and apply remote ops without changing how tools and commands are written.
- **US-3:** As a user editing with others, my undo reverts my own changes, not someone else's.
- **US-4:** As a contributor adding a command today, I have a short list of rules that keeps my command collaboration-safe.

## 3. Functional requirements

| ID | Requirement | Verified in |
| --- | --- | --- |
| FR-1 | Every node, page, and document has a globally unique 128-bit ID generated without coordination. IDs are never reused and never derived from position or creation order. | M2.1 |
| FR-2 | Ops reference targets by ID only: never by index path, list position alone, or selection. Where an op needs a position among siblings, it names the parent ID and a position that can be re-resolved (see FR-8). | M2.2 |
| FR-3 | Every op is serializable to a stable, versioned format (serde; JSON for debugging, a compact binary form permitted later). Serialization round trip is lossless. | M2.2 |
| FR-4 | Ops are deterministic: applying the same op to the same document state gives the same result on every platform. Ops contain no clocks, random values or environment lookups; such values are computed by the command resolver and stored in the op. | M2.2 |
| FR-5 | Ops are fine-grained: a property change touches only the named properties (`SetProps` with a patch), so that concurrent edits to different properties of the same node do not conflict. Whole-node replacement is not used for edits. | M2.2 |
| FR-6 | Each transaction records an `Origin` (actor ID, session ID, kind: user, remote, system, AI task, plugin) and a document-local sequence number. In the MVP the actor is always the single local user. | M2.2 |
| FR-7 | The engine has one entry point for applying a transaction that did not come from a local command (`apply_remote`). It applies ops, produces change records, updates view models, and does **not** push to the local undo stack. In the MVP it is exercised only by tests. | M2.2 |
| FR-8 | Applying an op whose target no longer exists, or whose position is out of range, is a defined outcome (a no-op or a clamped position, reported as a result), not a panic or a corrupted tree. | M2.2 |
| FR-9 | The undo stack holds only local-origin transactions. Undo computes its inverse against the **current** document (properties are restored by value; structural inverses re-resolve targets by ID and skip targets that no longer exist). | M2.2 |
| FR-10 | Editor state (selection, viewport, active tool, entered group, text caret) is per session, never stored in the document and never part of an op. It is kept in a structure that could later be published as presence. | M2.1, M2.3 |
| FR-11 | Selection and other editor state tolerate their targets being changed or deleted by a transaction they did not issue. | M2.3 |
| FR-12 | Active interactions (drags, text composition) tolerate remote transactions arriving mid-gesture: the interaction's preview is re-evaluated against the new state, or the interaction is cancelled cleanly if its target was deleted. | M3.2 |
| FR-13 | Change records are derived from applied ops, not from the command that issued them, so remote ops produce exactly the same UI and render invalidation as local ones. | M2.2 |
| FR-14 | Assets are content-addressed (SHA-256) and immutable; ops reference assets by hash. Two users adding the same image never conflict. | M2.5 |
| FR-15 | Text content changes are expressed as ranged edits (insert at offset, delete range, style range), not whole-string replacement, so that a sequence-aware merge can be introduced later. | M2.7, M3.6 |
| FR-16 | The document carries a revision identifier that changes with every applied transaction and is stored in the project file, so a server can detect which state a client's change is based on. | M2.8 |
| FR-17 | Derived data (layout results, bounds, caches, thumbnails) is never written by ops and never synchronized; it is recomputed from document state. | M2.1 |
| FR-18 | No command reads state that is not in the document or its own parameters when resolving to ops, apart from editor state explicitly passed in (for example the current selection resolved to IDs before the ops are built). | M2.2 |

## 4. Technical requirements

| ID | Requirement |
| --- | --- |
| TR-1 | The readiness rules add no measurable cost to single-user editing: op serialization is not performed on the hot path unless a consumer (history persistence, tests, later sync) requests it. |
| TR-2 | ID generation uses a cryptographically seeded generator from the `Host`; collision probability is negligible for documents of 10 million nodes. |
| TR-3 | The op format has an explicit version and a forward-compatibility rule: an unknown op kind is rejected as a whole transaction with a clear error, never partly applied. |
| TR-4 | A randomized test harness (section 10) runs in CI from M2.2 onward. |

## 5. Architecture considerations

- Document model and ops: [data-model.md](../../architecture/data-model.md), [SPEC-ENG-001](../engine/document-model.md), [SPEC-ENG-002](../engine/operations-and-history.md). Decision: [ADR-007](../../architecture/technical-decisions.md#adr-007-node-tree-with-stable-ids-mutated-only-by-reversible-ops).
- The engine pipeline already has the right shape: `Command → Transaction → Op → change records`. Collaboration adds a second source of transactions (the network) and a consumer of local ones (the outbox). Neither changes commands or tools.

```mermaid
flowchart LR
    Tool[Tools and UI] --> Cmd[Command]
    Cmd --> Res[Resolver]
    Res --> Tx[Transaction with Origin]
    Tx --> Apply[Apply ops]
    Remote[apply_remote: tests now, network later] --> Apply
    Apply --> Chg[Change records]
    Chg --> VM[View models]
    Chg --> Rnd[Render invalidation]
    Tx --> Hist[Undo stack: local origin only]
    Tx -.later.-> Out[Outbox to relay]
```

- **What is deliberately not decided here:**
  - **Child ordering.** The MVP stores children as an ordered array ([TD-02](../../tasks/technical-debt.md)). A CRDT approach would need position keys (fractional indexing); a server-ordered approach can keep arrays. FR-2 and FR-8 keep ops correct in both cases; changing the representation is a file-format migration decided in M9.1 ([OQ-18](../../architecture/open-questions.md#oq-18-child-ordering-representation)).
  - **Text merging.** FR-15 keeps edits ranged; the merge algorithm is chosen in M9.1.
  - **Pixel data.** Raster layers (M8.1) are tiles addressed by hash; the likely rule is last-writer-wins per tile, decided in M9.1.
- **Server.** The relay is described in [backend-architecture.md](../../architecture/backend-architecture.md#collaboration-relay); security in [security.md](../../architecture/security.md#collaboration).
- **Risk accepted:** a model chosen in M9.1 may still require changes to some ops (for example move semantics for concurrent reparenting). The rules reduce that risk to the op layer; commands, tools, rendering and the UI should not need changes.

## 6. Data structures

```rust
pub struct Origin {
    pub actor: ActorId,        // 128-bit; one per user identity (local user in the MVP)
    pub session: SessionId,    // 128-bit; one per open editor instance
    pub kind: OriginKind,      // User | Remote | System | AiTask(TaskId) | Plugin(PluginId)
}

pub struct Transaction {
    pub id: TransactionId,     // 128-bit
    pub origin: Origin,
    pub base_revision: Revision,
    pub ops: Vec<Op>,
    pub label: LabelKey,       // for the history panel; not needed for correctness
}

pub struct Revision(pub u64);  // document-local, increments per applied transaction

pub enum ApplyOutcome {
    Applied,
    AppliedWithAdjustments(Vec<Adjustment>),  // e.g. position clamped, missing target skipped
    Rejected(RejectReason),                   // unknown op kind, version mismatch, malformed, no document
}

/// Per-session state, shaped so it can later be broadcast as presence.
pub struct EditorState {
    pub selection: Selection,
    pub viewport: Viewport,
    pub active_tool: ToolId,
    pub caret: Option<TextCaret>,
}
```

**File-format impact:** `document.json` stores `revision` (already in [SPEC-ENG-004](../engine/project-file-format.md)). Nothing else. `Origin` is not persisted in the MVP because history is not persisted.

## 7. API or engine interfaces

| Interface | Kind | Description |
| --- | --- | --- |
| `Session::apply_remote(tx: Transaction) -> ApplyOutcome` | Engine API (not exposed over the bridge in the MVP) | Applies a non-local transaction; no undo entry. Built in M2.3 on `chromavel_core::decode_transaction` and `Document::apply_remote` (M2.2) |
| `Session::subscribe_transactions(fn(&Transaction))` | Engine API | Observer for committed local transactions; used by tests now, by the outbox later |
| `Transaction` and `Op` serde formats | Data contract | Versioned; snapshot-tested |
| `DocumentInfo.revision` | View model | Current revision |

No bridge messages, REST endpoints or UI are added by this specification.

| Code | When |
| --- | --- |
| `sync.unknown_op` | A transaction contains an op kind this build does not know |
| `sync.version_mismatch` | The transaction's op format version is unsupported |
| `sync.malformed` | The encoded transaction is not valid JSON of the op format: a missing, extra or ill-typed member |
| `session.no_document` | `Session::apply_remote` was called while the session has no document (`RejectReason::NoDocument`) |

## 8. UI requirements

None in the MVP. Two constraints on UI code so it is ready later:

- Panels render from view models only and must not assume that a change they see was caused by the local user (for example, never assume that the node being renamed still exists when the rename field commits).
- Any place that shows "who did this" (history panel) reads it from `Origin`, which in the MVP is always the local user.

## 9. Edge cases

These are the cases the readiness tests simulate with `apply_remote`.

| Case | Required behavior today |
| --- | --- |
| Remote delete of a node the local user has selected | Selection drops the node; selection view model updates; no error |
| Remote delete of a node during a local drag of that node | Interaction cancelled; no history entry; no dangling preview |
| Remote property change to a node during a local drag of the same node | Drag continues; on commit only the dragged properties are written |
| Local undo after a remote change to the same property | Undo restores the value recorded by the local transaction (last writer wins); document stays valid |
| Local undo of "create node" after a remote edit to that node | Node is deleted (the remote edit is lost with it); no error |
| Local undo of "delete node" when the parent was deleted remotely | Node is not restored (or is restored to the nearest surviving ancestor: decided in M9.1); result reported through `ApplyOutcome`; no corruption |
| Remote insert at an index beyond the end | Clamped to the end |
| Remote reparent that would create a cycle | Rejected for that op; tree unchanged |
| Remote transaction referencing an asset not yet present locally | Node renders its loading state until the asset arrives |
| Remote text edit while the local user is editing the same text node | Local caret and selection offsets are shifted by the ranged edit |
| Unknown op kind in a transaction | Whole transaction rejected with `sync.unknown_op` |

## 10. Testing scenarios

| ID | Level | Scenario | Covers |
| --- | --- | --- | --- |
| T-1 | Unit | ID uniqueness and format; no ID reuse after delete and undo | FR-1 |
| T-2 | Snapshot | Serialized form of every op kind; round trip | FR-3, TR-3 |
| T-3 | Property | Determinism: the same transaction log applied natively and in WebAssembly gives byte-identical documents | FR-4 |
| T-4 | Unit | Static check (test that enumerates op kinds) that no op carries an index path as its only target | FR-2 |
| T-5 | Property | **Two-replica simulation:** two sessions start from one document; random local commands on each; each session's transactions are delivered to the other through `apply_remote` in a single agreed total order after rebasing by a trivial server stub. Assert: no panics, every invariant of SPEC-ENG-001 holds on both, and both documents are equal when delivery completes | FR-7, FR-8, FR-13 |
| T-6 | Property | Interleaved local undo and redo with remote transactions: invariants hold; undo never reverts a remote-origin transaction | FR-9 |
| T-7 | Unit | Each row of section 9 | FR-8, FR-11, FR-12 |
| T-8 | Unit | Change records from `apply_remote` equal those from the same ops applied locally | FR-13 |
| T-9 | Unit | Editor state is absent from serialized documents and ops | FR-10 |
| T-10 | Unit | Text ops are ranged; caret adjustment under remote edits | FR-15 |
| T-11 | Review | Checklist item in code review for every new op or command (section 13) | FR-18 |

T-5 does not prove any real sync protocol correct; it proves the engine tolerates externally ordered ops, which both candidate models require.

## 11. Acceptance criteria

- [ ] Every op kind in the MVP passes T-2, T-3 and T-4.
- [ ] The two-replica simulation runs in CI with at least 10,000 random steps per run and no failures.
- [ ] Undo and redo never touch remote-origin transactions (T-6).
- [ ] No editor state is present in `document.json` or in any op.
- [ ] `apply_remote` produces the same change records as a local apply of the same ops.
- [ ] The review checklist item exists in the pull request template and in [coding-standards.md](../../development/coding-standards.md).

## 12. Dependencies

| Kind | Item |
| --- | --- |
| Requires | SPEC-ENG-001, SPEC-ENG-002 (this specification constrains both) |
| Third-party libraries | None |
| Enables | M9.1 prototypes against the real op set; M9.4 version history (revisions); M10.x (AI results applied as transactions with an `AiTask` origin); plugin-issued transactions (M12.x) |

## 13. Implementation checklist

Carried out inside the milestones named, not as a separate milestone.

- [ ] 1. (M2.1) 128-bit IDs from the `Host` random source; editor state separated from the document (T-1, T-9).
- [x] 2. (M2.2) `Origin`, `Transaction`, `Revision`; serde for all ops with snapshot tests (T-2).
- [x] 3. (M2.2) Defined outcomes for missing targets and out-of-range positions; `ApplyOutcome` (T-7).
- [x] 4. (M2.2) `apply_remote` and `subscribe_transactions`; undo stack filters by origin (T-6, T-8). The session part done in M2.3 ([T-0142](../../tasks/backlog.md)).
- [x] 5. (M2.2) Two-replica simulation harness in CI (T-5); determinism test across native and WebAssembly (T-3).
- [x] 6. (M2.3) Selection and view models tolerate external changes (T-7). Done in [T-0142](../../tasks/backlog.md); until step 8 a remote transaction cancels an active interaction.
- [ ] 7. (M2.7, M3.6) Ranged text ops and caret adjustment (T-10).
- [x] 8. (M3.2) Interactions tolerate or cancel on external changes (T-7). Done in [T-0180](../../tasks/backlog.md): `Interaction::rebase` re-applies the preview over the remote transaction; a preview whose node was deleted cancels the interaction, with a tool's gesture.
- [x] 9. (M1.2) Add the review checklist item: "New ops target by ID, are deterministic, serializable and fine-grained (SPEC-COL-001)".
- [ ] 10. (M9.1) Revisit this specification with the chosen model; supersede it with SPEC-COL-005.

## Open questions

| # | Question | Needed by | Resolution |
| --- | --- | --- | --- |
| 1 | Sync model | M9.1 | [OQ-10](../../architecture/open-questions.md#oq-10-collaboration-model) |
| 2 | Child ordering representation | M9.1 | [OQ-18](../../architecture/open-questions.md#oq-18-child-ordering-representation) |
| 3 | Should undo of a delete restore under a surviving ancestor when the parent is gone? | M9.1 | Open; MVP behavior is "not restored" |
| 4 | Should history (with origins) be persisted in the project file? | M9.4 | Open |

## Change log

| Date | Change |
| --- | --- |
| 2026-12-15 | Created |
| 2026-12-16 | Approved by the maintainer for the M2.1 and M2.2 scope (T-0040) |
| 2026-12-16 | M2.2 (T-0127, T-0131): op format version 1 is defined in SPEC-ENG-002 section 6. By the maintainer's decision the remote apply is in the core now (`decode_transaction`, `Document::apply_remote`), and `Session::apply_remote` and `subscribe_transactions` wrap it in M2.3, so step 4 completes there; `sync.malformed` added for input that is not a transaction. Step 3's T-7 rows for the core are tested; the rows on selection, interactions, assets and carets belong to steps 6 – 8 |
| 2026-12-16 | M2.3 scope approved with SPEC-ENG-003 (T-0044): `Session::apply_remote` takes the encoded transaction and returns `ApplyOutcome`, with `Rejected` added to the core type; `subscribe_transactions` reports committed local transactions only, an interaction once on commit; a remote transaction cancels an active interaction until step 8 (M3.2) |
| 2026-12-16 | Steps 4 (session part) and 6 done (T-0142); `RejectReason::NoDocument` (`session.no_document`) for a transaction that arrives without a document, by the maintainer's decision |
| 2026-12-17 | Step 8 done (M3.2, T-0180): a remote transaction no longer cancels an active interaction; `Interaction::rebase` in the core reverts the preview, applies the transaction and applies the preview again, so the state after the transaction is the state at begin and undo keeps the remote change; when the preview no longer applies (its node deleted), the session cancels the interaction and ends a tool's gesture. T-7 rows: `interaction::tests::rebase_*`, `remote_tests::t15_a_remote_*` and `tools::tests::a_remote_transaction_mid_drag_*` |
| 2026-12-20 | The guide ops of [SPEC-EDT-011](../editor/rulers-guides-snapping.md) (ADR-028) follow FR-2 and FR-5: `InsertGuide`, `RemoveGuide` and `SetGuideProps` address a guide by its ID within its page, an insert names the page and an index that tolerant mode clamps, and a patch changes only the position; T-2's snapshot and T-4's enumeration cover them (T-0256) |
