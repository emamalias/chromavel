# Phase 9 — Collaboration

**Goal:** people can share projects, give feedback, browse history and edit together in real time.

**Release:** v1.x · **Status:** see [milestones.md](milestones.md#phase-9--collaboration)

**Architecture to read first:** [SPEC-COL-001](../specifications/collaboration/collaboration-readiness.md), [backend-architecture.md](../architecture/backend-architecture.md#collaboration-relay), [security.md](../architecture/security.md#collaboration).

**Phase exit:** journey [J6](../product/user-journeys.md#j6--team-review) passes, and two browsers editing the same document converge to identical state under a randomized concurrent-edit test.

**Planning note:** this phase is intentionally less detailed than Phases 1 – 8. M9.1 produces the decision and detailed design for M9.5; re-plan the phase after it. Milestones M9.2 – M9.4 and M9.6 do not depend on real-time sync and can ship earlier.

---

## M9.1 — Sync model decision and prototype

- **Objective:** choose the collaboration model with evidence and specify the protocol.
- **Scope:** prototypes of the two candidate approaches in [OQ-10](../architecture/open-questions.md#oq-10-collaboration-model) against the real op set; concurrent tree moves, reordering, deletes versus edits, text edits, pixel edits; per-user undo semantics; offline and reconnect behavior; decision on child ordering ([OQ-18](../architecture/open-questions.md#oq-18-child-ordering-representation)); protocol specification.
- **Features:** foundation for CO-03, CO-08.
- **Technical considerations:** measure document size overhead, server memory per session and convergence correctness; text needs sequence-aware merging regardless of the model chosen for the tree; pixel tile edits likely last-writer-wins per tile.
- **Dependencies:** M6.3.
- **Deliverables:** prototype code (disposable); ADRs resolving OQ-10 and OQ-18; SPEC-COL-005 for M9.5; any required file-format migration plan.
- **Testing:** randomized convergence tests on the prototypes.
- **Performance:** measured: op latency, memory per 100-user session, bandwidth per edit.
- **Acceptance criteria:**
  - [ ] Both approaches are evaluated against the same written scenarios.
  - [ ] The decision is recorded with measurements and consequences.
  - [ ] The protocol specification is complete enough to implement M9.5 without further design.
- **Complexity:** Large

## M9.2 — Sharing links and project permissions

- **Objective:** a project can be shared with specific people or by link.
- **Scope:** per-project roles overriding workspace defaults; invite by email; share links with role (view, comment, edit), expiry, optional password and revocation; public view page that renders the project read-only; "shared with me" listing.
- **Features:** CO-01, CO-06, CO-07 (project level).
- **Technical considerations:** write SPEC-COL-002 first; controls in [security.md](../architecture/security.md#authorization); the view page uses the engine in read-only mode; link tokens are capabilities and must never be logged.
- **Dependencies:** M6.7.
- **Deliverables:** endpoints; share dialog; view route.
- **Testing:** permission matrix tests extended to project-level roles and links; expiry and revocation; enumeration resistance.
- **Performance:** view page interactive within the editor's load budgets.
- **Acceptance criteria:**
  - [ ] A revoked or expired link stops working immediately.
  - [ ] A view-only link cannot be used to modify or download source assets beyond what viewing requires.
  - [ ] All share actions are audited.
- **Complexity:** Medium

## M9.3 — Comments

- **Objective:** reviewers can leave feedback anchored to the design.
- **Scope:** threads anchored to a node or a canvas position; replies, mentions, resolve and reopen; comment mode and pins on the canvas (engine overlay driven by UI data); comments panel; in-app and email notifications.
- **Features:** CO-04.
- **Technical considerations:** write SPEC-COL-003 first; comments are server data, not document data, so they do not affect undo or file content; anchors survive node moves and report when the node is deleted; content rendered as plain text.
- **Dependencies:** M9.2.
- **Deliverables:** endpoints; UI; notification jobs.
- **Testing:** anchor behavior tests; permission tests; injection tests on content.
- **Performance:** 500 comments on a project do not affect canvas frame rate.
- **Acceptance criteria:**
  - [ ] Pins follow their nodes under transforms.
  - [ ] Users with comment access cannot edit the document.
  - [ ] Comments are fully usable by keyboard and screen reader.
- **Complexity:** Medium

## M9.4 — Version history

- **Objective:** users can browse, name, compare and restore earlier versions.
- **Scope:** history panel listing versions with thumbnails, authors and times; named versions that are exempt from pruning; preview a version read-only; restore as a new head version; duplicate from a version.
- **Features:** CO-05 (UI).
- **Technical considerations:** write SPEC-COL-004 first; versions already exist from M6.3; restore never deletes later versions; preview uses a second read-only session.
- **Dependencies:** M6.3.
- **Deliverables:** endpoints for naming and restore; history UI.
- **Testing:** restore round trip; retention policy with named versions; permissions.
- **Performance:** version list loads within 300 ms; preview opens within document-open budgets.
- **Acceptance criteria:**
  - [ ] Restoring creates a new version and loses nothing.
  - [ ] Named versions survive retention pruning.
- **Complexity:** Medium

## M9.5 — Real-time multiplayer editing

- **Objective:** several people edit the same document simultaneously and see each other.
- **Scope:** collaboration session service; op transport, validation, ordering and broadcast; client integration with local prediction and reconciliation; presence (participants, cursors, selections, viewports, follow mode); per-user undo; reconnection and offline queue; periodic persistence as versions; scaling across server nodes with optional Redis.
- **Features:** CO-03, CO-08.
- **Technical considerations:** implement SPEC-COL-005 from M9.1; server validates every op against roles and document validity; rate and size limits per connection; interactions broadcast previews at a throttled rate; the engine's `Origin` and change pipeline carry remote ops through the same path as local ones.
- **Dependencies:** M9.1, M9.2.
- **Deliverables:** session service; client sync module in the engine; presence UI.
- **Testing:** randomized multi-client convergence tests in CI (headless engine clients against a real server); network fault injection (latency, loss, reordering, disconnects); permission enforcement; load test.
- **Performance:** remote edits visible within 200 ms on a typical connection; 50 concurrent editors in one document without server or client frame-rate degradation beyond stated limits.
- **Acceptance criteria:**
  - [ ] All clients converge to identical documents in every randomized test run.
  - [ ] Undo affects only the local user's changes.
  - [ ] A client that reconnects after offline edits merges or reports conflicts per the specification, never silently losing work.
  - [ ] A viewer's connection cannot submit ops.
- **Complexity:** Very Large — split using the plan produced by M9.1.

## M9.6 — Team libraries and brand kits

- **Objective:** teams keep designs consistent.
- **Scope:** brand kit per workspace: color palettes, font selections, logos, text styles; brand colors and fonts surfaced first in pickers; shared template collections with "locked" elements that template users cannot move or restyle; publishing updates to a kit.
- **Features:** CO-02 (libraries); supports TP-09.
- **Technical considerations:** write SPEC-COL-006 first; locked elements are a node-level permission flag enforced by the engine for non-owners; kits are server data referenced by documents by ID with values copied in, so documents remain portable offline.
- **Dependencies:** M6.6, M6.7.
- **Deliverables:** brand kit model and endpoints; picker integration; template locking.
- **Testing:** permission tests for locked elements through every edit path; portability test (document opens without the server).
- **Performance:** kit loads with the workspace in one request.
- **Acceptance criteria:**
  - [ ] A non-designer creating from a locked template can change only unlocked content.
  - [ ] Documents using a brand kit open correctly offline and in the CLI.
- **Complexity:** Large
