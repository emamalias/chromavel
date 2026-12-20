# SPEC-EDT-008 — Clipboard, Shortcuts and Context Menus

| | |
| --- | --- |
| **Status** | Implemented |
| **Milestone** | [M3.10](../../roadmap/phase-03-editor.md#m310--clipboard-shortcuts-and-context-menus) |
| **Features** | ED-11, ED-12, ED-13 |
| **Priority** | P0 |
| **Owner crates and packages** | `chromavel-io` (`clipboard`: the fragment's envelope), `chromavel-engine` (`session::clipboard`: `SerializeSelection`, `Paste`, the context target, the selection's picture; the `CheckAssets` job), `chromavel-render` (export of a set of nodes), `chromavel-wasm` and `packages/engine-client` (generated types, the job, `renderSelection`), `packages/ui` (the shortcut's `kbd` rendering), `apps/web/src/features/clipboard` (the carrier, the system and internal clipboards, copy, cut and paste), `apps/web/src/commands` (the clipboard commands, platform variants, the shortcut map, the canvas's context menus), `apps/web/src/features/shortcuts` (the reference dialog), `apps/web/src/editor` (the canvas's context menu) |
| **Last updated** | 2026-12-20 |

## 1. Feature overview

The editing conventions every design tool shares: cut, copy and paste of elements, paste in place, a complete set of keyboard shortcuts with their platform variants, a dialog that lists them, and menus on the secondary button for the canvas and the layers panel.

Copying serializes the selected elements, with the description of the images they use, into a **fragment**: the `document.json` encoding of [SPEC-ENG-004](../engine/project-file-format.md) in a small envelope. The fragment travels on the system clipboard inside `text/html`, next to plain text and, where the browser allows it, a PNG picture of the selection, so that it can be pasted into another tab, another document or another application. Pasting a fragment inserts its elements with new IDs, offset when pasted repeatedly; pasting an image from another application places it as [SPEC-EDT-004](creation-tools.md) already does; pasting plain text makes a text element.

The engine does all serialization and all placement. The interface moves bytes between the engine and the browser's clipboard, and generates its menus, shortcuts and the reference dialog from the command registry of [SPEC-EDT-010](application-shell.md).

Already specified and built, and only referenced here: Duplicate and Delete ([SPEC-EDT-005](layers-panel.md) FR-26; `Duplicate`, `DeleteNodes`), pasting image files (SPEC-EDT-004 FR-22), the layers panel's context menu (SPEC-EDT-005 FR-19, FR-20), the clipboard inside a text being edited ([SPEC-TYP-002](../typography/text-editing.md) section 8), and the registry, menus and shortcut handler (SPEC-EDT-010 FR-15 – FR-19).

Out of scope: shortcut customization (v0.3); the command palette (M3.13); copying and pasting styles or properties; pasting HTML, SVG or styled text as anything but plain text ([KL-42](../../tasks/known-limitations.md#kl-42--only-images-and-plain-text-are-pasted-from-other-applications); SVG import is M7.2); carrying image files between browsers, browser profiles or devices ([KL-40](../../tasks/known-limitations.md#kl-40--copied-images-do-not-travel-between-browsers)); a context menu while a text is edited ([KL-43](../../tasks/known-limitations.md#kl-43--no-context-menu-while-a-text-is-edited)); "Copy as PNG" as its own command and export of a selection (M3.12 and M7.1); drag and drop of elements between tabs; the `Undo` and `Redo` menu items themselves, which are [T-0146](../../tasks/backlog.md) under [SPEC-ENG-002](../engine/operations-and-history.md#8-ui-requirements) (this specification gives them their shortcuts and their place in the Edit menu).

## 2. User stories

- **US-1:** As a user, I copy elements and paste them in the same design, and the copy appears next to the original, selected.
- **US-2:** As a user, I cut elements and paste them back, or into another artboard, and they are where I expect them.
- **US-3:** As a user, I copy elements in one design and paste them into another, open in another tab, with their images.
- **US-4:** As a user, I paste in place, and the copy lies exactly where the original was.
- **US-5:** As a user, I paste a screenshot or a picture copied in another application and get an image element.
- **US-6:** As a user, I paste text copied in another application and get a text element.
- **US-7:** As a user, I paste what I copied in Chromavel into another application and get a picture or the text.
- **US-8:** As a user, I use the shortcuts I know from other design tools, in their Mac or Windows and Linux form, and I see each one next to its command in the menus.
- **US-9:** As a user, I open a list of every shortcut.
- **US-10:** As a user, I press the secondary button on an element, on the empty canvas or on a layer and get the commands that apply there.
- **US-11:** As a keyboard-only or screen-reader user, I open the same menus from the keyboard, operate them, and hear what was done.

## 3. Functional requirements

Coordinates are page units in page space unless stated otherwise. Commands and queries in `code font` are those of [SPEC-ENG-003](../engine/engine-bridge.md) section 7 or of section 7 below. `Mod` is Cmd on Apple platforms and Ctrl elsewhere. Terms used throughout:

- A **fragment** is the serialized form of copied elements (FR-2).
- The **roots** of a fragment are its top-level nodes: the copied nodes themselves, without their descendants.
- The **system clipboard** is the operating system's, reached through the browser. The **internal clipboard** is the last fragment this tab copied, held in the page's memory (FR-25).
- The **carrier** is the `text/html` string that holds a fragment on the system clipboard (FR-21).
- A root's **home** is its parent in the document it was copied from, when the fragment is pasted into that same document and the parent can still take it (FR-13).

### Copying: the fragment

| ID | Requirement |
| --- | --- |
| FR-1 | `SerializeSelection` must answer with the fragment of the selection: the selected nodes with their subtrees, in back-to-front document order. A node and one of its ancestors are never both selected ([SPEC-EDT-002](selection-and-transform.md) FR-2). It is a query: it changes nothing, records nothing in the history and is allowed in read-only sessions. With an empty selection it fails with `selection.empty`; without a document, with `session.no_document`. |
| FR-2 | **Encoding.** The fragment must be the envelope of section 6: an envelope version, a fragment ID, the format version of SPEC-ENG-004, the source (the document's ID, the page's ID, and each root's parent), and a `document` in the `document.json` encoding of SPEC-ENG-004 whose one page holds the roots as its children. Nothing of that encoding is redefined: nodes, paints, text, geometry, extensions, unknown kinds and unknown members are written as a saved document writes them. |
| FR-3 | Each root must be written with its local-to-page transform as its transform, so that the fragment's nodes lie in page space where they were on the page; descendants keep their local transforms. Every other property is kept as it is: names, opacity, blend mode, the `visible` and `locked` flags, and the nodes' IDs, which paste uses only to recognize the originals (FR-14). |
| FR-4 | **Assets.** The fragment's `document.assets` must hold the asset entry (SPEC-AST-001: hash, media type, byte length, name, image metadata) of every asset a copied node references, and no other. The bytes of the assets are not part of the fragment: they are in the asset store, which the browser shares between the designs of one origin (SPEC-AST-001 section 5). |
| FR-5 | The answer must also give the IDs of the roots, their number, and the **plain text** of the fragment: the content of every text node in it, in document order, joined by line breaks; when it holds no text node, the names of the roots, one per line. |
| FR-6 | A fragment larger than 16 MiB (`CLIPBOARD_MAX_BYTES`) must not be produced: `SerializeSelection` fails with `clipboard.too_large` and the clipboard is left as it was. |
| FR-7 | `SerializeSelection` must serialize the document as the session holds it at that moment, the preview of an active interaction included, and must not commit or cancel that interaction. |

### Pasting in the engine

| ID | Requirement |
| --- | --- |
| FR-8 | `Paste { content, placement }` must insert the content into the document as one transaction and one history step labeled `command.paste` with the number of roots; undo removes everything it inserted, asset entries included, and redo inserts the same nodes again. The pasted roots become the selection. The viewport and the active tool do not change. |
| FR-9 | **Reading a fragment.** `content: Fragment { bytes }` must be read as untrusted input: more than 16 MiB fails with `clipboard.too_large` before anything is parsed; bytes that are not a fragment, or whose `document` the reader of SPEC-ENG-004 rejects, fail with `clipboard.unreadable`; an envelope version or a format version greater than the engine supports fails with `clipboard.too_new`. An older format version is migrated by the migrations of SPEC-ENG-004. The `document` is read with that specification's limits, validation and clamping; unknown kinds and unknown members are kept. A fragment without roots fails with `clipboard.empty`. |
| FR-10 | **New IDs.** Every pasted node must receive a new ID from the session's generator, drawn in pre-order root by root, as `Duplicate` draws them; references between pasted nodes follow. No pasted node keeps an ID of the fragment, also when the document holds no node with that ID. |
| FR-11 | **Assets on paste.** For every asset the fragment's nodes reference and the document's asset table lacks, the engine must ask the host whether the store holds the bytes (`CheckAssets`, section 7), and the command is answered when the host has replied. An image node whose asset the store lacks must be left out, and with it every container that is left without children because of that. The transaction adds the asset entries of the remaining nodes (`AddAsset`) before it inserts them. When nodes were left out and others remain, the command succeeds and the engine sends the notice `clipboard.assets_missing` with the number of image nodes left out; when none remains, the command fails with `clipboard.assets_missing` and changes nothing. A fragment that references no asset the table lacks asks the host nothing. |
| FR-12 | **Placement.** `placement` is `Auto`, `InPlace` or `At { canvas }`. Every root keeps its size, rotation, flips and scale on the page: its local transform is its page transform converted into its new parent's space (`creation::local_transform`, SPEC-EDT-004 FR-4). The fragment's *bounds* are the union of the roots' bounds (`arrange::bounds`, [SPEC-EDT-007](alignment-and-distribution.md) FR-1). |
| FR-13 | **Home.** A root has a home when the fragment's source document is the session's document (equal document IDs), the root's source parent still exists in it (a node, or the page with the source page's ID), that parent can hold children (a page, an artboard, a group), it and all its ancestors are visible and unlocked, and, for a root that is an artboard, the parent is a page. |
| FR-14 | **`Auto`, in the same place.** When every root has a home, each root must be inserted into its home, at its page position moved by `k` × (16, 16) page units, where `k` is the number of `Auto` pastes of this fragment (by its fragment ID) the session has already made since it last pasted another fragment, plus one when a node with the ID of any root still exists in the document. A copy is therefore pasted 16 units right of and below its original, the next paste 16 further; what was cut is pasted exactly where it was, and the next paste 16 further. |
| FR-15 | **`Auto`, elsewhere.** When a root has no home (another document, a parent that is gone, locked or hidden), or when the canvas size is known and the bounds FR-14 gives lie entirely outside the visible canvas, all roots must instead go to the target of SPEC-EDT-004 FR-2 at the point `C`, with the fragment's bounds centered at `C` and then moved by `n` × (16, 16), where `n` is the number of `Auto` pastes of this fragment the session has already made. `C` is the page point at the center of the canvas; when the canvas size is not known, the center of the first artboard of the first page, as for `ImportImage`; without an artboard, the page's origin. Roots keep their positions relative to each other. A root that is an artboard goes to the page. |
| FR-16 | **`InPlace`.** Every root must be inserted at exactly its page position in the fragment, without any offset, however often it is pasted: into its home when it has one, otherwise into the target of SPEC-EDT-004 FR-2 at the center of that root's bounds. |
| FR-17 | **`At { canvas }`.** As FR-15 with `C` the page point of the canvas point `canvas` (CSS pixels from the canvas's top left corner, converted through the viewport when the command is submitted) and without the offset. |
| FR-18 | **Order.** In each parent the pasted roots must be inserted at the index SPEC-EDT-004 FR-3 gives (directly above the frontmost selected child of that parent, else at the top), in the fragment's order, so that they keep their order among themselves. |
| FR-19 | **Text.** `content: Text { text }` must create one text node: auto-width, with the text style a new text node of the text tool has (SPEC-EDT-004 FR-19 with the last-used style of [SPEC-EDT-006](properties-panel.md) FR-33 – FR-35), the base name "Text" numbered as `InsertNode` numbers it, and the content `text` with its line breaks normalized as typed text is (SPEC-TYP-002 FR-11) and one final line break removed. Its box is centered at `C` of FR-15 for `Auto` and `InPlace`, and at the point of FR-17 for `At`, in the target of SPEC-EDT-004 FR-2 and FR-3 there. Editing does not start. Text of more than 1,000,000 UTF-8 bytes fails with `text.too_long` (SPEC-TYP-002 TR-4); text that is empty or only white space fails with `clipboard.empty`. |
| FR-20 | `Paste` must fail with `session.read_only` in a read-only session and with `session.no_document` without a document, and a `Paste` that fails must change nothing. Like every document-changing command it first commits an active interaction ([SPEC-ENG-002](../engine/operations-and-history.md#interaction-semantics), rule 5). The count of FR-14 and FR-15 is editor state of the session: not document state, not undoable, not reduced by undo. |

### The clipboard in the browser

| ID | Requirement |
| --- | --- |
| FR-21 | **Carrier.** On the system clipboard a fragment must travel in `text/html`, as one `span` element whose attribute `data-chromavel-fragment` holds the fragment's bytes in base64url without padding, and whose content is the fragment's plain text, escaped: `<meta charset="utf-8"><span data-chromavel-fragment="…">…</span>`. A fragment is recognized in pasted `text/html` by that attribute alone, found by scanning the string; pasted HTML is never parsed into a document, inserted into the page or otherwise interpreted ([security.md](../../architecture/security.md#client-side-controls)). An attribute value longer than the base64url length of 16 MiB is not decoded. |
| FR-22 | **Copy.** "Copy" must ask the engine for the fragment (`SerializeSelection`) and write to the system clipboard, in one write, `text/html` (the carrier), `text/plain` (the fragment's plain text, FR-5) and, when FR-24 allows, `image/png`. The write is started in the same task as the user's action (the key press, the menu item's activation), with the values given as promises that resolve when the engine has answered, so that browsers that tie clipboard writes to a user gesture accept it. On success the canvas's polite live region says "Copied 2 layers" ("Copied layer" for one). |
| FR-23 | **Cut.** "Cut" must do what "Copy" does and then delete the copied roots with `DeleteNodes { ids }`, naming the IDs the engine answered with (FR-5), so that what is deleted is what was copied. The deletion is one history step and is sent once the fragment is held (FR-25) and the picture of FR-24 has been rendered or given up. When the engine cannot produce the fragment, nothing is deleted. The live region says "Cut 2 layers". |
| FR-24 | **Picture.** The write must include `image/png` when the browser can write it (`ClipboardItem.supports("image/png")`, or the type's presence where that method is missing), a canvas is attached, and the engine can draw the selection: the selected nodes alone, as they appear on the page, on a transparent background, at one pixel per page unit, scaled down so that neither side exceeds 4,096 pixels (`renderSelection`, section 7). Hidden nodes are not drawn. When the picture cannot be produced within 1,000 ms, or the browser rejects a write that includes it, the write is repeated once without it; the picture never keeps the fragment from being copied. |
| FR-25 | **Internal clipboard.** Whenever the engine has answered a copy or a cut, the page must keep the fragment and its plain text in memory, replacing the previous one, whether or not the system clipboard accepted the write. When the system clipboard is missing (an insecure context, a browser without `navigator.clipboard.write`) or rejects the write, the copy still succeeds inside the tab, and a message says once per rejected write: "Copied inside this tab only: the browser did not allow access to the clipboard." |
| FR-26 | **Paste by the browser's event.** `Mod`+`V` must not be handled as a key: the editor lets the browser deliver its `paste` event and reads the event's data, which needs no permission in any browser. The event is handled when focus is on the canvas or in the editor outside text fields, and not inside a modal dialog or an open menu, popover or list box (SPEC-EDT-010 FR-19); in a text field, the canvas's text-input proxy included, the paste belongs to the field. |
| FR-27 | **What is pasted.** From the clipboard's content the editor must take the first of these that is present: (1) a fragment in `text/html` (FR-21), sent as `Paste` with `content: Fragment`; (2) image files, placed as SPEC-EDT-004 FR-22 – FR-25 place them (`ImportImage`), unchanged; (3) `text/plain` that is not empty, sent as `Paste` with `content: Text`. When a fragment is present and its `Paste` fails with `clipboard.assets_missing`, `clipboard.unreadable` or `clipboard.too_new`, the next representation is tried, and the failure is reported only when none follows. When nothing usable is present and the internal clipboard holds a fragment, that fragment is pasted. Otherwise a message says "Nothing to paste." |
| FR-28 | **Paste without an event.** "Paste" run from a menu, "Paste here" and "Paste in place" have no `paste` event and must read the system clipboard through the asynchronous Clipboard API (`navigator.clipboard.read`), in response to the user's action, and then follow FR-27. When that API is missing, or the browser or the user refuses the read, the internal clipboard's fragment is pasted when there is one; when there is none, a message says "Press Ctrl+V to paste." with the platform's shortcut. |
| FR-29 | **Placement by command.** "Paste" pastes with `Auto`; "Paste in place" with `InPlace`; "Paste here" with `At` the canvas point where the context menu was opened (FR-47). Image files are placed at the center of the canvas, or at that point for "Paste here". After a paste succeeds the live region says "Pasted 2 layers", "Pasted layer" or "Pasted text"; images are announced as SPEC-EDT-004 does. A notice `clipboard.assets_missing` is shown as a message: "2 images were not pasted: their files are not in this browser." |
| FR-30 | **While a text is edited** (the `Tool` view model's `textInput` is set), "Cut", "Copy" and "Paste" run from a menu must act on the text, by the input the proxy sends for its own clipboard events (SPEC-TYP-002 section 8): copy writes the selected text as `text/plain`; cut also deletes it; paste reads `text/plain` (FR-28's read) and inserts it. "Paste in place" and "Paste here" are disabled. Their shortcuts are the text field's own, as today. |
| FR-31 | Pasting must never make the page or the engine fail: content of any type, size or encoding either pastes, or is ignored with a message, or is reported with its error code as a toast, as every rejected command is. Reading the clipboard happens only in response to a user action (a key press, a menu item), never on load, on focus or on a timer ([security.md](../../architecture/security.md#client-side-controls)). |

### Commands and the shortcut map

| ID | Requirement |
| --- | --- |
| FR-32 | The editor must register the commands of the first table below in the command registry, scoped to the editor. "Duplicate" and "Delete" are the existing commands of SPEC-EDT-005 and are not changed. |
| FR-33 | **Enabled.** "Copy" needs a ready engine, an open document and a selection that is not empty; it is enabled in read-only sessions. "Cut" needs, in addition, a document that is not read-only. "Paste", "Paste in place" and "Paste here" need an open document that is not read-only; they are enabled whatever the clipboard holds, which the page cannot know before it reads it. "Paste here" needs, in addition, a context point (FR-47). A disabled command is disabled in every menu and does nothing from its shortcut (SPEC-EDT-010 FR-18). |
| FR-34 | **Menus.** The Edit menu must hold, in this order: Undo, Redo (when T-0146 has registered them); a separator; Cut, Copy, Paste, Paste in place, Duplicate, Delete; a separator; Select all, Deselect all; a separator; Rename. The Help menu must hold "Keyboard shortcuts" before "About Chromavel". |
| FR-35 | **Platform variants.** A shortcut may be limited to Apple platforms or to the others. The shortcut handler, the menus, tooltips and the reference dialog must use only the shortcuts of the platform the application runs on (`services.applePlatform`). `Mod` remains Cmd on Apple platforms and Ctrl elsewhere, and shortcuts are shown with the platform's symbols or words (`formatShortcut`). |
| FR-36 | **The shortcut map.** The default shortcuts of every registry command must be those of the second table below: it is the complete map. A command the table gives no shortcut has none by decision, and stays reachable from a menu. No two commands of one screen may have the same shortcut on the same platform. |
| FR-37 | Every menu item, in the menu bar and in every context menu, whose command has a shortcut on the platform must show the first of them; a tooltip that names a command (the tool rail, the alignment bar) shows the same. |
| FR-38 | Letter shortcuts with `Mod` alone are matched by the character (`KeyboardEvent.key`), so that they follow the keyboard layout as the platform's own copy and paste do; shortcuts whose character depends on the layout or on `Alt` are matched by the physical key (`KeyboardEvent.code`), as today. Every shortcut that would otherwise type or edit is suspended in text fields. On a focused slider, which takes the arrow, page and `Home` and `End` keys but types nothing, shortcuts with `Mod` and held commands run (SPEC-IMG-001, T-0254). |

The commands of FR-32:

| Command ID | Title | What it does | Announcement |
| --- | --- | --- | --- |
| `edit.cut` | Cut | FR-23 | Cut 2 layers |
| `edit.copy` | Copy | FR-22 | Copied 2 layers |
| `edit.paste` | Paste | FR-26 – FR-29, `Auto` | Pasted 2 layers; Pasted text |
| `edit.pasteInPlace` | Paste in place | FR-28, `InPlace` | The same |
| `edit.pasteHere` | Paste here | FR-28, `At` the context point; offered only in the canvas's context menus | The same |
| `help.shortcuts` | Keyboard shortcuts | Opens the reference dialog (FR-39) | — |

The shortcut map of FR-36. "—" means no shortcut. Where a row gives two shortcuts, both run the command and menus show the first.

| Command | Apple platforms | Windows and Linux | Matched by | Notes |
| --- | --- | --- | --- | --- |
| `file.newDesign` | — | — | | The usual `Mod`+`N` belongs to the browser ([KL-08](../../tasks/known-limitations.md#kl-08--shortcuts-reserved-by-the-browser)) |
| `file.placeImage` | ⇧⌘K | Ctrl+Shift+K | key | Existing |
| `file.openFile` | ⌘O | Ctrl+O | key | Added by SPEC-EDT-009 (M3.11), on the home screen and in the editor |
| `file.saveToFile` | ⌘S | Ctrl+S | key | Added by SPEC-EDT-009 (M3.11), in the editor |
| `file.export` | ⇧⌘E | Ctrl+Shift+E | key | Added by [SPEC-EXP-001](../export/raster-export.md) (M3.12), in the editor; opens the export dialog |
| `file.rename`, `file.home` | — | — | | Added by SPEC-EDT-009 (M3.11); in the File menu |
| `edit.undo` | ⌘Z | Ctrl+Z | key | Registered by T-0146 |
| `edit.redo` | ⇧⌘Z | Ctrl+Shift+Z; Ctrl+Y | key | Registered by T-0146; Ctrl+Y not on Apple platforms |
| `edit.cut` | ⌘X | Ctrl+X | key | New |
| `edit.copy` | ⌘C | Ctrl+C | key | New |
| `edit.paste` | ⌘V | Ctrl+V | the browser's `paste` event | New (FR-26) |
| `edit.pasteInPlace` | ⇧⌘V | Ctrl+Shift+V | key | New |
| `edit.pasteHere` | — | — | | Context menus only |
| `edit.duplicate` | ⌘D | Ctrl+D | key | Existing |
| `edit.delete` | Delete; Backspace | Delete; Backspace | key | Existing |
| `edit.selectAll` | ⌘A | Ctrl+A | key | Existing |
| `edit.deselectAll` | — | — | | `Escape` on the canvas deselects, in the engine (SPEC-EDT-002 FR-5) |
| `edit.rename` | F2 | F2 | key | Existing |
| `arrange.bringToFront` | ⇧⌘] | Ctrl+Shift+] | code | Existing |
| `arrange.bringForward` | ⌘] | Ctrl+] | code | Existing |
| `arrange.sendBackward` | ⌘[ | Ctrl+[ | code | Existing |
| `arrange.sendToBack` | ⇧⌘[ | Ctrl+Shift+[ | code | Existing |
| `arrange.group` | ⌘G | Ctrl+G | key | Existing |
| `arrange.ungroup` | ⇧⌘G | Ctrl+Shift+G | key | Existing |
| `arrange.toggleVisible` | ⇧⌘H | Ctrl+Shift+H | key | Existing |
| `arrange.toggleLocked` | ⇧⌘L | Ctrl+Shift+L | key | Existing |
| `arrange.flipHorizontal`, `arrange.flipVertical` | ⇧H, ⇧V | Shift+H, Shift+V | key | Existing |
| `arrange.rotateClockwise`, `arrange.rotateCounterClockwise` | — | — | | |
| The six align commands | ⌥A, ⌥H, ⌥D, ⌥W, ⌥V, ⌥S | Alt+A, H, D, W, V, S | code | Existing (SPEC-EDT-007) |
| The two distribute commands | ⌥⇧H, ⌥⇧V | Alt+Shift+H, V | code | Existing (SPEC-EDT-007) |
| `view.toggleLayersPanel` | ⌥L | Alt+L | code | New |
| `view.togglePropertiesPanel` | ⌥P | Alt+P | code | New |
| `view.resetPanels`, `view.theme.*` | — | — | | |
| `view.zoomIn` | ⌘=; ⌘+ | Ctrl+=; Ctrl++ | key | Existing |
| `view.zoomOut` | ⌘- | Ctrl+- | key | Existing |
| `view.zoomTo100` | ⌘0 | Ctrl+0 | key | Existing |
| `view.fitAll`, `view.fitSelection`, `view.fitArtboard` | ⇧1, ⇧2, ⇧3 | Shift+1, 2, 3 | code | Existing |
| `view.nextRegion`, `view.previousRegion` | F6, ⇧F6 | F6, Shift+F6 | key | Existing |
| `view.showOriginal` (held: runs on key down, ends on key up) | \\ | \\ | key | New ([SPEC-IMG-001](../image-processing/adjustment-pipeline.md) section 8) |
| `view.toggleRulers` | ⇧R | Shift+R | code | New ([SPEC-EDT-011](rulers-guides-snapping.md) section 3); suspended in text fields |
| `view.toggleGrid`, `view.togglePixelGrid` | ⌘', ⇧⌘' | Ctrl+', Ctrl+Shift+' | code | New (SPEC-EDT-011) |
| `view.toggleGuides`, `view.toggleGuidesLocked`, `view.toggleSnapping` | ⌘;, ⌥⌘;, ⇧⌘; | Ctrl+;, Ctrl+Alt+;, Ctrl+Shift+; | code | New (SPEC-EDT-011) |
| `tool.select`, `tool.hand`, `tool.rectangle`, `tool.ellipse`, `tool.line`, `tool.polygon`, `tool.star`, `tool.text` | V, H, R, O, L, Y, ⇧Y, T | V, H, R, O, L, Y, Shift+Y, T | key | Existing |
| `help.commandPalette` | ⌘K | Ctrl+K | key | New ([SPEC-EDT-011](rulers-guides-snapping.md) FR-42); the browser's own use of the key is prevented |
| `help.shortcuts` | ⌘/; ⇧/ (the `?` key) | Ctrl+/; Shift+/ | code | New |
| `help.about` | — | — | | |

### The shortcuts reference

| ID | Requirement |
| --- | --- |
| FR-39 | "Keyboard shortcuts" must open a modal dialog titled "Keyboard shortcuts" that lists every shortcut that works in the editor: every registry command the screen offers that has a shortcut on the platform, with its title and all its shortcuts; and the **canvas keys**, the keys the engine's tools handle on the focused canvas, which are not commands (the third table below). |
| FR-40 | The dialog's rows for commands must be generated from the registry: no title and no shortcut is written in the dialog's own code, so a command added to the registry appears in it. Commands are grouped under headings in this order: Tools, Edit, Arrange, View, File, Help, by the first part of their ID, and within a group in registration order; the canvas keys follow in two groups, "On the canvas" and "While editing text". |
| FR-41 | The dialog must be operable by keyboard and by screen readers: focus moves into it when it opens and returns to where it was when it closes; `Escape` and its "Close" button close it; its content scrolls; each group is a headed table with the columns "Action" and "Shortcut"; each key is marked up as a key (`kbd`) and read as words ("Control plus Shift plus V"), not as symbols. While it is open, shortcuts do not run (SPEC-EDT-010 FR-19). |
| FR-42 | The dialog is available on every screen (`help.shortcuts` has the scope `app`); on a screen other than the editor it lists the commands that screen offers, and no canvas keys. |

The canvas keys of FR-39, each with a catalog message; they are defined by the specifications named and are not changed here:

| Group | Keys | Action | Defined by |
| --- | --- | --- | --- |
| On the canvas | Space + drag; middle-button drag | Pan | SPEC-EDT-001, SPEC-EDT-003 FR-15 |
| | Scroll; `Shift` + scroll | Pan vertically; horizontally | SPEC-EDT-001 |
| | `Mod` + scroll; pinch | Zoom at the pointer | SPEC-EDT-001 |
| | Arrow keys; `Shift` + arrow keys | With a selection: nudge by 1; by 10. Without: pan | SPEC-EDT-002 FR-29, SPEC-EDT-001 FR-11 |
| | Page Up, Page Down; with `Shift` | Pan by a screen; horizontally | SPEC-EDT-001 FR-11 |
| | `Tab`; `Shift` + `Tab` | Select the next; the previous element | SPEC-EDT-002 FR-12 |
| | `Enter`; `Shift` + `Enter` | Select the children, or edit a text; select the parent | SPEC-EDT-002 FR-12, SPEC-TYP-002 FR-5 |
| | `Escape` | Cancel the gesture; leave the group; deselect | SPEC-EDT-002 FR-5, SPEC-EDT-003 |
| | `Shift` + click; `Mod` + click; double-click | Add to the selection; select inside groups; enter a group or edit a text | SPEC-EDT-002 |
| | `Shift`, `Alt` while dragging | Constrain; from the center or duplicate | SPEC-EDT-002, SPEC-EDT-004 |
| | `Mod` while dragging | Move without snapping | SPEC-EDT-011 FR-30 |
| | Drag from a ruler | Add a guide | SPEC-EDT-011 FR-26 |
| | `Shift` + `F10`; the context-menu key | Open the context menu | FR-45 |
| While editing text | `Escape` | Finish editing | SPEC-TYP-002 FR-9 |
| | `Mod` + `A` | Select all the text | SPEC-TYP-002 section 8 |
| | `Mod` + `C`, `X`, `V` | Copy, cut and paste text | SPEC-TYP-002 section 8 |
| | `Mod` + `Z`; `Mod` + `Shift` + `Z` | Undo; redo typing | SPEC-TYP-002 section 8 |

### Context menus

| ID | Requirement |
| --- | --- |
| FR-43 | Every context menu must be a `MenuSpec` of the command registry shown by the `ContextMenu` of `packages/ui` (SPEC-EDT-005 section 5): its items, their order, titles, shortcuts and disabled states come from the registry, and running an item runs the registry command. No context menu has an item that is not a registry command. |
| FR-44 | **Layers panel.** The layers panel's menu (SPEC-EDT-005 FR-20) must begin with Cut, Copy, Paste, Paste in place and a separator, followed by its existing items in their existing order. Everything else of SPEC-EDT-005 FR-19 and FR-20 holds: an unselected row is selected first, and closing the menu returns focus to the row. |
| FR-45 | **Opening on the canvas.** A press of the secondary button on the canvas, `Shift`+`F10` or the context-menu key with focus on the canvas (the browser's `contextmenu` event, whose own menu stays suppressed) must open the canvas's context menu, unless a pointer gesture or a client interaction is in progress or a text is being edited, when nothing opens. The secondary button never starts a tool gesture ([SPEC-EDT-003](tool-system.md) FR-12). |
| FR-46 | **What is under the pointer.** Before the menu opens the editor must ask the engine: `GetContextTarget { canvas }` answers with the selection the context click makes and with the point where the menu opens. The engine applies the select tool's click rules at that point (the scope, hidden and locked nodes, clipping; SPEC-EDT-002 FR-3, FR-6, FR-11): when the node hit is selected, or is inside a selected node, the selection stays; when another node is hit, it alone is to be selected; when nothing is hit, the selection is to be cleared. Opened from the keyboard, `canvas` is absent: the selection stays, and the point is the center of the selection's box, kept inside the canvas, or the center of the canvas with an empty selection. The editor sends `Select` with the answered selection when it differs, and then opens the menu at the answered point. The interface does no hit testing and no geometry. |
| FR-47 | **Context point.** The canvas point of the answer is kept as the *context point* while the menu is open, for "Paste here" (FR-29), and is forgotten when the menu closes without a command. |
| FR-48 | **Canvas menus.** With a selection that is not empty after FR-46, the menu "Selection" must hold: Cut, Copy, Paste here, Paste in place, Duplicate, Delete; a separator; Rename; a separator; Group, Ungroup; a separator; Bring to front, Bring forward, Send backward, Send to back; a separator; Show/Hide, Lock/Unlock; a separator; the submenu "Align and distribute" of SPEC-EDT-007 FR-23. With an empty selection, the menu "Canvas" must hold: Paste here, Paste in place; a separator; Select all; a separator; Zoom to fit, Zoom to 100%; a separator; Place image…. |
| FR-49 | **Keyboard operation.** Every context menu must have the keyboard behavior of every menu (SPEC-EDT-010): focus moves to its first enabled item when it opens; arrow keys, `Home`, `End` and typing a first letter move; `Enter` or `Space` runs the item and closes the menu; the right and left arrow keys open and close a submenu; `Escape` or a press outside closes it without a command; `Tab` does not leave it open behind. Closing returns focus to the canvas, or to the row. |
| FR-50 | A command run from a context menu behaves exactly as from the menu bar or its shortcut: the same engine command, the same announcement, the same error reporting. In a read-only session the menus open and the document-changing items are disabled. |

## 4. Technical requirements

| ID | Requirement |
| --- | --- |
| TR-1 | **Copying 500 nodes under 100 ms.** `SerializeSelection` on 500 selected nodes (shapes, texts, images and groups, mixed) takes at most 20 ms on average in a native release build, from the dispatch of the query to its answer. In Chromium on a developer machine, the time from running "Copy" on those 500 nodes to the moment the fragment, its carrier and its plain text are ready to be written is at most 100 ms at the median, with no main-thread task over 50 ms ([NFR-06](../../product/non-functional-requirements.md#interaction)); the time until the browser's write resolves, and the time of the picture, are reported and not bounded. On CI the browser time is reported, and recorded as debt if it cannot be held there. The reference document waits for T-0091. |
| TR-2 | `Paste` of that fragment (500 roots, no asset to check) takes at most 30 ms on average in a native release build, from the dispatch to the answer with its view-model update. |
| TR-3 | **Untrusted input.** A fragment, pasted text, pasted HTML and every bridge message of section 7 are untrusted: no input makes the engine panic or allocate memory proportional to an unchecked value. The size limits are checked before parsing: 16 MiB for a fragment, on the carrier's length before decoding and on the bytes in the engine; 1,000,000 bytes for text; the limits of SPEC-AST-001 TR-3 for images. The fragment's `document` is read by the loader of SPEC-ENG-004 with its limits (nesting depth, node count, numeric ranges), and the fuzz test of that loader gains the envelope (T-9). |
| TR-4 | **One implementation.** The fragment is written and read only in Rust (`chromavel-io` and `chromavel-engine`). TypeScript never parses, inspects or builds a fragment: it wraps the bytes into the carrier and unwraps them, which is base64url and string scanning. The interface holds no placement rule, no ID generation and no hit testing. |
| TR-5 | **Compatibility.** A fragment carries the format version of SPEC-ENG-004 and its own envelope version (1). A fragment of an older format version pastes through the same migrations as a file of that version ([file format compatibility](../../development/release-strategy.md#file-format-compatibility)); a newer one is refused with both versions reported. Unknown members of the envelope are ignored, so that members can be added without a new envelope version. Fragments are never stored in project files, so no migration of saved data arises. |
| TR-6 | **Determinism.** The same fragment pasted into the same document with the same placement, viewport and ID generator gives the same ops natively and in WebAssembly. `SerializeSelection` gives the same bytes for the same document and selection on every platform, except for the fragment ID, which the session supplies (section 6). |
| TR-7 | The protocol changes are additive (section 7): `PROTOCOL_VERSION` does not change, and `just gen-types-check` passes with the regenerated types committed. The op set, the document model and the file format do not change: a paste is `AddAsset` and `InsertSubtree` ops naming new IDs, a cut is `RemoveSubtree` ops, all by stable ID ([SPEC-COL-001](../collaboration/collaboration-readiness.md)). |
| TR-8 | **Clipboard access.** The system clipboard is written only by "Copy", "Cut" and the existing "Copy details" (SPEC-EDT-010 FR-31), and read only by a `paste` event or by FR-28, each in response to a user action. Nothing from the clipboard is sent anywhere but to the engine of the same tab. The picture and the fragment hold only what the user selected. |
| TR-9 | **Browsers.** Chromium and Firefox are verified on Linux (section 10). In both, copying and cutting write through the asynchronous Clipboard API, `Mod`+`V` reads through the `paste` event, and the menu's paste reads through the asynchronous API. Custom clipboard formats (`web `-prefixed types) are not used, because only Chromium has them. WebKit is implemented by the same code and cannot be run on the development machine; it is verified when CI returns (T-0215). No requirement depends on a device that is not Linux. |
| TR-10 | The picture is drawn by the compositor of [SPEC-RND-001](../rendering/compositor.md) in export mode, by the code path that draws the screen and exports: no second renderer. Its pixels are at most 4,096 × 4,096; it is encoded as an 8-bit RGBA PNG in the engine. Producing it does not block the engine for longer than one export frame, and its buffers are released when it has been handed to the page. |
| TR-11 | Accessibility: WCAG 2.2 AA for the dialog and the menus ([NFR-50](../../product/non-functional-requirements.md#accessibility)); every command of this specification is reachable without a pointer, by a shortcut or a menu, with no keyboard trap (NFR-51); the context menus open from the keyboard (FR-45, SPEC-EDT-005 FR-19); the shortcuts are documented and discoverable in menus (NFR-55); menu items are at least 24 CSS px high (NFR-54). |
| TR-12 | Every user-visible string and accessible name comes from the message catalog (SPEC-EDT-010 FR-24): the command titles, the menus' names, the dialog's title, headings, column names and the canvas keys' descriptions, the spoken names of keys, the announcements, the messages of FR-25, FR-27, FR-28 and FR-29, the history label `command.paste` with plural forms, and the messages of the five new error codes. |
| TR-13 | The editor route stays within [NFR-11](../../product/non-functional-requirements.md#loading-and-size) (`just size-check`); the reference dialog is loaded with the application, not on demand, as the About dialog is. |

## 5. Architecture considerations

- **Only the engine changes the document, and only through ops** ([rust-engine-architecture.md](../../architecture/rust-engine-architecture.md#commands-transactions-ops)). `Paste` is a registered command whose resolution is `AddAsset` and `InsertSubtree` ops in one transaction; cut is the existing `DeleteNodes`. Copy is a query and changes nothing.
- **The fragment is `document.json`** ([ADR-008](../../architecture/technical-decisions.md#adr-008-project-file-is-a-zip-container-with-json-and-content-addressed-assets); SPEC-ENG-004 section 5: "the same `document.json` encoding is the payload for clipboard node data"). The envelope's `document` is a whole, valid document of one page, so the existing writer, reader, migrations, limits, validation, clamping and preservation of unknown data apply without a second code path. The envelope lives in `chromavel-io` (`clipboard`: `fragment_to_json`, `fragment_from_json`), next to the JSON bytes it wraps; building the fragment's document from the selection and resolving `Paste` live in `chromavel-engine` (`session::clipboard`). Crate directions are unchanged: `chromavel-engine` already depends on `chromavel-io`.
- **Placement reuses what exists.** The target and the order are `creation::target`, the conversion into the parent's space is `creation::local_transform` (SPEC-EDT-004), the bounds are `arrange::bounds` (SPEC-EDT-007), and the new IDs are drawn as `structure::copy_subtree` draws them for `Duplicate`. `session::clipboard` adds the home rule and the offsets.
- **Assets stay in the store** ([ADR-023](../../architecture/technical-decisions.md#adr-023-host-requests-as-a-session-outbox-and-jobs-for-imaging)). The engine never holds asset bytes, and the OPFS store is shared by every design of the origin, so a fragment needs only the asset entries: pasting into another design of the same browser finds the bytes where they are. The engine cannot see the store, so `Paste` asks the host through a new job, `CheckAssets`, run by the job worker that owns the store; `Paste` is therefore a submitted command, answered when the job is, as `ImportImage` is (`Session::submit`). Embedding the bytes in the clipboard was not chosen: one photograph would put tens of megabytes of base64 into `text/html` on every copy (open question 3, [KL-40](../../tasks/known-limitations.md#kl-40--copied-images-do-not-travel-between-browsers)).
- **The carrier is `text/html`.** Browsers offer three ways to put private data on the system clipboard: custom formats (`web `-prefixed types of the asynchronous API, Chromium only), `text/plain` with a marker (which shows the payload to every other application), and an attribute inside `text/html`, which every browser writes and reads, through the asynchronous API and through clipboard events, and which survives the sanitizing some browsers apply to HTML, since it is neither script nor markup with effect. The attribute is the one carrier that works the same in Chromium, Firefox and WebKit (open question 1).
- **Writing is asynchronous because the engine is.** The engine runs in a worker ([ADR-005](../../architecture/technical-decisions.md#adr-005-engine-in-a-dedicated-worker-single-threaded)), so the fragment is not available inside a `copy` event, whose data must be set synchronously. Copy and cut therefore use `navigator.clipboard.write` with promise values, started within the user's action. Reading by `Mod`+`V` uses the `paste` event, whose data is available synchronously and needs no permission; only pastes that have no event use `navigator.clipboard.read`. The internal clipboard covers browsers and contexts where the asynchronous API is missing or refused (open question 2).
- **Context menus: one query, and the registry.** [frontend-architecture.md](../../architecture/frontend-architecture.md#input-handling) has the canvas send a context-menu request to the engine "as a query (what is under this point and which commands apply)". `GetContextTarget` is that query. It answers what only the engine knows: what the pointer hits under the select tool's rules, what the selection becomes, and where the menu opens. Which commands apply is already known to the interface in the form the whole application uses: the registry's `isEnabled`, fed by the view models (the `Selection` view model with its availability of SPEC-EDT-007 FR-20, `DocumentInfo`, `LayerTree`). The engine does not learn the registry's command IDs, and the menu cannot disagree with the menu bar (open question 9). The query does not change the selection, since queries change nothing; the editor sends the existing `Select` with the answer.
- **The interface is generated from the command registry** ([frontend-architecture.md](../../architecture/frontend-architecture.md#commands-shortcuts-and-menus)). The new commands are `CommandSpec`s in `apps/web/src/commands/clipboard-commands.ts`; the canvas's menus are `MenuSpec`s in `apps/web/src/commands/context-menus.ts`; the reference dialog reads the registry. `Shortcut` gains two optional members: `platform`, for FR-35, and `native`, which marks a shortcut the browser delivers as a clipboard event, so that the shortcut handler leaves the key alone (FR-26) while menus and the dialog still show it.
- **Feature folders.** `apps/web/src/features/clipboard/` holds the carrier (`carrier.ts`), the system clipboard's write and read with their fallbacks (`system-clipboard.ts`), the internal clipboard, and copy, cut and paste (`clipboard.ts`); the `paste` listener of `editor/place-images.ts` moves there and keeps placing image files through `placeImages`. `apps/web/src/features/shortcuts/` holds the dialog and the canvas keys' list. Neither imports the other.
- **The picture uses export mode.** `ExportArea` of SPEC-RND-001 gains a variant for a set of nodes; the session renders it with the attached renderer and reads it back as the frame capture of the test-hooks build does, encodes it with the `image` crate the engine already has, and hands the bytes to the worker's adapter, outside `ToEngine`, as `attach_canvas` is. M3.12 can use the same variant for a selection's export.
- **Decisions forced:** none that needs an ADR. No crate boundary, document type, op or file format changes. The protocol gains a query, a command, a job with its reply, a worker message and five error codes, all additive, as every milestone since M3.1 has added them. The fragment's envelope is a use of the encoding ADR-008 decided, foreseen by SPEC-ENG-004; the carrier and the use of the asynchronous Clipboard API are choices inside the browser's platform, recorded here.

## 6. Data structures

No document-model type changes.

The fragment (`chromavel-io`, `clipboard`), as JSON with keys in a stable order:

```json
{
  "chromavel_clipboard": 1,
  "id": "5f0c9a1e5b7d4c2a9e8f7a6b5c4d3e2f",
  "format_version": 1,
  "source": {
    "document": "0f3c9a1e5b7d4c2a9e8f7a6b5c4d3e2f",
    "page": "a1…",
    "parents": ["b2…", null]
  },
  "document": {
    "id": "0f3c9a1e5b7d4c2a9e8f7a6b5c4d3e2f",
    "name": "Summer sale",
    "color_space": "srgb",
    "assets": { "3f2a…c1": { "media_type": "image/jpeg", "byte_length": 2481930, "name": "beach.jpg", "image": { "…": "…" } } },
    "pages": [
      { "id": "a1…", "name": "Page 1", "children": [
        { "id": "c3…", "kind": "image", "name": "beach", "transform": [1, 0, 0, 1, 0, 180], "size": [1080, 810], "asset": "3f2a…c1" },
        { "id": "e5…", "kind": "text", "name": "Headline", "transform": [1, 0, 0, 1, 130, 810], "content": "Summer sale", "style": { "…": "…" } }
      ] }
    ]
  }
}
```

| Member | Meaning |
| --- | --- |
| `chromavel_clipboard` | The envelope version, 1. A reader refuses a greater one (`clipboard.too_new`) |
| `id` | The fragment ID: 32 hexadecimal characters, the session's ID in the high 64 bits and a per-session copy counter in the low 64 bits, new for every `SerializeSelection`. Used only to count repeated pastes (FR-14, FR-15) |
| `format_version` | The format version of `document` (SPEC-ENG-004) |
| `source.document`, `source.page` | The IDs of the document and the page the nodes were copied from |
| `source.parents` | For each root, in order, the ID of its parent node in the source, or `null` when its parent was the page |
| `document` | A document in the `document.json` encoding: the source document's ID, name and color space, the asset entries of FR-4, and one page with the source page's ID and name whose children are the roots, each with its page transform |

```rust
// chromavel-io::clipboard
pub const CLIPBOARD_VERSION: u32 = 1;
/// FR-6, FR-9: the largest fragment written or read, in bytes.
pub const CLIPBOARD_MAX_BYTES: usize = 16 * 1024 * 1024;

pub struct FragmentSource { pub document: DocumentId, pub page: PageId, pub parents: Vec<Option<NodeId>> }
pub struct Fragment { pub id: u128, pub source: FragmentSource, pub document: Document }

pub fn fragment_to_json(fragment: &Fragment) -> Result<Vec<u8>, FragmentError>;
/// Size, envelope and versions checked; `document` migrated and read as SPEC-ENG-004 reads it.
pub fn fragment_from_json(bytes: &[u8], limits: &Limits) -> Result<Fragment, FragmentError>;
```

New wire types in `chromavel-engine` (`protocol/mod.rs`, `protocol/host.rs`), generated to TypeScript as the other protocol types are:

```rust
pub enum Query {
    // …
    /// The selection as a fragment (SPEC-EDT-008 FR-1); answered with `QueryResult::Fragment`.
    SerializeSelection,
    /// What a context click at `canvas` selects and where its menu opens (FR-46);
    /// answered with `QueryResult::ContextTarget`. Absent `canvas`: opened from the keyboard.
    GetContextTarget { canvas: Option<[f64; 2]> },
}

pub enum QueryResult {
    // …
    Fragment {
        /// The fragment's bytes (UTF-8 JSON).
        bytes: Vec<u8>,            // Uint8Array
        /// The roots, in the fragment's order.
        ids: Vec<NodeId>,
        /// FR-5.
        text: String,
    },
    ContextTarget {
        /// The selection the context click makes; absent when it stays as it is.
        select: Option<Vec<NodeId>>,
        /// Where the menu opens: a canvas point in CSS pixels.
        anchor: [f64; 2],
    },
}

pub enum Command {
    // …
    /// Inserts clipboard content (SPEC-EDT-008 FR-8); answered when its asset check finishes.
    Paste { content: PasteContent, placement: PastePlacement },
}

#[serde(tag = "type")]
pub enum PasteContent {
    Fragment { bytes: Vec<u8> },   // Uint8Array
    Text { text: String },
}

#[serde(tag = "type")]
pub enum PastePlacement {
    Auto,
    InPlace,
    At { canvas: [f64; 2] },
}

pub enum Job {
    // …
    /// Which of these assets the store holds; answered by `HostReply::AssetsChecked`.
    CheckAssets { hashes: Vec<AssetHash> },
}

pub enum HostReply {
    // …
    AssetsChecked { present: Vec<AssetHash> },
}
```

In the engine (`session/clipboard.rs`), not on the wire:

```rust
/// FR-14, FR-15: the step between repeated pastes, in page units on both axes.
pub const PASTE_OFFSET: f64 = 16.0;

/// FR-1 – FR-5: the fragment of `selection`, its roots and its plain text.
pub fn copy(doc: &Document, selection: &[NodeId], ids: &mut dyn IdGenerator)
    -> Result<(Fragment, Vec<NodeId>, String), EngineError>;

/// FR-13: the parent a root returns to, when it has a home.
pub fn home(doc: &Document, fragment: &Fragment, root: usize) -> Option<ParentRef>;

/// FR-12 – FR-18: where each root goes, with its page transform.
pub fn place(doc: &Document, fragment: &Fragment, placement: Placement, view: &View, repeats: u32)
    -> Vec<(ParentRef, usize, Affine)>;

/// FR-46.
pub fn context_target(doc: &Document, selection: &Selection, view: &View, canvas: Option<Point>)
    -> (Option<Vec<NodeId>>, Point);
```

`Paste` is a submitted command handled by `Session::submit`, as `ImportImage` is, rather than a resolver of the command registry, because its answer can wait for the host; `resolvers::LABELS` gains `command.paste`. The session keeps `(fragment id, count)` of the fragment it pasted last (FR-20).

In `chromavel-render`:

```rust
pub enum ExportArea<'a> {
    Region(Rect),
    Artboard(NodeId),
    /// These subtrees alone, each with its page transform; the area is the union of
    /// their visual bounds (SPEC-EDT-008 FR-24).
    Nodes(&'a [NodeId]),
}
```

In the web application:

```ts
// apps/web/src/commands/registry.ts
export interface Shortcut {
  // … `key`, `code`, `mod`, `shift`, `alt`
  /** Only on Apple platforms, or only on the others; absent: on every platform (FR-35). */
  platform?: "apple" | "other";
  /** The browser delivers this shortcut as a clipboard event; the shortcut handler does
   *  not handle the key, and menus and the reference dialog show it (FR-26). */
  native?: boolean;
}

/** The shortcuts of `spec` on this platform, in order (FR-35). */
export function shortcutsFor(spec: CommandSpec, apple: boolean): Shortcut[];

// apps/web/src/features/clipboard/carrier.ts
export function toCarrier(fragment: Uint8Array, text: string): string;
/** The fragment in pasted HTML; null when there is none or it is over the limit (FR-21). */
export function fromCarrier(html: string): Uint8Array | null;

// apps/web/src/features/shortcuts/canvas-keys.ts
export interface CanvasKey { group: "canvas" | "text"; keys: Shortcut[][]; titleKey: MessageId }
export const canvasKeys: CanvasKey[];

// apps/web/src/stores/ui.ts
export type ClipboardActionKind = "copied" | "cut" | "pasted" | "pastedText";
// and: `shortcutsOpen`, `setShortcutsOpen`, `contextPoint`, `setContextPoint`
```

**File-format impact:** none. The fragment is not a file and is not stored in one; it reuses the encoding and the format version of SPEC-ENG-004 unchanged.

## 7. API or engine interfaces

All additions are additive: the protocol version does not change (SPEC-ENG-003 section 6).

| Interface | Kind | Description |
| --- | --- | --- |
| `SerializeSelection` | Query | FR-1 – FR-7. No parameters; acts on the selection. Answered with `Fragment { bytes, ids, text }`. Allowed in read-only sessions. Errors: `selection.empty`, `session.no_document`, `clipboard.too_large` |
| `Paste { content, placement }` | Command | FR-8 – FR-20. `content` is `Fragment { bytes }` or `Text { text }`; `placement` is `Auto`, `InPlace` or `At { canvas }`. Resolves to one `AddAsset` op per asset entry the table lacks and one `InsertSubtree` op per root (for text, one `InsertNode`-like `InsertSubtree` of the text node); one transaction, one history step labeled `command.paste` `{count}`. `CommandOutcome.created` holds the pasted roots, which become the selection. A submitted command (`Session::submit`; `Session::dispatch` refuses it with `session.deferred_command`): answered at once when no asset needs checking, otherwise when `CheckAssets` is answered; the target and the placement are computed when it is answered, the canvas point of `At` is converted when it is submitted. Errors: `session.read_only`, `session.no_document`, `clipboard.too_large`, `clipboard.unreadable`, `clipboard.too_new`, `clipboard.empty`, `clipboard.assets_missing`, `text.too_long`, and `op.invalid_value` when a placed node would fall outside the coordinate range of SPEC-ENG-001 |
| `GetContextTarget { canvas? }` | Query | FR-46. Answered with `ContextTarget { select?, anchor }`. Changes nothing. Without a document: `session.no_document` |
| `Job::CheckAssets { hashes }`, `HostReply::AssetsChecked { present }` | Host request and reply | FR-11. Run by the job worker against the OPFS store, natively by `LocalHost` against its `AssetStore` (the existence check of SPEC-AST-001 FR-2). A failed job is answered with `HostReply::Failed`, and the paste then treats every asked asset as missing |
| `chromavel_io::clipboard` | Rust API | Section 6: the envelope |
| `session::clipboard` | Rust API | Section 6: copy, home, placement, the context target |
| `ExportArea::Nodes` | Renderer API | FR-24, TR-10 |
| `Session::render_selection(max_side)` | Engine API | Starts the export of the selection's nodes at one pixel per page unit, scaled down to `max_side`; gives a pending readback, or nothing when there is no renderer or nothing to draw |
| `{ kind: "render_selection"; maxSide; port }` → on `port`: `{ png? }` | Worker message | Outside `ToEngine`, taken by the worker's adapter as `attach_canvas` is, and answered on the `MessagePort` it carries, as the test hooks' `debug_capture` is; the PNG's bytes are transferred. Without a picture, `png` is absent |
| `EngineClient.renderSelection(maxSide)` | Client | `Promise<Uint8Array \| null>` |
| `JobHost` | Client | Runs `CheckAssets` in the job worker, which answers from the OPFS store |
| `edit.cut`, `edit.copy`, `edit.paste`, `edit.pasteInPlace`, `edit.pasteHere`, `help.shortcuts` | Registry commands | The first table of section 3 |
| `Shortcut.platform`, `Shortcut.native`, `shortcutsFor` | Web registry | FR-26, FR-35 |
| `canvas.context.selection`, `canvas.context.canvas` | `MenuSpec` | FR-48 |
| `layers.context` | `MenuSpec` | Extended by FR-44 |
| `ShortcutsDialog` | `apps/web/src/features/shortcuts` component | FR-39 – FR-42 |
| `Kbd` | `@chromavel/ui` component | One key combination as `kbd` elements with a spoken name (FR-41) |

Error codes introduced:

| Code | Severity | When |
| --- | --- | --- |
| `clipboard.unreadable` | Warning | `Paste`: the bytes are not a fragment, or its document is rejected by the reader of SPEC-ENG-004; the reader's own code and path are in the error's debug detail |
| `clipboard.too_new` | Warning | `Paste`: the envelope version or the format version is greater than the engine's; both versions are parameters |
| `clipboard.too_large` | Warning | `SerializeSelection` or `Paste`: the fragment exceeds 16 MiB |
| `clipboard.empty` | Info | `Paste`: a fragment without roots, or text that is empty or only white space |
| `clipboard.assets_missing` | Warning | `Paste`: as an error, every node was left out because its image file is not in the store; as a notice, `count` image nodes were left out |

Existing codes used: `selection.empty` (info), `session.read_only`, `session.no_document`, `session.deferred_command`, `text.too_long`, and for images the `asset.*` codes of SPEC-EDT-004 FR-24. Each new code has a catalog message: "The copied content could not be read.", "The copied content comes from a newer version of Chromavel.", "The selection is too large to copy.", "Nothing to paste.", and "The copied images are not in this browser, so nothing was pasted."

## 8. UI requirements

The visual system is [apps/web/DESIGN.md](../../../apps/web/DESIGN.md); this section says what the controls are and how they behave.

- **Edit menu.** FR-34. Each item shows its shortcut (FR-37). "Paste" shows `Mod`+`V` although the browser, not the editor, delivers it.
- **Copy and cut.** No visible change but the cut's deletion. The live region announces the result (FR-22, FR-23) through the action announcement of SPEC-EDT-005 FR-33, debounced with the selection's. A copy that stays inside the tab is a toast (FR-25).
- **Paste.** The pasted elements are selected, so their outlines and the properties panel show them. The live region announces the paste (FR-29). While the engine waits for the asset check nothing is shown; pasting image files shows "Placing images…" as SPEC-EDT-004 FR-25 has it. Messages are toasts: nothing to paste, images left out, the hint to press the shortcut, and rejected commands with their `error.<code>` message.
- **Permission.** The first paste from a menu may make the browser ask whether the page may read the clipboard (Chromium), or show its own "Paste" button to confirm (Firefox, for content from other pages). The editor shows nothing of its own before that. When the user refuses, FR-28's fallback applies; the refusal is not asked about again by the editor, and `Mod`+`V` keeps working.
- **Shortcuts.** The second table of section 3. Shortcuts the browser also uses, verified in Chromium and Firefox on Linux (T-22), and what happens to the browser's action while the editor handles the key:

  | Shortcut | The browser's own action | In the editor |
  | --- | --- | --- |
  | `Mod`+`D` | Bookmark the page | Prevented: duplicates |
  | `Mod`+`G`, `Mod`+`Shift`+`G` | Find next, previous | Prevented: group, ungroup |
  | `Mod`+`Shift`+`V` | Paste as plain text | Prevented: paste in place |
  | `Mod`+`O` | Open a file | Prevented: "Open file…" (SPEC-EDT-009 T-26, T-29) |
  | `Mod`+`S` | Save the page | Prevented: "Save to file…" (SPEC-EDT-009 T-26, T-29) |
  | `Mod`+`=`, `+`, `-`, `0` | Page zoom | Prevented: canvas zoom |
  | `Mod`+`Shift`+`K` | Firefox: web console | Prevented: place image |
  | `Mod`+`[`, `Mod`+`]` | Apple platforms: back, forward | Prevented where the browser allows |
  | `Mod`+`Shift`+`[`, `]`; `Mod`+`Shift`+`H`, `L` | Apple platforms: switch tabs; home, and others | May stay with the browser (KL-08); the commands are in the menus |
  | `Alt`+letter | Menus, the address bar | Prevented (SPEC-EDT-007 section 8) |
  | `Mod`+`/` | None known | |
  | F6 | The address bar | Prevented by the region navigation (SPEC-EDT-010) |
  | `Mod`+`N`, `T`, `W`, `Mod`+digits | New window, tab, close, switch tabs | Reserved by the browser; not used |

  The browser keeps its own action wherever the editor does not handle the key: in text fields, in dialogs, and for a disabled command.
- **Reference dialog.** Help › "Keyboard shortcuts" (`Mod`+`/`, or `?`). A modal `Dialog` of `packages/ui`, as wide as its content up to the design system's dialog width, with a scrolling body and a "Close" button. One section per group of FR-40, each a heading and a two-column table: the action's title, and its shortcuts, each a `Kbd`, several separated by "or". On Apple platforms the keys are shown as symbols (⌘, ⇧, ⌥) with their names for assistive technology; elsewhere as words joined by "+". The dialog has no search field and nothing to edit.
- **Canvas context menu.** FR-45 – FR-48. It opens at the pointer, or for the keyboard at the selection, and is placed by the popover so that it stays inside the window. It is named "Selection" or "Canvas" for assistive technology. The browser's own menu does not appear on the canvas. Closing returns focus to the canvas.
- **Layers context menu.** As SPEC-EDT-005 section 8, with the four clipboard items first (FR-44).
- **States.** No document, or the engine starting or failed: the commands are disabled and the canvas has no menu. Read-only: "Copy", "Select all" and the zoom items are enabled, the others disabled. Empty selection: "Cut" and "Copy" are disabled.
- **Keyboard.** Every command by its shortcut or the Edit and Help menus; the context menus by `Shift`+`F10` or the context-menu key (FR-45, FR-49); the dialog by FR-41.
- **Localization.** TR-12. The words for keys ("Ctrl", "Shift", "Alt", "Delete", "Backspace", "Space", "Enter", "Escape", "Tab", "Page Up", "Page Down", the arrow keys) are catalog messages; letters and digits are shown as they are. The fragment's plain text is the user's own content and is not translated.
- **Touch and pen.** A long press that the browser reports as `contextmenu` opens the menu like a secondary click. Tablets are not a supported device yet ([KL-15](../../tasks/known-limitations.md)).

## 9. Edge cases

| Case | Expected behavior |
| --- | --- |
| Copy or cut with an empty selection, or no document | The commands are disabled; `SerializeSelection` answers `selection.empty` or `session.no_document` |
| Copy in a read-only session | Works; cut and paste are disabled, and `Paste` answers `session.read_only` |
| Copy, then paste in the same document | Each root in its own parent, 16 units right of and below its original; the next paste 16 further (FR-14) |
| Cut, then paste | Exactly where it was; the next paste 16 further |
| Copy, delete the original, paste | Where the original was: no node with a root's ID exists |
| Copy, undo something, paste | The fragment is what was copied; the offset counts whether the originals exist now |
| Paste, undo, paste | The count is not reduced by undo (FR-20): the second paste is offset one step further |
| The original position is scrolled out of view | Pasted at the center of the canvas instead (FR-15) |
| Paste into another document, or after `NewDocument` or `LoadDocument` | No home: the fragment's bounds centered at the center of the canvas, in the artboard there or on the page (FR-15) |
| The source parent was deleted, locked or hidden | No home for that root, so every root follows FR-15 (`Auto`) or goes to the target at its own position (`InPlace`) |
| Roots copied from different parents | Each returns to its own home; without homes, all go to one target and keep their relative positions |
| A root that is an artboard | Pasted onto the page, never into a node; the document then has one artboard more, as after `Duplicate` |
| A node copied from inside a rotated or scaled group | Its page transform is kept: it looks the same wherever it is pasted |
| Locked or hidden nodes in the selection | Copied with their flags; the pasted copies are locked or hidden as the originals are, and are selected. Cut deletes them as `DeleteNodes` does |
| Paste in place, repeated | The copies lie exactly on each other; each is its own history step |
| Paste in place with the position outside every artboard | Onto the page at that position |
| A fragment with image nodes, pasted in the same browser | The asset entries are added and the images draw from the shared store |
| A fragment with image nodes, pasted in another browser or profile, or after the store was cleared | The image nodes are left out with a message; when nothing remains, the next representation on the clipboard is tried, which is the picture, placed as an image (FR-11, FR-27) |
| An asset already in the document's table | Not asked about and not added again |
| The `CheckAssets` job fails | Every asked asset counts as missing |
| A fragment from a newer build | `clipboard.too_new`; the next representation is tried (FR-27) |
| A fragment from an older build | Migrated and pasted |
| A fragment with unknown kinds or unknown members | Pasted and preserved, as a document is loaded |
| A damaged carrier: cut short, not base64url, not JSON, a document that fails validation | `clipboard.unreadable`; the next representation is tried; nothing changes |
| A fragment of more than 16 MiB | Not written (`clipboard.too_large`, a toast); the clipboard keeps what it had. Not read either |
| Text nodes whose font is not registered in the pasting session | Pasted with their family name; drawn with the fallback as a loaded document is (`font.unavailable`) |
| The selection changes between the press and the engine's answer | The fragment is the selection the engine had; cut deletes exactly the roots the engine named (FR-23) |
| A drag in progress when "Copy" is pressed | The fragment holds the nodes as previewed; the drag goes on (FR-7) |
| A drag in progress when "Paste" arrives | The interaction is committed first as its own history step (FR-20) |
| The browser has no asynchronous clipboard, or the page is not in a secure context | Copy and cut fill the internal clipboard with a message; `Mod`+`V` reads the event; a menu's paste uses the internal clipboard |
| The browser rejects the write because the picture is not accepted | Written again without the picture (FR-24) |
| The picture takes longer than 1,000 ms, the canvas is not attached, the graphics device is lost | Copied without the picture |
| A selection of only hidden nodes | Copied; no picture, since nothing would be drawn |
| The user refuses the read permission | The internal clipboard's fragment, or the hint to press the shortcut (FR-28) |
| Copy in Chromavel, then copy text elsewhere, then paste by `Mod`+`V` | The text: the event's data is what the system clipboard holds |
| The same, but paste from the menu with the read refused | The internal clipboard's fragment, which is older than the system clipboard's content ([KL-41](../../tasks/known-limitations.md#kl-41--paste-from-a-menu-may-need-the-browsers-permission)) |
| An image copied in another application | Image files on the clipboard: placed as SPEC-EDT-004 FR-22 |
| Content with both an image and text (cells copied from some spreadsheets) | The image is placed: files come before text (FR-27, KL-42) |
| HTML or styled text from a web page or a word processor | Its `text/plain` becomes a text node; the HTML is not interpreted (FR-21) |
| SVG markup copied as text | A text node holding the markup; SVG is never inserted into the page |
| Plain text of several lines, with `\r\n`, with a final line break | One text node; line breaks normalized; the final one removed |
| Plain text of 2 MB | `text.too_long`; nothing changes |
| Text that is only white space, or an empty clipboard | "Nothing to paste." |
| Files that are not images (a PDF) | Ignored; a following `text/plain` is used; otherwise "Nothing to paste." |
| `Mod`+`V` with focus in a field of the properties panel, in the rename field, or while a text is edited | The field's or the proxy's own paste; the editor does nothing (FR-26) |
| "Paste" from the Edit menu while a text is edited | The clipboard's text is inserted at the caret (FR-30) |
| A modal dialog or a menu is open | Shortcuts and the `paste` event are not handled (SPEC-EDT-010 FR-19) |
| Secondary press on an unselected node | It becomes the selection; the "Selection" menu opens |
| Secondary press on one node of a multiple selection | The selection stays; the menu acts on all of it |
| Secondary press on a locked or hidden node, or on empty canvas | Nothing is hit: the selection is cleared and the "Canvas" menu opens |
| Secondary press on the artboard's background | As the select tool's click there (SPEC-EDT-002): nothing is selected by it, so the "Canvas" menu opens |
| Secondary press during a drag with the primary button, or while a text is edited | No menu (FR-45) |
| `Shift`+`F10` with an empty selection | The "Canvas" menu at the center of the canvas |
| The selection is outside the visible canvas when the menu is opened from the keyboard | The menu opens at the nearest point inside the canvas |
| The engine's answer to `GetContextTarget` arrives after another press | The later request wins; an answer to an earlier one is dropped |
| A remote transaction deletes a selected node while a menu is open | The items' states follow the view models; a command the engine then rejects is reported as a toast |
| A keyboard layout other than QWERTY | `Mod`+letter shortcuts follow the layout's letters (FR-38); shortcuts matched by `code` are the keys in the QWERTY positions, and menus and the dialog show the QWERTY letters |
| A shortcut the browser or the operating system keeps | The command is in a menu; the conflict is recorded in KL-08 |
| The reference dialog on the start screen | Lists that screen's commands; no canvas keys (FR-42) |
| 500 or 5,000 nodes copied | One query; TR-1 for 500. The picture is scaled to at most 4,096 pixels |

## 10. Testing scenarios

Envelope tests are in `crates/chromavel-io/src/clipboard/tests.rs`; engine tests in `crates/chromavel-engine/src/session/clipboard/tests.rs` unless stated otherwise. Web unit and component tests run with a mock engine client and a mock clipboard, as SPEC-EDT-005's and SPEC-EDT-007's do. End-to-end tests run against the real engine in Chromium and Firefox on Linux, and in WebKit when CI returns: `apps/web/e2e/clipboard.spec.ts`, `apps/web/e2e/shortcuts.spec.ts` and `apps/web/e2e/context-menu.spec.ts`. In Chromium they use the real clipboard with `clipboard-read` and `clipboard-write` granted by Playwright's `grantPermissions`; in Firefox they copy by the shortcut and paste by `Mod`+`V`, which delivers the browser's own `paste` event, and exercise the menu's paste through the internal clipboard.

| ID | Level | Scenario | Covers |
| --- | --- | --- | --- |
| T-1 | Unit (Rust, `chromavel-io`) | The envelope: a fragment written and read back is identical (nodes of every kind, extensions, unknown kinds and members, asset entries); stable key order; an envelope version or a format version above the supported one gives `TooNew` with both versions; unknown envelope members are ignored; more than 16 MiB is refused before parsing; missing members, wrong types, a `source.parents` of the wrong length and a `document` that fails validation give `Unreadable`; a fragment of format version 0 written by the test's migration fixture is migrated | FR-2, FR-9, TR-3, TR-5 |
| T-2 | Session | `SerializeSelection`: roots in document order with page transforms (a node in a rotated, scaled group; a node on an artboard; a top-level node); descendants unchanged; flags, names and IDs kept; exactly the referenced asset entries; `source` with each root's parent; `ids` and `text` (text contents in order; names when there is no text); `selection.empty`, `session.no_document`; allowed read-only; nothing recorded in the history and no view-model patch; `clipboard.too_large` with a lowered limit; during an active interaction the previewed state is serialized and the interaction continues | FR-1 – FR-7 |
| T-3 | Session | `Paste` of a fragment, `Auto`, same document: new IDs for every node, none equal to a fragment ID; each root in its home, offset 16, then 32; after a cut (`DeleteNodes`), at the original place, then 16; the originals deleted by hand; undo does not reduce the count; another fragment resets it; order by SPEC-EDT-004 FR-3; one history step labeled `command.paste` with the count; undo removes nodes and added asset entries, redo restores them with the same IDs; the pasted roots are the selection; the tool and the viewport are unchanged | FR-8, FR-10, FR-13, FR-14, FR-18, FR-20 |
| T-4 | Session | `Paste`, `Auto`, without a home: into a second session's document (a different document ID); with the source parent deleted, locked, hidden; with one root homeless among several; the bounds centered at the canvas's center in the artboard under it, or on the page; without a canvas size, at the first artboard's center; relative positions kept; the offset by the count; an artboard root goes to the page; a home position entirely outside the visible canvas falls back to the center | FR-13, FR-15 |
| T-5 | Session | `InPlace` and `At`: exact page positions, with and without homes, repeated without offset; into the artboard under each root's center; `At` centers the bounds at the page point of the canvas point, taken when the command is submitted, in the target there | FR-12, FR-16, FR-17 |
| T-6 | Session (with `LocalHost`) | Assets and two documents: session A imports an image and copies it with a shape; session B, on the same store, pastes: the asset entry is added, the image node exists and its decode is requested; undo removes the entry. With separate stores: the image is left out, the shape is pasted, the notice `clipboard.assets_missing` has `count` 1; a fragment of only images fails with `clipboard.assets_missing` and changes nothing; an asset already in the table asks the host nothing; a failed job counts as missing; a group emptied by leaving out its images is left out. `Session::dispatch` refuses `Paste` with `session.deferred_command` | FR-4, FR-11; criterion 1 |
| T-7 | Session | `Paste` of text: one auto-width text node with the text tool's style and the last-used style when one is remembered; line breaks normalized, the final one removed; centered at the placement's point in the target; named "Text" with its number; not edited; `clipboard.empty` for empty and white-space text; `text.too_long`; read-only and no document; an active interaction is committed first | FR-19, FR-20 |
| T-8 | Property (Rust) | On random documents (nested groups, rotations, scales, artboards, images, texts, locked and hidden nodes) and random selections: copy, then paste in place into the same document: for every root, the pasted subtree equals the original in every property except IDs and parents, and its page transform is the original's within 1e-9; no ID of the document is reused; the document validates; undo restores the document exactly. Copy, then paste `Auto` into an empty second document: the same, with positions relative to each other within 1e-9. 256 cases | FR-1 – FR-3, FR-8, FR-10, FR-12, TR-6; "round trips including across documents" |
| T-9 | Fuzz (Rust, release) | `Paste` with arbitrary bytes, with mutated valid fragments and with arbitrary text never panics, never changes the document on failure, and answers only with the codes of section 7; `GetContextTarget` with arbitrary points, finite or not, never panics. 20,000 cases, in `crates/chromavel-engine/tests/fuzz.rs`, run by `just test-rust` | FR-9, TR-3 |
| T-10 | Determinism | The shared command script gains steps that copy and paste (`Auto`, `InPlace`) a selection with a rotated node in a group: the same view models natively and in WebAssembly (`tests/script.json`, replayed by `tests/script.rs` and `chromavel-wasm`). The wire format of `SerializeSelection`, `Paste`, `GetContextTarget`, `CheckAssets` and their answers, and an unknown placement rejected, in `protocol/tests.rs`; the generated TypeScript is current | TR-6, TR-7 |
| T-11 | Performance (Rust, release) | In `tests/input_perf.rs`, run by `just test-rust`: `SerializeSelection` on 500 selected nodes (shapes, texts, images, groups), mean time at most 20 ms; `Paste` of that fragment into the same document, mean time with its view-model update at most 30 ms | TR-1, TR-2 |
| T-12 | Session | `GetContextTarget`: a point on an unselected node gives that node; on a selected node, and on a child of a selected group, no change; on a locked node, a hidden node, empty canvas and the artboard's background, an empty selection; the scope rules of the select tool (a node inside a group gives the group; inside an entered group, the node); without `canvas`, no change and the anchor at the center of the selection's box, clamped into the canvas, or the canvas's center; the anchor of a pointer request is the point; no document; nothing changes in the session | FR-46 |
| T-13 | Golden (engine, GPU) | `ExportArea::Nodes` and `Session::render_selection`: two shapes and a text on an artboard with a background, one of them rotated: the picture holds the three nodes on a transparent background, without the artboard's background and without unselected nodes, at the size of their visual bounds; a hidden node is absent; a selection wider than `max_side` is scaled to it; nothing to draw gives no picture. Run by `just test-golden`, reference in `tests/golden/` | FR-24, TR-10 |
| T-14 | Unit (web) | The carrier: `toCarrier` then `fromCarrier` gives the same bytes for sizes from 0 to 1 MiB and for bytes of every value; the text is escaped; `fromCarrier` finds the attribute in HTML as browsers return it (wrapped in `html` and `body`, with fragment comments, with other attributes, with single quotes); HTML without the attribute, with a malformed value and with a value over the limit gives null; no DOM parser is used (the module imports none and the test runs without a document) | FR-21, TR-3, TR-4 |
| T-15 | Unit (web) | Copy and cut with a mock clipboard: one `write` with `text/html`, `text/plain` and, when supported and a picture arrives, `image/png`; the write is started before the engine answers; the internal clipboard is filled; a rejected write with a picture is repeated without it; a picture later than 1,000 ms is given up; a missing API and a rejected write leave the internal clipboard filled and show the message; cut sends `DeleteNodes` with the answered IDs after the picture, and nothing when the query fails; the announcements | FR-22 – FR-25 |
| T-16 | Unit (web) | Paste: from a `paste` event, the order fragment, image files, text; the fallback to the next representation on `clipboard.assets_missing`, `clipboard.unreadable` and `clipboard.too_new`; the internal clipboard when nothing usable is present; "Nothing to paste."; ignored in text fields, dialogs and menus; `placeImages` still called for image files. From a command: `read` and the same order; a refused or missing read uses the internal clipboard, else the hint; `Auto`, `InPlace` and `At` with the context point; the `clipboard.assets_missing` notice as a message; while a text is edited, the text input of FR-30 | FR-26 – FR-31 |
| T-17 | Unit (web) | The commands and the map: every row of the shortcut map against the registry, on both platforms (`shortcutsFor`); Ctrl+Y only off Apple platforms; `edit.paste`'s shortcut is `native` and the shortcut handler does not prevent or run it; no two commands of a screen share a shortcut on a platform; every shortcut that types is suspended in text fields; enabled rules of FR-33, read-only included; the Edit and Help menus' content and order; every title, announcement and message exists in the catalog | FR-32 – FR-38, TR-12 |
| T-18 | Unit (web) | Every menu shows its shortcuts: for each `MenuSpec` of the application (the menu bar's menus, their submenus, the zoom menu, `layers.context`, `canvas.context.selection`, `canvas.context.canvas`), rendered on both platforms, every item whose command has a shortcut on the platform shows the formatted first shortcut, and every item whose command has none shows none | FR-37; criterion 3 |
| T-19 | Component | `ShortcutsDialog`: for every registry command with a shortcut on the platform there is exactly one row with its title and all its shortcuts, and for every canvas key one row; a command registered by the test appears without a change to the dialog; groups and their order; a command without a shortcut is absent; on a screen of scope `app`, no editor commands and no canvas keys; keys are `kbd` elements with spoken names; focus moves in and returns; `Escape` and "Close"; axe | FR-39 – FR-42; criterion 3 |
| T-20 | Component | The canvas's context menu with a mock client: a secondary press sends `GetContextTarget` with the canvas point, then `Select` when the answer has `select`, then opens the menu at the anchor; the "Selection" and "Canvas" menus' items and order; disabled states from the registry; "Paste here" pastes at the context point; no menu during a pointer gesture or while a text is edited; an answer to an earlier request is dropped; closing returns focus to the canvas and clears the context point. The layers panel's menu begins with the four clipboard items | FR-43 – FR-48, FR-50 |
| T-21 | End-to-end (`clipboard.spec.ts`) | Copy and paste in one design: two rectangles and a text copied by `Mod`+`C`, pasted by `Mod`+`V`: `GetNodeProps` gives copies 16 units off with new IDs, the canvas capture changed, one undo removes them; cut and paste at the same place; paste in place; "Paste" from the Edit menu (Chromium: the real clipboard; Firefox: the internal clipboard); the system clipboard holds `text/html` with the carrier, `text/plain` and, in Chromium, `image/png` whose pixels are not all transparent. **Two designs:** a second page of the same browser context opens a new design; the copy made in the first, an image with a shape, is pasted there by `Mod`+`V`: the nodes exist, the image draws (frame capture), and `GetNodeProps` gives its asset | FR-8, FR-14, FR-16, FR-22 – FR-28; criteria 1, 5 |
| T-22 | End-to-end (`clipboard.spec.ts`) | From other applications: a PNG written to the clipboard by the test and pasted by `Mod`+`V` creates an image node; plain text creates a text node with that content; HTML with a `script` element and text creates a text node and runs nothing (no dialog, no console message, no element added to the page); an empty clipboard shows "Nothing to paste."; a carrier with a damaged value shows the error toast and changes nothing; with focus in a number field and while a text is edited, the paste goes to the field. A 500-node selection: the time from "Copy" to the representations being ready over 10 runs, and the long tasks, as TR-1 (Chromium) | FR-19, FR-21, FR-26, FR-27, FR-31, TR-1; criterion 2 |
| T-23 | End-to-end (`shortcuts.spec.ts`) | Every shortcut of the map that runs an engine command, with focus on the canvas, has its effect and the browser does nothing of its own (focus is still on the canvas, no browser interface took the key), in Chromium and Firefox; `Alt`+`L` and `Alt`+`P` toggle the panels; `Mod`+`/` and `?` open the dialog; with an emulated Apple platform (the test sets the platform the application reads) Cmd runs the commands, Ctrl does not, and menus show symbols. In the running application, every item of every menu of the menu bar that has a shortcut shows it, and every shortcut shown in a menu is found in the reference dialog with the same text | FR-35 – FR-39; criterion 3 |
| T-24 | End-to-end, keyboard only, and accessibility (`context-menu.spec.ts`) | Without a pointer: select a rectangle with `Tab`, open the menu with `Shift`+`F10`, move with the arrow keys, `Home`, `End` and a first letter, open the "Align and distribute" submenu with the right arrow and leave it with the left, run "Duplicate" with `Enter`, hear "Duplicated layer", and find focus on the canvas; `Escape` closes without a command; the same in the layers panel, including "Copy" and "Paste". With a pointer: secondary click on an unselected rectangle selects it and opens "Selection"; on the empty canvas clears the selection and opens "Canvas"; "Paste here" pastes centered at the click. The reference dialog opened, read and closed by keyboard. axe in light and dark with each menu and the dialog open (Chromium; Firefox as TD-28 allows); names and roles; forced colors; the pseudo-locale test of SPEC-EDT-010 with a context menu and the dialog open | FR-41, FR-43 – FR-50, TR-11, TR-12, US-11; criterion 4 |

## 11. Acceptance criteria

- [x] Copy and paste between two open projects carries nodes and their assets. Until M3.11 gives the application projects, one tab holds one design, so this is verified in two ways: headless, between two engine sessions with different documents on one asset store (T-6, T-8); and in the browser, between two tabs of one browser context, each with its own new design, through the real system clipboard (T-21). *Verified headless (T-6, T-8) and in Chromium (T-21); Firefox gives a test no way to carry the system clipboard between pages, so its part is the internal clipboard within a tab.*
- [x] Pasting an image from another application creates an image node (T-16, T-22). *In the browser verified in Chromium, the only browser that lets a test write the system clipboard; the unit tests (T-16) cover the paste path for every browser.*
- [x] Every command in menus shows its shortcut, and every shortcut appears in the reference dialog: every item of every menu and context menu whose command has a shortcut shows it, and the dialog lists every registry shortcut and every canvas key (T-18, T-19, T-23).
- [x] Context menus are operable by keyboard: the canvas's and the layers panel's open from the keyboard, are moved through and run by keys alone, submenus included, and return focus (T-20, T-24).
- [x] Cut, copy, paste and paste in place work in one design with the placement of FR-14 – FR-16, each paste is one undo step, and pasted nodes have new IDs (T-3 – T-5, T-8, T-21).
- [x] Plain text from another application becomes a text node, and pasted HTML is never interpreted (T-7, T-14, T-22).
- [x] The system clipboard holds the fragment, plain text and, where the browser allows it, a PNG picture of the selection (T-13, T-15, T-21).
- [x] Copying 500 nodes takes under 100 ms: TR-1's native bound holds, and the browser time is held on a developer machine (T-11, T-22). *Chromium on the development machine: 9.3 ms at the median of 10 runs from the key to the carrier and its plain text, no main-thread task over 50 ms.*
- [x] No pasted content makes the engine panic or changes the document when it fails (T-1, T-9).
- [x] The shortcut map of section 3 is the registry's, on both platforms, without two commands on one shortcut (T-17, T-23).
- [x] The interface contains no serialization, placement or hit testing: fragments are opaque bytes to it (T-14; TR-4 checked by reading `features/clipboard` and `editor`).
- [ ] The commands run in Chromium, Firefox and WebKit (T-21 – T-24; WebKit when CI returns, T-0215). *Verified in Chromium and Firefox; WebKit cannot be launched on the development machine (Playwright's system libraries are missing) and runs again with CI (T-0215).*

## 12. Dependencies

| Kind | Item |
| --- | --- |
| Requires | [SPEC-ENG-004](../engine/project-file-format.md) (the `document.json` encoding, migrations, limits; M2.8), [SPEC-ENG-003](../engine/engine-bridge.md) (commands, queries, submitted commands, host requests; M2.3), [SPEC-ENG-002](../engine/operations-and-history.md) (`AddAsset`, `InsertSubtree`, history), [SPEC-AST-001](../assets/local-asset-store.md) (asset entries, the shared store, jobs; M2.5), [SPEC-RND-001](../rendering/compositor.md) (export mode; M2.4), [SPEC-EDT-002](selection-and-transform.md) (selection rules, the select tool's click; M3.3), [SPEC-EDT-003](tool-system.md) (the secondary button; M3.2), [SPEC-EDT-004](creation-tools.md) (the target, order and placement of new nodes, pasting image files; M3.5), [SPEC-TYP-002](../typography/text-editing.md) (the proxy's clipboard; M3.6), [SPEC-EDT-005](layers-panel.md) (Duplicate, Delete, `ContextMenu`, the layers menu, the action announcement; M3.7), [SPEC-EDT-006](properties-panel.md) (last-used text style; M3.8), [SPEC-EDT-007](alignment-and-distribution.md) (`arrange::bounds`, the Align submenu; M3.9), [SPEC-EDT-010](application-shell.md) (command registry, menus, dialogs, catalog; M1.5) |
| Requires (tasks) | [T-0146](../../tasks/backlog.md) (the `edit.undo` and `edit.redo` commands) before the shortcut map is complete (step 8) |
| Requires (decisions) | None open |
| Third-party libraries | None new: `react-aria-components` (`Menu`, `Dialog`), the `image` crate's PNG encoder (already in `chromavel-engine`), `serde_json` |
| Enables | M3.11 (copy between projects through the same fragment), M3.12 and M7.1 (`ExportArea::Nodes` for exporting a selection), M3.13 (the command palette lists the registry with these shortcuts), shortcut customization (v0.3) on `shortcutsFor`, J1 |

## 13. Implementation checklist

Tasks in the [backlog](../../tasks/backlog.md): this specification is T-0064; T-0079 is split into T-0225 (steps 1 – 4, the engine), T-0226 (steps 5 – 7, the clipboard in the browser), T-0227 (steps 8 – 9, the shortcut map and the reference dialog), T-0228 (steps 10 – 11, the context menus) and T-0229 (steps 12 – 13, the browser tests and closing).

- [x] 1. `chromavel_io::clipboard`: the envelope, its versions and limit (T-1). The wire types `SerializeSelection`, `Paste`, `PasteContent`, `PastePlacement`, `GetContextTarget`, their answers, `Job::CheckAssets` and `HostReply::AssetsChecked`, the five error codes, the generated types (the wire format of T-10).
- [x] 2. `session::clipboard`: `copy` and the `SerializeSelection` query (T-2); `Paste` of a fragment with new IDs, the home rule, the three placements, the order and the paste count (T-3 – T-5, T-8).
- [x] 3. Assets on paste: the `CheckAssets` job natively (`LocalHost`) and in the job worker with `JobHost`, the submitted `Paste`, the notice (T-6); `Paste` of text (T-7); the fuzz test, the shared script's steps and the performance tests (T-9 – T-11).
- [x] 4. `GetContextTarget` (T-12); `ExportArea::Nodes`, `Session::render_selection`, the worker message and `EngineClient.renderSelection` (T-13); SPEC-ENG-003's, SPEC-AST-001's and SPEC-RND-001's tables and [rust-engine-architecture.md](../../architecture/rust-engine-architecture.md) updated for what was built.
- [x] 5. `features/clipboard`: the carrier (T-14); the system clipboard's write with promise values, the picture, the retry and the internal clipboard; "Copy" and "Cut" (T-15).
- [x] 6. Paste: the `paste` listener moved from `editor/place-images.ts`, the order of representations and its fallbacks, the read for commands, the placements, the messages, the text-editing case (T-16).
- [x] 7. `commands/clipboard-commands.ts`: the commands with `Shortcut.native`, their enabled rules, the Edit menu's order, the announcements and catalog messages (the clipboard part of T-17).
- [x] 8. `Shortcut.platform` and `shortcutsFor` in the handler, the menus and the tooltips; the new shortcuts of the map (`Alt`+`L`, `Alt`+`P`, Ctrl+Y for the redo of T-0146, `help.shortcuts`); the map's test and the menus' test (T-17, T-18).
- [x] 9. `Kbd` in `packages/ui`, shown in `/dev/components`; `features/shortcuts`: the canvas keys and `ShortcutsDialog`, mounted in the shell; the Help menu (T-19).
- [x] 10. The canvas's context menu: the `contextmenu` handling in the canvas host, `GetContextTarget`, `Select`, the two `MenuSpec`s, the context point and `edit.pasteHere` (T-20).
- [x] 11. The layers panel's menu extended (FR-44); SPEC-EDT-005's and SPEC-EDT-003's texts updated for what was built (T-20).
- [x] 12. `apps/web/e2e/clipboard.spec.ts`, `shortcuts.spec.ts` and `context-menu.spec.ts` (T-21 – T-24), with the pseudo-locale test extended.
- [x] 13. Verify the acceptance criteria; update this specification's status, the milestone, the feature inventory, the limitations (KL-08 with what T-23 finds, KL-40 – KL-43), `CLAUDE.md` and the command table (`just test-e2e` gains the three files; `just test-rust` gains T-9 and T-11; `just test-golden` gains T-13).

## Open questions

All are resolved; none blocks implementation.

| # | Question | Needed by | Resolution |
| --- | --- | --- | --- |
| 1 | How does the fragment travel on the system clipboard, given that custom formats exist only in Chromium? | Step 5 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): in `text/html`, as the value of a `data-chromavel-fragment` attribute, base64url (FR-21). `text/plain` with a marker would show the payload in every other application; `web `-prefixed formats are Chromium's alone. An attribute is not removed by the sanitizing of HTML that browsers apply on asynchronous writes and reads, as it is neither script nor active markup; T-21 verifies the round trip in Chromium and Firefox through the real clipboard. Should a browser be found to drop it, that browser falls back to the internal clipboard and the finding is recorded as a limitation |
| 2 | The asynchronous Clipboard API, or the `copy`, `cut` and `paste` events? | Step 5 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): both, each where it is the robust one. Writing must be asynchronous, since the engine answers from a worker and an event's data must be set synchronously; it is started inside the user's action with promise values, the form browsers that require a gesture accept. Reading by `Mod`+`V` uses the `paste` event, which needs no permission anywhere; only menu pastes use the asynchronous read, with the internal clipboard as their fallback (FR-22, FR-26, FR-28) |
| 3 | Do asset bytes travel on the clipboard? | Step 3 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): no. The fragment carries the asset entries; the bytes are in the store the origin's designs share, which is what "between two open projects" needs. Between browsers, profiles or devices the image nodes are left out with a message, and the picture on the clipboard is pasted when nothing else remains. Recorded as KL-40. Embedding bytes would put megabytes of base64 on the clipboard at every copy |
| 4 | How is it verified that copy and paste work "between two open projects" before M3.11 exists? | Step 12 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): headless between two sessions with different documents on one store, and in the browser between two tabs with a new design each (acceptance criterion 1). M3.11 adds nothing to the mechanism: its projects are documents in tabs |
| 5 | Where do pasted nodes go, and what does "offset when pasted repeatedly" mean exactly? | Step 2 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): FR-13 – FR-15: back into their own parents in the same document, 16 units further for each paste and one step more while the originals exist, so a copy never hides its original and a cut returns to its place; at the center of the canvas in another document or when the place is out of view. The rule needs no knowledge of whether the fragment came from a cut, only of whether the originals exist, and one counter in the session |
| 6 | Does paste go into the selected container, as some tools do? | Step 2 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): no. The selection only decides the order within the parent (SPEC-EDT-004 FR-3). "Paste here" from the context menu puts content into the artboard under the pointer |
| 7 | Is cut one engine command? | Step 5 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): no; it is `SerializeSelection` followed by `DeleteNodes` with the IDs the query named (FR-23). Its history step is therefore labeled as a deletion ("Undo Delete"), which describes what undo brings back. A `Cut` command would have to hand bytes out of a command's answer for nothing gained |
| 8 | What comes first when the clipboard holds several representations? | Step 6 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): the fragment, then image files, then plain text (FR-27). Images before text keeps SPEC-EDT-004 FR-22 as it is built, and is right for screenshots and "Copy image", which carry no plain text; content that carries both is pasted as its image (KL-42) |
| 9 | Do the context menu's contents come from an engine query or from the web registry? | Step 10 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): the engine answers what is under the pointer and what the selection becomes (`GetContextTarget`); the items are registry `MenuSpec`s whose states come from the view models, as in the menu bar. This is the "context-menu query in the engine" of the milestone's deliverables. A query that returned command IDs would make the engine know the interface's registry and would duplicate the availability the `Selection` view model already reports |
| 10 | Does the context click's selection change happen in the query? | Step 10 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): no; queries change nothing (SPEC-ENG-003). The query answers the selection to make and the editor sends the existing `Select`. The rule itself stays in the engine |
| 11 | Which shortcuts do the commands without one get, as SPEC-EDT-010 open question 4 left to this specification? | Step 8 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): `Alt`+`L` and `Alt`+`P` for the panels, by `code`, in the `Alt`+letter family SPEC-EDT-007 verified; none for "New design" (the browser keeps `Mod`+`N`, and M3.11 gives projects their own screen), the theme, "Reset panels" and the 90° rotations, which stay in the menus; `Mod`+`/` and `?` for the reference. `Mod`+`Alt` combinations are not used: Ctrl+Alt is AltGr on Windows |
| 12 | How are platform variants expressed? | Step 8 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): `Mod` as today, plus an optional `platform` on a shortcut (FR-35). Only redo's Ctrl+Y needs it now. macOS and Windows cannot be run on the development machine: the Apple mapping is verified by emulating the platform the application reads (T-23), and conflicts with those systems' browsers are recorded in KL-08 as found later |
| 13 | What is "every shortcut" in the reference dialog, when some keys are handled by the engine's tools and are not commands? | Step 9 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): the registry's shortcuts, generated, and the canvas keys of the third table of section 3, a typed list with catalog messages (FR-39). The list restates keys other specifications define; a specification that adds a canvas key adds a row |
| 14 | Is the PNG picture built in this milestone, before the export of M3.12? | Step 4 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): yes, as the milestone's scope has it, on export mode with a new area for a set of nodes, which M3.12 can reuse. It is one checklist step and never a condition for copying (FR-24); if the readback cannot be held on a backend, the picture is left out there and the gap recorded as a limitation |
| 15 | Does the fragment need its own version? | Step 1 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): an envelope version, 1, for the envelope's own members, and the format version of SPEC-ENG-004 for the document inside, so that tabs running different builds exchange fragments through the file format's migrations (TR-5) |
| 16 | Do Cut, Copy and Paste in the Edit menu work while a text is edited? | Step 6 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): yes, on the text, through the proxy's input (FR-30). A context menu while editing is not built (KL-43) |
| 17 | Does the asynchronous write with promise values work in WebKit, which cannot be run here? | Step 12 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16) as far as it can be: the write is shaped as WebKit documents it must be, and the internal clipboard covers a refusal. It is verified when CI returns (T-0215); acceptance criterion 12 stays open until then |

## Change log

| Date | Change |
| --- | --- |
| 2026-12-20 | The shortcut map gains `help.commandPalette` (`Mod`+`K`) of SPEC-EDT-011 (T-0262) |
| 2026-12-20 | The shortcut map gains the six view-aid toggles of SPEC-EDT-011 (T-0261), and the canvas keys gain "`Mod` while dragging: move without snapping" and "Drag from a ruler: add a guide" (SPEC-EDT-011 FR-55) |
| 2026-12-20 | The shortcut map gains `view.showOriginal` on `\` of SPEC-IMG-001 (T-0253), a held command in no menu, suspended in text fields but not on a focused slider; the shortcuts dialog lists it in the View group |
| 2026-12-20 | The shortcut map gains `file.export` (`Mod`+`Shift`+`E`) of SPEC-EXP-001 (T-0243) |
| 2026-12-19 | Implemented (T-0229): steps 12 – 13; `clipboard.spec.ts` (T-21, T-22), `shortcuts.spec.ts` (T-23) and `context-menu.spec.ts` (T-24) pass in Chromium and Firefox, and the pseudo-locale test covers the canvas's menu and the dialog. Fixed while testing, under the maintainer's standing instruction of 2026-12-16: Firefox sends no `contextmenu` event for `Shift`+`F10`, so the canvas and the layers panel handle `Shift`+`F10` and the context-menu key themselves and ignore the keyboard `contextmenu` event Chromium sends right after (within 500 ms); the layers panel opens its menu once its `Select` has landed, so that the first item focused is the selection's; in forced colors the focused menu item's shortcut takes the item's `HighlightText`. The browser runner of the shared script (`script.spec.ts`) gained the script's `keep`, which T-0225 added for the fragment's bytes. Eleven acceptance criteria verified; WebKit waits for CI (T-0215) |
| 2026-12-19 | Steps 10 – 11 built (T-0228). Decided while building, under the maintainer's standing instruction of 2026-12-16: a `contextmenu` event whose `button` is not 2, or that comes from touch or pen, is treated as opened from the keyboard and asks `GetContextTarget` without a point; a gesture in progress is recognized by held buttons other than the secondary one or by the tool's readout; the text-input proxy keeps the browser's own menu (spelling and input methods); `CanvasHost` receives the editor's `CommandContext` to build the menus; `edit.pasteHere` has no shortcut and is disabled when no context point is set |
| 2026-12-19 | Steps 8 – 9 built (T-0227). Decided while building, under the maintainer's standing instruction of 2026-12-16: the canvas keys' `keys` are alternatives of parts pressed together (`Shortcut[][]`: "Space + drag" is one alternative of two parts), and gestures are named keys of the catalog (`key.Drag`, `key.Scroll`, `key.Pinch`); named keys (`Delete`, `Page Up`) are shown through `key.<name>` messages so that they are translated; `?` is shown as "Shift+?" ("⇧?"), the character the key types with Shift; a command whose ID begins with a part none of the groups of FR-40 names is listed under Help, so that no command is left out; `help.shortcuts` opens the dialog for the screen it ran on (`shortcutsOpen` holds that scope) |
| 2026-12-19 | T-0146 registered `edit.undo` and `edit.redo`, first in the Edit menu (FR-34); their menu titles name the step ("Undo Move layer") through a new optional `CommandSpec.title`. Ctrl+Y comes with `Shortcut.platform` in T-0227 |
| 2026-12-19 | Steps 5 – 7 built (T-0226). Decided while building, under the maintainer's standing instruction of 2026-12-16: a pasted `text/html` that has the carrier's attribute with a value that cannot be decoded is treated as a fragment failing with `clipboard.unreadable` (FR-27: the next representation is tried, and the failure is reported when none follows), so that a damaged carrier is reported rather than ignored (T-22); image files read by `navigator.clipboard.read` are named `image.<subtype>`, as browsers name pasted images; `Shortcut.native` is added now and `Shortcut.platform` with `shortcutsFor` in T-0227; the internal clipboard is the module `features/clipboard/system-clipboard.ts`, so that it outlives an editor screen within the tab |
| 2026-12-20 | The shortcut map gains `file.openFile` (`Mod`+`O`) and `file.saveToFile` (`Mod`+`S`), and `file.rename` and `file.home` without shortcuts, from SPEC-EDT-009 (M3.11, T-0238) |
| 2026-12-19 | Steps 1 – 4 built (T-0225). Changed while building, under the maintainer's standing instruction of 2026-12-16: `Paste` is handled by `Session::submit` rather than registered as `CommandKind::Paste`; the fragment ID is the session's ID with a copy counter, since `SerializeSelection` is a query and cannot draw from the ID generator; `ExportArea::Nodes` borrows its IDs (`ExportArea<'a>`); the picture's worker message is answered on a `MessagePort`; `Paste` can also fail with `op.invalid_value` when a placement leaves the coordinate range (found by T-9) |
| 2026-12-19 | Approved under the maintainer's standing instruction of 2026-12-16 |
| 2026-12-19 | Created (T-0064): the fragment as an envelope around `document.json`, carried in `text/html` beside plain text and a PNG picture; the query `SerializeSelection` and the submitted command `Paste { content, placement }` with new IDs, the home rule, 16-unit offsets, `InPlace` and `At`; asset entries in the fragment and the `CheckAssets` job, without asset bytes on the clipboard; asynchronous writes started in the user's action, `paste` events for `Mod`+`V`, the asynchronous read for menus, and the internal clipboard as fallback; images and plain text from other applications; `edit.cut`, `edit.copy`, `edit.paste`, `edit.pasteInPlace`, `edit.pasteHere` and `help.shortcuts`; the complete shortcut map with `Shortcut.platform` and `Shortcut.native`; the reference dialog generated from the registry with the canvas keys; the canvas's context menus from registry `MenuSpec`s with `GetContextTarget`, and the layers menu extended; `ExportArea::Nodes` for the picture; codes `clipboard.unreadable`, `clipboard.too_new`, `clipboard.too_large`, `clipboard.empty` and `clipboard.assets_missing`; 20 ms natively and 100 ms in Chromium for copying 500 nodes; KL-40 – KL-43 recorded; open questions 1 – 17 resolved; checklist mapped to T-0225 – T-0229 |
| 2026-12-20 | FR-38: on a focused slider, shortcuts with `Mod` and held commands run, so that `Mod`+`Z` undoes a run of key steps without leaving the slider; plain keys stay with it (SPEC-IMG-001 T-14, T-0254) |
