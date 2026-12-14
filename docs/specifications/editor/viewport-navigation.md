# SPEC-EDT-001 — Viewport Navigation

| | |
| --- | --- |
| **Status** | Draft |
| **Milestone** | [M3.1](../../roadmap/phase-03-editor.md#m31--viewport-navigation) |
| **Features** | ED-03 |
| **Priority** | P0 |
| **Owner crates and packages** | `chromavel-engine` (viewport), `apps/web/src/editor` (canvas host, input) |
| **Last updated** | 2026-12-15 |

## 1. Feature overview

Zooming and panning the canvas, and the canvas host component that connects the engine's rendering to the editor layout. Covers gestures, commands, limits, HiDPI and resize handling, and the measurement that settles whether the engine can stay in a worker.

Out of scope: rulers and grid (M3.13), per-page viewport memory (M3.14), minimap.

## 2. User stories

- **US-1:** As a user, I zoom toward what is under my cursor and pan freely, smoothly.
- **US-2:** As a user, I can jump to "fit" or 100% with one key.
- **US-3:** As a keyboard-only user, I can zoom and pan without a pointer.

## 3. Functional requirements

| ID | Requirement |
| --- | --- |
| FR-1 | The viewport maps page coordinates to canvas CSS pixels as `screen = (page − origin) × zoom`; no rotation. |
| FR-2 | Zoom range is 2% to 25,600%; attempts beyond are clamped. |
| FR-3 | Pointer-anchored zoom must keep the page point under the pointer fixed on screen. |
| FR-4 | Wheel with the platform zoom modifier (Ctrl, or Cmd on macOS) zooms; a pinch gesture zooms; plain wheel or two-finger scroll pans vertically, with Shift horizontally; trackpad two-axis scroll pans both axes. |
| FR-5 | Space-drag, middle-button drag and the hand tool pan. |
| FR-6 | Commands: zoom in and out (stepping through 2, 5, 10, 25, 33, 50, 67, 75, 100, 150, 200, 300, 400, 800, 1,600, 3,200, 6,400, 12,800, 25,600%), zoom to 100%, zoom to fit artboard, zoom to fit selection, zoom to fit all. Keyboard zoom anchors at the canvas center. |
| FR-7 | "Fit" frames the target with 48 CSS px padding on each side, limited to at most 100% for "fit selection" only when the selection is smaller than the canvas at 100% (never zooms in past 100% unless requested by a second invocation). |
| FR-8 | Panning is unbounded but at least 64 CSS px of the page's content bounds must remain visible; if not, panning stops at that limit. |
| FR-9 | On opening a document the viewport fits the first artboard. |
| FR-10 | Canvas resizes and device-pixel-ratio changes keep the page point at the canvas center fixed and keep rendering sharp. |
| FR-11 | Arrow keys pan when nothing is selected and focus is on the canvas (with selection they nudge, SPEC-EDT-002); Page Up and Page Down pan by 80% of the canvas height. |
| FR-12 | The viewport is editor state: not saved in the document, not undoable. |
| FR-13 | The status bar shows the zoom percentage as an editable field with a menu of the commands in FR-6. |

## 4. Technical requirements

| ID | Requirement |
| --- | --- |
| TR-1 | [NFR-01](../../product/non-functional-requirements.md#interaction) and NFR-02 hold while zooming and panning the reference document. |
| TR-2 | Browser page zoom and history-swipe gestures must not trigger over the canvas. |
| TR-3 | Wheel and pointer events are forwarded without waiting for React rendering. |
| TR-4 | The canvas backing size equals CSS size × device-pixel ratio, rounded so that it maps to whole device pixels (using device-pixel content-box observation where available). |
| TR-5 | Viewport math uses `f64`; repeated zoom in and out returns to the same origin within 1e-6 units. |

## 5. Architecture considerations

- Input flow and canvas host: [frontend-architecture.md](../../architecture/frontend-architecture.md#input-handling). The canvas host sends raw wheel, gesture and pointer events; gesture interpretation (zoom versus pan, anchoring, clamping) happens in the engine so behavior is identical on every host and testable headlessly.
- Wheel-device heuristics (distinguishing a mouse wheel's large discrete steps from trackpad deltas) live in the canvas host because they depend on browser event details; the host normalizes to `Wheel { delta, kind: Lines | Pixels, zoom_modifier }` and `Pinch { scale_delta, center }`.
- Scale buckets and re-rasterization after zoom: [rendering-engine.md](../../architecture/rendering-engine.md#vector-content).
- This milestone resolves [OQ-04](../../architecture/open-questions.md#oq-04-input-latency-through-the-worker): measure and decide whether the worker architecture of [ADR-005](../../architecture/technical-decisions.md#adr-005-engine-in-a-dedicated-worker-single-threaded) stands.

## 6. Data structures

```rust
pub struct Viewport {
    pub origin: Point,        // page point at the canvas top-left
    pub zoom: f64,            // CSS px per page unit
    pub canvas_size: Size,    // CSS px
    pub device_pixel_ratio: f64,
}

impl Viewport {
    pub fn page_to_screen(&self, p: Point) -> Point;
    pub fn screen_to_page(&self, p: Point) -> Point;
    pub fn visible_page_rect(&self) -> Rect;
    pub fn zoom_about(&mut self, anchor_screen: Point, new_zoom: f64);
    pub fn fit(&mut self, target: Rect, padding: f64, max_zoom: Option<f64>);
}

pub struct ViewportState {    // view model
    pub zoom: f64,
    pub origin: Point,
    pub visible: Rect,
}
```

**File-format impact:** none.

## 7. API or engine interfaces

| Interface | Kind | Description |
| --- | --- | --- |
| `SetCanvasSize { size, device_pixel_ratio }` | Command (editor state) | From the canvas host on resize |
| `ZoomBy { factor, anchor: Option<Point> }` | Command | Anchor in screen coordinates; default canvas center |
| `ZoomTo { zoom, anchor }` | Command | Absolute |
| `ZoomStep { direction }` | Command | Next or previous stop in FR-6 |
| `ZoomToFit { target: Artboard(id) \| Selection \| All }` | Command | FR-7 |
| `PanBy { delta }` | Command | Screen-space delta |
| `InputEvent::Wheel`, `InputEvent::Pinch` | Input | Interpreted per FR-4 |
| `ViewModel Viewport` | Event | Sent at most once per frame |

No new error codes: `ZoomToFit { Selection }` with an empty selection is a no-op with result `NotApplicable`.

## 8. UI requirements

- **Canvas host:** fills the central region; has `role="application"` with an accessible name and a description pointing users to the layers panel; focusable; shows a focus ring when focused by keyboard.
- **Status bar zoom control:** numeric field accepting values such as `150` or `150%`; a menu listing the zoom commands with their shortcuts.
- **Shortcuts** (platform modifier `Mod`): `Mod` + `+` zoom in, `Mod` + `-` zoom out, `Mod` + `0` 100%, `Mod` + `1` fit artboard, `Mod` + `2` fit selection, Space-drag pan, `H` hand tool. These override the browser's page zoom only while focus is inside the editor; documented in [known-limitations.md](../../tasks/known-limitations.md).
- **Cursor:** open hand when space is held or the hand tool is active; closed hand while dragging.
- **Reduced motion:** command-driven zoom changes are instantaneous; if animated transitions are added later they must be disabled under the reduced-motion preference.

## 9. Edge cases

| Case | Expected behavior |
| --- | --- |
| Zoom at a limit | Clamped; anchor still respected; no jitter |
| Canvas size zero (panel collapsed) | Viewport retained; rendering paused; restored on resize |
| Window moved to a display with a different pixel ratio | Backing size updated; content stays in place and sharp |
| Mouse wheel with large line deltas | Zoom steps scaled so one notch is about 10 – 15% |
| Inertial trackpad scrolling ends | No extra work after events stop |
| Fit target with zero area (empty selection bounds, zero-size node) | Centers on the point at the current zoom |
| Fit when the target is larger than the maximum zoom-out allows | Clamp to minimum zoom, center the target |
| Pointer leaves the canvas during a pan drag | Pointer capture keeps the pan active until release |
| Space pressed while typing in a text field or editing text on canvas | No pan mode; the character is typed |
| Touch input | Two-finger pan and pinch work; one-finger behavior belongs to the active tool |

## 10. Testing scenarios

| ID | Level | Scenario | Covers |
| --- | --- | --- | --- |
| T-1 | Unit | `zoom_about` keeps the anchor fixed for random anchors and zooms | FR-3, TR-5 |
| T-2 | Unit | Clamping at both limits | FR-2 |
| T-3 | Unit | `fit` padding and centering for wide, tall and tiny targets | FR-7 |
| T-4 | Unit | Pan limits keep 64 px of content visible | FR-8 |
| T-5 | Unit | Zoom stops sequence up and down | FR-6 |
| T-6 | Headless input script | Wheel, pinch and space-drag produce the expected viewport | FR-4, FR-5 |
| T-7 | End-to-end | Each shortcut and the status-bar control | FR-6, FR-13 |
| T-8 | End-to-end | Resize and simulated pixel-ratio change keep the center point | FR-10 |
| T-9 | Golden | Render at 37% and 333% zoom | FR-1 |
| T-10 | Performance | Frame times and input latency while panning and zooming the reference document; latency report | TR-1, OQ-04 |
| T-11 | Accessibility | Canvas host semantics; zoom control operable by keyboard | Section 8 |

## 11. Acceptance criteria

- [ ] The point under the cursor stays fixed during wheel and pinch zoom.
- [ ] All zoom commands and shortcuts work and are listed in the zoom menu.
- [ ] Fit commands frame their targets with the specified padding.
- [ ] Rendering stays sharp after resize and pixel-ratio changes.
- [ ] The latency measurement is recorded; ADR-005 is confirmed or the fallback adopted and documented.
- [ ] Zoom and pan are fully operable by keyboard.

## 12. Dependencies

| Kind | Item |
| --- | --- |
| Requires | M1.5 (shell), SPEC-ENG-003 (bridge), SPEC-RND-001 (screen mode) |
| Requires (decisions) | OQ-04 (resolved here) |
| Third-party libraries | None new |
| Enables | SPEC-EDT-003 (tools and input), every canvas interaction |

## 13. Implementation checklist

- [ ] 1. `Viewport` type and math with tests T-1 – T-5.
- [ ] 2. Viewport commands and `ViewportState` view model.
- [ ] 3. Canvas host component: element, canvas transfer, resize observation, `SetCanvasSize`.
- [ ] 4. Wheel and pinch normalization in the host; engine interpretation (T-6).
- [ ] 5. Space-drag and middle-button pan with pointer capture.
- [ ] 6. Keyboard panning and zoom shortcuts through the command registry.
- [ ] 7. Status-bar zoom control and menu.
- [ ] 8. Initial fit on document open.
- [ ] 9. Suppression of browser gestures over the canvas.
- [ ] 10. Latency instrumentation and measurement report; ADR update (T-10).
- [ ] 11. End-to-end, golden and accessibility tests; update statuses.

## Open questions

| # | Question | Needed by | Resolution |
| --- | --- | --- | --- |
| 1 | Animate command-driven zoom changes? | After MVP | Not in the MVP |
| 2 | Touch-only navigation details for tablets | v0.3 ([NFR-43](../../product/non-functional-requirements.md#compatibility)) | Open |

## Change log

| Date | Change |
| --- | --- |
| 2026-12-15 | Created |
