# SPEC-EDT-001 — Viewport Navigation

| | |
| --- | --- |
| **Status** | Implemented |
| **Milestone** | [M3.1](../../roadmap/phase-03-editor.md#m31--viewport-navigation) |
| **Features** | ED-03 |
| **Priority** | P0 |
| **Owner crates and packages** | `chromavel-engine` (`session::viewport`), `chromavel-wasm` (canvas and frames), `packages/engine-client` (worker frame loop), `apps/web/src/editor` (canvas host, input, zoom control) |
| **Last updated** | 2026-12-21 |

## 1. Feature overview

Zooming and panning the canvas, and the canvas host that connects the engine's rendering to the editor layout: the editor's `<canvas>` is transferred to the engine worker, the session's renderer draws the document into it on the worker's animation frames, and the viewport decides what it shows. Covers gestures, commands, limits, HiDPI and resize handling, and the measurement that settles whether the engine can stay in a worker ([OQ-04](../../architecture/open-questions.md#oq-04-input-latency-through-the-worker)).

With this milestone the editor shows a document for the first time. Until stored projects arrive (M3.11, SPEC-EDT-009), opening the editor creates a new design: one page holding one white 1,920 × 1,080 artboard, named from the message catalog.

Out of scope: rulers and grid (M3.13), per-page viewport memory and page switching ([SPEC-EDT-012](artboards-and-pages.md), M3.14), minimap, the hand tool and its `H` shortcut (they need the tool system, M3.2, SPEC-EDT-003), and animated zoom transitions.

## 2. User stories

- **US-1:** As a user, I zoom toward what is under my cursor and pan freely, smoothly.
- **US-2:** As a user, I can jump to "fit" or 100% with one key.
- **US-3:** As a keyboard-only user, I can zoom and pan without a pointer.

## 3. Functional requirements

| ID | Requirement |
| --- | --- |
| FR-1 | The viewport maps page coordinates to canvas CSS pixels as `screen = (page − origin) × zoom`; no rotation. Screen coordinates are CSS pixels from the canvas's top-left corner. |
| FR-2 | Zoom range is 2% to 25,600% (`zoom` 0.02 to 256); attempts beyond are clamped. |
| FR-3 | Pointer-anchored zoom keeps the page point under the pointer fixed on screen, also when the zoom is clamped. |
| FR-4 | Wheel with the platform zoom modifier (Ctrl, or Cmd on macOS) zooms about the pointer; a pinch gesture (trackpad or two touch points) zooms about its center. A plain wheel or two-finger scroll pans: vertically, horizontally with Shift when the event has no horizontal delta, and along both axes for two-axis trackpad scrolling. In Chromium and Firefox a trackpad pinch arrives as a wheel with Ctrl and is handled as such. |
| FR-5 | Space-drag, middle-button drag and two-finger touch drag pan. The hand tool arrives with the tool system (M3.2). |
| FR-6 | Commands: zoom in and out (stepping through the stops 2, 5, 10, 25, 33.33, 50, 66.67, 75, 100, 150, 200, 300, 400, 800, 1,600, 3,200, 6,400, 12,800, 25,600%), zoom to 100%, zoom to fit artboard, zoom to fit selection, zoom to fit all. Command-driven zoom without an anchor anchors at the canvas center. A step from a zoom between stops goes to the next stop in that direction. |
| FR-7 | "Fit" frames the target's visual bounds with 48 CSS px padding on each side and centers it. "Fit selection" is capped at 100% so a small selection is not blown up; invoking it again while the viewport is still the one the first invocation produced fits without the cap. "Fit artboard" and "fit all" are not capped except by FR-2. |
| FR-8 | Panning is unbounded but at least 64 CSS px (or all of it, when it is smaller on screen) of the page's content bounds, along each axis, must remain inside the canvas; a pan that would leave less stops at that limit. A view that already violates the limit (after a zoom) may pan only toward the content. Zooming does not apply the limit, so FR-3 always holds. A page without content has no limit. |
| FR-9 | On opening a document (`NewDocument`, `LoadDocument`) the viewport fits the first artboard of the first page, or all content when it has no artboard, as soon as the canvas has a size. A page shown for the first time is fitted the same way; a page shown again returns to the viewport it was left at ([SPEC-EDT-012](artboards-and-pages.md) FR-8). |
| FR-10 | Canvas resizes and device-pixel-ratio changes keep the page point at the canvas center fixed and keep rendering sharp: the renderer draws at the new device-pixel size. Showing or hiding the rulers ([SPEC-EDT-011](rulers-guides-snapping.md) FR-4) is such a resize: they take their room from the canvas. |
| FR-11 | Arrow keys pan by 40 CSS px (400 with Shift) when nothing is selected and focus is on the canvas; with a selection they are left to nudging (SPEC-EDT-002, M3.4) and do nothing in M3.1. Page Up and Page Down pan by 80% of the canvas height; with Shift, horizontally by 80% of its width. |
| FR-12 | The viewport is editor state: not saved in the document, not undoable, allowed in read-only sessions, and it does not commit an active interaction. |
| FR-13 | The status bar shows the zoom percentage as an editable field and a button that opens a menu of the commands in FR-6 with their shortcuts. |

## 4. Technical requirements

| ID | Requirement |
| --- | --- |
| TR-1 | [NFR-01](../../product/non-functional-requirements.md#interaction) and NFR-02 hold while zooming and panning the reference document. |
| TR-2 | Browser page zoom, scrolling, overscroll and history-swipe gestures must not trigger over the canvas. |
| TR-3 | Wheel and pointer events are forwarded without waiting for React rendering: listeners are attached directly to the canvas host element, not through React state. |
| TR-4 | The canvas backing size equals CSS size × device-pixel ratio, rounded to whole device pixels, using `devicePixelContentBoxSize` where the browser provides it. |
| TR-5 | Viewport math uses `f64`; zooming in by a factor and back out by its inverse about the same anchor returns to the same origin within 1e-6 page units. |
| TR-6 | Input events and viewport commands do no work proportional to the node count, except fit commands, which compute bounds once. |

## 5. Architecture considerations

- Input flow and canvas host: [frontend-architecture.md](../../architecture/frontend-architecture.md#input-handling). The canvas host sends normalized wheel, pinch and pan-drag events as `input` messages; interpretation (zoom versus pan, anchoring, clamping, limits) happens in the engine so behavior is identical on every host and testable headlessly. In M3.1 the host decides that a drag pans (Space held, middle button, two touch points) and sends its movement as `Pan` input; from M3.2 the tool pipeline receives raw pointer events and the hand tool owns that decision (SPEC-EDT-003).
- Wheel-device heuristics live in the canvas host because they depend on browser event details. The host normalizes to `Wheel { delta, unit: Pixels | Lines, position, zoomModifier }`: `deltaMode` lines and pages become `Lines` (a page is 20 lines); a pixel-mode event whose vertical delta is a whole multiple of 50 or more, with no horizontal delta, is taken as a mouse-wheel notch (Chromium reports 100 or 120 px per notch) and becomes 3 lines per 100 px. Safari's `gesturechange` becomes `Pinch { scale, center }` with the scale relative to the previous event, as does a two-pointer touch pinch.
- The engine maps a line to 40 CSS px of panning and to a zoom factor of 1.04 (one notch of 3 lines is about 12.5%, edge case "mouse wheel"); pixel deltas zoom by `exp(−delta × 0.01)`.
- **Canvas and frames in the browser.** The canvas host calls `transferControlToOffscreen` once and sends the `OffscreenCanvas` to the worker in an `attach_canvas` message, which the worker adapter handles itself (it is not a `ToEngine` variant, since an `OffscreenCanvas` is not structured data the bridge decodes): `EngineBridge.attachCanvas` creates the renderer on it with `BackendPreference::Auto` and calls `Session::attach_renderer`. The browser host's `Host::request_frame` asks the worker for one `requestAnimationFrame` callback (coalesced); the callback calls `EngineBridge.renderFrame`, which calls `Session::render_frame` and returns the events it queued. A device loss is recovered with `Session::recover_renderer` (SPEC-RND-001 FR-11). A renderer that cannot be created leaves the editor without a canvas and is reported as a `gpu.unavailable` notice; the application's unsupported-device screen (SPEC-EDT-010) already catches browsers without WebGL2.
- **Viewport in the session.** `Session` owns a `Viewport` (section 6) beside the renderer; `render_frame` draws the active page (SPEC-EDT-012 FR-1) with `RenderMode::Screen` at its origin and zoom, after resizing the renderer when the canvas size or ratio changed. `Session::set_viewport` (SPEC-RND-001) stays for hosts without a canvas host, the CLI and the golden harness: it sets origin and zoom directly.
- **Pasteboard color.** The pasteboard follows the UI theme: the canvas host sends `SetPasteboard { color }` on mount and when the theme changes, and the renderer gains `set_pasteboard`. This replaces SPEC-RND-001's plan to carry it in `SessionConfig`, which is sent once and cannot follow a theme switch.
- Scale buckets and re-rasterization after zoom: [rendering-engine.md](../../architecture/rendering-engine.md#vector-content); stale content is shown while it settles (SPEC-VEC-001).
- This milestone resolves [OQ-04](../../architecture/open-questions.md#oq-04-input-latency-through-the-worker): measure and decide whether the worker architecture of [ADR-005](../../architecture/technical-decisions.md#adr-005-engine-in-a-dedicated-worker-single-threaded) stands. The measurement uses the clock the browser host provides (`Host::now_ms`, `performance.timeOrigin + performance.now()`), which is the same in the window and the worker: each `input` message carries the event's time, and in debug sessions `render_frame` emits `FrameStats` with the latency from the oldest input it drew to the frame's submission. The display shows the frame at the next vertical blank, so the report adds one refresh interval.

## 6. Data structures

```rust
// chromavel_engine::session::viewport
pub const MIN_ZOOM: f64 = 0.02;
pub const MAX_ZOOM: f64 = 256.0;
pub const ZOOM_STOPS: [f64; 19] = [0.02, 0.05, 0.1, 0.25, 1.0 / 3.0, 0.5, 2.0 / 3.0, 0.75, 1.0,
    1.5, 2.0, 3.0, 4.0, 8.0, 16.0, 32.0, 64.0, 128.0, 256.0];
pub const FIT_PADDING: f64 = 48.0;   // CSS px
pub const PAN_KEEP: f64 = 64.0;      // CSS px

pub struct Viewport {
    pub origin: Point,            // page point at the canvas top-left
    pub zoom: f64,                // CSS px per page unit
    pub canvas_size: Size,        // CSS px
    pub device_pixel_ratio: f64,
    pub pixel_size: (u32, u32),   // backing size in device pixels (TR-4)
}

impl Viewport {
    pub fn page_to_screen(&self, p: Point) -> Point;
    pub fn screen_to_page(&self, p: Point) -> Point;
    pub fn visible_page_rect(&self) -> Rect;
    pub fn zoom_about(&mut self, anchor_screen: Point, new_zoom: f64);   // clamps (FR-2), keeps the anchor (FR-3)
    pub fn pan_by(&mut self, delta_screen: Vec2, content: Option<Rect>); // FR-8
    pub fn fit(&mut self, target: Rect, padding: f64, max_zoom: Option<f64>);
    pub fn resize(&mut self, canvas_size: Size, device_pixel_ratio: f64, pixel_size: (u32, u32)); // FR-10
}

pub fn zoom_step(zoom: f64, direction: ZoomDirection) -> f64;   // FR-6
```

```ts
// View model, generated from Rust
type ViewportState = {
  zoom: number;                 // CSS px per page unit
  origin: [number, number];     // page point at the canvas top-left
  visible: Rect;                // page rectangle the canvas shows
  canvasSize: [number, number]; // CSS px; [0, 0] before the first SetCanvasSize
};
```

**File-format impact:** none.

## 7. API or engine interfaces

All additive to SPEC-ENG-003; the protocol version does not change.

| Interface | Kind | Description |
| --- | --- | --- |
| `SetCanvasSize { size: [w, h], devicePixelRatio, pixelSize: [w, h] }` | Command (editor state) | From the canvas host on resize and ratio change; keeps the center (FR-10); the first one with a non-zero size applies a pending initial fit (FR-9) |
| `ZoomBy { factor, anchor?: [x, y] }` | Command | Multiplies the zoom; anchor in screen coordinates, default the canvas center |
| `ZoomTo { zoom, anchor?: [x, y] }` | Command | Absolute zoom (the status-bar field) |
| `ZoomStep { direction: "In" \| "Out", anchor?: [x, y] }` | Command | Next or previous stop (FR-6) |
| `ZoomToFit { target }` | Command | `target` is `{ type: "Artboard", id?: NodeId }` (absent: the artboard holding the first selected node, else the first artboard), `{ type: "Selection" }` or `{ type: "All" }` (FR-7) |
| `PanBy { delta: [x, y] }` | Command | Screen-space delta: the page moves by `delta`; from keys (FR-11) |
| `SetPasteboard { color }` | Command (editor state) | The pasteboard color of the UI theme (section 5) |
| `{ kind: "input"; event: InputEvent; time?: number }` | Message | No reply. `time` is the event's time on the host clock, for latency statistics |
| `InputEvent::Wheel { delta: [x, y], unit: "Pixels" \| "Lines", position: [x, y], zoomModifier, shift }` | Input | Interpreted per FR-4 |
| `InputEvent::Pinch { scale, center: [x, y] }` | Input | Zoom by `scale` about `center` |
| `InputEvent::Pan { delta: [x, y] }` | Input | Pan-drag movement (FR-5) |
| `ViewModel Viewport` | Event | `ViewportState`, sent with the command or input that changed it, like the other view models |
| `FrameStats { frame, outcome, latencyMs?, drawCalls }` | Event | Debug sessions only (`SessionConfig.debug`): after each drawn frame |
| `Host::now_ms() -> Option<f64>` | Engine | The host clock in milliseconds; `None` (the default) on hosts without one |
| `EngineBridge.attachCanvas(canvas)`, `EngineBridge.renderFrame()`, `EngineBridge.setFrameRequester(callback)` | WebAssembly | Section 5 |

Viewport commands without a document succeed and change only the canvas size. `ZoomToFit { Selection }` with an empty selection and `ZoomToFit { All }` on an empty page succeed and change nothing. `ZoomToFit { Artboard { id } }` with an `id` that is not an artboard of the first page fails with `op.node_not_found` (an existing code). A non-finite or non-positive factor, zoom, scale or ratio fails with `bridge.malformed_message`, and a malformed `input` is answered with a notice of that code (SPEC-ENG-003).

## 8. UI requirements

- **Canvas host:** fills the central region; has `role="application"` with the accessible name "Canvas" and a description pointing users to the layers panel; focusable; shows a focus ring when focused by keyboard. (SPEC-EDT-010 FR-13 named a `main` landmark; the host keeps the landmark as its wrapper.)
- **Status bar zoom control:** a text field labeled "Zoom" showing the percentage rounded to a whole number (one decimal below 10%), accepting values such as `150` or `150%` on Enter or blur; invalid input restores the shown value. Beside it, a menu button labeled "Zoom options" listing the zoom commands with their shortcuts. The View menu lists the same commands.
- **Shortcuts** (platform modifier `Mod`): `Mod` + `=` or `Mod` + `+` zoom in, `Mod` + `-` zoom out, `Mod` + `0` 100%, `Shift` + `1` fit all, `Shift` + `2` fit selection, `Shift` + `3` fit artboard, Space-drag pan. They apply while focus is inside the editor and not in a text field; `Mod` + `+`, `-` and `0` then override the browser's page zoom. The draft's `Mod` + `1` and `Mod` + `2` are not used because browsers reserve them for switching tabs ([KL-08](../../tasks/known-limitations.md#kl-08--shortcuts-reserved-by-the-browser)).
- **Cursor:** open hand while Space is held over the canvas; closed hand while dragging.
- **Reduced motion:** command-driven zoom changes are instantaneous.

## 9. Edge cases

| Case | Expected behavior |
| --- | --- |
| Zoom at a limit | Clamped; anchor still respected; no jitter (a clamped zoom that does not change leaves the origin unchanged) |
| Canvas size zero (panel collapsed, hidden tab) | Viewport retained; no frame is drawn; restored on resize |
| Window moved to a display with a different pixel ratio | `SetCanvasSize` with the new ratio; backing size updated; content stays in place and sharp |
| Mouse wheel with large line deltas | Zoom steps scaled so one notch is about 10 – 15% |
| Inertial trackpad scrolling ends | No extra work after events stop: no frame is requested without a change |
| Fit target with zero area (empty selection bounds, zero-size node) | Centers on the point at the current zoom |
| Fit when the target is larger than the maximum zoom-out allows | Clamp to minimum zoom, center the target |
| Pointer leaves the canvas during a pan drag | Pointer capture keeps the pan active until release |
| Space pressed while focus is in a text field, or a text field on canvas | No pan mode; the character is typed |
| Space released mid-drag | The drag pans until the pointer is released |
| Touch input | Two-finger pan and pinch work; one-finger behavior belongs to the active tool (M3.2) |
| Device lost during navigation | The renderer recovers; the viewport is unchanged |

## 10. Testing scenarios

| ID | Level | Scenario | Covers |
| --- | --- | --- | --- |
| T-1 | Unit (property) | `zoom_about` keeps the anchor fixed for random anchors and zooms; zoom in and back out returns to the origin within 1e-6 | FR-3, TR-5 |
| T-2 | Unit | Clamping at both limits, with the anchor kept | FR-2 |
| T-3 | Unit | `fit` padding and centering for wide, tall, tiny, zero-area and too-large targets; the fit-selection cap and its second invocation | FR-7 |
| T-4 | Unit | Pan limits keep 64 px of content visible; panning back toward content from a violating view | FR-8 |
| T-5 | Unit | Zoom stops sequence up and down, from stops and between them | FR-6 |
| T-6 | Session (headless input) | Wheel (pixels and lines, with and without the modifier and Shift), pinch and pan inputs produce the expected viewport; resize keeps the center; initial fit on open; read-only and interaction rules | FR-4, FR-5, FR-9, FR-10, FR-12 |
| T-7 | End-to-end | Each shortcut, the View menu, the status-bar field and its menu | FR-6, FR-13 |
| T-8 | End-to-end | Resize and a simulated pixel-ratio change keep the center point; the backing size follows | FR-10, TR-4 |
| T-9 | Golden | Render at 37% and 333% zoom | FR-1 |
| T-10 | Performance | Frame times and input latency while panning and zooming the reference document; latency report | TR-1, OQ-04 |
| T-11 | Accessibility | Canvas host semantics; zoom control operable by keyboard | Section 8 |
| T-12 | End-to-end | Ctrl+wheel, plain wheel and Space-drag over the canvas zoom and pan without zooming or scrolling the page | FR-4, FR-5, TR-2 |

## 11. Acceptance criteria

- [x] The point under the cursor stays fixed during wheel and pinch zoom. Verified 2026-12-17: T-1 (property test) and the T-6 session tests of the modifier wheel and pinch; T-12 in Chromium and Firefox drives the wheel through the canvas host.
- [x] All zoom commands and shortcuts work and are listed in the zoom menu. Verified 2026-12-17: T-7 in Chromium and Firefox (each shortcut, the View menu, the status bar's field and menu) and `ZoomControl.test.tsx`.
- [x] Fit commands frame their targets with the specified padding. Verified 2026-12-17: T-3 and the T-6 fit-command tests; T-7 fits all and the artboard in the browser.
- [x] Rendering stays sharp after resize and pixel-ratio changes. Verified 2026-12-17: T-8 (the backing size follows the canvas and a doubled pixel ratio, in Chromium; resizing in Chromium and Firefox), T-9 at 37% and 333% and the existing high-DPI goldens on the software adapter.
- [x] The latency measurement is recorded; ADR-005 is confirmed or the fallback adopted and documented. Verified 2026-12-17: the [latency report](../../architecture/technical-decisions.md#latency-report-m31-2026-12-17) from T-10 in Chromium and Firefox on Linux; ADR-005 accepted.
- [x] Zoom and pan are fully operable by keyboard. Verified 2026-12-17: T-7 (shortcuts, arrow and page keys) and T-11 (the canvas reached with F6, the zoom field and its menu from the keyboard) in Chromium and Firefox.

## 12. Dependencies

| Kind | Item |
| --- | --- |
| Requires | M1.5 (shell), SPEC-ENG-003 (bridge), SPEC-RND-001 (screen mode) |
| Requires (decisions) | OQ-04 (resolved here) |
| Third-party libraries | None new |
| Enables | SPEC-EDT-003 (tools and input), every canvas interaction |

## 13. Implementation checklist

Tasks in the [backlog](../../tasks/backlog.md): steps 1, 2 and the engine half of 4 are T-0171; 3 and 8 are T-0172; the host half of 4, 5 and 9 are T-0173; 6 and 7 are T-0174; 10 is T-0023; 11 is spread over those tasks, with the golden scenes in T-0175; the compositor's browser goldens through the session and the removal of the rendering spike moved to T-0177.

- [x] 1. `Viewport` type and math with tests T-1 – T-5.
- [x] 2. Viewport commands and `ViewportState` view model.
- [x] 3. Canvas host component: element, canvas transfer, resize observation, `SetCanvasSize`; the worker's frame loop.
- [x] 4. Wheel and pinch normalization in the host; engine interpretation (T-6).
- [x] 5. Space-drag and middle-button pan with pointer capture.
- [x] 6. Keyboard panning and zoom shortcuts through the command registry.
- [x] 7. Status-bar zoom control and menu.
- [x] 8. Initial fit on document open; the editor opens a new design until M3.11.
- [x] 9. Suppression of browser gestures over the canvas.
- [x] 10. Latency instrumentation and measurement report; ADR update (T-10).
- [x] 11. End-to-end, golden and accessibility tests; update statuses.

## Open questions

| # | Question | Needed by | Resolution |
| --- | --- | --- | --- |
| 1 | Animate command-driven zoom changes? | After MVP | Not in the MVP |
| 2 | Touch-only navigation details for tablets | v0.3 ([NFR-43](../../product/non-functional-requirements.md#compatibility)) | Open; does not affect the MVP scope |
| 3 | Viewport view model at most once per frame, as the draft had it? | Step 2 | Resolved (2026-12-16): sent with each change like the other models; a wheel produces at most one input per browser event, and the client's store skips unchanged values |
| 4 | Who decides that a drag pans before the tool system exists? | Step 5 | Resolved (2026-12-16): the canvas host, sending `Pan` input; the hand tool and raw pointer input move it into the engine in M3.2 |
| 5 | Shortcuts for the fit commands, given that browsers reserve `Mod` + digits | Step 6 | Resolved (2026-12-16): `Shift` + `1`, `2`, `3` |

## Change log

| Date | Change |
| --- | --- |
| 2026-12-15 | Created |
| 2026-12-16 | Reviewed against SPEC-ENG-003, SPEC-RND-001, SPEC-EDT-010, SPEC-ENG-005 and the code of M2.3 – M2.9, completed and approved under the maintainer's standing instruction (2026-12-16): screen space in CSS px; zoom stops made exact; FR-7's cap clarified; FR-8 made precise for zooms; the editor opens a new design until M3.11; canvas transfer, the worker frame loop, `SetPasteboard`, `Input` with `Wheel`, `Pinch` and `Pan`, `FrameStats` and `Host::now_ms` specified; hand tool moved to M3.2; fit shortcuts moved to Shift + digits; TR-6, T-12 and open questions 3 – 5 added; steps mapped to T-0171 – T-0175 and T-0023 |
| 2026-12-16 | Steps 1 and 2 done, and the engine half of step 4 (T-0171): `chromavel_engine::session::viewport` with `Viewport`, `Navigation`, the stops, fit and pan limits; the viewport commands; `ToEngine::Input` with `Wheel`, `Pinch` and `Pan` and `Session::handle_input`; the `Viewport` view model and its client store; `EngineClient.sendInput`; the initial fit. T-1 is a property test (2,000 cases), T-2 – T-5 unit tests, T-6 session tests in `session/viewport/tests.rs`. Content bounds for the pan limit are cached per document change (TR-6) |
| 2026-12-17 | Steps 3 and 8 done (T-0172). `EngineBridge.attachCanvas` and `renderFrame` return promises of the messages to post, which the worker runs in its message queue; recovery after a device loss takes the renderer out of the session (`Session::detach_renderer`) while it waits for the GPU, and reports the loss as a `gpu.device_lost` warning. `Bridge::with_session` gives such host calls the same replies as a message. A renderer attached after `SetCanvasSize` gets the canvas size and the pasteboard set before it. The pasteboard color is the computed background of the canvas's container, sent again when the theme or the color scheme changes. Pixel-ratio changes are also watched with a `resolution` media query, as Firefox and Safari do not report device-pixel content boxes. T-8 is `apps/web/e2e/viewport.spec.ts`; the ratio change runs in Chromium only, through CDP. A lost WebGL2 context is recorded as TD-42; failures to draw are not shown yet (KL-27) |
| 2026-12-17 | Steps 4 (host half), 5 and 9 done (T-0173): `apps/web/src/editor/canvas-input.ts` normalizes wheel events and Safari's gesture events, pans with Space-drag, the middle button and two touch points (which also pinch) under pointer capture, sets the hand cursors through `data-pan`, and suppresses page zoom, scrolling, overscroll, touch gestures and middle-button autoscroll over the canvas (`preventDefault`, `touch-action: none`, `overscroll-behavior: contain`). Space pans unless focus is in a text field or on a control that Space activates (a button, a menu item, an option). T-12 is in `apps/web/e2e/viewport.spec.ts` |
| 2026-12-17 | Steps 6 and 7 done (T-0174): the zoom commands in the registry, the View menu and the status bar's "Zoom options" menu; a shortcut may name a physical key (`code`), so that Shift + digits fit on every layout, and a command may be suspended while focus is in a text field, so that typing "!" or "-" in a field does not zoom; the panning keys of FR-11 are handled on the focused canvas and sent as `PanBy`; the canvas host is the `main` landmark holding one focusable `application` element named "Canvas" with its description and a focus ring drawn over the canvas; the zoom field (`TextField`, added to `packages/ui`) shows the zoom from the `Viewport` view model and zooms to a typed percentage on Enter or blur, and Escape or invalid input restores it. T-7 and T-11 are in `apps/web/e2e/viewport.spec.ts` and `ZoomControl.test.tsx`; axe runs on the editor in `a11y.spec.ts`. Page Up and Page Down stop at the pan limit (FR-8) |
| 2026-12-17 | Step 10 done (T-0023). `Host::now_ms` defaults to `None`; the browser host reads `performance.timeOrigin + performance.now()`. `input` messages carry an optional `time`, which `EngineClient.sendInput` takes as a second argument. In debug sessions `render_frame` reports `FrameStats` with a `DrawnFrame` outcome (`Complete` or `Refining`) after each drawn frame. Skipped frames report nothing and discard the input time they consumed. The test hooks collect the events (`takeFrameStats`). T-10 measures latency on the new design, because the reference document does not exist yet; frame times on it wait for T-0091. The report is in ADR-005; OQ-04 is resolved |
| 2026-12-17 | Step 11 done and the specification implemented (T-0175). T-9 adds the golden scenes `viewport-37` and `viewport-333`, the shapes scene at 37% and 333%, drawn through the scene scripts' views; at 333% edges stay within two pixels. Running the compositor's browser goldens through the session, and removing the M1.4 spike and the compositor harness, moved to T-0177 under the maintainer's standing instruction of 2026-12-16: it needs scene scripts in the live session, exact views beyond the pan limit, and a read-back of the editor's canvas, none of which the viewport needs. TD-24, TD-35, TD-37 and TD-42 now name T-0177. All acceptance criteria verified |
| 2026-12-17 | M3.2 (SPEC-EDT-003, T-0180): the host no longer decides that a drag pans: pointer events go to the engine raw, and the hand tool pans with a primary drag, Space held and the middle button; the hand cursors come from the engine's `Tool` view model instead of `data-pan`. Two touch points still pan and pinch through `Pan` and `Pinch` input. T-12 passes unchanged through the hand tool |
| 2026-12-20 | [SPEC-EDT-011](rulers-guides-snapping.md) (T-0260): FR-10 also covers the rulers, which take their room from the canvas and so resize it; presses on the rulers reach the engine as `PointerDown` with `ruler` (SPEC-EDT-003 FR-1) |
| 2026-12-21 | [SPEC-EDT-012](artboards-and-pages.md) (T-0264, M3.14) gives the session an active page and a viewport remembered per page while the document is open (its FR-1, FR-8): FR-9's fit applies to a page the first time it is shown, `ZoomToFit`, the pan limit and the frame read the active page where they read the first page, and `GoToArtboard` fits an artboard. Plain `PageDown` and `PageUp` keep panning (FR-11); `Alt` with them changes the page. This specification's text is amended when that is built (T-0265) |
| 2026-12-22 | M3.14 (T-0265): the active page and the viewport per page of [SPEC-EDT-012](artboards-and-pages.md) are built; FR-9 and section 5 say so |
