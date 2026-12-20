# SPEC-EDT-005 — Layers Panel

| | |
| --- | --- |
| **Status** | Implemented |
| **Milestone** | [M3.7](../../roadmap/phase-03-editor.md#m37--layers-panel) |
| **Features** | ED-14, ED-15, ED-16, LY-06, LY-07, LY-13 |
| **Priority** | P0 |
| **Owner crates and packages** | `apps/web/src/features/layers` (the panel), `apps/web/src/commands` (the layer commands and menus), `apps/web/src/stores` (expanded rows, renaming, announcements), `packages/ui` (context menu); tests only in `chromavel-engine` and `chromavel-cli` |
| **Last updated** | 2026-12-21 |

## 1. Feature overview

The layers panel shows the document's node tree in the editor's left panel and lets the user manage it: select nodes, rename them, hide and lock them, change their order and parent by dragging or from the keyboard, group and ungroup, duplicate and delete. It is also the accessible representation of the canvas ([NFR-52](../../product/non-functional-requirements.md#accessibility)): every node is a focusable, named row in a tree grid, and everything the panel does can be done without a pointer.

The panel holds no document state. It renders the `LayerTree` and `Selection` view models of [SPEC-ENG-003](../engine/engine-bridge.md) and sends commands that already exist (`Select`, `SetProps`, `Reorder`, `Group`, `Ungroup`, `Duplicate`, `DeleteNodes`); M3.7 changes neither the engine nor the bridge protocol. The same commands join the command registry of [SPEC-EDT-010](application-shell.md), so they also work from the menus and by shortcut while focus is on the canvas.

Out of scope: row thumbnails (v0.2 polish); search and filter; page rows and switching pages ([SPEC-EDT-012](artboards-and-pages.md), M3.14: a Pages section above the tree, which then lists the active page only; until that is built the panel lists the rows of every page in the view model's order, without page headings); the selection's properties (SPEC-EDT-006, M3.8); cut, copy and paste, the canvas's context menu and the complete shortcut map with platform variants (SPEC-EDT-008, M3.10, which takes over the context menu introduced here); resizing the panel and remembering its layout (M3.8, [T-0105](../../tasks/backlog.md)); saving which rows are expanded with the project ([KL-32](../../tasks/known-limitations.md#kl-32--the-layers-panel-forgets-which-groups-were-open)); Undo and Redo menu items ([T-0146](../../tasks/backlog.md)).

## 2. User stories

- **US-1:** As a user, I see every element of my design as a row, frontmost at the top, nested under its artboard or group, with an icon for its kind.
- **US-2:** As a user, I click a row to select its element on the canvas, and an element I select on the canvas is highlighted and scrolled into view in the panel.
- **US-3:** As a user, I select elements I cannot click on the canvas (hidden, locked, covered, inside groups, the artboard itself) from the panel.
- **US-4:** As a user, I rename a layer in place.
- **US-5:** As a user, I hide a layer so that it is neither drawn nor exported, and lock a layer so that I cannot move it by accident.
- **US-6:** As a user, I drag layers to change their order or to move them into and out of groups and artboards, and they stay where they were on the canvas.
- **US-7:** As a user, I group, ungroup, duplicate, delete and reorder the selection from the menus, by shortcut and from a context menu.
- **US-8:** As a keyboard-only or screen-reader user, I move through the tree, hear each layer's name, kind and state, and do everything of US-2 – US-7 without a pointer.
- **US-9:** As a user with a large document, the panel scrolls smoothly.

## 3. Functional requirements

A *row* is one `LayerRow` of the `LayerTree` view model. *Panel order* is the order of the view model's rows: front to back, the inverse of child order (SPEC-ENG-003 section 6). The *shown rows* are the rows that are not inside a collapsed row. A *container* is an artboard or a group. `Mod` is Cmd on Apple platforms and Ctrl elsewhere. Commands in `code font` are engine commands of SPEC-ENG-003 section 7.

### The tree

| ID | Requirement |
| --- | --- |
| FR-1 | The panel must show one row for each shown row of `LayerTree`, in panel order: the top row is the frontmost node, and a container's children follow it, indented one level. It must show what the view model reports and nothing else: no row, name, order or state of its own. |
| FR-2 | A row must show, from its start: indentation for its `depth`; an expander when `hasChildren`; an icon for its `kind` (artboard, group, shape, image, text, unknown); its `name`, on one line, cut with an ellipsis when too long; a sliders icon titled "Has adjustments" for an image with `adjusted` ([SPEC-IMG-001](../image-processing/adjustment-pipeline.md) FR-27); a lock button and a visibility button. The two buttons show the node's own state; they are always drawn when the node is locked or hidden, and otherwise while the row is hovered, focused or selected. |
| FR-3 | A row whose node is hidden, or has a hidden ancestor, must be drawn dimmed, since it is not on the canvas. Dimming never relies on color alone: a hidden node's visibility button shows the crossed-out eye. |
| FR-4 | **Expanding.** A row with children must expand and collapse by its expander and from the keyboard (FR-11). Artboards start expanded; every other row with children starts collapsed. Which rows are expanded is interface state for the editing session: it is not document state, is not undoable, survives closing and reopening the panel, and starts over when the session's document is replaced. It is not saved with the project ([KL-32](../../tasks/known-limitations.md#kl-32--the-layers-panel-forgets-which-groups-were-open)). |
| FR-5 | **Reveal.** When the selection changes, the panel must expand the collapsed ancestors of every selected node, and, if no selected row is then within the visible part of the list, scroll the first selected row in panel order into view. Revealing never moves keyboard focus. A selection made by pressing a row needs neither, since that row is shown and visible. |
| FR-6 | **Virtualization.** Only the rows in or near the visible part of the list may be in the DOM (TR-4); the scroll bar must reflect all shown rows. |
| FR-7 | Without a document, or when the document has no nodes, the panel must show its localized empty state instead of the tree. |

### Selection

| ID | Requirement |
| --- | --- |
| FR-8 | The selected rows must always be exactly the nodes of the `Selection` view model. A press on a row sends a command; the row appears selected only when the view model says so (no optimistic selection). The panel therefore shows the engine's normalization: a node and its ancestor are never both selected ([SPEC-EDT-002](selection-and-transform.md) FR-2). |
| FR-9 | A click on a row must send `Select` with that node and mode `Replace`; a `Mod`-click, mode `Toggle`; a `Shift`-click, `Replace` with every shown row from the anchor to the clicked row, both included. The anchor is the row last selected by a click or key without `Shift`; without one, the first selected row in panel order, or else the clicked row. |
| FR-10 | Any node with a row can be selected from the panel, including hidden and locked nodes, nodes with hidden or locked ancestors, nodes inside groups at any depth, and artboards (SPEC-EDT-002 FR-11; [KL-28](../../tasks/known-limitations.md#kl-28--artboards-cannot-be-selected-by-clicking-the-canvas)). |
| FR-11 | **Keyboard.** The tree must be one tab stop; focus enters at the first selected shown row, else at the first row. `ArrowUp` and `ArrowDown` move to the previous and next shown row and select it (`Replace`); with `Shift` they extend the range as FR-9; with the platform's modifier for separate selection they move focus without selecting, and `Space` then toggles the focused row (`Toggle`). `ArrowRight` expands a collapsed row with children, or moves to its first child when it is expanded; `ArrowLeft` collapses an expanded row, or moves to its parent row. `Home` and `End` move to the first and last shown row. `Escape` clears the selection. `Mod`+`A` runs "Select all" as everywhere (SPEC-EDT-002 FR-13). The tree offers no type-ahead: letter keys are the tool shortcuts everywhere outside text fields (open question 8). |
| FR-12 | A click on the empty area below the rows must clear the selection (`Select` with no nodes, `Replace`). |
| FR-13 | Selecting from the panel must not move focus to the canvas and must not change the viewport. |
| FR-14 | While focus is inside the tree, the canvas's live region must not announce selection changes (SPEC-EDT-002 FR-16): the focused row's own selected state is the announcement. Announcements of commands (FR-33) are not affected. |

### Row buttons and renaming

| ID | Requirement |
| --- | --- |
| FR-15 | **Visibility button.** Pressing it must send one `SetProps` with `visible` set to the opposite of that row's state: for every selected node when the row is selected, otherwise for that row's node alone. It must not change the selection, expansion or focus. |
| FR-16 | **Lock button.** The same as FR-15 with `locked`. |
| FR-17 | **Starting a rename.** A double-click on a row's name, `F2` on the focused row, or the "Rename" command (FR-28) must replace the name with a text field holding the current name, all of it selected, with focus in the field. Only one row is renamed at a time. |
| FR-18 | **Ending a rename.** `Enter`, or focus leaving the field, must commit: the text is trimmed of leading and trailing white space; if it is empty or equal to the current name, nothing is sent; otherwise one `SetProps` with `name` for that node. `Escape` cancels and sends nothing. Either way focus returns to the row, unless focus left the field by itself. While the field has focus, keys type into it: the tree's keys and the registry's shortcuts with `suspendInTextFields` do not apply. The field shows the name the engine reports once the rename ends. |

### Context menu

| ID | Requirement |
| --- | --- |
| FR-19 | A secondary click on a row, and `Shift`+`F10` or the context-menu key with focus on a row, must open the layers context menu: at the pointer for a click, at the focused row for a key. If that row is not selected, it is selected first (`Replace`), so that the menu always acts on the selection. A secondary click on the empty area opens nothing. |
| FR-20 | The menu must be generated from the command registry and hold, in this order: Cut, Copy, Paste, Paste in place (added by [SPEC-EDT-008](clipboard-shortcuts-and-context-menus.md) FR-44); Rename, Duplicate, Delete; Group, Ungroup; Show/Hide, Lock/Unlock; Bring to front, Bring forward, Send backward, Send to back. Each item shows its shortcut and is disabled when its command is (FR-29). The menu has the keyboard behavior of every menu (SPEC-EDT-010); closing it returns focus to the row. |

### Drag and drop

| ID | Requirement |
| --- | --- |
| FR-21 | **What moves.** Dragging a selected row must move every selected node; dragging an unselected row must move that node alone and leave the selection unchanged. |
| FR-22 | **Where.** A drop must be offered *before* a shown row (directly in front of its node, in the same parent), *after* it (directly behind), or *on* a container row (the front of that container). A line marks a before or after position at the indentation of the level it would land in; a highlight marks a container. Where one line could mean two levels (below the last shown row of an expanded container), the pointer's horizontal position chooses the level. The list scrolls while the pointer is held near its top or bottom edge. The empty area is not a drop target, and nothing but the panel's own rows can be dropped on the panel. |
| FR-23 | **One command.** A drop must send exactly one `Reorder` with `to: Into { parent, index }`, with `index` counted in the parent's child list without the moved nodes (back = 0), computed by one pure function from the rows, the moved nodes and the drop position (TR-6). The result is one history entry; nodes that change parent keep their place on the canvas (the engine keeps their world transforms); the moved nodes keep their order among themselves; the selection is unchanged. After a drop on a collapsed container, that container is expanded. |
| FR-24 | **Refused drops.** No drop may be offered, and no command sent, when: the new parent is one of the moved nodes or inside one; a moved node is an artboard and the new parent is not a page; the drop is *on* a row that is not a container; the new parent is on another page than a moved node (which cannot arise once the tree lists the active page only, [SPEC-EDT-012](artboards-and-pages.md) FR-42); or the drop would leave the order as it is. |
| FR-25 | **Keyboard.** Everything FR-21 – FR-24 allow must be possible without a pointer, through the tree's keyboard drag mode: started from the focused row, moving between the valid drop positions with the keyboard, each announced by name ("Insert before Rectangle 1", "Drop on Group 2"), dropped with `Enter` and cancelled with `Escape`. The four order commands (FR-26) are the short way to move within a parent. |

### Commands

| ID | Requirement |
| --- | --- |
| FR-26 | The editor must register the commands of the table below in the command registry, scoped to the editor. Each acts on the selection (the engine command is sent without `ids`), wherever focus is outside text fields, and is one history entry. |
| FR-27 | "Show/Hide" must hide every selected node when at least one of them is visible, and show them all otherwise; "Lock/Unlock" must lock every selected node when at least one is unlocked, and unlock them all otherwise. Both judge the nodes' own flags, from the `LayerTree` rows. |
| FR-28 | "Rename" must open the layers panel if it is closed, reveal the selected node's row (FR-5) and start renaming it (FR-17). |
| FR-29 | **Enabled.** Every command of the table needs an open document that is not read-only and a selection that is not empty. In addition: "Rename" needs exactly one selected node; "Group" needs no artboard in the selection; "Ungroup" needs every selected node to be a group. A disabled command is disabled in every menu and does nothing from its shortcut (SPEC-EDT-010 FR-18). |
| FR-30 | "Group" must send `Group` with the base name "Group" from the message catalog (SPEC-ENG-003 FR-13). As the engine defines them: the group takes the place directly in front of the frontmost grouped node, the grouped nodes keep their order among themselves and their place on the canvas, and the group becomes the selection; "Ungroup" puts each group's children in the group's place with their world transforms kept, and they become the selection. |
| FR-31 | **Menus.** The Edit menu must gain, after its selection commands and a separator: Duplicate, Delete, Rename. The Arrange menu must begin with Bring to front, Bring forward, Send backward, Send to back; then Group, Ungroup; then Show/Hide, Lock/Unlock; then its existing flip and rotation items, with separators between these runs. |
| FR-32 | A command the engine rejects must change nothing and report its error as every rejected command does (a toast with the localized `error.<code>` message). |
| FR-33 | **Announcements.** After each command of the table, each drop and each row-button press succeeds, the canvas's polite live region must say what was done, with the number of nodes where it is not one ("Duplicated 2 layers", "Deleted layer", "Grouped 3 layers", "Ungrouped", "Hidden", "Shown", "Locked", "Unlocked", "Brought to front", "Brought forward", "Sent backward", "Sent to back", "Renamed to Title", "Moved 2 layers"). It takes the place of the selection announcement that the command's own selection change would cause, so that each action is announced once, debounced as SPEC-EDT-002 FR-16. |

| Command | ID | Shortcut | Engine command |
| --- | --- | --- | --- |
| Duplicate | `edit.duplicate` | `Mod`+`D` | `Duplicate` |
| Delete | `edit.delete` | `Delete`, `Backspace` | `DeleteNodes` |
| Rename | `edit.rename` | `F2` | `SetProps { name }`, when the rename is committed (FR-18) |
| Bring to front | `arrange.bringToFront` | `Mod`+`Shift`+`]` | `Reorder { to: Front }` |
| Bring forward | `arrange.bringForward` | `Mod`+`]` | `Reorder { to: Forward }` |
| Send backward | `arrange.sendBackward` | `Mod`+`[` | `Reorder { to: Backward }` |
| Send to back | `arrange.sendToBack` | `Mod`+`Shift`+`[` | `Reorder { to: Back }` |
| Group | `arrange.group` | `Mod`+`G` | `Group { name }` |
| Ungroup | `arrange.ungroup` | `Mod`+`Shift`+`G` | `Ungroup` |
| Show/Hide | `arrange.toggleVisible` | `Mod`+`Shift`+`H` | `SetProps { visible }` (FR-27) |
| Lock/Unlock | `arrange.toggleLocked` | `Mod`+`Shift`+`L` | `SetProps { locked }` (FR-27) |

All of these shortcuts are suspended in text fields. The bracket shortcuts match the physical bracket keys (`KeyboardEvent.code`), since `Shift` and the keyboard layout change the character.

### On the canvas

These hold in the engine today; M3.7 makes them reachable by users and adds the tests that prove them (T-9 – T-11).

| ID | Requirement |
| --- | --- |
| FR-34 | A hidden node and everything inside it must not be drawn on the canvas and must not appear in exports ([SPEC-RND-001](../rendering/compositor.md) FR-5). Showing it again restores it exactly. |
| FR-35 | A locked node, and every node inside a locked node, must not be selectable or changeable with the canvas tools: it is not hit by clicks or the marquee, is skipped by keyboard traversal, cannot be moved, resized, rotated, flipped or nudged, and its text cannot be edited (SPEC-EDT-002 FR-11, FR-33; [SPEC-TYP-002](../typography/text-editing.md) FR-3). It can still be selected from the panel, where it is outlined on the canvas like any selected node, and the commands of the table above act on it: locking protects against the pointer, not against commands (SPEC-ENG-003 section 7). |
| FR-36 | A selected node that becomes hidden or locked must stay selected (SPEC-EDT-002 section 9), so that the same command or button undoes the change. |
| FR-37 | In a read-only session the panel must show the tree and allow selection, expanding and scrolling; the row buttons, renaming, dragging and every command of the table are disabled. |

## 4. Technical requirements

| ID | Requirement |
| --- | --- |
| TR-1 | Scrolling a tree of 5,000 shown rows holds 60 fps: over a scripted scroll through the whole list in Chromium, the mean frame time is at most 17.5 ms, at most 5% of frames take longer than 25 ms (a dropped frame) and no main-thread task exceeds 50 ms ([NFR-06](../../product/non-functional-requirements.md#interaction)); a click on a row shows it selected within 50 ms at the 95th percentile ([NFR-02](../../product/non-functional-requirements.md#interaction)). Held on a developer machine; on CI as the shared runners allow, recorded as debt if only reported (as TD-43 and TD-44). The click time is reported, not held (TD-47). |
| TR-2 | A `LayerTree` patch that upserts one row without changing the order (a rename, a visibility or lock change) renders exactly one row component; a `Selection` change renders only the rows whose selected state changed. |
| TR-3 | With 5,000 rows, a one-row patch is on screen (store update to committed DOM) in under 16 ms. Reported, not held (TD-47). |
| TR-4 | With 5,000 shown rows and a list 600 CSS px tall, at most 100 row elements are in the DOM at any time, also while scrolling. |
| TR-5 | The panel and the commands never write the view-model stores and keep no copy of names, order, visibility, lock or selection ([frontend-architecture.md](../../architecture/frontend-architecture.md#state), rules 1 and 3). The only local values are the rename field's draft, the expanded rows, the range anchor and focus. |
| TR-6 | The drop computation (FR-23, FR-24) is one pure function of the rows, the moved nodes and the drop position, with unit and property tests; no component computes a parent or an index. |
| TR-7 | M3.7 changes no engine code path and no protocol type: `PROTOCOL_VERSION` and the generated bridge types are unchanged (`just gen-types-check` passes with no regeneration). |
| TR-8 | Accessibility: WCAG 2.2 AA for the panel and its menu ([NFR-50](../../product/non-functional-requirements.md#accessibility)); every action reachable without a pointer and no keyboard trap (NFR-51); every node focusable, named and operable (NFR-52); the row buttons, the expander and the rows are at least 24 × 24 CSS px (NFR-54); selected, hidden, locked and drop states are distinguishable in both themes, with increased contrast and under forced colors, and do not rely on color alone. |
| TR-9 | Every user-visible string and accessible name comes from the message catalog (SPEC-EDT-010 FR-24), with plural forms where a count appears. Node names are document data and are shown as the engine reports them. |
| TR-10 | The panel stays inside its region's error boundary (SPEC-EDT-010 FR-28): a render error in it leaves the canvas and the other regions working. |

## 5. Architecture considerations

- **The UI holds no document state** ([frontend-architecture.md](../../architecture/frontend-architecture.md#responsibilities)). The panel reads `client.viewModels.layerTree` (`rows`, `byId`) and `client.viewModels.selection` (`state.ids`) with narrow selectors and sends commands through `EngineClient.dispatch`. What a command did comes back as view-model patches; nothing is applied optimistically.
- **No engine or protocol change.** Every action maps to a command that exists since M2.3: `Select`, `SetProps` (`name`, `visible`, `locked` in the patch), `Reorder` (`Into`, `Forward`, `Backward`, `Front`, `Back`), `Group`, `Ungroup`, `Duplicate`, `DeleteNodes`. The phase file names the deliverables `SetVisible`, `SetLocked` and `Rename`: these are the registry commands "Show/Hide", "Lock/Unlock" and "Rename", all carried by `SetProps`; adding three engine commands for what one does would be a second way to do the same thing.
- **Feature folder.** The panel is the first feature under `apps/web/src/features/` (`features/layers/`), with its components, styles, tree functions and tests, as [frontend-architecture.md](../../architecture/frontend-architecture.md#application-structure) lays out. The layer commands are editor commands, not panel internals (they run with the panel closed and with focus on the canvas), so they live with the registry in `apps/web/src/commands/`. The two meet in the `ui` store: "Rename" sets which row is being renamed, and the panel reads it.
- **The tree widget** is React Aria Components' `Tree` (a tree grid: rows with level, position, expanded and selected state), virtualized with its `Virtualizer` and `ListLayout`, with drag and drop from `useDragAndDrop`, which includes the keyboard drag mode and its announcements. Selection is controlled: `selectedKeys` is the engine's selection and `onSelectionChange` only sends `Select`. The collection holds the shown rows only (a collapsed row declares that it has children without listing them), so a large collapsed document costs nothing. No new dependency: `react-aria-components` 1.23.0 is already in `packages/ui`. Step 2 measures TR-1 – TR-4 on 5,000 rows before the rest is built on it (open question 1).
- **Tools and geometry stay in the engine** ([ADR-017](../../architecture/technical-decisions.md#adr-017-tools-and-interaction-logic-live-in-the-engine)). The drop computation is not geometry: it turns a position in a list into the `parent` and `index` of an existing command. Keeping world transforms on reparenting, the order rules of `Forward` and `Backward`, the place of a new group and the validity of a parent are the engine's; the panel's refusals of FR-24 only keep it from offering what the engine would reject or what would change nothing.
- **Context menu.** The layers menu is a `MenuSpec` of the registry shown by a new `ContextMenu` in `packages/ui` (the existing `Menu` opened at a point or an element instead of by a button). The rows identify their nodes, so it needs no engine query; the context-menu query of [frontend-architecture.md](../../architecture/frontend-architecture.md#input-handling) is for the canvas, where only the engine knows what is under the pointer (M3.10, SPEC-EDT-008, which reuses this component).
- **Announcements** go through the canvas's live region and the `ui` store, as the Arrange commands' do (SPEC-EDT-002 section 8): the store's numbered transform announcement is generalized to carry the layer actions of FR-33.
- **Decisions forced:** none that needs an ADR. No crate boundary, document type, op, file format or protocol message changes.

## 6. Data structures

No document-model type changes. The new types are interface state and pure functions in TypeScript:

```ts
// apps/web/src/features/layers/tree.ts — pure functions over the view model's rows.

/** FR-4: which rows are open, as differences from the defaults. */
export interface Expansion {
  expanded: ReadonlySet<NodeId>;   // rows other than artboards that the user opened
  collapsed: ReadonlySet<NodeId>;  // artboards that the user closed
}
export function isExpanded(row: LayerRow, expansion: Expansion): boolean;
/** FR-1: the rows that are not inside a collapsed row, in panel order. */
export function shownRows(rows: readonly LayerRow[], expansion: Expansion): LayerRow[];
/** The node's ancestors, nearest first (FR-3, FR-5, FR-24). */
export function ancestors(byId: ReadonlyMap<NodeId, LayerRow>, id: NodeId): NodeId[];
/** FR-9: the shown rows from `anchor` to `to`, both included, in panel order. */
export function range(shown: readonly LayerRow[], anchor: NodeId, to: NodeId): NodeId[];

/** FR-22: a drop position as the tree reports it. */
export type DropPosition = { row: NodeId; place: "before" | "after" | "on" };
/** FR-23, FR-24: the command for a drop, or null when the drop is refused. */
export function dropCommand(
  tree: LayerTreeState,
  moved: readonly NodeId[],
  position: DropPosition,
): Extract<Command, { type: "Reorder" }> | null;
```

`dropCommand` in panel terms: *before* row `t` is the parent of `t` at the index of `t` among its siblings without the moved nodes, plus one; *after* `t` is that index; *on* container `c` is parent `c` at the number of its children without the moved nodes.

```ts
// apps/web/src/stores/ui.ts — additions (interface state, not persisted).
export interface LayersUiState extends Expansion {
  /** The row being renamed (FR-17). */
  renaming: NodeId | null;
}
/** FR-33; replaces `TransformAnnouncement`, whose kinds it includes. */
export interface ActionAnnouncement {
  kind: TransformKind | LayerActionKind;
  count?: number;   // nodes acted on
  name?: string;    // the new name after a rename
  serial: number;   // so that a repeat is a change
}
```

Expansion is cleared when `DocumentInfo.id` changes. IDs of removed nodes may stay in the sets: they are harmless, and an undo that restores a node restores its row as it was.

**File-format impact:** none.

## 7. API or engine interfaces

Nothing is added to the engine, the bridge or `packages/engine-client`. Existing interfaces used:

| Interface | Kind | Used for |
| --- | --- | --- |
| `LayerTree` view model | Event | Rows, FR-1 – FR-3 |
| `Selection` view model (`ids`) | Event | FR-8 |
| `DocumentInfo` view model (`id`, `readOnly`) | Event | FR-4, FR-37 |
| `Select { ids, mode }` | Command (editor state) | FR-9 – FR-12, FR-19 |
| `SetProps { ids?, patch }` with `name`, `visible`, `locked` | Command | FR-15, FR-16, FR-18, FR-27 |
| `Reorder { ids?, to }` | Command | FR-23 (`Into`), the order commands |
| `Group { name }`, `Ungroup`, `Duplicate`, `DeleteNodes` | Commands | FR-26 |

Added in the web application:

| Interface | Kind | Description |
| --- | --- | --- |
| The eleven commands of the table in section 3 | Registry commands | FR-26 – FR-30 |
| `layers.context` | `MenuSpec` | FR-20 |
| `ContextMenu` | `@chromavel/ui` component | A menu opened at a point or an element, with the keyboard behavior, focus return and dismissal of `Menu` |
| `tree.ts` functions | TypeScript | Section 6 |

No new error codes. Errors a user can meet through the panel, all existing and all with catalog messages: `session.read_only`, `session.nothing_selected`, `command.mixed_pages`, `command.not_a_group`, `op.invalid_parent`, `op.node_not_found`. The enabled rules of FR-29 and the refusals of FR-24 keep most of them from occurring; a remote change between a press and the command can still cause one (FR-32).

## 8. UI requirements

The visual system is [apps/web/DESIGN.md](../../../apps/web/DESIGN.md); this section says what the panel contains and how it behaves.

- **Place.** The left panel of SPEC-EDT-010 (FR-9, FR-11), under its heading "Layers", toggled by the rail's Layers item and "Layers panel" in the View menu. The tree fills the panel below the heading and scrolls vertically; the panel has no toolbar of its own in M3.7.
- **Rows.** 32 CSS px tall, 16 CSS px of indentation per level up to eight levels (deeper rows keep the eighth level's indentation; `aria-level` stays true). Kind icons from the one icon set (`packages/ui`): a frame for artboards, a folder for groups (open when expanded), shapes, an image, a letter for text, a question mark for unknown kinds. The expander is a chevron that turns when open. A selected row takes the selected tint (`--color-selected`) and a selected-state mark that survives forced colors; a focused row shows the focus ring. Hidden rows are dimmed to the muted text color, which still meets 4.5:1.
- **Row buttons.** Eye (crossed out when hidden) and lock (closed when locked), 24 × 24 CSS px, named for what a press does: "Hide Rectangle 1", "Show Rectangle 1", "Lock Rectangle 1", "Unlock Rectangle 1". They are not tab stops and are not reached by the arrow keys: "Show/Hide" and "Lock/Unlock" by shortcut, in the Arrange menu and in the context menu are the keyboard way (open question 3).
- **Tree semantics.** A `treegrid` named "Layers", multi-selectable; each row carries its level, its position in its parent and the size of the set, its expanded state when it has children, and its selected state. A row's accessible name is its name, its kind and its own states: "Rectangle 1, shape", "Photo, image, hidden, locked", "Group 2, group".
- **Keyboard.** FR-11 in the tree; `F2` renames; `Shift`+`F10` or the context-menu key opens the menu; the keyboard drag mode of FR-25; the commands' shortcuts of section 3. F6 reaches the panel as a region (SPEC-EDT-010 FR-12). After "Delete" with focus in the tree, focus stays in the tree, on the row that took the place of the first deleted row, or the last row, or the tree itself when no row is left.
- **Rename field.** A one-line text field in place of the name, labeled "Layer name", with the row's height; it scrolls with its row.
- **Context menu.** FR-19, FR-20; items show their shortcuts as the menu bar does.
- **Drag feedback.** A line at the level of the landing position, or a highlighted container (FR-22); the dragged rows are dimmed in place; a drag of several rows shows their number ("3 layers"). Refused positions show no indicator and the not-allowed cursor.
- **Menus.** Edit and Arrange as FR-31. The shortcuts shown are the registry's, in the platform's form.
- **States.** Empty (FR-7): the panel's muted sentence "This design has no layers yet." under the heading. Read-only (FR-37): the row buttons show state but are disabled, and renaming, dragging and the commands are unavailable. Engine starting or failed: the empty state; the engine's own status is the status bar's and the recovery dialog's.
- **Announcements.** FR-33 through the canvas's polite live region; FR-14 while focus is in the tree. The keyboard drag mode announces its start, each position and its end.
- **Localization.** Row names' kind and state words, button names, the tree's and the field's labels, command titles, the group base name, the drag count, the announcements (with plural forms) and the empty state are in the message catalog. The spoken instructions of the keyboard drag mode are React Aria's own, in the negotiated locale (SPEC-EDT-010 FR-25), with the panel's catalog strings as the names of rows and positions. Layout uses logical properties: in a right-to-left interface the indentation, the expander and the buttons mirror, and `ArrowLeft` and `ArrowRight` swap, as React Aria does for trees.
- **Touch and pen.** A tap selects; the row buttons are always drawn on devices without hover. Dragging rows by touch is whatever the tree widget offers; tablets are not a supported device yet ([KL-15](../../tasks/known-limitations.md)).

## 9. Edge cases

| Case | Expected behavior |
| --- | --- |
| No document, or a document with no nodes | Empty state (FR-7); every command of section 3 disabled |
| 5,000 rows, all shown | Virtualized (FR-6, TR-1 – TR-4); `Shift`-click from the first to the last row sends one `Select` with every shown row |
| Nesting deeper than eight levels | Indentation stops growing (section 8); levels are still announced |
| A very long name | One line with an ellipsis; the accessible name and the rename field hold all of it |
| `Shift`-click range that covers a group and its shown children | One `Select` naming them all; the engine keeps the group (SPEC-EDT-002 FR-2), and the panel shows only the group selected |
| `Mod`-click on a child of a selected group | The engine selects the child and drops the group (the named node wins, FR-2) |
| Canvas selection of a node inside a collapsed group | Its ancestors expand and its row scrolls into view (FR-5); focus stays on the canvas |
| The user collapses a row that contains selected nodes | It collapses; the selection is unchanged and still shown on the canvas; the next selection change reveals again |
| Selected node hidden or locked by its button or a command | Stays selected (FR-36); a second press or command reverses it |
| Eye pressed on a row inside a hidden group | The node's own flag changes; the row stays dimmed while its ancestor is hidden |
| Eye pressed on an unselected row while others are selected | Only that row's node changes; the selection is unchanged (FR-15) |
| "Show/Hide" with a mixed selection | All become hidden (FR-27); once more shows them all |
| Text node hidden or locked while its text is being edited | Editing ends (SPEC-TYP-002 FR-9) |
| A row pressed while a text is being edited | The selection changes, which ends editing (SPEC-TYP-002 FR-2, FR-9) |
| Shortcut of section 3 pressed while editing text on the canvas or renaming | Not run: the keys belong to the text field |
| Rename committed with only white space, or unchanged | Nothing sent; no history entry |
| Rename: the node is removed (undo, a remote change) while the field is open | The field closes; nothing is sent |
| Rename: `Mod`+`Z` in the field | The field's own undo; the document is untouched until the commit |
| Rename to a name another node has | Allowed: names are not unique |
| "Rename" with the panel closed | The panel opens, the row is revealed and renamed (FR-28) |
| "Group" with a single node | A group holding that node |
| "Group" of nodes in different parents | One group in the parent of the frontmost node; each node keeps its place on the canvas (engine) |
| "Group" of nodes that are not adjacent in their parent | The group stands at the frontmost node's place, so nodes that were between the grouped ones are now behind all of them: the grouped nodes' own order is kept, and the picture changes only where those in-between nodes overlap them (engine) |
| "Group" with an artboard selected | Disabled (FR-29); the engine would answer `op.invalid_parent` |
| "Ungroup" of a group with its own opacity, blend mode or hidden flag | Those are dropped ([KL-20](../../tasks/known-limitations.md#kl-20--ungrouping-drops-the-groups-own-appearance)) |
| "Ungroup" of an empty group | The group is removed; the selection is empty |
| "Duplicate" of an artboard | A copy on the page, in front of the original, at the same position (engine) |
| "Delete" of the only artboard | Allowed; the page is empty and creation tools place on the page (SPEC-EDT-004 FR-2) |
| "Bring forward" on the frontmost node of its parent | Nothing moves (engine) |
| Order command on a selection spread over several parents | Each node moves within its own parent (engine) |
| Command on a locked node selected from the panel | Carried out (FR-35) |
| Flip or rotate (Arrange) on a selection of only locked or hidden nodes | Rejected with `selection.locked` and its message, as before M3.7 |
| A shortcut the browser keeps for itself ([KL-08](../../tasks/known-limitations.md#kl-08--shortcuts-reserved-by-the-browser)) | The command stays reachable from the Edit and Arrange menus and the context menu; platform variants are SPEC-EDT-008's (open question 4) |
| Drag of a group onto itself or into one of its descendants | No drop offered (FR-24) |
| Drag of an artboard onto or into a container | No drop offered; artboards reorder among the page's children only |
| Drag of a shape out of every artboard, between two artboards' rows | Allowed: the node becomes a child of the page and keeps its place on the canvas |
| Drag of a node to where it already is | No drop offered; nothing sent, no history entry |
| Drag of a selection whose rows are partly inside collapsed groups | Every selected node moves (FR-21), shown or not |
| Drop on a collapsed container | The nodes go to its front; it expands (FR-23) |
| Drop into a rotated or scaled group | The nodes keep their place on the canvas; their local transforms change (engine) |
| Rows change during a drag (a remote change, an undo by shortcut) | The drop is computed from the rows at the time of the drop; a position that no longer exists is not offered; an ID that is gone makes the engine reject the command (FR-32) |
| Files or other things dragged over the panel | Not accepted; the canvas still accepts files (SPEC-EDT-004 FR-21) |
| Secondary click on an unselected row | It becomes the selection, then the menu opens (FR-19) |
| Context menu open while the selection changes remotely | The items act on the selection at the time they run; their enabled state follows it |
| Read-only session | FR-37 |
| A `LayerTree` snapshot after a missed patch (revision gap) | The client replaces the rows; the panel renders them; expansion and scroll position are kept where the IDs still exist |
| `NewDocument` or `LoadDocument` | Expansion starts over (FR-4); the list scrolls to the top |
| The panel is closed while renaming or dragging | The rename is cancelled; the drag is cancelled; focus goes to the canvas (SPEC-EDT-010 TR-5) |
| Middle row narrower than 800 CSS px | The panel overlays the canvas (SPEC-EDT-010 FR-11) and behaves the same |
| A document with several pages (a loaded file) | Rows of every page are listed in the view model's order, without headings; drops across pages are refused (FR-24); from M3.14 the tree lists the active page only ([SPEC-EDT-012](artboards-and-pages.md) FR-42) |

## 10. Testing scenarios

Component tests run with a mock engine client: an `EngineClient` stand-in whose view-model stores the test fills and whose `dispatch` records commands. End-to-end tests run against the real engine in Chromium, Firefox and WebKit.

| ID | Level | Scenario | Covers |
| --- | --- | --- | --- |
| T-1 | Unit (web) | `tree.ts`: shown rows for sets of expanded and collapsed rows; default expansion by kind; ancestors; ranges in both directions; expansion cleared with a new document | FR-1, FR-4, FR-9 |
| T-2 | Unit and property (web) | `dropCommand`: before, after and on, for one and several moved nodes, within a parent and across parents, with moved nodes above and below the target; every refusal of FR-24; property: on random trees and drops, applying the command to a model of the child lists gives the panel order the drop position showed, and a refused drop is one the model rejects or that changes nothing | FR-22 – FR-24, TR-6 |
| T-3 | Unit (web) | The commands: the engine command each sends; enabled rules; the Show/Hide and Lock/Unlock rule; the group base name; the menus' contents and order; shortcuts suspended in text fields; the announcement of each | FR-26 – FR-33 |
| T-4 | Component | Rows in panel order with indentation, icons, names and button states; dimming under a hidden ancestor; expander and default expansion; `reset`, `upsert`, `remove` and `order` patches; empty state; read-only | FR-1 – FR-4, FR-7, FR-37 |
| T-5 | Component | Selection: selected rows mirror the store and never lead it; click, `Mod`-click, `Shift`-click and each key of FR-11 send the expected `Select`; empty-area click; reveal on a selection change from outside (ancestors expanded, row scrolled into view, focus unmoved); no selection announcement while focus is in the tree | FR-5, FR-8 – FR-14 |
| T-6 | Component | Row buttons: one `SetProps` for the row or for the selection, with the opposite of the row's state; selection and focus unchanged. Rename: by double-click, `F2` and the command; commit by `Enter` and by blur; trimmed; empty and unchanged send nothing; `Escape`; focus returns; keys type in the field; the node removed while renaming | FR-15 – FR-18, FR-28 |
| T-7 | Component | Context menu: secondary click, `Shift`+`F10` and the context-menu key; an unselected row is selected first; items, order, shortcuts and disabled states from the registry; running an item; focus returns to the row | FR-19, FR-20 |
| T-8 | Component (performance) | 5,000 rows: the number of row elements while scrolling; a one-row upsert renders one row and a selection change only the affected rows (render counts); patch-to-commit time | FR-6, TR-2 – TR-4 |
| T-9 | Session and golden (engine, CLI) | A script hides a node, then a group: the exported image equals the export of the document without them; showing them restores the first image | FR-34 |
| T-10 | Session (input script) | A locked node, and a node in a locked group: not hit by click or marquee; selected through `Select`, a drag over it, nudges and the handles do not change it; `MoveBy` answers `selection.locked`; its text cannot be edited; `SetProps`, `Reorder`, `Duplicate` and `DeleteNodes` on it succeed; hidden or locked while selected, it stays selected | FR-35, FR-36 |
| T-11 | Session and golden (engine, CLI) | Grouping adjacent siblings, plain and rotated: the exported image is identical before and after, and the members' order is kept; ungrouping a rotated, scaled group: every child's world transform within 1e-9, order kept, image identical; each is one history entry that undo reverses exactly | FR-30 |
| T-12 | End-to-end | Selection both ways: a click on the canvas selects and reveals the row, also inside a collapsed group; a row click selects on the canvas; a hidden node, a locked node and the artboard selected from the panel; range and toggle | FR-5, FR-8 – FR-10, US-2, US-3 |
| T-13 | End-to-end | Rename by double-click and `F2`; the eye removes the node from the canvas (frame capture) and the lock makes a click on it select nothing; Duplicate, Delete, Group, Ungroup and the four order commands from the menu bar, by shortcut and from the context menu, each undone in one step | FR-15 – FR-20, FR-26 – FR-31, FR-34, FR-35 |
| T-14 | End-to-end | Pointer drag: reorder among siblings; into a rotated group by a drop on it and by a drop between its children; out to the artboard; the node's world transform unchanged (`GetNodeProps`) and the canvas capture identical; one undo step; a group cannot be dropped into itself. In every browser where Playwright can drive the browser's drag, at least Chromium and Firefox | FR-21 – FR-24, US-6 |
| T-15 | End-to-end (keyboard only) | Without a pointer: reach the panel with F6, move and select with the keys of FR-11, expand and collapse, rename, open the context menu and run an item, use each order shortcut, and reorder and reparent with the keyboard drag mode | FR-11, FR-25, US-8 |
| T-16 | Accessibility | axe in light and dark on the editor with the tree filled, with the context menu open, while renaming and during a keyboard drag; the tree's roles, levels, positions, expanded and selected states and row names; increased contrast and forced colors; the pseudo-locale test of SPEC-EDT-010 with the panel filled (layer names are data) | TR-8, TR-9, section 8 |
| T-17 | Performance (end-to-end) | A document of 5,000 nodes built through the test hooks, all rows shown: frame times and long tasks over a scripted scroll; click-to-selected time | TR-1 |

## 11. Acceptance criteria

- [x] Every panel action is available from the keyboard and the context menu: Rename, Duplicate, Delete, Group, Ungroup, Show/Hide, Lock/Unlock and the four order commands are in the context menu and have shortcuts; selecting, expanding, renaming and moving rows to another place or parent work without a pointer (T-7, T-13, T-15; open question 9). Verified 2026-12-19: T-7 and T-3 pass in Vitest; T-13 and T-15 pass in Chromium and Firefox.
- [x] Canvas and panel selection stay synchronized in both directions (T-5, T-12). Verified 2026-12-19: T-5 passes in Vitest, T-12 in Chromium and Firefox.
- [x] Grouping preserves the visual result and z-order (for nodes adjacent in their parent; otherwise the grouped nodes' own order, section 9); ungrouping preserves world transforms (T-11, T-13). Verified 2026-12-19: T-11 passes in the session and golden tests, T-13 in Chromium and Firefox.
- [x] Hidden nodes do not render or export; locked nodes cannot be changed from the canvas (T-9, T-10, T-13). Verified 2026-12-19: T-9 and T-10 pass in the session and golden tests, T-13 in Chromium and Firefox.
- [x] Automated accessibility checks pass (T-16). Verified 2026-12-19: T-16 passes in Chromium in both themes and with forced colors (Firefox skipped, TD-28).
- [x] Dragging rows reorders and reparents in one undo step, with the nodes unmoved on the canvas (T-14). Verified 2026-12-19: T-14 passes in Chromium and Firefox (WebKit skipped: Playwright's WebKit does not deliver native drags).
- [x] Scrolling 5,000 rows holds 60 fps, and a single rename re-renders one row (T-8, T-17). Verified 2026-12-19: T-17 in Chromium, on a developer machine: mean frame 16.8 ms, 1–2% of frames dropped, no long task; T-8 renders one row in Vitest. The click and patch times of TR-1 and TR-3 are reported, not held (TD-47).

## 12. Dependencies

| Kind | Item |
| --- | --- |
| Requires | [SPEC-ENG-003](../engine/engine-bridge.md) (view models, commands; M2.3), [SPEC-EDT-002](selection-and-transform.md) (selection, announcements; M3.3, M3.4), [SPEC-EDT-010](application-shell.md) (panels, command registry, menus, catalog; M1.5), [SPEC-RND-001](../rendering/compositor.md) (hidden nodes; M2.4), [SPEC-ENG-005](../engine/hit-testing.md) (locked and hidden nodes not hit; M2.9), [SPEC-TYP-002](../typography/text-editing.md) (editing ends when its node is hidden, locked or deselected; M3.6) |
| Requires (decisions) | None open |
| Third-party libraries | None new: `react-aria-components` 1.23.0 (`Tree`, `Virtualizer`, `ListLayout`, `useDragAndDrop`; Apache-2.0) and `lucide-react` icons, both already in `packages/ui` |
| Enables | M3.8 (the properties panel shares the selection and the panel frame), M3.10 (clipboard commands join the Edit and context menus; the canvas's context menu reuses `ContextMenu`), M3.14 (page rows and artboard management), the keyboard-only variants of the MVP journeys (T-0090) |

## 13. Implementation checklist

Tasks in the [backlog](../../tasks/backlog.md): this specification is T-0063; T-0076 is split into T-0212 (steps 1 – 3), T-0213 (steps 4 – 5) and T-0214 (steps 6 – 8).

- [x] 1. `features/layers/tree.ts` without `dropCommand` (T-1); the `ui` store's expansion, renaming and action announcement, with the transform announcements moved onto it. (The action announcement moved to step 4, where its first users arrive; see the change log.)
- [x] 2. The panel: measure 5,000 rows on the tree widget first (open question 1); rows, expansion, virtualization, controlled selection, reveal, the row buttons, renaming, the empty and read-only states (T-4 – T-6, T-8); selection end to end (T-12).
- [x] 3. Engine and CLI tests of hidden, locked, grouping and ungrouping (T-9 – T-11); no engine code changes, and a failure is raised, not worked around.
- [x] 4. The eleven commands with shortcuts, enabled rules and announcements; the Edit and Arrange menus (T-3).
- [x] 5. `ContextMenu` in `packages/ui` and the layers context menu (T-7); rename, buttons and commands end to end (T-13).
- [x] 6. Drag and drop: `dropCommand` (T-2), pointer drags, the keyboard drag mode (T-14, T-15).
- [x] 7. Accessibility and performance tests (T-16, T-17).
- [x] 8. Verify the acceptance criteria; update statuses, the feature inventory, the limitations, `CLAUDE.md` and the command table if `just test-e2e` gains a file.

## Open questions

| # | Question | Needed by | Resolution |
| --- | --- | --- | --- |
| 1 | Which tree widget: React Aria Components' `Tree` with its virtualizer and drag and drop, or one of our own? | Step 2 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): React Aria Components' `Tree`, `Virtualizer` with `ListLayout`, and `useDragAndDrop`; no new dependency, and the tree-grid semantics, keyboard model and keyboard drag mode come tested. Step 2 measures TR-1 – TR-4 on 5,000 rows before building on it; if it cannot hold them, the step stops and the alternative is decided and recorded here first |
| 2 | How is a node moved into another parent from the keyboard? | Step 6 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): the tree's keyboard drag mode (FR-25), with the four order commands for moves within a parent; no separate "move into group" command, which would need a target picker |
| 3 | Are the visibility and lock buttons tab stops? | Step 2 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): no. The tree is one tab stop and its arrow keys are taken by the tree model; "Show/Hide" and "Lock/Unlock" have shortcuts and menu and context-menu entries, and a row's name says its state |
| 4 | Which shortcuts, before SPEC-EDT-008 writes the full map? | Step 4 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): those of the table in section 3, the ones common design editors use. Known risk, not verifiable without a Mac: on macOS some browsers use Cmd+`Shift`+`[` and `]` to switch tabs and may keep them (KL-08); the commands stay in the menus, and SPEC-EDT-008 owns platform variants |
| 5 | Is the expanded state saved? | Step 1 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): no; it is interface state of the session (FR-4), since the project file holds no interface state and stored projects arrive with M3.11. Recorded as KL-32 |
| 6 | Panel resizing and remembered layout (T-0105), planned for M3.7 and M3.8 | M3.7 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): M3.8, once both panels have content to size against; SPEC-EDT-010 section 1 updated |
| 7 | Do `SetVisible`, `SetLocked` and `Rename` (M3.7 deliverables) become engine commands? | Approval | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): no. They are registry commands carried by `SetProps`; M3.7 changes no engine or protocol code (TR-7) |
| 8 | Type-ahead in the tree (typing a letter moves to the next row that starts with it)? | Step 2 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): not offered. Single letters are the tool shortcuts wherever focus is outside text fields, and one key must not mean two things depending on the region; finding layers by name is the search and filter that is out of scope |
| 9 | What does "every panel action is available from the keyboard and the context menu" require of actions that are not commands? | Acceptance | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): every document-changing command is in the context menu with a shortcut; selecting, expanding, renaming and dragging are keyboard-operable in the tree itself. Moving into another parent is not a context-menu item (question 2) |
| 10 | Do the arrow keys select as they move, or only move focus? | Step 2 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): they select (FR-11), so that moving through the tree shows each node on the canvas and a screen-reader user's position is the selection; focus can still move alone with the platform's modifier |
| 11 | Do commands act on locked nodes? | Step 3 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): yes, as the engine already defines (SPEC-ENG-003 section 7): locking stops the canvas tools and the transform commands, not delete, order, group, rename or duplicate, which the user asks for by name on a node selected on purpose from the panel (FR-35) |
| 12 | How are pages shown? | Step 2 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): not at all until M3.14; the editor makes one-page documents, and a loaded file with several pages lists all rows without headings |

## Change log

| Date | Change |
| --- | --- |
| 2026-12-21 | [SPEC-EDT-012](artboards-and-pages.md) (T-0264, M3.14) answers open question 12 for good: pages get a Pages section at the top of the left panel, and the tree lists the rows of the active page only, without headings (its FR-36, FR-42), so a drop across pages cannot be offered; layers move between pages by cut and paste. The out-of-scope note, FR-24 and the edge case point there; the text of section 3 is amended when that is built (T-0265, T-0269) |
| 2026-12-20 | FR-2 extended by [SPEC-IMG-001](../image-processing/adjustment-pipeline.md) FR-27 (T-0253): an image row with `adjusted` shows a sliders icon after its name, titled "Has adjustments". Since React Aria's tree row takes no `aria-describedby`, the row's accessible name carries it, as for hidden and locked: "Photo, image, has adjustments" (`layers.row`) |
| 2026-12-20 | [SPEC-IMG-001](../image-processing/adjustment-pipeline.md) (T-0252): `LayerRow.adjusted` is true for an image whose adjustment chain is not empty (FR-27); the layer tree is sent again only when that changes (TR-17). The row's badge is drawn by T-0253 |
| 2026-12-19 | FR-19 as built, fixed by T-0229: the menu opens once the `Select` of an unselected row has landed, so that its items' states and the item focused first are the new selection's; the keyboard `contextmenu` event Chromium sends right after `Shift`+`F10` no longer opens the menu a second time |
| 2026-12-19 | FR-20's menu extended with the clipboard commands as SPEC-EDT-008 FR-44 specifies (T-0228) |
| 2026-12-19 | [SPEC-EDT-008](clipboard-shortcuts-and-context-menus.md) (T-0064) extends FR-20's menu, built by T-0228: Cut, Copy, Paste, Paste in place and a separator before its existing items; FR-31's Edit menu takes the order of its FR-34; its open question 4 is answered by the complete shortcut map there, which keeps this specification's shortcuts; the canvas's context menu reuses `ContextMenu` with the engine query `GetContextTarget` |
| 2026-12-19 | [SPEC-EDT-007](alignment-and-distribution.md) (T-0221) extends FR-31's Arrange menu: after the rotation items and a separator, the submenu "Align and distribute"; its commands announce through FR-33's action announcement. Locked nodes, which FR-35 keeps from moving, are the anchors of alignment |
| 2026-12-19 | Steps 6 – 8 done (T-0214); status Implemented. A keyboard drag starts as React Aria's does, from its drag button: `Enter` on a row moves focus to the row's drag button (hidden until focused), and `Enter` there starts the drag mode, since React Aria starts it only from a real key press on that button. Expanding a container after a drop onto it waits 100 ms, past React Aria's window that selects rows new to the collection, which with a controlled selection never settles (TD-46). React Aria's own drag and expander strings are exempt from the pseudo-locale check, as its dismiss string is (SPEC-EDT-010 open question 6). `ContextMenu`'s popover takes the menu's label as its dialog name, and selected rows use `HighlightText` in forced colors, both found by T-16; while a keyboard drag is on, React Aria hides everything but the drop targets, so T-16 skips axe's page-landmark rules for that state. TR-1's scroll bound is a mean of at most 17.5 ms with at most 5% of frames dropped: on a 60 Hz display the frames are 16.7 ms apart, so a mean of 16.7 ms cannot be met. The click time of TR-1 and the patch time of TR-3 are reported, not held: the engine's `Select` and `SetProps` alone take about 22 ms with 5,000 nodes (TD-47). |
| 2026-12-19 | Steps 4 – 5 done (T-0213). The action announcement is one `ui` store field, `action`, set by the commands, the row buttons and the rename field after the engine has done what they asked; it replaced the transform announcement, whose messages moved onto it. `ContextMenu` gives focus to the row before it opens at a pointer and returns it once the menu has closed, since the rest of the page is inert while the menu is open. A layer command the engine rejects announces nothing; its error is reported as every rejected command's is. |
| 2026-12-19 | Steps 1 – 3 done (T-0212). The action announcement and the move of the transform announcements onto the `ui` store go with step 4, which adds the commands that announce; the row buttons announce nothing before then. A keyboard toggle of one row follows React Aria's tree (`Ctrl+Space`, or `Space` without replacing in `replace` selection behavior), and `Shift`-click ranges are computed by the panel from its own anchor (FR-9). T-9 and T-11 compare exported images with each other in the CLI's golden tests; T-10 and T-11's transforms are session tests. No engine change was needed for the panel; its timing exposed a bug in `chromavel-text`, fixed here: a family with a face registered did not ask for its bundled face in another style (Inter's italic after its upright file), so italic text stayed upright depending on when the host answered. |
| 2026-12-19 | Created, completed and approved under the maintainer's standing instruction of 2026-12-16 (T-0063): the tree bound to `LayerTree` and `Selection` on React Aria Components' `Tree`, virtualized; selection, reveal, row buttons, renaming, the context menu, drag and drop with a keyboard mode through one pure drop function; eleven registry commands on existing engine commands, with shortcuts, menus and announcements; no engine or protocol change; open questions 1 – 12 resolved; checklist mapped to T-0212 – T-0214 |
