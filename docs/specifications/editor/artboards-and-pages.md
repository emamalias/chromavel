# SPEC-EDT-012 — Multiple artboards and pages

| | |
| --- | --- |
| **Status** | Approved |
| **Milestone** | [M3.14](../../roadmap/phase-03-editor.md#m314--multiple-artboards-and-pages) |
| **Features** | ED-02, ED-17 |
| **Priority** | P1 |
| **Owner crates and packages** | `chromavel-engine` (`session::pages`: the active page, the page commands, the per-page viewport memory; `session::artboards`: `AddArtboard`, `GoToArtboard`, the free place, the label zones, the reparenting rule; the artboard tool in `session::tools::create`; the select tool; protocol additions), `chromavel-io` and `chromavel-cli` (a fixture, the default page of a script; no format change), `chromavel-wasm` (replays), `packages/engine-client` (generated types, two stores), `packages/ui` (`GridList`), `apps/web/src/commands` (`page-commands.ts`), `apps/web/src/features/pages` (the pages panel, the artboard labels, the "Add artboard" dialog), `apps/web/src/features/projects` (the size chooser shared with the new-design dialog), `apps/web/src/features/export` (the exported artboard), `apps/web/src/editor` (the tool rail, the canvas host) |
| **Last updated** | 2026-12-22 |

## 1. Feature overview

A design can hold several **pages**, and a page several **artboards**. Pages serve multi-page documents such as presentations; artboards on one page serve one design in several sizes. The document model, the ops and the file format have allowed both since M2.1 ([SPEC-ENG-001](../engine/document-model.md), [SPEC-ENG-002](../engine/operations-and-history.md), [SPEC-ENG-004](../engine/project-file-format.md)); what was missing is the editor: until now the session showed the document's first page and the interface made one artboard.

This specification gives the session an **active page**, which everything that used "the first page" now follows, with a viewport remembered per page; five page commands and a **pages panel**; an **artboard tool**, a command that adds an artboard of a catalog size, and **artboard labels** on the canvas by which an artboard is selected and dragged; and the rule that a node dragged over another artboard becomes that artboard's child while it stays where it is on the screen. Nothing in the document model, the op set or the file format changes, so no decision record is needed: files of v0.1 open as before.

Out of scope: presentation mode, and a choice of artboards or pages in the export dialog (M7.1; the dialog exports one artboard, FR-49); moving layers to another page other than by cut and paste; remembering the active page, the viewports or the selection in the file or between sessions; a selection remembered per page; adopting the nodes that lie under a newly drawn artboard; reparenting by nudges, by numeric commands or by resizing; renaming an artboard by double-clicking its label (the layers panel renames); a ruler origin per artboard (the rulers keep page coordinates, open question 9); page thumbnails in the pages panel; artboard backgrounds other than a solid paint; several artboards or pages in the new-design dialog.

## 2. User stories

- **US-1:** As a user, I add a second artboard of another size beside the first and work on both in one design.
- **US-2:** As a user, I draw an artboard where I want it, and click its name on the canvas to select it, move it or delete it.
- **US-3:** As a user, I drag an element from one artboard onto another; it stays where I dropped it and now belongs to that artboard.
- **US-4:** As a user, I add pages to my design, name them, reorder them, duplicate one as the start of the next and delete those I do not need.
- **US-5:** As a user, I switch between pages and find each one where I left it: the same zoom, the same place.
- **US-6:** As a user, I step through pages and artboards with the keyboard.
- **US-7:** As a keyboard-only or screen-reader user, I manage pages and artboards without a pointer.
- **US-8:** As a user of v0.1, my designs open and look as they did.

## 3. Functional requirements

Coordinates are page units in page space unless stated otherwise; positions on screen are canvas CSS pixels ([SPEC-EDT-001](viewport-navigation.md) FR-1). Commands in `code font` are engine commands of [SPEC-ENG-003](../engine/engine-bridge.md) or of section 7 below. `Mod` is Cmd on Apple platforms and Ctrl elsewhere. A node's *bounds* are `arrange::bounds` ([SPEC-EDT-007](alignment-and-distribution.md) FR-1): the axis-aligned page rectangle around its box, without the stroke. An artboard's *rectangle* is its own box, which may be rotated. The *first artboard* of a page is the first artboard in the page's child list (the backmost; with the editor's commands, the one made first). A *top-level node* is a direct child of a page or of an artboard that is not itself an artboard.

### The active page

| ID | Requirement |
| --- | --- |
| FR-1 | The session must keep an **active page**, a page of the open document: editor state, not saved in the document, not undoable, allowed in read-only sessions. After `NewDocument` and `LoadDocument` it is the document's first page. It is the *shown page* of [SPEC-EDT-011](rulers-guides-snapping.md). |
| FR-2 | Everything the session did with the document's first page it must do with the active page: the canvas shows it; hit testing, the marquee, hover, the select tool's keys and `SelectAll` act on it; creation tools, `ImportImage` without a target and `Paste` place into it; `GetContextTarget` answers for it; `ZoomToFit` and the pan limit use its content; the `LayerTree` view model lists its rows and no others; guides, grids, snapping targets and the rulers are its own (SPEC-EDT-011); the frame capture of the test-hooks build captures it. Section 5 lists the places. |
| FR-3 | The following must not depend on the active page: the thumbnail and the summary of a stored project (FR-50); `SerializeDocument` and every project job; an export, whose request names its artboard by ID ([SPEC-EXP-001](../export/raster-export.md) FR-1); commands that name nodes by `ids`, which act on those nodes on whatever page they are; `apply_remote`. |
| FR-4 | `SetActivePage { page }` must make the named page active. Before it does, it ends a text edit in progress and interrupts a gesture as `SetTool` does ([SPEC-EDT-003](tool-system.md) FR-18), which commits the active interaction. Then it remembers the viewport of the page it leaves (FR-8), clears the selection, shows the new page with its viewport, and rebuilds the view models and the overlay. It records no history step, does not change the revision and does not mark the document dirty. Naming the active page succeeds and does nothing, not even the interruption; a page the document does not hold fails with `page.not_found`; without a document it fails with `session.no_document`. |
| FR-5 | **Selection.** The selection must hold only nodes of the active page. `Select` ignores IDs of nodes on other pages (an ID that does not exist still fails with `op.node_not_found`, SPEC-ENG-003); after any transaction, local, undone, redone or remote, selected nodes that are no longer on the active page leave the selection. |
| FR-6 | **A page that goes away.** When the active page is removed, by a command, an undo, a redo or a remote transaction, the active page must become the page now at the removed page's index, or the last page when there is none at that index; the selection is empty and the viewport is that page's (FR-8). |
| FR-7 | **Undo and redo follow the change.** After `Undo` or `Redo`, when the step changed nodes, guides or properties of one or more pages and of none that is the active page, the active page must become the first of the changed pages in document order, before the step's selection is restored (SPEC-ENG-002 FR-7). A step that only reorders pages, or that changes the active page too, leaves the active page as it is. Remote transactions never change the active page except by FR-6. |
| FR-8 | **Viewport per page.** The session must remember, for every page it has shown since the document was opened, the zoom and the page point at the center of the canvas, taken when the page stops being active. A page that becomes active is shown with what was remembered, the remembered point at the center of the canvas as it is then; a page not shown before is fitted as SPEC-EDT-001 FR-9 fits a document: its first artboard, or all its content when it has no artboard. The memory is dropped by `NewDocument` and `LoadDocument`; it is not saved in the file or in the preferences. A page made by `DuplicatePage` starts with its source's remembered or current viewport. |
| FR-9 | The `Pages` view model must report the pages in document order (ID, name, number of artboards), the active page, and the **current artboard**: the selected artboard, or the artboard that holds the first selected node, else the first artboard of the active page, absent when that page has none. |

### Page commands

| ID | Requirement |
| --- | --- |
| FR-10 | `AddPage { name, artboardName }` must insert a new page directly after the active page and make it active. Its name is `name` numbered with the lowest whole number from 1 that no page of the document uses with that base ("Page 2"). When the active page has a current artboard, the new page holds one artboard of that artboard's size and background, upright with its top left corner at the page's origin, clipping its content, named `artboardName` numbered as [SPEC-ENG-003](../engine/engine-bridge.md) FR-13 numbers new nodes; otherwise the new page is empty. Nothing is selected. |
| FR-11 | `DuplicatePage { page?, name }` must insert, directly after the named page, a copy of it called `name`: every node copied with a new ID and the same properties and order, every guide with a new ID, the page's extension data and unknown members kept. The copy becomes the active page (FR-8 gives it its source's viewport). The interface makes the name from the catalog ("Cover copy"). |
| FR-12 | `RenamePage { page?, name }` must set the page's name to `name` without leading and trailing white space. A name that is then empty, or longer than 255 characters, fails with `page.invalid_name`; the name the page already has succeeds without a history step. Two pages may have the same name. |
| FR-13 | `DeletePage { page? }` must remove the page with its nodes and guides. The document's only page cannot be removed: `page.last`. Deleting the active page applies FR-6. Images the page used stay in the document's asset table until the project store collects unused assets ([SPEC-EDT-009](project-lifecycle.md)). No confirmation is asked: the step can be undone. |
| FR-14 | `ReorderPage { page?, index }` must move the page to `index` in the page list counted without it, an index past the end meaning the end. A move that leaves the order as it is succeeds without a history step. The active page stays the same page. |
| FR-15 | In the five commands an absent `page` means the active page, and a `page` the document does not hold fails with `page.not_found`. Each command is one transaction and one history step, labeled `command.add_page`, `command.duplicate_page`, `command.rename_page`, `command.delete_page` and `command.move_page`; undo and redo restore the page list, the pages' content and their guides exactly. In a read-only session they fail with `session.read_only`, without a document with `session.no_document`; they commit an active interaction first, as every document-changing command does. `AddPage` and `DuplicatePage` on a document that holds 1,000 pages fail with `page.limit`; a copy that would pass the node limit fails with `op.limit_exceeded` (SPEC-ENG-001 I-10). |
| FR-16 | A command that acts on a page other than the active one (`RenamePage`, `ReorderPage`, and `DeletePage` of another page) must not change the active page, the selection or the viewport. |

