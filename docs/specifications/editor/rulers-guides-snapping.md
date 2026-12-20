# SPEC-EDT-011 — Rulers, grid, guides, snapping and command palette

| | |
| --- | --- |
| **Status** | Implemented |
| **Milestone** | [M3.13](../../roadmap/phase-03-editor.md#m313--rulers-grid-guides-snapping-and-command-palette) |
| **Features** | ED-04, ED-05, ED-18 |
| **Priority** | P1 |
| **Owner crates and packages** | `chromavel-core` (`guide`: the guide types; three guide ops; the `guides` member of pages in `format`), `chromavel-io` (limits, the schema, a fixture), `chromavel-engine` (`session::view_options`, `session::rulers`, `session::grid`, `session::guides`, `session::snap`; the select and creation tools; protocol additions), `chromavel-render` (no new primitive: the existing overlay items), `chromavel-wasm` and `chromavel-cli` (replays and golden scenes), `packages/engine-client` (generated types, three stores), `apps/web/src/commands` (`view-commands.ts`, the `palette` member of `CommandSpec`), `apps/web/src/features/guides` (rulers, the guides and grid dialogs), `apps/web/src/features/palette` (the command palette), `apps/web/src/editor` (canvas host), `apps/web/src/stores` (preferences) |
| **Last updated** | 2026-12-21 |

## 1. Feature overview

Layout aids for precise work, and keyboard-first access to every command. **Rulers** along the top and left of the canvas show where things are, in a chosen unit. A **layout grid** and, at high zoom, a **pixel grid** are drawn inside artboards. **Guides** are straight lines the user places on a page by dragging from a ruler or by typing a position; they are saved with the design. **Snapping** pulls a dragged, resized or drawn element onto guides, grid lines, artboard edges and centers, and the edges and centers of other elements, and shows what it matched as *smart guides*, with markers when gaps become equal. The **command palette** lists every command of the command registry, finds one by a few typed letters, and runs it.

The engine does all of it except the palette and the drawing of ruler ticks. Guides are document data, changed by three new ops ([ADR-028](../../architecture/technical-decisions.md#adr-028-guides-are-page-data-with-their-own-ops)). Which aids are shown, the unit, the grid's spacing, whether guides are locked and whether snapping is on are editor state, the *view options*, kept in the session and remembered per device by the interface. Snapping is an engine service, `session::snap`, that the move, resize, creation and guide gestures call; it replaces the identity hook that [SPEC-EDT-002](selection-and-transform.md) left for it. Grid lines, guides and smart guides are drawn in the overlay pass of [SPEC-EDT-003](tool-system.md). The palette is interface only: it reads the registry of [SPEC-EDT-010](application-shell.md) and [SPEC-EDT-008](clipboard-shortcuts-and-context-menus.md).

Out of scope: layout grids with columns and rows, and a measurement tool (the phase file excludes both); grids and guides that belong to one artboard, and a ruler origin the user can move (the ruler's zero is the page's, as the properties panel's X and Y are); guides at an angle; a color, a name or a lock of its own per guide (the guide object keeps unknown members, so these can be added without a format version); selecting several guides; the properties panel showing its values in the ruler's unit (it stays in page units); snapping while rotating (rotation has its 15° steps), while nudging and in numeric commands; snapping to the points of a path (M5.2) and to text baselines; shortcut customization (v0.3); recently used commands in the palette, and palette entries for things that are not commands (layers, designs, fonts).

## 2. User stories

- **US-1:** As a user, I turn the rulers on and see where the pointer's surroundings and my selection are, in pixels or in millimeters.
- **US-2:** As a user, I drag a guide out of a ruler, move it, and drag it back to remove it; my guides are still there when I open the design again.
- **US-3:** As a user, I lock my guides so that I do not move them by accident, hide them to judge the design, and clear them all in one step.
- **US-4:** As a user, a thing I drag snaps to guides, to the artboard's edges and center and to other things, and I see which edge or center it matched.
- **US-5:** As a user, I see when the gap I am making equals the gap next to it.
- **US-6:** As a user, I hold a key to place something freely where snapping would pull it away.
- **US-7:** As a user, I show a grid of my own spacing and draw shapes that land on it; zoomed far in, I see the pixels of the artboard.
- **US-8:** As a user, I press one shortcut, type a few letters of what I want to do, and press Enter.
- **US-9:** As a keyboard-only or screen-reader user, I add, move and remove guides without a pointer, and I can reach every command through the palette.

## 3. Functional requirements

Coordinates are page units in page space unless stated otherwise; positions on screen are canvas CSS pixels ([SPEC-EDT-001](viewport-navigation.md) FR-1). Commands in `code font` are engine commands of [SPEC-ENG-003](../engine/engine-bridge.md) or of section 7 below. `Mod` is Cmd on Apple platforms and Ctrl elsewhere. The *shown page* is the page the canvas shows: the active page of [SPEC-EDT-012](artboards-and-pages.md) FR-1 (the document's first page until that is built). A node's *bounds* are the axis-aligned page rectangle around its box, as [SPEC-EDT-007](alignment-and-distribution.md) FR-1 defines them (`arrange::bounds`): without the stroke, a rotated node by the extent it covers. A page is *upright on the screen* always (the viewport does not rotate); an artboard is *upright* when its local-to-page transform is a translation.

### View options

| ID | Requirement |
| --- | --- |
| FR-1 | The session must keep the **view options** of the table below, editor state: not saved in the document, not undoable, allowed in read-only sessions, kept across `NewDocument` and `LoadDocument`, and changing them must not commit an active interaction (as the viewport, SPEC-EDT-001 FR-12). |
| FR-2 | `SetViewOptions { options }` must set the members its patch names and leave the others. A patch with a value outside its range fails with `view.invalid_option` and changes nothing. |
| FR-3 | The `ViewOptions` view model must report the options and the size of one unit in page units (FR-6). The interface must store the options in the preferences store whenever the view model reports a change, and send the stored options once, when the engine is ready and before a document opens; stored data that cannot be read, or that the engine refuses, falls back to the defaults. |

| Option | Values | Default | Meaning |
| --- | --- | --- | --- |
| `rulers` | boolean | `false` | The rulers are shown (FR-4) |
| `unit` | `px`, `mm`, `cm`, `in`, `pt` | `px` | The unit of the rulers and of the positions shown in the guides and grid dialogs (FR-6) |
| `grid` | boolean | `false` | The layout grid is shown (FR-11) |
| `gridSpacing` | 0.01 – 100,000 page units | 10 | Distance between grid lines |
| `gridMajor` | 1 – 100 | 10 | Every `gridMajor`-th line is a major line; 1: no line is |
| `pixelGrid` | boolean | `true` | The pixel grid is shown at high zoom (FR-13) |
| `guides` | boolean | `true` | Guides are shown; hidden guides are not drawn, not hit and not snapped to |
| `guidesLocked` | boolean | `false` | Guides cannot be moved or removed with the pointer on the canvas (FR-27) |
| `snapping` | boolean | `true` | Gestures snap (FR-30) |
| `snapGuides`, `snapGrid`, `snapObjects` | boolean | `true` | Which targets snapping uses: guides; the drawn grids; artboards and other nodes with equal spacing |

### Rulers

| ID | Requirement |
| --- | --- |
| FR-4 | While `rulers` is on, the editor must show a horizontal ruler above the canvas and a vertical ruler at its left, each 24 CSS px thick, and a corner where they meet. They take their room from the canvas, which becomes smaller and keeps the page point at its center (SPEC-EDT-001 FR-10); they cover no part of it. |
| FR-5 | Each ruler must show the page coordinates of the canvas along its axis: zero at the page's origin, growing to the right and downward, the same coordinates as the properties panel's X and Y at every zoom and pan. |
| FR-6 | **Units.** One `px` is one page unit. The other units convert through the document's resolution (`dpi`, 96 unless the file says otherwise): one `in` is `dpi` page units, one `mm` is `dpi` / 25.4, one `cm` is `dpi` / 2.54, one `pt` is `dpi` / 72. Without a document the resolution is 96. |
| FR-7 | **Scale.** The value step between labeled (major) ticks must be the smallest of 1, 2 and 5 times a power of ten, in the unit, whose ticks are at least 64 CSS px apart at the current zoom; in `px` it is never less than 1. Major intervals are divided by minor ticks into 10 parts when the step's leading digit is 1, 4 parts when it is 2 and 5 parts when it is 5; in `px` a division is reduced (10 → 5 → 1; 4 → 2 → 1; 5 → 1) until minor ticks are at least 1 page unit apart. Labels show the value with as many decimals as the step needs and no more. |
| FR-8 | The engine must compute the scale (FR-7) and report it in the `Rulers` view model, with the extent of the selection's bounds along each axis; the interface draws the ticks, the labels and the selection's extent from it and computes no scale of its own. The view model is absent while `rulers` is off or no document is open. |
| FR-9 | The corner must be a button named "Ruler units" that shows the unit's abbreviation and opens a menu of the five unit commands (section 8). The rulers themselves are not focusable and are hidden from assistive technology. |
| FR-10 | Labels must be formatted in the interface's locale (digits and decimal mark); the unit's abbreviations are catalog messages. |

### Grids

| ID | Requirement |
| --- | --- |
| FR-11 | **Layout grid.** While `grid` is on, the overlay must draw, inside every visible, upright artboard of the shown page, lines parallel to its edges at multiples of `gridSpacing` from its top left corner, clipped to the artboard. Every `gridMajor`-th line, counted from that corner, is a major line and is drawn stronger. |
| FR-12 | **Density.** With `s` = `gridSpacing` × zoom, the CSS px between lines: when `s` ≥ 8 every line is drawn; otherwise, when `gridMajor` ≥ 2 and `s` × `gridMajor` ≥ 8, only the major lines; otherwise none. |
| FR-13 | **Pixel grid.** While `pixelGrid` is on and the zoom is 8 (800 %) or more, the overlay must draw, inside every visible, upright artboard, a line at every whole unit of the artboard's own coordinates, the edges of the pixels a 1× export of that artboard has. |
| FR-14 | Grids are drawn above the document and below guides, selection outlines and handles; the pixel grid below the layout grid. An artboard that is not upright, and the page outside artboards, show no grid. Grids are never exported, never part of a thumbnail or of the selection's picture. |
| FR-15 | "Grid settings…" must open a dialog with the spacing, in the ruler's unit, and "Major line every" (a count of lines); a change applies at once through `SetViewOptions`. |

### Guides: the data

| ID | Requirement |
| --- | --- |
| FR-16 | A page must hold an ordered list of **guides**. A guide has a unique, immutable `GuideId`, an axis and a position: a `horizontal` guide is the line y = position, a `vertical` guide the line x = position, in page space, across the whole page. Guides are document data: saved in the project file, changed only by ops, undoable, synchronized as other document data. |
| FR-17 | A page holds at most 1,000 guides. A position is finite and at most 1e9 in magnitude. Two guides may have the same axis and position. |
| FR-18 | Guides must be changed by three ops (section 6): `InsertGuide`, `RemoveGuide` and `SetGuideProps`, each naming the page and, for the last two, the guide by ID. Each has an exact inverse; a guide's ID and axis never change. A page inserted, removed or duplicated carries its guides. |
| FR-19 | Guides must be written to `document.json` as the page member `guides` (section 6), omitted when the page has none, and read with the default of none, so that files of v0.1 open unchanged and the format version stays 1. A guide object keeps members it does not understand, as a node does. |
| FR-20 | Guides are never exported, never drawn in a thumbnail or in the selection's picture, never copied to the clipboard with nodes, and never part of a node's bounds or of the page's content bounds. |

### Guides: the commands

| ID | Requirement |
| --- | --- |
| FR-21 | `AddGuide { axis, position? }` must add a guide to the shown page, after the others. Without a position it is placed at the center of the visible page rectangle along the guide's axis of movement, rounded to a whole unit. It must also set the view option `guides` to on. With 1,000 guides on the page it fails with `guide.limit`; with a position FR-17 refuses, with `guide.invalid`. |
| FR-22 | `SetGuide { id, position }` must move a guide of the shown page; `RemoveGuides { ids }` must remove the named guides of the shown page; `ClearGuides` must remove every guide of the shown page. An ID that is not a guide of the shown page fails the command with `guide.not_found` and nothing changes; `RemoveGuides` with no IDs, `ClearGuides` on a page without guides and `SetGuide` to the position the guide has succeed without a history step. |
| FR-23 | Each of the four commands must be one transaction and one history step, labeled `command.add_guide`, `command.move_guide`, `command.remove_guide` (with the count) and `command.clear_guides` (with the count). Undo and redo restore the guides exactly, in their order. The selection, the viewport and the tool do not change. In a read-only session they fail with `session.read_only`, without a document with `session.no_document`; they commit an active interaction first, as every document-changing command does. `guidesLocked` does not stop them: the lock is for the pointer (FR-27). |
| FR-24 | The `Guides` view model must list the guides of the shown page, in their order, with ID, axis and position. |

### Guides: on the canvas

| ID | Requirement |
| --- | --- |
| FR-25 | While `guides` is on, the overlay must draw every guide of the shown page as a line 1 device pixel wide across the whole canvas, above the grids and below selection outlines and handles. |
| FR-26 | **Creating.** A drag with the primary button that begins on a ruler must create a guide, whatever tool is active: horizontal from the top ruler, vertical from the left one. The guide appears when the pointer is over the canvas and follows it; released over the canvas, it is added as one history step (`command.add_guide`) and the option `guides` is set to on; released outside the canvas along its axis of movement, or cancelled, nothing is recorded. A press on a ruler without a drag does nothing. It ends a text edit in progress as a press on the empty canvas does. |
| FR-27 | **Moving and removing.** With the select tool in charge, `guides` on, `guidesLocked` off and a session that can change the document, a press within 4 CSS px of a guide (8 with touch or a pen) that hits no handle and no rotation zone must take the guide, before any node under it: a drag moves it, as one history step (`command.move_guide`); released outside the canvas along its axis of movement, it is removed (`command.remove_guide`). Among several guides within reach the nearest wins, and of equally near ones the later in the page's order. A press without a drag changes nothing, the selection included. Other tools ignore guides. |
| FR-28 | **Position while dragging.** A dragged guide's position is the pointer's page coordinate along its axis of movement, snapped as a point on that axis (FR-33) to artboards and nodes (`snapObjects`) and to the drawn grids (`snapGrid`), never to other guides; when nothing is within reach it is rounded to the nearest whole page unit. With `Mod` held it is neither snapped nor rounded. |
| FR-29 | While the select tool hovers a guide it could take (FR-27), the cursor must be `ns-resize` for a horizontal guide and `ew-resize` for a vertical one, and the guide must be drawn in the selection's accent color; so is a guide being dragged. During a guide drag the `Tool` view model's readout (SPEC-EDT-002 FR-31) must report the position (kind `guide`), which the interface shows in the ruler's unit. Escape or a cancelled pointer reverts the drag. |

### Snapping

Three terms. A **snap line** is a coordinate of what the gesture moves: an x for a vertical line, a y for a horizontal one. A **target** is a coordinate on the same axis that a snap line may be moved onto. The **threshold** is 6 CSS px, which is 6 / zoom page units.

| ID | Requirement |
| --- | --- |
| FR-30 | A gesture snaps while the option `snapping` is on and `Mod` is not held. `Mod` is read with every pointer and modifier event, so pressing or releasing it during the gesture takes effect at once. A gesture that does not snap behaves exactly as SPEC-EDT-002 and [SPEC-EDT-004](creation-tools.md) define it. |
| FR-31 | **Targets.** The targets of a gesture come from the shown page: (a) with `snapGuides` and `guides` on, every guide, on its axis; (b) with `snapObjects` on, the left edge, center and right edge (x) and the top edge, middle and bottom edge (y) of the bounds of every *candidate*: every artboard, every direct child of the page that is not an artboard, every direct child of an artboard, and, when the nodes the gesture moves share a parent that is a group, that group's children; (c) with `snapObjects` on and for moves only, the equal-spacing targets of FR-35; (d) with `snapGrid` on, the lines of the layout grid and of the pixel grid that are drawn (FR-12, FR-13), for snap lines inside that artboard's bounds grown by the threshold. |
| FR-32 | A candidate must be visible, with visible ancestors, and its bounds must intersect the visible page rectangle; locked nodes are candidates. The nodes the gesture moves, resizes or creates, and their descendants, are never candidates; the originals of an `Alt`-drag's copies are. Hidden nodes, nodes outside the viewport and nodes nested deeper than (b) names are not candidates. |
| FR-33 | **Matching.** Each axis is matched by itself. Among the targets (a) – (c), the pair of a snap line and a target that are nearest to each other, and at most the threshold apart, is chosen; equally near pairs are decided by the target's kind (guide, artboard, node, spacing), then by the snap line (start, center, end), then by the smaller target coordinate. Only when no target of (a) – (c) is within the threshold on that axis are the grid targets (d) matched, by the same rule, for the edges only (never the center). The gesture is corrected by the chosen pair's difference along that axis, so that the snap line lies exactly on the target; an axis without a pair is not corrected. No state is carried from one pointer event to the next. |
| FR-34 | **Moves.** The snap lines of a move are the left edge, center and right edge, and the top edge, middle and bottom edge, of the union of the moved nodes' bounds at the proposed position. With `Shift` constraining the move to an axis (SPEC-EDT-002 FR-20) only that axis is matched; constrained to a diagonal, the move does not snap. |
| FR-35 | **Equal spacing.** For a move, along x (and likewise along y): the *row* is the candidates other than artboards whose bounds overlap the moved bounds along y by more than nothing. With `A` the row's nearest candidate ending at or before the moved bounds' left edge (within the threshold past it), `A′` the nearest ending at or before `A`'s left edge, and `B`, `B′` their mirror images on the right, the targets are: for the left edge, the position at which the gap from `A` equals the gap to `B` (when both exist and the moved bounds fit between them); for the left edge, `A`'s right edge plus the gap between `A′` and `A` (when both exist and that gap is positive); for the right edge, `B`'s left edge minus the gap between `B` and `B′` likewise. |
| FR-36 | **Resizes.** While the selection box is upright on the page (its frame turns it by a multiple of 90°), a resize snaps the sides of the box that the handle moves, as page-space snap lines (no center, no equal spacing). With proportions kept (`Shift`, or by default for images, SPEC-EDT-002 FR-21 and FR-25) only the axis that decides the size is matched: the handle's axis at an edge, the axis with the larger factor at a corner; the other axis follows. With `Alt` the dragged sides snap and the opposite sides mirror them. The minimum size and flipping (SPEC-EDT-002 FR-26, FR-27) apply after the correction. A box that is not upright does not snap when resized. Rotation never snaps to targets. |
| FR-37 | **Creation.** With a creation tool, the press point snaps as a point (one snap line per axis) and, during a drag, so does the pointer; the box, the line or the text box is then drawn from the snapped points as SPEC-EDT-004 FR-13 – FR-18 define. With `Shift` making a square only the axis with the larger extent is matched; with `Shift` constraining a line's angle the line does not snap. A click places by the snapped point. `Enter` placement and placed, dropped and pasted images do not snap. |
| FR-38 | Nudges, the transform commands, `Align`, `Distribute`, `SetTransform`, `SetParam` and paste never snap: a numeric value is applied as given. |
| FR-39 | **Smart guides.** While a gesture is corrected, the overlay must show, for each axis, every target of (a) – (c) that a snap line lies on after the correction (within 1e-6 page units), not only the chosen one: for an artboard or node target, a line at the target's coordinate spanning the moved bounds and the bounds of every matched candidate along the other axis; for a guide target, that guide in the smart-guide color; for an equal-spacing target, a marker across each of the two equal gaps (a line along the axis with a 6 CSS px tick at each end, at the middle of the overlap of the two bounds beside the gap). Grid matches show nothing more than the grid. Smart guides are drawn above selection outlines, are 1 device pixel wide, and disappear when the gesture ends or stops snapping. |
| FR-40 | Snapping must not change what a gesture is: one interaction, one history step on release, full revert on Escape (SPEC-EDT-002 FR-32). The document receives the corrected positions in `f64`, not rounded. |
| FR-41 | Targets must reflect the document and the viewport at each pointer event: a remote transaction or a change of the viewport during a gesture is taken into account from the next event on ([SPEC-COL-001](../collaboration/collaboration-readiness.md) FR-12). |

### Command palette

| ID | Requirement |
| --- | --- |
| FR-42 | `help.commandPalette` ("Command palette…", `Mod`+`K`, scope `app`) must open a modal dialog with a search field and a list of commands. It is offered on every screen and lists the commands that screen offers ([SPEC-EDT-010](application-shell.md) FR-15 – FR-18). Running the command while the palette is open closes it. |
| FR-43 | The palette must list every command of the registry that the screen offers, except those whose `CommandSpec` says `palette: false`. Exactly three commands say so: `help.commandPalette` itself; `view.showOriginal`, which is held and cannot be held from a list; and `edit.pasteHere`, which needs the point of a context menu. No command is written in the palette's own code: a command added to the registry appears in it. |
| FR-44 | Each row must show the command's title (the state-dependent title where the command has one, such as "Undo Move layer"), its group (the menu its ID names: Tools, Edit, Arrange, View, File, Help, as the shortcuts reference of SPEC-EDT-008 FR-40 groups them), its first shortcut on the platform as `Kbd` keys, and, for a toggle or a member of a choice that is on, a mark with the accessible text "On". |
| FR-45 | **Order without a query.** With an empty query every listed command is shown, in the order of the groups of FR-44 and, within a group, in registration order. |
| FR-46 | **Search.** The query and the texts are compared after lowercasing, compatibility decomposition (NFKD) and removal of combining marks; runs of white space in the query count as one space. A command matches in the first of these classes that holds, and classes are listed in this order: (1) its title starts with the query; (2) a word of its title starts with the query; (3) its title contains the query; (4) the query's characters, without spaces, are the first letters of consecutive words of the title; (5) the query's characters, without spaces, occur in the title in order; (6) they occur in order in the group's name followed by a space and the title. Within a class, commands are ordered by the length of the shortest stretch of the text that holds the match, shorter first, then as FR-45 orders them. A command that matches in no class is not listed. The search runs on the titles of the interface's locale. |
| FR-47 | **Disabled commands** must be listed where FR-45 and FR-46 put them, be shown and exposed as disabled, stay reachable with the arrow keys, and show the command's `disabledReason` when it has one. Choosing one runs nothing, keeps the palette open and says the reason, or "Not available now", in the polite live region. |
| FR-48 | **Running.** `Enter` on the highlighted row, or a click on a row, must close the palette, return focus to the element that had it before the palette opened, and then run the command through the registry's `runCommand` with the screen's `CommandContext`, exactly as a menu item does: the same enabling, the same effect, the same announcements and error toasts. |
| FR-49 | **Keyboard.** Focus is in the search field while the palette is open. `ArrowDown` and `ArrowUp` move the highlight and wrap; `Home` and `End` in an empty field, and `PageDown` and `PageUp` always, move it by the list's ends and pages; the first row is highlighted whenever the list changes. `Escape` clears a query that is not empty and otherwise closes the palette; `Mod`+`K` closes it. While it is open no other shortcut runs (SPEC-EDT-010 FR-19), and it cannot be opened over another modal dialog. |
| FR-50 | When the list changes, the number of results ("12 commands", "1 command", "No matching commands") must be announced in a polite live region, at most once per 500 ms, with the final state. With no result the list shows "No matching commands". |

### The interface

| ID | Requirement |
| --- | --- |
| FR-51 | The editor must register the commands of the table below in the command registry, scoped to the editor; each toggle sends `SetViewOptions` with the opposite of what the `ViewOptions` view model reports, and is checked from that view model. Their shortcuts are matched by the physical key and are suspended while focus is in a text field. |
| FR-52 | **View menu.** After the zoom items and a separator the View menu must show the six toggles (Rulers, Layout grid, Pixel grid, Guides, Lock guides, Snapping) as one group of independent toggles; then, as a second group, the submenu "Units" (a single choice of five), the submenu "Snap to" (three toggles), "Grid settings…", "Edit guides…" and "Clear guides". The Help menu must begin with "Command palette…". Each item shows its shortcut. |
| FR-53 | **Guides dialog.** "Edit guides…" must open a modal dialog titled "Guides" that lists the shown page's guides, horizontal ones first and each group by position: per guide its orientation, a number field with its position in the ruler's unit (a committed value sends `SetGuide`) and a "Remove guide" button (`RemoveGuides`); and the buttons "Add horizontal guide" and "Add vertical guide" (`AddGuide` without a position, after which focus moves to the new guide's field) and "Remove all" (`ClearGuides`). With no guides it says "This page has no guides." Each change is one undo step, and the dialog shows what the `Guides` view model reports. In a read-only session the fields and buttons are disabled. |
| FR-54 | **Announcements.** After a guide command succeeds from the dialog, the menu or the palette, the polite live region must say "Guide added", "Guide moved", "Guide removed" or "All guides removed"; after a toggle, the option's name and "on" or "off" ("Rulers on", "Snapping off"). Pointer gestures on the canvas announce nothing. |
| FR-55 | The shortcuts reference (SPEC-EDT-008 FR-39) must gain two canvas keys: "`Mod` while dragging: move without snapping" and "Drag from a ruler: add a guide". |

The commands of FR-51 and FR-42:

| Command ID | Title | Does | Shortcut | Enabled |
| --- | --- | --- | --- | --- |
| `view.toggleRulers` | Rulers | `rulers` | `Shift`+`R` | Engine ready |
| `view.toggleGrid` | Layout grid | `grid` | `Mod`+`'` | Engine ready |
| `view.togglePixelGrid` | Pixel grid | `pixelGrid` | `Mod`+`Shift`+`'` | Engine ready |
| `view.toggleGuides` | Guides | `guides` | `Mod`+`;` | Engine ready |
| `view.toggleGuidesLocked` | Lock guides | `guidesLocked` | `Mod`+`Alt`+`;` | Engine ready |
| `view.toggleSnapping` | Snapping | `snapping` | `Mod`+`Shift`+`;` | Engine ready |
| `view.unit.px`, `.mm`, `.cm`, `.in`, `.pt` | Pixels, Millimeters, Centimeters, Inches, Points | `unit` | — | Engine ready |
| `view.snap.guides`, `.grid`, `.objects` | Snap to guides, Snap to grid, Snap to layers and artboards | `snapGuides`, `snapGrid`, `snapObjects` | — | Engine ready |
| `view.gridSettings` | Grid settings… | Opens the dialog of FR-15 | — | Engine ready |
| `view.guides` | Edit guides… | Opens the dialog of FR-53 | — | A document is open |
| `view.clearGuides` | Clear guides | `ClearGuides` | — | A document is open, the session can change it and the `Guides` view model lists a guide; otherwise its reason is "This page has no guides." or the read-only message |
| `help.commandPalette` | Command palette… | Opens the palette | `Mod`+`K` | No modal dialog is open |

## 4. Technical requirements

| ID | Requirement |
| --- | --- |
| TR-1 | **Snapping under 1 ms.** With 1,000 visible candidates, snapping adds on average at most 0.3 ms to the handling of one pointer event of a move, in a native release build, measured as the difference between the same recorded drag with `snapping` on and off, the smart-guide overlay included; the limit of the phase file, 1 ms, is left to the WebAssembly build, where the same difference is reported in Chromium (T-29). Collecting the targets when a gesture begins, or after the document or viewport changed, takes at most 2 ms on average for those 1,000 candidates. SPEC-EDT-002 TR-1 and SPEC-EDT-004's drawing time stay held with snapping on. |
| TR-2 | **No spatial index.** Target collection scans the shown page once per gesture, as hit testing does ([SPEC-ENG-005](../engine/hit-testing.md) TR-4); per event the work is a binary search per snap line and one pass over the row and column candidates. [TD-05](../../tasks/technical-debt.md#td-05--no-spatial-index) is not paid here; it is triggered if T-17 cannot hold TR-1. |
| TR-3 | The threshold (6 CSS px), the guide reach (4 and 8 CSS px) and the density limits (8 CSS px, zoom 8) are screen-space constants of the engine, each defined once. Snap math is `f64` in page space; after a correction the snap line and its target are equal within 1e-9 page units for coordinates within ±1e6. |
| TR-4 | Snapping is deterministic: the same document, view options, viewport and input give the same ops natively and in WebAssembly; the order of FR-33 is total. Recorded snapping, creation and guide gestures replay in both builds (SPEC-EDT-003 FR-23). |
| TR-5 | Grid lines, guides and smart guides use the existing overlay items (`Line`, `Rect`) and their device-pixel rules (SPEC-EDT-003 TR-3, TR-4); a grid adds at most (w + h) / 8 + 4 lines per visible artboard and kind for a canvas of w × h CSS px, and a gesture at most 64 smart-guide items. A change of the overlay redraws the frame without producing content; the WebGL2 path is the WebGPU path. Export mode draws none of them. |
| TR-6 | Guide ops follow [SPEC-ENG-002](../engine/operations-and-history.md) and SPEC-COL-001: applying an op and its inverse restores a structurally equal document; they are ID-addressed, deterministic and serializable in op format version 1; in tolerant mode a missing page or guide, a guide whose ID the page already holds and an insert past the limit are skipped and reported as adjustments, and an insert index past the end is clamped. `Document::validate` holds after any sequence of them. A guide change reports a page change with the mask bit `GUIDES` and invalidates no content. |
| TR-7 | The format change is additive within `format_version` 1 ([file format compatibility](../../development/release-strategy.md#file-format-compatibility), rule 2): the version 1 fixtures load unchanged; a build without this feature keeps `guides` as an unknown page member and writes it back. A malformed `guides` member (not an array, an unknown axis, a position that is not a finite number within FR-17, a repeated ID) and more than 1,000 guides on a page are schema errors, reported as `format.invalid_document` with the member's path, as too many nodes are ([SPEC-ENG-004](../engine/project-file-format.md) section 7). Nothing in untrusted input makes the loader panic. |
| TR-8 | The protocol changes are additive (section 7): `PROTOCOL_VERSION` does not change and `just gen-types-check` passes with the regenerated types committed. `SetViewOptions`, the guide commands and the `ruler` member of `PointerDown` are bridge messages, hence untrusted: values that are not finite or out of range are refused, and no message makes the engine panic. |
| TR-9 | The interface holds no snapping, grid, guide or ruler-scale logic: no targets, no thresholds, no tick steps, no unit sizes in TypeScript. It draws the scale the `Rulers` view model gives and multiplies by the unit size the `ViewOptions` view model gives. |
| TR-10 | The rulers are drawn outside React's rendering, from the store, within the frame in which a `Rulers` patch arrives; a pan or zoom causes no React render of the editor screen. The `Rulers` view model is not computed or sent while `rulers` is off. Showing or hiding the rulers changes the canvas size once and causes no layout shift elsewhere. |
| TR-11 | The palette opens within 100 ms and filters 500 commands within 8 ms per keystroke (the search of FR-46 alone, in Vitest), with no main-thread task over 50 ms ([NFR-06](../../product/non-functional-requirements.md#interaction)). |
| TR-12 | Accessibility: WCAG 2.2 AA for the palette, the dialogs and the corner button ([NFR-50](../../product/non-functional-requirements.md#accessibility)); every function of this specification that changes the document or an option is reachable without a pointer (NFR-51): guides through the dialog, options through the menu, the palette and shortcuts; controls are built on React Aria Components, named from the catalog, with targets of at least 24 × 24 CSS px (NFR-54). The palette is a dialog holding a search field that controls a list box, with the highlighted option exposed through `aria-activedescendant`. Ruler and overlay colors do not carry information that is not also in the properties panel or the dialogs; under forced colors the rulers use system colors. |
| TR-13 | Every user-visible string and accessible name comes from the message catalog (SPEC-EDT-010 FR-24): command titles (`command.view.*`, `command.help.commandPalette`), the dialogs, the unit names and abbreviations, the history labels with plural forms, the announcements, the palette's texts and the messages of the four new error codes. |
| TR-14 | The engine build stays within [NFR-10](../../product/non-functional-requirements.md#loading-and-size) and the editor route within NFR-11 (`just size-check`); the palette and the two dialogs are loaded with the editor's other dialogs, not with the first paint. |

## 5. Architecture considerations

- **Guides are page data with their own ops** ([ADR-028](../../architecture/technical-decisions.md#adr-028-guides-are-page-data-with-their-own-ops); [data-model.md](../../architecture/data-model.md)). `Page` gains `guides`; `Op` gains `InsertGuide`, `RemoveGuide` and `SetGuideProps`. A list replaced whole through `PagePatch` was rejected: two people adding a guide at the same time would overwrite each other, the debt the adjustment stack already carries ([TD-51](../../tasks/technical-debt.md)), and every preview of a guide drag would carry the whole list. The ops address a guide by its ID within its page, so they follow SPEC-COL-001 FR-2 and FR-5; the insert's index is the kind of position TD-02 already records for child lists.
- **Editor state, not document state, for everything else** ([rust-engine-architecture.md](../../architecture/rust-engine-architecture.md#session): "guides visibility" is listed as editor state). Whether guides are shown or locked is a way of looking at the design, and one person hiding the guides must not hide them for another. The session holds the view options because the overlay and the snapping read them; the interface remembers them in the preferences store, per device ([frontend-architecture.md](../../architecture/frontend-architecture.md#state), whose table names "units" as a preference), as it remembers the panel layout.
- **Snapping is an engine service** ([ADR-017](../../architecture/technical-decisions.md#adr-017-tools-and-interaction-logic-live-in-the-engine)). `session::snap` holds pure functions over a `Targets` value: collecting, matching, and turning a result into overlay items. Tools get a `Targets` from `ToolContext::snap_targets(exclude)`, which reads the document, the shown page, the view options and the viewport; nothing in `snap` reads a clock, the host or the tool. The identity hook `transform::snap` of SPEC-EDT-002 is removed: a hook that maps a gesture to a gesture cannot know which sides a resize moves, so the select tool calls the service where it computes each gesture (`Targets::snap_box` for a move, `snap_sides` for a resize), and the creation tools and the guide drag call `snap_point`. The numeric commands, nudges and `arrange` stop calling the hook (FR-38). Bounds are `arrange::bounds`, as SPEC-EDT-007 foresaw.
- **Why stateless matching.** No snap is remembered between events (FR-33): the result depends only on the document, the options, the viewport and the pointer, which keeps recorded input replayable and the remote case of FR-41 trivial. The cost is no hysteresis; the threshold of 6 CSS px was chosen with that in mind.
- **Guide gestures belong to the session, as text editing does.** A drag from a ruler must work with every tool, and moving a guide is the same gesture. `session::guides` holds one drag state machine; the session starts it for a press that carries `ruler`, and the select tool hands a press on a guide over with `ToolContext::begin_guide_drag(id)`, as it hands a double-click on a text to the session's text editor (`begin_text_edit_at`, SPEC-TYP-002). The tool receives no more of that gesture. The drag changes the document through one interaction, like a tool (SPEC-EDT-003 FR-16).
- **Rulers are drawn by the interface from the engine's scale.** The phase file listed ruler rendering with the overlay pass. The overlay has no text ([rendering-engine.md](../../architecture/rendering-engine.md#4-overlay); SPEC-EDT-002 FR-31 made the same choice for the readout), ruler chrome must follow the theme, forced colors and the interface's font, and rulers drawn on the canvas would cover part of it, so that every use of the canvas's size (fitting, centering, keyboard placement, the pan limit) would need insets. Rulers beside the canvas need none of that: the canvas is simply smaller. The engine still owns the logic: it computes the scale (`session::rulers`) and the interface only draws ticks at the positions and with the values it is given (TR-9). The cost is that ticks may trail the canvas by a frame during a pan, since they are drawn by the main thread; guides and grids, which must stay in step with the content, are in the overlay. The phase file's deliverable is reworded in this change (open question 3).
- **Presses on a ruler reach the engine as pointer input.** The canvas host forwards pointer events that begin on a ruler through the same `input` messages as the canvas's, with positions in canvas CSS pixels (negative on the ruler) and the additive `ruler` member on `PointerDown`. Deciding what the drag does, where the guide is and when it is removed is the engine's.
- **Overlay order.** The session builds the overlay back to front: pixel grid, layout grid, guides (`session::grid`, `session::guides`), then the tool's overlay (outlines, handles, the marquee), then the smart guides of the gesture in progress. The first three do not depend on the tool, so they are not part of `Tool::overlay`.
- **The palette is a view of the command registry** ([frontend-architecture.md](../../architecture/frontend-architecture.md#commands-shortcuts-and-menus)). It adds no command system: rows are `CommandSpec`s, enabling is `isEnabled`, running is `runCommand`. `CommandSpec` gains one optional member, `palette`. The search is interface code about titles; it is not editing logic and has no engine counterpart.
- **Feature folders.** `apps/web/src/features/guides/` (the rulers, the guides dialog, the grid dialog) and `apps/web/src/features/palette/` (the palette and `fuzzy.ts`); the commands are `CommandSpec`s in `apps/web/src/commands/view-commands.ts`. The two features do not import each other.
- **Decisions forced:** ADR-028, accepted with this specification, for the document model, the op set and the file format. The bridge gains commands, view models and fields, all additive.

## 6. Data structures

In `chromavel-core` (`guide.rs`, re-exported from the crate root):

```rust
/// Unique within the document, from the `IdGenerator`, never reused (SPEC-COL-001 FR-1).
pub struct GuideId(u128);

/// `Horizontal`: the line y = position. `Vertical`: the line x = position.
#[serde(rename_all = "camelCase")]
pub enum GuideAxis { Horizontal, Vertical }

pub struct Guide {
    id: GuideId,
    axis: GuideAxis,
    position: f64,              // page units; finite, |position| ≤ 1e9
    unknown: UnknownMembers,    // kept on round trip (FR-19)
}

pub const MAX_GUIDES_PER_PAGE: usize = 1_000;

pub struct Page {
    // … `id`, `name`, `children`, `extensions`, `unknown`
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    guides: Vec<Guide>,
}

/// Only fields that are `Some` are changed. The axis is not patchable.
pub struct GuidePatch { pub position: Option<f64> }

pub enum Op {
    // …
    /// Inverse: `RemoveGuide`. Fails when the page holds the ID or 1,000 guides.
    InsertGuide   { page: PageId, guide: Guide, index: usize },
    /// Inverse: `InsertGuide` with the removed guide and its index.
    RemoveGuide   { page: PageId, id: GuideId },
    /// Inverse: `SetGuideProps` with the previous values of the fields set.
    SetGuideProps { page: PageId, id: GuideId, patch: GuidePatch },
}
```

`PropMask` gains `GUIDES`; the three ops report `Change { page, kind: Props(GUIDES) }`. `Document` gains `Page::guides()` and `Document::guide(page, id)`. Validation gains invariant I-13: on every page, guide IDs are distinct, there are at most `MAX_GUIDES_PER_PAGE`, and every position is finite and within 1e9. A guide ID is drawn with `GuideId::generate(ids)`, as every other ID is.

In `document.json`, a page object may hold:

```json
"guides": [
  { "id": "5f0c…", "axis": "horizontal", "position": 120 },
  { "id": "5f0d…", "axis": "vertical", "position": 640.5 }
]
```

**File-format impact:** additive, no migration. `guides` is a new optional page member, omitted when empty, read as empty when absent; `format_version` stays 1 (rule 2 of the compatibility policy). The JSON Schema is regenerated (`just gen-schema`). The op format gains three op kinds within `OP_FORMAT_VERSION` 1: no ops are persisted or sent yet, and a reader that does not know a kind rejects the whole transaction (SPEC-COL-001 TR-3); the snapshot `op-format-v1.json` gains one op of each.

New wire types in `chromavel-engine` (`protocol/aids.rs`, re-exported from `protocol`), generated to TypeScript:

```rust
#[serde(rename_all = "lowercase")]
pub enum Unit { Px, Mm, Cm, In, Pt }

/// The view options of FR-1.
#[serde(rename_all = "camelCase")]
pub struct ViewOptions {
    pub rulers: bool,
    pub unit: Unit,
    pub grid: bool,
    pub grid_spacing: f64,
    pub grid_major: u32,
    pub pixel_grid: bool,
    pub guides: bool,
    pub guides_locked: bool,
    pub snapping: bool,
    pub snap_guides: bool,
    pub snap_grid: bool,
    pub snap_objects: bool,
}

/// `SetViewOptions`: every member optional, named as in `ViewOptions`.
pub struct ViewOptionsPatch { /* Option<…> per member */ }

/// The `ViewOptions` view model.
#[serde(rename_all = "camelCase")]
pub struct ViewOptionsState {
    pub options: ViewOptions,
    /// Page units in one `options.unit` (FR-6).
    pub unit_size: f64,
}

/// The `Guides` view model: the shown page's guides, in their order.
pub struct GuidesState { pub guides: Vec<GuideInfo> }
pub struct GuideInfo { pub id: GuideId, pub axis: GuideAxis, pub position: f64 }

/// The `Rulers` view model (FR-8).
pub struct RulersState {
    pub unit: Unit,
    /// Decimals of the labels (FR-7).
    pub decimals: u32,
    /// The top ruler: along x.
    pub horizontal: RulerScale,
    /// The left ruler: along y.
    pub vertical: RulerScale,
}

/// Major tick `k` (0, 1, …) is at `first + k × spacing` canvas CSS px and is labeled
/// `first_value + k × step`; `first` ≤ 0, so the ticks cover the ruler from its start.
#[serde(rename_all = "camelCase")]
pub struct RulerScale {
    pub first: f64,
    pub spacing: f64,
    pub first_value: f64,
    pub step: f64,
    /// Equal parts of a major interval that minor ticks mark; 1: none.
    pub divisions: u32,
    /// The selection's bounds along the axis, in canvas CSS px; absent without one.
    pub selection: Option<[f64; 2]>,
}

pub enum Command {
    // …
    SetViewOptions { options: ViewOptionsPatch },
    AddGuide { axis: GuideAxis, position: Option<f64> },
    SetGuide { id: GuideId, position: f64 },
    RemoveGuides { ids: Vec<GuideId> },
    ClearGuides,
}

pub enum ViewModelKind { /* … */ Guides, ViewOptions, Rulers }
pub enum ViewModelPatch {
    // …
    Guides      { revision: u32, state: GuidesState },
    ViewOptions { revision: u32, state: ViewOptionsState },
    Rulers      { revision: u32, state: Option<RulersState> },
}

pub enum InputEvent {
    PointerDown {
        // …
        /// The press began on the ruler that creates guides of this axis (FR-26).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ruler: Option<GuideAxis>,
    },
    // …
}

pub enum ReadoutKind { /* … */ Guide }   // `value`: the position and 0
```

In the engine, not on the wire (illustrative):

```rust
// session::snap
pub const THRESHOLD: f64 = 6.0;        // CSS px
pub const COINCIDENT: f64 = 1e-6;      // page units, FR-39
pub enum TargetKind { Guide, Artboard, Node, Spacing, Grid, PixelGrid }
/// What a gesture may snap to, collected once and reused until the document or
/// the viewport changes (FR-31, FR-32, FR-41).
pub struct Targets { /* per axis: targets sorted by coordinate; candidate bounds; grid frames */ }
impl Targets {
    pub fn collect(doc: &Document, page: PageId, exclude: &[NodeId], options: &ViewOptions,
                   viewport: &Viewport, text: &dyn TextExtents) -> Targets;
    pub fn snap_box(&self, bounds: Rect, axes: Axes) -> Snap;                 // FR-34, FR-35
    pub fn snap_sides(&self, bounds: Rect, sides: Sides) -> Snap;             // FR-36
    pub fn snap_point(&self, point: Point, axes: Axes, kinds: Kinds) -> Snap; // FR-28, FR-37
}
/// The correction in page units and what FR-39 shows.
pub struct Snap { pub delta: Vec2, pub matches: Vec<Match> }
pub fn overlay(snap: &Snap, viewport: &Viewport, out: &mut OverlayList);

// session::guides
pub const REACH: (f64, f64) = (4.0, 8.0);   // CSS px: mouse; touch and pen
pub fn guide_at(guides: &[Guide], viewport: &Viewport, at: Point, reach: f64) -> Option<GuideId>;
pub fn overlay(guides: &[Guide], hot: Option<GuideId>, viewport: &Viewport, out: &mut OverlayList);

// session::rulers, session::grid
pub fn scale(unit: Unit, dpi: f64, viewport: &Viewport, selection: Option<Rect>) -> RulersState;
pub fn unit_size(unit: Unit, dpi: f64) -> f64;
pub fn overlay(doc: &Document, page: PageId, options: &ViewOptions, viewport: &Viewport,
               out: &mut OverlayList);
```

`ToolContext` gains `snap_targets(exclude: &[NodeId]) -> Targets`, `guide_at(position, pointer_type) -> Option<GuideId>` and `begin_guide_drag(id) -> bool`; `ToolView` gains `options: &ViewOptions`. `CommandKind` gains `AddGuide`, `SetGuide`, `RemoveGuides` and `ClearGuides`, registered by `guides::register`; `resolvers::LABELS` gains the four labels of FR-23.

In the web application:

```ts
// apps/web/src/commands/registry.ts
export interface CommandSpec {
  // …
  /** `false` keeps the command out of the command palette (SPEC-EDT-011 FR-43); absent: listed. */
  palette?: boolean;
}

// apps/web/src/stores/preferences.ts
export interface Preferences {
  // …
  /** The view options last reported by the engine (SPEC-EDT-011 FR-3); absent until then. */
  viewOptions?: ViewOptions;
}

// apps/web/src/features/palette/fuzzy.ts
/** FR-46: the class (1 – 6) and the stretch of the match, or null. */
export function match(query: string, title: string, group: string): { rank: number; span: number } | null;
```

## 7. API or engine interfaces

All additive to SPEC-ENG-003; the protocol version does not change.

| Interface | Kind | Description |
| --- | --- | --- |
| `SetViewOptions { options }` | Command (editor state) | FR-1, FR-2. Allowed in read-only sessions and without a document; not undoable; does not commit an active interaction; rebuilds the overlay and the affected view models |
| `AddGuide { axis, position? }` | Command | FR-21. One `InsertGuide`; label `command.add_guide`; sets the option `guides` |
| `SetGuide { id, position }` | Command | FR-22. One `SetGuideProps`; label `command.move_guide` |
| `RemoveGuides { ids }` | Command | FR-22. One `RemoveGuide` per guide; label `command.remove_guide` with the count |
| `ClearGuides` | Command | FR-22. One `RemoveGuide` per guide of the shown page; label `command.clear_guides` with the count |
| `ViewModel ViewOptions` | Event | The options and `unitSize`; sent on subscription and when either changes (the unit size also when the document's resolution does) |
| `ViewModel Guides` | Event | The shown page's guides; sent when a page change with `GUIDES` applies, from any origin, and when the document or the shown page changes |
| `ViewModel Rulers` | Event | FR-8; sent when the viewport, the unit, the resolution or the selection's bounds change while `rulers` is on; `null` when it is off or no document is open |
| `PointerDown.ruler` | Input (additive field) | FR-26; absent for presses on the canvas |
| `Tool` view model `readout` kind `guide` | Event (additive value) | FR-29 |
| `InsertGuide`, `RemoveGuide`, `SetGuideProps` | Ops | Section 6; applied locally, by undo and redo, and by `apply_remote` |
| `Page::guides()`, `Document::guide(page, id)` | Rust (core) | Queries |
| `ToolContext::snap_targets`, `guide_at`, `begin_guide_drag` | Rust | Section 6 |
| `chromavel validate`, `convert`, `render`, `export` | CLI | Read and write guides with the document; `render` and `export` never draw them |

*Error codes introduced:*

| Code | When |
| --- | --- |
| `view.invalid_option` | `SetViewOptions` with a value outside its range or not finite |
| `guide.not_found` | `SetGuide` or `RemoveGuides` names an ID that is not a guide of the shown page |
| `guide.limit` | `AddGuide`, or a guide drag from a ruler, on a page that holds 1,000 guides |
| `guide.invalid` | A position that is not finite or beyond 1e9 in magnitude |

Existing codes used: `session.read_only`, `session.no_document`, `format.invalid_document`. Each new code has a catalog message: "That setting is not valid.", "That guide no longer exists.", "This page cannot hold more guides.", "That position is not valid."

## 8. UI requirements

The visual system is [apps/web/DESIGN.md](../../../apps/web/DESIGN.md), which gains the colors named here; this section says what the controls are and how they behave.

- **Rulers.** Two strips 24 CSS px thick inside the canvas region, on the panel surface color with a hairline toward the canvas, drawn on one 2D canvas element each (not the editing canvas) from the `Rulers` store: major ticks with labels in the smallest interface font size, minor ticks shorter, the selection's extent as a band in the selected tint. The vertical ruler's labels read upward. The pointer over a ruler shows `ns-resize` on the top one and `ew-resize` on the left one. The browser's context menu does not open on them. They are `aria-hidden`.
- **Corner.** A 24 × 24 CSS px button showing "px", "mm", "cm", "in" or "pt", named "Ruler units", that opens a menu of the five unit commands with the current one checked.
- **Colors on the canvas.** Engine constants, the same in both themes since they lie on the design, not on the chrome: guides `#00a3e0`; a hovered or dragged guide the accent `#b5179e`; smart guides and spacing markers `#ff5c00`; layout grid `#4c6ef5` at 20 % alpha and major lines at 45 %; pixel grid `#808080` at 25 %.
- **Menus.** FR-52. The toggles are checked from the `ViewOptions` view model, so a toggle shows the engine's state, never an optimistic one.
- **Shortcuts.** The table of section 3, added to the shortcut map of SPEC-EDT-008. `Mod`+`K` focuses the browser's search or address bar in Chromium and Firefox, and the editor prevents it, as it does for the shortcuts of SPEC-EDT-008 section 8; the palette is also the first item of the Help menu. `Shift`+`R` types a letter in text fields and is suspended there. The six new shortcuts and `Mod`+`K` are verified in Chromium and Firefox on Linux (T-28); one that a browser keeps for itself is recorded under [KL-08](../../tasks/known-limitations.md#kl-08--shortcuts-reserved-by-the-browser) and stays in the menus and the palette.
- **Guides dialog.** FR-53. A modal `Dialog` of `packages/ui` with a scrolling list; each row a label ("Horizontal", "Vertical"), a `NumberField` named "Position" with the unit as its suffix (expressions, stepping and scrubbing as SPEC-EDT-006 defines them for number fields), and an icon button "Remove guide". Below the list, "Add horizontal guide", "Add vertical guide" and "Remove all"; "Close" closes it. Removing a guide moves focus to the next row's field, or to "Add horizontal guide" when none is left. The dialog works while guides are hidden or locked, and says "Guides are hidden." above the list while they are hidden.
- **Grid settings dialog.** FR-15. Two number fields, "Spacing" (in the ruler's unit, 0.01 – 100,000 page units) and "Major line every" (1 – 100, suffix "lines"), and "Close". Values apply when committed; a refused value is shown as invalid and announced, as the properties panel's fields are.
- **Command palette.** FR-42 – FR-50. A modal dialog named "Command palette", placed in the upper third of the window, as wide as the design system's dialog width: a search field with the placeholder "Search commands", and under it the list, at most ten rows high, scrolling. A row: the title, the group in the secondary text color, the "On" mark, the shortcut at the trailing edge; a disabled row is dimmed and shows its reason in place of the group. Built on React Aria Components' `Autocomplete` with a `SearchField` and a `ListBox`, so that focus stays in the field. Symbols and words of shortcuts are those of SPEC-EDT-008 FR-37. Reduced motion: no animation is added.
- **Readout.** The guide's position is shown next to the pointer during a guide drag, in the ruler's unit with its abbreviation, hidden from assistive technology like the other readouts.
- **Announcements.** FR-50 and FR-54, through the existing live regions, debounced with the selection's.
- **Touch and pen.** Guides can be dragged from the rulers and moved with touch and pens, with the larger reach of FR-27. The modifier of FR-30 needs a keyboard; the Snapping toggle serves without one.
- **Localization.** TR-13. The pseudo-locale shows every new string transformed. Numbers on the rulers and in the dialogs use the locale's format.

## 9. Edge cases

| Case | Expected behavior |
| --- | --- |
| No document | View options can be set; no grid, guide or ruler scale is drawn; guide commands fail with `session.no_document`; the palette works |
| Read-only session | Options, rulers, grids and the palette work, and guides are drawn; nothing snaps, since no gesture changes the document; guide commands fail with `session.read_only`; a press on a ruler or a guide does nothing |
| File of v0.1 | Opens with no guides and looks as before; saving it writes no `guides` member until a guide exists |
| File with guides opened by a v0.1 build | The build keeps `guides` as an unknown page member and writes it back unchanged |
| `guides` member malformed, or over 1,000 entries | The file is refused with `format.invalid_document`, a schema error naming the member (TR-7) |
| A guide with members this build does not know | Kept and written back |
| Two guides at one position | Both exist and are drawn as one line; a press takes the later one; snapping matches the coordinate once |
| 1,000 guides on the page | A drag from a ruler shows no guide and reports `guide.limit` once, as a toast; `AddGuide` fails with it |
| Guide dragged from a ruler while guides are hidden | The option `guides` turns on when the guide is added |
| Guide dragged while `guidesLocked` is on | A new one can be dragged from a ruler; existing ones are not hit, so the press reaches the nodes below |
| Guide released exactly where it was | No history step (SPEC-ENG-002 FR-10) |
| A guide is removed by a remote transaction while it is dragged | The drag is cancelled cleanly and nothing is recorded (SPEC-COL-001 FR-12) |
| Undo during a guide drag | The drag is committed first (SPEC-EDT-003 FR-18), then undone |
| The shown page changes or the document is replaced during a guide drag | The drag is interrupted as SPEC-EDT-003 FR-18 has it |
| Rotated or flipped artboard | No grid inside it and no grid targets; its bounds still give artboard targets |
| Zoom below the density limit | Fewer or no grid lines are drawn, and only drawn lines are snapped to (FR-12, FR-31) |
| Layout grid and pixel grid both drawn | Both are drawn; a snap line takes the nearer line of either |
| Rotated moved node | Its bounds are the extent it covers on the page; they snap like any other |
| Rotated selection box resized | No snapping (FR-36) |
| Proportional resize near targets on both axes | Only the axis that decides the size snaps; the other follows |
| `Mod`-press that selects the deepest node, then a drag with `Mod` still held | The drag does not snap until `Mod` is released (FR-30) |
| `Alt`-drag of a copy | The copy snaps to its original |
| Moved nodes in different parents | The union of their bounds snaps; siblings of a shared group parent are candidates only when they share one |
| More than one target at the same coordinate | One correction; every match is shown (FR-39) |
| Candidates outside the viewport | Not targets; after a pan or zoom during the gesture the targets are those of the new view (FR-41) |
| Snapping with `snapping` on and every `snap…` option off | Nothing snaps; nothing is shown |
| Selection moved by arrow keys next to a guide | Not snapped (FR-38) |
| Unit other than `px` at a resolution other than 96 | Rulers, the guide and grid dialogs convert through the document's resolution; positions are stored in page units |
| Very high or very low zoom | The scale of FR-7 keeps major ticks 64 to 160 CSS px apart; in `px` above 6,400 % a major tick is one unit, further apart than that, and there are no minor ticks |
| Window too small for rulers | The rulers stay; the canvas keeps its minimum size as SPEC-EDT-010 defines it |
| Palette opened while a text is edited on the canvas | It opens; the text edit ends as it does when a menu takes focus, and the command then runs on the result |
| Palette command that opens a dialog or a file picker | The palette closes first, then the dialog or picker opens as from the menu |
| Palette query with no match | "No matching commands"; `Enter` does nothing |
| A command becomes disabled while the palette is open | Its row shows the state it has when chosen; a disabled one does not run (FR-47) |
| Query in another letter case or with accents | Compared as FR-46 normalizes both |
| `Mod`+`K` while a modal dialog is open | Nothing (FR-49) |
| Stored view options from a later version or damaged | Ignored member by member; the defaults apply (FR-3) |
| Device loss or a lost WebGL2 context | The overlay is rebuilt with the frame after recovery, as the selection's is |

## 10. Testing scenarios

| ID | Level | Scenario | Covers |
| --- | --- | --- | --- |
| T-1 | Unit (`chromavel-core`) | Each guide op applies and its inverse restores the document; errors for a repeated ID, a missing page or guide, the limit and positions that are not finite; the `GUIDES` change record; `validate` with I-13; pages inserted and removed carry their guides | FR-16 – FR-18, TR-6 |
| T-2 | Property (`chromavel-core`) | Random sequences of guide ops mixed with the existing ops: apply then inverse gives a structurally equal document and `validate` holds; 10,000 cases in release with the SPEC-ENG-002 property tests | FR-18, TR-6 |
| T-3 | Snapshot | `op-format-v1.json` with one op of each new kind; lossless round trip; a transaction with an unknown kind is still rejected whole | TR-6 |
| T-4 | Unit (`chromavel-core`) | Tolerant mode: guide ops on a missing page or guide, a repeated ID, an index past the end and an insert past the limit are skipped or clamped and reported; undo of a removal after a remote change | TR-6 |
| T-5 | Unit and fuzz (`chromavel-core`, `chromavel-io`) | `guides` round trip; omitted when empty; the version 1 fixtures load with none; each malformed form and too many guides are schema errors; unknown members of a guide are kept; the JSON Schema is current; the loader fuzz test's document holds guides (20,000 cases); a new fixture `tests/fixtures/format/v1/guides.chromavel` renders equal to its golden image, which shows no guide | FR-19, FR-20, TR-7 |
| T-6 | Session | `AddGuide` with and without a position, `SetGuide`, `RemoveGuides`, `ClearGuides`: one history step each with its label, undo and redo, the commands without effect, each error, read-only and no document, an active interaction committed first, the `Guides` view model's patches for local, undone and remote changes, `DocumentDirty`; the shared command script gains these steps and gives the same result natively and in WebAssembly | FR-21 – FR-24, TR-4, TR-8 |
| T-7 | Session | `SetViewOptions`: defaults, patches, each invalid value, kept across `NewDocument` and `LoadDocument`, allowed in read-only sessions, no history step, the revision unchanged, an active interaction not committed; the `ViewOptions` view model with the unit size at two resolutions | FR-1 – FR-3, FR-6 |
| T-8 | Unit and property (`session::rulers`) | The scale for every unit over the whole zoom range: major spacing within 64 – 160 CSS px (more only in `px`, where the step stays at 1), steps of 1, 2 and 5, the `px` minimum, divisions, decimals, `first` ≤ 0 < `first` + `spacing`, labels equal to page coordinates through the viewport within 1e-9, the selection's extent | FR-5 – FR-8 |
| T-9 | Unit (`session::snap`) | Target collection: which nodes are candidates (nesting, hidden, locked, outside the viewport, excluded nodes and their descendants, a shared group parent), artboards, guides, and each option turning its targets off; rotated bounds; the grid targets follow the drawn density | FR-31, FR-32 |
| T-10 | Unit (`session::snap`) | Matching: a pair exactly at the threshold snaps and just beyond does not, at zooms 0.5, 1 and 8; the nearest pair wins; every tie-break of FR-33; grid targets only when nothing else is in reach, and never for centers; independent axes; the three equal-spacing targets and their conditions; every coincident match is reported with its span | FR-33 – FR-35, FR-39, TR-3 |
| T-11 | Property (`session::snap`) | For random documents, boxes and zooms: a correction is at most the threshold per axis; after it a snap line equals its target within 1e-9; with nothing in reach, and with `snapping` off, the result is identical to the gesture without snapping | FR-30, FR-33, TR-3 |
| T-12 | Input script (`tests/input/snapping.json`) | A move snapping to an artboard's center, a node's edge and a guide; `Mod` pressed and released during the drag; `Shift` along an axis and along a diagonal; an `Alt`-drag snapping to its original; one history step; Escape reverts; replayed natively and in WebAssembly | FR-30, FR-34, FR-40, TR-4 |
| T-13 | Input script (`tests/input/snapping.json`) | Resizes by an edge and by a corner, with proportions kept, from the center, through the anchor, and of a rotated box; a rectangle drawn from a snapped press to a snapped pointer on guides and on the grid; a square with `Shift`; a line's end; a click placement | FR-36, FR-37 |
| T-14 | Input script (`tests/input/guides.json`) | A drag from each ruler adds a guide as one step; released outside adds nothing; a guide is moved, and removed by dragging it out; locked and hidden guides are not hit; the precedence over a node and under a handle; snapping to a node's edge, rounding, `Mod`; the readout and the cursors; Escape; a read-only session; replayed natively and in WebAssembly | FR-26 – FR-29, TR-4 |
| T-15 | Golden (`chromavel-cli` golden tests; `compositor.spec.ts` in browsers) | Scenes `overlay-grid` (layout grid with major lines on an artboard, none on a rotated one), `overlay-pixel-grid` (zoom 1,600 %), `overlay-guides` (guides of both axes with one hovered) and `overlay-snap` (a move in progress showing two smart guides, a matched guide and equal-spacing markers) | FR-11 – FR-14, FR-25, FR-29, FR-39, TR-5 |
| T-16 | Session | The overlay's order and conditions: density steps at the 8 CSS px limits, the pixel grid at zoom 8 and not just below, guides hidden by the option, smart guides only while corrected; line counts within TR-5; an export, a thumbnail and the selection's picture of a design with every aid on are byte-identical to those with every aid off | FR-12 – FR-14, FR-20, FR-25, TR-5 |
| T-17 | Performance (`tests/input_perf.rs`, release, in `just test-rust`) | The mean time per pointer event of a recorded drag of 20 nodes among 1,000 visible candidates with `snapping` on and off, their difference, and the time to collect the targets | TR-1, TR-2 |
| T-18 | Session | A remote transaction during a move changes the targets from the next event; a remote `RemoveGuide` of the dragged guide cancels the drag; a viewport change during a move changes the candidates | FR-41 |
| T-19 | Fuzz and unit (`protocol/tests.rs`, `tests/fuzz.rs`) | The wire format of every new message; random guide commands, view options and ruler presses in the session fuzz test never panic and keep the document valid | TR-8 |
| T-20 | Unit (web, `fuzzy.test.ts`) | Each class of FR-46 and their order; the stretch ordering; case, accents and spaces; no match; 500 commands filtered within TR-11's time | FR-46, TR-11 |
| T-21 | Component (web) | The palette on the real registry: every command of each screen is listed except the three of FR-43, and the test fails if a fourth is excluded; choosing each listed, enabled command calls `runCommand` with its ID after the palette closed and focus returned; rows show title, group, shortcut and "On"; disabled rows, their reason and the announcement; every key of FR-49; the result count's announcement; axe | FR-42 – FR-50, TR-12 |
| T-22 | Component (web) | The rulers draw the ticks and labels of a given `Rulers` state, in the locale's number format, and nothing of their own; the corner's menu; the guides dialog (rows, order, committing a position, adding with the focus move, removing, the empty state, read-only, announcements); the grid dialog; the view commands' checked states and announcements; the preferences store keeps and restores the options and falls back on damaged data | FR-3, FR-8 – FR-10, FR-15, FR-51 – FR-54, TR-9 |
| T-23 | End-to-end (`rulers-guides.spec.ts`) | Rulers by the menu and by `Shift`+`R`, the canvas keeping its center; a guide dragged from each ruler, moved, and dragged back; lock, hide and clear; undo of each; the guides are there after a reload (autosave) and after "Save to file…" and "Open file…"; `chromavel validate` accepts the saved file and `chromavel export` of it shows no guide; the layout grid and the pixel grid appear and disappear with zoom, checked on captured frames of the test-hooks build | FR-4, FR-11 – FR-14, FR-19, FR-20, FR-25 – FR-27; criteria 2, 5, 6 |
| T-24 | End-to-end (`snapping.spec.ts`) | A rectangle dragged near the artboard's center reads the centered X and Y in the properties panel exactly, and the smart guides are on the captured frame; with `Mod` held, and with Snapping off, it reads the unsnapped values; a resize to a guide; a rectangle drawn on the grid; one undo each | FR-30, FR-34, FR-36, FR-37, FR-39; criterion 1 |
| T-25 | End-to-end (`command-palette.spec.ts`) | `Mod`+`K` opens the palette on the home screen and in the editor; "rul" puts "Rulers" first and `Enter` turns the rulers on; one command of every group runs from it, among them one that opens a dialog and one that changes the document; a disabled command does not run; the palette closes with Escape and `Mod`+`K`; focus returns to the canvas | FR-42 – FR-49; criterion 3 |
| T-26 | Accessibility (`rulers-guides-a11y.spec.ts`, `command-palette.spec.ts`) | Keyboard only: open the palette, run "Edit guides…", add a guide, type its position, remove it, undo; axe on the palette, the guides dialog, the grid dialog and the editor with rulers shown, in both themes; forced colors; no keyboard trap | TR-12, US-9 |
| T-27 | End-to-end (`pseudo-locale.spec.ts`) | Every new string of the menus, the dialogs, the palette, the corner and the announcements is transformed by the pseudo-locale | TR-13 |
| T-28 | End-to-end (`shortcuts.spec.ts`) | Each new shortcut has its effect with focus on the canvas and the browser does nothing of its own, in Chromium and Firefox; the menus and the shortcuts reference show them; the two new canvas keys are in the reference | FR-51, FR-55, section 8 |
| T-29 | Performance (`snapping-performance.spec.ts`, Chromium) | A drag among 1,000 visible shapes with Snapping on: the engine's time per pointer event against the same drag with it off, and no main-thread task over 50 ms; the palette's opening time | TR-1, TR-11 |
| T-30 | Build | `just size-check` | TR-14 |

## 11. Acceptance criteria

- [x] 1. Dragged nodes snap within the screen-space threshold to guides, grid lines, artboard edges and centers and other nodes' edges and centers, and the overlay shows which edge or center matched (T-10, T-12, T-15, T-24).
- [x] 2. Guides persist in the file and can be locked, hidden and cleared (T-5, T-14, T-23).
- [x] 3. Every registered command can be run from the palette, the three of FR-43 excepted (T-21, T-25).
- [x] 4. Resizing and drawing snap as moving does, and equal gaps are marked (T-10, T-13, T-15).
- [x] 5. Guides are added, moved and removed by the pointer and by the keyboard, each as one undo step, and survive undo and redo exactly (T-6, T-14, T-23, T-26).
- [x] 6. The rulers show page coordinates in the chosen unit at every zoom and pan; the layout grid and the pixel grid are drawn as specified (T-8, T-15, T-16, T-22, T-23).
- [x] 7. `Mod` held, and the Snapping toggle, turn snapping off, and a gesture without snapping is identical to v0.1's (T-11, T-12, T-24).
- [x] 8. Snapping adds under 1 ms per pointer event with 1,000 visible nodes (T-17; T-29 reported).
- [x] 9. Files of v0.1 open unchanged, and exports, thumbnails and copied pictures never show guides, grids or smart guides (T-5, T-16, T-23).
- [x] 10. The palette and the guides are fully operable by keyboard and pass the accessibility checks; every new string comes from the catalog (T-21, T-26, T-27).
- [x] 11. Gestures with snapping, creation and guides replay identically natively and in WebAssembly (T-6, T-12, T-14).
- [x] 12. The size budgets hold (T-30).

## 12. Dependencies

| Kind | Item |
| --- | --- |
| Requires (milestones or specifications) | M3.4 and M3.10. [SPEC-EDT-002](selection-and-transform.md) (the gesture pipeline, the readout), [SPEC-EDT-003](tool-system.md) (gestures, the overlay), [SPEC-EDT-004](creation-tools.md), [SPEC-EDT-007](alignment-and-distribution.md) (`arrange::bounds`), [SPEC-EDT-001](viewport-navigation.md), [SPEC-EDT-008](clipboard-shortcuts-and-context-menus.md) and [SPEC-EDT-010](application-shell.md) (the command registry, shortcuts, menus), [SPEC-EDT-006](properties-panel.md) (number fields, the preferences store), [SPEC-ENG-001](../engine/document-model.md), [SPEC-ENG-002](../engine/operations-and-history.md), [SPEC-ENG-003](../engine/engine-bridge.md), [SPEC-ENG-004](../engine/project-file-format.md), [SPEC-COL-001](../collaboration/collaboration-readiness.md) |
| Requires (decisions or open questions) | [ADR-028](../../architecture/technical-decisions.md#adr-028-guides-are-page-data-with-their-own-ops) (accepted with this specification); ADR-017. No open question of [open-questions.md](../../architecture/open-questions.md) blocks it |
| Third-party libraries | None new. The palette uses `Autocomplete`, `SearchField` and `ListBox` of React Aria Components, already a dependency |
| Enables | M3.14 (guides and grids per page with several pages and artboards), M4.3 (the crop tool's handles snap through `snap_sides`), M5.2 (path points as targets), shortcut customization (v0.3) |

## 13. Implementation checklist

Tasks in the [backlog](../../tasks/backlog.md): this specification is T-0255; steps 1 – 3 are T-0256, 4 – 6 are T-0257, 7 – 8 are T-0258, 9 – 11 are T-0259, 12 – 14 are T-0260, 15 – 18 are T-0261, 19 – 20 are T-0262 and 21 – 23 are T-0263.

- [x] 1. `chromavel_core::guide`, `Page.guides`, invariant I-13 and the queries; the property-test generators make guides (T-1's model part).
- [x] 2. The three guide ops with inverses, change records, history accounting and tolerant mode; the op snapshot (T-1 – T-4).
- [x] 3. `guides` in `document.json`, the limits, the JSON Schema, the fixture and the fuzz document; the CLI reads and writes them; SPEC-ENG-001, SPEC-ENG-002, SPEC-ENG-004 and SPEC-COL-001 amended (T-5).
- [x] 4. `session::view_options` with `SetViewOptions` and the `ViewOptions` view model (T-7).
- [x] 5. `session::guides`: the four commands as registered resolvers, their labels and codes, the `Guides` view model; the shared script's steps (T-6, T-19's command part).
- [x] 6. `session::rulers` with the `Rulers` view model; generated types and the three engine-client stores; SPEC-ENG-003 amended (T-8).
- [x] 7. `session::snap`: target collection and matching for boxes, sides and points (T-9, T-10's matching part, T-11).
- [x] 8. Equal-spacing targets; the smart-guide overlay items; the performance test in `just test-rust` (T-10, T-17).
- [x] 9. Snapping in the select tool's move and resize, with `Mod`; `transform::snap` removed, and the numeric commands, nudges and `arrange` no longer call a hook (T-12, the resize part of T-13).
- [x] 10. Snapping in the creation tools (T-13).
- [x] 11. Targets refreshed on remote and viewport changes; the golden scene `overlay-snap`; the recorded script replayed in WebAssembly; SPEC-EDT-002, SPEC-EDT-004 and SPEC-EDT-007 amended (T-15's part, T-18).
- [x] 12. `session::grid`: the layout grid and the pixel grid in the overlay with the session's overlay order (T-16, T-15's grid scenes).
- [x] 13. Guides in the overlay; `PointerDown.ruler`; the session's guide drag from a ruler; the select tool's hover, cursor and hand-over; the readout (T-14).
- [x] 14. The golden scene `overlay-guides`; the recorded guide script in WebAssembly; the session fuzz test's new inputs; SPEC-EDT-003 and SPEC-EDT-001 amended (T-15, T-19).
- [x] 15. `view-commands.ts`: the commands, their shortcuts, the View menu, the announcements; the view options in the preferences store, sent when the engine is ready (T-22's command and preferences parts).
- [x] 16. The rulers and the corner beside the canvas, the canvas host forwarding ruler presses, the readout's guide kind (T-22's ruler part).
- [x] 17. The guides dialog and the grid settings dialog (T-22's dialog part).
- [x] 18. The two canvas keys in the shortcuts reference; `apps/web/DESIGN.md`; SPEC-EDT-008 and SPEC-EDT-010 amended.
- [x] 19. `CommandSpec.palette`, `fuzzy.ts` and the palette's list model (T-20).
- [x] 20. The palette dialog, `help.commandPalette` in the Help menu and on `Mod`+`K` (T-21).
- [x] 21. Browser tests: `rulers-guides.spec.ts`, `snapping.spec.ts`, `command-palette.spec.ts`, the accessibility, pseudo-locale and shortcut tests, the overlay scenes in `compositor.spec.ts` (T-15, T-23 – T-28).
- [x] 22. `snapping-performance.spec.ts` and `just size-check` (T-29, T-30).
- [x] 23. Verify the acceptance criteria; update documentation: this specification's status, the milestone, the feature inventory, the command tables of `CLAUDE.md` and the guidelines, the limitations (grid settings and view options are per device, not saved with the design; guides cannot be locked one by one; the properties panel does not use the ruler's unit; a browser-reserved shortcut, if any) and the debt register if T-17 or T-29 leaves any.

## Open questions

All resolved under the maintainer's standing instruction of 2026-12-16, with the recommended option, on 2026-12-20.

| # | Question | Needed by | Resolution |
| --- | --- | --- | --- |
| 1 | How do guides change: their own ops, or the page's list replaced whole through `PagePatch`? | Step 2 | Resolved: three ID-addressed ops, `InsertGuide`, `RemoveGuide`, `SetGuideProps` (ADR-028). A whole-list patch would repeat the debt of TD-51 for data that two people add to at the same time, and make every drag preview carry the list |
| 2 | Where do "locked" and "hidden" live: in the file with the guides, or in the editor? | Step 4 | Resolved: editor state, for all guides at once (`guides`, `guidesLocked`), as the phase file and the engine architecture have guide visibility; the file holds the guides themselves. A lock or a color per guide can be added later as members of the guide object without a format version, since it keeps unknown members |
| 3 | Are the rulers drawn in the overlay pass or by the interface? | Step 6 | Resolved: by the interface, beside the canvas, from a scale the engine computes (section 5). The overlay has no text, ruler chrome follows the theme, and rulers on the canvas would need insets in every use of its size. Grids, guides and smart guides are in the overlay pass. The phase file's deliverable is reworded |
| 4 | Where do the grid's settings and the other view options persist? | Step 15 | Resolved: in the preferences store, per device, sent to the engine at start. The phase file makes grid and ruler visibility editor state; a grid saved with the design waits for layout grids (out of scope) and is recorded as a limitation when the milestone closes |
| 5 | Which units, and how do they convert? | Step 6 | Resolved: `px`, `mm`, `cm`, `in`, `pt`, through the document's resolution (`dpi`, 96 by default), which the file format already holds. Only the rulers and the guide and grid dialogs use the unit; the properties panel stays in page units |
| 6 | Where is the ruler's zero, and to what are grids anchored? | Steps 6, 12 | Resolved: the rulers show page coordinates, so that they agree with the properties panel's X and Y; grids are anchored at each upright artboard's top left corner and drawn inside it, so that the pixel grid shows the pixels of that artboard's export. A zero per artboard was M3.14's to decide: [SPEC-EDT-012](artboards-and-pages.md) open question 9 keeps page coordinates |
| 7 | Does snapping need the spatial index of TD-05? | Step 8 | Resolved: no. Targets are collected by one scan per gesture and matched by binary search; the budget is 0.3 ms per event natively for 1,000 candidates (TR-1). TD-05 stays, with T-17 as its trigger |
| 8 | Which key turns snapping off for a moment? | Step 9 | Resolved: `Mod`, read at every event. It is the only modifier the bridge carries that move, resize and creation gestures do not use; design editors use the same key. A `Mod`-press that selects deeply then drags unsnapped until the key is released (section 9) |
| 9 | Threshold and hysteresis? | Step 7 | Resolved: 6 CSS px, no hysteresis: matching carries no state between events, for determinism and replay (section 5) |
| 10 | Which nodes are snap candidates? | Step 7 | Resolved: artboards, the page's and the artboards' direct children, and the siblings inside a shared group parent; visible and in the viewport; locked ones included (FR-31, FR-32). Deeper descendants would multiply targets without being what users align to |
| 11 | Do grid lines compete with other targets? | Step 7 | Resolved: no: grid lines are matched only on an axis where no guide, artboard, node or spacing target is in reach, and only lines that are drawn are targets (FR-33). A dense grid would otherwise win against every object |
| 12 | Who handles guide gestures: a tool, or the session? | Step 13 | Resolved: the session, as it handles text editing; the select tool hands a press on a guide over, and a press on a ruler starts the drag with any tool (section 5) |
| 13 | Does the lock stop the guide commands? | Step 5 | Resolved: no: the lock prevents moving guides by accident with the pointer; the dialog and "Clear guides" are deliberate |
| 14 | How are guides reachable by keyboard? | Step 17 | Resolved: a "Guides" dialog that lists, adds, positions and removes them (FR-53); rulers are not focusable |
| 15 | The palette's shortcut? | Step 20 | Resolved: `Mod`+`K` (`Mod`+`Shift`+`K` places an image; `Mod`+`Shift`+`P` belongs to Firefox; `Mod`+`P` prints) |
| 16 | Which commands are left out of the palette, and how are disabled ones shown? | Step 19 | Resolved: three, each declared in the registry with `palette: false` (FR-43); disabled commands are listed, dimmed, with their reason, and do not run (FR-47) |
| 17 | What does "fuzzy" mean exactly? | Step 19 | Resolved: six ordered classes of match on normalized titles (FR-46), not a numeric score, so that the order can be stated and tested |

## Change log

| Date | Change |
| --- | --- |
| 2026-12-21 | [SPEC-EDT-012](artboards-and-pages.md) (T-0264, M3.14) defines the shown page as the session's active page, which guides, grids, snapping targets, the rulers, the guides dialog and "Clear guides" follow (its FR-2, FR-48), and decides the question this specification left to it: the rulers keep the page's coordinates, with no zero per artboard (its open question 9). Section 3's definition, the "Enables" row and open question 6 say so |
| 2026-12-20 | Steps 21 – 23 done (T-0263), and with them the specification: the browser tests `rulers-guides.spec.ts` (T-23), `snapping.spec.ts` (T-24), `command-palette.spec.ts` (T-25 and the palette's part of T-26), `rulers-guides-a11y.spec.ts` (T-26), the additions to `pseudo-locale.spec.ts` (T-27) and `shortcuts.spec.ts` (T-28), `snapping-performance.spec.ts` (T-29) and the overlay scenes in `compositor.spec.ts` (T-15) pass in Chromium and Firefox; `just size-check` holds (T-30: 1,778.2 kB of 3,000 kB, 319.1 kB of 350 kB). The twelve acceptance criteria are verified. Fixed while testing: the rulers were as narrow as a canvas's intrinsic size (a replaced element is not stretched by its offsets), so most of the top ruler took no press; choosing an unavailable row in the palette announced its reason, then the result count due from the last keystroke replaced it; the test capture did not rebuild the overlay for its view. Measured in Chromium (T-29): the engine handles a pointer event of a move among 1,000 visible shapes in 10.6 ms with Snapping on and 11.1 ms with it off, the frames it draws on SwiftShader included, so snapping's share is below the noise of the measurement and within the phase file's 1 ms; no main-thread task over 50 ms; the palette opens in 27 ms (TR-11: 100 ms). TR-14's budgets hold, but the palette and the dialogs load with the first paint, since the build is one bundle (TD-55). `overlay-grid` may differ in up to 8 pixels on the unaliased edge of its turned artboard in browsers (TD-54). Recorded limitations: KL-50 (view settings belong to the browser), KL-51 (guides locked all together), KL-52 (the properties panel in pixels); no shortcut of this specification is reserved by Chromium or Firefox on Linux (KL-08) |
| 2026-12-20 | Fixed (#188): a move corrected on one axis to an equal spacing kept its match when the correction on the other axis ended the overlap with a neighbour that made the spacing; FR-39's matches are found among the spacing targets of the moved box and those the correction was picked from. Found by T-11's property test |
| 2026-12-20 | Steps 19 – 20 built (T-0262). Decided while building, under the maintainer's standing instruction of 2026-12-16: the list is `SearchList` of `packages/ui`, React Aria's `Autocomplete` with a `SearchField` and a `ListBox`, and the palette filters and orders the rows itself (`fuzzy.ts`); React Aria skips disabled options, so an unavailable row is an enabled option exposed with `aria-disabled` and acting on it says why (FR-47); FR-49 as React Aria's autocomplete does it: the first row is highlighted as the user types forward, and deleting text clears the highlight until an arrow key is pressed, so that screen readers announce the edit; `Home` and `End` move the highlight whenever a row is highlighted; the `ui` store keeps the context of the screen that opened the palette (`palette`), which is mounted beside the shortcuts reference on every screen; `Modal` gains `placement: "top"` for the upper third; announcements go to the palette's own status region, since the modal hides the page's; a separator follows "Command palette…" in the Help menu |
| 2026-12-20 | Steps 15 – 18 built (T-0261). Decided while building, under the maintainer's standing instruction of 2026-12-16: the dialogs announce their changes in a status region of their own, since a modal dialog hides the canvas host's live region from assistive technology (FR-54); the stored view options are sent with `SetViewOptions` once the engine is ready, and a refusal leaves the engine's defaults; ruler presses are forwarded with pointer capture on the ruler, relative to the canvas, which takes focus; the guide readout shows the position in the ruler's unit with up to two decimals; `Shift`+`R` is matched by the physical key like the other five |
| 2026-12-20 | Created, completed and approved under the maintainer's standing instruction of 2026-12-16 (T-0255): guides as page data with the ops `InsertGuide`, `RemoveGuide` and `SetGuideProps` and the page member `guides`, additive at format version 1 (ADR-028); the view options as editor state with `SetViewOptions`, remembered per device; rulers drawn by the interface from the engine's `Rulers` scale, in five units through the document's resolution; the layout grid and the pixel grid inside upright artboards; `AddGuide`, `SetGuide`, `RemoveGuides`, `ClearGuides` and the `Guides` view model; guide gestures owned by the session, from the rulers with any tool and on guides with the select tool; `session::snap` with targets, a 6 CSS px threshold, stateless matching, equal spacing, smart guides and `Mod` to suspend, used by moves, resizes, creation and guide drags, without a spatial index (TD-05 not triggered); the command palette on `Mod`+`K` over the command registry with `CommandSpec.palette` and a six-class search; the View menu's toggles and shortcuts, the guides and grid dialogs; open questions 1 – 17 resolved; the checklist mapped to T-0256 – T-0263 |
| 2026-12-20 | Steps 1 – 3 done (T-0256): `chromavel_core::guide`, `Page.guides`, I-13, the three guide ops, `PropMask::GUIDES`, the `guides` page member, the schema and the fixture `guides.chromavel`. TR-7 and the edge cases corrected: the loader reports a malformed `guides` member and too many guides as `format.invalid_document` (a schema error), as it does too many nodes; there is no `format.schema` code. `IdGenerator` gains no method: a guide ID is drawn with `GuideId::generate`, as every other ID is |
| 2026-12-20 | Steps 4 – 6 done (T-0257): `session::view_options`, `session::guides` and `session::rulers` with their commands and view models, the engine client's `guides`, `viewOptions` and `rulers` stores, SPEC-ENG-003 amended. FR-21's "rounded to a whole unit" is read as a whole unit of the rulers' unit (a whole millimeter in `mm`), maintainer's standing instruction, 2026-12-16. A `guide.not_found` error names the guide in `params.guide` and `view.invalid_option` the member in `params.option` |
| 2026-12-20 | Steps 7 – 8 done (T-0258): `session::snap` with `Targets::collect`, `snap_box`, `snap_sides`, `snap_point`, equal spacing and `snap::overlay`; `ToolContext::snap_targets` and `ToolView.options`. A group or other non-artboard container that holds a moved node is not a candidate (its box moves with the node), maintainer's standing instruction, 2026-12-16. T-17 measures the service itself in `tests/input_perf.rs`: collecting the targets of 20 moved nodes among 1,000 visible candidates took 0.21 ms (budget 2 ms) and snapping their box with the overlay 0.013 ms per event (budget 0.3 ms) in release on the development machine, so TD-05 is not triggered; the whole drag with snapping on against off is measured with the gestures (T-0259) |
| 2026-12-20 | Steps 9 – 11 done (T-0259): the select tool snaps a move by `Targets::snap_box` on the union of the moved nodes' bounds (only the constrained axis with `Shift`, nothing along a diagonal, the copies excluded and the originals candidates with `Alt`) and an upright box's resize by `snap_sides` on the dragged sides, correcting the pointer in box space before the minimum size and flipping apply; the creation tools snap the press and the pointer by `snap_point`, a click places by the snapped point; `Mod` is read with every event. `transform::snap` is removed and nudges, the transform commands and `arrange` apply their values as given. Two interfaces beyond section 6: `SnapCache`, a tool's targets collected at its first pointer event and again when the viewport, the view options or a remote transaction changed them (FR-41, TR-1), and `ToolContext::show_snap`, which hands a snap's matches to the session, which draws them above the tool's overlay and drops them when the gesture ends. `snap::page_bounds` is `arrange::bounds`. Tests: `session/tools/snapping_tests.rs` (T-12, T-13, T-18), `tests/input/snapping.json` replayed natively and in WebAssembly, the golden scene `overlay-snap` (T-15's part); T-17's whole drag of 20 nodes among 1,000 visible ones takes 0.122 ms per event with snapping off and 0.134 ms with it on, 0.012 ms added (budget 0.3 ms), in release on the development machine. SPEC-EDT-002, SPEC-EDT-004 and SPEC-EDT-007 amended |
| 2026-12-20 | Steps 12 – 14 done (T-0260): `session::grid` draws the pixel grids, then the layout grids, of the visible upright artboards from the same grid frames that snapping matches (`snap::grid_frames`); when only major lines are drawn every drawn line is major, and `gridMajor` 1 draws none as major. `Session::aids_overlay` puts the grids and the guides below the tool's overlay, and the smart guides go above it. The guide drag lives in `session::guides` (`GuideDrag`): it begins its interaction at the drag's start, previews `InsertGuide` at the page's guide count when the drag began, `SetGuideProps` or, outside the canvas, `RemoveGuide`, snaps with `Kinds::NOT_GUIDES` and rounds when nothing is in reach; a new guide released over the canvas turns `guides` on, and while guides are hidden the dragged one is still drawn. The `guide.limit` notice is a warning, sent once per drag. The select tool keeps the hovered guide (cursor and accent line), and hands a press on a guide that no handle takes to the session with `ToolContext::begin_guide_drag`. T-14 is in `session/tools/snapping_tests.rs` and the recording `tests/input/guides.json` (native and WebAssembly; the replay compares the `Guides` model without IDs); a read-only session is covered by the session test only. T-15's scenes `overlay-grid`, `overlay-pixel-grid` and `overlay-guides`; T-16 in `session/grid/tests.rs` and, for the export, the thumbnail and the selection's picture, in `chromavel-cli/tests/export.rs`; T-19's ruler presses in the session fuzz test and the wire format in `protocol/tests.rs`. The interface shows the `guide` readout in page units until the rulers bring their unit (step 16). SPEC-EDT-003 and SPEC-EDT-001 amended |
