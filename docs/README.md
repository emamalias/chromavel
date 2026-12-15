# Chromavel Documentation

Chromavel is an open-source visual design and photo editing platform with a Rust core engine that runs natively and in the browser through WebAssembly.

This directory is the project's long-term development blueprint. It is written so that a contributor (human or AI agent) can pick up **one feature at a time** and know its requirements, architecture, dependencies and expected behavior without redesigning the project.

**Current project state:** the repository scaffold ([M1.1](roadmap/phase-01-foundation.md#m11--repository-and-workspace-scaffold)), CI ([M1.2](roadmap/phase-01-foundation.md#m12--continuous-integration-and-quality-gates)) the WebAssembly pipeline ([M1.3](roadmap/phase-01-foundation.md#m13--webassembly-pipeline-and-worker-bootstrap)), the rendering spike ([M1.4](roadmap/phase-01-foundation.md#m14--rendering-spike)), the application shell ([M1.5](roadmap/phase-01-foundation.md#m15--application-shell-and-design-system-base)) and the headless CLI with the golden-image harness ([M1.6](roadmap/phase-01-foundation.md#m16--headless-cli-and-golden-image-harness)) are done, and so is the document model ([M2.1](roadmap/phase-02-core-engine.md#m21--document-model)). No editing features yet; see the [backlog](tasks/backlog.md).

## Sources of truth

Each kind of information lives in exactly one place. Other documents link to it instead of repeating it.

| Question | Source of truth |
| --- | --- |
| What features exist, their priority and target release? | [product/feature-inventory.md](product/feature-inventory.md) |
| What is in the MVP? | [product/mvp-definition.md](product/mvp-definition.md) |
| What is the status of each milestone? | [roadmap/milestones.md](roadmap/milestones.md) |
| What does a milestone contain? | The phase file in [roadmap/](roadmap/overview.md) |
| How exactly should a feature behave? | Its specification in [specifications/](specifications/README.md) |
| Why was a technology or design chosen? | [architecture/technical-decisions.md](architecture/technical-decisions.md) |
| What is still undecided? | [architecture/open-questions.md](architecture/open-questions.md) |
| What should be worked on next? | [tasks/backlog.md](tasks/backlog.md) |
| What do terms like "node", "op" or "artboard" mean? | [glossary.md](glossary.md) |

## Map

### Product

| Document | Purpose |
| --- | --- |
| [vision.md](product/vision.md) | Why Chromavel exists, who it is for, positioning and principles |
| [product-requirements.md](product/product-requirements.md) | Goals, scope, release definitions, product-level requirements |
| [feature-inventory.md](product/feature-inventory.md) | Every feature with ID, priority, release and milestone |
| [mvp-definition.md](product/mvp-definition.md) | Exact scope and exit criteria of the first release |
| [competitive-analysis.md](product/competitive-analysis.md) | Canva, Photopea, GIMP, Krita, Figma, Inkscape, Affinity Photo; libraries; licensing |
| [user-personas.md](product/user-personas.md) | Target users |
| [user-journeys.md](product/user-journeys.md) | End-to-end flows the product must support |
| [non-functional-requirements.md](product/non-functional-requirements.md) | Performance, memory, compatibility, accessibility, reliability targets |

### Architecture

| Document | Purpose |
| --- | --- |
| [system-overview.md](architecture/system-overview.md) | Components, boundaries, repository layout, data flow |
| [technical-decisions.md](architecture/technical-decisions.md) | Architecture decision records (ADRs) |
| [open-questions.md](architecture/open-questions.md) | Unresolved decisions and planned investigations |
| [rust-engine-architecture.md](architecture/rust-engine-architecture.md) | Crates, session, commands, ops, history, tools |
| [rendering-engine.md](architecture/rendering-engine.md) | GPU compositor, caches, vector and text rasterization |
| [image-processing.md](architecture/image-processing.md) | Adjustment pipeline, filters, codecs, raster editing |
| [data-model.md](architecture/data-model.md) | Document model, project file format, server schema |
| [frontend-architecture.md](architecture/frontend-architecture.md) | React application, engine client, state, UI system |
| [backend-architecture.md](architecture/backend-architecture.md) | Server, storage, jobs, deployment topologies |
| [api-design.md](architecture/api-design.md) | HTTP and WebSocket API conventions and resources |
| [plugin-architecture.md](architecture/plugin-architecture.md) | Extension points and sandboxed plugins |
| [security.md](architecture/security.md) | Threat model and controls |

### Roadmap

| Document | Purpose |
| --- | --- |
| [overview.md](roadmap/overview.md) | Phases, releases, dependency graph |
| [milestones.md](roadmap/milestones.md) | Status tracker for every milestone |
| `phase-01` … `phase-12` | Milestone definitions per phase, linked from the overview |

### Specifications, development and tasks

| Document | Purpose |
| --- | --- |
| [specifications/README.md](specifications/README.md) | Index of feature specifications and their status |
| [Feature specification template](specifications/_templates/feature-specification-template.md) | Template for every new feature spec |
| [Implementation task template](specifications/_templates/implementation-task-template.md) | Template for a single implementation task |
| [development-guidelines.md](development/development-guidelines.md) | The spec → task → implement → verify workflow |
| [coding-standards.md](development/coding-standards.md) | Rust, TypeScript, CSS and shader conventions |
| [testing-strategy.md](development/testing-strategy.md) | Test levels, golden images, CI gates |
| [performance-guidelines.md](development/performance-guidelines.md) | Budgets and how to keep them |
| [contribution-guide.md](development/contribution-guide.md) | How to contribute |
| [release-strategy.md](development/release-strategy.md) | Versioning, channels, file-format compatibility |
| [backlog.md](tasks/backlog.md) | Ordered list of next tasks |
| [technical-debt.md](tasks/technical-debt.md) | Deliberate shortcuts and their payoff plan |
| [known-limitations.md](tasks/known-limitations.md) | Limits users and developers should expect |

## Conventions

- **Priorities:** `P0` required for the MVP · `P1` core to the product promise · `P2` valuable, scheduled after core · `P3` exploratory. Priority expresses importance; implementation order follows roadmap dependencies.
- **Identifiers:** features `ED-03`, milestones `M3.1`, specifications `SPEC-EDT-001`, decisions `ADR-007`, open questions `OQ-04`, tasks `T-0012`, debt `TD-03`, limitations `KL-05`.
- **Complexity:** Small (days), Medium (about one to two weeks), Large (several weeks), Very Large (more than a month, must be split into tasks before starting). These are relative sizes for one focused contributor, not commitments.
- **Links:** always relative Markdown links.
- **Diagrams:** Mermaid, rendered natively by GitHub.
- **Changing these documents:** see [development-guidelines.md](development/development-guidelines.md#keeping-documentation-current).
