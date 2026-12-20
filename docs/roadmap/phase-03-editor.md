# Phase 3 — Editor

**Goal:** a person can create, edit, save and export a design using pointer and keyboard.

**Release:** M3.1 – M3.12 in v0.1 (MVP); M3.13 – M3.14 in v0.2 · **Status:** see [milestones.md](milestones.md#phase-3--editor)

**Architecture to read first:** [frontend-architecture.md](../architecture/frontend-architecture.md), [rust-engine-architecture.md](../architecture/rust-engine-architecture.md#tools-and-interactions).

**Phase exit (MVP part):** journeys [J1](../product/user-journeys.md#j1--first-design-from-a-blank-canvas) and [J3](../product/user-journeys.md#j3--return-to-yesterdays-work) pass as automated end-to-end tests.

**Rule for this phase:** interaction logic is implemented in engine tools and commands. React code captures input, renders panels and dispatches commands ([ADR-017](../architecture/technical-decisions.md#adr-017-tools-and-interaction-logic-live-in-the-engine)).

```mermaid
flowchart LR
    M31["M3.1 Viewport"] --> M32["M3.2 Tools + input"]
    M32 --> M33["M3.3 Selection"]
    M33 --> M34["M3.4 Transform"]
    M32 --> M35["M3.5 Creation tools"]
    M35 --> M36["M3.6 Text editing"]
    M33 --> M37["M3.7 Layers panel"]
    M33 --> M38["M3.8 Properties panel"]
    M34 --> M39["M3.9 Align + distribute"]
    M33 --> M310["M3.10 Clipboard, shortcuts, menus"]
    M311["M3.11 Projects + storage"]
    M312["M3.12 PNG/JPEG export"]
    M34 --> M313["M3.13 Guides + snapping"]
    M311 --> M314["M3.14 Artboards + pages"]
```

---

## M3.1 — Viewport navigation

- **Objective:** users can zoom and pan the canvas smoothly, and the engine renders into the real editor layout.
- **Scope:** canvas host component; viewport state in the session; wheel zoom anchored at the cursor, pinch zoom, pan by space-drag, middle-button drag and scroll; zoom commands (in, out, 100%, fit artboard, fit selection); zoom limits; device-pixel-ratio and resize handling; zoom indicator in the status bar. Out of scope: rulers (M3.13).
- **Features:** ED-03.
- **Technical considerations:** follow [SPEC-EDT-001](../specifications/editor/viewport-navigation.md); viewport is editor state, not document state; resolve [OQ-04](../architecture/open-questions.md#oq-04-input-latency-through-the-worker) by measurement; trackpad versus mouse-wheel heuristics; suppress browser page zoom over the canvas.
- **Dependencies:** M1.5, M2.3, M2.4.
- **Deliverables:** viewport commands and view model; canvas host; latency measurement report and ADR-005 confirmation.
- **Testing:** engine tests for anchor-preserving zoom math; end-to-end tests for each gesture and command; golden image at fractional zoom.
- **Performance:** [NFR-01](../product/non-functional-requirements.md#interaction) and NFR-02 on the reference document.
- **Acceptance criteria:**
  - [x] The point under the cursor stays fixed while zooming. Verified 2026-12-17 (SPEC-EDT-001 T-1, T-6, T-12).
  - [x] Fit commands frame their target with consistent padding. Verified 2026-12-17 (T-3, T-6, T-7).
  - [x] Resizing the window or moving between displays with different pixel ratios keeps rendering sharp. Verified 2026-12-17 (T-8, T-9).
  - [x] Every viewport action has a keyboard equivalent. Verified 2026-12-17 (T-7, T-11).
  - [x] Measured latency meets NFR-02 or the documented fallback is adopted. Verified 2026-12-17: 40 ms (Chromium) and 34 ms (Firefox) at the 95th percentile on Linux; NFR-01 on the reference document waits for T-0091.
- **Complexity:** Medium

## M3.2 — Tool system and input pipeline

- **Objective:** input events reach engine tools, and tools can be switched, cancelled and tested headlessly.
- **Scope:** `InputEvent` definitions and normalization in the canvas host (pointer capture, coalesced events, modifiers, keyboard routing); `Tool` trait, tool registry, active-tool state and view model; interaction lifecycle (begin, update, commit, cancel); cursor reporting; overlay list plumbing and the overlay render pass; a hand (pan) tool as the first tool; input-script test helper. Out of scope: specific editing tools.
- **Features:** foundation for ED-06 – ED-08 and all later tools.
- **Technical considerations:** follow [SPEC-EDT-003](../specifications/editor/tool-system.md); drag threshold; Escape cancels any interaction and restores the document; temporary tool switching (space for hand); keyboard events go to DOM controls first; overlay primitives are resolution-independent and drawn at device-pixel precision.
- **Dependencies:** M3.1.
- **Deliverables:** tool infrastructure in `chromavel-engine`; overlay pass in `chromavel-render`; tool rail UI; input replay helper for tests.
- **Testing:** headless input-script tests for the lifecycle, including cancel mid-drag and loss of pointer capture; end-to-end test that keyboard focus in a text field does not trigger tool shortcuts.
- **Performance:** input handling adds under 1 ms per event in the engine.
- **Acceptance criteria:**
  - [x] Tools are registered through the registry; none is hard-coded in the session.
  - [x] Cancelling an interaction leaves the document and history exactly as before it began.
  - [x] Recorded input scripts replay deterministically in native tests.
  - [x] The cursor changes according to the active tool and hover target.
- **Complexity:** Medium

## M3.3 — Selection

- **Objective:** users can select one or many nodes by pointer and keyboard, with clear on-canvas feedback.
- **Scope:** select tool part one: click, shift-click toggle, marquee (intersect; contain with modifier), click-through to nodes beneath, double-click to enter a group, Escape to go up, select all, deselect, select by keyboard traversal; hover highlight; selection outline and bounds overlay; live-region announcements. Out of scope: transform handles (M3.4); the selection's common and mixed property values (M3.8, SPEC-EDT-006).
- **Features:** ED-06, ED-07.
- **Technical considerations:** follow [SPEC-EDT-002](../specifications/editor/selection-and-transform.md); selection is editor state; history entries store selection before and after; locked nodes are not selectable on canvas but are selectable in the layers panel.
- **Dependencies:** M3.2, M2.9.
- **Deliverables:** selection model and commands; overlay rendering; live-region announcements of selection changes.
- **Testing:** input-script tests for each selection gesture; nested-group cases; undo restoring selection; accessibility test of announcements.
- **Performance:** marquee over 1,000 nodes updates at 60 fps; [NFR-04](../product/non-functional-requirements.md#interaction).
- **Acceptance criteria:**
  - [x] All selection gestures behave as specified, including inside nested groups. Verified 2026-12-17 (SPEC-EDT-002 T-1 – T-6, T-9, T-12).
  - [x] Selection outlines follow nodes exactly during zoom and pan. Verified 2026-12-17 (T-8).
  - [x] Undo and redo restore the selection that existed at each step. Verified 2026-12-17 (T-7).
  - [x] Selection can be changed entirely by keyboard. Verified 2026-12-17 (T-6, T-13).
- **Complexity:** Medium

## M3.4 — Transform: move, resize, rotate

- **Objective:** selected nodes can be moved, resized, rotated and flipped precisely, alone or together.
- **Scope:** select tool part two: drag to move, eight resize handles, rotation zone, modifiers (constrain axis, keep proportions, from center, rotate in steps), arrow-key nudging with large-step modifier, flip commands, multi-selection transform about the combined bounds, transforms of rotated and nested nodes, live size and angle readout. Out of scope: snapping (M3.13), skew and distort (M8.8).
- **Features:** ED-08, PH-02.
- **Technical considerations:** follow SPEC-EDT-002; resizing changes `size` for box nodes and transforms children for groups; text nodes: horizontal resize changes wrap width, corner resize scales font size; minimum sizes; handles keep a constant screen size and hide when the selection is too small; each gesture is one transaction.
- **Dependencies:** M3.3.
- **Deliverables:** transform interactions and commands (`MoveBy`, `ResizeTo`, `RotateBy`, `Flip`, `SetTransform`); handle overlays; cursors per handle and angle.
- **Testing:** property tests that resize followed by the inverse resize restores geometry; input scripts for every handle with each modifier; rotated-parent cases; golden images of handle overlays.
- **Performance:** [NFR-01](../product/non-functional-requirements.md#interaction) while dragging 20 nodes in the reference document.
- **Acceptance criteria:**
  - [x] Resizing a rotated node keeps the opposite handle fixed on screen. Verified 2026-12-17 (SPEC-EDT-002 T-20, T-22).
  - [x] Strokes and corner radii are not distorted by resizing. Verified 2026-12-17 (T-20).
  - [x] Multi-selection resize and rotate preserve relative arrangement. Verified 2026-12-17 (T-20; T-22; the `overlay-resize` golden of T-25).
  - [x] One gesture equals one undo step. Verified 2026-12-17 (T-22, T-24, T-28).
  - [x] Every transform is achievable by keyboard or numeric input. Verified 2026-12-17: nudges, the Arrange menu and `MoveBy`, `ResizeTo`, `ResizeBy`, `RotateBy`, `Flip`, `SetTransform` (T-24, T-26, the command tests). NFR-01 while dragging 20 nodes on the reference document waits for T-0091 (engine side: 0.10 ms per move, T-28).
- **Complexity:** Large

## M3.5 — Creation tools: shapes, images, text placement

- **Objective:** users can add shapes, images and text boxes to the canvas.
- **Scope:** shape tools (rectangle, ellipse, line, polygon, star) with drag-to-draw, click-to-place default size, and modifiers (square or circle, from center); image placement from file picker, drag and drop (positioned at the drop point) and paste; fit-to-artboard on placement; text tool click for auto-width and drag for fixed-width boxes (editing itself is M3.6); new nodes are inserted into the artboard under the pointer above the current selection. Out of scope: asset library panel (M6.4).
- **Features:** VG-01, AS-01, and the creation side of LY-01 – LY-03.
- **Technical considerations:** follow [SPEC-EDT-004](../specifications/editor/creation-tools.md); default styles for new nodes come from the last-used style per tool (editor state); multiple dropped files are placed in a cascade; unsupported files produce a clear message ([J1](../product/user-journeys.md#j1--first-design-from-a-blank-canvas) failure cases).
- **Dependencies:** M3.2, M2.5, M2.6, M2.7.
- **Deliverables:** tools and commands; toolbar entries and shortcuts; drop and paste handling in the canvas host.
- **Testing:** input scripts for each tool and modifier; end-to-end tests for drop, paste and picker; tests for unsupported and oversized files.
- **Performance:** drawing a shape previews at 60 fps; dropping a large photo never blocks the UI ([NFR-15](../product/non-functional-requirements.md#loading-and-size)).
- **Acceptance criteria:**
  - [x] Each creation gesture produces exactly one undo step.
  - [x] After creation the new node is selected and the tool returns to select, unless tool lock is on.
  - [x] Dropped images land at the drop position inside the target artboard.
  - [x] All creation tools have shortcuts and are reachable by keyboard, including placing at the artboard center without a pointer.
- **Complexity:** Medium

## M3.6 — In-canvas text editing

- **Objective:** users can type and edit text directly on the canvas with familiar behavior.
- **Scope:** enter editing by double-click, Enter or immediately after placement; caret, selection by pointer and keyboard (characters, words, lines, all), insertion, deletion, line breaks, clipboard within text, undo grouping of typing bursts, exit by Escape or clicking away; IME composition through a main-thread proxy element; empty text nodes are removed on exit; text style changes apply to the whole node. Out of scope: mixed styles in one node (M5.5); verified caret behavior for right-to-left and complex scripts (M5.5).
- **Features:** TY-01.
- **Technical considerations:** follow [SPEC-TYP-002](../specifications/typography/text-editing.md); resolve [OQ-23](../architecture/open-questions.md#oq-23-text-input-and-ime-proxy); the engine owns text state and caret geometry; the proxy element supplies input, composition and clipboard events and is positioned at the caret for IME candidate windows; grapheme-cluster-aware movement and deletion.
- **Dependencies:** M3.5.
- **Deliverables:** text-edit tool; text input proxy; text editing commands; ADR resolving OQ-23.
- **Testing:** headless tests of editing operations on grapheme clusters, emoji and combining marks; end-to-end typing tests; manual IME test matrix (Japanese, Chinese, Korean) in each browser, recorded in the specification; undo grouping tests.
- **Performance:** keystroke to rendered glyph within two frames for a 2,000-character text node.
- **Acceptance criteria:**
  - [x] Caret movement and selection match platform conventions for left-to-right text, including word and line shortcuts.
  - [x] IME composition shows inline preedit text and commits correctly in all target browsers (synthetic composition in the three browsers; real input methods in T-0210).
  - [x] Undo reverts typing in sensible bursts, not per character and not all at once.
  - [x] Tool and global shortcuts do not fire while typing.
  - [x] Screen readers receive the text content through the proxy element.
- **Complexity:** Large

## M3.7 — Layers panel

- **Objective:** users can see and manage the node tree, and the panel serves as the accessible representation of the canvas.
- **Scope:** virtualized tree bound to `LayerTree`; select (single, range, toggle) synchronized with the canvas; rename inline; reorder and reparent by drag and by keyboard; group and ungroup; lock and hide toggles; duplicate; delete; bring forward, send backward, to front, to back; node-kind icons; expand and collapse state. Out of scope: thumbnails (v0.2 polish), search and filter.
- **Features:** ED-14, ED-15, ED-16, LY-06, LY-07, LY-13.
- **Technical considerations:** follow [SPEC-EDT-005](../specifications/editor/layers-panel.md); tree view semantics per accessibility guidance (roles, levels, expanded state, keyboard model); panel order is front-to-back (top of list is frontmost), the inverse of child order; drag-and-drop must have keyboard alternatives.
- **Dependencies:** M3.3.
- **Deliverables:** layers feature; commands `Group`, `Ungroup`, `Reorder`, `Duplicate`, `Delete`, `SetVisible`, `SetLocked`, `Rename`.
- **Testing:** component tests with a mock engine client; end-to-end drag reorder and keyboard reorder; accessibility checks of the tree; 5,000-row virtualization test.
- **Performance:** scrolling 5,000 rows at 60 fps; a single rename re-renders one row.
- **Acceptance criteria:**
  - [x] Every panel action is available from the keyboard and the context menu. (verified 2026-12-19, SPEC-EDT-005 section 11)
  - [x] Canvas and panel selection stay synchronized in both directions. (verified 2026-12-19, SPEC-EDT-005 section 11)
  - [x] Grouping preserves the visual result and z-order; ungrouping preserves world transforms. (verified 2026-12-19, SPEC-EDT-005 section 11)
  - [x] Hidden nodes do not render or export; locked nodes cannot be changed from the canvas. (verified 2026-12-19, SPEC-EDT-005 section 11)
  - [x] Automated accessibility checks pass. (verified 2026-12-19, SPEC-EDT-005 section 11)
- **Complexity:** Medium

## M3.8 — Properties panel

- **Objective:** users can inspect and edit properties of the selection numerically.
- **Scope:** sections shown according to selection: position, size, rotation; opacity; fill and stroke (solid color, stroke width); corner radius; text (family from bundled set, size, weight, italic, color, alignment); mixed-value display for multi-selection; number fields with keyboard stepping, scrubbing and simple arithmetic; color input with hex and sliders, recent colors; schema-driven section generation for registered parameter sets. Out of scope: gradients (M5.1), eyedropper (M8.7), document swatches (M9.6).
- **Features:** LY-08, LY-09, VG-07, TY-05.
- **Technical considerations:** follow [SPEC-EDT-006](../specifications/editor/properties-panel.md); controls use the draft-and-interaction pattern from [frontend-architecture.md](../architecture/frontend-architecture.md#state); values displayed are always the engine's; position is shown relative to the containing artboard; sections are generated from parameter-set schemas registered in the engine, and an edit is the `SetParam` command, which resolves to `SetProps` ops; panel resizing with the remembered layout (T-0105) and the last-used style per creation tool (T-0205) are part of this milestone.
- **Dependencies:** M3.3.
- **Deliverables:** properties feature; number field and color field components in `packages/ui`; the parameter-set registry with `SetParam` (`SetProps` ops with interaction coalescing); panel resize handles and the preferences store.
- **Testing:** component tests for mixed values, arithmetic input and invalid input; end-to-end test that scrubbing yields one undo step; accessibility checks.
- **Performance:** [NFR-04](../product/non-functional-requirements.md#interaction); during a canvas drag the panel updates at a throttled rate without affecting frame rate.
- **Acceptance criteria:**
  - [x] Editing any field updates the canvas live and commits one undo step.
  - [x] Mixed values are shown as mixed and can be overwritten for all selected nodes.
  - [x] Invalid input reverts to the previous value with an accessible message.
  - [x] The panel contains no property logic that is not derived from engine view models and schemas.
- **Complexity:** Medium

## M3.9 — Alignment and distribution

- **Objective:** users can align and evenly distribute selected nodes.
- **Scope:** align left, horizontal center, right, top, vertical middle, bottom; relative to the selection bounds for multiple nodes and to the artboard for a single node; distribute horizontally and vertically by spacing; commands, toolbar buttons and shortcuts. Out of scope: tidy-up grids, alignment to a key object.
- **Features:** ED-09.
- **Technical considerations:** follow [SPEC-EDT-007](../specifications/editor/alignment-and-distribution.md); a node takes part with the axis-aligned page bounds of its box, so a rotated node by the extent it covers on the page, without its stroke; nodes in different parents are aligned in page space; locked nodes act as anchors: they are the reference and are not moved; `Align` and `Distribute` resolve to `SetProps` ops through the gesture function of SPEC-EDT-002, and the engine reports in the `Selection` view model whether each applies and why not.
- **Dependencies:** M3.4.
- **Deliverables:** command resolvers `Align` and `Distribute`; the alignment bar at the top of the properties panel, the Arrange menu's "Align and distribute" submenu and eight shortcuts.
- **Testing:** unit tests with rotated, nested and mixed-parent nodes; property test that aligning twice equals aligning once.
- **Performance:** aligning 1,000 nodes within one frame.
- **Acceptance criteria:**
  - [x] Results match the specification for rotated and grouped nodes.
  - [x] One command is one undo step.
  - [x] Controls are disabled with an explanation when the selection is insufficient.
- **Complexity:** Small

## M3.10 — Clipboard, shortcuts and context menus

- **Objective:** standard editing conventions work: copy and paste, shortcuts and right-click menus.
- **Scope:** cut, copy, paste, paste in place, duplicate, delete; internal clipboard format (serialized nodes with assets) placed on the system clipboard alongside a PNG rendering where the platform allows; pasting images and plain text from other applications; complete default shortcut map with platform variants; shortcuts reference dialog; context menus for canvas and layers panel generated from the command registry. Out of scope: shortcut customization (v0.3), command palette (M3.13).
- **Features:** ED-11, ED-12, ED-13.
- **Technical considerations:** follow [SPEC-EDT-008](../specifications/editor/clipboard-shortcuts-and-context-menus.md); the copied nodes travel as a fragment, the `document.json` encoding in an envelope, inside `text/html` on the system clipboard, with asset entries and without asset bytes, which stay in the store the origin's designs share; writes go through the asynchronous clipboard API started in the user's action, `Mod`+`V` reads the browser's `paste` event, menu pastes read asynchronously, and the last fragment is kept in the tab for browsers that restrict the API; pasted nodes receive new IDs and are offset by 16 units when pasted repeatedly; pasted external content is untrusted ([security.md](../architecture/security.md#client-side-controls)): HTML is never interpreted and sizes are limited; shortcut conflicts with browsers are documented in the specification and in KL-08.
- **Dependencies:** M3.3, M2.8 (node serialization).
- **Deliverables:** the `SerializeSelection` query and the `Paste` command with the clipboard commands of the registry; the shortcut map with platform variants; the context-menu query in the engine (`GetContextTarget`) with the canvas's and the layers panel's menus from the registry; the shortcuts dialog.
- **Testing:** headless copy and paste round trips including across documents; end-to-end tests with real clipboard permissions where supported; shortcut tests per platform mapping.
- **Performance:** copying 500 nodes under 100 ms.
- **Acceptance criteria:**
  - [x] Copy and paste between two open projects carries nodes and their assets (until M3.11: between two engine sessions on one asset store, and between two tabs with a design each; SPEC-EDT-008 section 11).
  - [x] Pasting an image from another application creates an image node.
  - [x] Every command in menus shows its shortcut, and every shortcut appears in the reference dialog.
  - [x] Context menus are operable by keyboard.
- **Complexity:** Medium

## M3.11 — Project lifecycle and local storage

- **Objective:** users can create, autosave, reopen, rename, duplicate, delete, export and import projects without a server.
- **Scope:** home screen with project list and thumbnails; new-design dialog with size presets, custom dimensions and "from image"; autosave to OPFS with atomic writes; project index in IndexedDB; open and save `.chromavel` files (File System Access API with download and upload fallback); unsaved-changes and storage-failure handling; persistent-storage request; garbage collection of unreferenced local assets; crash recovery prompt. Out of scope: cloud sync (M6.3).
- **Features:** PL-03, PL-12, TP-08, IO-13.
- **Technical considerations:** follow [SPEC-EDT-009](../specifications/editor/project-lifecycle.md); [OQ-17](../architecture/open-questions.md#oq-17-browser-storage-limits) is resolved by its measurements; one project open in multiple tabs must not corrupt data (lock or last-writer detection); packaging runs in a job worker; size presets are data, not code.
- **Dependencies:** M1.5, M2.8.
- **Deliverables:** projects feature; persistence layer; size preset catalog; documented storage behavior per browser in [known-limitations.md](../tasks/known-limitations.md).
- **Testing:** end-to-end J3 journey; kill-tab-during-save test; quota-exceeded simulation; two-tab conflict test; file round trip between browser and CLI.
- **Performance:** [NFR-14](../product/non-functional-requirements.md#loading-and-size), [NFR-60](../product/non-functional-requirements.md#reliability-and-data-safety); autosave never causes a dropped frame.
- **Acceptance criteria:**
  - [x] Closing the tab at any moment loses at most the autosave interval.
  - [x] A crash during save leaves the previous version intact.
  - [x] A project exported to a file opens in another browser profile and in the CLI.
  - [x] Storage errors are shown with a way to download the project.
  - [x] Opening the same project in two tabs cannot silently overwrite work.
- **Complexity:** Large

## M3.12 — Raster export: PNG and JPEG

- **Objective:** users can export the artboard as PNG or JPEG, matching what they see.
- **Scope:** exporter trait and registry; PNG and JPEG encoders; export dialog (format, scale 0.5× – 4×, JPEG quality, transparent or filled background, resulting pixel size and estimated file size); progress and cancellation; file save; CLI `export` subcommand sharing the code path. Out of scope: other formats, per-layer and multi-artboard export (M7.1).
- **Features:** IO-01, IO-02, IO-11, IO-12.
- **Technical considerations:** follow [SPEC-EXP-001](../specifications/export/raster-export.md); render at exact export scale in tiles, so that outputs beyond the maximum texture size work; encoding in a worker; JPEG flattens onto a background color; metadata stripped; sRGB tagging; encoders in `chromavel-imaging` and the exporter registry in `chromavel-engine` ([ADR-026](../architecture/technical-decisions.md#adr-026-raster-encoders-in-chromavel-imaging-the-exporter-registry-in-chromavel-engine)).
- **Dependencies:** M2.5, M2.6, M2.7.
- **Deliverables:** PNG and JPEG encoders in `chromavel-imaging`; exporter registry and export task in `chromavel-engine`; export feature UI; CLI subcommand.
- **Testing:** golden tests comparing exports with on-screen rendering at 1× and 2×; transparency test; tiled export seam test; cancellation test; decode exported files with an independent decoder.
- **Performance:** [NFR-20](../product/non-functional-requirements.md#export), NFR-21.
- **Acceptance criteria:**
  - [x] Exported PNG at 1× matches the canvas at 100% zoom within tolerance.
  - [x] Transparent PNG has correct alpha with no fringe artifacts.
  - [x] Exports larger than the maximum texture size have no visible seams.
  - [x] Export can be cancelled and does not block editing.
  - [x] CLI and browser exports of the same file match within tolerance.
- **Complexity:** Medium

## M3.13 — Rulers, grid, guides, snapping and command palette

- **Objective:** precise layout aids and keyboard-first access to every command.
- **Scope:** rulers with units; pixel grid at high zoom and configurable layout grid; draggable guides stored per page; snapping to guides, grid, artboard edges and centers, and other nodes' edges and centers, with smart-guide overlays and equal-spacing hints; temporary snapping disable modifier; command palette with fuzzy search over the command registry. Out of scope: layout grids with columns, measurement tool.
- **Features:** ED-04, ED-05, ED-18.
- **Technical considerations:** follow [SPEC-EDT-011](../specifications/editor/rulers-guides-snapping.md); snapping is an engine service (`session::snap`) used by move, resize, creation and guide interactions; candidate search must stay fast for large documents: targets are collected from visible nodes once per gesture and matched by binary search, without the spatial index ([TD-05](../tasks/technical-debt.md) stays, triggered if the budget cannot be held); guides are document data with ops of their own ([ADR-028](../architecture/technical-decisions.md#adr-028-guides-are-page-data-with-their-own-ops)); grid and ruler visibility, the guides' lock and visibility, the unit and the snapping options are editor state, remembered per device.
- **Dependencies:** M3.4, M3.10.
- **Deliverables:** snapping service; guide ops; grid, guide and smart-guide rendering in the overlay pass; rulers drawn by the interface from a scale the engine computes, since the overlay has no text (SPEC-EDT-011 open question 3); palette UI.
- **Testing:** unit tests of snap candidate selection and thresholds; input scripts for snapping during move and resize; palette keyboard and accessibility tests.
- **Performance:** snapping adds under 1 ms per pointer event with 1,000 visible nodes.
- **Acceptance criteria:**
  - [x] Dragged nodes snap within a screen-space threshold and show which edge or center matched.
  - [x] Guides persist in the file and can be locked, hidden and cleared.
  - [x] Every registered command can be run from the palette.
- **Complexity:** Large

## M3.14 — Multiple artboards and pages

- **Objective:** documents can contain several artboards and pages, enabling multi-size designs and presentations.
- **Scope:** artboard tool; add, duplicate, reorder, rename, resize artboards; moving nodes between artboards by dragging; pages panel with add, duplicate, reorder, rename, delete; per-page viewport memory; navigation shortcuts; thumbnails of the first artboard for project lists. Out of scope: presentation mode, per-artboard export UI (M7.1).
- **Features:** ED-02, ED-17.
- **Technical considerations:** follow [SPEC-EDT-012](../specifications/editor/artboards-and-pages.md); the model, the ops and the file format already support this (M2.1), so nothing persisted changes; the session gains an active page, which the canvas, the tools, the layers panel, guides and rulers follow, with the viewport remembered per page while the document is open; a node's parent artboard is determined by its center, in every preview of a pointer move and so on drop; artboard labels are drawn by the interface in zones the engine computes and hit-tests, since the overlay has no text; artboard presets reuse the size catalog.
- **Dependencies:** M3.11.
- **Deliverables:** artboard interactions; pages feature; commands for page and artboard management.
- **Testing:** input scripts for reparenting across artboards; file round trip with multiple pages; migration check that single-artboard MVP files open unchanged.
- **Performance:** [NFR-07](../product/non-functional-requirements.md#interaction) on the large document.
- **Acceptance criteria:**
  - [ ] Dragging a node from one artboard to another reparents it and keeps its on-screen position.
  - [ ] Pages and artboards can be fully managed by keyboard.
  - [ ] Files created by v0.1 open without change in appearance.
- **Complexity:** Medium
