# SPEC-EDT-002 — Selection and Transform

| | |
| --- | --- |
| **Status** | Draft |
| **Milestone** | [M3.3](../../roadmap/phase-03-editor.md#m33--selection) (selection), [M3.4](../../roadmap/phase-03-editor.md#m34--transform-move-resize-rotate) (transform) |
| **Features** | ED-06, ED-07, ED-08, PH-02 |
| **Priority** | P0 |
| **Owner crates and packages** | `chromavel-engine` (select tool, selection, transform commands), `chromavel-render` (overlay) |
| **Last updated** | 2026-12-15 |

## 1. Feature overview

The select tool: choosing nodes on the canvas and moving, resizing, rotating and flipping them, by pointer, keyboard and command. This is the most used interaction in the product and sets the feel of the editor.

Out of scope: snapping and smart guides (M3.13), skew and distort (M8.8), the tool infrastructure itself (SPEC-EDT-003), panel-based editing (SPEC-EDT-005, SPEC-EDT-006).

## 2. User stories

- **US-1:** As a user, I click a thing to select it and drag it to move it.
- **US-2:** As a user, I select several things with shift-click or a marquee and transform them together.
- **US-3:** As a user, I resize from any handle, keep proportions with a modifier, and rotate from just outside a corner.
- **US-4:** As a keyboard-only user, I can select, move, resize and rotate without a pointer.
- **US-5:** As a user, each gesture is one undo step, and Escape cancels a gesture in progress.

## 3. Functional requirements

### Selection (M3.3)

| ID | Requirement |
| --- | --- |
| FR-1 | Selection is an ordered set of node IDs within one page, stored in document order when reported. It is editor state. |
| FR-2 | A node and its ancestor or descendant must never both be selected; selecting one removes the other. |
| FR-3 | **Selection scope:** by default a click selects the outermost group containing the hit node (the top-level child of the artboard, or of the pasteboard). Double-click enters the group and selects the next level down, repeatedly. `Mod`-click selects the deepest node directly. Escape moves the scope up one level, then clears the selection. |
| FR-4 | Click on empty canvas or on an artboard background clears the selection. Artboards are selected by clicking their label or from the layers panel. |
| FR-5 | Shift-click toggles the hit node in the selection. |
| FR-6 | Dragging from empty canvas draws a marquee; nodes whose visual bounds intersect it are selected; holding `Alt` requires full containment. Shift adds to the existing selection. The marquee selects at the current scope level. |
| FR-7 | Locked and hidden nodes are ignored by canvas selection. Locked nodes can be selected in the layers panel and then show a non-interactive outline. |
| FR-8 | Repeated clicks at the same position without moving cycle to the node beneath (select-behind), also available as `Mod`+`[`. |
| FR-9 | Keyboard: `Mod`+`A` selects all at the current scope; `Tab` and `Shift`+`Tab` move the selection to the next or previous sibling; `Enter` enters a group (or starts text editing on a text node); `Shift`+`Enter` selects the parent; `Escape` as in FR-3. |
| FR-10 | Hovering a selectable node with the select tool shows a hover outline. |
| FR-11 | The overlay shows an outline for each selected node following its exact shape box (rotated), and one bounding box with handles for the whole selection. |
| FR-12 | Selection changes are announced to assistive technology with count and names (up to three names). |

### Transform (M3.4)

| ID | Requirement |
| --- | --- |
| FR-20 | Dragging a selected node (or any hit node, which first becomes selected) past a 4 CSS px threshold moves the selection. `Shift` constrains to horizontal, vertical or 45° from the start point. `Alt`-drag duplicates and moves the copies. |
| FR-21 | The selection box has eight resize handles. Dragging a handle resizes with the opposite handle (or edge) as the fixed anchor. `Shift` preserves aspect ratio; `Alt` resizes about the center; both combine. |
| FR-22 | For a single node, the selection box is aligned with the node's rotation and resizing happens in the node's local axes. For multiple nodes, the box is axis-aligned in page space unless all share the same rotation, in which case it is aligned with them. |
| FR-23 | Resizing a box-like node changes its `size` and position, not its scale (strokes, radii and font sizes unchanged). Resizing a group or a multi-selection scales each member's position and size about the anchor; rotated members under non-uniform scaling receive the closest size-and-transform result that keeps them undistorted when possible, and otherwise acquire scale in their transform. |
| FR-24 | Text nodes: side handles change the wrap width (auto-width converts to fixed-width); corner handles scale the font size proportionally. |
| FR-25 | Image nodes and nodes flagged aspect-locked resize proportionally by default; `Shift` inverts this for them. |
| FR-26 | Dragging a handle across the anchor flips the node (negative scale). |
| FR-27 | Minimum size during resize is 1 unit for box-like nodes, 0 for lines' height. |
| FR-28 | A rotation zone extends 4 – 20 CSS px outside each corner. Dragging there rotates the selection about its bounding-box center. `Shift` snaps to 15° steps. |
| FR-29 | Arrow keys nudge the selection by 1 unit, by 10 with `Shift`. A burst of nudges within 500 ms is one undo step. |
| FR-30 | Commands: flip horizontal, flip vertical (about the selection center), rotate 90° clockwise and counter-clockwise, and numeric `MoveBy`, `ResizeTo`, `RotateBy`, `SetTransform`. |
| FR-31 | During a gesture the overlay shows a readout: position delta while moving, size while resizing, angle while rotating. |
| FR-32 | Each gesture is one interaction: live preview, one history entry on release, full revert on Escape or pointer cancel. |
| FR-33 | Nodes whose ancestors are locked cannot be transformed. Transforming nodes in different parents is allowed; each stays in its parent. |
| FR-34 | Handles keep a constant screen size. When the selection box is smaller than 24 CSS px in a dimension, edge handles on that axis are hidden and only corner handles remain; below 8 CSS px only moving is offered on canvas. |

## 4. Technical requirements

| ID | Requirement |
| --- | --- |
| TR-1 | [NFR-01](../../product/non-functional-requirements.md#interaction) while dragging 20 nodes in the reference document; marquee over 1,000 nodes at 60 fps. |
| TR-2 | Transform math is performed in page space with `f64` and converted to each node's parent space; resize followed by the inverse resize restores geometry within 1e-6. |
| TR-3 | Handle and rotation-zone hit testing uses screen-space tolerances independent of zoom. |
| TR-4 | Overlay lines are 1 device pixel wide and aligned to device pixels. |
| TR-5 | All gestures are replayable from recorded input scripts in native tests. |

## 5. Architecture considerations

- Tools and interactions: [rust-engine-architecture.md](../../architecture/rust-engine-architecture.md#tools-and-interactions); decision [ADR-017](../../architecture/technical-decisions.md#adr-017-tools-and-interaction-logic-live-in-the-engine).
- Hit testing comes from [SPEC-ENG-005](../engine/hit-testing.md) (M2.9); this specification defines only how results map to selection.
- The transform gesture computes a page-space affine `G` from the pointer state, then for each selected node derives new `size` and `transform` through a single function `apply_gesture(node, G, mode)`. Pointer gestures, keyboard nudges and numeric commands all call the same function, so they cannot diverge.
- The gesture emits `SetProps` patches inside an interaction ([SPEC-ENG-002](../engine/operations-and-history.md#interaction-semantics)).
- A snapping hook (`fn adjust(&self, proposed: G) -> G`) is called in the gesture pipeline and is the identity until M3.13.
- Selection is stored in the session; history entries capture it before and after.

## 6. Data structures

```rust
pub struct Selection {
    page: PageId,
    ids: Vec<NodeId>,              // unique, no ancestor/descendant pairs
    scope: Option<NodeId>,         // group currently "entered"; None = top level
}

pub enum Handle { N, NE, E, SE, S, SW, W, NW }

pub enum SelectToolState {
    Idle,
    PendingClick { hit: Option<NodeId>, start: Point },   // before drag threshold
    Marquee { start: Point, current: Point, additive: bool },
    Moving { start: Point, duplicate: bool },
    Resizing { handle: Handle, anchor: Point, start_box: OrientedBox },
    Rotating { center: Point, start_angle: f64 },
}

pub struct OrientedBox { center: Point, size: Size, rotation: f64 }
```

**File-format impact:** none (uses existing node properties).

## 7. API or engine interfaces

| Interface | Kind | Description |
| --- | --- | --- |
| `Select { ids, mode }` | Command (existing) | Enforces FR-2, FR-7 |
| `SelectAll`, `Deselect`, `SelectParent`, `EnterGroup`, `SelectSibling { direction }`, `SelectBehind` | Commands | Keyboard selection |
| `MoveBy { delta }` | Command | Page-space delta applied to the selection |
| `ResizeTo { size, anchor }` / `ResizeBy { scale, anchor }` | Command | Numeric resize of the selection box |
| `RotateBy { angle, center: Option<Point> }` | Command | |
| `Flip { axis }` | Command | About the selection center |
| `SetTransform { id, position, size, rotation }` | Command | Used by the properties panel |
| `InputEvent::Pointer*`, `Key*` to the select tool | Input | Gestures in section 3 |
| `ViewModel Selection` | Event | IDs, bounds, common and mixed properties |
| Overlay primitives | Render | Outlines, box, handles, marquee, readout, hover |

| Code | When |
| --- | --- |
| `selection.empty` | A transform command is issued with nothing selected (reported as not applicable, not as an error toast) |
| `selection.locked` | A transform command targets only locked nodes |

## 8. UI requirements

- **Toolbar:** select tool, shortcut `V`; it is the default tool and the tool the editor returns to after creation tools.
- **Cursors:** default arrow; move cursor over a selected node; directional resize cursors rotated to match the selection box angle; rotation cursor in the rotation zone.
- **Menus:** Edit (select all, deselect), Arrange (flip, rotate 90°), each with shortcuts, generated from the command registry.
- **Announcements:** selection changes (FR-12); after a keyboard transform, the new position or size is announced.
- **Touch and pen:** handles have a larger hit area for coarse pointers.

## 9. Edge cases

| Case | Expected behavior |
| --- | --- |
| Click on a transparent pixel of an image | Counts as a hit in the MVP (bounding-box hit testing for images) |
| Selected node becomes hidden or locked, or is deleted, by another command | Removed from the selection |
| Marquee started over a locked node | Treated as empty canvas |
| Drag begins on an unselected node while others are selected | Selection is replaced by that node, then moved |
| Shift-drag begins on an unselected node | Node is added, then all move |
| Resize of a multi-selection containing rotated nodes, non-proportional | Per FR-23; verified by golden tests; never produces invalid transforms |
| Resize to zero or through the anchor | Clamped at minimum size, then flips once past the anchor |
| Rotate a multi-selection | Each node rotates about the common center: positions orbit and rotations add |
| Nudge while a pointer gesture is active | Ignored |
| Pointer capture lost or window blurred mid-gesture | Gesture cancelled and reverted |
| Selected nodes in different artboards | Allowed; one box in page space |
| Undo during an active gesture | The gesture is cancelled first; a second undo undoes the previous step |
| Very large selection (5,000 nodes) | Individual outlines are replaced by the single bounding box when more than 200 nodes are selected |

## 10. Testing scenarios

| ID | Level | Scenario | Covers |
| --- | --- | --- | --- |
| T-1 | Unit | Selection set invariants (FR-2) under random operations | FR-1, FR-2 |
| T-2 | Input script | Click, shift-click, click-empty, select-behind | FR-3 – FR-5, FR-8 |
| T-3 | Input script | Scope: double-click into nested groups, Escape out | FR-3, FR-9 |
| T-4 | Input script | Marquee intersect and contain, additive | FR-6 |
| T-5 | Unit | `apply_gesture` for move, each resize handle, rotation on axis-aligned, rotated and nested nodes | FR-21 – FR-23 |
| T-6 | Property | Resize then inverse resize restores geometry; rotate by θ then −θ restores | TR-2 |
| T-7 | Input script | Each modifier: constrain, proportional, from center, duplicate, angle snap | FR-20, FR-21, FR-28 |
| T-8 | Input script | Text node side versus corner resize; image proportional default | FR-24, FR-25 |
| T-9 | Input script | Escape mid-gesture reverts; one history entry per gesture; nudge burst coalescing | FR-29, FR-32 |
| T-10 | Golden | Overlay: single rotated node, multi-selection, small selection handle reduction, marquee | FR-11, FR-34 |
| T-11 | End-to-end | Keyboard-only: select, move, flip, rotate through commands | US-4 |
| T-12 | Accessibility | Announcements on selection change and keyboard transform | FR-12 |
| T-13 | Performance | Drag 20 nodes; marquee over 1,000 | TR-1 |

## 11. Acceptance criteria

- [ ] All selection gestures behave as specified, including nested groups and select-behind.
- [ ] Resizing a rotated node keeps the opposite handle fixed on screen.
- [ ] Strokes, corner radii and font sizes are unchanged by side-handle resizing.
- [ ] Every gesture yields exactly one undo step and Escape fully reverts it.
- [ ] Undo and redo restore the selection of each step.
- [ ] Keyboard, pointer and numeric transforms of the same amount produce identical documents.
- [ ] Performance targets hold on the reference document.

## 12. Dependencies

| Kind | Item |
| --- | --- |
| Requires | SPEC-EDT-003 (tools, overlay; M3.2), [SPEC-ENG-005](../engine/hit-testing.md) (hit testing; M2.9), SPEC-ENG-002 (interactions) |
| Third-party libraries | None new |
| Enables | M3.5 – M3.10, snapping (M3.13), crop tool (M4.3) |

## 13. Implementation checklist

M3.3:

- [ ] 1. `Selection` with invariants and scope; commands for keyboard selection (T-1).
- [ ] 2. Select tool: click and shift-click with scope rules (T-2, T-3).
- [ ] 3. Hover outline and selection outlines in the overlay.
- [ ] 4. Marquee (T-4).
- [ ] 5. Select-behind; `SelectionState` view model with common and mixed values.
- [ ] 6. Announcements; menu entries.

M3.4:

- [ ] 7. `OrientedBox` computation for single and multiple selections (FR-22).
- [ ] 8. `apply_gesture` with unit and property tests (T-5, T-6).
- [ ] 9. Move interaction with constraint and duplicate (T-7).
- [ ] 10. Handles in the overlay with adaptive visibility; handle hit testing; cursors (T-10).
- [ ] 11. Resize interaction with modifiers, flipping, minimum sizes (T-7).
- [ ] 12. Text and image resize rules (T-8).
- [ ] 13. Rotation interaction with angle snap.
- [ ] 14. Nudge with burst coalescing; flip and rotate commands; numeric commands (T-9, T-11).
- [ ] 15. Readout overlay; snapping hook (identity).
- [ ] 16. Performance and accessibility tests; update statuses.

## Open questions

| # | Question | Needed by | Resolution |
| --- | --- | --- | --- |
| 1 | Exact rule for non-proportional scaling of rotated members in a multi-selection (FR-23) | M3.4 step 8 | Prototype the two common approaches and choose by golden comparison |
| 2 | Should rotation be about the selection center or a movable pivot? | After MVP | Center only in the MVP |
| 3 | Alpha-aware hit testing for images | v0.2 | Deferred |

## Change log

| Date | Change |
| --- | --- |
| 2026-12-15 | Created |