### Artboards: adding and managing

| ID | Requirement |
| --- | --- |
| FR-17 | The engine must register a seventh creation tool, the **artboard tool** (`chromavel.tool.artboard`), after the text tool. It is a creation tool of [SPEC-EDT-004](creation-tools.md): previewed in the tool's interaction, one history step labeled `command.insert_node` per artboard, `Escape` and a cancelled pointer remove the preview, the tool lock and the return to the select tool as for the shape tools, nothing in a read-only session, and the press and the pointer snapped as SPEC-EDT-011 FR-37 snaps a drawn box. SPEC-EDT-004 FR-2 – FR-4 do not apply to it: FR-18 does. |
| FR-18 | **Drawing.** A drag with the artboard tool must draw an artboard from the press to the pointer: upright on the page, a child of the active page whatever lies under it, in front of the page's other children, with a white background, clipping its content, named with the client's base name numbered ("Artboard 2"), at least 1 page unit along each side. `Shift` makes it square; `Alt` draws it from its center. The new artboard is selected. Nodes that lie under it keep their parents. |
| FR-19 | **Click and `Enter`.** A click with the artboard tool must create an artboard of the current artboard's size, or 1,920 × 1,080 when the active page has no artboard, with its top left corner at the click (snapped). `Enter`, with the tool active, focus on the canvas and no gesture in progress, must create one of that size at the free place (FR-21), as `AddArtboard` does. |
| FR-20 | `AddArtboard { name, size }` must add an upright artboard of the given size to the active page, at the free place, in front of the page's other children, with a white background, clipping its content, named `name` numbered. It becomes the selection, and when its bounds are not entirely inside the visible page rectangle the viewport fits it (SPEC-EDT-001 FR-7). One history step, `command.add_artboard`. A side that is not a finite number from 1 to 16,384 fails with `artboard.invalid_size`; read-only sessions and sessions without a document fail as in FR-15. |
| FR-21 | **The free place** for a new artboard on a page: when the page has no artboard, the page's origin; otherwise its top left corner is 100 page units to the right of the right-most edge of the bounds of the page's artboards, hidden ones included, at the top of the current artboard's bounds. |
| FR-22 | **Duplicating.** `Duplicate` of a selection that holds artboards must place each artboard's copy at the free place, taken after the copies before it, at the top of its original's bounds, instead of on top of its original; the copies are in front of the page's other children, in the originals' order, and are the selection. Copies of other nodes stay as SPEC-ENG-003 defines them. An `Alt`-drag of an artboard (FR-28) leaves its copy where it is dropped. |
| FR-23 | With several artboards on a page, what [SPEC-EDT-002](selection-and-transform.md), [SPEC-EDT-005](layers-panel.md) and [SPEC-EDT-006](properties-panel.md) already define for an artboard must hold for each of them: moving it with its content, resizing it by the handles and by the panel's W and H with its children left where they are on the page, renaming it in the layers panel, reordering it among the page's children by the order commands and the layers panel's drag, hiding, locking and deleting it. A page's last artboard can be deleted. An artboard is never a child of anything but a page. |
| FR-24 | `GoToArtboard { direction }` must select the next or the previous visible artboard of the active page, in the page's child order and wrapping round, counted from the current artboard, and fit the viewport to it (SPEC-EDT-001 FR-7). With one visible artboard it selects and fits that one; with none it does nothing. It is editor state: no history step, allowed in read-only sessions, and it interrupts a gesture in progress first, as `SetTool` does (SPEC-EDT-003 FR-18). |

### Artboard labels

| ID | Requirement |
| --- | --- |
| FR-25 | Every visible artboard of the active page must have a **label zone** on the screen: a rectangle 20 CSS px high whose bottom edge lies on the top edge of the artboard's bounds, beginning at the bounds' left edge and as wide as the bounds are on screen, at most 240 CSS px. An artboard whose bounds are less than 24 CSS px wide on screen has no label zone. |
| FR-26 | The `ArtboardLabels` view model must list, for every label zone that intersects the canvas, front to back: the artboard's ID and name, the zone in canvas CSS px, and whether the artboard is selected and whether it is locked. The interface must draw each name inside its zone, cut short with an ellipsis when it does not fit, and compute no position of its own. The labels do not take pointer events and are hidden from assistive technology (the layers panel is the accessible way to an artboard). They are never exported, never part of a thumbnail or of the selection's picture. |
| FR-27 | **Selecting.** With the select tool or the artboard tool in charge, a press of the primary button inside the label zone of an unlocked artboard must be taken as a press on that artboard: it selects it, `Shift` toggling it in the selection, by the press and release rules of SPEC-EDT-002 FR-8. It comes after the handles, the rotation zones and a guide within reach (SPEC-EDT-011 FR-27), and before nodes, artboard backgrounds and the empty canvas. Of overlapping zones the frontmost artboard's wins. The zone of a locked artboard is not hit, so the press reaches what lies under it. A double-click on a label does what a click does. |
| FR-28 | **Dragging.** A drag that begins in a label zone must move the artboard, with the selection's other transformable nodes when it was selected, as SPEC-EDT-002 FR-20 moves nodes: one interaction, `Shift` to constrain, `Alt` at the start to move a copy, snapping by SPEC-EDT-011 FR-34. With the artboard tool in charge the drag is the select tool's move and the artboard tool stays active. |
| FR-29 | While the pointer is over a label zone that FR-27 would take, the cursor must be the default arrow and the artboard must show the hover outline of SPEC-EDT-002. A click on an artboard's background still clears the selection, and the marquee still never selects artboards (SPEC-EDT-002 FR-6, FR-10). |

### Moving nodes between artboards

| ID | Requirement |
| --- | --- |
| FR-30 | During a move by the pointer with the select tool (SPEC-EDT-002 FR-20, the copies of an `Alt`-drag included), every moved top-level node must have its parent decided anew with each pointer event, from the state at the start of the gesture: its **target** is the frontmost visible, unlocked artboard of the active page whose rectangle contains the center of the node's bounds at the position the gesture gives it, snapping included, or the page when no artboard does. Artboards moved by the same gesture are not targets. |
| FR-31 | A moved node whose target is not the parent it had when the gesture began must be previewed, and on release committed, as a child of the target, in front of the target's other children, with a local transform that leaves its page transform exactly as the move gives it: it stays where it is on the screen, also when either artboard is rotated. Several nodes that enter the same target keep the order they had among themselves in the document. A node whose target is the parent it began with keeps its place in that parent's order. |
| FR-32 | Moved nodes that are not top-level nodes (nodes inside groups, reached by a deep selection) keep their parents, and so do the descendants of every moved node. Artboards are never reparented. |
| FR-33 | The reparenting is part of the move: one interaction, one history step on release with the move's label (`command.move`), full revert on `Escape` or a cancelled pointer, parents and order included; undo restores each node's parent, place in the order and transform. The selection does not change. A remote transaction or a viewport change during the gesture is taken into account from the next pointer event ([SPEC-COL-001](../collaboration/collaboration-readiness.md) FR-12). |
| FR-34 | While at least one moved node's target is an artboard other than the parent it began with, the overlay must outline that artboard's rectangle in the selection's accent color, below the selection outlines. |
| FR-35 | Nudges, `MoveBy`, `SetTransform`, `SetParam`, `Align`, `Distribute`, resizing and rotating never change a node's parent. Creation tools, `ImportImage` and `Paste` keep their own target rules (SPEC-EDT-004 FR-2, [SPEC-EDT-008](clipboard-shortcuts-and-context-menus.md) FR-14, FR-15), read on the active page; a pasted root whose source parent is on another page than the active one has no home there (SPEC-EDT-008 FR-15). |

### The pages panel

| ID | Requirement |
| --- | --- |
| FR-36 | The left panel must begin with a **Pages** section above the layers tree: a heading "Pages" that is a button collapsing and expanding the section, an "Add page" button in the heading's row, and, when expanded, the list of the `Pages` view model's pages in document order. The list is at most six rows high and scrolls beyond that. Whether the section is collapsed is remembered with the panel layout (SPEC-EDT-006 FR-37). The left panel keeps its title "Layers" and its toggle. |
| FR-37 | The list must be a single-selection list whose selected row is the active page. Selecting a row, by a click or by moving focus onto it with `ArrowUp`, `ArrowDown`, `Home` or `End`, must send `SetActivePage`; the list is one tab stop and focus enters at the active page's row. The row shows what the view model reports, never an optimistic state. |
| FR-38 | **Rename.** A double-click on a row's name, `F2` on the focused row, and the command "Rename page" must replace the name with a text field holding it, all selected. `Enter` or focus leaving the field commits through `RenamePage` (an empty or unchanged name sends nothing); `Escape` cancels; focus returns to the row. While the field has focus the list's keys and the registry's shortcuts that are suspended in text fields do not apply. |
| FR-39 | **Row keys and menu.** With focus on a row, `Delete` and `Backspace` must run "Delete page", `Alt`+`ArrowUp` and `Alt`+`ArrowDown` "Move page up" and "Move page down", and a secondary click, `Shift`+`F10` or the context-menu key must open the pages context menu, generated from the command registry: Rename page, Duplicate page, Delete page; Move page up, Move page down; Add page. A secondary click on a row that is not the active page activates it first, so that the menu always acts on the active page. |
| FR-40 | **Reorder by dragging.** A row dragged between two other rows must send one `ReorderPage`; a line marks the position. The list's keyboard drag mode offers the same positions, each announced by name ("Insert before Cover"). Nothing but the list's own rows can be dropped on it, and no drop is offered that leaves the order as it is. |
| FR-41 | In a read-only session the list shows the pages and activates them; renaming, dragging, the "Add page" button and the document-changing page commands are disabled. With one page, "Delete page" is disabled with the reason "A design needs at least one page." |
| FR-42 | The layers tree below must list the active page's rows only, without a page heading (SPEC-EDT-005). Its expanded state is kept per node while the document is open, so that returning to a page shows its tree as it was. |

