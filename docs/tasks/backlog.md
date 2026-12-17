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

## Now: Phase 1 — Foundation

Milestone definitions: [phase-01-foundation.md](../roadmap/phase-01-foundation.md).

| ID | Task | Kind | Milestone | Reference | Size | Depends on | Status |
| --- | --- | --- | --- | --- | --- | --- | --- |
| T-0096 | Manual check in Safari: the engine version appears, and a deliberate panic is reported (test-hooks build); record the Safari version and tick the M1.3 Safari criterion. WebKit already passes T-11 and T-12 in CI. Blocked: no macOS available (2026-12-15) | build | M1.3 follow-up | [SPEC-ENG-003](../specifications/engine/engine-bridge.md) §11 | S | T-0021 | Blocked |
| T-0107 | Manual rendering-spike matrix, carried over from T-0097: Safari on macOS, Chrome and Edge on Windows, Firefox's default WebGPU on Windows, one phone; 60 fps and first-frame time on the reference laptop; add rows to the spike report, and reopen ADR-003 or ADR-005 if a result contradicts them. Blocked: no macOS, Windows or phone available (2026-12-15); resume when one is | spike | M1.4 follow-up | [Spike report](../architecture/technical-decisions.md#spike-report-m14-2026-12-15) | S | — | Blocked |
| T-0106 | Run the "Visual snapshot baselines" workflow on `main` and commit its PNGs into `apps/web/e2e/snapshots.spec.ts-snapshots/`, so that CI compares SPEC-EDT-010 T-15 | ops | M1.5 | [SPEC-EDT-010](../specifications/editor/application-shell.md) T-15, open question 1 | S | T-0033 | Not started |

## Next: Phase 2 — Core engine

Milestone definitions: [phase-02-core-engine.md](../roadmap/phase-02-core-engine.md). Each "implement" row is expanded into one task per checklist step when the milestone starts.

