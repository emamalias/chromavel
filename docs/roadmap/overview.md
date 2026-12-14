# Roadmap Overview

The plan from empty repository to a complete platform, in twelve phases. Each phase file defines its milestones; **status is tracked only in [milestones.md](milestones.md)**.

## How the roadmap is organized

- A **phase** groups related milestones and has a goal that can be demonstrated.
- A **milestone** is a deliverable of bounded size with acceptance criteria. Every milestone lists objective, scope, features, technical considerations, dependencies, deliverables, testing, performance, acceptance criteria and complexity.
- A **specification** describes one feature inside a milestone in implementable detail ([specifications/README.md](../specifications/README.md)).
- A **task** is one checklist-sized unit of implementation ([tasks/backlog.md](../tasks/backlog.md)).

```mermaid
flowchart LR
    Phase --> Milestone --> Specification --> Task
```

No calendar dates are given. Milestones carry a relative complexity (Small, Medium, Large, Very Large; see [docs/README.md](../README.md#conventions)). Order is determined by dependencies.

## Phases

| Phase | Goal | Milestones | Release |
| --- | --- | --- | --- |
| [1 Foundation](phase-01-foundation.md) | A buildable, tested skeleton and a proven rendering approach | M1.1 – M1.6 | v0.1 |
| [2 Core engine](phase-02-core-engine.md) | An engine that models, edits, renders and saves documents headlessly | M2.1 – M2.9 | v0.1 |
| [3 Editor](phase-03-editor.md) | A usable editor on top of the engine | M3.1 – M3.14 | v0.1 (to M3.12), v0.2 |
| [4 Photo editing](phase-04-photo-editing.md) | Non-destructive photo adjustments and filters | M4.1 – M4.8 | v0.1 (M4.1, M4.2), v0.2 |
| [5 Graphics and typography](phase-05-graphics-and-typography.md) | Vector paths, rich text, effects, masks | M5.1 – M5.10 | v0.3 |
| [6 Platform, templates and assets](phase-06-templates-and-assets.md) | Accounts, cloud projects, libraries, self-hosting | M6.1 – M6.9 | v0.4 |
| [7 Import and export](phase-07-import-export.md) | Interchange with other tools | M7.1 – M7.8 | v0.5 |
| [8 Advanced editing](phase-08-advanced-editing.md) | Pixel-level tools; hardening | M8.1 – M8.9 | v1.0 |
| [9 Collaboration](phase-09-collaboration.md) | Sharing, comments, real-time editing | M9.1 – M9.6 | v1.x |
| [10 AI features](phase-10-ai-features.md) | Provider-independent AI | M10.1 – M10.5 | v1.x |
| [11 Animation and video](phase-11-animation-video.md) | Motion and video | M11.1 – M11.5 | v2.x |
| [12 Desktop and ecosystem](phase-12-desktop-and-ecosystem.md) | Plugins, desktop app, automation API | M12.1 – M12.5 | v2.x |

Phase 6 is titled more broadly than its file name: the platform backend is a prerequisite for cloud templates and assets and is planned in the same phase.

## The MVP cuts across phases

The MVP (v0.1) is Phases 1 and 2, milestones M3.1 – M3.12, and M4.1 – M4.2. See [mvp-definition.md](../product/mvp-definition.md).

```mermaid
flowchart LR
    subgraph MVP["v0.1 — MVP"]
        P1["Phase 1<br/>Foundation"] --> P2["Phase 2<br/>Core engine"] --> P3a["Phase 3<br/>M3.1 – M3.12"]
        P2 --> P4a["Phase 4<br/>M4.1 – M4.2"]
    end
    P3a --> P3b["M3.13 – M3.14"]
    P4a --> P4b["M4.3 – M4.8"]
    P3b --> V02(["v0.2"])
    P4b --> V02
```

## Phase dependencies

```mermaid
flowchart TD
    P1["1 Foundation"] --> P2["2 Core engine"]
    P2 --> P3["3 Editor"]
    P2 --> P4["4 Photo editing"]
    P3 --> P4
    P3 --> P5["5 Graphics and typography"]
    P4 --> P5
    P3 --> P6["6 Platform, templates, assets"]
    P5 --> P7["7 Import and export"]
    P4 --> P7
    P5 --> P8["8 Advanced editing"]
    P4 --> P8
    P6 --> P9["9 Collaboration"]
    P8 --> V1(["v1.0"])
    P7 --> V1
    P6 --> V1
    P6 --> P10["10 AI features"]
    P8 --> P10
    V1 --> P11["11 Animation and video"]
    P6 --> P12["12 Desktop and ecosystem"]
    V1 --> P12
```

Notes on flexibility:

- **Phase 6 is independent of Phases 4 and 5.** If cloud features become urgent, Phase 6 can start right after the MVP. The numbering reflects the recommended order for a small team: deepen the editor first, then add the platform.
- **Phases 9 to 12 can be reordered.** They depend on v1.0 and on Phase 6, not on each other, except where a milestone states otherwise.
- **Milestone-level dependencies** are listed in [milestones.md](milestones.md) and are authoritative.

## Releases

| Release | Contains | Theme |
| --- | --- | --- |
| **v0.1** | Phases 1 – 2, M3.1 – M3.12, M4.1 – M4.2 | MVP: local-first editor |
| v0.2 | M3.13 – M3.14, M4.3 – M4.8 | Photo editing, guides and snapping, multiple artboards |
| v0.3 | Phase 5 | Vector and typography |
| v0.4 | Phase 6 | Platform, templates, assets, self-hosting |
| v0.5 | Phase 7 | Interchange formats |
| **v1.0** | Phase 8 | Pixel tools, format stability, hardening |
| v1.x | Phases 9, 10 | Collaboration, AI |
| v2.x | Phases 11, 12 | Motion, ecosystem |

Versioning and compatibility rules: [release-strategy.md](../development/release-strategy.md).

## Guiding sequence

1. **Prove the risky parts first.** Phase 1 contains spikes for rendering in a worker and the WebAssembly pipeline. If they fail, the fallbacks in [open-questions.md](../architecture/open-questions.md) are cheap to adopt at that point and expensive later.
2. **Engine before editor.** Phase 2 is testable headlessly; the editor in Phase 3 is then mostly wiring and interaction design.
3. **Extend the compositor one capability at a time:** opacity (M2.4) → adjustments (M4.1) → blend modes and isolation (M4.4) → filters (M4.5) → adjustment layers (M4.7) → effects and masks (M5.7, M5.10) → raster tiles (M8.1).
4. **Formats after features.** Importers and exporters (Phase 7) map onto node kinds and properties that must already exist.
5. **Destructive tools last** among editing features, because they need the most infrastructure (tiles, pixel undo, selections) and are the least differentiating.

## Working with the roadmap

- Before starting a milestone: confirm its dependencies are `Done`, confirm or write its specifications, split it into tasks in the backlog.
- While working: update the status in [milestones.md](milestones.md).
- Before marking `Done`: verify every acceptance criterion against a running build ([development-guidelines.md](../development/development-guidelines.md#definition-of-done)).
- If scope changes: update the phase file and, when features move, [feature-inventory.md](../product/feature-inventory.md).

## Risks to the plan

| Risk | Signal | Response |
| --- | --- | --- |
| Rendering spike fails on a target browser | M1.4 criteria not met | Adopt the fallback recorded for [OQ-04](../architecture/open-questions.md#oq-04-input-latency-through-the-worker) or revisit [ADR-003](../architecture/technical-decisions.md#adr-003-wgpu-as-the-rendering-backend) before Phase 2 |
| Text takes far longer than estimated | M2.7 or M3.6 overrun | Reduce MVP text scope further (single-line and simple paragraphs) rather than delay the release |
| MVP scope creep | New P0 items proposed | New items enter as P1 unless they replace an existing P0 |
| Later phases become stale | Technologies move | Phases 9 – 12 are intentionally coarser; re-plan each when it becomes next |
