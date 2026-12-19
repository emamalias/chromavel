# CLAUDE.md

Instructions for Claude Code sessions working in this repository. Human contributors: the same rules, in full, are in [docs/development/development-guidelines.md](docs/development/development-guidelines.md).

## What this project is

**Chromavel** is an open-source visual design and photo editing platform: a Rust engine (native and WebAssembly) that owns the document, rendering and all editing logic, with a React and TypeScript interface on top, and later an optional Axum and PostgreSQL server and a Tauri desktop app.

**Current state: M1.1 (scaffold), M1.2 (CI and quality gates), M1.3 (WebAssembly pipeline and worker bootstrap), M1.4 (rendering spike), M1.5 (application shell and design system base) and M1.6 (headless CLI and golden-image harness) done; M1.4 was closed by the maintainer without the Safari and second-OS runs (T-0107), and ADR-003 is accepted on its Linux evidence; M2.1 (document model) and M2.2 (ops, transactions and history) done; M2.3 (session and bridge protocol) done: `with_children` on the container kinds (T-0130), the session skeleton with `NewDocument` (T-0134), the command registry with `InsertNode`, `DeleteNodes`, `SetProps`, `Reorder`, `Undo` and `Redo` (T-0135), `Group`, `Ungroup` and `Duplicate` (T-0136), `Select` (T-0137), the view models with `GetViewModel` and `GetNodeProps` (T-0138), the client's view-model stores (T-0139), the interaction commands (T-0140), read-only mode with `GetMemoryStats` (T-0141), `apply_remote` with `subscribe_transactions` (T-0142), the shared script natively and in WebAssembly with the fuzz test (T-0143), and the shared script and performance tests in browsers (T-0145), and the development panel `/dev/engine` with its bridge inspector (T-0144); M2.4 (compositor) done: the renderer core, scene build, rectangle producer, artboards, clipping and isolation (T-0147), export mode and `chromavel render <script.json>` (T-0148), the cache budget, invalidation and idle frames (T-0149), frame scheduling through the session and device-loss recovery (T-0150), and the golden scenes in browsers through `/dev/compositor` (T-0046); M2.5 (image nodes and asset store) done: `chromavel-imaging` and the asset stores (T-0151), host requests, jobs, `ImportImage` and live assets (T-0152), asset textures, the image producer and decode scheduling (T-0153), the job worker, the OPFS store and the image scenes in browsers (T-0154), and the import time and memory tests (T-0155); M2.6 (vector shape rendering) done: the rasterizer spike (T-0048: `vello_cpu` chosen, ADR-024; ADR-004 accepted), shape outlines and visual bounds in `chromavel-core` (T-0157), shapes rendered by `VectorProducer` through the content atlas (T-0158), settling with stale content, the per-frame texel budget and visible regions of oversized shapes (T-0159); the 30 fps criterion on the reference document waits for T-0091; M2.7 (text foundation) done: the text-stack spike (T-0050: Parley and Skrifa, ADR-010 accepted), the font registry and bundled fonts (T-0160), layout with alignment, fallback and geometry (T-0161), the typesetter with its layout cache, text bounds and the text producer (T-0162), fonts through the host with `EditText`, `RegisterFont` and `ListFonts` (T-0163), and the script goldens in browsers, cross-build check and fuzzing (T-0164); M2.8 (project file format) done: the `document.json` encoding in `chromavel_core::format` (T-0165), `chromavel-io` with the container, migrations and limits (T-0166), `LoadDocument`, `SerializeDocument` and the CLI's `validate` and `convert` (T-0167), and the version 1 fixture, the JSON Schema, the loader fuzz test and the save and load times (T-0168); M2.9 (hit testing and spatial queries) done: SPEC-ENG-005 (T-0053), point queries with scopes, tolerance, visibility, lock and clipping (T-0054), and rectangle queries with the property and performance tests (T-0170); M3.1 (viewport navigation) done: SPEC-EDT-001 completed and approved (T-0070), the session's viewport, its commands, normalized input and the `Viewport` view model (T-0171), the editor's canvas in the engine worker with its frame loop, canvas size and pasteboard (T-0172), wheel, pinch, pan-drag and touch input over the canvas (T-0173), the zoom commands, keyboard panning and the status bar's zoom control (T-0174), input latency through the worker with ADR-005 accepted (T-0023), and the golden scenes at 37% and 333% (T-0175); M3.2 (tool system and input pipeline) done: SPEC-EDT-003 approved (T-0060); the engine's tool system done: pointer, key and focus input, the gesture recognizer, the `Tool` trait and registry with temporary triggers, tool-owned interactions cancelled by Escape and cancelled pointers, the hand tool, `SetTool` and the `Tool` view model, `input` steps in scripts and the recorded input replayed natively and in WebAssembly (T-0178); the overlay pass with `Tool::overlay` done (T-0179); the canvas host forwarding raw pointer and key input, the engine's cursor, the tool rail with `H`, and remote transactions that keep an interaction's preview (SPEC-COL-001 step 8) done (T-0180), so SPEC-EDT-003 is implemented; the compositor's browser goldens through the editor's session, a lost WebGL2 context recovered, and the M1.4 spike and the compositor harness removed (T-0177); M3.3 (selection) done: SPEC-EDT-002 approved (T-0192), the selection model, `SelectAll` and the select tool with clicks, double-click into groups, select-behind and selection keys (T-0193), hover and selection outlines and the marquee (T-0194), and the Edit menu, `Tab` on the canvas, selection announcements and the browser tests (T-0195); M3.4 (transform) done: SPEC-EDT-002 completed for M3.4 with its open question 1 resolved by prototype, and `session::transform` with the selection box and `Plan::ops`, the one gesture function (T-0196); moving by drag with `Alt`-duplicate, the handles and the cursors (T-0197), resizing and rotating by handles (T-0198), nudges, the transform commands and the readout (T-0199), and the Arrange menu, arrow keys, the readout and announcements in the editor with the browser and performance tests (T-0200), so SPEC-EDT-002 is implemented; NFR-01 on the reference document waits for T-0091. M3.5 (creation tools) done: SPEC-EDT-004 approved (T-0061); the five shape tools with the tool lock (T-0201), the text tool and the import placement (T-0202), the rail's creation tools with the tool lock toggle (T-0203), and images placed by "Place image…", drop and paste with messages and a busy indicator (T-0204), so SPEC-EDT-004 is implemented; M3.6 (in-canvas text editing) done: SPEC-TYP-002 approved (T-0062), and the session's text editor with `BeginTextEdit`, `EndTextEdit`, text input events, platform keys, composition, undo bursts and its overlay (T-0207), and entering by double-click, `Enter`, placement of empty text and the text tool on text, with the editing recording and the typing time (T-0208), and the text-input proxy in the canvas host with the end-to-end, IME, accessibility and latency tests, ADR-025 accepted and OQ-23 closed (T-0209), so SPEC-TYP-002 is implemented, and the outlined wordmark and the artboard's soft shadow (T-0191); the manual IME matrix is T-0210. M3.7 (layers panel) done: SPEC-EDT-005 approved (T-0063), the virtualized tree with selection both ways, the lock and visibility buttons and renaming (T-0212), the eleven layer commands with their shortcuts, the Edit and Arrange menus, the context menu and the action announcements (T-0213), and drag and drop by pointer and keyboard with the accessibility and 5,000-row tests (T-0214), so SPEC-EDT-005 is implemented; its click and patch times with 5,000 nodes wait for T-0216 (TD-47). CI is paused at the maintainer's request until T-0215. M3.8 (properties panel) in progress: SPEC-EDT-006 approved (T-0211); the engine's parameter sets and `SetParam` (T-0217) are next.** The repository contains the documentation blueprint under `docs/`, a Cargo workspace with `chromavel-core` holding the document model of SPEC-ENG-001 (IDs, nodes, pages, paints, tree queries, bounds, validation, preserved unknown data, and the `document.json` encoding of SPEC-ENG-004 in `format`) the hit testing of SPEC-ENG-005 in `hit` (point and rectangle queries), and the ops, transactions, history and interactions of SPEC-ENG-002, with op format version 1 and the core remote apply of SPEC-COL-001, `chromavel-text` holding the font registry, the bundled-font manifest and the layout (on Parley: box modes, wrapping, alignment, face matching, fallback, substitutions, missing-glyph boxes, caret, hit and selection geometry), the `Typesetter` (layout cache, glyph outlines, `TextExtents`) of SPEC-TYP-001 (fonts and licenses in `assets/fonts/`) and the OQ-03 text-stack spike behind `text-spike`, `chromavel-io` holding the project files of SPEC-ENG-004 (`document.json` bytes with limits, migrations, the `.chromavel` container writer and reader, `LoadReport`; the JSON Schema generated by its tests, the loader fuzz test, and the version 1 fixture in `tests/fixtures/format/`), `chromavel-imaging` holding the hashing, format sniffing, probing with limits and decoding of SPEC-AST-001 (on the `image` crate), `chromavel-render` holding the compositor of SPEC-RND-001 (`Renderer`, scene build, content producers with the image and text producers, isolation, export, content cache, asset textures, invalidation and device-loss recovery; the overlay pass of SPEC-EDT-003; the `Rasterizer` trait of SPEC-VEC-001 with its `vello_cpu` adapter, and the spike's `tiny-skia` adapter and benchmark behind `raster-spike`; `wgpu`, in browsers and, headless, natively through Vulkan), `chromavel-engine` holding the bridge protocol, the `Session` (with its `Host`, command registry, history and selection; the transform math of SPEC-EDT-002 in `session::transform` and its commands; the creation target and defaults of SPEC-EDT-004 in `session::creation` and the creation tools; the initial document-changing commands, `Select`, `Undo`, `Redo` and the interaction commands, read-only mode, the view-model builder, the memory stats query, `apply_remote` and transaction observers; the attached renderer with frame requests; command scripts behind the `script` feature; the asset-store trait with the in-memory store and its conformance cases; host requests in an outbox, `jobs`, `LocalHost` and `ImportImage`; fonts loaded through the host, `EditText`, `RegisterFont` and `ListFonts`; `LoadDocument` and `SerializeDocument`) and re-exporting the renderer, the `chromavel-wasm` adapter (bridge, the editor canvas, the job worker's functions, and the frame capture of the test-hooks build) and its WebAssembly build, `chromavel-cli` (the `chromavel` binary: `render` exports an artboard of a project file or a command script to a PNG, `compare` applies the golden comparison, `validate` and `convert` check and rewrite project files; the directory asset store; the golden-image harness and its tests, with references and scene scripts in `tests/golden/`), a pnpm workspace with `packages/engine-client` (generated bridge types, `EngineClient` with its view-model stores and host requests, the bundled fonts fetched on demand, the engine worker, the job worker with the OPFS asset store), `apps/web` (the application shell of SPEC-EDT-010, in the visual design of `apps/web/DESIGN.md` with its product context in `apps/web/PRODUCT.md`: routes, start and editor screens, the canvas host with its input and the status bar's zoom control of SPEC-EDT-001, the tool rail of SPEC-EDT-003 with the creation tools and image placement of SPEC-EDT-004, the text-input proxy of SPEC-TYP-002, the layers panel of SPEC-EDT-005 in `features/layers` (with its drag and drop), the Arrange menu and the transform readout of SPEC-EDT-002, command registry and menus, message catalog, themes, error and unsupported-device screens, and the development routes `/dev/components`, `/dev/engine`, and `/dev/recovery`), `packages/ui` (design tokens and the base components on React Aria Components), Playwright tests in `apps/web/e2e/`, repository checks in `tools/`, the CI workflow in `.github/workflows/ci.yml`, `deny.toml`, and the `justfile`. The next work is in [docs/tasks/backlog.md](docs/tasks/backlog.md); the next milestone is recorded in [docs/roadmap/milestones.md](docs/roadmap/milestones.md). Update this paragraph when that changes.

