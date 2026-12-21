# SPEC-EDT-003 — Tool System and Input Pipeline

| | |
| --- | --- |
| **Status** | Implemented |
| **Milestone** | [M3.2](../../roadmap/phase-03-editor.md#m32--tool-system-and-input-pipeline) |
| **Features** | Foundation for ED-06 – ED-08 and every later tool; the hand tool of ED-03 |
| **Priority** | P0 |
| **Owner crates and packages** | `chromavel-engine` (`session::tools`, `session::gestures`, the hand tool, input scripts), `chromavel-render` (`overlay`), `apps/web/src/editor` (canvas host input, tool rail) |
| **Last updated** | 2026-12-17 |

## 1. Feature overview

The path from a pointer or key on the canvas to an engine tool, and back to the screen: the canvas host forwards raw pointer and key events; the session turns them into gestures (press, drag past a threshold, click, release), hands them to the active tool, runs the tool's document changes as one interaction, reports the tool's cursor and draws its overlay. Tools are registered, switched, temporarily replaced (Space for the hand) and cancelled the same way for every tool, so later tools (select, shapes, text, pen) implement only their own behavior. This specification also settles how text input and IME composition will reach the engine ([OQ-23](../../architecture/open-questions.md#oq-23-text-input-and-ime-proxy)), which SPEC-TYP-002 implements in M3.6.

The first and only tool of this milestone is the hand tool: it takes over panning by drag from the canvas host (SPEC-EDT-001 FR-5).

Out of scope: the select tool and its overlays (SPEC-EDT-002, M3.3 and M3.4), creation tools (SPEC-EDT-004, M3.5), text editing and the implementation of the text-input proxy (SPEC-TYP-002, M3.6), context menus (SPEC-EDT-008, M3.10), overlay labels (with the transform readouts of M3.4), tool options and their panel (with the first tool that has options, M3.5), and pen tilt (Phase 8 brushes; pressure is carried).

## 2. User stories

- **US-1:** As a user, I pick a tool from the tool rail or by its key, and the canvas behaves according to that tool.
- **US-2:** As a user, I hold Space (or drag with the middle button) to pan with any tool, and get my tool back when I let go.
- **US-3:** As a user, Escape abandons whatever I am dragging and leaves the design exactly as it was.
- **US-4:** As a user typing in a field, my keys type; they never switch tools or pan the canvas.
- **US-5:** As a developer, I write a tool as one engine type, register it, and test it headlessly with recorded input.

## 3. Functional requirements

### Input from the host

| ID | Requirement |
| --- | --- |
| FR-1 | The canvas host forwards every pointer event over the canvas to the engine as `PointerDown`, `PointerMove`, `PointerUp`, `PointerCancel` and `PointerLeave` input (section 7), with the position in canvas CSS pixels (SPEC-EDT-001 FR-1), button, buttons, modifiers, pointer type and pressure; a move carries the positions of the coalesced events it replaces. A press on a ruler ([SPEC-EDT-011](rulers-guides-snapping.md) FR-26) is sent the same way, with the position in canvas CSS pixels (outside the canvas) and `ruler`, the axis of the guides that ruler creates; the session, not the tool, then drags a guide. Interpretation happens in the engine. |
| FR-2 | The host captures the pointer on `PointerDown`. A browser `pointercancel`, or a loss of capture while the pointer is down, is sent as `PointerCancel`. |
| FR-3 | A second touch point while one is down cancels the first touch's gesture (`PointerCancel`); two touch points pan and pinch as in SPEC-EDT-001 FR-5 (`Pan`, `Pinch`). |
| FR-4 | Keyboard events go to the focused DOM control first. The host forwards a key to the engine as `KeyDown` or `KeyUp` only when: focus is on the canvas and no shortcut handled the key; or the key is Space and focus is neither in a text field nor on a control that Space activates (SPEC-EDT-001 section 8); or the key is Escape while a pointer is down on the canvas; or the key is a modifier and focus is not in a text field. |
| FR-5 | When the window loses focus the host sends `Blur`: the engine treats every held key as released. |
| FR-6 | The host applies the cursor the engine reports (section 7, `Tool` view model) to the canvas. |

### Gestures

| ID | Requirement |
| --- | --- |
| FR-7 | One pointer drives a gesture at a time: the first `PointerDown` while no pointer is down starts it; other pointers' events are ignored until it ends with `PointerUp` or `PointerCancel`. |
| FR-8 | A gesture is a press; it becomes a drag when the pointer has moved more than the drag threshold from the press position: 4 CSS px for mouse and pen, 8 CSS px for touch. A release before that is a click. |
| FR-9 | A press within 500 ms and 4 CSS px of the previous press with the same button continues a click series (`clickCount` 2, 3, …); otherwise its count is 1. Times come from the `input` message's `time`; input without a time never continues a series. |
| FR-10 | Pointer moves with no gesture are hover; `PointerLeave` ends hover. |
| FR-11 | Modifier changes during a gesture or hover, from key input or a pointer event's modifiers, reach the tool at once, so constraints follow Shift without waiting for the next move. |
| FR-12 | The secondary button never starts a tool gesture; it opens the canvas's context menu of [SPEC-EDT-008](clipboard-shortcuts-and-context-menus.md), except during a gesture or while a text is edited. |

### Tools

| ID | Requirement |
| --- | --- |
| FR-13 | Tools are registered in the session's tool registry under namespaced IDs (`chromavel.tool.hand`); the session refers to no tool by ID. The active tool at session start is the first registered tool. |
| FR-14 | `SetTool` makes a registered tool active; an unknown ID fails with `tool.not_found` and changes nothing. The active tool is editor state: allowed in read-only sessions, not undoable, not saved, kept across `NewDocument` and `LoadDocument`. |
| FR-15 | A tool may declare temporary triggers: holding Space, or dragging with the middle button. While Space is held, or for the duration of a middle-button gesture, the first registered tool declaring that trigger handles input instead of the active tool; the active tool does not change. Space pressed during another tool's gesture takes effect when that gesture ends, if Space is still held. Space released during the temporary tool's gesture keeps that tool until the gesture ends. |
| FR-16 | A tool changes the document only through one interaction per gesture (SPEC-ENG-002, "Interaction semantics"): begun when the tool asks, previewed on every update, committed as one history entry when the tool commits. |
| FR-17 | Escape while a gesture is in progress cancels it: the session reverts the tool's interaction, so the document and history are exactly as before the gesture began, and tells the tool to drop its gesture state; the rest of that pointer's gesture is ignored. `PointerCancel` does the same. Escape with no gesture in progress reaches the tool as a key. |
| FR-18 | A command that commits the active interaction (SPEC-ENG-003, "Interactions"), `SetTool`, `NewDocument` and `LoadDocument` interrupt a gesture in progress: the interaction is committed (or discarded with the old document) and the tool drops its gesture state; the rest of that pointer's gesture is ignored. |
| FR-19 | The tool in charge reports a cursor, which may depend on its state and on what the pointer hovers; the session publishes it when it changes. |
| FR-20 | The tool in charge may draw an overlay: rectangles and lines in canvas CSS pixels, drawn over the document at device-pixel precision, never exported. The session rebuilds it after each input, command and viewport change, and requests a frame only when it changed. Below the tool's overlay the session draws the grids and the guides, and above it the smart guides ([SPEC-EDT-011](rulers-guides-snapping.md) FR-14, FR-25, FR-39). |

### Hand tool

| ID | Requirement |
| --- | --- |
| FR-21 | The hand tool pans by the pointer's movement while dragging with the primary or middle button, measured from the press (the threshold's distance is not lost), within the pan limit of SPEC-EDT-001 FR-8. Its cursor is an open hand, and a closed hand while dragging. It declares both temporary triggers. |
| FR-22 | The tool rail offers the hand tool, and `H` selects it. |

### Input scripts

| ID | Requirement |
| --- | --- |
| FR-23 | A sequence of `input` messages with their times, recorded as JSON, replays through a session deterministically: the same document, history, viewport, view-model events and overlay every time, natively and in WebAssembly. Command scripts (SPEC-RND-001) accept such input as steps. |

## 4. Technical requirements

| ID | Requirement |
| --- | --- |
| TR-1 | Handling one input event in the engine (gesture recognition, the tool, previews, view models and overlay, without drawing) takes under 1 ms on average on a 1,000-node document in a native release build. |
| TR-2 | Pointer events are forwarded without waiting for React rendering (SPEC-EDT-001 TR-3). The host sends at most one `PointerMove` per browser event and folds coalesced events into it. |
| TR-3 | Overlay lines are 1 device pixel wide. A horizontal line at `y` covers the device-pixel row `⌊y × ratio⌋`, a vertical one the column `⌊x × ratio⌋`; a rectangle's edges round to the nearest device pixel. Colors are drawn exactly, blending with the document only by their alpha. |
| TR-4 | An overlay change redraws the frame without invalidating or re-rasterizing content. |
| TR-5 | Malformed input (non-finite positions, wrong field types) never panics: it is answered with a `bridge.malformed_message` notice (SPEC-ENG-003) and changes nothing. |
| TR-6 | Gesture recognition and tools use no clock or randomness of their own, only event data and message times (FR-23). |

## 5. Architecture considerations

- **Ownership.** Interpretation of input, tool state, cursors and overlays live in the engine ([ADR-017](../../architecture/technical-decisions.md#adr-017-tools-and-interaction-logic-live-in-the-engine)); the canvas host only captures and forwards ([frontend-architecture.md](../../architecture/frontend-architecture.md#input-handling)). The tool trait and interaction model are those of [rust-engine-architecture.md](../../architecture/rust-engine-architecture.md#tools-and-interactions), refined in section 6.
- **Pipeline in the session.** `Session::handle_input_at` (SPEC-EDT-001) takes the pointer and key events too. They pass through the gesture recognizer (`session::gestures`), which applies FR-7 – FR-12 and produces `ToolInput` (section 6) for the tool in charge: the temporary tool if one applies (FR-15), otherwise the active tool. `Wheel`, `Pinch` and `Pan` keep their direct interpretation and do not reach tools.
- **Tools in the session.** The session owns the tool registry. To call a tool, it takes the tool out of the registry for the call and lends it a `ToolContext` over the session, so a tool reads the document, selection, viewport and hit tests ([SPEC-ENG-005](../engine/hit-testing.md)) and acts only through the context's methods: pan and zoom (the viewport code of SPEC-EDT-001), and begin, preview, commit or cancel its interaction. That interaction is the session's one active interaction (SPEC-ENG-003 section 5), owned by the tool rather than by a client ID, so the existing rules apply: a document-changing command commits it, and a read-only session refuses to begin it. Escape and `PointerCancel` are handled by the session, not by tools, so no tool can leave a cancelled gesture applied (FR-17).
- **Temporary triggers are data.** A tool declares its triggers; the session looks up the first registered tool declaring a trigger. Nothing in the session names the hand tool (FR-13).
- **Built-in tools** register in `session::tools::register_builtin`, like the built-in command resolvers. Tools are stored as instances, one per session, rather than as factories: every session creates its own registry, so an instance per session gives the same isolation with less code.
- **Overlay.** `chromavel_render::overlay::OverlayList` holds the primitives. The renderer keeps the last list (`Renderer::set_overlay`) and draws it in screen mode after the document and artboard outlines, as solid quads from the swatch atlas with the existing quad pipeline, so no new shader or pipeline is needed and the WebGL2 path is the WebGPU path. Setting a different list marks the frame dirty without invalidating content (TR-4). Export mode never draws it.
- **Keys.** Tool shortcuts (`H`) are commands of the UI's command registry dispatching `SetTool`, so they follow the registry's rules for text fields (SPEC-EDT-010). Keys that tools interpret (Escape, Space, modifiers; later arrows, Enter, Tab) reach the engine by FR-4.
- **Text input and IME (OQ-23).** Approach chosen here, implemented by SPEC-TYP-002 in M3.6, where a prototype across browsers confirms it: a hidden, focused `textarea` inside the canvas host (the "text-input proxy" of the frontend architecture), positioned at the caret rectangle the engine reports, so that IME candidate windows, mobile keyboards, dictation and screen readers attach to it. The host forwards its `beforeinput` and composition events as `TextInput { text }`, `Composition { text, selection }` (an update while composing) and `CompositionEnd { text }` input; the engine edits the text through ops and reports the caret rectangle and the surrounding text the proxy needs in an optional `textInput` field of the `Tool` view model. While that field is set, keys go to the proxy, so FR-4's rules for text fields apply to it. The EditContext API may replace the `textarea` where supported, behind the same input events, after M3.6. None of these events exists before M3.6.
- **Decisions forced:** none beyond this specification. The protocol additions are additive (section 7); the protocol version does not change.

## 6. Data structures

```rust
// chromavel_engine::session::tools
pub trait Tool {
    /// Namespaced, stable ID: `chromavel.tool.hand`.
    fn id(&self) -> &str;
    /// Temporary triggers this tool answers (FR-15); none by default.
    fn triggers(&self) -> &[Trigger] { &[] }
    /// One gesture or key input.
    fn on_input(&mut self, ctx: &mut ToolContext<'_>, input: &ToolInput);
    /// The cursor for the current state and hover target.
    fn cursor(&self) -> Cursor;
    /// Overlay primitives in canvas CSS pixels; none by default.
    fn overlay(&self, view: &ToolView<'_>, out: &mut OverlayList) {}
    /// The readout of a gesture in progress (SPEC-EDT-002 FR-31); none by default.
    fn readout(&self) -> Option<Readout> { None }
    /// A remote transaction left the gesture's preview impossible to apply: preview
    /// it again over the new state; `false`, the default, cancels the gesture.
    fn rebase(&mut self, ctx: &mut ToolContext<'_>) -> bool { false }
    /// The gesture ended without the tool: cancelled (the session reverted the
    /// interaction) or interrupted (the session committed it). Drop gesture state.
    fn cancel(&mut self);
}

pub enum Trigger { Space, MiddleButton }

pub enum ToolInput {
    Hover { position: Point, modifiers: Modifiers },
    Leave,
    Press { position: Point, button: PointerButton, modifiers: Modifiers,
            pointer_type: PointerType, pressure: f64, click_count: u32 },
    DragStart { start: Point, position: Point, modifiers: Modifiers },
    Drag { start: Point, position: Point, coalesced: Vec<Point>, modifiers: Modifiers },
    DragEnd { start: Point, position: Point, modifiers: Modifiers },
    Click { position: Point, modifiers: Modifiers, click_count: u32 },
    Modifiers { modifiers: Modifiers },
    Key { key: String, code: String, modifiers: Modifiers, repeat: bool, down: bool },
}

/// What a tool may do (positions in canvas CSS px).
impl ToolContext<'_> {
    pub fn view(&self) -> ToolView<'_>;           // document, page, selection, viewport
    pub fn hit(&self, position: Point, scope: HitScope) -> Vec<NodeId>; // SPEC-ENG-005, 4 px tolerance
    pub fn pan_by(&mut self, delta: Vec2);
    pub fn zoom_about(&mut self, anchor: Point, factor: f64);
    pub fn begin_interaction(&mut self) -> Result<(), EngineError>;   // commits any active one
    pub fn preview(&mut self, ops: Vec<Op>, label: Label) -> Result<(), EngineError>;
    pub fn commit_interaction(&mut self);
    pub fn cancel_interaction(&mut self);
    pub fn time(&self) -> Option<f64>;             // the input's time on the host clock
    pub fn interaction_active(&self) -> bool;      // a command may have committed it
}

// chromavel_engine::protocol
pub struct Modifiers { pub shift: bool, pub alt: bool, pub command: bool } // `command`: Ctrl, or Cmd on Apple platforms ("mod" on the wire)
pub enum PointerButton { Primary, Middle, Secondary, Other }
pub enum PointerType { Mouse, Pen, Touch }
pub enum Cursor { Default, Pointer, Grab, Grabbing, Crosshair, Move, Text, NotAllowed }

// chromavel_render::overlay
pub struct OverlayList { pub items: Vec<OverlayItem> }
pub enum OverlayItem {
    /// `stroke`: a 1-device-pixel border inside `rect`.
    Rect { rect: Rect, fill: Option<Color>, stroke: Option<Color> },
    /// 1 device pixel wide.
    Line { from: Point, to: Point, color: Color },
}
```

```ts
// View model, generated from Rust
type ToolState = {
  tools: string[];  // registered tool IDs, in registration order
  active: string;   // the active tool
  current: string;  // the tool in charge: the temporary tool while one applies, else `active`
  cursor: Cursor;   // "default" | "pointer" | "grab" | "grabbing" | "crosshair" | "move" | "text" | "not-allowed"
};
```

The cursor names are CSS cursor values, so the host applies them unchanged.

**File-format impact:** none.

## 7. API or engine interfaces

All additive to SPEC-ENG-003; the protocol version does not change. Positions are canvas CSS pixels.

| Interface | Kind | Description |
| --- | --- | --- |
| `InputEvent::PointerDown { pointerId, position, button, buttons, modifiers?, pointerType, pressure?, ruler? }` | Input | `button` is `"Primary" \| "Middle" \| "Secondary" \| "Other"`; `buttons` the browser's bit mask; `modifiers` `{ shift?, alt?, mod? }` (absent: false); `pointerType` `"Mouse" \| "Pen" \| "Touch"`; `pressure` 0 – 1, default 0.5; `ruler` `"horizontal" \| "vertical"` for a press on a ruler (SPEC-EDT-011 FR-26), absent on the canvas |
| `InputEvent::PointerMove { pointerId, position, buttons, modifiers?, pointerType, pressure?, coalesced? }` | Input | `coalesced`: earlier positions folded into this event, oldest first |
| `InputEvent::PointerUp { pointerId, position, button, buttons, modifiers?, pointerType }` | Input | |
| `InputEvent::PointerCancel { pointerId }` | Input | FR-2, FR-3, FR-17 |
| `InputEvent::PointerLeave { pointerId }` | Input | FR-10 |
| `InputEvent::KeyDown { key, code, modifiers?, repeat? }` / `KeyUp { key, code, modifiers? }` | Input | `key` and `code` as the browser's `KeyboardEvent` reports them |
| `InputEvent::Blur` | Input | FR-5 |
| `SetTool { tool }` | Command (editor state) | FR-14; fails with `tool.not_found` |
| `ViewModel Tool` | Event | `ToolState`, sent when it changes, like the other view models; `GetViewModel { model: "Tool" }` returns it |
| `Session::register_tool(Box<dyn Tool>)` | Rust | Adds a tool; a duplicate ID fails with `tool.duplicate` |
| `Renderer::set_overlay(OverlayList)` | Rust | The overlay of the next screen frames (FR-20, TR-4) |
| Script step `{ "input": InputEvent, "time"?: number }` | Script | FR-23; `chromavel_engine::script::gestures` builds drags and clicks as such steps for tests |

The bridge's planned `CursorChanged` event (SPEC-ENG-003 section 6) is replaced by the `cursor` field of the `Tool` view model.

Input without a document goes through the gesture recognizer and the tools, which find nothing to act on. A pointer event whose `pointerId` is not the gesture's is ignored (FR-7).

*Error codes introduced:*

| Code | When |
| --- | --- |
| `tool.not_found` | `SetTool` names a tool that is not registered |
| `tool.duplicate` | `register_tool` with an ID already registered |

## 8. UI requirements

- **Tool rail:** a vertical toolbar at the left edge of the canvas region, named "Tools", with one toggle button per registered tool in registration order; the active tool's button is pressed. Each button has an icon and the tool's name as its accessible name, and a tooltip with the name and shortcut ("Hand (H)"). Arrow keys move between buttons (toolbar navigation); Enter or Space selects. A tool without a message in the catalog is labeled with its ID.
- **Shortcuts:** `H` selects the hand tool, through the command registry; it does not apply while focus is in a text field. Tool switches are not announced separately: the pressed state of the rail's buttons is exposed.
- **Cursor:** the canvas shows the engine's cursor; it replaces the hand cursors the host set in M3.1.
- **Focus:** pressing on the canvas focuses the canvas host's application element, so Escape and tool keys reach the engine afterwards.
- **Localization:** the tool names and the rail's name are in the message catalog.

## 9. Edge cases

| Case | Expected behavior |
| --- | --- |
| Pointer leaves the canvas mid-drag | Capture keeps the gesture until release (FR-2) |
| Capture lost mid-drag (window switch, element removed) | `PointerCancel`: the gesture is cancelled and the document restored (FR-17) |
| Escape mid-drag, then the pointer keeps moving | Nothing more happens until the pointer is released |
| Space pressed mid-drag of another tool | No switch until that gesture ends; then the temporary tool applies if Space is still held (FR-15) |
| Space released mid-drag of the hand | The drag pans until release, then the active tool returns |
| Space held, window loses focus | `Blur`: Space released; the active tool returns when no gesture is in progress |
| Middle-button press while a primary drag is in progress | Ignored (FR-7) |
| Second touch during a one-finger gesture | The first gesture is cancelled; two-finger pan and pinch follow (FR-3) |
| Command during a gesture (Undo from the menu, a panel edit) | The interaction is committed, then the command runs; the gesture ends (FR-18) |
| `SetTool` during a gesture | The interaction is committed; the gesture ends; the new tool is active |
| New document during a gesture | The interaction is discarded with the old document; the gesture ends |
| Read-only session | The hand pans; a tool's `begin_interaction` fails with `session.read_only` and the tool does nothing |
| A remote transaction makes the applied preview impossible | The tool previews its gesture again over the new state (`Tool::rebase`); if it cannot, the gesture is cancelled |
| A tool's preview fails (invalid op) | The previous preview stays applied (SPEC-ENG-003); the tool decides whether to cancel |
| No document | The hand changes nothing (SPEC-EDT-001: viewport input needs a document); `SetTool` succeeds |
| Hover over nothing, or no hover | The tool's default cursor |
| Many moves per frame | Each is handled; the frame draws the last overlay once |
| Device lost during a gesture | The renderer recovers (SPEC-RND-001 FR-11) with the overlay kept; the gesture is unaffected |

## 10. Testing scenarios

| ID | Level | Scenario | Covers |
| --- | --- | --- | --- |
| T-1 | Unit | Gesture recognizer: thresholds for mouse, pen and touch; click versus drag; click series by time and distance; one gesture pointer at a time; secondary button ignored | FR-7 – FR-10, FR-12 |
| T-2 | Session (input script) | A test tool that moves the selection: a drag past the threshold previews, release commits one history entry; Escape mid-drag and `PointerCancel` mid-drag leave the document and history exactly as before the gesture (the revision advances, as for any revert: SPEC-ENG-002 FR-14) | FR-16, FR-17 |
| T-3 | Session | Interruptions: a document-changing command, `Undo`, `SetTool` and `NewDocument` during a gesture end it as FR-18 says; the rest of the gesture is ignored | FR-18 |
| T-4 | Session | Hand tool: a drag pans by the pointer's movement from the press; a middle-button drag pans with another tool active; Space switching, Space pressed mid-gesture of another tool, Space released mid-drag, `Blur` | FR-15, FR-21 |
| T-5 | Session | Registry and `SetTool`: registration order, default tool, duplicate IDs, unknown IDs, the `Tool` view model and its patches, read-only sessions | FR-13, FR-14 |
| T-6 | Session | Cursor: the hand's open and closed hand; a test tool's cursor follows the hit test under the pointer; `PointerLeave` restores its default | FR-19 |
| T-7 | Session | Modifier changes from keys reach the tool during a drag and while hovering | FR-11 |
| T-8 | Session (determinism) | A recorded input script (JSON) replayed twice natively, and through a command script's `input` steps, gives identical documents, history, viewports, events and overlays; the same script in WebAssembly gives the same results | FR-23, TR-6 |
| T-9 | GPU (software adapter) | Overlay pass: rectangles and lines at ratios 1 and 2 land on the exact device pixels with exact colors; export mode draws none; changing the overlay redraws without rasterizing content | FR-20, TR-3, TR-4 |
| T-10 | Performance | Mean time per input event on a 1,000-node document, with the hand tool and with the test tool's previews | TR-1 |
| T-11 | Unit (web) | Canvas host forwarding: pointer events with capture and coalesced positions, cancel and lost capture, the second touch, the key routing rules of FR-4, `Blur`, the cursor applied from the store | FR-1 – FR-6, TR-2 |
| T-12 | End-to-end | The hand tool selected from the rail and by `H`; a primary drag, Space-drag and a middle-button drag pan through the engine; the cursor shows the open and closed hand | FR-15, FR-21, FR-22 |
| T-13 | End-to-end | With focus in the zoom field, typing `h` and Space goes into the field and neither switches tools nor pans | FR-4, US-4 |
| T-14 | Accessibility | Tool rail: toolbar role and name, labeled toggle buttons with pressed state, keyboard operation; axe on the editor | Section 8 |
| T-15 | Robustness | Malformed pointer and key input produces a notice and no change | TR-5 |

## 11. Acceptance criteria

- [x] Tools are registered through the registry; none is hard-coded in the session.
- [x] Cancelling an interaction (Escape or a cancelled pointer) leaves the document and history exactly as before it began.
- [x] Recorded input scripts replay deterministically in native tests.
- [x] The cursor changes according to the active tool and hover target.
- [x] The hand tool pans from the rail, from `H`, with Space held and with the middle button.
- [x] Keyboard focus in a text field keeps tool shortcuts and Space from acting on the canvas.
- [x] Overlay primitives are drawn at device-pixel precision and never exported.
- [x] Input handling takes under 1 ms per event in the engine.

## 12. Dependencies

| Kind | Item |
| --- | --- |
| Requires | M3.1 ([SPEC-EDT-001](viewport-navigation.md)), [SPEC-ENG-002](../engine/operations-and-history.md) (interactions), [SPEC-ENG-003](../engine/engine-bridge.md), [SPEC-ENG-005](../engine/hit-testing.md), [SPEC-RND-001](../rendering/compositor.md) |
| Requires (decisions) | ADR-005 (accepted in M3.1), ADR-017; OQ-23 (approach chosen here, confirmed in M3.6) |
| Third-party libraries | None new |
| Enables | SPEC-EDT-002 (select tool), SPEC-EDT-004 (creation tools), SPEC-TYP-002 (text editing), SPEC-VEC-003 (pen) |

## 13. Implementation checklist

Tasks in the [backlog](../../tasks/backlog.md): steps 1 – 4 are T-0178; 5 is T-0179; 6 – 8 are T-0180.

- [x] 1. Protocol: pointer, key and `Blur` input, `Modifiers`, `Cursor`, `SetTool`, the `Tool` view model and its client store; generated types.
- [x] 2. Gesture recognizer with T-1; the `Tool` trait, registry, `ToolContext` and the tool-owned interaction; Escape, cancel and interruptions (T-2, T-3, T-5, T-6, T-7, T-15).
- [x] 3. Hand tool and temporary triggers; `Pan` input kept for two-finger touch (T-4).
- [x] 4. Input scripts: `input` steps in command scripts, the gesture helpers, a recorded script and the determinism test (T-8); the performance test in `just test-rust` (T-10).
- [x] 5. Overlay list and the overlay pass in `chromavel-render`; the session's overlay plumbing (T-9).
- [x] 6. Canvas host: raw pointer forwarding with capture and coalesced events, key routing, `Blur`, the engine's cursor; the host's own pan drag removed (T-11).
- [x] 7. Tool rail, the `H` shortcut and the tool messages (T-12 – T-14).
- [x] 8. Update documentation: this specification's status, the milestone, the frontend and engine architecture, limitations and debt.

## Open questions

| # | Question | Needed by | Resolution |
| --- | --- | --- | --- |
| 1 | Default tool before the select tool exists | Step 2 | Resolved (2026-12-17): the first registered tool, the hand, until M3.3 registers the select tool first |
| 2 | Cursor as an event (`CursorChanged`) or in a view model? | Step 1 | Resolved (2026-12-17): the `cursor` field of the `Tool` view model, which already skips unchanged values |
| 3 | Text-input approach (OQ-23) | M3.6 | Hidden `textarea` proxy at the caret (section 5), specified by [SPEC-TYP-002](../typography/text-editing.md) and recorded as [ADR-025](../../architecture/technical-decisions.md#adr-025-text-input-through-a-hidden-textarea-proxy); the input events are `TextInput`, `TextDelete`, `Composition` and `CompositionEnd` |
| 4 | Custom cursor images (rotation, resize at an angle) | M3.4 | Open; CSS cursor names until then |

## Change log

| Date | Change |
| --- | --- |
| 2026-12-17 | Created, completed and approved under the maintainer's standing instruction of 2026-12-16 (T-0060): gestures in the engine with a 4 px (8 px touch) threshold and click series; tools as registered instances with temporary triggers; Escape and pointer cancel handled by the session; interruptions commit; the hand tool replaces the host's pan drag; the cursor in a `Tool` view model; overlay rectangles and lines drawn with the quad pipeline; input scripts; the text-input proxy approach for OQ-23; checklist mapped to T-0178 – T-0180 |
| 2026-12-17 | Steps 1 – 4 done (T-0178): `protocol::input` (`Modifiers`, `PointerButton`, `PointerType`, `Cursor`, `ToolState`); the pointer, key and `Blur` variants of `InputEvent`; `SetTool`; the `Tool` view model, seeded at revision 0 with the registered tools so that the first command sends no patch, and its client store; `session::gestures`; `session::tools` with `Tool`, `ToolInput`, `Trigger`, `ToolContext`, `ToolView` and `Session::register_tool`; interactions owned by a client ID or by the tool; the hand tool. `RegisterFont` still commits an active interaction as before. T-1 and T-7 are in `session/gestures.rs`, T-2 – T-7 and T-15 in `session/tools/tests.rs` with a test tool, T-8 is `tests/input.rs` with `tests/input/recorded.json` and its WebAssembly half `chromavel-wasm/tests/input.rs`, and `input` steps with `script::gestures` are tested in `script.rs`; T-10 (`tests/input_perf.rs`) measured 0.09 ms per event for the hand and for a previewing tool on 1,000 nodes in release |
| 2026-12-17 | Step 5 done (T-0179): `chromavel_render::overlay` with `OverlayList`, `OverlayItem`, `Renderer::set_overlay` and `Renderer::overlay`; the overlay is appended to the root layer of screen frames as swatch quads, kept through device-loss recovery, and never drawn in export mode; axis-aligned lines follow TR-3's row and column rule, other lines are 1-device-pixel rotated quads; a stroked rectangle 2 device pixels or less across is filled; `Tool::overlay`, `Session::overlay`, rebuilt after each publish (input, command, viewport) except while the tool is lent to its own call. T-9 is `gpu_tests::overlay_lands_on_device_pixels_and_is_never_exported` (ratios 1 and 2, exact colors, alpha blending, export, no new content) with the unit tests of `overlay.rs`; through the session, `t9_the_overlay_follows_input_commands_and_the_viewport`, `t8_the_same_input_gives_the_same_overlays` and the GPU test `the_tools_overlay_reaches_the_renderer_and_asks_for_a_frame` |
| 2026-12-17 | Steps 6 – 8 done (T-0180): `apps/web/src/editor/canvas-input.ts` forwards pointer events raw with capture, focus on press, coalesced positions, cancels for `pointercancel` and lost capture, the second touch cancelling the first, the key routing of FR-4 (a window listener after the document's shortcut handler, so a handled key arrives with its default prevented; releases of Space and modifiers always forwarded) and `Blur`; `connectCursor` applies the `Tool` view model's cursor; the host's pan drag and `data-pan` removed. `ToolRail` (a vertical `Toolbar` of `ToggleButton`s, with a `tooltip` prop added to the UI's toggle button and the `Hand` icon) and the `tool.hand` command with `H`. T-11 is in `canvas-input.test.ts`, the rail's unit half of T-12 and T-14 in `ToolRail.test.tsx`, T-12 – T-14 in `e2e/tools.spec.ts`, and axe on the editor with the rail in `a11y.spec.ts`. With this, SPEC-COL-001 step 8: a remote transaction re-evaluates an active interaction's preview over the new state (`Interaction::rebase`), or cancels it with the tool's gesture when its node was deleted. All acceptance criteria verified: the registry (no tool ID in the session outside the hand tool's registration), T-2, T-8, T-6 with the e2e cursor checks, T-12, T-13, T-9 and T-10 |
| 2026-12-17 | SPEC-EDT-002 (T-0194): a cancelled gesture (FR-17) also restores the selection as it was before the gesture's press; an interrupted one (FR-18) keeps it. `ToolView` gained `text`, the typesetter, for the bounds of text nodes in overlays. The recorded-input helper (`tests/input/replay.rs`) gained `bind` and per-model comparison for SPEC-EDT-002 T-9 |
| 2026-12-17 | SPEC-EDT-002 (T-0199): `Tool::readout`, reported in the `Tool` view model's optional `readout`; `ToolContext::time` and `ToolContext::interaction_active`, for interactions that outlive a gesture (nudge bursts) |
| 2026-12-19 | [SPEC-EDT-008](clipboard-shortcuts-and-context-menus.md) (T-0064) brings the context menus FR-12 waits for: a secondary press on the canvas asks the engine with the query `GetContextTarget` and opens a registry menu; it still starts no tool gesture, and opens nothing during a gesture or while a text is edited. Built by T-0228 |
| 2026-12-19 | FR-12 updated for what T-0228 built: the canvas host handles `contextmenu`, asks `GetContextTarget` and opens the "Selection" or "Canvas" menu |
| 2026-12-20 | [SPEC-EDT-011](rulers-guides-snapping.md) (T-0260): `PointerDown.ruler` for presses on the rulers, which the session turns into a guide drag whatever the tool; guide gestures belong to the session as text editing does, and the select tool hands a press on a guide over with `ToolContext::begin_guide_drag`. FR-20: the session draws the grids and the guides below the tool's overlay and the smart guides above it. `Readout` gained the kind `guide` |
| 2026-12-22 | [SPEC-EDT-012](artboards-and-pages.md) (T-0267, T-0268): the artboard tool is registered after the text tool; `ToolContext` gained `artboard_label_at`, `reveal_artboard` and `reparent_targets`; `Tool::rebase` lets a tool whose preview a remote transaction made impossible preview its gesture again instead of losing it, which the select tool does when the artboard it drags into is removed |
