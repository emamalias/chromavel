# Feature Specification Template

Copy this file into the appropriate directory under `docs/specifications/`, rename it, and replace every instruction in *italics*. Keep all section headings. If a section does not apply, write "Not applicable" and one sentence explaining why.

Guidance on writing and approving specifications: [specifications/README.md](../README.md).

---

# SPEC-XXX-000 — *Feature name*

| | |
| --- | --- |
| **Status** | Draft |
| **Milestone** | *M0.0, linked to the phase file* |
| **Features** | *IDs from the feature inventory, for example ED-06, ED-07* |
| **Priority** | *P0 – P3, from the inventory* |
| **Owner crates and packages** | *For example `chromavel-engine`, `apps/web/src/features/layers`* |
| **Last updated** | *YYYY-MM-DD* |

## 1. Feature overview

*Two to five sentences. What the feature is, who it is for, and why it exists. State explicitly what is out of scope and where that is handled instead.*

## 2. User stories

*Short stories with an ID so tests can reference them.*

- **US-1:** As a *persona*, I want *capability* so that *benefit*.
- **US-2:** …

## 3. Functional requirements

*Numbered, testable statements of behavior. Each uses "must". Avoid implementation detail. One behavior per line.*

| ID | Requirement |
| --- | --- |
| FR-1 | *The system must …* |
| FR-2 | … |

## 4. Technical requirements

*Constraints the implementation must satisfy: performance budgets (cite NFR IDs), memory, platforms, determinism, security controls (cite security sections), accessibility.*

| ID | Requirement |
| --- | --- |
| TR-1 | … |

## 5. Architecture considerations

*How the feature fits the existing architecture. Link to the relevant architecture documents and ADRs rather than restating them. State which component owns which part, which extension points are used, and any decision this feature forces. If an architectural change is required, name the ADR that must be written.*

## 6. Data structures

*New or changed document-model types, properties and defaults. Illustrative Rust is welcome. State whether the file format changes and, if so, the migration.*

```rust
// Illustrative
```

*File-format impact: none | additive (no migration) | migration required (describe).*

## 7. API or engine interfaces

*Commands, queries, events, view-model fields, traits, or HTTP endpoints added or changed. For each command: parameters, preconditions, resulting ops, errors, undo behavior.*

| Interface | Kind | Description |
| --- | --- | --- |
| *`AlignSelection`* | *Command* | … |

*Error codes introduced:*

| Code | When |
| --- | --- |
| … | … |

## 8. UI requirements

*Where the feature appears, the controls, states (empty, loading, disabled, error), keyboard interaction, shortcuts, announcements for assistive technology, and localization notes. Describe behavior, not visual design details. If the feature has no UI, say so.*

## 9. Edge cases

*Enumerate the awkward situations and the required behavior for each. Consider: empty input, very large input, invalid input, rotated or nested nodes, locked or hidden nodes, multi-selection with mixed kinds, interruption mid-interaction, missing assets or fonts, low memory, device loss, concurrent changes.*

| Case | Expected behavior |
| --- | --- |
| … | … |

## 10. Testing scenarios

*What must be tested and at which level. Reference requirement and user-story IDs. See the testing strategy for levels.*

| ID | Level | Scenario | Covers |
| --- | --- | --- | --- |
| T-1 | *Unit / property / golden / integration / end-to-end / accessibility / performance / fuzz* | … | FR-1 |

## 11. Acceptance criteria

*The checklist that must be verified against a running build before the feature is marked complete. Each item is observable and unambiguous.*

- [ ] …
- [ ] …

## 12. Dependencies

*What must exist first, and what depends on this.*

| Kind | Item |
| --- | --- |
| Requires (milestones or specifications) | … |
| Requires (decisions or open questions) | … |
| Third-party libraries | *Name, purpose, license, WebAssembly support; must pass the dependency checklist* |
| Enables | … |

## 13. Implementation checklist

*Ordered steps, each small enough to implement and verify in one focused session, each leaving the repository in a working state. Larger steps become backlog tasks using the task template; link them here.*

- [ ] 1. …
- [ ] 2. …
- [ ] n. Update documentation: this specification's status, the milestone status, limitations and debt registers if affected.

## Open questions

*Anything undecided. A specification with open questions that affect behavior stays in Draft.*

| # | Question | Needed by | Resolution |
| --- | --- | --- | --- |
| 1 | … | … | … |

## Change log

| Date | Change |
| --- | --- |
| *YYYY-MM-DD* | Created |
