# Technical Debt

A register of **deliberate shortcuts**: places where the design is knowingly simpler than the eventual need, with the condition under which each must be revisited. Recording them is what makes "simple first" safe.

This is not a bug list (bugs are issues) and not a list of things users cannot do (that is [known-limitations.md](known-limitations.md)). Undecided choices live in [open-questions.md](../architecture/open-questions.md).

## Rules

- Every shortcut taken during implementation gets an entry here in the same pull request, and a `TODO(TD-nn)` comment at the place in the code.
- Each entry states a **trigger**: a measurable condition or a milestone. When the trigger is met, a task is added to the [backlog](backlog.md).
- An entry is closed by the change that removes the shortcut; closed entries move to [Resolved](#resolved) and keep their ID.
- Debt without a trigger is not accepted: either it matters at some point, or it is not debt.
- The register is reviewed at the end of every phase.

**Status values:** `Planned` (the shortcut is part of the design but the code does not exist yet), `Open` (present in the code), `Scheduled` (a backlog task exists), `Resolved`.

## Register

Entries marked `Planned` are design-level shortcuts already built into the architecture and specifications; entries marked `Open` are present in the code.

| ID | Shortcut | Area | Introduced | Trigger to revisit | Status |
| --- | --- | --- | --- | --- | --- |
| TD-01 | History kept in memory only; lost on reload | Engine | M2.2 | Version history (M9.4) or user demand for persistent undo | Planned |
| TD-02 | Children stored as ordered arrays; ops address a position by parent ID and index | Document model | M2.1 | Collaboration model decision (M9.1) | Open |
| TD-03 | `document.json` is one JSON text, parsed and written whole | File format | M2.8 | Load or save of a real document exceeds 500 ms, or documents exceed about 20,000 nodes | Planned |
| TD-04 | Autosave rewrites the whole project container | Storage | M3.11 | Autosave of the reference document exceeds 1 s, or raster layers arrive (M8.1) | Planned |
| TD-05 | No spatial index: scene update, culling, hit testing and snapping candidates scan the page | Engine, rendering | M2.4, M2.9 | Large-document target (NFR-07, v0.2) not met, or snapping (M3.13) exceeds its budget | Planned |
| TD-06 | One cached texture per text node; no glyph atlas | Rendering | M2.7 | Documents with hundreds of small text nodes exceed the texture budget or frame budget | Planned |
| TD-07 | Export clones the whole document as its snapshot | Export | M3.12 | Raster layers (M8.1) make documents large in memory | Planned |
| TD-08 | Single-threaded engine; long work is sliced or sent to job workers | Engine | M1.3 | A measured need that slicing cannot meet, and cross-origin isolation being acceptable for deployments | Planned |
| TD-09 | Images limited to 8,192 px on the longest side; larger images downscaled on import | Imaging | M2.5 | Tiled images (M8.1, NFR-33) | Planned |
| TD-10 | Images are hit-tested by bounding box, ignoring transparent pixels | Editor | M2.9 | v0.2, with user feedback | Planned |
| TD-11 | sRGB only; embedded profiles ignored; no wide-gamut or CMYK | Color | M2.5 | Color management decision ([OQ-09](../architecture/open-questions.md#oq-09-color-management-beyond-srgb)), before print-oriented export (M7.3) | Planned |
| TD-12 | Vector and text content rasterized on the CPU | Rendering | M2.6 | Rasterization dominates frame time in measured scenarios; revisit GPU rasterization behind the `Rasterizer` trait | Planned |
| TD-13 | View models are sent whole when they change, not as diffs | Bridge | M2.3 | Layer-tree updates exceed 1 ms for the large document | Planned |
| TD-14 | Fonts: bundled set plus user-supplied files; no catalog, no subsetting, no embedding in project files | Typography | M2.7 | Font management (M5.5); [OQ-15](../architecture/open-questions.md#oq-15-font-embedding-in-project-files), [OQ-16](../architecture/open-questions.md#oq-16-font-catalog-hosting) | Planned |
| TD-15 | Resizing a group scales children directly; no layout constraints | Editor | M3.4 | [OQ-24](../architecture/open-questions.md#oq-24-layout-constraints-for-resize); templates that must adapt to sizes (M6.6) | Planned |
| TD-16 | Local storage only; no sync, no conflict handling between tabs beyond a single-writer lock | Storage | M3.11 | Server sync (M6.3) | Planned |
| TD-17 | Golden references generated on one software adapter; hardware GPUs checked with a looser tolerance and manual runs | Testing | M1.6 | A rendering bug that the tolerance hid, or affordable GPU runners in CI | Planned |
| TD-18 | Performance timing on shared CI machines is noisy; GPU performance verified manually per milestone | Testing | M1.6 | Dedicated benchmark hardware becomes available | Planned |
| TD-19 | Adjustment chains compile a shader per distinct sequence of adjustment IDs | Rendering | M4.1 | Shader-compilation stalls measured when many adjustment types exist (M4.5 onward) | Planned |
| TD-20 | Blur and other neighborhood filters will use fragment-shader passes only (no compute) | Rendering | M4.5 | Large-radius filters miss the latency target on WebGPU devices; add an optional compute path with the same golden tests | Planned |
| TD-21 | ESLint held at 9 (deprecated) because `eslint-plugin-jsx-a11y` 6.10 supports ESLint only up to 9 | Tooling | M1.1 | `eslint-plugin-jsx-a11y` releases ESLint 10 support | Open |
| TD-22 | TypeScript held at 6.0 because `typescript-eslint` 8 supports TypeScript below 6.1 only; TypeScript 7 (native compiler) not adopted | Tooling | M1.1 | `typescript-eslint` releases support for TypeScript 7 | Open |
| TD-25 | The engine worker wraps the editor canvas's `getContext` so that `wgpu` gets the first context again when a lost WebGL2 context is restored (`shareContexts` in `packages/engine-client/src/engine-worker.ts`): Firefox throws on a second call in a worker ([spike report](../architecture/technical-decisions.md#spike-report-m14-2026-12-15), finding 2); moved from the spike worker by T-0177 | Rendering | M1.4 | The renderer keeps one context per canvas, or Firefox returns the existing context | Open |
| TD-26 | `packages/ui/src/components/Toast.tsx` uses React Aria Components' toast, which 1.23 exports only as `UNSTABLE_Toast`, `UNSTABLE_ToastRegion` and `UNSTABLE_ToastQueue`; its API may change in a minor release | Frontend | M1.5 | React Aria Components marks the toast stable, or an upgrade changes its API | Open |
| TD-27 | The "Next region" and "Previous region" menu commands (`apps/web/src/commands/regions.ts`) start React Aria's landmark navigation by sending it an F6 key event, after waiting up to 30 frames for the menu to close and return focus, because React Aria 3.54 offers the function for it only as `UNSTABLE_createLandmarkController`, which its exports leave out | Frontend | M1.5 | React Aria exports a stable landmark controller, or an upgrade changes how its F6 handler reads events | Open |
| TD-28 | SPEC-EDT-010 T-11 skips the editor and the recovery dialog in Firefox (`apps/web/e2e/a11y.spec.ts`): a full axe-core 4.14 run there crashes the content process of Playwright 1.65's Firefox, though no single rule does and the same states pass in Chromium and WebKit. Firefox runs axe on every other screen; SPEC-EDT-002 T-27 (`apps/web/e2e/selection.spec.ts`) likewise skips its axe run with the Arrange menu open in Firefox | Testing | M1.5 | A Playwright or axe-core upgrade; retry by removing the skips | Open |
| TD-29 | Without a GPU, as on CI's runners, Firefox has neither WebGPU nor WebGL2, so the application-shell browser tests define an empty `navigator.gpu` in such a browser (`apps/web/e2e/fixtures.ts`) to get past the unsupported-device check. Since the editor draws (M3.1, T-0172), the engine's worker there reports `gpu.unavailable` and the canvas stays empty; tests that look at its pixels are skipped in such a browser | Testing | M1.5 | The editor's rendering needs checking in Firefox on CI: a GPU runner, or Firefox's software WebGL | Open |
| TD-31 | The node and page maps of `Document` use an unkeyed hasher (`IdHasher` in `crates/chromavel-core/src/document.rs`), chosen for speed and determinism. IDs read from a crafted file could be chosen to collide and slow lookups; the fixed-key SipHash it replaced had the same exposure | Document model | M2.1 | File loading (M2.8): its fuzz target or a crafted-collision test shows load or query time growing faster than linearly; then key the hasher per document from the host's random source | Open |
| TD-32 | FR-10's "net effect is no change" is detected from the merged change set (`History::commit` in `crates/chromavel-core/src/history.rs`). A transaction that changes a property and changes it back, or moves a node and moves it back, has a non-empty change set and is recorded as an undo step that does nothing; so is an interaction whose last preview returns to the state at begin (`Interaction::commit`) | Engine | M2.2 | A command found to build such transactions, or a user report of an undo step that changes nothing; then compare the touched nodes before and after on commit | Open |
| TD-33 | The view-model builder (`crates/chromavel-engine/src/session/view_models.rs`) rebuilds every layer row, the selection bounds and the document information after each change and diffs them against what it last sent, instead of deriving the patch from the transaction's `ChangeSet`: the patches are as specified, but each command costs time linear in the document's node count | Engine | M2.3 | The performance tests of SPEC-ENG-003 T-9 or a profile of a large document show the builder above a few milliseconds per command (NFR-04); then patch only the nodes and parents named in the change set | Open |
| TD-36 | Targets larger than the device's maximum texture dimension fail with `render.target_too_large` instead of being rendered in tiles (SPEC-RND-001 TR-7); screen targets are clamped to the limit (`crates/chromavel-render/src/renderer.rs`) | Rendering | M2.4 | M3.12: export of large artboards needs tiling | Open |
| TD-38 | One job worker performs every host request in arrival order, so a decode waits behind a long import (`packages/engine-client/src/jobs/serve.ts`) | Assets | M2.5 | T-0091 or M3.5: a measured import or decode delay; run jobs in a small pool of workers | Open |
| TD-39 | The OQ-02 spike's `tiny-skia` adapter and the rasterizer benchmark (`raster-spike` feature, `examples/raster_bench*`, `examples/raster_size_*`, `just raster-bench`) stay in `chromavel-render`, outside every build | Rendering | M2.6 | M5.2 (paths) or a `vello_cpu` upgrade: run the benchmark again, then remove the `tiny-skia` adapter or replace it with the next candidate (`vello_hybrid`) | Open |
| TD-43 | On CI, SPEC-EDT-001 T-10 holds only the engine's input-to-frame p95 to 50 ms, without the display refresh that NFR-02 adds: the shared runners render in software on few cores and measured 50–52 ms on `main` as well (2026-12-17), while developer machines measure about 40 ms. The full NFR-02 check runs locally (`apps/web/e2e/viewport.spec.ts`) | Tests | T-0190 | A CI runner with a GPU, or the reference-device runs of T-0091 | Open |
| TD-41 | Parley 0.14's debug assertions and overflow checks are off in development builds (`[profile.dev.package.parley]` in `Cargo.toml`): an assertion that a line ending in a hard break ends in a newline cluster fails when a combining mark follows the newline, and a word-separator count underflows on damaged font metrics (both found by SPEC-TYP-001 T-12). Release builds take the same paths without the checks and do not panic | Text | M2.7 | A Parley upgrade: run the T-12 fuzz with the checks on again, and remove the override when it passes | Open |
| TD-40 | The OQ-03 spike's candidates and benchmark (`text-spike` feature with `cosmic-text`, `crates/chromavel-text/src/spike/`, `examples/text_bench*`, `examples/text_size_*`, `just text-bench`) stay in `chromavel-text`, outside every build | Text | M2.7 | A Parley or Skrifa upgrade, or M5.5 (style runs): run the benchmark again, then remove the spike with `cosmic-text` | Open |

## Notes on selected entries

### TD-02 — Ordered child arrays

Arrays are the simplest correct structure for a single user and make z-order obvious in the file. Concurrent reordering by two users is where they fall short. The op set is written so that positions are re-resolvable ([SPEC-COL-001](../specifications/collaboration/collaboration-readiness.md), FR-2 and FR-8), which keeps the later choice open: keep arrays under a server-ordered model, or migrate to position keys under a CRDT. The migration, if needed, is a file-format version bump with a mechanical migration. Decision: [OQ-18](../architecture/open-questions.md#oq-18-child-ordering-representation).

### TD-03 — Whole-document JSON

JSON was chosen for inspectability and recoverability ([ADR-008](../architecture/technical-decisions.md#adr-008-project-file-is-a-zip-container-with-json-and-content-addressed-assets)). Pixels and fonts are not in it, so it stays small for design documents. The risk is documents with tens of thousands of nodes or long text. Options when triggered, in order of preference: streaming serialization off the engine thread; splitting pages into separate entries in the container; a binary encoding of the same model. M2.8 adds a benchmark at 1,000, 10,000 and 50,000 nodes so the curve is known early.

### TD-05 — No spatial index

A linear scan over a few hundred nodes costs microseconds and has no invalidation bugs. The engine's query functions (`nodes_in_rect`, `hit_test`) are written against an interface so that an index (a bounding-volume hierarchy or a grid per page) can be added behind them without touching callers. M2.9 adds the benchmark that defines the trigger.

### TD-06 — Per-node text textures

Simple, and correct for effects and transforms. It wastes memory when a design has many small labels, and re-rasterizes a whole node for a one-character edit. A glyph atlas for small sizes is the standard answer, at the cost of a second text rendering path that must match the first in golden tests.

### TD-08 — Single-threaded engine

Threads in WebAssembly require shared memory, which requires cross-origin isolation headers, which complicates embedding, third-party content and simple static hosting. The MVP avoids all of that. The cost is that heavy work must be sliced or moved to separate workers with copied or transferred data. If threads are adopted later, the build must remain usable without them.

## Resolved

| ID | Shortcut | Resolved by |
| --- | --- | --- |
| TD-42 | A lost WebGL2 context is not recovered in the browser: the worker recovers the renderer when `wgpu` reports a lost device (`renderFrame` in `crates/chromavel-wasm/src/canvas.rs`), but it does not listen for `webglcontextlost` on the editor's `OffscreenCanvas`, and whether `wgpu`'s GL backend reports a lost context as a lost device is unverified; the M1.4 spike handled the event itself | T-0177 (2026-12-17): the engine worker listens for `webglcontextlost` and `webglcontextrestored` on the editor's canvas, draws no frames while the context is lost and attaches the canvas again once restored, which creates a new renderer; `compositor.spec.ts` loses the context through `WEBGL_lose_context` in Chromium and Firefox and the canvas then draws the `shapes` scene within the cross-backend tolerance |
| TD-37 | The compositor's browser golden run (`CompositorHarness` and `CompositorReadback` in `chromavel-wasm`, with `chromavel_engine::script` and `serde_json`) is compiled into every engine build, about 56 KiB Brotli, because the generated TypeScript types of both builds must agree | T-0177 (2026-12-17): the browser goldens run through the editor's live session with the test-hooks capture (`Session::debug_capture`, `debugCaptureScreen` and `debugCaptureExport` in `chromavel-wasm`, test-hooks builds only); `CompositorHarness`, the compositor worker and `/dev/compositor` are removed, and `chromavel-wasm` no longer enables the `script` feature |
| TD-35 | The M1.4 rendering spike (`chromavel_render::spike`, `RenderSpike` in `chromavel-wasm`, its worker, `/dev/render-spike`, `chromavel render --scene spike` and the `spike-scene` golden reference, with its `unaliased-edges` comparison tolerance) stays beside the compositor | T-0177 (2026-12-17): the spike module, `RenderSpike`, its worker and client, `/dev/render-spike`, `render-spike.spec.ts`, `chromavel render`'s built-in scene, the `spike-scene` reference and the `unaliased-edges` tolerance are removed; the 1,024-pixel golden timing draws the shapes scene |
| TD-24 | The rendering spike (`chromavel_render::spike`, `RenderSpike` in `chromavel-wasm`) is compiled into every engine build, adding `wgpu` to the production binary before any feature renders | T-0177 (2026-12-17): the spike is removed; `wgpu` stays in the engine build because the editor canvas renders through it |
| TD-34 | The M2.4 content producer `SolidRectangleProducer` draws only shapes of rectangle geometry with a solid fill, as a filled box: no corner radii, no stroke, no other geometry | SPEC-VEC-001 steps 6 and 9 (T-0158, 2026-12-16): `VectorProducer` draws every geometry with fill and stroke through the rasterizer of ADR-024 |
| TD-30 | The cross-backend golden tolerance (`Tolerance::CROSS_BACKEND` in `crates/chromavel-cli/src/golden.rs`) has no cap on how much a differing pixel may differ, because the spike's quads are not anti-aliased and backends cover edge pixels differently (up to 165 per channel). Any difference confined to 0.1% of pixels passes | T-0158 (2026-12-16): golden scenes have anti-aliased edges; `CROSS_BACKEND` caps a pixel's difference at 16 and allows 1% of pixels to differ by more than 2 (calibrated on rotated shapes in Chromium's WebGL2: 0.67% by up to 10) |
| TD-23 | Minimal English message catalog in `apps/web/src/i18n/messages.ts`: `{name}` placeholders only, no ICU plural or select, one language | SPEC-EDT-010 step 1 (T-0098, 2026-12-15): ICU catalogs with translations, English fallback, locale negotiation and a pseudo-locale in `apps/web/src/i18n/catalog.ts` |