## Before you do anything

Read, in this order, and do not skip steps because a task looks small:

1. [docs/README.md](docs/README.md): the map of the documentation and which file is the source of truth for what.
2. [docs/architecture/system-overview.md](docs/architecture/system-overview.md): components, repository layout, crate dependency rules.
3. The architecture document for the area you will touch ([rust-engine-architecture.md](docs/architecture/rust-engine-architecture.md), [rendering-engine.md](docs/architecture/rendering-engine.md), [data-model.md](docs/architecture/data-model.md), [frontend-architecture.md](docs/architecture/frontend-architecture.md), [image-processing.md](docs/architecture/image-processing.md), [backend-architecture.md](docs/architecture/backend-architecture.md)).
4. The milestone entry in `docs/roadmap/phase-NN-*.md` and its row in [milestones.md](docs/roadmap/milestones.md).
5. **The feature specification** in `docs/specifications/` ([index](docs/specifications/README.md)). Read all of it before modifying code for that feature.

Use [docs/glossary.md](docs/glossary.md) for terms, and the same terms in code.

## Rules

1. **Read the specification before modifying code.** If no specification exists for the feature, or its status is `Draft`, stop implementing: write or finish the specification from the [template](docs/specifications/_templates/feature-specification-template.md) first, and tell the user that it needs approval.
2. **Implement only the requested feature and its required dependencies.** No extra features, options, refactors or abstractions. If you find something else that needs doing, add it to the [backlog](docs/tasks/backlog.md) instead of doing it.
3. **Follow the standards:** [coding-standards.md](docs/development/coding-standards.md), [testing-strategy.md](docs/development/testing-strategy.md), [performance-guidelines.md](docs/development/performance-guidelines.md).
4. **Write tests and run them.** Every testing scenario in the specification (`T-1`…) maps to a test. Run the checks ([Commands](#commands)) and report the real result. Never say tests pass without having run them; if you could not run something, say so.
5. **Do not change the architecture without documenting the decision first.** Crate boundaries, the document model, the op set, the file format, the bridge protocol, the rendering approach and technology choices change only through an ADR in [technical-decisions.md](docs/architecture/technical-decisions.md), with the affected documents updated in the same change. If a specification seems wrong or impossible, stop and raise it; do not silently work around it.
6. **Never mark a feature, milestone or checklist item complete without verifying its acceptance criteria** against running code. Merged code is not verification. Tick a box only for what you observed to hold; leave the rest unticked and say what remains.
7. **Update the roadmap and checklists as you go** (see [Keeping status current](#keeping-status-current)).
8. **Respect `Proposed` decisions and open questions.** Several foundations are unproven until their spike runs ([open-questions.md](docs/architecture/open-questions.md)). Do not build on a `Proposed` ADR as if it were settled when a spike task precedes it in the backlog.
9. **Record shortcuts and gaps.** Deliberate shortcuts go in [technical-debt.md](docs/tasks/technical-debt.md) with a trigger; user-visible gaps go in [known-limitations.md](docs/tasks/known-limitations.md).
10. **Do not create empty or placeholder files**, in code or documentation. Do not duplicate content between documents; link to its home.

## Architectural invariants

These hold everywhere. A change that violates one is wrong even if it works.

- **Only the engine changes the document, and only through reversible ops** inside transactions (`Command → Transaction → Op`). The UI never holds or mutates document state; it renders view models and sends commands.
- **One implementation of everything.** Editing logic exists once, in Rust. Image adjustments and effects exist once, as GPU shaders used for both preview and export. Never add a second implementation in TypeScript or on the CPU "for now".
- **Tools and interaction logic live in the engine.** The canvas forwards pointer and key events; React does no hit testing or geometry.
- **Crate dependencies point one way.** `chromavel-core` has no I/O, GPU, clock, randomness or platform dependencies. Platform access goes through the `Host` trait.
- **Extend through registries** (tools, adjustments, effects, importers, exporters, commands), not by editing central `match` statements.
- **Ops are collaboration-ready:** they target nodes by stable ID, are deterministic, serializable and fine-grained ([SPEC-COL-001](docs/specifications/collaboration/collaboration-readiness.md)).
- **Old files always open.** Any change to persisted types follows [file format compatibility](docs/development/release-strategy.md#file-format-compatibility): additive with defaults, or a version bump with a migration and fixtures.
- **Untrusted input never panics:** files, images, fonts and bridge messages return errors.
- **Accessible and localized from the first commit:** controls built on React Aria Components, every control labeled, every user-visible string in the message catalog.
- **Baseline is WebGL2:** fragment-shader paths must exist and pass the same golden tests; WebGPU-only features are optional accelerations.
- **Licensing:** the project is MIT-licensed ([ADR-019](docs/architecture/technical-decisions.md#adr-019-mit-license-for-the-whole-project)); dependencies must be permissively licensed. Never copy or translate code from GPL, AGPL or LGPL projects (GIMP, Krita, Inkscape) or from proprietary products.

## How to implement a feature

When asked to "implement M2.2", "implement SPEC-ENG-002" or "do T-0042":

1. Locate the milestone, specification and tasks. Check dependencies are `Done` and the specification is `Approved`. If not, report what is missing and do that first if asked.
2. If the milestone has no tasks yet, break the specification's implementation checklist into tasks in the backlog.
3. Take **one checklist step at a time**. For each: write the tests named for it, implement, run the checks, tick the step.
4. When all steps are done, go through the acceptance criteria one by one, verify each against the running code (tests, the CLI, or the app), and tick only those that hold.
5. Update statuses and report: what was done, what was verified and how, what is not done, and any debt or limitation recorded.

When asked to write a specification: copy the template, fill every section with real content, list open questions honestly, set status `Draft`, add it to the [specification index](docs/specifications/README.md), and link it from the milestone.

## Commands

The task runner is `just`; recipes are in the root `justfile`. Prerequisites and the full table, including commands that later milestones add, are in [development-guidelines.md](docs/development/development-guidelines.md#commands).

| Command | Runs |
| --- | --- |
| `just setup` | Pinned Rust toolchain and targets; `pnpm install --frozen-lockfile`; `cargo-deny`; `wasm-bindgen-cli`; Playwright's browsers |
| `just dev` | `build-wasm`, then the Vite development server for `apps/web`, rebuilding the engine when Rust sources change |
| `just build` | `build-web` (which runs `build-wasm`), then `cargo build --workspace` |
| `just build-wasm` | Optimized WebAssembly engine into `packages/engine-client/wasm/`, with a Brotli size report |
| `just build-wasm-test-hooks` / `just build-web-test-hooks` | The same with the `test-hooks` feature, into `wasm-test-hooks/` / `apps/web/dist-test-hooks/`; for browser tests only |
| `just build-web` | Production build of `apps/web` into `apps/web/dist/` |
| `just check` | `fmt-check`, `build-wasm`, `lint`, `test-rust`, `test-wasm`, `test-web`, `doc-rust`, `gen-types-check`, `deps-check`, `docs-check`: run this before reporting work as done |
| `just fmt` / `just fmt-check` | rustfmt and Prettier, writing or checking |
| `just lint` | Clippy with warnings denied (also with all features, and for WebAssembly: `chromavel-wasm` and `chromavel-core`), ESLint, TypeScript type check (needs `just build-wasm` first) |
| `just test-rust` | `cargo test --workspace`, with and without `--all-features`; then `chromavel-core` in release, including the performance tests (`perf::`) and the SPEC-ENG-002 property tests at 10,000 cases; then the SPEC-TYP-001 typesetter tests in release, with the 5,000-character layout time (T-11) and the fuzz tests at 20,000 cases (T-12); then the SPEC-AST-001 decoder fuzz test in release at 20,000 cases; then the SPEC-ENG-004 loader fuzz test (T-10) at 20,000 cases and the save and load times (T-12) in release; then the SPEC-AST-001 import time and memory tests (T-10, T-11) in release; then the SPEC-EDT-003 input time per event (T-10) and the SPEC-EDT-002 marquee time (T-10) and drag time (T-28) and the SPEC-EDT-004 drawing time (T-10) and the SPEC-TYP-002 typing time (T-11) in release |
| `just test-wasm` | `chromavel-wasm` tests compiled to WebAssembly, run in Node by `wasm-bindgen-test`, without and with `test-hooks` |
| `just test-wasm-browsers` | The same in headless Chrome and Firefox (needs `chromedriver` and `geckodriver`) |
| `just size-check` | Production build sizes against the NFR-10 and NFR-11 budgets |
| `just raster-bench` | The OQ-02 rasterizer benchmark (ADR-024): speed natively and in WebAssembly, quality, Brotli size of `vello_cpu` and `tiny-skia` |
| `just text-bench` | The OQ-03 text-stack benchmark (ADR-010): layout time natively and in WebAssembly, corpus correctness, cross-build glyph hashes, Brotli size of Parley and `cosmic-text`, on the bundled fonts |
| `just test-web` | `pnpm -r test` (Vitest) |
| `just test-golden` | Golden-image tests, the renderer's and the session's GPU tests (with the SPEC-VEC-001 refinement timing in release), the CLI `render` and project-file tests, and the format fixtures against their golden images (SPEC-ENG-004 T-5), on the software adapter (needs Lavapipe); failure images in `target/golden/` |
| `just golden-update <name>` | Rewrite the named golden references; explain the change in the pull request |
| `just test-e2e` | Both web builds and the CLI, then Playwright (SPEC-EDT-010 shell tests, which include SPEC-ENG-003 T-11 and T-12 as T-18 and T-19; SPEC-ENG-003 T-3, T-4 and T-9 against the test-hooks build; the compositor's golden scenes through the editor's session, SPEC-RND-001 T-13 with SPEC-AST-001 T-5 and SPEC-TYP-001 T-6 – T-9, and a lost WebGL2 context (TD-42); the OPFS store and imports through the job worker; SPEC-EDT-001 T-7, T-8, T-10 – T-12 in `viewport.spec.ts`; SPEC-EDT-003 T-12 – T-14 in `tools.spec.ts`; SPEC-EDT-002 T-12, T-13, T-26 and T-27 in `selection.spec.ts`; SPEC-EDT-004 T-12 – T-14 in `creation.spec.ts`; SPEC-TYP-002 T-13 – T-16 in `text-editing.spec.ts`; SPEC-EDT-005 T-12 – T-17 in `layers.spec.ts`) in Chromium, Firefox and WebKit; WebKit needs Playwright's system libraries (CI installs them); `CHROMAVEL_E2E_GPU=1` adds WebGPU in Chromium on a machine with a GPU; `CHROMAVEL_E2E_SNAPSHOTS=1` compares the visual snapshots, which CI does and local runs skip (baselines come from the manual "Visual snapshot baselines" workflow) |
| `just gen-schema` | Regenerate the JSON Schema of `document.json` (SPEC-ENG-004) from the core types; `just test-rust` fails while it is stale |
| `just gen-types` / `just gen-types-check` | Regenerate the TypeScript bridge types from Rust / fail if the committed ones are stale |
| `just doc-rust` | `cargo doc --workspace --no-deps`, warnings denied |
| `just deps-check` | Crate dependency-direction rules |
| `just docs-check` | Relative links and heading anchors in `docs/`, `README.md`, `CLAUDE.md` |
| `just deny` | `cargo deny check`, `pnpm audit`, npm license policy (needs network) |
| `just sign-off-check <range>` | DCO sign-off on every commit in a range |

One test: `cargo test -p chromavel-core <name>`; `pnpm --filter web test <pattern>`.

Not available yet: `just bench`. Do not claim to have run them. `just docs-check` does not check external links; check those by hand when you add them.

## Keeping status current

| Event | Update |
| --- | --- |
| Start a milestone | `milestones.md` status; specification status |
| Finish a checklist step | Checkbox in the specification's implementation checklist |
| Verify an acceptance criterion | Checkbox in the specification and the phase file |
| Finish a milestone | `milestones.md` status, summary count and "next milestone"; specification status `Implemented`; feature rows in [feature-inventory.md](docs/product/feature-inventory.md) |
| Start or finish a task | [backlog.md](docs/tasks/backlog.md) |
| Decide something | [technical-decisions.md](docs/architecture/technical-decisions.md); close the question in [open-questions.md](docs/architecture/open-questions.md) |
| Change specified behavior | The specification and its change log |
| Change a command | This file and the guidelines |

The full table is in [Keeping documentation current](docs/development/development-guidelines.md#keeping-documentation-current).

## Identifiers

| Kind | Form | Defined in |
| --- | --- | --- |
| Feature | `ED-03` (prefixes ED, LY, PH, IM, TY, VG, TP, AS, IO, AI, CO, AV, PL) | [feature-inventory.md](docs/product/feature-inventory.md) |
| Milestone | `M3.1` | [milestones.md](docs/roadmap/milestones.md) |
| Specification | `SPEC-EDT-001` | [specifications/README.md](docs/specifications/README.md) |
| Decision | `ADR-007` | [technical-decisions.md](docs/architecture/technical-decisions.md) |
| Open question | `OQ-04` | [open-questions.md](docs/architecture/open-questions.md) |
| Task | `T-0012` | [backlog.md](docs/tasks/backlog.md) |
| Debt | `TD-03` | [technical-debt.md](docs/tasks/technical-debt.md) |
| Limitation | `KL-05` | [known-limitations.md](docs/tasks/known-limitations.md) |
| Requirement | `PR-01`, `NFR-01` | [product-requirements.md](docs/product/product-requirements.md), [non-functional-requirements.md](docs/product/non-functional-requirements.md) |

Use these IDs in commit messages, pull requests, `TODO(TD-nn)` comments and test names.

## Git

- Branches `<type>/<short-description>`; Conventional Commits with a crate, package or `docs` scope; small pull requests that reference milestone and specification.
- Commit or push only when the user asks.
