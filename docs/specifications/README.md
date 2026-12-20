# Specifications

A specification describes **one feature in implementable detail**. It is the document an implementer reads immediately before writing code, and the document a reviewer checks acceptance against.

## Rules

1. **No implementation without a specification.** If a milestone's specification is listed below as `Planned`, writing it from the [template](_templates/feature-specification-template.md) and getting it approved is the first task of that milestone.
2. **Specifications do not restate architecture.** They link to [architecture](../architecture/system-overview.md) documents and add feature-specific detail.
3. **Specifications are kept current.** If implementation reveals that the specification was wrong, the specification is corrected in the same change.
4. **A specification that changes architecture needs an ADR** in [technical-decisions.md](../architecture/technical-decisions.md).
5. **Checklists stay small.** Each implementation checklist item should be completable and verifiable in one focused session; larger items become [tasks](_templates/implementation-task-template.md) in the [backlog](../tasks/backlog.md).

## Status values

| Status | Meaning |
| --- | --- |
| `Planned` | Identified, not yet written |
| `Draft` | Written, open questions remain, not yet approved for implementation |
| `Approved` | Ready to implement |
| `Implemented` | All acceptance criteria verified; the document describes shipped behavior |
| `Superseded` | Replaced; links to the successor |

Specifications written during planning are `Draft`: they were authored before any code existed and must be reviewed against spike results (M1.3, M1.4) before being marked `Approved`.

A specification that spans several milestones may be approved for one milestone's scope at a time. Its status then names the approved scope, and the sections or checklist steps for later milestones stay `Draft` until approved.

## Identifiers and locations

| Prefix | Area | Directory |
| --- | --- | --- |
| `SPEC-ENG` | Engine core | [engine/](engine/) |
| `SPEC-RND` | Rendering | [rendering/](rendering/) |
| `SPEC-EDT` | Editor | [editor/](editor/) |
| `SPEC-IMG` | Image processing | [image-processing/](image-processing/) |
| `SPEC-TYP` | Typography | [typography/](typography/) |
| `SPEC-VEC` | Vector | [vector/](vector/) |
| `SPEC-EXP` | Export and import | [export/](export/) |
| `SPEC-AST` | Assets and templates | [assets/](assets/) |
| `SPEC-COL` | Collaboration | [collaboration/](collaboration/) |
| `SPEC-AI` | AI | [ai/](ai/) |
| `SPEC-PLT` | Platform and server | `platform/` (created with the first specification) |
| `SPEC-PLG` | Plugins | `plugins/` (created with the first specification) |
| `SPEC-ANI` | Animation and video | `animation/` (created with the first specification) |

File names are lowercase, hyphenated and descriptive (`selection-and-transform.md`), with the ID in the document header.

## Index: written specifications

| ID | Specification | Milestones | Status |
| --- | --- | --- | --- |
| SPEC-ENG-001 | [Document model](engine/document-model.md) | M2.1 | Implemented |
| SPEC-ENG-002 | [Operations and history](engine/operations-and-history.md) | M2.2 | Implemented |
| SPEC-ENG-003 | [Engine bridge](engine/engine-bridge.md) | M1.3, M2.3 | Approved: M1.3 and M2.3 scopes implemented, Safari check open (T-0096) |
| SPEC-ENG-004 | [Project file format](engine/project-file-format.md) | M2.8 | Implemented |
| SPEC-RND-001 | [Compositor](rendering/compositor.md) | M2.4 | Implemented |
| SPEC-AST-001 | [Local asset store](assets/local-asset-store.md) | M2.5 | Implemented |
| SPEC-VEC-001 | [Basic shapes](vector/basic-shapes.md) | M2.6, M3.5 | Approved |
| SPEC-TYP-001 | [Text foundation](typography/text-foundation.md) | M2.7 | Approved |
| SPEC-TYP-002 | [Text editing](typography/text-editing.md) | M3.6 | Implemented |
| SPEC-ENG-005 | [Hit testing](engine/hit-testing.md) | M2.9 | Implemented |
| SPEC-EDT-001 | [Viewport navigation](editor/viewport-navigation.md) | M3.1 | Implemented |
| SPEC-EDT-003 | [Tool system and input pipeline](editor/tool-system.md) | M3.2 | Implemented |
| SPEC-EDT-002 | [Selection and transform](editor/selection-and-transform.md) | M3.3, M3.4 | Implemented |
| SPEC-EDT-004 | [Creation tools](editor/creation-tools.md) | M3.5 | Implemented |
| SPEC-EDT-005 | [Layers panel](editor/layers-panel.md) | M3.7 | Implemented |
| SPEC-EDT-006 | [Properties panel](editor/properties-panel.md) | M3.8 | Implemented |
| SPEC-EDT-007 | [Alignment and distribution](editor/alignment-and-distribution.md) | M3.9 | Implemented |
| SPEC-EDT-008 | [Clipboard, shortcuts and context menus](editor/clipboard-shortcuts-and-context-menus.md) | M3.10 | Implemented |
| SPEC-EDT-009 | [Project lifecycle and local storage](editor/project-lifecycle.md) | M3.11 | Implemented |
| SPEC-EDT-010 | [Application shell and design system](editor/application-shell.md) | M1.5 | Implemented |
| SPEC-EDT-011 | [Rulers, grid, guides, snapping and command palette](editor/rulers-guides-snapping.md) | M3.13 | Implemented |
| SPEC-EDT-012 | [Multiple artboards and pages](editor/artboards-and-pages.md) | M3.14 | Approved |
| SPEC-EXP-001 | [Raster export](export/raster-export.md) | M3.12 | Implemented |
| SPEC-IMG-001 | [Adjustment pipeline](image-processing/adjustment-pipeline.md) | M4.1, M4.2 | Implemented |
| SPEC-COL-001 | [Collaboration readiness](collaboration/collaboration-readiness.md) | Constraint on M2.x; input to M9.1 | Approved (M2.1 and M2.2 scope); Draft (later steps) |
| SPEC-AI-001 | [AI provider abstraction](ai/provider-abstraction.md) | M10.1 | Draft |

## Index: planned specifications for the MVP

None left: every specification planned for the MVP is written and listed above.

## Planned specifications after the MVP

Listed with their milestones in [roadmap/milestones.md](../roadmap/milestones.md) (the "Specification" column). They are written when their phase becomes next, because detail written far in advance goes stale.

## Writing a specification

1. Copy the [feature specification template](_templates/feature-specification-template.md) to the right directory.
2. Read the milestone definition in the phase file and every architecture document it lists.
3. Fill in every section. A section that does not apply says "Not applicable" with a reason; sections are not deleted.
4. List open questions explicitly. A specification with unresolved questions that affect behavior stays `Draft`.
5. Add it to the index above and link it from [milestones.md](../roadmap/milestones.md).
6. Break the implementation checklist into backlog tasks where items are larger than one session.

## How specifications relate to other documents

```mermaid
flowchart LR
    Inv["Feature inventory<br/>(what, priority)"] --> Phase["Phase file<br/>(milestone, criteria)"]
    Arch["Architecture + ADRs<br/>(how the system works)"] --> Spec
    Phase --> Spec["Specification<br/>(exact behavior, interfaces)"]
    Spec --> Task["Tasks<br/>(units of work)"]
    Task --> Code["Code + tests"]
    Code -->|verified| Status["milestones.md status"]
```
