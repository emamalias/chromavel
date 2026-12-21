# Milestones

**This is the source of truth for roadmap status.** Definitions live in the phase files; this table records order, dependencies and progress. Update it whenever a milestone changes state.

## Status values

| Status | Meaning |
| --- | --- |
| `Not started` | No work begun |
| `Spec ready` | All specifications for the milestone are approved and tasks are in the backlog |
| `In progress` | Implementation under way |
| `In review` | Implementation complete; acceptance criteria being verified |
| `Done` | Every acceptance criterion verified against a running build |
| `Blocked` | Cannot proceed; reason recorded under [Notes](#notes) |

A milestone may be marked `Done` only by following [development-guidelines.md](../development/development-guidelines.md#definition-of-done).

## Summary

| Release | Milestones | Done |
| --- | --- | --- |
| v0.1 (MVP) | 29 | 29 |
| v0.2 | 8 | 1 |
| v0.3 | 10 | 0 |
| v0.4 | 9 | 0 |
| v0.5 | 8 | 0 |
| v1.0 | 9 | 0 |
| v1.x | 11 | 0 |
| v2.x | 10 | 0 |

**Current milestone:** M3.14 (multiple artboards and pages), the second of v0.2, is `In progress`: SPEC-EDT-012 is approved (T-0264); the session's active page, the viewport per page and the `Pages` view model are built (T-0265); the page commands (T-0266), artboards in the engine (T-0267) and moving nodes between artboards (T-0268) are built as well; T-0269 – T-0271 are in the backlog. M3.13 (rulers, grid, guides, snapping, command palette), the first of v0.2, is done: rulers in five units, a layout grid and a pixel grid, guides dragged from the rulers and saved in the design, snapping of moves, resizes and drawing with smart guides and equal spacing, and the command palette on `Mod`+`K` (T-0255 – T-0263). Every milestone of v0.1 is done: M4.2 (basic adjustments), the last, adds exposure, temperature and tint, contrast, brightness, saturation and hue to images, in one Adjust section of the properties panel with resets, hold to compare and a layer badge, rendered alike on the canvas, in exports and by `chromavel export`. The v0.1 release itself waits for its exit criteria in [mvp-definition.md](../product/mvp-definition.md#exit-criteria): the MVP journeys on three browser engines (T-0090), the reference document's times (T-0091) and WebKit with CI (T-0215). **Next milestone:** M4.3 – M4.8.

## Phase 1 — [Foundation](phase-01-foundation.md)

| ID | Milestone | Release | Size | Depends on | Specification | Status |
| --- | --- | --- | --- | --- | --- | --- |
| M1.1 | Repository and workspace scaffold | v0.1 | S | — | Phase file | Done |
| M1.2 | Continuous integration and quality gates | v0.1 | S | M1.1 | Phase file | Done |
| M1.3 | WebAssembly pipeline and worker bootstrap | v0.1 | M | M1.1 | [SPEC-ENG-003](../specifications/engine/engine-bridge.md) | Done |
| M1.4 | Rendering spike | v0.1 | M | M1.3 | Phase file | Done |
| M1.5 | Application shell and design system base | v0.1 | M | M1.1 | [SPEC-EDT-010](../specifications/editor/application-shell.md) | Done |
| M1.6 | Headless CLI and golden-image harness | v0.1 | M | M1.4 | Phase file | Done |

## Phase 2 — [Core engine](phase-02-core-engine.md)

| ID | Milestone | Release | Size | Depends on | Specification | Status |
| --- | --- | --- | --- | --- | --- | --- |
| M2.1 | Document model | v0.1 | L | M1.1 | [SPEC-ENG-001](../specifications/engine/document-model.md) | Done |
| M2.2 | Ops, transactions and history | v0.1 | L | M2.1 | [SPEC-ENG-002](../specifications/engine/operations-and-history.md) | Done |
| M2.3 | Session and bridge protocol | v0.1 | L | M1.3, M2.2 | [SPEC-ENG-003](../specifications/engine/engine-bridge.md) | Done |
| M2.4 | Compositor | v0.1 | L | M1.4, M1.6, M2.1 | [SPEC-RND-001](../specifications/rendering/compositor.md) | Done |
| M2.5 | Image nodes and asset store | v0.1 | L | M2.4 | [SPEC-AST-001](../specifications/assets/local-asset-store.md) | Done |
| M2.6 | Vector shape rendering | v0.1 | M | M2.4 | [SPEC-VEC-001](../specifications/vector/basic-shapes.md) | Done |
| M2.7 | Text foundation | v0.1 | L | M2.6 | [SPEC-TYP-001](../specifications/typography/text-foundation.md) | Done |
| M2.8 | Project file format | v0.1 | M | M2.2, M2.5 | [SPEC-ENG-004](../specifications/engine/project-file-format.md) | Done |
| M2.9 | Hit testing and spatial queries | v0.1 | M | M2.1, M2.6 | [SPEC-ENG-005](../specifications/engine/hit-testing.md) | Done |

## Phase 3 — [Editor](phase-03-editor.md)

| ID | Milestone | Release | Size | Depends on | Specification | Status |
| --- | --- | --- | --- | --- | --- | --- |
| M3.1 | Viewport navigation | v0.1 | M | M1.5, M2.3, M2.4 | [SPEC-EDT-001](../specifications/editor/viewport-navigation.md) | Done |
| M3.2 | Tool system and input pipeline | v0.1 | M | M3.1 | [SPEC-EDT-003](../specifications/editor/tool-system.md) | Done |
| M3.3 | Selection | v0.1 | M | M3.2, M2.9 | [SPEC-EDT-002](../specifications/editor/selection-and-transform.md) | Done |
| M3.4 | Transform: move, resize, rotate | v0.1 | L | M3.3 | [SPEC-EDT-002](../specifications/editor/selection-and-transform.md) | Done |
| M3.5 | Creation tools: shapes, images, text placement | v0.1 | M | M3.2, M2.5, M2.6, M2.7 | [SPEC-EDT-004](../specifications/editor/creation-tools.md), [SPEC-VEC-001](../specifications/vector/basic-shapes.md) | Done |
| M3.6 | In-canvas text editing | v0.1 | L | M3.5 | [SPEC-TYP-002](../specifications/typography/text-editing.md) | Done |
| M3.7 | Layers panel | v0.1 | M | M3.3 | [SPEC-EDT-005](../specifications/editor/layers-panel.md) | Done |
| M3.8 | Properties panel | v0.1 | M | M3.3 | [SPEC-EDT-006](../specifications/editor/properties-panel.md) | Done |
| M3.9 | Alignment and distribution | v0.1 | S | M3.4 | [SPEC-EDT-007](../specifications/editor/alignment-and-distribution.md) | Done |
| M3.10 | Clipboard, shortcuts and context menus | v0.1 | M | M3.3, M2.8 | [SPEC-EDT-008](../specifications/editor/clipboard-shortcuts-and-context-menus.md) | Done |
| M3.11 | Project lifecycle and local storage | v0.1 | L | M1.5, M2.8 | [SPEC-EDT-009](../specifications/editor/project-lifecycle.md) | Done |
| M3.12 | Raster export: PNG and JPEG | v0.1 | M | M2.5, M2.6, M2.7 | [SPEC-EXP-001](../specifications/export/raster-export.md) | Done |
| M3.13 | Rulers, grid, guides, snapping, command palette | v0.2 | L | M3.4, M3.10 | [SPEC-EDT-011](../specifications/editor/rulers-guides-snapping.md) | Done |
| M3.14 | Multiple artboards and pages | v0.2 | M | M3.11 | [SPEC-EDT-012](../specifications/editor/artboards-and-pages.md) | In progress |

## Phase 4 — [Photo editing](phase-04-photo-editing.md)

| ID | Milestone | Release | Size | Depends on | Specification | Status |
| --- | --- | --- | --- | --- | --- | --- |
| M4.1 | Adjustment pipeline | v0.1 | L | M2.5 | [SPEC-IMG-001](../specifications/image-processing/adjustment-pipeline.md) | Done |
| M4.2 | Basic adjustments | v0.1 | M | M4.1, M3.8 | [SPEC-IMG-001](../specifications/image-processing/adjustment-pipeline.md) | Done |
| M4.3 | Crop, straighten, resample | v0.2 | M | M4.1, M3.4 | SPEC-IMG-002 (planned) | Not started |
| M4.4 | Blend modes and isolated groups | v0.2 | M | M2.4 | SPEC-RND-002 (planned) | Not started |
| M4.5 | Detail filters and vignette | v0.2 | L | M4.1 | SPEC-IMG-003 (planned) | Not started |
| M4.6 | Presets and lookup-table filters | v0.2 | M | M4.2 | SPEC-IMG-004 (planned) | Not started |
| M4.7 | Adjustment layers | v0.2 | L | M4.1, M4.4 | SPEC-IMG-005 (planned) | Not started |
| M4.8 | Tone tools, histogram, auto-enhance | v0.2 | M | M4.2 | SPEC-IMG-006 (planned) | Not started |

## Phase 5 — [Graphics and typography](phase-05-graphics-and-typography.md)

| ID | Milestone | Release | Size | Depends on | Specification | Status |
| --- | --- | --- | --- | --- | --- | --- |
| M5.1 | Gradients and stroke options | v0.3 | M | M2.6, M3.8 | SPEC-VEC-002 (planned) | Not started |
| M5.2 | Path model and pen tool | v0.3 | L | M2.6, M3.2 | SPEC-VEC-003 (planned) | Not started |
| M5.3 | Path editing and vector transforms | v0.3 | L | M5.2 | SPEC-VEC-004 (planned) | Not started |
| M5.4 | Boolean operations | v0.3 | L | M5.3 | SPEC-VEC-005 (planned) | Not started |
| M5.5 | Rich text and paragraph controls | v0.3 | L | M3.6 | SPEC-TYP-003 (planned) | Not started |
| M5.6 | Font management, uploads and catalog | v0.3 | L | M5.5 | SPEC-TYP-004 (planned) | Not started |
| M5.7 | Layer and text effects | v0.3 | M | M4.4, M4.5 | SPEC-RND-003 (planned) | Not started |
| M5.8 | Text on a path and curved text | v0.3 | L | M5.2, M5.5 | SPEC-TYP-005 (planned) | Not started |
| M5.9 | Pattern and image fills | v0.3 | M | M5.1 | SPEC-VEC-006 (planned) | Not started |
| M5.10 | Masks, clipping and image frames | v0.3 | L | M4.4, M5.2 | SPEC-RND-004 (planned) | Not started |

## Phase 6 — [Platform, templates and assets](phase-06-templates-and-assets.md)

| ID | Milestone | Release | Size | Depends on | Specification | Status |
| --- | --- | --- | --- | --- | --- | --- |
| M6.1 | Server foundation | v0.4 | L | M1.2 | SPEC-PLT-001 (planned) | Not started |
| M6.2 | Accounts and authentication | v0.4 | L | M6.1 | SPEC-PLT-002 (planned) | Not started |
| M6.3 | Cloud projects and versions | v0.4 | L | M6.2, M3.11 | SPEC-PLT-003 (planned) | Not started |
| M6.4 | Asset library | v0.4 | L | M6.3 | SPEC-AST-002 (planned) | Not started |
| M6.5 | Background jobs and server rendering | v0.4 | M | M6.1, M1.6 | SPEC-PLT-004 (planned) | Not started |
| M6.6 | Templates | v0.4 | L | M6.3, M6.5 | SPEC-AST-003 (planned) | Not started |
| M6.7 | Organizations, roles and permissions | v0.4 | L | M6.2 | SPEC-PLT-005 (planned) | Not started |
| M6.8 | Stock, icon and background sources | v0.4 | M | M6.4 | SPEC-AST-004 (planned) | Not started |
| M6.9 | Self-hosting, administration and quotas | v0.4 | L | M6.3 | SPEC-PLT-006 (planned) | Not started |

## Phase 7 — [Import and export](phase-07-import-export.md)

| ID | Milestone | Release | Size | Depends on | Specification | Status |
| --- | --- | --- | --- | --- | --- | --- |
| M7.1 | Export framework and WebP | v0.5 | M | M3.12, M3.14 | SPEC-EXP-002 (planned) | Not started |
| M7.2 | SVG import | v0.5 | L | M5.1, M5.2 | SPEC-EXP-003 (planned) | Not started |
| M7.3 | SVG export | v0.5 | M | M5.2 | SPEC-EXP-004 (planned) | Not started |
| M7.4 | PDF export | v0.5 | L | M5.1, M5.5 | SPEC-EXP-005 (planned) | Not started |
| M7.5 | GIF export | v0.5 | S | M7.1 | SPEC-EXP-006 (planned) | Not started |
| M7.6 | PSD import | v0.5 | XL | M4.4, M4.7, M5.10 | SPEC-EXP-007 (planned) | Not started |
| M7.7 | Extended raster formats | v0.5 | M | M2.5 | SPEC-EXP-008 (planned) | Not started |
| M7.8 | PSD export | v0.5 | L | M7.6 | SPEC-EXP-009 (planned) | Not started |

## Phase 8 — [Advanced editing](phase-08-advanced-editing.md)

| ID | Milestone | Release | Size | Depends on | Specification | Status |
| --- | --- | --- | --- | --- | --- | --- |
| M8.1 | Raster layers and tiled storage | v1.0 | XL | M2.5, M2.2, M4.4 | SPEC-IMG-007 (planned) | Not started |
| M8.2 | Brush engine: brush, pencil, eraser | v1.0 | L | M8.1 | SPEC-IMG-008 (planned) | Not started |
| M8.3 | Pixel selections | v1.0 | L | M8.1 | SPEC-IMG-009 (planned) | Not started |
| M8.4 | Magic wand and color range | v1.0 | M | M8.3 | SPEC-IMG-010 (planned) | Not started |
| M8.5 | Raster masks | v1.0 | M | M8.2, M5.10 | SPEC-IMG-011 (planned) | Not started |
| M8.6 | Clone stamp and healing brush | v1.0 | L | M8.2 | SPEC-IMG-012 (planned) | Not started |
| M8.7 | Gradient tool, fill and eyedropper | v1.0 | M | M8.2, M5.1 | SPEC-IMG-013 (planned) | Not started |
| M8.8 | Free transform and compositing commands | v1.0 | L | M8.1, M3.4 | SPEC-IMG-014 (planned) | Not started |
| M8.9 | v1.0 hardening | v1.0 | L | Phases 1 – 8 | Phase file | Not started |

## Phase 9 — [Collaboration](phase-09-collaboration.md)

| ID | Milestone | Release | Size | Depends on | Specification | Status |
| --- | --- | --- | --- | --- | --- | --- |
| M9.1 | Sync model decision and prototype | v1.x | L | M6.3 | [SPEC-COL-001](../specifications/collaboration/collaboration-readiness.md) | Not started |
| M9.2 | Sharing links and project permissions | v1.x | M | M6.7 | SPEC-COL-002 (planned) | Not started |
| M9.3 | Comments | v1.x | M | M9.2 | SPEC-COL-003 (planned) | Not started |
| M9.4 | Version history | v1.x | M | M6.3 | SPEC-COL-004 (planned) | Not started |
| M9.5 | Real-time multiplayer editing | v1.x | XL | M9.1, M9.2 | SPEC-COL-005 (planned) | Not started |
| M9.6 | Team libraries and brand kits | v1.x | L | M6.6, M6.7 | SPEC-COL-006 (planned) | Not started |

## Phase 10 — [AI features](phase-10-ai-features.md)

| ID | Milestone | Release | Size | Depends on | Specification | Status |
| --- | --- | --- | --- | --- | --- | --- |
| M10.1 | Provider abstraction and task plumbing | v1.x | M | M6.5 | [SPEC-AI-001](../specifications/ai/provider-abstraction.md) | Not started |
| M10.2 | Background removal | v1.x | L | M10.1, M5.10 | SPEC-AI-002 (planned) | Not started |
| M10.3 | Upscaling and enhancement | v1.x | M | M10.1 | SPEC-AI-003 (planned) | Not started |
| M10.4 | Generative imaging | v1.x | L | M10.1, M8.3 | SPEC-AI-004 (planned) | Not started |
| M10.5 | Text and layout intelligence | v1.x | XL | M10.1, M6.6 | SPEC-AI-005 (planned) | Not started |

## Phase 11 — [Animation and video](phase-11-animation-video.md)

| ID | Milestone | Release | Size | Depends on | Specification | Status |
| --- | --- | --- | --- | --- | --- | --- |
| M11.1 | Animation model and evaluation | v2.x | XL | M8.9 | SPEC-ANI-001 (planned) | Not started |
| M11.2 | Timeline and keyframes | v2.x | L | M11.1 | SPEC-ANI-002 (planned) | Not started |
| M11.3 | Animation presets and transitions | v2.x | M | M11.2 | SPEC-ANI-003 (planned) | Not started |
| M11.4 | Animated export | v2.x | L | M11.1 | SPEC-ANI-004 (planned) | Not started |
| M11.5 | Video layers | v2.x | XL | M11.2, M11.4 | SPEC-ANI-005 (planned) | Not started |

## Phase 12 — [Desktop and ecosystem](phase-12-desktop-and-ecosystem.md)

| ID | Milestone | Release | Size | Depends on | Specification | Status |
| --- | --- | --- | --- | --- | --- | --- |
| M12.1 | Declarative extension packs | v2.x | M | M4.6, M6.6 | SPEC-PLG-001 (planned) | Not started |
| M12.2 | Sandboxed plugin runtime and API | v2.x | XL | M12.1 | SPEC-PLG-002 (planned) | Not started |
| M12.3 | Plugin management and registry | v2.x | L | M12.2, M6.9 | SPEC-PLG-003 (planned) | Not started |
| M12.4 | Desktop application | v2.x | L | M8.9 | SPEC-PLT-007 (planned) | Not started |
| M12.5 | Automation API and bulk generation | v2.x | L | M6.5 | SPEC-PLT-008 (planned) | Not started |

## Notes

Record blockers, scope changes and decisions that affect status here, newest first, with a date.

| Date | Milestone | Note |
| --- | --- | --- |
| 2026-12-22 | M3.14 | T-0266 done: `AddPage`, `DuplicatePage`, `RenamePage`, `DeletePage` and `ReorderPage` in the engine; the fixture `pages.chromavel`; scripts rendered by the CLI on the page they end on. Artboards (T-0267) are next |
| 2026-12-22 | M3.14 | T-0267 done: `AddArtboard`, `GoToArtboard`, copies of artboards beside their originals, the artboard tool, and the artboard labels that the select and artboard tools press and drag, in the engine. Moving nodes between artboards (T-0268) is next |
| 2026-12-22 | M3.14 | T-0268 done, the last of the engine's part: a node dragged by the pointer becomes a child of the artboard under its center, or of the page, and stays where it is on the screen; the recording `artboards.json`, the scene `artboards-reparent` and the times of T-14. Pages in the interface (T-0269) are next |
| 2026-12-22 | M3.14 | In progress (T-0265): the session's active page with `SetActivePage`, asked by everything that read the document's first page; the selection kept on it; a viewport per page; undo and redo showing the page they change; the `Pages` view model with its store. Nothing in the interface turns a page yet |
| 2026-12-21 | M3.14 | Spec ready: SPEC-EDT-012 created, completed and approved under the maintainer's standing instruction of 2026-12-16 (T-0264): no change to the document model, the ops or the file format, so no decision record; the session's active page with `SetActivePage`, followed by the canvas, the tools, the layers panel, guides, grids, snapping and the rulers, with a viewport remembered per page while the document is open, the selection kept on the active page and undo following its step; `AddPage`, `DuplicatePage`, `RenamePage`, `DeletePage` and `ReorderPage` over the existing page ops; the artboard tool on `A`, `AddArtboard` in catalog sizes at a free place, artboards duplicated beside their originals, `GoToArtboard`; artboard labels drawn by the interface in zones the engine computes, which lift KL-28 when built; top-level nodes reparented by their centers in every preview of a pointer move; a Pages section above the layers tree and a Page menu; the export dialog on the current artboard; the rulers keep page coordinates (SPEC-EDT-011's open question 6); its twenty open questions resolved; the checklist mapped to T-0265 – T-0271. |
| 2026-12-20 | M3.13 | Done (T-0255 – T-0263): the twelve acceptance criteria of SPEC-EDT-011 and the phase file's three verified against running code, natively and in Chromium and Firefox (`rulers-guides.spec.ts`, `snapping.spec.ts`, `command-palette.spec.ts`, `rulers-guides-a11y.spec.ts`, the pseudo-locale and shortcut tests, the overlay scenes, `snapping-performance.spec.ts`); `just size-check` holds. Snapping's share of a pointer event among 1,000 visible shapes is below the measurement's noise in Chromium (T-29) and within TR-1's 0.3 ms natively (T-17). Recorded: KL-50 – KL-52, TD-54, TD-55. WebKit waits for CI (T-0215). |
| 2026-12-20 | M3.13 | In progress (T-0256 – T-0262): guides in the model with their ops and the `guides` page member; the engine's `SetViewOptions`, `AddGuide`, `SetGuide`, `RemoveGuides` and `ClearGuides` with the `ViewOptions`, `Guides` and `Rulers` view models and the engine client's stores; the snapping service `session::snap` with equal spacing and smart guides, its performance test (TD-05 not triggered); snapping in the select tool's moves and resizes and in the creation tools, with `Mod` to suspend it and the smart guides above the tool's overlay; the layout grid and the pixel grid in the overlay, guides drawn across the canvas, dragged from a ruler with any tool and moved or removed with the select tool, snapped and rounded, with the `guide` readout; in the interface (T-0261), the View menu's toggles, units and snap-to commands with their shortcuts and announcements, the view options remembered per device, the rulers with their units corner, and the guides and grid settings dialogs; the command palette on `Mod`+`K` with its search (T-0262) |
| 2026-12-20 | M3.13 | Spec ready: SPEC-EDT-011 created, completed and approved under the maintainer's standing instruction of 2026-12-16 (T-0255): guides as page data with the ops `InsertGuide`, `RemoveGuide` and `SetGuideProps` and the additive page member `guides` (ADR-028); view options (rulers, unit, grids, guide visibility and lock, snapping) as editor state remembered per device; rulers drawn by the interface from the engine's scale, so the phase file's ruler deliverable is reworded; layout and pixel grids inside upright artboards; `session::snap` with a 6 CSS px threshold, equal spacing, smart guides and `Mod` to suspend, without the spatial index (TD-05 stays, triggered by its performance test); guide gestures owned by the session; the command palette on `Mod`+`K` over the command registry; its seventeen open questions resolved; the checklist mapped to T-0256 – T-0263. |
| 2026-12-20 | M4.2 | Done (T-0250 – T-0254), and with it every milestone of v0.1: the sixteen M4.2 acceptance criteria of SPEC-IMG-001 and the phase file's four verified against running code. The six adjustments' scenes match their references natively on Lavapipe and on WebGL2 in Chromium and Firefox; a parameter change reaches a frame in 4.2 ms at the 95th percentile natively and 19.5 ms in Chromium on a software adapter with all six on a 24 MP image (33 ms required); journey J2 passes by pointer and by keyboard in Chromium and Firefox, with `chromavel export` of the saved file equal to the editor's export within the cross-backend tolerance and "Reset all" giving the unadjusted export byte for byte. WebKit waits for CI (T-0215). |
| 2026-12-20 | M4.2 | In progress, specification ready: the M4.2 part of SPEC-IMG-001 completed and approved under the maintainer's standing instruction of 2026-12-16 (T-0250): six definitions in `adjust::basic` with exact, frozen formulas (contrast bounded, the hue as the W3C hue-rotation matrix), the unit `stops`, the canonical order as an insertion rule, `SetComparePreview` for hold to compare, resets, changed indicators, slider keys with `Escape` (KL-49 to be lifted), the list of unknown adjustments and the layer badge; no dither and one level kept (its open questions 4 and 10); the formulas judged on synthetic reference images (TD-53); T-0083 split into T-0251 – T-0254. |
| 2026-12-20 | M4.1 | Done (T-0244 – T-0249): every M4.1 acceptance criterion of SPEC-IMG-001 verified, natively on Lavapipe and in Chromium and Firefox; a parameter change reaches a frame in 4.9 ms at the 95th percentile natively (T-12, 33 ms required); ADR-014 accepted; `Escape` does not cancel a slider drag in the panel (KL-49, for M4.2); not verified: WebKit, which cannot be launched on the development machine and runs again with CI (T-0215); the next milestone is M4.2. |
| 2026-12-20 | M4.1 | In progress, specification ready: SPEC-IMG-001 completed for M4.1 and approved for that part under the maintainer's standing instruction of 2026-12-16 (T-0244): the adjustment stack on image nodes with JSON parameters, replaced whole by `ImagePatch` (TD-51); `AdjustmentDef` and its registry in `chromavel-render`, owned by the session (ADR-027); one fused pass per chain inside the image producer, on the mip level of the scale bucket, with visible regions above 4,096 texels (TD-52); 8-bit results without dithering, so that ADR-009's float intermediates, and tiled execution (TD-50), wait for the first multi-pass chain in M4.5; the proof adjustment `chromavel.test.invert` only in test-hooks builds, so that a production build of M4.1 registers no adjustment; unknown adjustments preserved, skipped and reported; one parameter set per definition for the properties panel; checklist mapped to T-0245 – T-0249. The M4.2 part of the specification stays Draft. |
| 2026-12-20 | M3.12 | Done (T-0239 – T-0243): fifteen of the sixteen acceptance criteria of SPEC-EXP-001 verified, natively and in Chromium and Firefox; the dialog's PNG equals the canvas at 1× and 2× with no pixel different, and the browser's PNG and JPEG equal `chromavel export` of the saved file; the 500-node design exports at 1× in 14 ms on the software adapter and in 460 ms from the click to the delivered file in Chromium, and a pan during a 4× export has no long task and a p95 latency of 27 ms; not verified: WebKit, which cannot be launched on the development machine (T-0215) |
| 2026-12-20 | M3.12 | In progress: SPEC-EXP-001 completed and approved under the maintainer's standing instruction of 2026-12-16 (T-0081): `Export` as a submitted command whose task the session owns and the engine worker steps, with a snapshot of the document, tiles of 2,048 px stitched into one buffer, progress and cancellation; PNG and JPEG encoders in `chromavel-imaging` and the exporter registry in `chromavel-engine` (ADR-026), JPEG through `jpeg-encoder`; encoding in a worker of its own per export; limits of 16,384 px per side and 64 Mpx (KL-46); a lost device fails the export (KL-47); a rough size estimate (KL-48); the dialog generated from the exporters' option schemas; `chromavel export`; row streaming to the encoder left as TD-49; T-0081 split into T-0239 – T-0243. |
| 2026-12-20 | M3.11 | Done (T-0231 – T-0238, T-0176, T-0206): fourteen of the fifteen acceptance criteria of SPEC-EDT-009 verified, natively and in Chromium and Firefox; a stored 500-node design draws its first complete frame 253 ms after navigation, and ten saves of it cause no long task and no missed frame in Chromium; not verified: WebKit, which cannot be launched on the development machine and runs again with CI (T-0215); the reference document's times wait for T-0091; the next milestone is M3.12. |
| 2026-12-19 | M3.11 | Spec ready: SPEC-EDT-009 written and approved under the maintainer's standing instruction of 2026-12-16 (T-0065): projects stored as `projects/<id>/document.json` in the Origin Private File System beside the shared asset store, with an index in IndexedDB, all written in the job worker; atomic saves by a flushed partial file moved into place; autosave from the new `DocumentDirty` event 1 s after the last change and at most 5 s after the first; a Web Lock per project with take-over, and a save sequence claimed before every write, so that two tabs cannot overwrite each other; a storage banner with "Download a copy"; `.chromavel` files built and read in the job worker by the engine's code (`ProjectWriter`, additive); the home screen with thumbnails, the new-design dialog with a preset catalog, custom sizes and "From image"; recovery from the last autosave; engine notices and the missing-image icon (T-0176, T-0206) folded in; OQ-17 resolved by measurement in Chromium and Firefox, with the per-browser table in KL-03; T-0080 split into T-0231 – T-0238; KL-44 and KL-45 added. |
| 2026-12-19 | M3.10 | Done (T-0225 – T-0229, T-0146): eleven of the twelve acceptance criteria of SPEC-EDT-008 verified, natively and in Chromium and Firefox; copying 500 nodes takes 9.3 ms in Chromium; not verified: WebKit, which cannot be launched on the development machine and runs again with CI (T-0215); the next milestone is M3.11. |
| 2026-12-19 | M3.10 | Spec ready: SPEC-EDT-008 written and approved under the maintainer's standing instruction of 2026-12-16 (T-0064): the copied nodes as a fragment, an envelope around the `document.json` of SPEC-ENG-004 with asset entries and without asset bytes, carried in `text/html` beside plain text and a PNG picture; the query `SerializeSelection` and the submitted command `Paste { content, placement }` (new IDs, back into the source parents with 16-unit offsets, `InPlace`, `At`), with a `CheckAssets` job, all additive to the protocol; asynchronous clipboard writes, `paste` events for `Mod`+`V`, and the tab's internal clipboard as fallback; images and plain text from other applications, HTML never interpreted; the complete shortcut map with platform variants and the reference dialog generated from the registry; the canvas's context menus as registry menus with the engine query `GetContextTarget`, and the layers menu extended; 20 ms natively and 100 ms in Chromium for copying 500 nodes; T-0079 split into T-0225 – T-0229, T-0146 (Undo and Redo menu items) placed before T-0227; KL-40 – KL-43 added. |
| 2026-12-19 | M3.9 | Done (T-0221 – T-0224): seven of the nine acceptance criteria of SPEC-EDT-007 verified, natively and in Chromium and Firefox; not held: `Align` on 1,000 shapes answers in 17 – 28 ms in Chromium against TR-1's 16 ms, as `MoveBy` does (TD-48, for T-0216), and WebKit, which cannot be launched on the development machine, runs again with CI (T-0215); the next milestone is M3.10. |
| 2026-12-19 | M3.9 | Spec ready: SPEC-EDT-007 written and approved under the maintainer's standing instruction of 2026-12-16 (T-0221): `Align { alignment }` and `Distribute { axis }` as registered commands resolving to `SetProps` ops through `Plan::ops`, additive to the protocol; bounds from the box of SPEC-EDT-002 FR-22, without the stroke (KL-38); locked nodes are anchors and alone form the reference, a single node is aligned to its artboard; distribution by equal gaps between fixed nodes; no history step when nothing moves; availability reported as error codes in `SelectionState.arrange`; eight registry commands with `Alt` shortcuts, an Arrange submenu and an alignment bar at the top of the properties panel; 8 ms for 1,000 nodes natively; T-0078 split into T-0222 – T-0224; KL-37 – KL-39 added. |
| 2026-12-19 | M3.8 | Done (T-0211, T-0217 – T-0220, T-0105, T-0205): every acceptance criterion of SPEC-EDT-006 verified; the panel follows a drag at under 10 updates a second with 60 fps held, and a canvas click reaches it in 41 – 45 ms at the 95th percentile on a developer machine; axe runs in Chromium only (TD-28); CI is still paused at the maintainer's request, to be restored by T-0215; the next milestone is M3.9. |
| 2026-12-19 | M3.8 | Spec ready: SPEC-EDT-006 written, completed and approved under the maintainer's standing instruction of 2026-12-16 (T-0211): the panel's sections generated from parameter-set schemas registered in the engine (layout, appearance, rectangle, polygon, star, text, fill, stroke); the selection's common and mixed values in the `Selection` view model, computed eagerly (SPEC-ENG-003 open question 2 resolved); edits through the new `SetParam` command, previewed inside client interactions, all protocol additions additive; number fields with arithmetic, stepping and scrubbing, a color field with a picker and recent colors; panel updates throttled during gestures; panel resizing and the remembered layout in a `localStorage` preferences store (T-0105) and last-used styles per creation tool (T-0205) specified there; KL-33 – KL-36 recorded; T-0077 split into T-0217 – T-0220. |
| 2026-12-19 | M3.7 | Done (T-0063, T-0212 – T-0214): every acceptance criterion of SPEC-EDT-005 verified; drag and drop by pointer and keyboard (the keyboard drag from the row's drag button); the drop-time expansion waits past React Aria's drop window (TD-46); TR-1's click time and TR-3's patch time with 5,000 nodes are reported, not held, as the engine's round trip alone is about 22 ms (TD-47, T-0216); CI is paused at the maintainer's request, to be restored by T-0215; the next milestone is M3.8. |
| 2026-12-19 | M3.7 | Spec ready: SPEC-EDT-005 written, completed and approved under the maintainer's standing instruction of 2026-12-16 (T-0063): the tree bound to `LayerTree` and `Selection` on React Aria Components' `Tree`, virtualized; selection both ways with reveal; row buttons, renaming, a context menu, and drag and drop with a keyboard mode; eleven registry commands on existing engine commands, so no engine or protocol change; the expanded rows are not saved (KL-32); panel resizing moved to M3.8 (T-0105); SPEC-EDT-006 split off as T-0211; checklist mapped to T-0212 – T-0214. |
| 2026-12-18 | M3.6 | Done (T-0062, T-0207 – T-0209, T-0191): every acceptance criterion of SPEC-TYP-002 verified, the IME criterion on T-14 as its open question 6 allows; ADR-025 accepted, OQ-23 closed; the outlined wordmark and the artboard's soft shadow (T-0191); the manual IME matrix stays T-0210; on CI the typing latency is reported, not held (TD-44); the next milestone is M3.7. |
| 2026-12-18 | M3.5 | Done (T-0201 – T-0204): every acceptance criterion of SPEC-EDT-004 verified; T-0201 – T-0203 landed together in one pull request because the engine's new tools fail the editor's pseudo-locale and snapshot tests until the rail names them (maintainer's standing instruction, 2026-12-16); T-0191 (wordmark, artboard shadow) moved to M3.6; the next milestone is M3.6. |
| 2026-12-17 | M3.5 | In progress: SPEC-EDT-004 written and approved under the maintainer's standing instruction of 2026-12-16 (T-0061): six creation tools, one target and order rule shared with `ImportImage`, the tool lock, `Enter` placement, images by picker, drop and paste; last-used styles per tool moved to M3.8 (T-0205) and the missing-image icon to M3.11 (T-0206); T-0074 split into T-0201 – T-0204. |
| 2026-12-17 | M3.3 | In progress: SPEC-EDT-002 completed for selection and approved under the maintainer's standing instruction of 2026-12-16 (T-0192): the scope derived from the selection, `Alt`-click select-behind, keyboard selection through the select tool, `SelectAll`; the selection's common and mixed values moved to M3.8; artboards not clickable on the canvas until M3.14 (KL-28). |
| 2026-12-17 | M3.3 | Done (T-0193 – T-0195): every M3.3 acceptance criterion of SPEC-EDT-002 verified; the Edit menu with Select all and Deselect all, `Tab` kept on the canvas only with a selection, selection announcements; the next milestone is M3.4. |
| 2026-12-17 | M3.2 | Done (T-0177): the compositor's golden scenes run in Chromium and Firefox through the editor's live session (scene scripts replayed as commands, exact views, the frame read back by a test-hooks capture), within the cross-backend tolerance; a lost WebGL2 context is recovered by the engine worker; the M1.4 rendering spike and the compositor harness are removed (TD-24, TD-35, TD-37, TD-42), which takes 32 kB Brotli from the release engine. Every M3.2 acceptance criterion was verified in T-0178 – T-0180. |
| 2026-12-17 | M3.2 | In progress: SPEC-EDT-003 implemented (T-0180): the canvas forwards raw pointer and key input to the engine's tools and shows their cursor; the tool rail and `H` select the hand, which pans with a drag, Space and the middle button; focus in a text field keeps keys from the canvas; remote transactions keep an active interaction's preview (SPEC-COL-001 step 8). All eight acceptance criteria verified. T-0177 remains. |
| 2026-12-17 | M3.2 | In progress: the overlay pass (T-0179): tools draw rectangles and lines over the document at device-pixel precision, never exported, and an overlay change redraws without new content. |
| 2026-12-17 | M3.2 | In progress: the engine's tool system (T-0178): input reaches registered tools through the gesture recognizer; Escape and cancelled pointers restore the document; the hand tool pans with Space and the middle button; recorded input replays identically natively and in WebAssembly; 0.09 ms per event on 1,000 nodes. |
| 2026-12-17 | M3.2 | Spec ready: SPEC-EDT-003 written, completed and approved under the maintainer's standing instruction of 2026-12-16 (T-0060): gestures recognized in the engine (4 px threshold, 8 px for touch, click series); tools registered as instances with temporary triggers (Space, middle button); Escape and cancelled pointers revert in the session; the hand tool replaces the host's pan drag; the cursor in a `Tool` view model; overlay rectangles and lines on the quad pipeline; input scripts; the text-input proxy approach for OQ-23; checklist mapped to T-0178 – T-0180. |
| 2026-12-17 | M3.1 | Done: golden scenes at 37% and 333% (T-0175); every acceptance criterion verified. The compositor's browser goldens through the session and the removal of the rendering spike and its harness moved to T-0177 (TD-24, TD-35, TD-37, TD-42). |
| 2026-12-17 | M3.1 | OQ-04 resolved: input reaches the screen in 40 ms (Chromium) and 34 ms (Firefox) at the 95th percentile through the worker, within NFR-02; ADR-005 accepted (T-0023). |
| 2026-12-17 | M3.1 | Zoom from the keyboard, the View menu and the status bar's zoom field and menu; the arrow and page keys pan the focused canvas, which is a described `application` for assistive technology (T-0174, SPEC-EDT-001 T-7, T-11). |
| 2026-12-17 | M3.1 | Wheel, trackpad pinch, Space-drag, middle-button and two-finger touch zoom and pan the canvas, without zooming or scrolling the page (T-0173, SPEC-EDT-001 T-12). |
| 2026-12-17 | M3.1 | The editor draws: its canvas moves to the engine's worker, which draws on animation frames and recovers from a lost device; canvas size, pixel ratio and the theme's pasteboard reach the engine; the editor opens a new design fitted to the canvas (T-0172, SPEC-EDT-001 T-8). |
| 2026-12-16 | M3.1 | In progress: the engine's viewport, its commands, normalized input and the `Viewport` view model (T-0171), with SPEC-EDT-001 T-1 – T-6. |
| 2026-12-16 | M3.1 | Spec ready: SPEC-EDT-001 reviewed, completed and approved under the maintainer's standing instruction of 2026-12-16 (T-0070): screen space in CSS px; the canvas transferred to the worker and drawn on its animation frames; normalized `Wheel`, `Pinch` and `Pan` input interpreted by the engine; the editor opens a new design until M3.11; the hand tool moved to M3.2; fit shortcuts on Shift + digits; latency measured with `Host::now_ms` and `FrameStats`; checklist mapped to T-0171 – T-0175 and T-0023. |
| 2026-12-16 | M2.9 | Done: SPEC-ENG-005 steps 1 – 3 (T-0053, T-0054, T-0170). Every acceptance criterion was verified against the unit tests T-1 – T-11, the T-12 property test (10,000 cases in release, compared with a brute-force filter, order included), and T-14: a worst-case point query on 1,002 nodes took about 140 µs in release against the 0.5 ms budget. M2.9 is the last milestone of phase 2. |
| 2026-12-16 | M2.9 | Spec ready: SPEC-ENG-005 written, completed and approved under the maintainer's standing instruction of 2026-12-16 (T-0053): geometry hit tests in `chromavel-core::hit` computed in local space; hidden and locked nodes transparent to hits; artboards hit behind their content and entered at top scope; rectangle queries by visual bounds clipped by clipping artboards; no bridge query (ADR-017); checklist mapped to T-0054 and T-0170. |
| 2026-12-16 | M2.7 | Done: SPEC-TYP-001 steps 1 – 13 in #83 – #88 (T-0050, T-0160 – T-0164). Verified against running code: the five text goldens (Latin paragraphs, scripts, missing family and glyph, 25% and 800%) on Lavapipe and, pixel-identical to the references, in Chromium and Firefox through `/dev/compositor` (WebKit in CI); glyph positions of the corpus equal natively and in WebAssembly (T-10); wrapping, re-wrapping on width change, fallback, missing-glyph boxes, substitutions and geometry by the unit tests; 20,000 fuzz cases of random text, widths and damaged fonts without a panic in release; the engine at 1,520.9 kB Brotli of its 3,000 kB budget. |
| 2026-12-16 | M2.6 | Done: SPEC-VEC-001 steps 1 – 10 in #79 – #82 (T-0048, T-0157 – T-0159). Verified against running code: the four shape goldens on Lavapipe and in browsers, settled rasters equal to direct rasterization at 10%, 100%, 800% and 6,400% (T-8), no rasterization while the scale changes (T-9), visible regions for oversized shapes (T-10), 500 shapes refined in 20.8 ms natively, shape changes with undo through the session. Open: the 30 fps criterion on the reference document, which needs text (M2.7) and is measured with T-0091. |
| 2026-12-16 | M2.6 | Spec ready: SPEC-VEC-001 reviewed, completed and approved under the maintainer's standing instruction of 2026-12-16 (T-0049): straight-alpha colors to the rasterizer, settling from the screen scale between frames, a per-frame texel budget, visible regions on a 256-texel grid, `ProduceRequest` for producers; checklist mapped to T-0157 – T-0159. |
| 2026-12-16 | M2.6 | In progress: the OQ-02 spike (T-0048) measured `tiny-skia` and `vello_cpu` behind the `Rasterizer` trait natively and in WebAssembly; `vello_cpu` chosen under the maintainer's standing instruction of 2026-12-16 (ADR-024), ADR-004 accepted. Only `vello_cpu` meets SPEC-VEC-001 TR-2 in the production WebAssembly profile (186 ms against 429 ms for 500 shapes; 83 ms with `simd128`). |
| 2026-12-16 | M2.5 | In progress: SPEC-AST-001 reviewed, completed and approved under the maintainer's standing instruction of 2026-12-16 (T-0047): host requests as a session outbox with `ImportAsset` and `DecodeImage` jobs (ADR-023), the `image` crate for decoders, the mip chain built in the decode job, Rust decoding only, live assets computed; checklist mapped to T-0151 – T-0155. |
| 2026-12-16 | M2.5 | Done: SPEC-AST-001 steps 1 – 11 in #74 – #78 (T-0151 – T-0155). Every acceptance criterion verified against running code: deduplication natively and through the job worker in Chromium and Firefox; the EXIF corpus; the fuzz test at 20,000 cases and corrupt files in browsers; the image goldens at 25%, 100% and 400% on Lavapipe and in browsers; a 24 MP JPEG imported in 0.25 s natively with at most 6.4 ms on the engine thread, and ten 24 MP imports at a 197 MiB peak with no pixels retained. The browser timing on the reference laptop is part of T-0091. |
| 2026-12-16 | M2.4 | Done: SPEC-RND-001 steps 1 – 14 in #69 – #73 (T-0147 – T-0150, T-0046). Every acceptance criterion of SPEC-RND-001 and the phase file verified against running code: golden scenes on Lavapipe, on WebGL2 in Chromium and Firefox and on WebGPU in Chromium; the CLI's export equal to the browsers'; invalidation, idle frames, the cache budget and device-loss recovery in GPU tests; T-12 at 0.23 ms per frame on a desktop GPU (the reference laptop was not available). The editor canvas attaches the renderer in M3.1. |
| 2026-12-16 | M2.4 | In progress: steps 1 – 7 of SPEC-RND-001 (T-0147): renderer core, scene build, rectangle producer, artboards, clipping, isolation; golden scenes T-1 – T-6 on Lavapipe. |
| 2026-12-16 | M2.4 | Spec ready: SPEC-RND-001 reviewed, completed and approved under the maintainer's standing instruction of 2026-12-16 (T-0045): 8-bit targets in M2.4 (float intermediates with M4.1), a swatch atlas for solid colors, the rectangle producer until M2.6 (TD-34), browser goldens through `/dev/compositor`, the editor canvas left to M3.1 and the spike kept until then (TD-35); checklist mapped to T-0147 – T-0150 and T-0046. |
| 2026-12-16 | M2.3 | Done: steps 7 – 16 of SPEC-ENG-003 in #55 – #66 (T-0130, T-0134 – T-0143, T-0145) and the closing pull request (T-0144), with SPEC-COL-001 steps 4 and 6. Every M2.3 acceptance criterion of SPEC-ENG-003 and the phase file verified against running code: the shared script natively, in WebAssembly and in Chromium and Firefox through the worker; the browser budgets (round trip 0.07 – 0.20 ms, rename patch 245 bytes); the development panel `/dev/engine`. The Undo and Redo menu items of SPEC-ENG-002 section 8 are not in M2.3's scope and move to T-0146. |
| 2026-12-16 | M2.3 | Spec ready: SPEC-ENG-003 approved for the M2.3 scope (T-0044) with the maintainer's decisions on open questions 4 – 7 (document data in op format, selection with IDs and bounds only, observers see committed transactions, a remote transaction cancels an active interaction); SPEC-COL-001 approved for its M2.3 part; checklist mapped to T-0134 – T-0144 and T-0130. |
| 2026-12-16 | M2.2 | Done: steps 1 – 12 of SPEC-ENG-002 in #39 – #52 (T-0118 – T-0128, T-0127, T-0131 – T-0133) and the closing pull request (T-0129), with SPEC-COL-001 steps 1 – 3 and 5; op format version 1 approved by the maintainer; the core remote apply now, its session wrapper with M2.3 (T-0044). Every acceptance criterion of SPEC-ENG-002 and the phase file verified: the mutators are crate-private and only transactions are public; T-1, T-2, T-3, T-9 and COL-001 T-5 at 10,000 cases in the CI release run; T-4 for every error code; T-6 with 500 updates; T-8 eviction and NFR-35; T-10 per property class; T-11 at 0.12 ms apply and 0.13 ms undo for 1,000 nodes in a local release build (budget 2 ms); TR-3 history accounting exact on its workload (budget 10%); COL-001 T-3 identical natively and in WebAssembly. Open: FR-10 net no-ops are recorded (TD-32); SPEC-COL-001 step 4 waits for the session. |
| 2026-12-16 | M2.1 | Done: SPEC-ENG-001 reviewed and approved with SPEC-ENG-002 and the M2.1–M2.2 scope of SPEC-COL-001 (T-0040, #28); text bounds through a `TextExtents` provider and ranged `EditText`, by the maintainer's decision. Steps 1 – 10 in #29 – #37 and the closing pull request (T-0108 – T-0117). Every acceptance criterion of SPEC-ENG-001 and the phase file verified: unit tests T-1 – T-4, T-9, T-10; property tests T-5 and T-6 (512 cases) passing locally and in CI; T-7 at 1.4 ms for 10,020 nodes in a local release build (budget 5 ms), after replacing SipHash with an ID hasher (TD-31); WebAssembly build and Clippy for `chromavel-core`; `cargo doc` without warnings. |
| 2026-12-15 | M1.4 | Done, closed by the maintainer without the device runs of T-0097 (no macOS, Windows or phone available); they continue as T-0107. ADR-003 accepted, and ADR-005's rendering half, on the Linux evidence of the spike report. Open: "The confirmation criteria in ADR-003 are met" stays unticked, since Safari and a second operating system are not verified. |
| 2026-12-15 | M1.5 | Done: steps 5 – 10 in pull requests #18 – #23; every acceptance criterion of SPEC-EDT-010 and the phase file verified against the running build in Chromium, Firefox and WebKit (WebKit through Playwright's container locally, natively in CI). Open: the first visual snapshot baselines (T-0106), taken by the manual workflow once it is on `main`; Firefox axe gap TD-28; new limitation KL-19. Size: application JavaScript and CSS 166.0 kB Brotli of 350 kB (NFR-11). |
| 2026-12-15 | M1.5 | In progress: steps 1 – 4 merged (#14 – #17: message catalog, design tokens and themes, base components); step 5 (router and screens) in review. |
| 2026-12-15 | M1.5 | Spec ready: SPEC-EDT-010 approved with every open-question proposal accepted; checklist mapped to T-0098 – T-0104 (reusing T-0031 – T-0033); panel resizing deferred to M3.7 and M3.8 (T-0105). |
| 2026-12-15 | M1.3 | Done, closed by the maintainer. All tasks merged (#5 – #10); every M1.3 checklist step of SPEC-ENG-003 verified. Open: the manual Safari check (T-0096; WebKit passes T-11 and T-12 in CI), so "Works in Chrome, Firefox and Safari" stays unticked; the 500 ms ready target on the reference laptop is measured with the MVP performance verification (T-0091). |
| 2026-12-15 | M1.3 | Baselines (pull request #10). Size: engine 124.2 KiB raw, 44.1 kB Brotli (NFR-10 budget 3 MB); application JavaScript and CSS 63.2 kB Brotli (NFR-11 budget 350 kB). Time to `ready`, headless, measured by T-11 on the CI runner (ubuntu-24.04): Chromium 91.5 ms, Firefox 190 ms, WebKit 137 ms; on a development machine: Chromium 27.5 ms, Firefox 55 ms. Not measured on the reference laptop (TR-7). Edit-to-reload with `just dev`: about 2.5 s. Remaining for M1.3: the manual Safari check. |
| 2026-12-15 | M1.3 | Worker bootstrap (T-0021) in review. T-11 and T-12 pass in Chromium and Firefox locally and in WebKit in the Playwright 1.65.1 container; Safari itself is not yet checked by hand. Headless time to `ready` on a development machine (not the reference laptop): Chromium 24 ms, Firefox 59 ms. Release engine 118.0 KiB raw, 41.0 KiB Brotli. |
| 2026-12-15 | M1.3 | Spec ready: SPEC-ENG-003 approved for its M1.3 scope; protocol types live in `chromavel-engine`, created in M1.3. The input-latency spike (T-0023) moves to M3.1, where ADR-005 and OQ-04 already place that measurement. |
| 2026-12-15 | M1.2 | Done. Each gate was shown to fail in CI on a deliberately broken change (draft pull request #2, closed): rustfmt, Clippy, Rust test, rustdoc, Prettier, ESLint, type check, Vitest, crate dependency direction, broken link, broken anchor, GPL crate, GPL npm package, unsigned commit. Clean runs take under a minute per job. Branch protection on `main` requires the five CI checks. |
| 2026-12-15 | M1.2 | Scope change: the static-site build artifact moves to M1.3 (T-0093), because `apps/web` has no build until the WebAssembly pipeline and Vite setup exist. |
| 2026-12-15 | — | Roadmap created. No implementation started. |
