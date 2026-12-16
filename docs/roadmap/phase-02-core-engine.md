# Phase 2 — Core Engine

**Goal:** an engine that can represent, edit, render, save and reload documents containing artboards, groups, shapes, images and text, driven entirely through its API and verified headlessly.

**Release:** v0.1 (MVP) · **Status:** see [milestones.md](milestones.md#phase-2--core-engine)

**Architecture to read first:** [rust-engine-architecture.md](../architecture/rust-engine-architecture.md), [data-model.md](../architecture/data-model.md), [rendering-engine.md](../architecture/rendering-engine.md).

**Phase exit:** a test script creates a document through commands, adds one node of each kind, transforms and reorders them, undoes and redoes, saves to a `.chromavel` file, reloads it, and renders it through the CLI to an image that matches a golden image. The same script runs against the WebAssembly build in a browser.

```mermaid
flowchart LR
    M21["M2.1 Document model"] --> M22["M2.2 Ops + history"]
    M22 --> M23["M2.3 Session + bridge"]
    M21 --> M24["M2.4 Compositor"]
    M24 --> M25["M2.5 Images + assets"]
    M24 --> M26["M2.6 Shapes"]
    M26 --> M27["M2.7 Text"]
    M22 --> M28["M2.8 File format"]
    M25 --> M28
    M21 --> M29["M2.9 Hit testing"]
    M26 --> M29
```

---

## M2.1 — Document model

- **Objective:** the data structures for documents, pages and nodes exist with their invariants enforced.
- **Scope:** `Document`, `Page`, `Node`, the MVP node kinds (artboard, group, shape, image, text) as data, paints and strokes (solid), transforms, bounds computation, tree queries (ancestors, descendants, world transform), validation. Out of scope: mutation API (M2.2), rendering, serialization (M2.8).
- **Features:** LY-06; data side of LY-01 – LY-05, LY-09, ED-01, ED-02.
- **Technical considerations:** follow [SPEC-ENG-001](../specifications/engine/document-model.md); `NodeId` as 128-bit random; map-based node storage with explicit child lists; `size` separate from transform; unknown-data preservation designed in from the start; no `wgpu`, I/O or platform dependencies in `chromavel-core`.
- **Dependencies:** M1.1.
- **Deliverables:** `chromavel-core::document`, `::node`, `::geometry`, `::paint`; documented public API; invariants list with a `validate()` function.
- **Testing:** unit tests for bounds and world transforms including rotated and nested cases; property tests that randomly built trees satisfy invariants; validation rejects cycles, dangling parents, duplicate IDs.
- **Performance:** world-transform and bounds queries for a 10,000-node document complete in under 5 ms; node lookup is constant time.
- **Acceptance criteria:**
  - [x] All structures in SPEC-ENG-001 exist with the specified fields and defaults.
  - [x] `validate()` enforces every listed invariant.
  - [x] Public items are documented; `cargo doc` builds without warnings.
  - [x] The crate compiles for `wasm32-unknown-unknown` and native targets.
- **Complexity:** Large

## M2.2 — Ops, transactions and history

- **Objective:** every document change is a reversible op, grouped into transactions with undo and redo.
- **Scope:** the op set, `Document::apply`, inverse generation, change records, `Transaction`, `History` with memory budget, interaction preview and commit mechanics. Out of scope: command resolvers for specific features (added with each feature), pixel ops (Phase 8).
- **Features:** ED-10.
- **Technical considerations:** follow [SPEC-ENG-002](../specifications/engine/operations-and-history.md); `PropPatch` typed per node kind; atomic transactions with rollback; `Origin` recorded; ops and transactions serializable for collaboration readiness ([SPEC-COL-001](../specifications/collaboration/collaboration-readiness.md)).
- **Dependencies:** M2.1.
- **Deliverables:** `chromavel-core::op`, `::transaction`, `::history`, `::change`.
- **Testing:** **property tests are mandatory**: for random documents and random valid transactions, apply then undo restores a document equal to the original; undo then redo equals apply; invalid ops fail without partial changes; serialization round-trips for every op variant.
- **Performance:** applying or undoing a transaction that moves 1,000 nodes completes in under 2 ms; history memory accounting is accurate within 10%.
- **Acceptance criteria:**
  - [x] Only `Document::apply` can mutate a document (enforced by visibility).
  - [x] The property tests above pass with at least 10,000 cases in CI.
  - [x] A failed op inside a transaction leaves the document unchanged.
  - [x] An interaction with 500 preview updates results in exactly one history entry.
  - [x] Dropping the oldest history entries under budget pressure never corrupts later undo steps.
- **Complexity:** Large

## M2.3 — Session and bridge protocol

- **Objective:** hosts can drive the engine through `Session` and the UI can do so across the worker boundary with generated types.
- **Scope:** `chromavel-engine` with `Session`, command dispatch, queries, event queue, view models (`LayerTree`, `SelectionState`, `HistoryState`, `DocumentInfo`), registries, `Host` trait, error model; initial commands (create document, insert node, remove nodes, set properties, reorder, group, ungroup, undo, redo, select); bridge messages and `EngineClient` integration; Zustand stores fed by view-model patches. Out of scope: tools and input events (M3.2), rendering wiring (M2.4).
- **Features:** foundation for ED-14, ED-15; PR-30.
- **Technical considerations:** follow [SPEC-ENG-003](../specifications/engine/engine-bridge.md); view-model patches are incremental; revision numbers detect missed updates; panics poison the session and surface a fatal event; engine returns codes, not display strings.
- **Dependencies:** M1.3, M2.2.
- **Deliverables:** `chromavel-engine`; extended `chromavel-wasm` and `engine-client`; a development panel in the web app that lists nodes and offers buttons for the initial commands.
- **Testing:** headless session tests for every command; bridge integration tests in a browser; test that a 1,000-node layer tree change sends only changed rows; fuzz-style test of random command sequences asserting no panics and valid documents.
- **Performance:** command round trip (dispatch to result) under 2 ms excluding command work; layer-tree patch for a single rename under 1 kB.
- **Acceptance criteria:**
  - [x] Every initial command is undoable and updates the relevant view models.
  - [x] The UI development panel reflects engine state without holding document data.
  - [x] TypeScript types for all messages are generated and used; no `any` at the boundary.
  - [x] Errors reach the UI with stable codes.
  - [x] The same test script runs against native and WebAssembly builds.
- **Complexity:** Large

## M2.4 — Compositor

- **Objective:** the renderer draws a document's artboards and solid rectangles with correct transforms, ordering and opacity, on screen and to an image.
- **Scope:** scene build, content cache structure, composite plan with the fast path and group-opacity isolation, artboard backgrounds and clipping, pasteboard background, invalidation from change records, frame scheduling, offscreen rendering with read-back for the CLI. Rectangles are drawn from a trivial content producer until M2.6. Out of scope: blend modes (M4.4), effects, masks, overlays (M3.3).
- **Features:** ED-01 (render), LY-05, LY-09.
- **Technical considerations:** follow [SPEC-RND-001](../specifications/rendering/compositor.md); premultiplied alpha; gamma-space compositing ([ADR-009](../architecture/technical-decisions.md#adr-009-color-pipeline)); baseline capability set only; texture and target pools with byte budgets; device loss recovery.
- **Dependencies:** M1.4, M1.6, M2.1.
- **Deliverables:** `chromavel-render` compositor; `chromavel render <file-or-script>` in the CLI; session wiring so document changes repaint.
- **Testing:** golden images for ordering, nested transforms, rotation, opacity, group opacity versus per-child opacity, artboard clipping, HiDPI scale; invalidation tests asserting that a transform-only change does not re-produce content.
- **Performance:** 1,000 rectangles composite in under 4 ms on the reference laptop; no GPU work when nothing is dirty.
- **Acceptance criteria:**
  - [x] Golden tests pass on WebGPU, WebGL2 and the CI software adapter.
  - [x] A group at 50% opacity with overlapping children renders as a flattened group, not as individually transparent children.
  - [x] Changing one node's opacity redraws without rebuilding any content texture.
  - [x] Cache memory stays within the configured budget under a stress test.
- **Complexity:** Large

## M2.5 — Image nodes and asset store

- **Objective:** images can be imported, stored by content hash, decoded off the engine thread and rendered with good quality at any zoom.
- **Scope:** `AssetRef` and hashing; asset store interface on the host with browser (OPFS) and native (directory) implementations; decode jobs for PNG, JPEG, WebP, GIF first frame; EXIF orientation; import limits and downscaling; mip-mapped textures; image node content producer; loading placeholder. Out of scope: adjustments (M4.1), cloud assets (M6.4).
- **Features:** LY-01, AS-01.
- **Technical considerations:** follow [SPEC-AST-001](../specifications/assets/local-asset-store.md); decode in job workers with transferable buffers; never trust declared dimensions before checking limits ([security.md](../architecture/security.md#untrusted-content)); release decode buffers after upload; mip selection for minification.
- **Dependencies:** M2.4.
- **Deliverables:** `chromavel-imaging` codecs; asset store implementations; `ImportImage` command; fuzz targets for decoders.
- **Testing:** decode corpus including malformed, truncated, huge-dimension and all EXIF orientations; golden images of an image node at several zooms; memory test importing ten 24 MP photos; fuzzing run in CI for a bounded time.
- **Performance:** [NFR-15](../product/non-functional-requirements.md#loading-and-size): preview visible within 1.5 s for a 24 MP JPEG; engine thread never blocked longer than one frame during import.
- **Acceptance criteria:**
  - [x] Importing the same file twice stores one asset.
  - [x] Images over the size limit are downscaled with a notice, and the original bytes are retained.
  - [x] Malformed files produce an error event, never a crash or hang.
  - [x] Rotated EXIF images appear upright.
  - [x] Minified images show no aliasing artifacts in golden tests.
- **Complexity:** Large

## M2.6 — Vector shape rendering

- **Objective:** shapes render with anti-aliased fills and strokes, sharp at every zoom.
- **Scope:** `Rasterizer` trait and the chosen implementation; geometry generation for rectangle (with per-corner radii), ellipse, line, polygon and star; solid fill; solid center-aligned stroke with cap and join; scale buckets and re-rasterization on zoom; tiling of oversized content. Out of scope: gradients and stroke alignment options (M5.1), paths (M5.2).
- **Features:** LY-03, VG-01, VG-07 (solid).
- **Technical considerations:** follow [SPEC-VEC-001](../specifications/vector/basic-shapes.md); resolve [OQ-02](../architecture/open-questions.md#oq-02-vector-rasterizer) with a benchmark; confirm [ADR-004](../architecture/technical-decisions.md#adr-004-vector-and-text-content-rasterized-into-cached-textures); content padding for strokes and anti-aliasing.
- **Dependencies:** M2.4.
- **Deliverables:** rasterizer adapter; shape content producer; benchmark results and an ADR resolving OQ-02.
- **Testing:** golden images for every shape kind, extreme aspect ratios, zero and hairline strokes, large corner radii, rotation; zoom-sharpness test comparing against direct rasterization at the target scale.
- **Performance:** 500 shapes re-rasterize after a zoom change within 250 ms spread across frames without dropping below 30 fps; steady-state frame cost unaffected by shape count beyond compositing.
- **Acceptance criteria:**
  - [x] Shapes are sharp at 10% and 6,400% zoom after settling.
  - [x] Corner radii clamp correctly when larger than half the side.
  - [x] Output is identical within tolerance across backends.
  - [x] ADR-004 is accepted or replaced, with measurements.
- **Complexity:** Medium

## M2.7 — Text foundation

- **Objective:** text nodes lay out and render correctly with bundled fonts.
- **Scope:** `chromavel-text` with font registry, bundled open font set, shaping, line breaking, alignment, auto-width and fixed-width box modes, single style per node, fallback fonts; layout cache; text content producer; caret and selection geometry API (used by M3.6). Out of scope: editing (M3.6), mixed styles and spacing controls (M5.5), font upload and catalog (M5.6).
- **Features:** LY-02, TY-05, TY-11.
- **Technical considerations:** follow [SPEC-TYP-001](../specifications/typography/text-foundation.md); resolve [OQ-03](../architecture/open-questions.md#oq-03-text-stack) and confirm [ADR-010](../architecture/technical-decisions.md#adr-010-text-stack); fonts loaded as bytes through the host; choose the bundled set for coverage versus size and load non-Latin fallback fonts on demand; text content rasterized at scale buckets like shapes.
- **Dependencies:** M2.6.
- **Deliverables:** `chromavel-text`; bundled fonts with license files; text content producer; spike report and ADR for OQ-03.
- **Testing:** golden images for alignment, wrapping, mixed scripts, right-to-left paragraphs, emoji, missing-glyph fallback; layout unit tests for line breaks and metrics; caret geometry tests for left-to-right text.
- **Performance:** layout of a 5,000-character paragraph under 20 ms; relayout only when text, style or width changes.
- **Acceptance criteria:**
  - [x] Text renders identically within tolerance in browser and CLI.
  - [x] Wrapping respects the box width and re-wraps on resize.
  - [x] Unsupported characters use a fallback font or a visible missing-glyph box, never disappear.
  - [x] The bundled font set and its licenses are documented.
  - [x] ADR-010 is accepted or replaced.
- **Complexity:** Large

## M2.8 — Project file format

- **Objective:** documents save to and load from `.chromavel` containers with versioning and migration in place.
- **Scope:** JSON schema for the document; container reader and writer; manifest; thumbnail generation; validation on load with limits; migration framework with a version 1 fixture; unknown-data round trip; `SerializeDocument` and `LoadDocument` commands; CLI `validate` and `convert` subcommands. Out of scope: browser storage layout (M3.11), cloud sync.
- **Features:** IO-13; PR-10, PR-11, PR-15.
- **Technical considerations:** follow [SPEC-ENG-004](../specifications/engine/project-file-format.md); stable key order; omit defaults; ZIP safety limits; streaming read of assets rather than loading the whole archive into memory.
- **Dependencies:** M2.2, M2.5.
- **Deliverables:** `chromavel-io`; format documentation finalized in the specification; fixture files under `tests/fixtures/format/v1/`; fuzz target for the loader.
- **Testing:** round-trip property test (random document → save → load → equal); fixture test; migration test with a synthetic "version 0"; malformed archives (path traversal, oversized entries, missing assets, invalid JSON); newer-version refusal.
- **Performance:** save and load of the reference document excluding asset bytes under 100 ms; memory overhead during save under twice the JSON size.
- **Acceptance criteria:**
  - [x] Round-trip equality holds for all node kinds and properties.
  - [x] A file containing unknown fields and an unknown node kind loads, renders the rest, and saves the unknown data back unchanged.
  - [x] A newer-version file is refused with a specific error code.
  - [x] Missing assets are reported and the document still opens.
  - [x] The loader survives the fuzzing budget in CI.
- **Complexity:** Medium

## M2.9 — Hit testing and spatial queries

- **Objective:** the engine can answer which nodes lie at a point or within a rectangle, as selection and tools require.
- **Scope:** point hit test with tolerance, honoring visibility, lock state, clipping, group semantics (select group versus deep select); rectangle queries (intersect and contain modes); precise tests for shapes (fill and stroke geometry), bounding-box tests for images and text; ordering by z-order. Out of scope: selection behavior itself (M3.3), spatial index (deferred, [TD-05](../tasks/technical-debt.md)).
- **Features:** supports ED-06, ED-07.
- **Technical considerations:** geometry-based in `chromavel-core`, independent of the renderer; tolerance specified in screen pixels and converted through the viewport scale; transparent image pixels are treated as hit in the MVP (alpha-aware hit testing later).
- **Dependencies:** M2.1, M2.6 (shape geometry).
- **Deliverables:** `chromavel-core::hit`; the specification [SPEC-ENG-005](../specifications/engine/hit-testing.md), written before implementation.
- **Testing:** unit tests for rotated and nested nodes, strokes without fill, overlapping order, locked and hidden nodes, clipped content; property test comparing rectangle queries with brute-force bounds checks.
- **Performance:** point query on a 1,000-node document under 0.5 ms.
- **Acceptance criteria:**
  - [x] A stroke-only shape is hit on its stroke and not in its empty interior.
  - [x] Hidden and locked nodes are excluded according to the specification.
  - [x] Content clipped by an artboard is not hit outside the artboard.
  - [x] Results are ordered front to back.
- **Complexity:** Medium
