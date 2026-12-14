# Backlog

The prioritized list of concrete work. **This is the source of truth for task status.** Milestones are defined in the [roadmap](../roadmap/milestones.md); behavior is defined in [specifications](../specifications/README.md); this file only says what to do next and in what order.

## How to use this file

- Work top to bottom within the "Now" section; a task can start when everything in its "Depends on" column is `Done`.
- Task format follows the [implementation task template](../specifications/_templates/implementation-task-template.md). Small tasks are one table row; a task that needs more detail gets a full-form entry under [Task details](#task-details) or a linked issue.
- When a milestone reaches `Spec ready`, break its specification's implementation checklist into tasks here (usually one task per checklist step) before starting.
- Mark a task `Done` only when its outcome has been verified. Move finished tasks to [Done](#done) with the date.
- New task IDs continue the sequence; IDs are never reused.

**Status values:** `Not started`, `In progress`, `In review`, `Done`, `Blocked`.
**Sizes:** S (under half a day), M (about a day), L (two to three days).
**Kinds:** `decision` (owner or maintainer choice), `spike` (disposable experiment that answers a question), `spec` (write or approve a specification), `build` (implementation), `ops` (repository or CI setup).

## Now: decisions that block the first commit of code

These need the project owner. Nothing in M1.1 that adds license files or accepts contributions can finish without them.

| ID | Task | Kind | Milestone | Reference | Size | Depends on | Status |
| --- | --- | --- | --- | --- | --- | --- | --- |
| T-0001 | Choose the project license and record the ADR | decision | M1.1 | [OQ-01](../architecture/open-questions.md#oq-01-project-license) | S | — | Not started |
| T-0002 | Choose DCO or CLA for contributions and record the ADR | decision | M1.1 | [OQ-21](../architecture/open-questions.md#oq-21-contribution-agreement) | S | T-0001 | Not started |
| T-0003 | Check the name "Prismora" for trademark and package-name conflicts | decision | M1.1 | [OQ-22](../architecture/open-questions.md#oq-22-product-name-clearance) | S | — | Not started |
| T-0004 | Review the planning documentation; correct or accept the Proposed ADRs that need no spike (ADR-002, 006, 007, 008, 011, 012, 017) | decision | — | [technical-decisions.md](../architecture/technical-decisions.md) | M | — | Not started |

## Now: Phase 1 — Foundation

Milestone definitions: [phase-01-foundation.md](../roadmap/phase-01-foundation.md).

| ID | Task | Kind | Milestone | Reference | Size | Depends on | Status |
| --- | --- | --- | --- | --- | --- | --- | --- |
| T-0010 | Create the Cargo workspace with `prismora-core` (one test) and shared lint configuration; pin the toolchain | build | M1.1 | [Repository layout](../architecture/system-overview.md#repository-layout), [coding-standards.md](../development/coding-standards.md) | S | T-0004 | Not started |
| T-0011 | Create the pnpm workspace with `apps/web`, `packages/engine-client`, `packages/ui`; TypeScript, ESLint, Prettier, Vitest configuration | build | M1.1 | [frontend-architecture.md](../architecture/frontend-architecture.md) | M | T-0004 | Not started |
| T-0012 | Add the `justfile` implementing the command table; replace the "planned" notice in the guidelines and in `CLAUDE.md` with the real commands | build | M1.1 | [Commands](../development/development-guidelines.md#commands) | S | T-0010, T-0011 | Not started |
| T-0013 | Add `LICENSE`, `SECURITY.md`, `CODE_OF_CONDUCT.md`, root `CONTRIBUTING.md`, `.editorconfig`, `.gitignore` | ops | M1.1 | [contribution-guide.md](../development/contribution-guide.md) | S | T-0001, T-0002 | Not started |
| T-0014 | CI workflows: Rust (format, Clippy, test, docs), TypeScript (types, lint, test), caching, least-privilege permissions | ops | M1.2 | [CI gates](../development/testing-strategy.md#ci-gates) | M | T-0012 | Not started |
| T-0015 | `cargo deny` configuration with the license allow-list; `pnpm audit` step | ops | M1.2 | [Adding a dependency](../development/development-guidelines.md#adding-a-dependency) | S | T-0014 | Not started |
| T-0016 | Crate dependency-direction check in CI | ops | M1.2 | [Crate dependency rules](../architecture/system-overview.md#crate-dependency-rules) | S | T-0014 | Not started |
| T-0017 | Markdown link and anchor check for `docs/`, `README.md`, `CLAUDE.md` in CI | ops | M1.2 | [docs/README.md](../README.md) | S | T-0014 | Not started |
| T-0018 | Pull request template with the definition of done, including the SPEC-COL-001 review item; `CODEOWNERS`; branch protection | ops | M1.2 | [Definition of done](../development/development-guidelines.md#definition-of-done) | S | T-0014 | Not started |
| T-0019 | Verify each gate by a deliberately failing change (then revert) | ops | M1.2 | M1.2 acceptance criteria | S | T-0014 – T-0018 | Not started |
| T-0020 | `prismora-wasm` crate; WebAssembly build pipeline (`wasm-bindgen`, optimization, Brotli size report) | build | M1.3 | [SPEC-ENG-003](../specifications/engine/engine-bridge.md) | M | T-0012 | Not started |
| T-0021 | Worker bootstrap in `engine-client`: load, handshake with protocol version, request and response round trip, panic reporting | build | M1.3 | [SPEC-ENG-003](../specifications/engine/engine-bridge.md) | M | T-0020 | Not started |
| T-0022 | **Spike:** type generation for the bridge; compare candidates; record ADR | spike | M1.3 | [OQ-07](../architecture/open-questions.md#oq-07-type-generation-for-the-bridge) | M | T-0021 | Not started |
| T-0023 | **Spike:** input latency through the worker (pointer event to engine to presented frame) on the reference laptop; record result against ADR-005 | spike | M1.3 | [OQ-04](../architecture/open-questions.md#oq-04-input-latency-through-the-worker) | M | T-0021, T-0026 | Not started |
| T-0024 | WebAssembly and bundle size budgets enforced in CI, with a delta comment | ops | M1.3 | [NFR-10, NFR-11](../product/non-functional-requirements.md#loading-and-size) | S | T-0020 | Not started |
| T-0025 | `wasm-bindgen-test` job on headless Chromium and Firefox | ops | M1.3 | [testing-strategy.md](../development/testing-strategy.md) | S | T-0020 | Not started |
| T-0026 | **Spike:** `wgpu` on `OffscreenCanvas` in a worker: WebGPU and WebGL2, textured quads, an offscreen pass, readback; test Chrome, Firefox, Safari | spike | M1.4 | [ADR-003](../architecture/technical-decisions.md#adr-003-wgpu-as-the-rendering-backend), [ADR-005](../architecture/technical-decisions.md#adr-005-engine-in-a-dedicated-worker-single-threaded) | L | T-0021 | Not started |
| T-0027 | **Spike:** float render targets on WebGL2 across devices; decide the fallback rule | spike | M1.4 | [OQ-06](../architecture/open-questions.md#oq-06-float-render-targets-on-webgl2) | M | T-0026 | Not started |
| T-0028 | **Spike:** device loss and recovery; context limits; measure WebAssembly size contribution of `wgpu` | spike | M1.4 | [OQ-05](../architecture/open-questions.md#oq-05-webassembly-binary-size) | M | T-0026 | Not started |
| T-0029 | Record spike outcomes: accept, amend or replace ADR-003, ADR-005, ADR-009; update rendering architecture if needed | decision | M1.4 | [technical-decisions.md](../architecture/technical-decisions.md) | S | T-0023, T-0026 – T-0028 | Not started |
| T-0030 | Write SPEC-EDT-010 (application shell and design system) | spec | M1.5 | [specification index](../specifications/README.md) | M | T-0004 | Not started |
| T-0031 | Design tokens, themes, base components on React Aria Components in `packages/ui` | build | M1.5 | SPEC-EDT-010 | L | T-0030, T-0011 | Not started |
| T-0032 | Application shell: layout regions, canvas host element, command and menu skeleton, message catalog, error boundary | build | M1.5 | SPEC-EDT-010 | L | T-0031 | Not started |
| T-0033 | Accessibility checks (axe) in component tests; keyboard navigation of the shell | build | M1.5 | [Accessibility tests](../development/testing-strategy.md#accessibility-tests) | S | T-0032 | Not started |
| T-0034 | `prismora-cli` with a `render` subcommand using the native software adapter | build | M1.6 | [M1.6](../roadmap/phase-01-foundation.md#m16--headless-cli-and-golden-image-harness) | M | T-0026 | Not started |
| T-0035 | Golden-image harness: comparison, tolerance classes, artifact output, update command; calibrate tolerances and fix them in the testing strategy | build | M1.6 | [Golden image tests](../development/testing-strategy.md#golden-image-tests) | M | T-0034 | Not started |
| T-0036 | Golden tests in CI with a pinned software adapter | ops | M1.6 | [CI gates](../development/testing-strategy.md#ci-gates) | S | T-0035 | Not started |

## Next: Phase 2 — Core engine

Milestone definitions: [phase-02-core-engine.md](../roadmap/phase-02-core-engine.md). Each "implement" row is expanded into one task per checklist step when the milestone starts.

| ID | Task | Kind | Milestone | Reference | Size | Depends on | Status |
| --- | --- | --- | --- | --- | --- | --- | --- |
| T-0040 | Review SPEC-ENG-001 and SPEC-ENG-002 against spike results and SPEC-COL-001; mark Approved | spec | M2.1, M2.2 | [SPEC-ENG-001](../specifications/engine/document-model.md), [SPEC-ENG-002](../specifications/engine/operations-and-history.md) | S | T-0029 | Not started |
| T-0041 | Implement SPEC-ENG-001 (document model), checklist steps 1 – end | build | M2.1 | SPEC-ENG-001 §13 | L (split) | T-0040 | Not started |
| T-0042 | Implement SPEC-ENG-002 (ops, transactions, history), including the property-test generators | build | M2.2 | SPEC-ENG-002 §13 | L (split) | T-0041 | Not started |
| T-0043 | Collaboration-readiness harness: `apply_remote`, two-replica simulation, determinism test native versus WebAssembly | build | M2.2 | [SPEC-COL-001](../specifications/collaboration/collaboration-readiness.md) §13 steps 2 – 5 | M | T-0042 | Not started |
| T-0044 | Approve SPEC-ENG-003; implement session, command dispatch, view models, generated types | build | M2.3 | [SPEC-ENG-003](../specifications/engine/engine-bridge.md) §13 | L (split) | T-0042, T-0022 | Not started |
| T-0045 | Approve SPEC-RND-001; implement the compositor | build | M2.4 | [SPEC-RND-001](../specifications/rendering/compositor.md) §13 | L (split) | T-0029, T-0041, T-0035 | Not started |
| T-0046 | Cross-backend golden subset in CI (WebGPU and WebGL2 in browsers) | ops | M2.4 | [testing-strategy.md](../development/testing-strategy.md#golden-image-tests) | M | T-0045 | Not started |
| T-0047 | Approve SPEC-AST-001; implement image decode, asset store, image nodes | build | M2.5 | [SPEC-AST-001](../specifications/assets/local-asset-store.md) §13 | L (split) | T-0045, T-0044 | Not started |
| T-0048 | **Spike:** vector rasterizer candidates behind the `Rasterizer` trait; quality, speed, size; record ADR | spike | M2.6 | [OQ-02](../architecture/open-questions.md#oq-02-vector-rasterizer) | M | T-0045 | Not started |
| T-0049 | Approve SPEC-VEC-001; implement shape rendering | build | M2.6 | [SPEC-VEC-001](../specifications/vector/basic-shapes.md) §13 | L (split) | T-0048 | Not started |
| T-0050 | **Spike:** text stack (shaping, layout, rasterization, WebAssembly size, bidirectional text); record ADR | spike | M2.7 | [OQ-03](../architecture/open-questions.md#oq-03-text-stack) | M | T-0048 | Not started |
| T-0051 | Approve SPEC-TYP-001; implement text layout and rendering; confirm bundled fonts and licenses | build | M2.7 | [SPEC-TYP-001](../specifications/typography/text-foundation.md) §13 | L (split) | T-0050 | Not started |
| T-0052 | Approve SPEC-ENG-004; implement the container, migrations, limits, fixtures, fuzz target | build | M2.8 | [SPEC-ENG-004](../specifications/engine/project-file-format.md) §13 | L (split) | T-0047, T-0051 | Not started |
| T-0053 | Write SPEC-ENG-005 (hit testing) | spec | M2.9 | [specification index](../specifications/README.md) | S | T-0041 | Not started |
| T-0054 | Implement hit testing and rectangle queries | build | M2.9 | SPEC-ENG-005 | M | T-0053, T-0049, T-0051 | Not started |

## Later in the MVP: Phases 3 and 4

Milestone definitions: [phase-03-editor.md](../roadmap/phase-03-editor.md), [phase-04-photo-editing.md](../roadmap/phase-04-photo-editing.md). Specification-writing tasks are listed early on purpose: they can be done in parallel with Phase 2 implementation and must be finished before their milestone starts.

| ID | Task | Kind | Milestone | Reference | Size | Depends on | Status |
| --- | --- | --- | --- | --- | --- | --- | --- |
| T-0060 | Write SPEC-EDT-003 (tool system and input pipeline), including the text-input and IME approach | spec | M3.2 | [OQ-23](../architecture/open-questions.md#oq-23-text-input-and-ime-proxy) | M | T-0023 | Not started |
| T-0061 | Write SPEC-EDT-004 (creation tools) | spec | M3.5 | [specification index](../specifications/README.md) | S | T-0060 | Not started |
| T-0062 | Write SPEC-TYP-002 (text editing); includes an IME prototype across browsers | spec | M3.6 | [OQ-23](../architecture/open-questions.md#oq-23-text-input-and-ime-proxy) | L | T-0060, T-0051 | Not started |
| T-0063 | Write SPEC-EDT-005 (layers panel) and SPEC-EDT-006 (properties panel) | spec | M3.7, M3.8 | [specification index](../specifications/README.md) | M | T-0044 | Not started |
| T-0064 | Write SPEC-EDT-007 (alignment and distribution) and SPEC-EDT-008 (clipboard, shortcuts, context menus) | spec | M3.9, M3.10 | [specification index](../specifications/README.md) | M | T-0060 | Not started |
| T-0065 | Write SPEC-EDT-009 (project lifecycle and local storage); measure browser storage behavior | spec | M3.11 | [OQ-17](../architecture/open-questions.md#oq-17-browser-storage-limits) | M | T-0052 | Not started |
| T-0070 | Approve and implement SPEC-EDT-001 (viewport navigation) | build | M3.1 | [SPEC-EDT-001](../specifications/editor/viewport-navigation.md) §13 | L (split) | T-0045, T-0044 | Not started |
| T-0071 | Implement the tool system and input pipeline | build | M3.2 | SPEC-EDT-003 | L (split) | T-0060, T-0070, T-0054 | Not started |
| T-0072 | Approve and implement SPEC-EDT-002, selection part (steps 1 – 6) | build | M3.3 | [SPEC-EDT-002](../specifications/editor/selection-and-transform.md) §13 | L (split) | T-0071 | Not started |
| T-0073 | Implement SPEC-EDT-002, transform part (steps 7 – 16); resolve its open question 1 by prototype | build | M3.4 | [SPEC-EDT-002](../specifications/editor/selection-and-transform.md) §13 | L (split) | T-0072 | Not started |
| T-0074 | Implement creation tools | build | M3.5 | SPEC-EDT-004, [SPEC-VEC-001](../specifications/vector/basic-shapes.md) | L (split) | T-0061, T-0073 | Not started |
| T-0075 | Implement in-canvas text editing | build | M3.6 | SPEC-TYP-002 | L (split) | T-0062, T-0074 | Not started |
| T-0076 | Implement the layers panel | build | M3.7 | SPEC-EDT-005 | L (split) | T-0063, T-0072 | Not started |
| T-0077 | Implement the properties panel (schema-driven) | build | M3.8 | SPEC-EDT-006 | L (split) | T-0063, T-0073 | Not started |
| T-0078 | Implement alignment and distribution | build | M3.9 | SPEC-EDT-007 | M | T-0064, T-0073 | Not started |
| T-0079 | Implement clipboard, shortcuts and context menus | build | M3.10 | SPEC-EDT-008 | L (split) | T-0064, T-0076 | Not started |
| T-0080 | Implement project lifecycle: dashboard, autosave, open and save, recovery, storage warnings | build | M3.11 | SPEC-EDT-009 | L (split) | T-0065, T-0052 | Not started |
| T-0081 | Approve and implement SPEC-EXP-001 (PNG and JPEG export) | build | M3.12 | [SPEC-EXP-001](../specifications/export/raster-export.md) §13 | L (split) | T-0045, T-0049, T-0051 | Not started |
| T-0082 | Approve SPEC-IMG-001; implement the adjustment pipeline (steps 1 – 9) | build | M4.1 | [SPEC-IMG-001](../specifications/image-processing/adjustment-pipeline.md) §13 | L (split) | T-0047, T-0027 | Not started |
| T-0083 | Implement the six basic adjustments (steps 10 – 15); tune and freeze the formulas | build | M4.2 | [SPEC-IMG-001](../specifications/image-processing/adjustment-pipeline.md) §13 | L (split) | T-0082, T-0077 | Not started |
| T-0090 | End-to-end tests for the MVP journeys on three browser engines, with keyboard-only variants | build | v0.1 | [user-journeys.md](../product/user-journeys.md), [mvp-definition.md](../product/mvp-definition.md#exit-criteria) | L | T-0080, T-0081, T-0083 | Not started |
| T-0091 | Performance verification on reference hardware for every MVP NFR; record results | build | v0.1 | [performance-guidelines.md](../development/performance-guidelines.md#standard-scenarios) | M | T-0090 | Not started |
| T-0092 | MVP release checklist | ops | v0.1 | [release-strategy.md](../development/release-strategy.md#checklist-for-a-release) | M | T-0090, T-0091 | Not started |

## After the MVP

Not broken into tasks yet. When v0.1 ships, the next items are, in order: M3.13 and M3.14, then M4.3 – M4.8 (release v0.2). Their planned specifications are listed in the [specification index](../specifications/README.md#planned-specifications-after-the-mvp). Decisions with long lead times that can be investigated early by anyone interested:

| Question | Needed by |
| --- | --- |
| [OQ-12](../architecture/open-questions.md#oq-12-boolean-path-operations) Boolean path operations library | M5.3 |
| [OQ-13](../architecture/open-questions.md#oq-13-pdf-library) PDF library | M7.3 |
| [OQ-08](../architecture/open-questions.md#oq-08-large-image-strategy) Large image strategy | M8.1 |
| [OQ-10](../architecture/open-questions.md#oq-10-collaboration-model) Collaboration model | M9.1 |
| [OQ-11](../architecture/open-questions.md#oq-11-plugin-runtime) Plugin runtime | M12.2 |

## Task details

### T-0026 — Spike: wgpu on OffscreenCanvas in a worker

| | |
| --- | --- |
| **Milestone** | [M1.4](../roadmap/phase-01-foundation.md#m14--rendering-spike) |
| **Specification** | Validates [ADR-003](../architecture/technical-decisions.md#adr-003-wgpu-as-the-rendering-backend) and [ADR-005](../architecture/technical-decisions.md#adr-005-engine-in-a-dedicated-worker-single-threaded); informs [SPEC-RND-001](../specifications/rendering/compositor.md) |
| **Size** | L |
| **Depends on** | T-0021 |
| **Status** | Not started |

**Goal.** Know, with measurements, whether the proposed rendering foundation works in every target browser, before any feature depends on it.

**Steps.**

1. Transfer an `OffscreenCanvas` to the engine worker and create a `wgpu` surface on it, selecting WebGPU when available and WebGL2 otherwise, with a manual override for testing.
2. Draw 1,000 textured, transformed, alpha-blended quads; render a group through an offscreen target and composite it with opacity.
3. Read pixels back from an offscreen target and compare with a native run of the same scene.
4. Handle resize and device-pixel-ratio changes.
5. Run on current Chrome, Firefox and Safari (macOS, and iOS if available) and on the reference laptop class; record backend, limits, frame times and any failure.
6. Record the WebAssembly size with and without the renderer.

**Outcome to verify.** A table of results per browser and backend in the pull request; a recommendation to accept, amend or replace ADR-003 and ADR-005. The spike code is disposable and is not the start of `prismora-render`.

**If it fails.** The fallbacks named in ADR-003 and ADR-005 (engine on the main thread; a different backend strategy) are evaluated in the same task, and the architecture documents are updated before M2.4 starts.

### T-0004 — Review the planning documentation

| | |
| --- | --- |
| **Milestone** | — |
| **Specification** | All of `docs/` |
| **Size** | M |
| **Depends on** | — |
| **Status** | Not started |

**Goal.** The project owner has read and corrected the blueprint, so that later work follows the owner's intent rather than the planner's assumptions.

**Steps.**

1. Read [vision.md](../product/vision.md), [mvp-definition.md](../product/mvp-definition.md) and [roadmap/overview.md](../roadmap/overview.md); adjust scope and order if they do not match intent.
2. Read [technical-decisions.md](../architecture/technical-decisions.md); mark agreed decisions `Accepted`; comment on any that should change.
3. Read [open-questions.md](../architecture/open-questions.md); add anything missing; assign owners.
4. Confirm the priorities in [feature-inventory.md](../product/feature-inventory.md).

**Outcome to verify.** ADR statuses updated; any change of scope reflected in the inventory and milestones.

## Done

| ID | Task | Completed |
| --- | --- | --- |
| T-0000 | Planning documentation: product, architecture, roadmap, first specifications, development guides, this backlog | 2026-12-15 |