| ID | Task | Kind | Milestone | Reference | Size | Depends on | Status |
| --- | --- | --- | --- | --- | --- | --- | --- |
| T-0146 | Undo and Redo menu items in the application shell: labels from the history view model through `labelMessage`, standard shortcuts, disabled when unavailable, live-region announcement "Undid: Move" | build | — | [SPEC-ENG-002](../specifications/engine/operations-and-history.md#8-ui-requirements) §8, ED-10 | S | T-0044 | Not started |
| T-0156 | Firefox "Page crashed" in the axe check of `/dev/engine` (`a11y.spec.ts`, t11 engine development panel): about one run in six, on main as well, locally and in CI; find the cause (axe on the inspector, or the engine worker) and fix it | test | — | `apps/web/e2e/a11y.spec.ts` | S | — | Not started |
| T-0169 | Measure the memory overhead of saving the reference document, against the M2.8 target of under twice the `document.json` size (phase-02, M2.8 "Performance"); not measured when M2.8 closed | test | — | [phase-02-core-engine.md](../roadmap/phase-02-core-engine.md#m28--project-file-format) | S | — | Not started |

## Later in the MVP: Phases 3 and 4

Milestone definitions: [phase-03-editor.md](../roadmap/phase-03-editor.md), [phase-04-photo-editing.md](../roadmap/phase-04-photo-editing.md). Specification-writing tasks are listed early on purpose: they can be done in parallel with Phase 2 implementation and must be finished before their milestone starts.

| ID | Task | Kind | Milestone | Reference | Size | Depends on | Status |
| --- | --- | --- | --- | --- | --- | --- | --- |
| T-0062 | Write SPEC-TYP-002 (text editing); includes an IME prototype across browsers | spec | M3.6 | [OQ-23](../architecture/open-questions.md#oq-23-text-input-and-ime-proxy) | L | T-0060, T-0051 | Not started |
| T-0063 | Write SPEC-EDT-005 (layers panel) and SPEC-EDT-006 (properties panel) | spec | M3.7, M3.8 | [specification index](../specifications/README.md) | M | T-0044 | Not started |
| T-0064 | Write SPEC-EDT-007 (alignment and distribution) and SPEC-EDT-008 (clipboard, shortcuts, context menus) | spec | M3.9, M3.10 | [specification index](../specifications/README.md) | M | T-0060 | Not started |
| T-0065 | Write SPEC-EDT-009 (project lifecycle and local storage); measure browser storage behavior | spec | M3.11 | [OQ-17](../architecture/open-questions.md#oq-17-browser-storage-limits) | M | T-0052 | Not started |
| T-0191 | The Chromavel wordmark drawn as outlined SVG from a bundled typeface instead of the system face (finish review of T-0190); the canvas artboard's soft shadow on the ground, drawn by the engine | build | M3.5 | [apps/web/DESIGN.md](../../apps/web/DESIGN.md) | S | T-0190 | Not started |
| T-0105 | Panel resizing and remembered panel layout (deferred from M1.5) | build | M3.7, M3.8 | [SPEC-EDT-010](../specifications/editor/application-shell.md) §1 | S | T-0032 | Not started |
| T-0074 | Implement creation tools | build | M3.5 | SPEC-EDT-004, [SPEC-VEC-001](../specifications/vector/basic-shapes.md) | L (split: T-0201 – T-0204) | T-0061, T-0073 | In progress |
| T-0204 | SPEC-EDT-004 steps 7 – 8: "Place image…", drop with cascade, paste, import messages and the busy indicator; end-to-end tests (T-11, T-13); acceptance criteria and M3.5 statuses | build | M3.5 | [SPEC-EDT-004](../specifications/editor/creation-tools.md) §13 | M | T-0203 | Not started |
| T-0075 | Implement in-canvas text editing | build | M3.6 | SPEC-TYP-002 | L (split) | T-0062, T-0074 | Not started |
| T-0076 | Implement the layers panel | build | M3.7 | SPEC-EDT-005 | L (split) | T-0063, T-0195 | Not started |
| T-0077 | Implement the properties panel (schema-driven) | build | M3.8 | SPEC-EDT-006 | L (split) | T-0063, T-0073 | Not started |
| T-0205 | Last-used style per creation tool (editor state): a style changed in the properties panel becomes the default for the next node of that tool (SPEC-EDT-004 open question 1) | build | M3.8 | [SPEC-EDT-004](../specifications/editor/creation-tools.md) | S | T-0077, T-0204 | Not started |
| T-0078 | Implement alignment and distribution | build | M3.9 | SPEC-EDT-007 | M | T-0064, T-0073 | Not started |
| T-0079 | Implement clipboard, shortcuts and context menus | build | M3.10 | SPEC-EDT-008 | L (split) | T-0064, T-0076 | Not started |
| T-0176 | Show engine notices to the user (SPEC-EDT-010 toasts or the status bar): `gpu.unavailable` and render errors on the canvas, `font.unavailable`, asset and storage notices; lifts KL-27 | build | M3.11 | [KL-27](known-limitations.md#kl-27--no-message-when-the-canvas-cannot-draw) | S | — | Not started |
| T-0206 | An icon on missing images' placeholders, so that a missing file looks different from one still loading (SPEC-AST-001 section 8; lifts KL-21) | build | M3.11 | [KL-21](known-limitations.md#kl-21--missing-images-show-as-a-plain-box) | S | — | Not started |
| T-0080 | Implement project lifecycle: dashboard, autosave, open and save, recovery, storage warnings | build | M3.11 | SPEC-EDT-009 | L (split) | T-0065, T-0052 | Not started |
| T-0081 | Approve and implement SPEC-EXP-001 (PNG and JPEG export) | build | M3.12 | [SPEC-EXP-001](../specifications/export/raster-export.md) §13 | L (split) | T-0046, T-0049, T-0051 | Not started |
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

**Outcome to verify.** A table of results per browser and backend in the pull request; a recommendation to accept, amend or replace ADR-003 and ADR-005. The spike code is disposable and is not the start of `chromavel-render`.

**If it fails.** The fallbacks named in ADR-003 and ADR-005 (engine on the main thread; a different backend strategy) are evaluated in the same task, and the architecture documents are updated before M2.4 starts.

## Done

| ID | Task | Completed |
| --- | --- | --- |
| T-0203 | SPEC-EDT-004 step 6: the rail's creation tools with icons and shortcuts, the "Keep tool active" toggle, a rail that scrolls in a short window, the `length` readout; end-to-end and accessibility tests (T-11, T-12, T-14) | 2026-12-17 |
| T-0202 | SPEC-EDT-004 steps 4 – 5: the text tool (click auto-width, drag fixed width, `Enter` centered); `ImportImage.canvas` and the target and order rule for imports (T-7, T-8) | 2026-12-17 |
| T-0201 | SPEC-EDT-004 steps 1 – 3: `session::creation`, `SetToolLock`, `ToolContext::finish_creation`, the five shape tools; the creation recording natively and in WebAssembly; drawing time 0.09 ms per move (T-1 – T-6, T-9, T-10) | 2026-12-17 |
| T-0061 | SPEC-EDT-004 (creation tools) written and approved under the maintainer's standing instruction of 2026-12-16; T-0074 split into T-0201 – T-0204; T-0205 and T-0206 added | 2026-12-17 |
| T-0200 | SPEC-EDT-002 step 16: the Arrange menu, arrow keys to nudging, the readout in the editor, announcements after keyboard transforms; T-25 (`overlay-resize`), T-26 – T-28; M3.4 done | 2026-12-17 |
| T-0199 | SPEC-EDT-002 steps 14 – 15: nudges with burst coalescing; `Flip`, `RotateBy`, `MoveBy`, `ResizeTo`, `ResizeBy`, `SetTransform`; the readout in the `Tool` view model; the snapping hook; T-24 | 2026-12-17 |
| T-0198 | SPEC-EDT-002 steps 11 – 13: resize by handles with `Shift`, `Alt`, flipping and minimum sizes; text and image rules; rotation with 15° snap; T-22 (resize, rotate), T-23 | 2026-12-17 |
| T-0197 | SPEC-EDT-002 steps 9 – 10: moving by drag with `Shift` and `Alt`-duplicate (`ToolContext::resolve`); the selection box with handles that hide by size, handle and rotation-zone hit testing; resize, rotate and move cursors (the rotation cursor drawn by the editor); T-22 (moving), T-25 golden scenes | 2026-12-17 |
| T-0196 | SPEC-EDT-002 completed for M3.4 under the maintainer's standing instruction of 2026-12-16; open question 1 resolved by prototype (least-squares rectangle); steps 7 – 8: `session::transform` with the selection box and `Plan::ops`; T-20, T-21; T-0073 split into T-0196 – T-0200 | 2026-12-17 |
| T-0073 | Split into T-0196 – T-0200 (SPEC-EDT-002 §13) | 2026-12-17 |
| T-0195 | SPEC-EDT-002 step 6: the Edit menu with Select all (`Mod`+`A`) and Deselect all; the canvas keeps `Tab` only with a selection; selection announcements in the canvas's live region, debounced; `selection.spec.ts` (T-12, T-13) and the announcer's unit tests (T-11); M3.3 done | 2026-12-17 |
| T-0194 | SPEC-EDT-002 steps 3 – 5: hover outline, oriented selection outlines and the bounding box in the overlay (only the box above 200 nodes); the marquee (intersect, `Alt` contain, Shift add, `Mod` deep, scope); the session restores the selection of a cancelled gesture; the selection recording replayed natively and in WebAssembly; marquee time 0.18 ms per move over 999 nodes; T-5, T-8 – T-10 | 2026-12-17 |
| T-0193 | SPEC-EDT-002 steps 1 – 2: `session::selection` (scope derived from the selection, FR-2 in `Select`, select-all, siblings, children, parents, Escape, select-behind), `SelectAll`, `ToolContext::select` and `query_rect`; the select tool registered first with clicks, Shift and `Mod`, double-click into groups, `Alt`-click, Escape, `Tab` and `Enter`; the rail item and `V`; T-1 – T-4, T-6, T-7 | 2026-12-17 |
| T-0192 | SPEC-EDT-002 (selection and transform) completed for M3.3 and approved under the maintainer's standing instruction of 2026-12-16: the scope derived from the selection, press and release rules, `Alt`-click select-behind, keyboard selection through the select tool, `SelectAll`; KL-28; T-0072 split into T-0193 – T-0195 | 2026-12-17 |
| T-0072 | Split into T-0192 – T-0195 (SPEC-EDT-002 §13) | 2026-12-17 |
| T-0177 | The compositor's browser goldens (SPEC-RND-001 T-13) through the editor's live session: scene scripts replayed as commands in the test-hooks build, exact views, the frame read back by `Session::debug_capture`; the M1.4 rendering spike, the compositor harness, `/dev/render-spike`, `/dev/compositor` and the CLI's spike scene removed (TD-24, TD-35, TD-37); a lost WebGL2 context recovered by the engine worker (TD-42); M3.2 done | 2026-12-17 |
| T-0190 | Editor visual redesign in the arrangement of common design editors: palette and tokens, plum header with the mark, category rail, Layers flyout, Properties card, bottom bar, start screen; SPEC-EDT-010 FR-8 and FR-10 revised; `apps/web/DESIGN.md` | 2026-12-17 |
| T-0180 | SPEC-EDT-003 steps 6 – 8: the canvas host forwards pointer events raw (capture, focus on press, coalesced positions, cancels, lost capture, the second touch) and keys by FR-4, sends `Blur`, and shows the engine's cursor; the host's pan drag removed; the tool rail and `H`; T-11 – T-14; SPEC-COL-001 step 8 (`Interaction::rebase`: remote transactions keep an interaction's preview, or cancel it when its node was deleted); SPEC-EDT-003 implemented | 2026-12-17 |
| T-0179 | SPEC-EDT-003 step 5: `OverlayList` and the overlay pass in `chromavel-render` (swatch quads in the root layer of screen frames, never exported), `Tool::overlay` and the session's overlay plumbing; T-9 on the software adapter at ratios 1 and 2 | 2026-12-17 |
| T-0178 | SPEC-EDT-003 steps 1 – 4: pointer, key and `Blur` input; `SetTool` and the `Tool` view model with its client store; the gesture recognizer; the `Tool` trait, registry, `ToolContext` and tool-owned interactions; Escape, cancelled pointers and interruptions; the hand tool with Space and middle-button triggers; `input` steps and `script::gestures`; the recorded input replayed natively and in WebAssembly (T-8); 0.09 ms per event on 1,000 nodes (T-10) | 2026-12-17 |
| T-0060 | SPEC-EDT-003 (tool system and input pipeline) written, completed and approved under the maintainer's standing instruction of 2026-12-16, with the text-input proxy approach for OQ-23; T-0071 split into T-0178 – T-0180 | 2026-12-17 |
| T-0071 | Split into T-0178 – T-0180 (SPEC-EDT-003 §13) | 2026-12-17 |
| T-0175 | SPEC-EDT-001 step 11: golden scenes `viewport-37` and `viewport-333` (T-9); acceptance criteria verified, statuses updated; the browser goldens through the session and the spike's removal moved to T-0177 | 2026-12-17 |
| T-0023 | Input latency through the worker (OQ-04): `Host::now_ms`, input times, `FrameStats` in debug sessions, T-10 in Chromium and Firefox (p95 on screen 40 ms and 34 ms; NFR-02: 50 ms); ADR-005 accepted with the latency report | 2026-12-17 |
| T-0174 | SPEC-EDT-001 steps 6 and 7: zoom commands with shortcuts (Mod + = / - / 0, Shift + 1 / 2 / 3 by physical key, suspended in text fields) in the registry and the View menu; the panning keys on the focused canvas; the canvas host as a described, focusable `application`; the status bar's zoom field and "Zoom options" menu; `TextField` in `packages/ui`; T-7, T-11 | 2026-12-17 |
| T-0173 | SPEC-EDT-001 steps 4 (host half), 5 and 9: `canvas-input.ts` with wheel normalization (lines, notches, pixels; Ctrl or Cmd as the zoom modifier), Safari's gesture events, Space-drag, middle-button and two-finger touch pans with pointer capture, the hand cursors, and suppression of the browser's zoom, scrolling, overscroll and gestures over the canvas; T-12 | 2026-12-17 |
| T-0172 | SPEC-EDT-001 steps 3 and 8: the canvas host moves its canvas to the worker (`EngineClient.attachCanvas`, the `attach_canvas` worker message, `EngineBridge.attachCanvas`), the worker's frame loop (`setFrameRequester`, one animation frame per burst of requests, `renderFrame` with device-loss recovery through `Session::detach_renderer`), `Bridge::with_session`, `SetCanvasSize` from resize observation and pixel-ratio queries, `SetPasteboard` from the theme with `Renderer::set_pasteboard`, a canvas without area draws nothing, the editor opens a new 1,920 × 1,080 design; the bridge inspector passes transfer lists on; T-8 | 2026-12-17 |
| T-0171 | SPEC-EDT-001 steps 1, 2 and the engine half of 4: `session::viewport` (math, stops, fit, pan limits with cached content bounds), the viewport commands, `input` with `Wheel`, `Pinch` and `Pan`, the `Viewport` view model and client store, `EngineClient.sendInput`, the initial fit; T-1 – T-6 | 2026-12-16 |
| T-0070 | Complete and approve SPEC-EDT-001 (viewport navigation) under the maintainer's standing instruction of 2026-12-16; checklist mapped to T-0171 – T-0175 and T-0023 | 2026-12-16 |
| T-0170 | SPEC-ENG-005 steps 2 – 3: `query_rect` with `RectMode` (artboards by their own rectangle), T-11, the T-12 brute-force property test, the T-14 point-query performance test (about 140 µs worst case on 1,002 nodes, with exact shortcuts for rectangles and ellipses); acceptance criteria verified, M2.9 closed | 2026-12-16 |
| T-0054 | SPEC-ENG-005 step 1: `chromavel-core::hit` with `HitScope`, `HitOptions`, `tolerance_from_screen` and `hit_point`; T-1 – T-10 and T-13 as unit tests | 2026-12-16 |
| T-0053 | Write SPEC-ENG-005 (hit testing): written, completed and approved under the maintainer's standing instruction of 2026-12-16; checklist mapped to T-0054 and T-0170 | 2026-12-16 |
| T-0168 | SPEC-ENG-004 steps 10 – 12: the version 1 fixture `tests/fixtures/format/v1/all-kinds.chromavel` with its golden image (T-5); the session's save written byte for byte natively and in WebAssembly (T-11); the JSON Schema generated from the core types (`schema` feature, `just gen-schema`) and committed; the loader fuzz test, 20,000 cases in release (T-10); save and load of the reference document (T-12); acceptance criteria verified, M2.8 closed | 2026-12-16 |
| T-0052 | Approve SPEC-ENG-004; implement the container, migrations, limits, fixtures, fuzz target (done in T-0165 – T-0168) | 2026-12-16 |
| T-0167 | SPEC-ENG-004 steps 7 – 9: `LoadDocument` (with `CommandOutcome.report`, the bridge `LoadReport` with missing fonts, and the `format.load_report` notice) and `SerializeDocument` in the session and bridge; `DocumentInfo.formatVersion`; the thumbnail hook (first artboard, fit to 512 px); `chromavel validate`, `chromavel convert` (temporary file, manifest times kept) and `chromavel render` of project files | 2026-12-16 |
| T-0166 | SPEC-ENG-004 steps 4 – 6: new crate `chromavel-io` (on `zip` with `flate2`): `document_to_json` and `document_from_json` (size and JSON depth limits checked before parsing), `Migrations` with a synthetic version 0, `write_project` (manifest first, assets stored or deflated by media type, deterministic bytes) and `read_project` (entry count, sizes, total, 200:1 ratio, entry names, duplicate and inconsistent headers, streamed hash checks, missing and damaged assets), `LoadReport`; T-4, T-6 – T-9 | 2026-12-16 |
| T-0165 | SPEC-ENG-004 reviewed, completed and approved (asset entries with extensions, members and key order stated, nested values closed, JSON depth 192, duplicate entries refused, KL-26); steps 1 – 3: `chromavel_core::format` with `document_to_value` and `document_from_value` (nested tree, defaults omitted, sorted keys, shortest `f32` digits, unknown members and kinds preserved, cosmetic values clamped and reported, depth and node-count limits, validation); T-1 at 10,000 cases, T-2, T-3 | 2026-12-16 |
| T-0164 | SPEC-TYP-001 steps 12 – 13: goldens `text-scripts` and `text-missing` (T-7, T-8) natively and, with the Latin ones, in browsers through `/dev/compositor` (`CompositorHarness.addFont`, `LocalHost::font_bytes`, `script::run_with`); glyph-position fingerprints of a corpus natively and in WebAssembly (T-10); fuzzing of random text, widths and damaged fonts through layout, geometry and outlines (T-12), with a reversed weight axis normalized and TD-41; acceptance criteria verified, M2.7 closed | 2026-12-16 |
| T-0051 | Approve SPEC-TYP-001; implement text layout and rendering; confirm bundled fonts and licenses (split into T-0160 – T-0164) | 2026-12-16 |
| T-0163 | SPEC-TYP-001 steps 3 and 8: `LoadFont` host requests at first use, once per file, and relayout, bounds and a new frame on reply (`Renderer::redraw`); `font.unavailable` notices; `LocalHost` reads `assets/fonts/` (bundled names only), `engine-client` fetches the files from the build (`loadFont`); `EditText` and `RegisterFont` commands, `ListFonts`, `DocumentInfo.missingFonts`; command scripts load their fonts, replacing the golden tests' direct registration | 2026-12-16 |
| T-0162 | SPEC-TYP-001 steps 10 – 11: the `Typesetter` (layout cache per node keyed by its inputs and the registry revision, TR-2; glyph outlines through Skrifa at each run's size and variation; missing-glyph boxes), `TextExtents` in the selection view model and the scene build, `TextProducer` through the vector rasterizer and content atlas; `RenderRequest::text`; Latin goldens `text-latin`, `text-zoom-25`, `text-zoom-800` (T-6, T-9) and the cache and 5,000-character tests (T-11) | 2026-12-16 |
| T-0161 | SPEC-TYP-001 steps 4 – 7 and 9: `layout` on Parley for both box modes, wrapping and long words, alignment and justification, face matching, fallback chain, substitutions, missing-glyph boxes, caret, hit and selection geometry (T-2 – T-5); KL-24, KL-25 | 2026-12-16 |
| T-0160 | SPEC-TYP-001 reviewed and approved; steps 2 – 3 (fonts): `chromavel-text` with `FontRegistry` (limits, faces with weight ranges, per-script and emoji fallbacks, revision; T-1), the bundled fonts in `assets/fonts/` under the OFL with licenses and notice, the bundled-font manifest | 2026-12-16 |
| T-0050 | **Spike:** text stack: Parley and `cosmic-text` behind one trait in `chromavel-text::spike` over a script corpus and Inter with Noto fallbacks, and `just text-bench` (layout time natively and in WebAssembly, corpus correctness, cross-build glyph-position hashes, Brotli size); Parley with Skrifa chosen, ADR-010 accepted, OQ-03 resolved, KL-23; SPEC-TYP-001 step 1 | 2026-12-16 |
| T-0159 | SPEC-VEC-001 steps 7, 8 and 10: settling from the screen scale with stale content, the per-frame texel budget (T-8, T-9, TR-2), visible-region rasterization (T-10), shape changes with undo through the session; acceptance criteria verified; M2.6 closed | 2026-12-16 |
| T-0049 | SPEC-VEC-001 approved and implemented (T-0157 – T-0159) | 2026-12-16 |
| T-0158 | SPEC-VEC-001 steps 6 and 9: `VectorProducer` replacing the rectangle producer (TD-34), the content atlas, `ProduceRequest`, culling by visual bounds, `simd128` and the rasterizer at `opt-level = 3` in the engine build (ADR-024), golden scenes T-4 – T-7 natively and in Chromium and Firefox; the cross-backend tolerance capped again (TD-30) | 2026-12-16 |
| T-0157 | SPEC-VEC-001 reviewed and approved; steps 1 – 3: `ShapeGeometry::outline`, `ShapeData::outline` and `visual_bounds`, `clamp_corner_radii` (T-1 – T-3) | 2026-12-16 |
| T-0048 | **Spike:** vector rasterizer: the `Rasterizer` trait with `vello_cpu` and `tiny-skia` adapters in `chromavel-render::raster`, their shared tests, and `just raster-bench` (speed natively and in WebAssembly, quality against exact coverage, Brotli size); `vello_cpu` chosen (ADR-024), ADR-004 accepted, OQ-02 resolved; SPEC-VEC-001 steps 4 and 5 | 2026-12-16 |
| T-0155 | SPEC-AST-001 step 11: T-10 (24 MP import timings) and T-11 (ten 24 MP imports: peak and retained memory) in `chromavel-engine/tests/imports.rs`, run in release by `just test-rust`; acceptance criteria verified; M2.5 closed | 2026-12-16 |
| T-0047 | Approve SPEC-AST-001; implement image decode, asset store, image nodes (split into T-0151 – T-0155); M2.5 closed | 2026-12-16 |
| T-0154 | SPEC-AST-001 in browsers: `host_request` handled by `EngineClient` through `JobHost`, the job worker (a second module instance with `importJob` and `decodeJob`) and its OPFS store with the conformance cases (T-12) in Chromium and Firefox; bytes as transferred `Uint8Array`s; the image scenes in `/dev/compositor` (T-5 in browsers); `LocalHost::upload_images` | 2026-12-16 |
| T-0153 | SPEC-AST-001 steps 7, 8: asset textures with mip chains under their own budget, `ImageProducer` with the placeholder, decodes requested for the producer's wanted assets, `DocumentInfo.missingAssets`, images in `chromavel render`; native golden T-5 (100%, 25%, 400%), T-8 | 2026-12-16 |
| T-0152 | SPEC-AST-001 steps 5, 9, 10 and the directory store of step 6: host requests in a session outbox with `host_request` and `host_reply`, `jobs::run` (import decodes, so corrupt files fail before a node exists), `LocalHost`, `ImportImage` through `Session::submit` with fit-to-artboard placement, notices, `Session::live_assets`, `DirectoryStore` in `chromavel-cli`, base64 image imports in command scripts; T-1, T-6, T-7, T-12 (native) | 2026-12-16 |
| T-0151 | SPEC-AST-001 steps 1 – 4 and approval: `chromavel-imaging` (SHA-256, sniffing, probing with limits, decoding with EXIF orientation, premultiplication, working-copy downscale and the CPU mip chain on the `image` crate), `AssetRef` `name` and `ImageMeta`, `AssetStore` with `MemoryStore` and the conformance cases, mutation fuzz tests; T-1 – T-4, T-9; ADR-023 | 2026-12-16 |
| T-0046 | Cross-backend golden set in browsers: scripts in `chromavel_engine::script`, `CompositorHarness`, the compositor worker and `/dev/compositor`, `apps/web/e2e/compositor.spec.ts` (T-13); performance test T-12; M2.4 verified and closed (SPEC-RND-001 steps 13 – 14) | 2026-12-16 |
| T-0150 | Frame scheduling: `Host::request_frame`, `Session::attach_renderer`, `render_frame`, `set_viewport` and `recover_renderer`; change sets fed to the renderer; `Refining` asks for another frame; `Renderer::recover` after device loss; T-10 (SPEC-RND-001 steps 11 – 12) | 2026-12-16 |
| T-0149 | Content cache with least-recently-used eviction within the byte budget, `RenderStats` evictions and over-budget notice; `Renderer::apply_changes` with the invalidation table; dirty tracking and idle frames; headless screen target; T-8, T-9, T-11 (SPEC-RND-001 steps 9 – 10) | 2026-12-16 |
| T-0148 | Export mode (`RenderMode::Export` with `ExportArea`, scale and background) and read-back; `chromavel render <script.json>` with `--page`, `--artboard`, `--scale`, `--background`; golden `export-transparent` and a CLI test for T-7 (SPEC-RND-001 step 8) | 2026-12-16 |
| T-0147 | Renderer core and composite plan: `Renderer` with surface and headless targets, texture store and target pool with byte accounting, swatch atlas, instanced quad pipeline (WGSL validated and translated to GLSL ES 3.0), scene build with culling, `ContentProducer` registry and `SolidRectangleProducer`, artboard backgrounds, clipping, outlines and checkerboard, group-opacity isolation; command-script runner `chromavel_cli::script`; golden scenes T-1 – T-6 and GPU tests T-14, T-15 (SPEC-RND-001 steps 1 – 7) | 2026-12-16 |
| T-0045 | Approve SPEC-RND-001: reviewed against ADR-003, ADR-009, the M1.4 spike report, SPEC-ENG-001 – 003 and SPEC-EDT-001, completed and approved under the maintainer's standing instruction (2026-12-16); implementation split into T-0147 – T-0150 and T-0046 | 2026-12-16 |
| T-0144 | Development panel `/dev/engine` with the bridge inspector (development and test-hooks builds only; the inspector wraps the worker transport), `labelMessage` for history labels, `dev-engine.spec.ts` and an axe check; M2.3 verified and closed (SPEC-ENG-003 step 16) | 2026-12-16 |
| T-0145 | The shared script in browsers through `EngineClient` and the worker of the test-hooks build (`apps/web/e2e/script.spec.ts`, T-3), comparing the view-model stores after each request; T-4 and T-9 in browsers (`bridge-performance.spec.ts`); test hooks gain `dispatch`, the store states, recorded patches and a timed `LayerTree` snapshot; `createViewModelStores` and `ViewModelSync` exported from `engine-client` (SPEC-ENG-003 step 15, second part) | 2026-12-16 |
| T-0143 | Shared script `crates/chromavel-engine/tests/script.json` with its runner, natively against `Bridge` and `Session` (T-2) and in WebAssembly in Node through `wasm-bindgen-test` (T-3, WebAssembly part); fuzz T-10 of random command sequences; the browser runner and the performance tests split into T-0145 (SPEC-ENG-003 step 15, first part) | 2026-12-16 |
| T-0142 | `Session::apply_remote` (encoded transaction; `ApplyOutcome::Rejected` with `RejectReason::NoDocument` added in the core; cancels an active interaction; deleted nodes leave the selection; no history entry) and `subscribe_transactions` (each command's transaction, undo and redo as applied, the last preview of a committed interaction); `Undone::transaction` and `Interaction::commit` returning the preview in the core; T-15 with a replica property test (SPEC-ENG-003 steps 9 and 14; SPEC-COL-001 steps 4 and 6) | 2026-12-16 |
| T-0141 | Read-only mode: `SessionConfig.readOnly` rejects every registered command, `Undo`, `Redo` and the interaction commands with `session.read_only`, while `NewDocument`, `Select` and queries still work; `DocumentInfo.readOnly`; `GetMemoryStats` with `historyBytes`, `historyBudget`, `nodeCount` and `heapBytes` (WebAssembly linear memory, `null` natively); T-6 (SPEC-ENG-003 step 13) | 2026-12-16 |
| T-0140 | Interaction commands `BeginInteraction`, `UpdateInteraction` (a `SetProps` preview replacing the last), `CommitInteraction` (one history step) and `CancelInteraction` (state at begin restored); other commands, `Undo`, `Redo` and `BeginInteraction` commit the active one first, `Select` and queries do not, `NewDocument` discards it; `session.no_interaction`; T-16 (SPEC-ENG-003 step 12) | 2026-12-16 |
| T-0139 | `EngineClient.viewModels`: vanilla Zustand stores `layerTree` (rows in panel order and by node), `selection`, `history` and `documentInfo`, written only by the client; patches apply in revision order, stale ones are ignored, and a gap asks once for a `GetViewModel` snapshot, ignoring that model's patches until it arrives; T-7 (SPEC-ENG-003 step 11) | 2026-12-16 |
| T-0138 | View-model builder: `LayerTree` (reset, upsert, remove, order), `Selection` (ids and page-space bounds), `History` and `DocumentInfo`, each with its revision; patches queued per command and sent before the result; `GetViewModel` and `GetNodeProps`; `ViewModel` events in `EngineClient`; T-4 natively; TD-33 for the full rebuild per change (SPEC-ENG-003 step 10) | 2026-12-16 |
| T-0137 | `Select` with `Replace`, `Add`, `Toggle` and `Remove`, the selection kept in document order and not undoable; unknown IDs fail with `op.node_not_found`; filtering after remote changes moved to T-0142, where `apply_remote` arrives (SPEC-ENG-003 step 9, first part) | 2026-12-16 |
| T-0136 | Resolvers `Group` (`command.mixed_pages`; world transforms kept), `Ungroup` (`command.not_a_group`; children take the group's place with composed transforms; KL-20 for the group's dropped opacity, blend mode and visibility) and `Duplicate` (deep copies with new IDs in front of their originals); labels in the catalog; T-14 (SPEC-ENG-003 step 8, second part) | 2026-12-16 |
| T-0135 | Command registry; resolvers `InsertNode`, `DeleteNodes`, `SetProps`, `Reorder` with base-name numbering (FR-13); `Undo` and `Redo` with the selection restored and filtered; the session's history and selection; history labels in the message catalog and `HISTORY_LABELS` in the generated types; document-data TypeScript types; T-14 for these commands (SPEC-ENG-003 step 8, first part) | 2026-12-16 |
| T-0134 | `Session` with `Host` (random source; `SequentialHost` for tests, `crypto.getRandomValues` in the browser), op errors as `EngineError`, `NewDocument` with FR-13 numbering, `CommandOutcome` and `EngineClient.dispatch`; `Bridge` holds the session; `typescript` feature of `chromavel-core` (`NodeId`, `Paint`); T-1, T-8, T-14 for `NewDocument` (SPEC-ENG-003 step 7) | 2026-12-16 |
| T-0044 | Approve SPEC-ENG-003 for the M2.3 scope: reviewed against SPEC-ENG-001, SPEC-ENG-002, SPEC-COL-001 and the spike results; approved by the maintainer with the proposals of open questions 4 – 7; implementation split into T-0134 – T-0144 with T-0130 | 2026-12-16 |
| T-0130 | `with_children` on `ArtboardData`, `GroupData` and `UnknownKind`, so that a caller outside `chromavel-core` builds a whole subtree for one `InsertSubtree`; tested from an integration test | 2026-12-16 |
| T-0122 | `SetPageProps`, `InsertPage` (with its nodes) and `RemovePage` (the last page cannot be removed), `MovePage`, `SetDocumentProps`, `AddAsset` and `RemoveAsset` (rejected while referenced); missing pages and assets report `op.node_not_found`; T-1 extended to every op kind, T-4 for their codes (SPEC-ENG-002 step 5) | 2026-12-16 |
| T-0123 | `Transaction`, `Origin`, `Label`; `Document::apply_transaction` with rollback in strict mode, clamping and skipping with reported adjustments in tolerant mode, `ApplyOutcome`; one revision per applied transaction; T-5, T-12, T-13 (SPEC-ENG-002 step 6) | 2026-12-16 |
| T-0124 | `History<S>` with `commit`, `undo` and `redo` in tolerant mode, `clear` and `HistoryState` (labels of the next steps); remote transactions neither recorded nor clearing, non-undoable ones clearing, no-op ones not recorded; T-2, T-7; TD-32 recorded (SPEC-ENG-002 step 7) | 2026-12-16 |
| T-0125 | `HeapSize` estimates for ops, transactions and the model types they carry; `History` with a byte budget (64 MiB by default), eviction of the oldest undo then the furthest redo steps, a step larger than the budget applied unrecorded with `HistoryState::last_step_unrecorded`; T-8, NFR-35's 200 steps, and TR-3 measured with a counting allocator (0% off on the test workload) (SPEC-ENG-002 step 8) | 2026-12-16 |
| T-0126 | `Interaction`: `begin`, `update` (revert and new preview as one strict transaction), `commit` into one history entry, `cancel`; T-6 (SPEC-ENG-002 step 9) | 2026-12-16 |
| T-0128 | T-3 (random transactions of mostly broken ops, strict and tolerant: no panic, document always valid, failed strict transactions change nothing); T-1, T-2 and T-3 at 10,000 cases in the release run of `just test-rust`; T-11 (moving 1,000 nodes: apply 0.12 ms, undo 0.13 ms, budget 2 ms) (SPEC-ENG-002 step 11) | 2026-12-16 |
| T-0127 | Op format version 1 (approved by the maintainer): `serde` for ops, transactions, patches and the model types they carry; T-9 at 10,000 cases in CI; SPEC-COL-001 T-2 snapshot of every op kind; other format versions and malformed ops rejected (SPEC-ENG-002 step 10, SPEC-COL-001 step 2) | 2026-12-16 |
| T-0131 | Core remote apply: `decode_transaction` (all or nothing: `sync.version_mismatch`, `sync.unknown_op`, `sync.malformed`) and `Document::apply_remote` (tolerant, never recorded); SPEC-COL-001 T-6, T-8, the core rows of T-7, T-4 and the op half of T-9 (SPEC-COL-001 steps 3 and 4, core part) | 2026-12-16 |
| T-0132 | Two-replica simulation (SPEC-COL-001 T-5): two replicas edit concurrently, a server stub orders every transaction, each replica rebases its pending transactions over what it receives; both stay valid and end equal. Up to 30 steps per case, 10,000 cases in the release run of `just test-rust`; breaking the rebase makes it fail | 2026-12-16 |
| T-0133 | Determinism test (SPEC-COL-001 T-3): a committed log of 150 random transactions (every op kind 20 – 31 times), replayed natively (`chromavel-core/tests/determinism.rs`) and in WebAssembly in Node (`chromavel-wasm/tests/determinism.rs`), gives the same committed document byte for byte; an ignored test rewrites the fixtures | 2026-12-16 |
| T-0043 | Collaboration-readiness harness for M2.2, split into T-0131 – T-0133: core remote apply, two-replica simulation, determinism native versus WebAssembly. `Session::apply_remote` and `subscribe_transactions` moved to M2.3 (T-0044) by the maintainer's decision | 2026-12-16 |
| T-0121 | `InsertSubtree` (whole subtree checked: new unique IDs, links both ways, reachability, artboards only on pages, values, assets, limits), `RemoveNode` with a single `InsertSubtree` inverse, `MoveNode` (cycles, artboards, index after removal, depth), ranged `EditText` on character boundaries; op generators; T-1 for every node op (512 cases), T-4 for their codes (SPEC-ENG-002 step 4) | 2026-12-16 |
| T-0120 | `Op::SetProps` and the crate-visible `Document::apply`: the patch is checked against the node (kind, values, assets) before anything changes; the inverse is the previous-value patch; patch generators for property tests; T-1 restricted to `SetProps` (512 cases), T-4 for its codes, T-10 (SPEC-ENG-002 step 3) | 2026-12-16 |
| T-0119 | `PropPatch` with `CommonPatch`, `KindPatch` (artboard, shape, image, text) and extension changes; applying a patch captures the previous values of exactly the properties set and the mask of those that changed (SPEC-ENG-002 step 2) | 2026-12-16 |
| T-0118 | `OpError` with the stable `op.*` codes; `Change`, `ChangeKind`, `PropMask` and `ChangeSet` with per-node merging; `Revision` on the document, outside structural equality (SPEC-ENG-002 step 1, T-12 in part) | 2026-12-16 |
| T-0117 | Documentation pass; performance test T-7 in release through `just test-rust` (1.4 ms for 10,020 nodes after replacing SipHash with an ID hasher, TD-31); `chromavel-core` linted for WebAssembly in `just lint`; acceptance criteria verified; M2.1 closed (SPEC-ENG-001 step 10) | 2026-12-16 |
| T-0129 | SPEC-ENG-002 acceptance criteria verified; specification Implemented, M2.2 Done | 2026-12-16 |
| T-0042 | SPEC-ENG-002 (ops, transactions, history) implemented through T-0118 – T-0129, with T-0127 and T-0131 – T-0133 for SPEC-COL-001 | 2026-12-16 |
| T-0041 | SPEC-ENG-001 (document model) implemented through T-0108 – T-0117 | 2026-12-16 |
| T-0116 | Structural equality of documents; proptest generators of valid documents (`arb`: pages, every node kind, nesting to depth 8, assets for images) for reuse in M2.2; T-5 and T-6 at 512 cases (SPEC-ENG-001 step 9) | 2026-12-16 |
| T-0115 | `NodeKind::Unknown` with its tag, members and children (in tree queries, bounds and validation); `ExtensionMap` and unknown members on document, page and node, as `serde_json::Value` (SPEC-ENG-001 step 8, T-10) | 2026-12-16 |
| T-0114 | `validate()` and `validate_with(Limits)` checking I-1 to I-11; every violation reported with its invariant number and subject, in a deterministic order; `document.invalid` (SPEC-ENG-001 step 7, T-4) | 2026-12-16 |
| T-0113 | `local_to_page`, geometry and visual bounds per kind with the stroke and miter extent, polygon and star vertices, group and artboard unions, `TextExtents` (SPEC-ENG-001 step 6, T-1 – T-3) | 2026-12-16 |
| T-0112 | Tree queries: `parent`, `children`, `ancestors` (nearest first), `descendants` (back-to-front pre-order), `artboard_of`, `page_of`; bounded on corrupt trees (SPEC-ENG-001 step 5) | 2026-12-16 |
| T-0111 | `Document` and `Page` with map storage on a fixed hasher, `ColorSpace`, lookup of pages, nodes and assets; test-only construction helpers (SPEC-ENG-001 step 4) | 2026-12-16 |
| T-0110 | `Node` with common properties, `NodeKind` and per-kind data (artboard, group, shape, image, text) with the specified defaults; `ParentRef`, `BlendMode`; `AssetHash`, `AssetRef` (SPEC-ENG-001 step 3) | 2026-12-16 |
| T-0109 | Geometry primitives re-exported from `kurbo` 0.13 (no default features); `Color`, `Paint`, `Stroke`, `LineCap`, `LineJoin` with the specified defaults (SPEC-ENG-001 step 2) | 2026-12-16 |
| T-0108 | `NodeId`, `PageId`, `DocumentId` with 32-character lowercase hex text form and strict parsing; `IdGenerator`; `SequentialIds` (SPEC-ENG-001 step 1, T-9) | 2026-12-16 |
| T-0040 | SPEC-ENG-001 and SPEC-ENG-002 reviewed against the spike results and SPEC-COL-001 and approved by the maintainer; SPEC-COL-001 approved for the M2.1 and M2.2 scope; text bounds through a `TextExtents` provider and ranged `EditText` decided | 2026-12-16 |
| T-0036 | Golden tests in CI: the "Golden images" job on the pinned Lavapipe (`mesa-vulkan-drivers` `24.0.5-1ubuntu1`), driver pin enforced, failure images uploaded | 2026-12-15 |
| T-0035 | Golden-image harness: comparison with tolerance classes, failure images, `just test-golden` and `just golden-update`, `chromavel compare`; spike-scene reference; browser frame compared with it; tolerances calibrated and fixed in the testing strategy | 2026-12-15 |
| T-0034 | `chromavel-cli` with a `render` subcommand: the spike scene to PNG through a headless renderer on native `wgpu` (Vulkan, including the software adapter) | 2026-12-15 |
| T-0025 | `wasm-bindgen-test` job on headless Chromium and Firefox, including T-5 (in its own test binary) | 2026-12-15 |
| T-0024 | WebAssembly and bundle size budgets enforced in CI, with a delta comment | 2026-12-15 |
| T-0095 | `just dev` rebuilds the engine when Rust sources change (watch mode); measure the edit-to-reload loop | 2026-12-15 |
| T-0021 | Worker bootstrap in `engine-client`: load, handshake with protocol version, request and response round trip, panic reporting; engine version shown in `apps/web` | 2026-12-15 |
| T-0022 | **Spike:** type generation for the bridge; compare candidates; record ADR; wire `just gen-types` and the staleness check | 2026-12-15 |
| T-0093 | CI builds the static site of `apps/web` and uploads it as a workflow artifact (moved from M1.2: there is no web build before M1.3) | 2026-12-15 |
| T-0020 | `chromavel-engine` `protocol` module and `chromavel-wasm` adapter; WebAssembly build pipeline (`wasm-bindgen`, optimization, Brotli size report) | 2026-12-15 |
| T-0097 | Manual rendering-spike matrix. Closed by the maintainer without the runs, which no device was available for; they continue as T-0107 | 2026-12-15 |
| T-0029 | Record spike outcomes: report, OQ-05 and OQ-06 decisions and the ADR-009 fallback rule recorded; ADR-003 accepted and ADR-005's rendering half accepted by the maintainer on the Linux evidence, without the T-0097 runs | 2026-12-15 |
| T-0104 | Verify M1.5 acceptance criteria against the running build; close the milestone | 2026-12-15 |
| T-0033 | Browser checks: axe on every screen and dialog in both themes, theme emulation, layout shift, visual snapshots, pseudo-locale, size | 2026-12-15 |
| T-0103 | Errors: app and region boundaries, recovery screen and dialog, unsupported-device screen; adapt SPEC-ENG-003 T-11 and T-12 | 2026-12-15 |
| T-0032 | Editor layout: regions, region cycling, panel toggles and empty states, narrow overlay layout, canvas host, status bar | 2026-12-15 |
| T-0102 | Command registry, menu bar, shortcut handler; theme and About commands; About dialog; engine state store | 2026-12-15 |
| T-0101 | Router and screens: `/`, `/edit/:projectId`, not found, titles and focus on navigation, development routes and the component gallery | 2026-12-15 |
| T-0100 | Base components, part 2: tabs, slider, number field, select, toast | 2026-12-15 |
| T-0099 | Component-test setup (jsdom, Testing Library, axe); base components, part 1: button, icon button, toggle button, tooltip, menu, dialog and alert dialog, popover | 2026-12-15 |
| T-0031 | Design tokens and themes in `packages/ui`: cascade layers, light and dark, increased contrast, forced colors, reduced motion; theme store and pre-paint script | 2026-12-15 |
| T-0098 | ICU message catalog with locale negotiation, English fallback and pseudo-locale; lint rule against hard-coded strings; close TD-23 | 2026-12-15 |
| T-0030 | Write SPEC-EDT-010 (application shell and design system); approved with all seven open-question proposals accepted | 2026-12-15 |
| T-0026 | Rendering spike: `chromavel-render` on an `OffscreenCanvas` in a worker on WebGPU and WebGL2 (textured, blended quads, float intermediate, custom post shader, readback), route `/dev/render-spike`; Chromium and Firefox on Linux; Safari moved to T-0097 | 2026-12-15 |
| T-0027 | Float render targets: `Rgba16Float` renderable and blendable in every configuration tested; fallback rule recorded in OQ-06 and ADR-009; more devices in T-0097 | 2026-12-15 |
| T-0028 | Device loss and recovery on both backends without reload; texture limits recorded; `wgpu` size contribution measured per backend (OQ-05) | 2026-12-15 |
| T-0094 | Approve SPEC-ENG-003 for its M1.3 scope; open question 3 resolved (protocol types in `chromavel-engine`) | 2026-12-15 |
| T-0000 | Planning documentation: product, architecture, roadmap, first specifications, development guides, this backlog | 2026-12-15 |
| T-0001 | Choose the project license and record the ADR: MIT, [ADR-019](../architecture/technical-decisions.md#adr-019-mit-license-for-the-whole-project); `LICENSE` added | 2026-12-15 |
| T-0003 | Name check and decision: "Prismora" had conflicts; renamed to Chromavel, [ADR-020](../architecture/technical-decisions.md#adr-020-project-name-chromavel) | 2026-12-15 |
| T-0002 | Contribution agreement decided: DCO sign-off, [ADR-021](../architecture/technical-decisions.md#adr-021-developer-certificate-of-origin-for-contributions) | 2026-12-15 |
| T-0004 | Planning documentation reviewed and approved by the project owner without changes to scope, priorities or decisions; ADR-002, 006, 007, 008, 011, 012 and 017 stand as Accepted | 2026-12-15 |
| T-0010 | Cargo workspace with `chromavel-core` (one test); shared lints in `[workspace.lints]`, `clippy.toml`, `rustfmt.toml`; toolchain pinned to Rust 1.100.1 with `wasm32-unknown-unknown` in `rust-toolchain.toml` | 2026-12-15 |
| T-0011 | pnpm workspace with `apps/web`, `packages/engine-client`, `packages/ui` (one test each); shared TypeScript (project references, strict), ESLint, Prettier and Vitest configuration; Node 26.15.0 and pnpm 12.29.0 pinned; held-back versions recorded as TD-21 and TD-22 | 2026-12-15 |
| T-0013 | `SECURITY.md` (GitHub private vulnerability reporting, enabled on the repository), `CODE_OF_CONDUCT.md` (Contributor Covenant 3.0), root `CONTRIBUTING.md`, `.editorconfig`, `.gitignore` | 2026-12-15 |
| T-0012 | Root `justfile` with `setup`, `build`, `check`, `fmt`, `fmt-check`, `lint`, `test-rust`, `test-web`; command table in the guidelines and `CLAUDE.md` lists the real commands and when the rest arrive. M1.1 verified: fresh clone passes `just setup` and `just check` | 2026-12-15 |
| T-0014 | CI workflows: Rust (format, Clippy, test, docs), TypeScript (types, lint, test), caching, least-privilege permissions | 2026-12-15 |
| T-0015 | `cargo deny` configuration with the license allow-list; `pnpm audit` step | 2026-12-15 |
| T-0016 | Crate dependency-direction check in CI | 2026-12-15 |
| T-0017 | Markdown link and anchor check for `docs/`, `README.md`, `CLAUDE.md` in CI | 2026-12-15 |
| T-0018 | Pull request template with the definition of done, including the SPEC-COL-001 review item; DCO sign-off check ([ADR-021](../architecture/technical-decisions.md#adr-021-developer-certificate-of-origin-for-contributions)); `CODEOWNERS`; branch protection | 2026-12-15 |
| T-0019 | Verify each gate by a deliberately failing change (then revert) | 2026-12-15 |