### Commands, navigation and the rest of the interface

| ID | Requirement |
| --- | --- |
| FR-43 | The editor must register the commands of the table below in the command registry, scoped to the editor, and show them in a new **Page** menu between Arrange and View: Add page, Duplicate page, Rename page, Delete page; Move page up, Move page down; Next page, Previous page; Add artboard…; Next artboard, Previous artboard, with separators between these runs. The palette lists them in the group "Page" (SPEC-EDT-011 FR-44), after Arrange. The artboard tool joins the Tools group and the tool rail, after the text tool, with the key `A`. |
| FR-44 | **Add artboard…** must open a modal dialog with the size presets of `size-presets.json`, grouped as in the new-design dialog, and a custom width and height in whole pixels from 1 to 16,384 (SPEC-EDT-009), preselecting the preset that matches the current artboard's size, or "Custom" with that size; "Add" sends `AddArtboard` and closes the dialog. The size chooser is the new-design dialog's own, shared, not a copy. |
| FR-45 | **Announcements.** After a page or artboard command succeeds, the polite live region must say what was done, in place of the selection announcement: "Page added", "Page duplicated", "Page renamed to Cover", "Page deleted", "Page moved to position 2 of 5", "Artboard added"; after the active page changes for any reason, "Cover, page 2 of 5"; after "Next artboard" and "Previous artboard", the artboard's name. Pointer gestures on the canvas announce nothing beyond the selection's announcement. |
| FR-46 | The shortcuts reference (SPEC-EDT-008 FR-39) must show the new shortcuts and gain two canvas keys: "Click an artboard's name: select the artboard" and "Drag onto another artboard: move into that artboard". |
| FR-47 | The status bar and the header must not change. The title of the document stays the design's name; the active page is shown by the pages panel alone. |
| FR-48 | Rulers must show the page coordinates of the active page, and the guides and grid dialogs, "Clear guides" and the `Guides` view model act on the active page (SPEC-EDT-011, with "shown page" read as FR-1 defines it). |
| FR-49 | **Export.** The export dialog must export the current artboard (FR-9) and show its name above the format ("Artboard: Square post"); `file.export` is enabled when the active page has an artboard. Nothing else of SPEC-EXP-001 changes: one artboard per export, named by its ID in the request. |
| FR-50 | **Thumbnail and summary.** The thumbnail of a stored project and the artboard size in its summary stay those of the first artboard of the first page (SPEC-EDT-009 FR-14, FR-17), whatever page is active when the design is saved. |
| FR-51 | **Compatibility.** A project file of v0.1 must open with its one page active and its artboard fitted, and look as it did; saving it writes the same `document.json` members as before. A file with several pages and artboards must round-trip without loss through the editor, `SerializeDocument` and `chromavel convert`. |

The commands of FR-43:

| Command ID | Title | Does | Shortcut | Enabled |
| --- | --- | --- | --- | --- |
| `page.add` | Add page | `AddPage` with the catalog's base names "Page" and "Artboard" | — | A document is open and the session can change it |
| `page.duplicate` | Duplicate page | `DuplicatePage` of the active page, named by the catalog message "{name} copy" | — | The same |
| `page.rename` | Rename page | Opens the left panel and the Pages section if closed, and starts renaming the active page's row (FR-38) | — | The same |
| `page.delete` | Delete page | `DeletePage` of the active page | — | The same, and the design has more than one page; otherwise the reason of FR-41 |
| `page.moveUp`, `page.moveDown` | Move page up, Move page down | `ReorderPage` of the active page by one position | `Alt`+`ArrowUp`, `Alt`+`ArrowDown` with focus in the pages list only | The same, and the page is not already first or last |
| `page.next`, `page.previous` | Next page, Previous page | `SetActivePage` to the page after or before the active one | `Alt`+`PageDown`, `Alt`+`PageUp` | A document is open and there is such a page |
| `page.addArtboard` | Add artboard… | Opens the dialog of FR-44 | — | A document is open and the session can change it |
| `page.nextArtboard`, `page.previousArtboard` | Next artboard, Previous artboard | `GoToArtboard` | `N`, `Shift`+`N` | The `Pages` view model reports a current artboard |
| `tool.artboard` | Artboard | `SetTool` with `chromavel.tool.artboard` | `A` | As the other creation tools |

## 4. Technical requirements

