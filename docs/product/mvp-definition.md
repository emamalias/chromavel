# MVP Definition (v0.1)

## Purpose

The MVP exists to prove one thing: **a Rust editing engine compiled to WebAssembly and a React editor can work together well** — fast, correct, undoable, and with a document format that will survive future features.

It is a real, usable editor for simple designs, but its scope is chosen to exercise every architectural seam at least once:

| Seam | Exercised by |
| --- | --- |
| Engine ↔ UI bridge | Every command, the layers and properties panels |
| Document model and ops | Images, text, shapes, groups, undo and redo |
| GPU compositor | Rendering all node kinds, zoom, HiDPI |
| Vector and text rasterization | Shapes and text |
| Non-destructive image pipeline | Basic adjustments |
| Persistence | Save, autosave, reopen, migration scaffold |
| Headless rendering | PNG and JPEG export, golden-image tests, CLI |

## Scope

The MVP consists of these milestones. Their definitions are in the phase files; their status is in [milestones.md](../roadmap/milestones.md).

| Milestones | Phase | Delivers |
| --- | --- | --- |
| M1.1 – M1.6 | [1 Foundation](../roadmap/phase-01-foundation.md) | Repository, CI, WASM pipeline, rendering spike, app shell, headless test harness |
| M2.1 – M2.9 | [2 Core engine](../roadmap/phase-02-core-engine.md) | Document model, ops and history, bridge, compositor, images, shapes, text, file format, hit testing |
| M3.1 – M3.12 | [3 Editor](../roadmap/phase-03-editor.md) | Viewport, tools, selection, transforms, creation, text editing, layers, properties, alignment, clipboard and shortcuts, projects, export |
| M4.1 – M4.2 | [4 Photo editing](../roadmap/phase-04-photo-editing.md) | Adjustment pipeline and the six basic adjustments |

### User-visible capabilities

| Capability | Included | Features |
| --- | --- | --- |
| Create a project | New-document dialog with custom dimensions and size presets; local project list | PL-03, PL-12, TP-08 |
| Canvas | One artboard on a pasteboard, solid or transparent background, zoom and pan | ED-01, ED-03, LY-05 |
| Images | Import PNG, JPEG, WebP and GIF (first frame) by file picker, drag and drop, or paste | LY-01, AS-01 |
| Text | Add and edit text in place; family from the bundled set, size, weight, italic, color, alignment; wrapping in a fixed-width box | LY-02, TY-01, TY-05, TY-11 |
| Shapes | Rectangle (with corner radius), ellipse, line, polygon, star; solid fill and stroke | LY-03, VG-01, VG-07 |
| Select and transform | Click, shift-click, marquee; move, resize, rotate, flip, nudge; proportional and from-center modifiers | ED-06, ED-07, ED-08, PH-02 |
| Layers | Panel with reorder, rename, group, ungroup, lock, hide, duplicate, delete; opacity | ED-14, ED-15, ED-16, LY-06 – LY-09, LY-13 |
| Alignment | Align and distribute selection, align to artboard | ED-09 |
| History | Unlimited-depth undo and redo within memory limits, interactions coalesced | ED-10 |
| Clipboard and shortcuts | Cut, copy, paste, duplicate; standard shortcuts; context menus | ED-11, ED-12, ED-13 |
| Image adjustments | Brightness, contrast, exposure, saturation, hue, temperature and tint; non-destructive, resettable | PH-03 – PH-06 |
| Save and reopen | Autosave to browser storage; save and open `.chromavel` files | IO-13, PL-12 |
| Export | PNG (with transparency) and JPEG (quality setting), scale factor 0.5× to 4× | IO-01, IO-02, IO-11, IO-12 |

### Explicitly not in the MVP

| Excluded | Why | Arrives |
| --- | --- | --- |
| Accounts, cloud storage, any server | Not needed to prove the engine; local-first covers save and reopen ([ADR-012](../architecture/technical-decisions.md#adr-012-the-mvp-is-local-first-with-no-backend)) | M6.x |
| Multiple artboards and pages | UI complexity; model already supports them | M3.14 |
| Rulers, grid, guides, snapping | Valuable but not architectural proof | M3.13 |
| Crop | Needs dedicated interaction design | M4.3 |
| Blend modes, effects, masks | Extend the compositor after it is proven | M4.4, M5.7, M5.10 |
| Gradients, pen tool, paths | Phase 5 | M5.x |
| Mixed text styles, font upload, font catalog | Phase 5 | M5.5, M5.6 |
| Right-to-left and complex-script *editing* | Rendering works through the shaping library; caret behavior is verified only for left-to-right scripts in the MVP | M5.5 |
| Templates and asset library | Need the platform | M6.x |
| SVG, PDF, WebP, PSD | Phase 7 | M7.x |
| Brushes and pixel tools | Need raster layers | M8.x |
| Plugins, AI, collaboration, animation | Later phases | 9 – 12 |

## Exit criteria

The MVP is released when all of the following are verified. Each item is checked against a running build, not inferred from code.

### Functional

- [ ] All milestones listed above are `Done` in [milestones.md](../roadmap/milestones.md) with their acceptance criteria verified.
- [ ] The reference journey passes as an automated end-to-end test: create a 1080 × 1080 document → import a photo → adjust exposure and saturation → add a heading and a rectangle → align them → group → undo five times → redo five times → save → reload the page → reopen → export PNG → exported image matches the golden image.
- [ ] A document saved by the web app renders identically through the CLI.
- [ ] Every action available by pointer is available by keyboard.

### Quality

- [ ] All MVP rows of [non-functional-requirements.md](non-functional-requirements.md) are met and measured in CI or by the documented manual procedure.
- [ ] Works on current Chrome, Edge, Firefox and Safari, on WebGPU where available and on the WebGL2 fallback.
- [ ] No known data-loss defects. A killed tab loses at most the configured autosave interval.
- [ ] Automated accessibility checks pass for the application shell and panels.

### Architecture

- [ ] The UI contains no document logic: the same end-to-end journey can be driven through the engine API in a headless test.
- [ ] Every ADR marked "pending spike" that the MVP depends on is `Accepted` or replaced ([technical-decisions.md](../architecture/technical-decisions.md)).
- [ ] File format version 1 is documented and a migration test fixture exists.
- [ ] [technical-debt.md](../tasks/technical-debt.md) and [known-limitations.md](../tasks/known-limitations.md) reflect the shipped state.

## What "done well" looks like

- Dragging twenty selected objects on a 4K artboard holds 60 fps on an integrated GPU.
- Dragging an exposure slider on a 24 MP photo updates within two frames.
- Undo after any operation restores the document exactly; this is verified by property-based tests, not only by examples.
- A developer can add a new shape kind or a new adjustment by implementing one trait and registering it, without touching the bridge or the compositor core.
