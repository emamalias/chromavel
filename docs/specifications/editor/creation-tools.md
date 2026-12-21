# SPEC-EDT-004 — Creation Tools

| | |
| --- | --- |
| **Status** | Implemented |
| **Milestone** | [M3.5](../../roadmap/phase-03-editor.md#m35--creation-tools-shapes-images-text-placement) |
| **Features** | VG-01, AS-01; the creation side of LY-01 – LY-03 |
| **Priority** | P0 |
| **Owner crates and packages** | `chromavel-engine` (`session::creation`, the creation tools in `session::tools`, `ImportImage` placement), `apps/web/src/editor` (tool rail, drop and paste in the canvas host, image picker, messages) |
| **Last updated** | 2026-12-19 |

## 1. Feature overview

The tools that add content to the canvas: rectangle, ellipse, line, polygon and star by dragging or clicking; text boxes by clicking (auto-width) or dragging (fixed width); and images from a file picker, by dropping files on the canvas, or by pasting. Each is a [SPEC-EDT-003](tool-system.md) tool or an existing command (`ImportImage`, [SPEC-AST-001](../assets/local-asset-store.md)): the engine decides where a new node goes and what it looks like, and the UI only forwards input and files. Creation is the first step of journey [J1](../../product/user-journeys.md#j1--first-design-from-a-blank-canvas).

Out of scope: typing into the placed text box ([SPEC-TYP-002](../typography/text-editing.md), M3.6, which edits a placed text box at once); changing the style of new nodes and remembering it per tool (the properties panel, SPEC-EDT-006, M3.8; until then new nodes use fixed defaults); paths and the pen tool (M5.2); pasting anything other than image files, and copying (SPEC-EDT-008, M3.10); the asset library panel (M6.4); snapping while drawing, which [SPEC-EDT-011](rulers-guides-snapping.md) FR-37 adds (M3.13).

## 2. User stories

- **US-1:** As a user, I drag on the canvas with a shape tool to draw a shape of that size, and hold `Shift` for a square or circle, or `Alt` to draw from the center.
- **US-2:** As a user, I click with a shape tool to place a shape of a default size.
- **US-3:** As a user, I click with the text tool for a text box that grows with its text, or drag for one that wraps at the width I drew.
- **US-4:** As a user, I drop photos on the canvas and they land where I dropped them, fitted inside the artboard, selected.
- **US-5:** As a user, I place images with a file picker or by pasting them.
- **US-6:** As a keyboard-only user, I choose a creation tool by its shortcut and place a node at the center of what I see with `Enter`.
- **US-7:** As a user, after I create something it is selected and I am back in the select tool, unless I asked to keep the tool.
- **US-8:** As a user, a file the editor cannot place tells me why.

## 3. Functional requirements

Positions are canvas CSS pixels unless stated otherwise; sizes of nodes are page units. A *creation tool* is one of the six tools of FR-1.

### Tools and the common rules

| ID | Requirement |
| --- | --- |
| FR-1 | The engine must register six creation tools after the select and hand tools, in this order: rectangle (`chromavel.tool.rectangle`), ellipse (`chromavel.tool.ellipse`), line (`chromavel.tool.line`), polygon (`chromavel.tool.polygon`), star (`chromavel.tool.star`) and text (`chromavel.tool.text`). From M3.14 a seventh follows them, the artboard tool (`chromavel.tool.artboard`), whose nodes are always children of the page ([SPEC-EDT-012](artboards-and-pages.md) FR-17 – FR-19). |
| FR-2 | **Target.** A new node's parent must be the frontmost visible, unlocked artboard of the shown page whose rectangle contains the page point where the creation happens (the press of a drag, the click, the drop, the center of FR-8), or the page when there is none. Locked and hidden artboards are not targets. |
| FR-3 | **Order.** The new node must be inserted directly above the frontmost selected node that is a child of the target parent, or at the top of the target parent when no selected node is its child. |
| FR-4 | **Placement.** The node's box must appear on the page as drawn: its local transform is the target's page transform inverted, composed with the page-space placement, so that drawing into a rotated artboard gives a node rotated within it and upright on the page. |
| FR-5 | **One step.** Each creation (a drag, a click, `Enter`, one placed image) must be one history entry with the label `command.insert_node` (`command.import_image` for images). During a drag the node is previewed in the tool's interaction; Escape or a cancelled pointer removes it and records nothing. |
| FR-6 | **After creation** the new node must be the only selected node, and the active tool must return to the first registered tool (select), unless the tool lock is on (FR-7). Undo restores the selection before the creation. |
| FR-7 | **Tool lock.** The session must keep a tool lock flag, editor state, off at session start, set by `SetToolLock` and reported in the `Tool` view model. While it is on, creation tools stay active after creating. |
| FR-8 | **Keyboard placement.** With a creation tool active, focus on the canvas and no gesture in progress, `Enter` must create the tool's node at its default size (FR-14, FR-17), centered at the center of the canvas, with FR-2 – FR-6 applied at that point. |
| FR-9 | `Escape` with a creation tool active and no gesture in progress must activate the select tool; the selection is unchanged. |
| FR-10 | Creation tools must do nothing in a read-only session and with no document. |
| FR-11 | Creation tools must ignore existing nodes under the pointer: pressing on a node draws a new node and does not select or move it. Hovering shows no outline. |
| FR-12 | The cursor of the shape tools must be `crosshair` and the text tool's `text`. During a drag the tool must report a readout (SPEC-EDT-002 FR-31): the box's width and height (`size`); for the line, its length and angle (`length`). |

### Shapes

| ID | Requirement |
| --- | --- |
| FR-13 | **Drag.** A drag with a shape tool other than the line must draw the box between the press and the pointer, in page space, axis-aligned on the page. `Shift` makes it a square of the larger side, in the direction of the pointer; `Alt` makes the press the box's center; both combine, and both can change during the drag. Each side is at least 1 page unit. |
| FR-14 | **Click.** A click (press and release within the drag threshold) with a shape tool other than the line must create the shape at its default size, 100 × 100 page units, centered at the click. |
| FR-15 | **Line.** A drag with the line tool must draw a line from the press to the pointer (`Alt`: from the point opposite the pointer through the press, which becomes the line's center). `Shift` snaps the angle to 45° steps. The line's geometry is the SPEC-VEC-001 line (width = length, height 0), its local transform a rotation by the drawn angle; its length is at least 1 page unit. A click creates a horizontal line 100 units long centered at the click. |
| FR-16 | **Defaults.** New shapes must have: rectangle, no corner radii; polygon, 3 sides; star, 5 points with an inner ratio of 0.382; rectangle, ellipse, polygon and star, a solid `#D9D9D9` fill and no stroke; line, no fill and a solid `#000000` stroke 1 unit wide with butt caps and miter joins. Their base names are "Rectangle", "Ellipse", "Line", "Polygon" and "Star", numbered as `InsertNode` numbers them (SPEC-ENG-003 FR-13). From M3.8, a tool whose style was last set in the properties panel uses that fill, stroke and geometry parameters instead ([SPEC-EDT-006](properties-panel.md) FR-33 – FR-35). |

### Text

| ID | Requirement |
| --- | --- |
| FR-17 | **Click.** A click with the text tool must create an auto-width text node whose box's top left corner is at the click. |
| FR-18 | **Drag.** A drag with the text tool must create a fixed-width text node whose width is the drag's horizontal extent (at least 1 unit) and whose box's top left corner is the top left corner of the dragged rectangle; its height follows its content. `Shift` and `Alt` have no effect. |
| FR-19 | **Defaults.** A new text node must be empty, in the bundled default family (Inter), regular, 32 units, black, start-aligned; its base name is "Text". From M3.8, a text style and alignment last set in the properties panel replace these (SPEC-EDT-006 FR-33 – FR-35). Editing starts at once and an empty node is removed when it ends ([SPEC-TYP-002](../typography/text-editing.md) FR-6, FR-10). |

### Images

| ID | Requirement |
| --- | --- |
| FR-20 | **Picker.** The command "Place image…" must open the browser's file picker for the image types of SPEC-AST-001, with several files allowed, and place each chosen file centered at the center of the canvas, in the cascade of FR-21. |
| FR-21 | **Drop.** Files dropped on the canvas must be placed centered at the drop point, inside the artboard under it (FR-2). Several files are placed in a cascade: each file's center is 24 CSS px right of and below the previous file's. The canvas must accept the drag (show the copy cursor) only while files are dragged over it. |
| FR-22 | **Paste.** Pasting image files (`Mod`+`V`, or the browser's paste) with focus on the canvas or on the editor outside text fields must place them as the picker does. Pasted content that is not an image file is ignored until SPEC-EDT-008. |
| FR-23 | **Fit.** A placed image must be sized to its pixel dimensions, scaled down to fit inside the target artboard if larger (SPEC-AST-001 FR-9), keep its aspect ratio, and be selected. Images take FR-2 and FR-3 like other nodes, evaluated when the import finishes; their placement point is taken when the command is submitted. |
| FR-24 | **Messages.** A file that cannot be placed must produce a message naming the file and the reason: not a supported image type (`asset.unsupported_format`), too large (`asset.too_large`), damaged (`asset.decode_failed`), or not stored (`asset.storage_failed`). An image larger than the working limit is placed downscaled with a message giving its original and working sizes (`asset.downscaled`). One failing file does not stop the others. |
| FR-25 | **Progress.** While an import has been in progress for more than 300 ms (SPEC-AST-001 section 8), the editor must show that images are being placed (status bar, with a busy indicator announced politely), and it remains responsive throughout (NFR-15). |

## 4. Technical requirements

| ID | Requirement |
| --- | --- |
| TR-1 | Drawing previews at 60 fps: handling one drag move of a shape tool, with the view models and overlay, takes under 2 ms on average in a native release build on a 1,000-node document (as SPEC-EDT-002 TR-1). |
| TR-2 | Placement math is in page space with `f64`; a drawn box reaches the document within 1e-9 of the dragged rectangle, also inside rotated or translated artboards. |
| TR-3 | Every creation gesture is replayable from recorded input scripts natively and in WebAssembly, deterministically (SPEC-EDT-003 FR-23), new IDs included once bound by the replay helper. |
| TR-4 | Importing never blocks the main thread or the engine worker for more than one frame: decoding and storing run in the job worker ([SPEC-AST-001](../assets/local-asset-store.md), NFR-15). |
| TR-5 | Dropped and pasted files are read as bytes in the main thread and sent to the engine; untrusted bytes never reach a decoder outside the job worker, and failures return errors, never panics. |

## 5. Architecture considerations

- Tools: [SPEC-EDT-003](tool-system.md) and [ADR-017](../../architecture/technical-decisions.md#adr-017-tools-and-interaction-logic-live-in-the-engine). The six tools are registered in `session::tools::register_builtin` after the hand tool; nothing in the session names them. The UI shows them on the rail from the `Tool` view model as it does the others.
- **One placement rule.** `session::creation` holds pure functions shared by the tools and `ImportImage`: `target(doc, page, point, selection)` for FR-2 and FR-3, and the default nodes of FR-16 and FR-19. The shape tools share one implementation parameterized by geometry; the line and the text tool differ only in how a drag becomes a box.
- **Interaction.** A drag begins the tool's interaction at `DragStart` and previews one `InsertSubtree` op per move, built from the state at begin (SPEC-ENG-002 interactions), so the new node keeps one ID across previews; the release commits. A click or `Enter` begins, previews and commits at once. The new node's ID and numbered name come from the registered `InsertNode` resolver through `ToolContext::resolve`, once per gesture, so tools number nodes exactly as the command does.
- **Returning to select** goes through a new `ToolContext::finish_creation(id)`, which selects the node and, unless the tool lock is on, activates the first registered tool. The session applies the tool switch after the tool's call returns, since the tool is lent out during it.
- **Images** stay a command: the picker, drop and paste send `ImportImage` with the file's bytes (SPEC-AST-001). Only the engine knows the page, so `ImportImage` gains an optional canvas point, `canvas`, converted to a page point through the viewport when the command is submitted. Without `target`, a point given by `at` or `canvas` now chooses the target by FR-2; with neither, the first artboard as before. The cascade of FR-21 is an offset in canvas pixels the UI adds to the drop point; it involves no document geometry.
- Reading dropped and pasted files and showing messages is UI work: messages for import errors come from the command's rejection, in the message catalog; the general notice display of T-0176 is not needed for them.
- **Decisions forced:** none. The protocol additions are additive (`SetToolLock`, `Tool.locked`, `ReadoutKind::Length`, `ImportImage.canvas`); the protocol version does not change. `ImportImage`'s default target changes when a point is given (SPEC-AST-001 FR-9, recorded in its change log).

## 6. Data structures

```rust
// chromavel_engine::session::creation — pure functions, no state of their own.
/// FR-2, FR-3: the parent and index for a node created at the page point.
pub fn target(doc: &Document, page: PageId, at: Point, selection: &[NodeId]) -> (ParentRef, usize);
/// FR-16: a shape of this geometry and size with the defaults.
pub fn default_shape(geometry: ShapeGeometry, size: Size) -> ShapeData;
/// FR-19.
pub fn default_text(box_mode: TextBoxMode) -> TextData;
pub const DEFAULT_SIZE: f64 = 100.0;

// chromavel_engine::session::tools
pub struct ShapeTool { kind: ShapeKind, state: DrawState }  // five tools
pub struct TextTool { state: DrawState }
enum DrawState {
    Idle,
    /// Dragging: the node's ID, name, parent and index are fixed at the start.
    Drawing { start: Point, current: Point, node: Planned },
}

// protocol additions
pub struct ToolState { /* … */ pub locked: bool }       // FR-7
pub enum ReadoutKind { Move, Size, Angle, Length }       // `Length`: [length, degrees]
```

**File-format impact:** none. New nodes use existing kinds and properties.

## 7. API or engine interfaces

| Interface | Kind | Description |
| --- | --- | --- |
| `chromavel.tool.rectangle`, `.ellipse`, `.line`, `.polygon`, `.star`, `.text` | Tools | FR-1 |
| `SetToolLock { locked }` | Command (editor state) | FR-7; allowed in read-only sessions; does not commit an active interaction |
| `Tool` view model `locked` | Event (additive field) | FR-7 |
| `ReadoutKind` `length` | Event (additive value) | FR-12: `value` is `[length, degrees]` |
| `ImportImage { canvas }` | Command (additive field) | A canvas CSS point, used when `at` is absent; with either point and no `target`, the target follows FR-2 and FR-3 |
| `ToolContext::finish_creation(id)` | Rust | FR-6 |
| `session::creation::target` | Rust | FR-2, FR-3 for tools and `ImportImage` |

No new error codes: imports keep SPEC-AST-001's (`asset.*`); a creation tool in a read-only session or with no document does nothing, as the hand tool does.

## 8. UI requirements

- **Tool rail:** after Select and Hand: Rectangle (`R`), Ellipse (`O`), Line (`L`), Polygon (`Y`), Star (`Shift`+`Y`) and Text (`T`), each with an icon, its name as caption and a tooltip with the shortcut, through the command registry (not in text fields). Then an "Image" button that runs "Place image…", and a "Keep tool active" toggle that dispatches `SetToolLock` and shows its state as pressed. The rail scrolls when the window is too short for all items; no item is hidden.
- **File menu:** "Place image…" (`Mod`+`Shift`+`K`), enabled with an editable document.
- **Canvas host:** forwards `Enter` and `Escape` to the engine as it does other keys; accepts file drags (FR-21) and paste (FR-22); reads files with `File.arrayBuffer()` and dispatches one `ImportImage` per file, in order.
- **Cursors:** `crosshair` for shapes and `text` for the text tool, from the engine (FR-12).
- **Readout:** `length` shown as length and angle ("120 · 45°"), next to the pointer, hidden from assistive technology like the others.
- **Messages:** import failures and downscaling as toasts in the existing toast region (FR-24); the busy state of FR-25 in the status bar, with a polite live-region text "Placing images…".
- **Announcements:** creation changes the selection, which the selection announcer already announces (SPEC-EDT-002 FR-16).
- **Localization:** tool names, menu entries, the lock toggle, the readout format, messages and the busy text are in the message catalog. Node names are document data and stay as the engine writes them.

## 9. Edge cases

| Case | Expected behavior |
| --- | --- |
| Drag that ends where it started after passing the threshold | A shape of the minimum size (1 × 1), not the default size: the gesture was a drag |
| Drag over the edge of the artboard | The node stays in the artboard chosen at the press and is clipped by it if the artboard clips |
| Press on empty page outside artboards | The node goes to the page (FR-2) |
| Overlapping artboards | The frontmost visible, unlocked one containing the point |
| Press inside a locked or hidden artboard | Not a target; the node goes to an artboard behind it or the page |
| Selection inside a group in the target artboard | Not a child of the target: the node goes to the top of the artboard (FR-3) |
| Selected node is a direct child of the target | The new node goes directly above it |
| Escape during a drag | The preview is removed; nothing recorded; the tool stays active |
| Pointer cancelled during a drag | As Escape |
| Undo during a drag | The drag is committed first (SPEC-EDT-003 FR-18), then undone |
| `SetTool` during a drag | The drag is committed (FR-18) |
| Space held during a drag | The drag continues (the gesture's tool keeps the gesture) |
| Read-only session | Creation tools do nothing; "Place image…" is disabled; drops and pastes are ignored |
| Dropped folder or non-file item | Ignored |
| Dropped files mixing images and other types | Images placed in cascade; one message per file that failed (FR-24) |
| Image larger than the working limit | Placed downscaled, with a message (FR-24) |
| Image file over the byte limit | Not placed; message |
| Import finishes after the document was closed or replaced | Discarded (existing `ImportImage` behavior); no message |
| The artboard under the drop point is deleted before the import finishes | The target is chosen when the import finishes (FR-23), so the image goes to whatever is under the point then |
| Zoomed far out | Default-size clicks stay 100 page units, small on screen |
| Line drawn with `Shift` at 44° | Snaps to 45° |
| Text tool click on existing text | Creates a new text node (editing existing text arrives with M3.6) |

## 10. Testing scenarios

| ID | Level | Scenario | Covers |
| --- | --- | --- | --- |
| T-1 | Unit | `target`: page, frontmost artboard, overlapping, locked and hidden artboards skipped, rotated artboard, index above a selected child, top otherwise | FR-2, FR-3 |
| T-2 | Session (input script) | Each shape tool: drag draws the dragged box; click places 100 × 100 centered; defaults of FR-16; names numbered; placement inside a rotated artboard | FR-4, FR-13, FR-14, FR-16, TR-2 |
| T-3 | Session (input script) | Modifiers: `Shift` square in each quadrant, `Alt` from center, both, changed mid-drag; minimum size | FR-13 |
| T-4 | Session (input script) | Line: drag, `Shift` 45° snap, `Alt` from center, click default, readout `length` | FR-12, FR-15 |
| T-5 | Session (input script) | One history entry per creation; Escape and pointer cancel remove the preview; undo restores the previous selection; redo restores the node selected | FR-5, FR-6 |
| T-6 | Session | Returns to select after creating; stays with `SetToolLock`; `Escape` with no gesture activates select; `Enter` places at the canvas center into the artboard there; read-only and no document do nothing; nodes under the pointer ignored; cursors | FR-6 – FR-12 |
| T-7 | Session (input script) | Text tool: click auto-width at the click; drag fixed width; defaults of FR-19 | FR-17 – FR-19 |
| T-8 | Session | `ImportImage` with `canvas` and with `at`: target artboard under the point, index above a selected child, fitted, selected; without a point the first artboard | FR-23 |
| T-9 | Determinism | A recorded creation script replays to the same document natively and in WebAssembly | TR-3 |
| T-10 | Performance | Mean time per drag move while drawing on a 1,000-node document | TR-1 |
| T-11 | Unit (web) | Rail items, shortcuts and tooltips; lock toggle; the `length` readout format; cascade offsets; file filtering for drop and paste; messages per error code | Section 8, FR-21, FR-24 |
| T-12 | End-to-end | Draw each shape and a text box through the rail and shortcuts; `Enter` placement; selection and return to select; undo | FR-1, FR-5 – FR-8, US-6 |
| T-13 | End-to-end | Drop two images at a point (cascade, inside the artboard, selected); drop an unsupported file (message); place through the picker; paste an image; the busy indicator | FR-20 – FR-25 |
| T-14 | Accessibility | Keyboard-only: choose each creation tool by shortcut and by the rail, place with `Enter`, toggle the lock; axe on the editor with a creation tool active | US-6, section 8 |

## 11. Acceptance criteria

- [x] Each creation gesture produces exactly one undo step.
- [x] After creation the new node is selected and the tool returns to select, unless tool lock is on.
- [x] Dropped images land at the drop position inside the target artboard.
- [x] All creation tools have shortcuts and are reachable by keyboard, including placing at the artboard center without a pointer.
- [x] Unsupported and oversized files produce a clear message.
- [x] Drawing a shape previews at 60 fps (TR-1, engine side), and dropping a large photo never blocks the UI.

## 12. Dependencies

| Kind | Item |
| --- | --- |
| Requires | [SPEC-EDT-003](tool-system.md) (tools; M3.2), [SPEC-EDT-002](selection-and-transform.md) (selection, readout; M3.3, M3.4), [SPEC-VEC-001](../vector/basic-shapes.md) (shapes; M2.6), [SPEC-AST-001](../assets/local-asset-store.md) (`ImportImage`; M2.5), [SPEC-TYP-001](../typography/text-foundation.md) (text nodes; M2.7) |
| Requires (decisions) | None open |
| Third-party libraries | None new |
| Enables | M3.6 (text editing starts from a placed box), M3.8 (last-used styles per tool, T-0205), J1 |

## 13. Implementation checklist

Tasks in the [backlog](../../tasks/backlog.md): this specification is T-0061; T-0074 is split into T-0201 (steps 1 – 3), T-0202 (steps 4 – 5), T-0203 (step 6) and T-0204 (steps 7 – 8).

- [x] 1. `session::creation` with `target` and the defaults (T-1); `SetToolLock`, `Tool.locked`, `ToolContext::finish_creation`, `ReadoutKind::Length`.
- [x] 2. The shape tools: drag, click, `Enter`, `Escape`, modifiers, line, readouts, cursors (T-2 – T-6).
- [x] 3. Recorded creation script replayed natively and in WebAssembly; drawing performance in `just test-rust` (T-9, T-10).
- [x] 4. The text tool (T-7).
- [x] 5. `ImportImage` with `canvas` and the placement rule (T-8).
- [x] 6. UI: rail items, icons, shortcuts, lock toggle, cursors, the `length` readout; end-to-end and accessibility tests for the tools (T-11, T-12, T-14).
- [x] 7. UI: "Place image…", drop with cascade, paste, messages, busy indicator; end-to-end tests (T-11, T-13).
- [x] 8. Verify the acceptance criteria; update statuses, the feature inventory and the limitations.

## Open questions

| # | Question | Needed by | Resolution |
| --- | --- | --- | --- |
| 1 | Default styles from the last-used style per tool (M3.5 technical considerations)? | M3.5 | Resolved 2026-12-17 (maintainer's standing instruction, 2026-12-16): deferred to the properties panel (M3.8), the first place a user can change a style; until then fixed defaults (FR-16, FR-19). Backlog T-0205. Specified 2026-12-19 in [SPEC-EDT-006](properties-panel.md) FR-33 – FR-35 |
| 2 | Is a click's default-size node centered at the click or placed with its top left corner there? | Step 2 | Resolved 2026-12-17 (maintainer's standing instruction, 2026-12-16): centered (FR-14), which makes the keyboard placement of FR-8 the same rule; text is the exception (FR-17), since a caret goes where one clicks |
| 3 | How is the tool lock reached? | Step 6 | Resolved 2026-12-17 (maintainer's standing instruction, 2026-12-16): a "Keep tool active" toggle on the rail, reachable by keyboard in the rail's toolbar; no double-click gesture, which keyboard users could not perform |
| 4 | Does the editor offer to downscale images over the working limit (J1)? | Step 7 | Resolved 2026-12-17 (maintainer's standing instruction, 2026-12-16): it downscales automatically, as SPEC-AST-001 does, and says so (FR-24); the original bytes are kept in the store |
| 5 | Shortcuts for polygon and star, which common editors leave without one | Step 6 | Resolved 2026-12-17 (maintainer's standing instruction, 2026-12-16): `Y` and `Shift`+`Y`, free in the registry and clear of the pen (`P`, M5.2) |
| 6 | The missing-image icon planned for M3.5 by SPEC-AST-001 section 8 and KL-21 | M3.5 | Resolved 2026-12-17 (maintainer's standing instruction, 2026-12-16): moved to M3.11 (T-0206), where reopened projects first meet missing files; creation does not need it |

## Change log

| Date | Change |
| --- | --- |
| 2026-12-17 | Created, completed and approved under the maintainer's standing instruction of 2026-12-16 (T-0061): six creation tools, the target and order rules shared with `ImportImage`, tool lock, keyboard placement with `Enter`, image placement by picker, drop with cascade and paste, messages; open questions 1 – 5 resolved; checklist mapped to T-0201 – T-0204 |
| 2026-12-17 | Steps 1 – 3 done (T-0201): `session::creation` (`target`, `local_transform`, `node`, `default_shape`, `default_text`); `SetToolLock` and the `Tool` view model's `locked`; `ToolContext::finish_creation` and `ToolContext::activate_default_tool`; `ShapeTool` for the five shapes (`session/tools/create.rs`), registered after the hand; `ReadoutKind::Length` (its text in the editor's catalog, so that the readout stays exhaustive). T-1 in `session/creation/tests.rs`, T-2 – T-6 in `session/tools/create/tests.rs`, T-9 as `tests/input/creation.json` natively and in WebAssembly, T-10 in `tests/input_perf.rs`: 0.09 ms per drawing move on 1,000 nodes, natively in release |
| 2026-12-17 | Steps 4 and 5 done (T-0202): `ShapeTool` becomes `CreationTool` with `CreationKind::Text` (`chromavel.tool.text`, `text` cursor): a click places auto-width text at the click, a drag fixed-width text at the dragged rectangle's top left corner, `Enter` centers the laid-out box at the canvas center; `ImportImage.canvas`, and the target and order of FR-2 and FR-3 for imports with a point (SPEC-AST-001 FR-9 extended). T-7 in `session/tools/create/tests.rs`, T-8 in `session/import_tests.rs` |
| 2026-12-17 | Step 6 done (T-0203): the rail's creation tools with icons, names and the shortcuts `R`, `O`, `L`, `Y`, `Shift`+`Y` and `T`; the "Keep tool active" toggle after the tools; the rail scrolls in a short window; the `length` readout. T-11 in `ToolRail.test.tsx` and `selection-announcer.test.ts`, T-12 and T-14 in `e2e/creation.spec.ts` |
| 2026-12-18 | Steps 7 and 8 done (T-0204): "Place image…" in the File menu (`Mod`+`Shift`+`K`) and the rail's "Image" item; drop with the 24 CSS px cascade, counted per file submitted, so a failing file keeps its place; paste of image files outside text fields; a toast per failed file and per downscaled image; "Placing images…" in the status bar after 300 ms. T-11 in `place-images.test.ts` and `ToolRail.test.tsx`, T-13 in `e2e/creation.spec.ts` in Chromium and Firefox (paste in Chromium only: the other browsers do not give a script-made clipboard's files to the page; not in WebKit, whose test sessions have no OPFS, KL-22). Acceptance criteria verified: one undo step (T-4, T-12), selection and return to select (T-5, T-12, T-14), drop position inside the artboard (T-13), shortcuts and `Enter` (T-14), messages (T-11, T-13), drawing time 0.09 ms per move (T-10) and a 9,000 × 2,000 PNG placed with the busy indicator shown while the editor kept rendering (T-13). Status Implemented |
| 2026-12-18 | FR-19 changed by SPEC-TYP-002 (T-0208): a new text node is empty and edited at once; T-7 expects the empty content, editing after placement, and the creation recorded with the first edit; KL-29 lifted |
| 2026-12-19 | FR-16 and FR-19 amended by SPEC-EDT-006 (T-0211): from M3.8 a creation tool uses the style last set for it in the properties panel, kept in the session (its FR-33 – FR-35); open question 1 points there. Built by T-0205 |
| 2026-12-19 | [SPEC-EDT-008](clipboard-shortcuts-and-context-menus.md) (T-0064) takes over from FR-22's last sentence: pasted content that is not an image file is a Chromavel fragment or plain text, and image files come second in its order of representations (its FR-27); FR-22 – FR-25 are unchanged, and the `paste` listener moves from `editor/place-images.ts` to `features/clipboard` with T-0226. `Paste` reuses `creation::target` and `creation::local_transform` |
| 2026-12-20 | Amended by SPEC-EDT-011 (T-0259): the press and the pointer of a drag, and the point of a click, snap as points (its FR-37); `Shift` making a square matches only the larger extent, a line constrained by `Shift` and `Enter` placement do not snap, and `Mod` suspends snapping |
| 2026-12-22 | FR-1 amended by [SPEC-EDT-012](artboards-and-pages.md) (T-0267): the artboard tool is the seventh creation tool, with the drag, the click, `Enter`, `Escape` and the tool lock of this specification and its own placement (its FR-18, FR-19) |