| ID | Requirement |
| --- | --- |
| TR-1 | **No change to the document model, the ops or the file format.** Pages are changed by the existing `InsertPage`, `RemovePage`, `MovePage` and `SetPageProps`, artboards and reparenting by `InsertSubtree`, `MoveNode` and `SetProps`. `FORMAT_VERSION` and `OP_FORMAT_VERSION` stay 1; the JSON Schema and the op snapshot do not change. The version 1 fixtures load unchanged and match their golden images. |
| TR-2 | **The large document.** [NFR-07](../../product/non-functional-requirements.md#interaction) holds on the large document (1,000 nodes, 30 photos, 10 artboards on one page): at least 30 frames per second while a node is dragged across artboards, 60 when only the viewport changes. It is measured in Chromium (T-25) and, on the reference hardware, by T-0091. |
| TR-3 | **Reparenting stays cheap.** Deciding the targets of FR-30 is one pass over the active page's artboards per moved top-level node and pointer event, with the artboards' rectangles collected once per gesture and again after a document or viewport change. With 10 artboards and 20 moved nodes it adds on average at most 0.2 ms to the handling of one pointer event in a native release build (T-14); SPEC-EDT-002 TR-1 and SPEC-EDT-011 TR-1 stay held. |
| TR-4 | **Switching pages.** `SetActivePage` to a page of 1,000 nodes takes at most 5 ms of engine time in a native release build, the view-model patches included and the frame's content production excluded (T-14). Content of the page that was left stays in the renderer's caches under their budget ([SPEC-RND-001](../rendering/compositor.md)) and is not produced again on return while it is still cached. |
| TR-5 | **Determinism.** The targets of FR-30, the free place of FR-21 and the label zones of FR-25 are functions of the document, the active page, the viewport and the input, in `f64`: the same input gives the same ops natively and in WebAssembly, and recorded gestures replay in both builds (SPEC-EDT-003 FR-23). A reparented node's page transform equals the moved one within 1e-9 page units for coordinates within ±1e6. No state is carried from one pointer event to the next. |
| TR-6 | The label height (20 CSS px), the label's largest and smallest widths (240 and 24 CSS px), the gap of the free place (100 page units) and the default artboard size are engine constants, each defined once. |
| TR-7 | **One place decides the page.** No code of the session reads `pages().first()` to find the page to act on: it asks `Session::active_page()`. The thumbnail, the summary and the CLI name the first page on purpose and say so. |
| TR-8 | The protocol changes are additive (section 7): `PROTOCOL_VERSION` does not change and `just gen-types-check` passes with the regenerated types committed. The new commands are bridge messages, hence untrusted: sizes and indexes that are not finite or out of range and IDs that name nothing are refused, and no message makes the engine panic. |
| TR-9 | The interface holds no page or artboard logic: no free place, no label position, no target artboard, no "current artboard" and no next or previous artboard computed in TypeScript. It draws the label zones the `ArtboardLabels` view model gives and sends commands. The page after or before the active one, for `page.next` and `page.previous`, is read from the `Pages` view model's list. |
| TR-10 | The labels are drawn outside React's rendering, from the store, within the frame in which an `ArtboardLabels` patch arrives; a pan or zoom causes no React render of the editor screen. The view model is sent only when a zone, a name or a flag changes. Opening or collapsing the Pages section causes no layout shift outside the left panel. |
| TR-11 | Accessibility: WCAG 2.2 AA for the pages section, the dialog and the menu ([NFR-50](../../product/non-functional-requirements.md#accessibility)); every function of this specification is reachable without a pointer (NFR-51): pages through the list, its keys, the Page menu and the palette; artboards through `AddArtboard`'s dialog, the artboard tool's `Enter`, `GoToArtboard`, the layers panel, the properties panel and the existing arrange and edit commands; moving a node to another artboard through the layers panel's keyboard drag (SPEC-EDT-005 FR-25). Controls are built on React Aria Components, named from the catalog, with targets of at least 24 × 24 CSS px (NFR-54). The list is a `GridList` with single selection that follows focus. |
| TR-12 | Every user-visible string and accessible name comes from the message catalog (SPEC-EDT-010 FR-24): the command titles (`command.page.*`, `command.tool.artboard`), the menu's title, the section, the dialog, the base names "Page" and "Artboard" and the copy's name, the history labels, the announcements with their numbers, the drag descriptions and the messages of the five new error codes. |
| TR-13 | The engine build stays within [NFR-10](../../product/non-functional-requirements.md#loading-and-size) and the editor route within NFR-11 (`just size-check`). |

## 5. Architecture considerations

- **The model was ready** ([data-model.md](../../architecture/data-model.md); SPEC-ENG-001; SPEC-ENG-002). `Document` holds an ordered list of pages; `InsertPage`, `RemovePage`, `MovePage` and `SetPageProps` exist with inverses, change records and tolerant mode; a page inserted or removed carries its nodes and guides; `MoveNode` moves a node between any two containers, also across pages; `RemovePage` refuses the last page (I-9). `chromavel-io` reads and writes any number of pages. So this milestone adds no op and no persisted member, and rule 5 of the development guidelines asks for no decision record. What it adds is session state, commands that resolve to existing ops, and interface.
- **The active page is editor state** ([rust-engine-architecture.md](../../architecture/rust-engine-architecture.md#session), whose table of editor state gains it). It is to pages what the viewport is to the canvas: one person turning to another page must not turn it for another, and it must not make a design dirty. It lives in the session beside the selection, in `session::pages`, with the viewport memory. `Session::active_page()` returns it; `guides::shown_page` is removed in its favor.
- **What follows it.** The places that read the first page today and must ask `active_page()`: `rendering.rs` (the frame), `capture.rs`, `tools.rs` (`hit`, `query_rect`, `tool_view`, the snap targets), `mod.rs` (`select_all`), `viewport.rs` (the pending fit, `zoom_to_fit`, the content bounds), `imports.rs` (the target at a point and `default_parent`, which becomes the current artboard, else the active page), `clipboard.rs` (the canvas center, the homeless target, text paste, `GetContextTarget`), `guides.rs`, `grid.rs`, `snap.rs`, `rulers.rs`, `view_models.rs` (the layer rows) and `script.rs` (the `page` binding of a command script, which becomes the active page). The places that keep the first page: `files.rs` (`render_thumbnail`), `jobs/project.rs` (`document_summary`) and `chromavel-cli` (`first_artboard`, behind `--page` and `--artboard`).
- **Why the selection is cleared and not remembered per page.** A selection per page would have to survive undo, remote removal and page deletion for pages that are not shown, and the history stores one selection per step. Clearing is what the user sees in other editors when turning a page with nothing chosen, and FR-7 restores a step's selection on its own page.
- **Why undo changes the active page (FR-7).** An undo whose effect is invisible, because it happened on another page, is the kind of silent change the history must not make. The rule reads the step's change records, which name pages and nodes; it needs no new member in the history entry.
- **Page commands are registered resolvers** (the command registry of SPEC-ENG-003), in `session::pages::register`: each is a pure function from the document, the active page and the command to one transaction of existing ops. `DuplicatePage` builds `InsertPage` with copied nodes and guides under new IDs, as `Duplicate` copies subtrees. The session, not the resolver, changes the active page afterwards, from the resolution's created page.
- **Artboards are placed by the engine.** `InsertNode` could add an artboard, but the caller would have to choose where, and geometry is the engine's ([ADR-017](../../architecture/technical-decisions.md#adr-017-tools-and-interaction-logic-live-in-the-engine)). `AddArtboard` and the changed `Duplicate` share `artboards::free_place`. The artboard tool is one more `Tool` in `session::tools::create`, registered through the tool registry; it differs from the shape tools only in its parent and its node.
- **Labels are drawn by the interface from zones the engine computes,** as the rulers and the transform readout are. The overlay pass has no text ([rendering-engine.md](../../architecture/rendering-engine.md#4-overlay); SPEC-EDT-011 open question 3), and a label must follow the theme and the interface's font. So that hit testing stays in the engine without the engine measuring the interface's font, the zone is defined by geometry alone (FR-25) and the name is fitted into it. The select tool asks `ToolContext::artboard_label_at(position)` where it asks `guide_at`.
- **Reparenting is part of the move's preview.** An interaction's preview is a whole transaction resolved against the state at the gesture's start and replaced with every update (SPEC-ENG-002, "Interaction semantics"), so the select tool can append `MoveNode` and a corrected `SetProps` for the nodes whose target differs and drop them again when the node returns: no state between events, and the release commits whatever the last preview held. The phase file's "on drop" is thereby also true while dragging, which keeps a node from being clipped by the artboard it is leaving. `artboards::targets` is a pure function; the select tool calls it after snapping.
- **The pages panel is a section of the left panel,** not a panel of its own: SPEC-EDT-010's layout has two side panels with toggles, shortcuts and remembered widths, and pages and layers are one outline of the document. `apps/web/src/features/pages/` holds the section, the labels layer and the dialog; its commands are `CommandSpec`s in `apps/web/src/commands/page-commands.ts`. The size chooser moves out of `NewDesignDialog.tsx` into `features/projects/SizeChooser.tsx`, which both dialogs use.
- **Decisions forced:** none that needs a record. The bridge gains commands and view models, all additive.

## 6. Data structures

No type of `chromavel-core` changes, and no member of `document.json`.

**File-format impact:** none. A new fixture, `tests/fixtures/format/v1/pages.chromavel` (two pages; the first with two artboards and a node on the page outside them; the second with one artboard and guides), joins the version 1 fixtures with its golden image.

New wire types in `chromavel-engine` (`protocol/pages.rs`, re-exported from `protocol`), generated to TypeScript:

```rust
/// The `Pages` view model (FR-9).
#[serde(rename_all = "camelCase")]
pub struct PagesState {
    /// In document order.
    pub pages: Vec<PageRow>,
    pub active: PageId,
    /// The selected artboard, or the one holding the first selected node, else the
    /// active page's first artboard.
    pub current_artboard: Option<NodeId>,
}
pub struct PageRow { pub id: PageId, pub name: String, pub artboards: u32 }

/// The `ArtboardLabels` view model (FR-26): front to back.
pub struct ArtboardLabelsState { pub labels: Vec<ArtboardLabel> }
pub struct ArtboardLabel {
    pub id: NodeId,
    pub name: String,
    /// The label zone: x, y, width, height in canvas CSS px.
    pub zone: [f64; 4],
    pub selected: bool,
    pub locked: bool,
}

pub enum Direction { Next, Previous }

pub enum Command {
    // …
    SetActivePage { page: PageId },
    AddPage { name: String, artboard_name: String },
    DuplicatePage { page: Option<PageId>, name: String },
    RenamePage { page: Option<PageId>, name: String },
    DeletePage { page: Option<PageId> },
    ReorderPage { page: Option<PageId>, index: u32 },
    AddArtboard { name: String, size: [f64; 2] },
    GoToArtboard { direction: Direction },
}

pub enum ViewModelKind { /* … */ Pages, ArtboardLabels }
pub enum ViewModelPatch {
    // …
    Pages          { revision: u32, state: Option<PagesState> },
    ArtboardLabels { revision: u32, state: ArtboardLabelsState },
}
```

`DocumentInfo.pages` and `DocumentInfo.artboards` stay as they are, for every page. The `LayerTree` view model sends a `reset` when the active page changes. `FitTarget`'s documentation reads "the active page" where it read "the first page".

In the engine, not on the wire (illustrative):

```rust
// session::pages
pub const MAX_PAGES: usize = 1_000;              // FR-15: a limit of the commands, not of the model
/// The zoom and the page point at the canvas's center (FR-8).
struct PageView { zoom: f64, center: Point }
pub(crate) struct Pages { active: Option<PageId>, views: HashMap<PageId, PageView> }
impl Session {
    pub fn active_page(&self) -> Option<PageId>;
}
/// FR-7: the page an undone or redone step moves to, if any.
fn page_to_follow(doc: &Document, changes: &ChangeSet, active: PageId) -> Option<PageId>;

// session::artboards
pub const LABEL_HEIGHT: f64 = 20.0;              // CSS px
pub const LABEL_WIDTH: (f64, f64) = (24.0, 240.0);
pub const FREE_PLACE_GAP: f64 = 100.0;           // page units
pub const DEFAULT_SIZE: Size = Size::new(1920.0, 1080.0);
pub fn current(doc: &Document, page: PageId, selection: &[NodeId]) -> Option<NodeId>;
pub fn free_place(doc: &Document, page: PageId, selection: &[NodeId]) -> Point;
pub fn label_zones(doc: &Document, page: PageId, viewport: &Viewport) -> Vec<(NodeId, Rect)>;
/// FR-30: for each moved top-level node, its target parent.
pub struct Targets { /* the page and its artboards' rectangles, front to back */ }
impl Targets {
    pub fn collect(doc: &Document, page: PageId, moved: &[NodeId]) -> Targets;
    pub fn parent_at(&self, center: Point) -> ParentRef;
}
```

`ToolContext` gains `artboard_label_at(position) -> Option<NodeId>`, `reveal_artboard(id)` (FR-20's fit, for `Enter`) and `reparent_targets(moved: &[NodeId]) -> artboards::Targets`. `CommandKind` gains `AddPage`, `DuplicatePage`, `RenamePage`, `DeletePage`, `ReorderPage` and `AddArtboard`, registered by `pages::register` and `artboards::register`; `resolvers::LABELS` gains the six labels of FR-15 and FR-20. `SetActivePage` and `GoToArtboard` act on session state and are handled by the session, as `Select` is.

In the web application:

```ts
// apps/web/src/editor/panel-layout.ts
export interface PanelLayout {
  // …
  /** Whether the Pages section of the left panel is collapsed (SPEC-EDT-012 FR-36). */
  pagesCollapsed: boolean;
}

// apps/web/src/features/projects/SizeChooser.tsx
/** The presets of `size-presets.json` and a custom size; used by the new-design and add-artboard dialogs. */
export function SizeChooser(props: { value: SizeChoice; onChange: (value: SizeChoice) => void }): ReactNode;
```

## 7. API or engine interfaces

All additive to SPEC-ENG-003; the protocol version does not change.

| Interface | Kind | Description |
| --- | --- | --- |
| `SetActivePage { page }` | Command (editor state) | FR-4. Allowed in read-only sessions; not undoable; interrupts a gesture and ends a text edit; clears the selection; restores the page's viewport |
| `AddPage { name, artboardName }` | Command | FR-10. One `InsertPage`; label `command.add_page`; the new page becomes active |
| `DuplicatePage { page?, name }` | Command | FR-11. One `InsertPage` with copies under new IDs; label `command.duplicate_page`; the copy becomes active |
| `RenamePage { page?, name }` | Command | FR-12. One `SetPageProps`; label `command.rename_page` |
| `DeletePage { page? }` | Command | FR-13. One `RemovePage`; label `command.delete_page` |
| `ReorderPage { page?, index }` | Command | FR-14. One `MovePage`; label `command.move_page` |
| `AddArtboard { name, size }` | Command | FR-20. One `InsertSubtree`; label `command.add_artboard`; selects the artboard and may fit the viewport |
| `GoToArtboard { direction }` | Command (editor state) | FR-24. Selects and fits; not undoable |
| `Duplicate` | Command (changed) | FR-22: copies of artboards go to the free place |
| `Select`, `SelectAll` | Commands (changed) | FR-5, FR-2: the active page only |
| `ZoomToFit`, `ImportImage`, `Paste`, `GetContextTarget` and the guide commands | Commands and query (changed) | FR-2: "the first page" becomes the active page; `ImportImage` without a target or a point goes to the current artboard |
| `ViewModel Pages` | Event | FR-9; sent on subscription and when the page list, a name, an artboard count, the active page or the current artboard changes; `null` without a document |
| `ViewModel ArtboardLabels` | Event | FR-26; sent when a zone, a name or a flag changes: with the viewport, the document, the selection and the active page |
| `ViewModel LayerTree` | Event (changed) | FR-2: the active page's rows; a `reset` when the active page changes |
| `chromavel.tool.artboard` | Tool | FR-17 – FR-19 |
| `Session::active_page()` | Rust | TR-7 |
| `ToolContext::artboard_label_at`, `reparent_targets` | Rust | Section 6 |
| `chromavel render <script.json>` and `export` of a script | CLI (changed) | Without `--page`, the page that is active when the script ends; with one page, as before. Project files keep the first page as the default |
| Command scripts and recordings | Test format | Gain the eight commands as steps; the binding `page` is the active page |

*Error codes introduced:*

| Code | When |
| --- | --- |
| `page.not_found` | A page command names a page the document does not hold |
| `page.last` | `DeletePage` on the document's only page |
| `page.invalid_name` | `RenamePage` with a name that is empty after trimming or longer than 255 characters |
| `page.limit` | `AddPage` or `DuplicatePage` on a document that holds 1,000 pages |
| `artboard.invalid_size` | `AddArtboard` with a side that is not a finite number from 1 to 16,384 |

Existing codes used: `session.read_only`, `session.no_document`, `op.limit_exceeded`. Each new code has a catalog message: "That page no longer exists.", "A design needs at least one page.", "That page name is not valid.", "This design cannot hold more pages.", "That artboard size is not valid."

## 8. UI requirements

The visual system is [apps/web/DESIGN.md](../../../apps/web/DESIGN.md), which gains the label's colors; this section says what the controls are and how they behave.

- **Pages section.** FR-36 – FR-41. At the top of the left panel, under the panel's title: a disclosure whose heading row holds the button "Pages" (with its expanded state exposed) and the icon button "Add page" (`page.add`). The list is a `GridList` of `packages/ui` named "Pages", one row per page with its name; the active page's row is the selected one. A separator and the layers tree follow. With the section collapsed the layers tree has the panel's full height. The section's empty state does not exist: a document always has a page; without a document the section is not shown.
- **Rows.** A row is at least 28 CSS px high. A rename field replaces the name in place (FR-38). A dragged row shows the line of FR-40; rows do not show thumbnails or artboard counts.
- **Page menu and context menu.** FR-39, FR-43. Both generated from the registry; each item shows its shortcut and its disabled reason as every menu does (SPEC-EDT-010).
- **Shortcuts.** The table of section 3, added to the shortcut map of SPEC-EDT-008. `A`, `N` and `Shift`+`N` are single keys matched by `key`, suspended while focus is in a text field, as the other tool keys are. `Alt`+`PageDown` and `Alt`+`PageUp` are matched by `key` and prevent the browser's scrolling; plain `PageDown` and `PageUp` keep panning the canvas (SPEC-EDT-001 FR-11). `Alt`+`ArrowUp` and `Alt`+`ArrowDown` belong to the pages list only, since elsewhere `Alt` with the horizontal arrows is the browser's history.
- **Tool rail.** The artboard tool is the rail's last creation tool, with its icon, the name "Artboard" and the key `A` in its tooltip; the tool lock applies to it (SPEC-EDT-004).
- **Artboard labels.** FR-25 – FR-29. One absolutely positioned layer over the canvas, inside the canvas region and under the rulers, that ignores pointer events and is hidden from assistive technology; each label a text in the smallest interface font size, in the secondary text color of the pasteboard, in the accent color when its artboard is selected, cut with an ellipsis at the zone's width; a locked artboard's label shows the lock icon before the name. Positions are written from the `ArtboardLabels` store without a React render (TR-10). Under forced colors the labels use system colors.
- **Target outline.** FR-34: the overlay's existing `Rect` item in the accent color `#b5179e`, 1 device pixel wide.
- **Add artboard dialog.** FR-44. A modal `Dialog` of `packages/ui` titled "Add artboard" with the shared size chooser (the preset list with its categories and sizes, "Custom" with the fields "Width" and "Height") and the buttons "Add" and "Cancel". An invalid custom size disables "Add" and is described as in the new-design dialog. Focus returns to the canvas host after "Add", where the new artboard is selected.
- **Export dialog.** FR-49. One read-only line, "Artboard", with the current artboard's name, above the format; the dialog's size and estimate are that artboard's.
- **Announcements.** FR-45, through the existing polite live region, debounced with the selection's (SPEC-EDT-002 FR-16).
- **Touch and pen.** Labels are pressed and dragged with touch and pens as with a mouse; the pages list scrolls by touch and reorders by a long press, as React Aria's drag and drop does.
- **Localization.** TR-12. The pseudo-locale shows every new string transformed. "Page 2 of 5" and "position 2 of 5" are catalog messages with numbers formatted in the interface's locale; page and artboard names are the user's text and are not translated.

## 9. Edge cases

| Case | Expected behavior |
| --- | --- |
| No document | `SetActivePage`, the page commands, `AddArtboard` and `GoToArtboard` fail with `session.no_document` (`GoToArtboard` does nothing); the Pages section is not shown; the `Pages` view model is `null` |
| Read-only session | Pages can be activated and artboards stepped through; the document-changing commands fail with `session.read_only`; labels are shown, a press on one selects, a drag moves nothing |
| File of v0.1 | One page, active; the artboard fitted; the Pages section lists one page and "Delete page" is disabled |
| File with several pages opened by a v0.1 build | Loads; that build shows the first page only and writes every page back |
| File whose first page has no artboard | The first page is active and all its content is fitted; the thumbnail is absent as before (SPEC-EDT-009 FR-14); `file.export` is disabled until a page with an artboard is active |
| A page without any artboard | Tools create on the page; `AddPage` from it makes an empty page; "Next artboard" is disabled; the free place is the origin |
| `SetActivePage` during a drag, a text edit or a guide drag | The gesture is committed and ended first (FR-4); the rest of that pointer's gesture is ignored |
| `SetActivePage` to the active page | Nothing happens; a gesture in progress continues |
| Undo of `AddPage` while the added page is active | The page is removed and the page before it, now at its index or the last, becomes active (FR-6) |
| Redo of `AddPage`, undo of `DeletePage` | The page returns at its index with its nodes and guides and becomes active (FR-7), with the viewport remembered for it |
| Undo of an edit made on another page | That page becomes active, then the step's selection is restored (FR-7) |
| A remote transaction removes the active page | FR-6; a gesture in progress is cancelled cleanly (SPEC-COL-001 FR-12) |
| A remote transaction moves a selected node to another page | It leaves the selection (FR-5) |
| A remote transaction renames, adds or reorders pages | The `Pages` view model follows; the active page stays the same page |
| `DuplicatePage` of a page with images and texts | The copies reference the same assets and fonts; nothing is imported again |
| `DuplicatePage` beyond the node limit, or with 1,000 pages | `op.limit_exceeded`, `page.limit`; nothing changes |
| Two pages with one name | Allowed; announcements and drag descriptions give the position too where FR-45 says so |
| Page name with only white space | `page.invalid_name` from the engine; the interface sends nothing (FR-38) |
| Canvas resized while another page is active | A page shown again has its remembered page point at the center of the canvas as it is now (FR-8) |
| Viewport memory for a deleted page | Kept until the document is replaced, so that an undo of the deletion finds it |
| Artboard drawn over existing nodes | They keep their parents and are drawn below or above it by the page's order; the new artboard is in front |
| Artboard tool pressed inside an existing artboard | The new artboard is still a child of the page (FR-18) |
| Artboard tool pressed on a label | The label is taken first: the artboard is selected or dragged (FR-27, FR-28) |
| Overlapping artboards | The frontmost one's label zone wins, and the frontmost one containing a node's center is its target |
| Rotated or flipped artboard | Its label zone sits on its bounds; containment for FR-30 uses its own rectangle; a node moved into it stays where it is on the screen and gets the rotation in its local transform |
| Locked artboard | No label press (FR-27); not a target (FR-30): a node dropped over it becomes a child of the page; it is still stepped to by `GoToArtboard` |
| Hidden artboard | No label; not a target; skipped by `GoToArtboard`; counted by the free place |
| Artboard less than 24 CSS px wide on screen | No label and no label zone; it is selected from the layers panel or by `GoToArtboard` |
| Label zone partly outside the canvas | Reported and drawn clipped by the canvas region; a zone entirely outside is not reported |
| Node dragged so that its center is over no artboard | It becomes a child of the page, in front of the page's other children |
| Node dragged out of and back into its artboard in one gesture | It ends where it began in the order; a release with no displacement records no history step (SPEC-ENG-002 FR-10) |
| Several nodes dragged across the edge between two artboards | Each is decided by its own center: some may change parent and others not |
| A node inside a group dragged over another artboard | It stays in its group (FR-32); the group, when it is what is selected, is a top-level node and is reparented |
| An artboard dragged over another artboard, or over loose nodes | Nothing is reparented: artboards never are, and nodes that are not moved are not looked at |
| `Alt`-drag of a node onto another artboard | The copy becomes that artboard's child; the original is untouched |
| Node nudged or aligned out of its artboard | It stays its artboard's child and is clipped by it (FR-35) |
| Paste on a page other than the one copied from | The roots have no home and go to the target SPEC-EDT-008 FR-15 gives on the active page; "Paste in place" keeps the page coordinates |
| Snapping while dragging between artboards | Unchanged: the target is decided from the snapped position (FR-30) |
| `GoToArtboard` during a gesture | The gesture is committed first |
| `AddArtboard` when the free place is beyond ±1e9 | The command fails with `op.invalid_value` and nothing changes |
| Export while a page without artboards is active | `file.export` is disabled with the reason "This page has no artboard." |
| Export in progress when the active page changes | It continues: the request named its artboard (FR-3) |
| Autosave and thumbnail while the second page is active | The file holds every page; the thumbnail is the first page's first artboard (FR-50) |
| Stored panel layout without `pagesCollapsed` | The section is expanded |
| Device loss or a lost WebGL2 context | The active page is drawn again after recovery; labels follow the view model as before |

## 10. Testing scenarios

Engine tests are in `crates/chromavel-engine`; recordings are replayed natively by `tests/input.rs` and in WebAssembly by `chromavel-wasm`'s tests; browser tests are in `apps/web/e2e/`.

| ID | Level | Scenario | Covers |
| --- | --- | --- | --- |
| T-1 | Session (`session/pages_tests.rs`) | The active page after `NewDocument` and `LoadDocument` of a file with three pages; `SetActivePage`: the frame, hit testing, `SelectAll`, the layer rows with a `reset`, guides, grid and snap targets, the creation target, `ImportImage`, `Paste`, `GetContextTarget` and `ZoomToFit` all act on the new page; the selection cleared; no history step, the revision unchanged, no `DocumentDirty`; the same page named again; an unknown page; no document; allowed read-only | FR-1, FR-2, FR-4, TR-7 |
| T-2 | Session (`session/pages_tests.rs`) | `Select` with nodes of two pages keeps those of the active page; a remote `MoveNode` to another page removes the node from the selection; the thumbnail, the summary, `SerializeDocument`, an export in progress and `DeleteNodes { ids }` of another page's node do not depend on the active page | FR-3, FR-5, FR-50 |
| T-3 | Session (`session/pages_tests.rs`) | The viewport per page: zoom and center restored on return, also after a canvas resize; a page not shown before is fitted to its first artboard, and to its content without one; the memory dropped by `LoadDocument`; a duplicated page starts with its source's | FR-8 |
| T-4 | Session (`session/pages_tests.rs`) | Each of the five page commands: its ops, its label, one history step, undo and redo restoring pages, nodes and guides exactly; `AddPage` with and without a current artboard and its numbered names; `DuplicatePage` gives new node and guide IDs and keeps extensions and unknown members; `RenamePage` trimmed, unchanged, empty and too long; `DeletePage` of the last page; `ReorderPage` to each index, past the end and without effect; `page?` absent and unknown; the limits; read-only and no document; an active interaction committed first; commands on another page leave the active page, the selection and the viewport | FR-10 – FR-16 |
| T-5 | Session (`session/pages_tests.rs`) | Following: the active page removed by a command, by undo of `AddPage`, by redo of `DeletePage` and by a remote transaction, at the first, a middle and the last index; undo and redo of an edit on another page activate it and restore the step's selection; a step that only moves pages, and a remote edit elsewhere, do not | FR-6, FR-7 |
| T-6 | Session (`session/pages_tests.rs`, `view_model_tests.rs`) | The `Pages` view model: its patches after each page command, undo, a remote change and `SetActivePage`; the artboard counts; the current artboard for a selected artboard, a node inside one, a node on the page and no selection; `null` without a document | FR-9 |
| T-7 | Session (`session/artboards_tests.rs`) | `AddArtboard`: the free place on a page without artboards, with one, with several and with a hidden one; the name, background, order and selection; the viewport fitted only when the artboard is not entirely visible; each invalid size; undo. `Duplicate` of one artboard, of two, and of an artboard with other nodes: places, order, selection, one step. `GoToArtboard` forward and back with wrapping, hidden ones skipped, one and no artboard, from a node inside an artboard | FR-20 – FR-22, FR-24 |
| T-8 | Session (`session/artboards_tests.rs`) | With three artboards on a page: move, resize by `ResizeTo` with the children left on the page, rename, reorder, hide, lock and delete each, the last one included; an artboard is refused as a child of an artboard or a group | FR-23 |
| T-9 | Unit and property (`session/artboards_tests.rs`) | Label zones: position and size at zooms 0.1, 1 and 8, the 240 and 24 CSS px limits, a rotated artboard, hidden and locked ones, zones outside the canvas; the `ArtboardLabels` view model's order, flags and patches (none when nothing changed). The targets of FR-30 for random artboards and centers: the frontmost containing artboard, rotated rectangles, locked and hidden ones, moved artboards left out; a reparented node's page transform equal within 1e-9 | FR-25, FR-26, FR-30, FR-31, TR-5 |
| T-10 | Input script (`tests/input/artboards.json`) | The artboard tool: a drag, with `Shift`, with `Alt`, inside an existing artboard, snapped to a guide; a click; `Enter`; `Escape` during the drag; the tool lock; one history step each. Labels: click, `Shift`-click, a drag moving the artboard with its children, an `Alt`-drag, a locked artboard's label passing the press on, precedence under a handle and over a node, a press on a label with the artboard tool. Replayed natively and in WebAssembly | FR-17 – FR-19, FR-27 – FR-29 |
| T-11 | Input script (`tests/input/artboards.json`) | Reparenting: a rectangle dragged from one artboard to another is the second's child on release, in front, with its page transform as moved and its on-screen box where the pointer put it; onto the page between artboards; into a rotated artboard; out and back in one drag; two nodes of which one crosses; a group; a node inside a group, which stays; an `Alt`-drag; `Escape` restores parent, order and transform; one undo does the same; the target outline in the overlay; a nudge out of the artboard keeps the parent. Replayed natively and in WebAssembly | FR-30 – FR-35 |
| T-12 | Session (`session/artboards_tests.rs`, `remote_tests.rs`) | A remote transaction that removes the target artboard during a drag changes the target from the next event; one that removes the dragged node cancels the drag; a viewport change during a drag changes nothing but the snapping | FR-33 |
| T-13 | Format (`chromavel-io` fixture tests; `chromavel-cli` golden tests) | The version 1 fixtures load unchanged and match their golden images; the new fixture `pages.chromavel` loads, matches its golden image, and is written back with the same `document.json` content; a document with three pages built by the page commands round-trips through `SerializeDocument` and `LoadDocument` structurally equal; `chromavel validate` and `convert` accept it; `chromavel render` of a script that ends on its second page draws that page, and `--page 0` the first | FR-51, TR-1 |
| T-14 | Performance (`tests/input_perf.rs`, release, in `just test-rust`) | On the large document: the mean time per pointer event of a recorded drag of 20 nodes across the 10 artboards with and without the reparenting, and their difference; the engine time of `SetActivePage` between two pages of 1,000 nodes | TR-3, TR-4 |
| T-15 | Fuzz and unit (`protocol/tests.rs`, `tests/fuzz.rs`) | The wire format of every new message; random page and artboard commands, page switches and label presses in the session fuzz test never panic, keep the document valid and keep the selection on the active page | TR-8, FR-5 |
| T-16 | Golden (`chromavel-cli` golden tests; `compositor.spec.ts` in browsers) | The scene `page-second`: a script that adds a page, draws on it and leaves it active renders the second page, not the first; the scene `artboards-reparent`: a rectangle moved from a clipping artboard halfway into a rotated one is drawn inside the second and clipped by it | FR-2, FR-31 |
| T-17 | Component (web, `features/pages/PagesPanel.test.tsx`) | The list from a `Pages` state; a click and each arrow key send `SetActivePage`; rename by `F2` and double-click with commit, cancel, empty and unchanged; `Delete`, `Alt`+arrows, the context menu's items and its activation of another row; a drop sends one `ReorderPage` with the right index and no drop is offered in place; collapsing remembered in the panel layout; read-only; one page | FR-36 – FR-41 |
| T-18 | Unit (web, `commands/page-commands.test.ts`) | Each command of FR-43: what it sends, when it is enabled and its reason, the catalog names it passes, its announcement; the Page menu's order; the palette's group "Page" | FR-43, FR-45 |
| T-19 | Component (web, `features/pages/ArtboardLabels.test.ts`, `AddArtboardDialog.test.tsx`, `features/export/ExportDialog.test.tsx`) | The labels layer draws the names at the zones of a given state, with the selected and locked marks, and nothing of its own; the dialog preselects the current artboard's preset, sends `AddArtboard` with a preset and with a custom size, and refuses an invalid one; the new-design dialog still passes its tests with the shared chooser; the export dialog names and exports the current artboard | FR-26, FR-44, FR-49 |
| T-20 | End-to-end (`pages.spec.ts`) | Add a page, draw on it, rename it, duplicate it, reorder by drag, delete one, undo each; switch pages and find each viewport as left (`GetViewModel`); the layers panel lists the active page only; guides stay with their page; after a reload (autosave) and after "Save to file…" and "Open file…" every page is there and the first is shown; `chromavel validate` accepts the saved file; the home screen's thumbnail is the first page's first artboard after saving from the second page; a version 1 fixture opened by "Open file…" equals its golden image on the captured frame | FR-4, FR-8, FR-36 – FR-42, FR-50, FR-51 |
| T-21 | End-to-end (`artboards.spec.ts`) | The artboard tool by `A` and a drag; "Add artboard…" with a preset; a click on a label selects the artboard and the properties panel shows its size; a label drag moves it; a rectangle dragged from the first artboard onto the second is the second's child in the layers panel, its captured pixels are where it was dropped, and its X and Y in the properties panel are relative to the second; one undo puts it back; the export dialog names the artboard that holds the selection and the exported PNG has its size | FR-17 – FR-20, FR-27 – FR-31, FR-44, FR-49 |
| T-22 | Accessibility (`pages-a11y.spec.ts`) | Keyboard only: add a page from the menu, rename it, move it up, step to the next page with `Alt`+`PageDown`, delete it, undo; add an artboard through the dialog, step between artboards with `N`, resize one in the properties panel, move a layer to the other artboard with the layers panel's keyboard drag; axe on the editor with the Pages section expanded and collapsed and on the dialog, in both themes; forced colors; no keyboard trap; the announcements of FR-45 | TR-11, FR-45 |
| T-23 | End-to-end (`pseudo-locale.spec.ts`) | Every new string of the menu, the section, the dialog, the rail, the export dialog's line and the announcements is transformed by the pseudo-locale | TR-12 |
| T-24 | End-to-end (`shortcuts.spec.ts`) | `A`, `N`, `Shift`+`N`, `Alt`+`PageDown` and `Alt`+`PageUp` have their effect with focus on the canvas and the browser does nothing of its own, in Chromium and Firefox; plain `PageDown` still pans; the menus and the shortcuts reference show them, with the two new canvas keys | FR-43, FR-46 |
| T-25 | Performance (`artboards-performance.spec.ts`, Chromium) | On the large document: the frame times of a pan and of a drag of a node across three artboards, with no main-thread task over 50 ms; the time from `SetActivePage` to the first frame of a page of 1,000 nodes | TR-2, TR-4 |
| T-26 | Build | `just size-check` | TR-13 |

## 11. Acceptance criteria

- [ ] 1. Dragging a node from one artboard to another reparents it and keeps its on-screen position (T-9, T-11, T-16, T-21).
- [ ] 2. Pages and artboards can be fully managed by keyboard (T-17, T-22, T-24).
- [ ] 3. Files created by v0.1 open without change in appearance (T-13, T-20).
- [ ] 4. Pages are added, duplicated, renamed, reordered and deleted from the pages panel and the Page menu, each as one undo step that restores the page exactly (T-4, T-17, T-20).
- [ ] 5. The canvas, the tools, the layers panel, guides, grids, snapping and the rulers act on the active page, and each page is found at the zoom and place it was left (T-1, T-3, T-20).
- [x] 6. Undo and redo never change a page the user cannot see: the active page follows the step (T-5).
- [x] 7. Artboards are drawn with the artboard tool, added in catalog sizes, duplicated beside their originals, and selected and dragged by their labels; KL-28 is lifted (T-7, T-10, T-21).
- [x] 8. A file with several pages and artboards round-trips through the editor and the command line without loss, and project lists show the first artboard (T-13, T-20).
- [x] 9. The export dialog exports the artboard in use and says which (T-19, T-21).
- [x] 10. Gestures with the artboard tool, labels and reparenting replay identically natively and in WebAssembly (T-10, T-11).
- [ ] 11. NFR-07 holds on the large document while dragging across artboards and while panning (T-14; T-25 reported).
- [ ] 12. The pages section, the dialog and the menu pass the accessibility checks, every new string comes from the catalog, and the size budgets hold (T-22, T-23, T-26).

## 12. Dependencies

| Kind | Item |
| --- | --- |
| Requires (milestones or specifications) | M3.11. [SPEC-ENG-001](../engine/document-model.md) and [SPEC-ENG-002](../engine/operations-and-history.md) (pages, artboards, the page ops, `MoveNode`, interactions), [SPEC-ENG-003](../engine/engine-bridge.md) (the command registry, view models), [SPEC-ENG-004](../engine/project-file-format.md), [SPEC-EDT-001](viewport-navigation.md) (the viewport, fitting), [SPEC-EDT-002](selection-and-transform.md) (the move gesture, hover), [SPEC-EDT-003](tool-system.md) (tools, the overlay), [SPEC-EDT-004](creation-tools.md) (creation tools, the tool lock), [SPEC-EDT-005](layers-panel.md), [SPEC-EDT-006](properties-panel.md) (the panel layout), [SPEC-EDT-008](clipboard-shortcuts-and-context-menus.md) and [SPEC-EDT-010](application-shell.md) (the command registry, shortcuts, menus), [SPEC-EDT-009](project-lifecycle.md) (the size presets, the thumbnail), [SPEC-EDT-011](rulers-guides-snapping.md) (guides per page, snapping, the palette), [SPEC-EXP-001](../export/raster-export.md) |
| Requires (decisions or open questions) | ADR-017. No new decision record; no open question of [open-questions.md](../../architecture/open-questions.md) blocks it |
| Third-party libraries | None new. The pages list uses `GridList` and `useDragAndDrop` of React Aria Components, already a dependency |
| Enables | M4.3 – M4.8 (the rest of v0.2, which work on images in any artboard of any page), M7.1 (export of several artboards and pages; the `Pages` view model and the current artboard are its starting point), presentation mode, M9.1 (the active page as per-person state) |

## 13. Implementation checklist

Tasks in the [backlog](../../tasks/backlog.md): this specification is T-0264; steps 1 – 3 are T-0265, 4 – 5 are T-0266, 6 – 8 are T-0267, 9 – 10 are T-0268, 11 – 13 are T-0269, 14 – 16 are T-0270 and 17 – 19 are T-0271.

- [x] 1. `session::pages`: the active page with `Session::active_page()`, every place of section 5 asking it, `guides::shown_page` removed; `SetActivePage`; the selection kept on the active page; the `LayerTree` of the active page (T-1, T-2).
- [x] 2. The viewport per page; the active page following a removed page and an undone or redone step (T-3, T-5).
- [x] 3. `protocol/pages.rs` with the `Pages` view model; generated types and the engine client's `pages` store; the script binding `page`; SPEC-ENG-003 amended (T-6).
- [x] 4. The five page commands as registered resolvers, their labels, codes and limits; the shared script's steps (T-4).
- [x] 5. The fixture `pages.chromavel` with its golden image; the round trips; the CLI's default page for scripts; the golden scene `page-second`; the session fuzz test's page inputs (T-13, T-15's page part, T-16's first scene).
- [x] 6. `session::artboards`: the current artboard, the free place, `AddArtboard`, `Duplicate` for artboards, `GoToArtboard` (T-7, T-8).
- [x] 7. The artboard tool in `session::tools::create`, registered after the text tool (T-10's tool part).
- [x] 8. Label zones, the `ArtboardLabels` view model and its engine-client store, `ToolContext::artboard_label_at`, the press and the drag on a label in the select and artboard tools (T-9's label part, T-10).
- [x] 9. `artboards::Targets` and the reparenting in the select tool's move, with the target outline (T-9's target part, T-11, T-12).
- [x] 10. `tests/input/artboards.json` replayed natively and in WebAssembly; the performance test in `just test-rust`; the golden scene `artboards-reparent`; the fuzz test's artboard inputs; SPEC-EDT-002, SPEC-EDT-003 and SPEC-EDT-004 amended (T-14, T-15, T-16).
- [ ] 11. `page-commands.ts`: the commands, their shortcuts, the Page menu, the palette group and the announcements (T-18).
- [ ] 12. `GridList` in `packages/ui`; the Pages section with activation, rename, the row keys and the context menu; the collapsed state in the panel layout (T-17).
- [ ] 13. Reordering pages by pointer and by the keyboard drag mode (T-17's drag part).
- [ ] 14. The artboard tool in the rail with `A` (done in T-0267); the labels layer over the canvas (T-19's label part).
- [ ] 15. `SizeChooser` shared with the new-design dialog; the "Add artboard" dialog (T-19's dialog part).
- [ ] 16. The export dialog's artboard; the canvas keys of the shortcuts reference; `apps/web/DESIGN.md`; SPEC-EDT-005, SPEC-EDT-008, SPEC-EDT-009, SPEC-EDT-010 and SPEC-EXP-001 amended (T-19's export part).
- [ ] 17. Browser tests: `pages.spec.ts`, `artboards.spec.ts`, `pages-a11y.spec.ts`, the pseudo-locale and shortcut parts, the two scenes in `compositor.spec.ts` (T-16, T-20 – T-24).
- [ ] 18. `artboards-performance.spec.ts` and `just size-check` (T-25, T-26).
- [ ] 19. Verify the acceptance criteria; update documentation: this specification's status, the milestone, the feature inventory, the command tables of `CLAUDE.md` and the guidelines, the limitations (KL-13 and KL-28 lifted; new: the active page, the viewports and the selection are not remembered between sessions; a nudged or aligned node keeps its artboard; nodes under a new artboard are not adopted; layers move between pages only by cut and paste; the export dialog has no artboard chooser) and the debt register if T-14 or T-25 leaves any.

## Open questions

All resolved under the maintainer's standing instruction of 2026-12-16, with the recommended option, on 2026-12-21.

| # | Question | Needed by | Resolution |
| --- | --- | --- | --- |
| 1 | Does the milestone need new ops, a format change or a decision record? | Step 1 | Resolved 2026-12-21 (maintainer's standing instruction, 2026-12-16): no. `InsertPage`, `RemovePage`, `MovePage`, `SetPageProps` and `MoveNode` exist and the format holds any number of pages and artboards; the milestone adds session state, commands over existing ops and interface (section 5) |
| 2 | Is the active page document data, a saved preference or session state? | Step 1 | Resolved 2026-12-21 (maintainer's standing instruction, 2026-12-16): session state, the first page on opening. Saved in the file it would make turning a page a change of the design and would be shared between people; the thumbnail and the opening view then agree, both being the first page |
| 3 | Is the viewport per page saved? | Step 2 | Resolved 2026-12-21 (maintainer's standing instruction, 2026-12-16): no, it is remembered while the document is open (FR-8), as the single viewport was. A limitation is recorded when the milestone closes |
| 4 | What happens to the selection when the page changes? | Step 1 | Resolved 2026-12-21 (maintainer's standing instruction, 2026-12-16): it is cleared; the selection never holds nodes of another page (FR-5). A selection per page is out of scope (section 5) |
| 5 | What does undo do with a step made on another page? | Step 2 | Resolved 2026-12-21 (maintainer's standing instruction, 2026-12-16): the active page follows the step (FR-7), so that no undo is invisible |
| 6 | Is a new page empty? | Step 4 | Resolved 2026-12-21 (maintainer's standing instruction, 2026-12-16): it holds one artboard of the current artboard's size and background, so that a presentation's next page is ready and export works on it; empty only when the page it was added from has no artboard (FR-10) |
| 7 | Where does a new or duplicated artboard go? | Step 6 | Resolved 2026-12-21 (maintainer's standing instruction, 2026-12-16): 100 units right of the page's right-most artboard (FR-21), which is always free and needs no search; the artboard tool places one anywhere |
| 8 | How are artboard labels drawn and hit, given that the overlay has no text? | Step 8 | Resolved 2026-12-21 (maintainer's standing instruction, 2026-12-16): the engine defines a label zone by geometry alone and hit-tests it; the interface draws the name inside it (FR-25, FR-26), as it draws the rulers and the readout |
| 9 | Does the ruler's zero move to the artboard (SPEC-EDT-011 open question 6)? | Step 1 | Resolved 2026-12-21 (maintainer's standing instruction, 2026-12-16): no. The rulers keep the active page's coordinates; with several artboards on a page there is no single artboard to take a zero from, guides are page data in page coordinates, and the properties panel already shows a node's position within its artboard |
| 10 | Is a node reparented on drop only, or while it is dragged? | Step 9 | Resolved 2026-12-21 (maintainer's standing instruction, 2026-12-16): in every preview, decided from the gesture's start state, so that the result on drop is the phase file's rule and a node is not clipped by the artboard it leaves (section 5) |
| 11 | Which nodes are reparented, and by which gestures? | Step 9 | Resolved 2026-12-21 (maintainer's standing instruction, 2026-12-16): top-level nodes moved by the pointer (FR-30, FR-32); not nodes inside groups, not artboards, and not by nudges, numeric commands, alignment or resizing (FR-35), which are recorded as a limitation |
| 12 | Which artboard does a drop choose among overlapping, locked or hidden ones? | Step 9 | Resolved 2026-12-21 (maintainer's standing instruction, 2026-12-16): the frontmost visible, unlocked artboard whose rectangle holds the node's center, the rule of SPEC-EDT-004 FR-2 with the center in place of the pointer |
| 13 | Where is the pages panel? | Step 12 | Resolved 2026-12-21 (maintainer's standing instruction, 2026-12-16): a collapsible Pages section at the top of the left panel, above the layers tree, which lists the active page only (FR-36, FR-42); no third panel |
| 14 | Which shortcuts? | Step 11 | Resolved 2026-12-21 (maintainer's standing instruction, 2026-12-16): `A` for the artboard tool; `N` and `Shift`+`N` for the next and previous artboard; `Alt`+`PageDown` and `Alt`+`PageUp` for pages, since plain `PageDown` and `PageUp` pan the canvas (SPEC-EDT-001 FR-11) and `Mod` with them switches the browser's tabs; no shortcut for adding or deleting pages |
| 15 | Where do the page and artboard commands live in the menus? | Step 11 | Resolved 2026-12-21 (maintainer's standing instruction, 2026-12-16): a new Page menu between Arrange and View, which is also their group in the palette |
| 16 | Does deleting a page ask for confirmation? | Step 12 | Resolved 2026-12-21 (maintainer's standing instruction, 2026-12-16): no; it is one undo step and announced |
| 17 | What does export do with several artboards before M7.1? | Step 16 | Resolved 2026-12-21 (maintainer's standing instruction, 2026-12-16): it exports the current artboard and names it (FR-49); a chooser and several files at once are M7.1's |
| 18 | Which thumbnail does a design with several pages get? | Step 5 | Resolved 2026-12-21 (maintainer's standing instruction, 2026-12-16): the first artboard of the first page, as SPEC-EDT-009 FR-14 has it; nothing changes |
| 19 | Does the new-design dialog offer several artboards or pages? | Step 15 | Resolved 2026-12-21 (maintainer's standing instruction, 2026-12-16): no; it shares its size chooser with "Add artboard…" |
| 20 | Can layers be moved to another page? | Step 13 | Resolved 2026-12-21 (maintainer's standing instruction, 2026-12-16): by cut and paste only; a "Move to page" command is not in the phase file's scope and is recorded as a limitation |

## Change log

| Date | Change |
| --- | --- |
| 2026-12-21 | Created, completed and approved under the maintainer's standing instruction of 2026-12-16 (T-0264): no change to the document model, the ops or the file format; the active page as session state with `SetActivePage`, a viewport remembered per page, the selection kept on the active page and undo following its step; `AddPage`, `DuplicatePage`, `RenamePage`, `DeletePage` and `ReorderPage` over the existing page ops; the artboard tool, `AddArtboard` at the free place, `Duplicate` of artboards beside their originals and `GoToArtboard`; artboard labels drawn by the interface in zones the engine computes and hit-tests; top-level nodes reparented by their centers in every preview of a pointer move; the `Pages` and `ArtboardLabels` view models; a Pages section above the layers tree, a Page menu and the shortcuts `A`, `N`, `Shift`+`N`, `Alt`+`PageDown` and `Alt`+`PageUp`; the export dialog on the current artboard; rulers in page coordinates; open questions 1 – 20 resolved; the checklist mapped to T-0265 – T-0271 |
| 2026-12-22 | Steps 1 – 3 built (T-0265). FR-5 corrected: `Select` never ignored unknown IDs, it fails with `op.node_not_found`, and still does. Settled while building, under the maintainer's standing instruction of 2026-12-16: a node that an undo or redo removes counts for FR-7 through its parent, whose child list changed; an undo or redo that removes the active page leaves nothing selected (FR-6), even when the step's selection is on the page shown next. T-3's duplicated page and T-5's and T-6's page commands come with those commands (T-0266) |
| 2026-12-22 | Steps 4 – 5 built (T-0266), with the scene `page-second` in `compositor.spec.ts` as well. Settled while building, under the maintainer's standing instruction of 2026-12-16: `AddPage` answers with its artboard and `DuplicatePage` with the copies of the top-level nodes in `created`; both end a text edit first, which stays on its page. The first artboard of `pages.chromavel` holds no image, so that its golden image does not depend on the software adapter's version (T-0230) |
| 2026-12-22 | Steps 6 – 8 built (T-0267); T-10's cases run as session tests, its recording comes with T-0268. Settled while building, under the maintainer's standing instruction of 2026-12-16: `Duplicate` answers in `created` in the originals' order, which differs from the document's order when artboards and other nodes are copied together (FR-22); `Enter` with the artboard tool also brings the new artboard into view, as `AddArtboard` does (FR-19); an `Alt`-click on a label selects behind the artboard, the label being in front of the nodes under it (FR-27); with the artboard tool only labels are taken, no handles and no guides, and the select tool's overlay shows during that gesture (FR-28); `GoToArtboard` without a visible artboard does not end a gesture either (FR-24); `free_place` takes the selection and no text extents. The rail's part of step 14 came along, since the rail lists every tool the engine registers: the artboard tool with its icon, its name and the shortcut `A` |
| 2026-12-22 | Steps 9 – 10 built (T-0268); T-14 on the development machine: 0.02 ms more per event with the reparenting (0.15 ms in all), 0.16 ms for `SetActivePage`. Settled while building, under the maintainer's standing instruction of 2026-12-16: a remote transaction after which the preview cannot be applied, because it removed the target artboard, no longer cancels the gesture: the new `Tool::rebase` previews it again at once from the last pointer position, and only a preview that still fails, the dragged node being gone, ends it (FR-33); the artboard is an edge-inclusive rectangle, by the test creation tools use (FR-30); the baseline of T-14 is the same drag of nodes inside a group, which keep their parent; the recording compares the new models `LayerTree`, by names, kinds and places, and `ArtboardLabels`, without IDs (T-10, T-11). The scene `artboards-reparent` is in `compositor.spec.ts` as well, its second artboard turned by 90°, whose edges every backend covers alike (TD-54) and whose clip is exact. At other angles there is a gap older than this specification: the compositor clips a turned artboard's children to the artboard's bounds instead of its own rectangle (TD-56, KL-53, T-0272) |
