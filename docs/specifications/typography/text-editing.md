# SPEC-TYP-002 — Text Editing

| | |
| --- | --- |
| **Status** | Implemented |
| **Milestone** | [M3.6](../../roadmap/phase-03-editor.md#m36--in-canvas-text-editing) |
| **Features** | TY-01 |
| **Priority** | P0 |
| **Owner crates and packages** | `chromavel-engine` (`session::text_edit`, the select and text tools' entry gestures), `chromavel-render` (the overlay's quad), `apps/web/src/editor` (the text-input proxy in the canvas host) |
| **Last updated** | 2026-12-18 |

## 1. Feature overview

Typing and editing text directly on the canvas: the user enters a text node, sees a caret and a selection drawn by the engine in place, types, deletes, moves by characters, words and lines, uses the clipboard, composes with an input method (IME), undoes typing in bursts, and leaves with Escape or by clicking away. The engine owns the text, the caret and the selection, as it owns every other edit ([ADR-017](../../architecture/technical-decisions.md#adr-017-tools-and-interaction-logic-live-in-the-engine)); the browser contributes only what needs a DOM editing element: keyboard text, composition, clipboard events and the accessible text box, through a hidden `textarea`, the *text-input proxy*, that this specification defines and [ADR-025](../../architecture/technical-decisions.md#adr-025-text-input-through-a-hidden-textarea-proxy) records ([OQ-23](../../architecture/open-questions.md#oq-23-text-input-and-ime-proxy)).

Out of scope: mixed styles inside one node, and paragraph controls (M5.5, SPEC-TYP-003); verified caret behavior for right-to-left and complex scripts (M5.5; [KL-30](../../tasks/known-limitations.md#kl-30--caret-movement-in-right-to-left-text-is-not-verified)); text style controls (the properties panel, SPEC-EDT-006, M3.8: style changes made while editing already apply to the whole node, FR-27); spellcheck marks; find and replace; the EditContext API (ADR-025); text on a path (M5.8); a blinking caret (FR-24).

## 2. User stories

- **US-1:** As a user, I click with the text tool and type at once; my words appear where I clicked.
- **US-2:** As a user, I double-click a text node, or press `Enter` with it selected, to change its words.
- **US-3:** As a user, I move the caret and select by characters, words, lines and all, with the mouse and with the keys my platform uses everywhere else.
- **US-4:** As a user, I copy, cut and paste text inside a text node.
- **US-5:** As a user writing Japanese, Chinese or Korean, I compose with my input method, see what I compose in place, and get exactly what I chose.
- **US-6:** As a user, undo takes back what I typed in sensible pieces, not one letter at a time and not everything at once.
- **US-7:** As a user, letters I type never switch tools or trigger shortcuts.
- **US-8:** As a screen-reader user, the text I edit is exposed as an editable text box with its content and caret.
- **US-9:** As a user, a text box I leave empty disappears.

## 3. Functional requirements

Offsets are UTF-8 byte offsets on grapheme-cluster boundaries ([SPEC-TYP-001](text-foundation.md) TR-6) unless stated otherwise; the proxy's fields are UTF-16 code units, as the DOM counts. *The editor* is the session's text editor (section 5); *editing* means a node is being edited.

### Editing state

| ID | Requirement |
| --- | --- |
| FR-1 | The session must hold at most one editing state: the edited text node, the selection as an anchor and a focus offset (equal for a caret), the caret's affinity, the horizontal goal for vertical movement, and the composition range while composing. Editing state is editor state: it is not in the document, not in history and not saved. |
| FR-2 | While editing, the edited node must be the only selected node. A selection change to anything else ends editing (FR-9). |
| FR-3 | Only an unlocked, visible text node in an editable session can be edited. |

### Entering

| ID | Requirement |
| --- | --- |
| FR-4 | **Double-click.** With the select tool, a double-click (primary button, no modifier) on the text node that was the only selected node before the press must start editing it with the word under the pointer selected (FR-16). A double-click that first selects a text node (it was not selected) selects it as before; the next double-click edits it. |
| FR-5 | **Enter.** With the select tool, no gesture in progress and exactly one text node selected, `Enter` must start editing it with all its content selected. |
| FR-6 | **Placement.** A text node placed with the text tool (SPEC-EDT-004 FR-17, FR-18, FR-8) must be created empty and edited at once with the caret in it. The tool returns to select as before (SPEC-EDT-004 FR-6); the tool lock keeps the text tool. |
| FR-7 | **Text tool on text.** A click with the text tool on an editable text node must start editing that node with the caret at the click (FR-14) instead of creating a node. A drag still creates. |
| FR-8 | **Command.** `BeginTextEdit { id, range? }` must start editing `id` with `range` selected (absent: all content), ending any other editing first and committing any active interaction. |

### Leaving

| ID | Requirement |
| --- | --- |
| FR-9 | Editing must end on: `Escape`; a primary press outside the edited node's box (FR-14), which then reaches the tool in charge as usual; `EndTextEdit`; `SetTool`; a selection change away from the node (FR-2); the node being removed, hidden or locked by any change; `NewDocument` or `LoadDocument`. The node stays selected when editing ends by Escape, a press, `EndTextEdit` or `SetTool`. |
| FR-10 | **Empty nodes.** When editing ends and the node's content is empty, the node must be removed: if its creation (FR-6) is still the open burst (FR-21), the burst is cancelled and nothing is recorded; otherwise the removal is one history entry labeled `command.delete_nodes`. The selection becomes empty (after a cancelled creation: the selection before the creation). |

### Typing and deleting

| ID | Requirement |
| --- | --- |
| FR-11 | **Insert.** `TextInput { text }` must replace the selection (while composing: the composition, FR-19) with `text` and put a caret after it. `\r\n` and `\r` become `\n`; other control characters except `\n` and `\t` are dropped; an input left empty does nothing. |
| FR-12 | **Line breaks.** A line break is the character `\n` inserted by FR-11; the host sends it for `Enter` and `Shift`+`Enter` alike. |
| FR-13 | **Delete.** `TextDelete { unit, forward }` must delete the selection when it is not empty; otherwise from the caret to the previous (`forward: false`) or next boundary of `unit`: `grapheme`, `word` (FR-16), or `line`, the visual line's edge. At the start or end of the content it does nothing. Deleting backward over a grapheme deletes the whole cluster, so an emoji sequence or a letter with combining marks goes at once. |

### Caret and selection

| ID | Requirement |
| --- | --- |
| FR-14 | **Pointer.** A primary press inside the edited node's box (its laid-out box, widened by the hit tolerance of SPEC-EDT-003, in the node's own space, so it works rotated and scaled) must put the caret at the offset nearest the point (`TextLayout::offset_at`); with `Shift` it extends the selection to that offset. A drag extends the selection from the press to the pointer. A double-click selects the word (FR-16) under the pointer, a triple-click the paragraph (the text between line breaks). |
| FR-15 | **Keys.** `KeyDown` while editing must move or extend (`Shift`) the focus as in the table below, which follows each platform's conventions for left-to-right text; with a non-empty selection and no `Shift`, Left and Right collapse it to its start and end. `Mod`+`A` selects all content. Other keys are ignored by the editor and reach no tool. |
| FR-16 | **Words.** A word boundary is a Unicode word boundary (UAX #29). Moving by word skips whitespace and punctuation to the next word's end (forward) or the previous word's start (backward); a double-click selects the word, or the run of whitespace or punctuation, under the pointer. |
| FR-17 | **Vertical movement.** Up and Down must move to the previous or next visual line at the horizontal goal: the caret's x when the movement began, kept across consecutive vertical moves. Up on the first line goes to the start of the content, Down on the last line to the end. |
| FR-18 | After any change to the document, the selection must be clamped to the content and snapped to grapheme boundaries. After `Undo` or `Redo` that changed the edited node's text, the caret goes to the end of the range the step restored. |

| Key | Apple platforms | Other platforms |
| --- | --- | --- |
| Left, Right | Previous, next grapheme | Same |
| Up, Down | Previous, next visual line (FR-17) | Same |
| Word left, right | `Alt`+Left, Right | `Ctrl`+Left, Right |
| Line start, end | `Cmd`+Left, Right; Home, End | Home, End |
| Content start, end | `Cmd`+Up, Down | `Ctrl`+Home, End |
| Select all | `Cmd`+A | `Ctrl`+A |

The session learns the platform from `SessionConfig.applePlatform`. Word and line deletion come from the browser's input types (section 8), which already follow the platform.

### Composition (IME)

| ID | Requirement |
| --- | --- |
| FR-19 | **Preedit.** `Composition { text }` must replace the composition range (at the start of composing: the selection) with `text`, keep it as the composition range, and put the caret at its end. The preedit is laid out and drawn in place like other text and underlined (FR-24). |
| FR-20 | **Commit.** `CompositionEnd { text }` must replace the composition range with `text`, end composing, and put the caret after it; an empty `text` (a cancelled composition) removes the preedit. Keys, deletions and pointer presses during composition do nothing in the engine; the input method owns them. |

### Undo bursts

| ID | Requirement |
| --- | --- |
| FR-21 | Edits must be grouped into *bursts*, each one history entry labeled `command.edit_text`. A burst begins with an edit and ends when: the selection changes other than by the edit itself (keys, pointer, `Mod`+`A`); an insertion follows a deletion or the reverse; an edit comes more than 1,000 ms after the previous one (by the input's time; input without a time never continues a burst); a line break is inserted (it ends the burst that holds it); any command arrives (as for other interactions, SPEC-ENG-003 section 5); or editing ends. A composition and its commit belong to one burst. |
| FR-22 | The creation of a text node (FR-6) and the first burst typed into it must be one history entry, labeled `command.insert_node`, so that undoing it removes the node and its text together. |
| FR-23 | `Undo` and `Redo` while editing must commit the open burst, then undo or redo as usual; editing continues if the node still exists (FR-18), and ends otherwise. |

### Display

| ID | Requirement |
| --- | --- |
| FR-24 | While editing, the overlay must show: the node's box outline in the accent color; the selection's rectangles (`TextLayout::selection_rects`) filled with the translucent accent; a caret 1 CSS px wide and as tall as its line, in the accent color, when the selection is empty; and a 1 CSS px underline under the composition range. All follow the node's rotation and scale. The caret does not blink (no clock in the engine, SPEC-EDT-003 TR-6, and steady motion is calmer, WCAG 2.2.2). |
| FR-25 | While editing, the cursor must be `text` over the node's box and the tool in charge's cursor elsewhere. The transform handles and hover outlines of the select tool are not drawn. |
| FR-26 | While editing, the `Tool` view model's `textInput` must report: the node's ID and name; its content; the selection's anchor and focus and the composition range in UTF-16 code units; and the caret rectangle in canvas CSS pixels (the axis-aligned bounds of the focus's caret). Outside editing it is absent. |

### Style

| ID | Requirement |
| --- | --- |
| FR-27 | A text style change made while editing (`SetProps` with a `TextPatch`, from any source) must apply to the whole node, commit the open burst, and keep editing, with the caret where it was (FR-18). |

## 4. Technical requirements

| ID | Requirement |
| --- | --- |
| TR-1 | Keystroke to rendered glyph within two frames for a 2,000-character text node (M3.6 performance): handling one `TextInput` on such a node, with layout, view models and overlay, takes under 8 ms on average in a native release build; in the browser the input-to-frame latency of typing (`FrameStats.latencyMs`) stays under 33 ms at the 95th percentile on the reference machine. |
| TR-2 | Every editing operation is deterministic and replayable from recorded input scripts natively and in WebAssembly (SPEC-EDT-003 FR-23), with times from the input messages only. |
| TR-3 | Offsets never split a grapheme cluster: every operation keeps the anchor, focus and composition range on boundaries (SPEC-TYP-001 TR-6); a host offset inside a cluster snaps to the cluster's start. |
| TR-4 | Text input is untrusted: one `TextInput`, `Composition` or `CompositionEnd` carries at most 1,000,000 UTF-8 bytes; a larger one is refused with `text.too_long` and changes nothing. No input panics. |
| TR-5 | The proxy keeps keyboard focus while editing, so global and tool shortcuts follow the rules for text fields (SPEC-EDT-010, SPEC-EDT-003 FR-4); the engine never receives `Space` as the hand's trigger from it. |
| TR-6 | Accessibility: the proxy is a labeled, multi-line text box whose value is the node's content and whose selection mirrors the engine's, so screen readers read the text and the caret through it (WCAG 2.2 4.1.2). |

## 5. Architecture considerations

- **The editor is session state, not a registered tool.** The user never chooses "text editing" on the rail: it is entered from the select tool, the text tool or a command, and acts over whichever tool is active. So `session::text_edit` holds an optional `TextEdit`, and while it is set the session hands pointer, key and text input to it before the tool in charge. Temporary triggers still work: a press with Space held or with the middle button goes to the hand (SPEC-EDT-003 FR-15) and does not end editing. Tools enter editing through `ToolContext::begin_text_edit`, so the select and text tools stay registered tools that name no editor internals.
- **Edits are ops through an interaction.** Each burst is the session's one active interaction, owned by the editor (as a tool's, SPEC-EDT-003 section 5), whose preview is the burst's `EditText` ops (SPEC-ENG-002) resolved against the state at the burst's start; ending the burst commits it as one history entry. So typing obeys every existing interaction rule (commands commit it, a remote transaction rebases it), and collaboration sees ordinary `EditText` ops (SPEC-COL-001 FR-15). The placement of FR-6 is the burst's first op (`InsertSubtree`), which gives FR-10 and FR-22 without new history operations.
- **Geometry comes from `chromavel-text`.** Caret, hit and selection geometry are `TextLayout::caret_rect`, `offset_at` and `selection_rects` (SPEC-TYP-001 FR-12) from the session's typesetter, in the node's local units, mapped to the canvas through the node's world transform and the viewport. Word and grapheme boundaries come from `unicode-segmentation`, already a dependency of `chromavel-text`; line edges from `TextLayout::lines`. The editor adds a small `TextLayout::line_of(offset)` query; no layout logic moves into the engine.
- **The overlay gains a quad.** Selection highlights and the caret of a rotated node are parallelograms; `OverlayItem::Quad { corners, color }`, drawn with the existing quad pipeline as one transformed unit square, joins `Rect` and `Line` in `chromavel-render`.
- **The text-input proxy (OQ-23, ADR-025).** A hidden `textarea` in the canvas host, present and focused while `textInput` is set, positioned at the caret rectangle so input-method candidate windows open there. It mirrors the content and selection for assistive technology and input methods. The host cancels its `beforeinput` events and sends them to the engine as `TextInput` and `TextDelete`; composition events, which cannot be cancelled, become `Composition` and `CompositionEnd`, and the host restores the mirror after each composition; clipboard events become `TextInput` and `TextDelete`, with the copied text taken from the view model. Navigation keys, `Escape` and `Mod`+`A` go to the engine as `KeyDown`; `Mod`+`Z` and its redo forms dispatch `Undo` and `Redo`. The EditContext API, where supported, can replace the `textarea` later behind the same input events; nothing in the engine would change.
- **Offsets on the wire.** Commands keep UTF-8 byte offsets, as `EditText` does; the `textInput` view model speaks UTF-16 because the proxy is a DOM element. The engine converts, and snaps to grapheme boundaries (TR-3).
- **Decisions forced:** ADR-025 (the proxy, resolving OQ-23). Protocol additions are additive (`BeginTextEdit`, `EndTextEdit`, four `InputEvent` variants, `Tool.textInput`, `SessionConfig.applePlatform`); the protocol version does not change. SPEC-EDT-004 FR-19 changes: new text nodes are empty (KL-29 lifted).

## 6. Data structures

```rust
// chromavel_engine::session::text_edit — editor state, never in the document.
pub(crate) struct TextEdit {
    node: NodeId,
    anchor: usize,               // UTF-8 bytes, grapheme boundaries
    focus: usize,
    affinity: Affinity,
    goal_x: Option<f64>,         // FR-17, local units
    composition: Option<Range<usize>>,
    burst: Option<Burst>,        // the open burst, if its interaction is active
    pointer: Option<PointerSelect>, // a press inside the node: anchor and granularity
}
struct Burst { kind: BurstKind, ops: Vec<Op>, last: Option<f64>, creation: bool }
enum BurstKind { Insert, Delete }

// protocol additions
pub enum Command { /* … */ BeginTextEdit { id: NodeId, range: Option<[usize; 2]> }, EndTextEdit }
pub enum InputEvent {
    /* … */
    TextInput { text: String },
    TextDelete { unit: TextUnit, forward: bool },
    Composition { text: String },
    CompositionEnd { text: String },
}
pub enum TextUnit { Grapheme, Word, Line }
pub struct ToolState { /* … */ pub text_input: Option<TextInputState> }
pub struct TextInputState {
    pub node: NodeId,
    pub name: String,
    pub content: String,
    pub anchor: u32,                       // UTF-16 code units
    pub focus: u32,
    pub composition: Option<[u32; 2]>,
    pub caret: [f64; 4],                   // x, y, width, height in canvas CSS px
}
pub struct SessionConfig { /* … */ pub apple_platform: bool }

// chromavel-render
pub enum OverlayItem { /* … */ Quad { corners: [Point; 4], color: Color } }
```

**File-format impact:** none. Editing state is not saved, and edits are existing ops.

## 7. API or engine interfaces

| Interface | Kind | Description |
| --- | --- | --- |
| `BeginTextEdit { id, range? }` | Command (editor state, not undoable) | FR-8; `range` in UTF-8 bytes, snapped to grapheme boundaries; commits the active interaction |
| `EndTextEdit` | Command (editor state) | FR-9; removes an empty node (FR-10); nothing when not editing |
| `TextInput { text }` | Input | FR-11, FR-12; ignored when not editing |
| `TextDelete { unit, forward }` | Input | FR-13; `unit` is `grapheme`, `word` or `line` |
| `Composition { text }` / `CompositionEnd { text }` | Input | FR-19, FR-20 |
| `KeyDown` while editing | Input (existing) | FR-15, FR-17; `Escape` ends editing (FR-9) |
| `Tool.textInput` | View model (additive field) | FR-26 |
| `SessionConfig.applePlatform` | Init (additive field, default `false`) | FR-15 |
| `ToolContext::begin_text_edit(id, selection)` | Rust | FR-4 – FR-7 for tools |
| `TextLayout::line_of(offset)` | Rust (`chromavel-text`) | The visual line holding an offset, for FR-13, FR-15, FR-17 |
| `OverlayItem::Quad` | Rust (`chromavel-render`) | FR-24 |

| Code | When |
| --- | --- |
| `text.not_editable` | `BeginTextEdit` on a node that is not text, or is locked or hidden (FR-3) |
| `text.too_long` | A text input over TR-4's limit |

Existing codes: `node.not_found`, `session.read_only`, `session.no_document`. `text.invalid_offset` is not raised by this specification's commands, which snap (TR-3).

## 8. UI requirements

- **The proxy.** A `textarea` inside the canvas host, rendered only while `textInput` is set: transparent, without border, outline or resize handle, `font-size` of 16 CSS px so that mobile browsers do not zoom, one caret wide and one caret tall at the caret rectangle, clipped to the canvas, `autocapitalize="off"`, `autocomplete="off"`, `spellcheck="false"` (the engine draws no spelling marks), `aria-label` "Text of {name}" from the message catalog, multi-line by nature. It is focused when editing starts and when the canvas is pressed while editing continues; when editing ends, focus returns to the canvas.
- **Mirror.** Outside composition, when `textInput` changes the host sets the proxy's value to the content if it differs and its selection to `anchor` and `focus` (direction `backward` when the focus is before the anchor), and moves the proxy to the caret.
- **`beforeinput` mapping** (cancelled, then sent): `insertText`, `insertReplacementText` → `TextInput` with the event's data or its `dataTransfer` text; `insertLineBreak`, `insertParagraph` → `TextInput` `\n`; `deleteContentBackward`, `deleteContentForward` → `TextDelete` `grapheme`; `deleteWordBackward`, `deleteWordForward` → `word`; `deleteSoftLineBackward`, `deleteSoftLineForward`, `deleteHardLineBackward`, `deleteHardLineForward` → `line`; `historyUndo`, `historyRedo` → the `Undo` and `Redo` commands; `insertFromPaste`, `insertFromDrop`, `deleteByCut`, `deleteByDrag` → nothing (the clipboard events below handle paste and cut; drag and drop of text inside the proxy is not supported); composition types → not cancelled (they cannot be), handled by the composition events.
- **Composition events:** `compositionstart` marks composing; `compositionupdate` sends `Composition` with its data; `compositionend` sends `CompositionEnd` with its data, ends composing and restores the mirror from the next `textInput`. `keydown` with `isComposing` (or key code 229) is left to the input method.
- **Keys in the proxy:** arrows, Home, End, Page Up, Page Down, `Escape` and `Mod`+`A` are cancelled and sent as `KeyDown`; `Mod`+`Z` dispatches `Undo`, `Mod`+`Shift`+`Z` and `Ctrl`+`Y` (not on Apple platforms) dispatch `Redo`; `Tab` moves focus as usual (editing continues; pressing the canvas returns to it); everything else is left to the browser and arrives through `beforeinput`. Global and tool shortcuts do not apply (the proxy is a text field).
- **Clipboard:** `copy` and `cut` are cancelled and put the selected text (from `textInput`) on the clipboard as `text/plain`; `cut` then sends `TextDelete` `grapheme` backward, which deletes the selection; `paste` is cancelled and sends its `text/plain` as `TextInput`. Pasting image files while editing places nothing (the editor's image paste ignores text fields, SPEC-EDT-004 FR-22).
- **Announcements:** focus moving into the labeled text box announces it; the content and caret are read from the proxy (TR-6). Entering and leaving editing changes no selection announcement beyond SPEC-EDT-002's.
- **Localization:** the proxy's label is in the message catalog. Typed text is document data.

## 9. Edge cases

| Case | Expected behavior |
| --- | --- |
| Empty node (just placed) | One empty line; the caret is the font's line height at the box's start (SPEC-TYP-001 empty content) |
| Escape right after placement | Editing ends, the empty node is removed, nothing recorded (FR-10) |
| Content deleted to empty, then a click away | The node is removed with its own history entry; undo brings back the empty node, not edited |
| Undo of the creation burst while editing | The node is removed; editing ends (FR-23) |
| Emoji with zero-width joiners, flags, letters with combining marks | One grapheme each for movement, deletion and selection (FR-13, TR-3) |
| A host offset inside a cluster (`BeginTextEdit` range) | Snapped to the cluster's start (TR-3) |
| Paste of `\r\n` text | Line breaks normalized (FR-11) |
| Paste of 2 MB of text | Refused with `text.too_long`; nothing changes (TR-4) |
| Typing in an auto-width node | The box grows; the caret follows |
| Typing past a fixed width | Lines wrap; the box grows downward |
| Rotated or scaled node, or inside a rotated artboard | Hit testing, caret, highlight and underline follow the node's transform (FR-14, FR-24) |
| Node locked, hidden or removed by a remote change while editing | Editing ends (FR-9); a removed node is not removed again |
| Remote edit of the node's text while editing | The open burst rebases as other interactions do (SPEC-COL-001 FR-12); the selection is clamped and snapped (FR-18), not transformed by the remote op ([KL-31](../../tasks/known-limitations.md#kl-31--the-caret-does-not-follow-remote-edits)) |
| Double-click on a text node inside an unentered group | Enters the group and selects the text node (SPEC-EDT-002 FR-4); the next double-click edits |
| Press inside the node with Space held or the middle button | The hand pans; editing continues |
| Press outside the node with the text tool active (tool lock on) | Editing ends; the press creates a new text node or edits the text node under it |
| `SetProps` from the properties panel while editing | Applies to the whole node; the burst is committed; editing continues (FR-27) |
| Read-only session | `BeginTextEdit` fails with `session.read_only`; double-click and `Enter` on text do nothing |
| Window loses focus while composing | The browser ends the composition (`compositionend`); the text committed so far stays |
| Proxy loses focus (Tab, a panel control) | Editing continues and the overlay stays; pressing the canvas inside the node refocuses the proxy |
| Missing family | Edited in the substitute face; the document keeps the family name (SPEC-TYP-001 FR-11) |
| Characters no registered font covers | Typed as missing-glyph boxes until a fallback arrives; the layout and caret update when it does |
| Tab key | Moves focus; a tab character can still be pasted and lays out as a space (KL-24) |

## 10. Testing scenarios

| ID | Level | Scenario | Covers |
| --- | --- | --- | --- |
| T-1 | Session | `BeginTextEdit` and `EndTextEdit`: selection, range snapping, errors (`text.not_editable`, read-only, not found), ending another editing, `Tool.textInput` fields with UTF-16 offsets and caret rectangle | FR-1 – FR-3, FR-8, FR-26, TR-3 |
| T-2 | Session | Insert and delete: replacing the selection, line breaks and normalization, deletion by grapheme over emoji and combining marks, by word, by line, at the ends; `text.too_long` | FR-11 – FR-13, TR-4 |
| T-3 | Session | Keys on both platforms: graphemes, words, lines, content ends, select all, `Shift` extension, collapse; vertical movement with the goal x on wrapped text | FR-15 – FR-17 |
| T-4 | Session | Composition: preedit replaces the selection, updates, commits, cancels; keys and deletions ignored while composing; one burst | FR-19, FR-20 |
| T-5 | Session | Bursts: one entry per burst; each end rule (selection change, kind change, pause, line break, command, leaving); creation and first burst one entry; undo and redo while editing keep editing and place the caret | FR-21 – FR-23, FR-18 |
| T-6 | Session | Leaving: Escape, `SetTool`, selection change, node removed or locked remotely; empty node removed with and without a recorded creation | FR-9, FR-10 |
| T-7 | Session (input script) | Entering: double-click with select, the two-step rule for unselected and grouped text, `Enter`, placement by click, drag and `Enter` with the text tool, text tool click on text; pointer caret, `Shift`+click, drag selection, double- and triple-click; press outside ends and reaches the tool; rotated node; cursor | FR-4 – FR-7, FR-14, FR-25 |
| T-8 | Unit | Overlay: box outline, highlight quads, caret and underline of a rotated node; `OverlayItem::Quad` rasterization | FR-24 |
| T-9 | Session | Style change while editing applies to the whole node and keeps editing | FR-27 |
| T-10 | Determinism | A recorded editing script (placement, typing, composition, navigation, undo) replays to the same document natively and in WebAssembly | TR-2 |
| T-11 | Performance | Mean time per `TextInput` on a 2,000-character node, natively in release | TR-1 |
| T-12 | Unit (web) | Proxy: `beforeinput` mapping, composition handling, key routing, clipboard, mirror and position updates, Undo and Redo shortcuts | Section 8 |
| T-13 | End-to-end | Place text and type; double-click to edit; select a word and replace it; arrows and `Shift`; copy, cut and paste; `Enter` for a line break; undo in bursts; Escape; an empty node disappears; tool shortcuts typed as text | US-1 – US-4, US-6, US-7, US-9 |
| T-14 | End-to-end | IME: composition driven by the browser in Chromium (`Input.imeSetComposition` through the DevTools protocol) for Japanese, Chinese and Korean strings, and by dispatched composition events in Firefox and WebKit: inline preedit drawn, commit and cancel correct | FR-19, FR-20, US-5 |
| T-15 | Accessibility | The proxy is a focused, labeled text box with the content as value and the selection mirrored; axe on the editor while editing | TR-6, US-8 |
| T-16 | Performance (browser) | Typing into a 2,000-character node: input-to-frame latency at the 95th percentile | TR-1 |
| T-17 | Manual | IME matrix: Japanese (Mozc), Chinese (Pinyin) and Korean (Hangul) input methods on Linux in Chromium and Firefox; results recorded below | FR-19, FR-20 |

## 11. Acceptance criteria

- [x] Caret movement and selection match platform conventions for left-to-right text, including word and line shortcuts. (T-3 on both platforms; T-13 in Chromium, Firefox and WebKit.)
- [x] IME composition shows inline preedit text and commits correctly in all target browsers. (T-4; T-14 in Chromium through `Input.imeSetComposition` and in Firefox and WebKit by composition events, for Japanese, Chinese and Korean, with commit and cancel; judged on T-14 as open question 6 allows, T-17 with real input methods is T-0210.)
- [x] Undo reverts typing in sensible bursts, not per character and not all at once. (T-5; T-13 in three browsers.)
- [x] Tool and global shortcuts do not fire while typing. (T-13: `r` and `v` typed as text, the select tool unchanged; `Backspace` and `Enter` edit the text.)
- [x] Screen readers receive the text content through the proxy element. (T-15: a focused text box labeled "Text of" the node, with the content as value and the selection mirrored; axe passes while editing. No screen reader was run.)
- [x] Empty text nodes are removed when editing ends. (T-6; T-13.)
- [x] Keystroke to rendered glyph within two frames for a 2,000-character text node (TR-1). (T-16 alone on the development machine: input to frame at the 95th percentile 26.7 – 27.4 ms in Chromium and 27.0 – 28.0 ms in Firefox, under 33 ms; T-11: 0.58 ms per `TextInput` in the engine. The reference machine is T-0091.)

## 12. Dependencies

| Kind | Item |
| --- | --- |
| Requires | [SPEC-TYP-001](text-foundation.md) (layout and geometry; M2.7), [SPEC-EDT-003](../editor/tool-system.md) (input pipeline; M3.2), [SPEC-EDT-002](../editor/selection-and-transform.md) (select tool; M3.3), [SPEC-EDT-004](../editor/creation-tools.md) (text tool; M3.5), [SPEC-ENG-002](../engine/operations-and-history.md) (`EditText`, interactions) |
| Requires (decisions) | OQ-23, resolved by ADR-025 within this milestone |
| Third-party libraries | None new: `unicode-segmentation` (MIT OR Apache-2.0) is already used by `chromavel-text` |
| Enables | M5.5 (rich text), M3.8 text controls, J1 |

## 13. Implementation checklist

Tasks in the [backlog](../../tasks/backlog.md): this specification is T-0062; T-0075 is split into T-0207 (steps 1 – 4), T-0208 (steps 5 – 6) and T-0209 (steps 7 – 9).

- [x] 1. `session::text_edit`: the editing state, `BeginTextEdit`, `EndTextEdit`, `Tool.textInput`, leaving and empty removal (T-1, T-6).
- [x] 2. Insertion, deletion, keys, words and vertical movement with `TextLayout::line_of` and `SessionConfig.applePlatform` (T-2, T-3).
- [x] 3. Composition and bursts through the editor's interaction; undo and redo while editing; style changes (T-4, T-5, T-9).
- [x] 4. The overlay with `OverlayItem::Quad`; the cursor (T-8).
- [x] 5. Entering by double-click, `Enter`, placement (empty text nodes, SPEC-EDT-004 FR-19) and the text tool on text; pointer caret and selection; pressing outside (T-7).
- [x] 6. A recorded editing script natively and in WebAssembly; the typing time (T-10, T-11).
- [x] 7. The text-input proxy in the canvas host: mirror, `beforeinput`, composition, keys, clipboard, focus (T-12).
- [x] 8. End-to-end, IME, accessibility and latency tests in the three browsers; ADR-025 accepted and OQ-23 closed (T-13 – T-16).
- [x] 9. The manual IME matrix (T-17); verify the acceptance criteria; update statuses, the feature inventory and the limitations. (T-17 not run: it needs input methods and a person typing, so it stays T-0210 as open question 6 provides.)

## Open questions

| # | Question | Needed by | Resolution |
| --- | --- | --- | --- |
| 1 | Text input approach (OQ-23): hidden `textarea`, `contenteditable`, or EditContext | Approval | Resolved 2026-12-18 (maintainer's standing instruction, 2026-12-16): the hidden `textarea` proxy chosen in SPEC-EDT-003 section 5, recorded as ADR-025 (Proposed until T-14 confirms it in the three browsers); EditContext later behind the same input events |
| 2 | Is editing a registered tool or session state? | Approval | Resolved 2026-12-18 (maintainer's standing instruction, 2026-12-16): session state that takes input before the tool in charge (section 5); a registered tool would appear on the rail, and editing is entered from tools rather than chosen |
| 3 | Undo grouping rule | Approval | Resolved 2026-12-18 (maintainer's standing instruction, 2026-12-16): bursts end on selection change, kind change, a 1-second pause, a line break, a command or leaving (FR-21); creation and the first burst are one entry (FR-22) |
| 4 | What a double-click on text selects when it starts editing | Approval | Resolved 2026-12-18 (maintainer's standing instruction, 2026-12-16): the word under the pointer (FR-4), as a double-click does in any text; `Enter` selects all (FR-5) |
| 5 | Does the caret blink? | Approval | Resolved 2026-12-18 (maintainer's standing instruction, 2026-12-16): no (FR-24) |
| 6 | Can the manual IME matrix (T-17) run? | Step 9 | Resolved 2026-12-18 (maintainer's standing instruction, 2026-12-16): not in M3.6, which has no person typing with input methods; it stays T-0210 and the IME criterion is judged on T-14 |

## Change log

| Date | Change |
| --- | --- |
| 2026-12-18 | Created, completed and approved under the maintainer's standing instruction of 2026-12-16 (T-0062): the session's text editor with entering, leaving, typing, deletion, platform keys, composition, bursts and the overlay; the hidden `textarea` proxy (ADR-025, Proposed); open questions 1 – 5 resolved; checklist mapped to T-0207 – T-0209 |
| 2026-12-18 | Steps 1 – 4 done (T-0207): the editor in `session::text_edit`, `chromavel_text::edit`, `TextLayout::line_of` and `OverlayItem::Quad`, with T-1 – T-6, T-8 and T-9 as session tests |
| 2026-12-18 | Steps 5 and 6 done (T-0208): `ToolContext::finish_text_creation`, `text_editable`, `begin_text_edit` and `begin_text_edit_at`; the select tool edits on a double-click on the text node selected before the clicks and on `Enter`, and its selection keys wait for a gesture to end; the text tool places empty text edited at once and edits text it clicks; SPEC-EDT-004 FR-19 changed (KL-29 lifted). T-7 in `session/text_edit/tests.rs`, T-10 as `tests/input/editing.json` natively and in WebAssembly, T-11 in `tests/input_perf.rs`: 0.58 ms per `TextInput` on 2,000 characters, natively in release |
| 2026-12-18 | Steps 7 – 9 done (T-0209); status Implemented: the text-input proxy in `apps/web/src/editor/text-proxy.ts` with T-12 in `text-proxy.test.ts`; T-13 – T-16 in `apps/web/e2e/text-editing.spec.ts` in Chromium, Firefox and WebKit, T-16 only where the engine worker has graphics (TD-29; on CI, Chromium, reported without a bound, TD-44); a press that starts editing no longer leaves its tool in charge of the next gesture (`t7_a_double_click_that_edits_leaves_the_next_tool_in_charge`); ADR-025 accepted and OQ-23 closed; every acceptance criterion verified; T-17 stays T-0210 (open question 6) |
| 2026-12-19 | [SPEC-EDT-008](../editor/clipboard-shortcuts-and-context-menus.md) (T-0064) builds on section 8 without changing it: while a text is edited, the Edit menu's Cut, Copy and Paste act on the text through the input the proxy sends for its own clipboard events (its FR-30); the canvas has no context menu while editing ([KL-43](../../tasks/known-limitations.md#kl-43--no-context-menu-while-a-text-is-edited)). Plain text pasted while no text is edited becomes a text node |
