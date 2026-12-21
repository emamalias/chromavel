# SPEC-EDT-002 — Selection and Transform

| | |
| --- | --- |
| **Status** | Implemented |
| **Milestone** | [M3.3](../../roadmap/phase-03-editor.md#m33--selection) (selection), [M3.4](../../roadmap/phase-03-editor.md#m34--transform-move-resize-rotate) (transform) |
| **Features** | ED-06, ED-07 (M3.3); ED-08, PH-02 (M3.4) |
| **Priority** | P0 |
| **Owner crates and packages** | `chromavel-engine` (`session::selection`, the select tool in `session::tools::select`, transform commands), `chromavel-render` (overlay primitives), `apps/web/src/editor` (tool rail, announcements, menus) |
| **Last updated** | 2026-12-21 |

## 1. Feature overview

The select tool: choosing nodes on the canvas and moving, resizing, rotating and flipping them, by pointer, keyboard and command. This is the most used interaction in the product and sets the feel of the editor. It is a tool of [SPEC-EDT-003](tool-system.md): it receives gestures and keys from the session, reads hit tests ([SPEC-ENG-005](../engine/hit-testing.md)), changes the selection through its context, changes the document only through its interaction, and draws its feedback as an overlay.

M3.3 delivers selection: click, Shift-click, `Mod`-click, double-click into groups, select-behind, the marquee, keyboard selection, hover and selection outlines, and announcements. M3.4 delivers the transforms: moving, resize handles, rotation, nudging, flips and the numeric commands.

Out of scope: snapping and smart guides (M3.13), skew and distort (M8.8), the tool infrastructure itself (SPEC-EDT-003), panel-based editing and the selection's common and mixed property values (SPEC-EDT-005, SPEC-EDT-006, M3.7 and M3.8), text editing on double-click or `Enter` (SPEC-TYP-002, M3.6), selecting artboards by clicking their name label (M3.14, [SPEC-EDT-012](artboards-and-pages.md) FR-25 – FR-29).

## 2. User stories

- **US-1:** As a user, I click a thing to select it and drag it to move it.
- **US-2:** As a user, I select several things with Shift-click or a marquee and transform them together.
- **US-3:** As a user, I resize from any handle, keep proportions with a modifier, and rotate from just outside a corner.
- **US-4:** As a keyboard-only user, I can select, move, resize and rotate without a pointer.
- **US-5:** As a user, each gesture is one undo step, and Escape cancels a gesture in progress.
- **US-6:** As a user working inside groups, I double-click to reach a nested element and press Escape to come back out.
- **US-7:** As a screen-reader user, I hear what is selected whenever the selection changes.

## 3. Functional requirements

Positions are canvas CSS pixels unless stated otherwise. `Mod` is Ctrl, or Cmd on Apple platforms (SPEC-EDT-003 `Modifiers::command`).

### Selection (M3.3)

| ID | Requirement |
| --- | --- |
| FR-1 | The selection must be a set of node IDs, reported in back-to-front document order. It is editor state: not saved, not undoable by itself, allowed in read-only sessions. Each history entry records the selection before and after its transaction, and undo and redo restore it (SPEC-ENG-003). |
| FR-2 | A node and one of its ancestors must never both be selected. When `Select` would leave both, the nodes the command names win over those already selected; among the nodes it names, the ancestor wins. |
| FR-3 | **Scope.** The selection's scope is the parent of the selected nodes when they all share one parent and that parent is a group or a node of unknown kind; otherwise it is the top level. A click must select the hit node at the scope: at the top level, the page's direct child or, inside an artboard, the artboard's direct child (SPEC-ENG-005 `Top`); inside a scope, the scope's direct child holding the hit, or the top-level node for a hit outside the scope (`Within`). `Mod`-click must select the deepest hit node (`Deep`). |
| FR-4 | A press with a click count of 2 or more, without modifiers, on a single selected group must select the group's direct child under the pointer, so that repeated double-clicks descend one level each. If nothing inside the group is hit, the selection does not change. |
| FR-5 | Escape with no gesture in progress must select the scope node when the scope is a group, and otherwise clear the selection. |
| FR-6 | A click where no selectable node is hit, or where the frontmost hit is an artboard's own rectangle (its background), must clear the selection, unless Shift is held. |
| FR-7 | Shift-click must toggle the hit node (at the scope, or the deepest with `Mod`) in the selection; the other selected nodes stay selected. |
| FR-8 | A press on an unselected node without Shift must replace the selection with that node at the press. A click (press and release without a drag) on a node of a multi-selection without Shift must reduce the selection to that node at the release. A press with Shift on an unselected node must add it at the press; a Shift-click on a selected node must remove it at the release. |
| FR-9 | `Alt`-click must select the node behind (select-behind): among the nodes hit at the click position at the scope, front to back, the one after the frontmost selected one, wrapping round to the front. With none of them selected it selects the front one. |
| FR-10 | A drag that starts where no selectable node is hit, or on an artboard's background, must draw a marquee from the press to the pointer and select, as it moves, the nodes at the scope (deepest with `Mod`) whose query bounds (SPEC-ENG-005 FR-22) intersect it, or lie entirely inside it with `Alt` held. Artboards are never selected by the marquee. With Shift held at the press, the result is added to the selection at the press. Escape or a cancelled pointer restores the selection at the press. The marquee's rectangle is drawn in the overlay. |
| FR-11 | Locked and hidden nodes, and nodes with a locked or hidden ancestor, must be ignored by canvas selection, the marquee and keyboard traversal (they are not hit, SPEC-ENG-005 FR-8 and FR-21). `Select` accepts them, so that the layers panel can select them; a selected locked node is outlined like any other. |
| FR-12 | **Keyboard.** With the select tool in charge and focus on the canvas: `Tab` and `Shift`+`Tab` must select the next or previous visible, unlocked sibling of the frontmost (for `Tab`) or backmost (for `Shift`+`Tab`) selected node, in document order, wrapping round; `Enter` must replace each selected container (group, artboard, unknown kind) by its visible, unlocked children, leaving other selected nodes selected; `Shift`+`Enter` must replace each selected node by its parent, unless the parent is a page; `Escape` as FR-5. With an empty selection these keys do nothing, and `Tab` moves focus out of the canvas. |
| FR-13 | `SelectAll` (`Mod`+`A`, Edit menu) must select every visible, unlocked node at the scope: the scope's children, or at the top level the page's direct children that are not artboards and the direct children of its artboards. With no document it selects nothing. |
| FR-14 | Hovering with the select tool and no gesture in progress must outline the node a click at that position would select (with the modifiers held), unless it is already selected. |
| FR-15 | The overlay must outline each selected node along its oriented box: its geometry bounds in its own space (SPEC-ENG-001 `geometry_bounds`) mapped through its local-to-page transform and the viewport, so that the outline follows rotation, zoom and pan. When more than one node is selected it must also draw the selection's bounding box: from M3.4, the selection box of FR-22 (in M3.3, the axis-aligned union of their visual bounds). When more than 200 nodes are selected, only the bounding box is drawn. |
| FR-16 | Selection changes must be announced to assistive technology through the canvas's polite live region: the count and up to three names ("3 selected: Rectangle 1, Ellipse 2, Title"; "5 selected: Rectangle 1, Ellipse 2, Title and 2 more"; "Selection cleared"). Changes within 300 ms are announced once, with the final state. |
| FR-17 | The select tool must be the first registered tool, and so the active tool at session start (SPEC-EDT-003 FR-13). Its cursor in M3.3 is the default arrow. |

### Transform (M3.4)

| ID | Requirement |
| --- | --- |
| FR-20 | Dragging a selected node (or any hit node, which first becomes selected by FR-8) past the drag threshold moves the selection's transformable nodes (FR-33) by the pointer's page-space displacement. `Shift` constrains the displacement to horizontal, vertical or 45° from the start point, and can be pressed or released during the drag. `Alt` held when the drag starts duplicates the nodes (as `Duplicate`) and moves the copies, which become the selection; an `Alt`-press that does not become a drag stays select-behind (FR-9). From M3.14 a moved top-level node becomes a child of the artboard under its center, or of the page, in the preview and on release, staying where it is on the page, and a drag from an artboard's label moves that artboard ([SPEC-EDT-012](artboards-and-pages.md) FR-28, FR-30 – FR-34). |
| FR-21 | The selection box has eight resize handles: four corners and the middles of the four edges. Dragging a handle resizes with the opposite handle (or edge) as the fixed anchor; the pointer's offset from the handle at the press is kept, so the box does not jump. `Shift` preserves the aspect ratio: on a corner, by the larger of the two factors; on an edge, by scaling the other axis by the same factor about the box's center line. `Alt` resizes about the center; both combine. Modifiers can change during the drag. |
| FR-22 | The selection box is built from geometry bounds (without stroke). For a single node, it is the node's oriented box (FR-15), aligned with the node's rotation, and resizing happens in the node's local axes. For multiple nodes, it is the smallest box around their oriented boxes, axis-aligned in page space unless all share the same rotation (within 1e-9 rad), in which case it is aligned with them. |
| FR-23 | Resizing a box-like node (shape, image, artboard) changes its `size` and position, not its scale (strokes, radii and font sizes unchanged). Resizing a group or a multi-selection scales each member's position and size about the anchor; a group's own transform is unchanged. A member that the scaling would shear (a rotated member under non-uniform scaling) becomes the rectangle closest to its sheared image, by least squares over its corners, centered where the scaling puts its center (open question 1); members never acquire shear or scale in their transform. Resizing an artboard leaves its children where they are on the page. |
| FR-24 | Text nodes: side handles change the wrap width (auto-width converts to fixed-width); corner handles scale the font size proportionally (and a fixed width with it), clamped to 1 – 2000. A single selected text node has no top and bottom handles, its height following from its content. Inside a group or multi-selection, a text member whose share of the scaling is proportional scales its font size, and otherwise changes its wrap width. |
| FR-25 | A selection made only of image nodes resizes proportionally by default; `Shift` inverts this for it. (The project format has no aspect-lock flag; one arrives with the properties panel or later, and joins this rule then.) |
| FR-26 | Dragging a handle across the anchor flips the node (negative scale). |
| FR-27 | During a resize the selection box keeps at least 1 unit along each axis it changes, 0 along the height of a single selected line. Past the anchor it flips (FR-26) and grows again from the minimum. |
| FR-28 | A rotation zone extends 4 – 20 CSS px from each corner, outside the box. Dragging there rotates the selection about its selection box's center by the angle the pointer turns about that center. `Shift` snaps the box's resulting rotation to 15° steps. |
| FR-29 | With the select tool in charge, focus on the canvas and a selection, arrow keys nudge the selection by 1 page unit, by 10 with `Shift`, whatever the zoom. A burst of nudges, each within 500 ms of the previous one, is one undo step: the nudges extend one tool interaction, committed by the next nudge after the pause, or by any other input or command. |
| FR-30 | Commands (section 7): `Flip` horizontally or vertically in page space about the selection box's center; `RotateBy` (the Arrange menu's rotate 90° clockwise and counter-clockwise); and numeric `MoveBy`, `ResizeTo`, `ResizeBy`, `SetTransform`. Each is one undo step, applies to the selection's transformable nodes and goes through the same gesture function as the pointer and keys. |
| FR-31 | During a gesture a readout shows the position delta while moving, the selection box's size while resizing, and its rotation while rotating, next to the pointer. The engine reports it in the `Tool` view model (`readout`); the UI draws it, since the overlay has no text. |
| FR-32 | Each gesture is one interaction: live preview, one history entry on release, full revert on Escape or pointer cancel. |
| FR-33 | Nodes that are locked or whose ancestors are locked cannot be transformed. Transforming nodes in different parents is allowed; each stays in its parent. |
| FR-34 | Handles are 8 CSS px squares (white, with an accent border) and keep that size at every zoom. When the selection box is shorter than 24 CSS px along an axis, the edge handles that move that axis are hidden; when it is shorter than 8 CSS px along either axis, no handle and no rotation zone is offered, only moving. A handle is hit within 6 CSS px of its center with a mouse and 12 CSS px with touch or a pen; handles take precedence over the rotation zone, which takes precedence over nodes. |

## 4. Technical requirements

| ID | Requirement |
| --- | --- |
| TR-1 | [NFR-01](../../product/non-functional-requirements.md#interaction) while dragging 20 nodes in the reference document. A marquee over 1,000 nodes updates at 60 fps: handling one marquee move, with the selection's view model and overlay, takes under 2 ms on average in a native release build. |
| TR-2 | Transform math is performed in page space with `f64` and converted to each node's parent space; resize followed by the inverse resize restores geometry within 1e-6. |
| TR-3 | Hit tolerances (4 CSS px for nodes, SPEC-EDT-003 `HIT_TOLERANCE`; handles and the rotation zone, FR-28 and FR-34) are screen-space and independent of zoom. |
| TR-4 | Overlay lines are 1 device pixel wide and aligned to device pixels (SPEC-EDT-003 TR-3). |
| TR-5 | All gestures are replayable from recorded input scripts in native tests, deterministically (SPEC-EDT-003 FR-23). |
| TR-6 | Selection functions never panic on any document, including corrupt trees and IDs that no longer exist. |

## 5. Architecture considerations

- Tools and interactions: [rust-engine-architecture.md](../../architecture/rust-engine-architecture.md#tools-and-interactions); decision [ADR-017](../../architecture/technical-decisions.md#adr-017-tools-and-interaction-logic-live-in-the-engine). The select tool is a `Tool` of SPEC-EDT-003 registered in `session::tools::register_builtin` before the hand tool (FR-17); nothing in the session names it.
- **Selection logic lives once, in `session::selection`**: pure functions over the document and the selection (the scope, `normalize` for FR-2, select-all, siblings, children, parents, select-behind). `Select`, `SelectAll` and the select tool's clicks and keys all call them, so the pointer, keyboard and command paths cannot diverge.
- **The scope is derived from the selection** (FR-3), not stored beside it. Undo and redo restore the selection, and with it the scope; a remote change that moves or deletes nodes cannot leave a stale scope. This replaces the stored `scope` field of the first draft.
- The tool changes the selection through `ToolContext::select(ids, mode)` and asks rectangle queries through `ToolContext::query_rect(rect, mode, scope)`, which wrap SPEC-ENG-005's `query_rect` in canvas coordinates as `ToolContext::hit` does for points. Selection changes are editor state and do not begin an interaction.
- Keys: `Tab`, `Enter`, `Shift`+`Enter` and `Escape` reach the select tool as `ToolInput::Key` (SPEC-EDT-003 FR-4). `Mod`+`A` and the Edit menu's entries are UI commands dispatching `SelectAll` and `Select { ids: [], mode: "Replace" }`, so they follow the command registry's rules in text fields. The canvas host keeps `Tab` from moving focus only when the selection is not empty (FR-12), so the canvas never traps focus: Escape clears the selection, and `Tab` leaves.
- The overlay uses the existing `OverlayItem::Line` and `OverlayItem::Rect` primitives (SPEC-EDT-003 section 6): an oriented outline is four lines; the bounding box, hover outline and marquee are rectangles. Colors are the accent of `apps/web/DESIGN.md` (`#b5179e`), the marquee filled with it at 10 % alpha.
- Announcements are made by the UI from the `Selection` view model and the names in the `LayerTree` view model; the engine sends no text.
- M3.4: the transform gesture computes a page-space affine `G` from the pointer state, then for each selected node derives new `size` and `transform` through a single function, `Plan::ops(G)` in `session::transform` (the `apply_gesture` of the first draft). A `Plan` is a snapshot of the transformable nodes taken when the gesture begins, so that each preview is computed from the state at begin, as interactions require. Pointer gestures, keyboard nudges and numeric commands all build a plan and call the same function, so they cannot diverge; how a node takes `G` follows from `G` and the node (rigid `G`: the transform only; scaling: FR-23, FR-24), so no mode is passed. The gesture emits `SetProps` ops inside the tool's interaction ([SPEC-ENG-002](../engine/operations-and-history.md#interaction-semantics)); the numeric commands are registered resolvers that emit the same ops as one transaction. Snapping ([SPEC-EDT-011](rulers-guides-snapping.md), M3.13) is a service the select tool calls where it computes a move or a resize; nudges and the numeric commands are not snapped.
- M3.4: the `Alt`-drag duplicate takes its ops from the registered `Duplicate` resolver once, when the drag starts (`ToolContext::resolve`), and puts them before the move in every preview, so that the copies keep their IDs across previews.
- M3.4: resolvers get the session's text extents in `ResolveContext`, since the selection box of text nodes needs their laid-out size.
- **Decisions forced:** none. The protocol additions are additive; the protocol version does not change.

## 6. Data structures

```rust
// chromavel_engine::session::selection — pure functions, no state of their own.
/// The scope of FR-3: `Some(group)` inside a group, `None` at the top level.
pub fn scope(doc: &Document, selection: &[NodeId]) -> Option<NodeId>;
/// The hit scope a click uses: `Deep` with `Mod`, `Within(scope)` or `Top`.
pub fn hit_scope(doc: &Document, selection: &[NodeId], deep: bool) -> HitScope;
/// FR-2: drops nodes with a selected ancestor, `named` winning over `kept`.
pub fn normalize(doc: &Document, kept: &[NodeId], named: &[NodeId]) -> Vec<NodeId>;
pub fn select_all(doc: &Document, page: PageId, selection: &[NodeId]) -> Vec<NodeId>;   // FR-13
pub fn sibling(doc: &Document, selection: &[NodeId], forward: bool) -> Vec<NodeId>;      // FR-12
pub fn children(doc: &Document, selection: &[NodeId]) -> Vec<NodeId>;                   // FR-12
pub fn parents(doc: &Document, selection: &[NodeId]) -> Vec<NodeId>;                     // FR-12
pub fn escape(doc: &Document, selection: &[NodeId]) -> Vec<NodeId>;                      // FR-5
pub fn behind(hits: &[NodeId], selection: &[NodeId]) -> Option<NodeId>;                  // FR-9

// chromavel_engine::session::tools::select
pub struct SelectTool { state: State, hover: Option<NodeId>, marquee: Option<Marquee> }
enum State {
    Idle,
    /// Pressed on a node; the click decides at release (FR-8).
    Pressed { hit: NodeId, shift: bool, was_selected: bool },
    /// Dragging a marquee (FR-10); `base` is the selection at the press.
    Marquee { start: Point, current: Point, base: Vec<NodeId>, add: bool },
    // M3.4: Moving, Resizing, Rotating, each holding its `Plan` and the
    // selection box at the drag's start.
}

// M3.4: chromavel_engine::session::transform
pub enum Handle { N, NE, E, SE, S, SW, W, NW }
/// The box `(0, 0) – size` of its own space, placed on the page by `frame`
/// (a rotation, possibly with a reflection, and a translation).
pub struct OrientedBox { pub frame: Affine, pub size: Size }
pub fn transformable(doc: &Document, selection: &[NodeId]) -> Vec<NodeId>;       // FR-33
pub fn selection_box(doc: &Document, ids: &[NodeId], text: &dyn TextExtents) -> Option<OrientedBox>; // FR-22
pub fn scale_about(bounds: &OrientedBox, anchor: Point, sx: f64, sy: f64) -> Affine; // FR-21
/// The transformable nodes as they were when the gesture began.
pub struct Plan { /* per node: parent-to-page, transform, size or text or members */ }
impl Plan {
    pub fn new(doc: &Document, ids: &[NodeId], text: &dyn TextExtents) -> Plan;
    /// `SetProps` ops applying the page-space gesture to every planned node.
    pub fn ops(&self, gesture: Affine) -> Vec<Op>;
}

// M3.4: the `Tool` view model gains the readout of FR-31.
pub struct Readout { pub kind: ReadoutKind, pub value: [f64; 2], pub at: [f64; 2] }
pub enum ReadoutKind { Move, Size, Angle }   // `value`: delta; width and height; degrees and 0
```

The `Selection` view model keeps its shape (`ids`, `bounds`); the common and mixed property values move to [SPEC-EDT-006](properties-panel.md) (M3.8), whose panel is their only consumer.

**File-format impact:** none (selection is editor state; transforms use existing node properties).

## 7. API or engine interfaces

All additive to SPEC-ENG-003; the protocol version does not change.

| Interface | Kind | Description |
| --- | --- | --- |
| `Select { ids, mode }` | Command (existing) | Now enforces FR-2 |
| `SelectAll` | Command (editor state) | FR-13; allowed in read-only sessions; does not commit an active interaction, as `Select` does not |
| `ToolContext::select(ids, mode)` | Rust | Changes the selection as `Select` does; unknown IDs are dropped |
| `ToolContext::query_rect(rect, mode, scope)` | Rust | SPEC-ENG-005 `query_rect` on the shown page with a rectangle in canvas CSS px |
| `chromavel.tool.select` | Tool | Registered first; the default tool (FR-17) |
| `ViewModel Selection` | Event (existing) | `ids` and `bounds` |
| Overlay primitives | Render (existing) | Oriented outlines, bounding box, hover, marquee |
| M3.4: `MoveBy { delta }` | Command | Page-space delta `[x, y]` applied to the selection |
| M3.4: `ResizeTo { size, anchor }` / `ResizeBy { scale, anchor }` | Command | The selection box resized to `[width, height]` (positive) or by `[sx, sy]` (non-zero; negative flips) about `anchor`, one of `topLeft`, `top`, `topRight`, `left`, `center`, `right`, `bottomLeft`, `bottom`, `bottomRight` of the box; absent: `topLeft` |
| M3.4: `RotateBy { angle, center }` | Command | Degrees, clockwise on screen; about the page point `center`, absent: the selection box's center |
| M3.4: `Flip { axis }` | Command | `horizontal` or `vertical`, in page space about the selection box's center |
| M3.4: `SetTransform { id, position, size, rotation }` | Command | Each field optional: the node's box (FR-22) moved so that its top left corner is at the page point `position`, resized to `size`, turned to `rotation` degrees; for the properties panel |
| M3.4: `Tool` view model `readout` | Event (additive field) | FR-31; absent outside gestures |
| M3.4: `Cursor` values `ns-resize`, `ew-resize`, `nesw-resize`, `nwse-resize`, `rotate` | Event (additive values) | Resize cursors chosen by the handle's screen direction; `rotate` is drawn by the UI |
| M3.4: `ToolContext::resolve(command)` | Rust | A registered resolver's resolution without applying it, for the duplicate of FR-20 |

*Error codes introduced (M3.4):*

| Code | When |
| --- | --- |
| `selection.empty` | A transform command is issued with nothing selected (reported as not applicable, not as an error toast) |
| `selection.locked` | A transform command targets only locked or hidden nodes (none is transformable, FR-33) |
| `selection.invalid` | A numeric transform's values are not finite, a size is not positive, a scale is zero, or `SetTransform` names a node that does not exist |

## 8. UI requirements

- **Tool rail:** the select tool first, named "Select", with a pointer-arrow icon, tooltip "Select (V)"; shortcut `V` through the command registry. It is the default tool and, from M3.5, the tool the editor returns to after creation tools.
- **Menus:** an Edit menu with "Select all" (`Mod`+`A`) and "Deselect all", generated from the command registry; neither applies while focus is in a text field. M3.4 adds an Arrange menu: "Flip horizontal" (`Shift`+`H`), "Flip vertical" (`Shift`+`V`), "Rotate 90° clockwise" and "Rotate 90° counter-clockwise", which apply only with a selection.
- **Keyboard:** FR-12 on the focused canvas. The canvas host forwards `Tab` and `Shift`+`Tab` to the engine and prevents the browser's focus move only when the selection is not empty. Arrow keys pan the canvas with an empty selection (SPEC-EDT-001) and are left to nudging with a selection (M3.4).
- **Announcements:** FR-16, in the message catalog with plural forms; after a keyboard transform (M3.4) the new position of the selection's bounds is announced after a nudge, and the Arrange commands announce what they did ("Flipped horizontally", "Rotated 90° clockwise"), debounced as FR-16.
- **Cursors:** M3.3: the default arrow. M3.4: the move cursor over a selected node; over a handle, the CSS resize cursor (`ns-resize`, `ew-resize`, `nesw-resize`, `nwse-resize`) nearest to the handle's direction on screen, so that it follows the box's rotation in 45° steps; in the rotation zone, a rotation cursor the UI draws.
- **Touch and pen:** taps select like clicks; handles have a larger hit area with touch and pens (FR-34).
- **Localization:** the tool name, menu entries and announcements are in the message catalog.

## 9. Edge cases

| Case | Expected behavior |
| --- | --- |
| Click on a transparent pixel of an image | Counts as a hit in the MVP (bounding-box hit testing for images, SPEC-ENG-005 FR-5) |
| Selected node is deleted by another command or a remote change | Removed from the selection (existing filtering) |
| Selected node becomes hidden or locked | Stays selected (the layers panel may select such nodes, FR-11); it is not transformable (M3.4, FR-33) |
| Marquee started over a locked or hidden node | Treated as empty canvas: it is not hit |
| Click inside an entered group on empty space within the group's bounds | Nothing hit: the selection is cleared and the scope returns to the top level |
| Double-click on a node that is not a group | Same as a click (text editing arrives in M3.6) |
| `Mod`+`A` with focus in a text field | Selects the field's text; the canvas selection is unchanged |
| `Tab` with an empty selection | Not handled by the engine; focus leaves the canvas |
| Selection spread over several parents, then Escape | The scope is the top level: the selection is cleared |
| `Enter` on an empty group or a group whose children are all hidden | The group stays selected |
| Marquee with `Within` scope | Only the scope's children are candidates |
| Read-only session | Selection works fully; transforms (M3.4) do nothing |
| No document | Clicks, keys and `SelectAll` select nothing; no error |
| Pointer cancelled mid-marquee | The selection at the press is restored |
| Drag begins on an unselected node while others are selected | Selection is replaced by that node, then (M3.4) moved |
| Shift-drag begins on an unselected node | Node is added, then (M3.4) all move |
| Resize of a multi-selection containing rotated nodes, non-proportional | Per FR-23; verified by golden tests; never produces invalid transforms |
| Resize to zero or through the anchor | Clamped at minimum size, then flips once past the anchor |
| Rotate a multi-selection | Each node rotates about the common center: positions orbit and rotations add |
| Nudge while a pointer gesture is active | Ignored |
| Undo during an active gesture | The gesture is committed first (SPEC-EDT-003 FR-18); the undo then undoes it |
| Very large selection (5,000 nodes) | Individual outlines are replaced by the single bounding box above 200 nodes (FR-15) |

## 10. Testing scenarios

M3.3:

| ID | Level | Scenario | Covers |
| --- | --- | --- | --- |
| T-1 | Property | `Select` with random IDs and modes on random trees never leaves a node with a selected ancestor, keeps document order and only existing IDs | FR-1, FR-2 |
| T-2 | Unit | Selection functions: scope, select-all, siblings with wrapping, children, parents, escape, select-behind; hidden and locked nodes skipped | FR-3, FR-5, FR-9, FR-11 – FR-13 |
| T-3 | Session (input script) | Click, Shift-click, `Mod`-click, click on empty canvas and on an artboard background, press versus release rules for multi-selections | FR-3, FR-6 – FR-8 |
| T-4 | Session (input script) | Double-click into nested groups level by level, clicks within the entered scope, Escape back out to an empty selection | FR-3 – FR-5 |
| T-5 | Session (input script) | Marquee: intersect, `Alt` contain, Shift additive, `Mod` deep, scope, artboards excluded, Escape and pointer cancel restore | FR-10 |
| T-6 | Session (input script) | `Alt`-click cycles behind and wraps; `Tab`, `Shift`+`Tab`, `Enter`, `Shift`+`Enter`, Escape; `SelectAll` at the top level and inside a scope | FR-9, FR-12, FR-13 |
| T-7 | Session | Undo and redo restore the selection of each step, including the scope | FR-1 |
| T-8 | Session | Overlay: hover outline, outlines of a rotated node at two zooms and after a pan, the multi-selection bounding box, the marquee, the 200-node limit; selection changes in read-only sessions | FR-14, FR-15 |
| T-9 | Determinism | A recorded selection script replays to the same selection, events and overlay natively and in WebAssembly | TR-5 |
| T-10 | Performance | Mean time per marquee move over 1,000 nodes | TR-1 |
| T-11 | Unit (web) | Announcement text with plural forms and the three-name limit; debounce; `Tab` forwarding only with a selection | FR-16, section 8 |
| T-12 | End-to-end | Select tool from the rail and by `V`; click, Shift-click, marquee, Escape and `Mod`+`A` in the editor through the engine | FR-3, FR-10, FR-13, FR-17 |
| T-13 | Accessibility | Keyboard-only selection on the canvas; the live region announces the selection; axe on the editor with the select tool | FR-12, FR-16, US-4 |

M3.4:

| ID | Level | Scenario | Covers |
| --- | --- | --- | --- |
| T-20 | Unit | `apply_gesture` for move, each resize handle, rotation on axis-aligned, rotated and nested nodes | FR-21 – FR-23 |
| T-21 | Property | Resize then inverse resize restores geometry; rotate by θ then −θ restores | TR-2 |
| T-22 | Input script | Each modifier: constrain, proportional, from center, duplicate, angle snap | FR-20, FR-21, FR-28 |
| T-23 | Input script | Text node side versus corner resize; image proportional default | FR-24, FR-25 |
| T-24 | Input script | Escape mid-gesture reverts; one history entry per gesture; nudge burst coalescing | FR-29, FR-32 |
| T-25 | Golden | Overlay: single rotated node, multi-selection, small selection handle reduction; a non-proportional resize of a multi-selection with a rotated member | FR-15, FR-23, FR-34 |
| T-26 | End-to-end | Keyboard-only: select, move, flip, rotate through commands | US-4 |
| T-27 | Accessibility | Announcements after keyboard transforms | Section 8 |
| T-28 | Performance | Drag 20 nodes | TR-1 |

## 11. Acceptance criteria

M3.3:

- [x] All selection gestures behave as specified, including inside nested groups and select-behind. Verified 2026-12-17 (T-1 – T-6, T-9, T-12).
- [x] Selection outlines follow nodes exactly during zoom and pan. Verified 2026-12-17 (T-8: a rotated node at two zooms and after a pan).
- [x] Undo and redo restore the selection that existed at each step. Verified 2026-12-17 (T-7).
- [x] Selection can be changed entirely by keyboard. Verified 2026-12-17 (T-6; T-13 in Chromium and Firefox).
- [x] Selection changes are announced to assistive technology. Verified 2026-12-17 (T-11, T-13).
- [x] A marquee over 1,000 nodes meets TR-1. Verified 2026-12-17: 0.18 ms per move over 999 nodes, natively in release (T-10).

M3.4:

- [x] Resizing a rotated node keeps the opposite handle fixed on screen. Verified 2026-12-17 (T-20 on axis-aligned, rotated and nested nodes; T-22).
- [x] Strokes, corner radii and font sizes are unchanged by side-handle resizing. Verified 2026-12-17 (T-20, T-23).
- [x] Every gesture yields exactly one undo step and Escape fully reverts it. Verified 2026-12-17 (T-22 for moving, resizing and rotating; T-24 for nudge bursts; T-28).
- [x] Keyboard, pointer and numeric transforms of the same amount produce identical documents. Verified 2026-12-17 (`keyboard_pointer_and_numeric_transforms_of_the_same_amount_give_identical_documents`: equal documents for moving and resizing, the same box within 1e-9 for a quarter turn).
- [ ] Performance targets hold on the reference document. Engine side verified 2026-12-17: 0.10 ms per move dragging 20 of 1,000 nodes, natively in release (T-28); NFR-01's frame rate on the reference document waits for T-0091.

## 12. Dependencies

| Kind | Item |
| --- | --- |
| Requires | [SPEC-EDT-003](tool-system.md) (tools, gestures, overlay; M3.2), [SPEC-ENG-005](../engine/hit-testing.md) (hit testing; M2.9), [SPEC-ENG-002](../engine/operations-and-history.md) (interactions), [SPEC-ENG-003](../engine/engine-bridge.md) (`Select`, view models) |
| Third-party libraries | None new |
| Enables | M3.5 – M3.10, snapping (M3.13), crop tool (M4.3) |

## 13. Implementation checklist

Tasks in the [backlog](../../tasks/backlog.md): this specification is T-0192; steps 1 – 2 are T-0193 (with the rail item and `V`); 3 – 5 are T-0194; 6 is T-0195. M3.4's steps 7 – 16 (T-0073) are T-0196 (the M3.4 part of this specification, steps 7 – 8), T-0197 (steps 9 – 10), T-0198 (steps 11 – 13), T-0199 (steps 14 – 15) and T-0200 (step 16 with the UI).

M3.3:

- [x] 1. `session::selection` with FR-2 in `Select`, `SelectAll`, `ToolContext::select` and `ToolContext::query_rect` (T-1, T-2, T-7).
- [x] 2. Select tool registered first: click, Shift-click, `Mod`-click, double-click, Escape, select-behind and the keys of FR-12 (T-3, T-4, T-6).
- [x] 3. Hover outline, selection outlines and the bounding box in the overlay (T-8).
- [x] 4. Marquee with its overlay (T-5).
- [x] 5. Recorded selection script and its WebAssembly replay; marquee performance in `just test-rust` (T-9, T-10).
- [x] 6. UI: Edit menu with Select all and Deselect all; `Tab` forwarding; announcements; end-to-end and accessibility tests; documentation and statuses (T-11 – T-13).

M3.4:

- [x] 7. `OrientedBox` computation for single and multiple selections (FR-22).
- [x] 8. `apply_gesture` with unit and property tests (T-20, T-21).
- [x] 9. Move interaction with constraint and duplicate (T-22).
- [x] 10. Handles in the overlay with adaptive visibility; handle hit testing; cursors (T-25).
- [x] 11. Resize interaction with modifiers, flipping, minimum sizes (T-22).
- [x] 12. Text and image resize rules (T-23).
- [x] 13. Rotation interaction with angle snap.
- [x] 14. Nudge with burst coalescing; flip and rotate commands; numeric commands (T-24, T-26).
- [x] 15. Readout overlay; snapping hook (identity).
- [x] 16. Performance and accessibility tests; update statuses (T-27, T-28).

## Open questions

| # | Question | Needed by | Resolution |
| --- | --- | --- | --- |
| 1 | Exact rule for non-proportional scaling of rotated members in a multi-selection (FR-23) | M3.4 step 8 | Resolved (2026-12-17) by prototype: three fits compared on 85 rotated members (5° – 85°) under five non-uniform scalings, by the root mean square distance of their corners from the exact, sheared result. The least-squares rectangle (its axes from the principal eigenvector of the sheared edges) is closest in every case, mean 14.1 page units for a 100 × 40 box, against 20.8 for the polar decomposition of the new linear part and 15.5 for keeping the transformed horizontal axis; it alone gives the same result for the same rectangle described by other axes. Measured by numbers rather than a golden comparison, since the measure is exact; a golden scene of the result is T-25. `session::transform` test `oq1_…` |
| 2 | Should rotation be about the selection center or a movable pivot? | After MVP | Center only in the MVP |
| 3 | Alpha-aware hit testing for images | v0.2 | Deferred |
| 4 | Is the scope stored or derived? | M3.3 step 1 | Resolved (2026-12-17): derived from the selection (section 5), so undo, redo and remote changes cannot leave it stale |
| 5 | Select-behind by repeated clicks or a modifier? | M3.3 step 2 | Resolved (2026-12-17): `Alt`-click (FR-9). Repeated clicks at one position already form a double-click series (SPEC-EDT-003 FR-9), which enters groups (FR-4) |

## Change log

| Date | Change |
| --- | --- |
| 2026-12-15 | Created |
| 2026-12-17 | Selection part completed and approved under the maintainer's standing instruction of 2026-12-16 (T-0192): built on SPEC-EDT-003's tool system; the scope derived from the selection; press versus release rules (FR-8); select-behind by `Alt`-click instead of repeated clicks and `Mod`+`[`; keyboard selection as select-tool keys with `SelectAll` as the only new command; `Tab` passes focus on with an empty selection; text editing on `Enter` and double-click moved to M3.6; artboards not selectable by clicking until labels (KL-28); common and mixed values of the `Selection` view model moved to SPEC-EDT-006; overlay from the existing primitives in the accent color; testing scenarios renumbered (M3.3: T-1 – T-13; M3.4: T-20 – T-28); checklist mapped to T-0193 – T-0195 |
| 2026-12-17 | Steps 1 – 2 done (T-0193): `session::selection` (`scope`, `hit_scope`, `normalize`, `select_all`, `sibling`, `children`, `parents`, `escape`, `behind`, `selectable`, `is_artboard`); `Select` normalizes by FR-2 (Toggle: removed nodes leave, added ones are named); `SelectAll`; `ToolContext::select` and `ToolContext::query_rect`; `SelectTool` (`chromavel.tool.select`) registered before the hand, with the rail item, its icon and `V` (moved here from step 6, since registering the tool changes the rail). T-1 – T-4, T-6 and T-7 are in `session/selection/tests.rs`; the SPEC-EDT-003 tests and the recorded input select the hand explicitly |
| 2026-12-17 | Steps 3 – 5 done (T-0194): the select tool's overlay (oriented outlines from `geometry_bounds` through `local_to_page`, the bounding box above one node, only the box above `OUTLINE_LIMIT` = 200, the hover outline, the marquee in the accent at 10 % alpha), `ToolView::text` for text bounds; the marquee with intersect, `Alt` contain, Shift add, `Mod` deep and the scope of the selection at the press. The session keeps the selection of a gesture's press and restores it when the gesture is cancelled by Escape or a cancelled pointer (FR-10), for every tool; an interrupted gesture keeps the selection. T-5 and T-8 are in `session/selection/tests.rs`; T-9 is `tests/input/selection.json` replayed by `tests/input.rs` and `chromavel-wasm/tests/input.rs` (the replay helper gained `bind` for IDs created by commands, and compares the `Selection` model by count and bounds); T-10 in `tests/input_perf.rs` measured 0.18 ms per marquee move over 999 nodes in release |
| 2026-12-17 | Step 6 done (T-0195): the Edit menu (`edit.selectAll` on `Mod`+`A`, `edit.deselectAll`), shown in the editor only; the canvas keeps `Tab` only with a selection; the announcer in the canvas's polite live region, debounced 300 ms; `selection.spec.ts` (T-12, T-13). The M3.3 acceptance criteria verified; the M3.3 part is implemented, and the specification stays Approved until M3.4. |
| 2026-12-17 | M3.4 part completed under the maintainer's standing instruction of 2026-12-16 (T-0196), with T-0073 split into T-0196 – T-0200: FR-20 – FR-34 made precise (the box from geometry bounds, handle sizes and hit areas, the rotation zone's precedence, `Alt` at drag start, text without top and bottom handles, images-only proportional default since the format has no aspect-lock flag, minimum sizes at the selection box, nudges in page units with bursts as one open interaction); FR-15's bounding box becomes the selection box from M3.4; resizing an artboard keeps its children on the page; open question 1 resolved by prototype (least-squares rectangle); `apply_gesture` is `Plan::ops`, with no mode; the commands' fields, `selection.invalid`, the `readout` of the `Tool` view model, the resize and rotate cursors, `ToolContext::resolve`, text extents in `ResolveContext`, the Arrange menu and its announcements. Steps 7 – 8 done: `session::transform` (`Handle`, `OrientedBox`, `transformable`, `node_box`, `selection_box`, `scale_about`, `Plan`) with T-20 and T-21 (256 cases each) in `session/transform/tests.rs` |
| 2026-12-17 | Steps 9 – 10 done (T-0197): moving by drag (`Shift` constrains, also when pressed mid-drag; `Alt` at the drag's start moves copies made by the `Duplicate` resolver through `ToolContext::resolve`; an `Alt`-press on an unselected node selects it when the drag starts); the selection box replaces the bounding box (FR-15); handles drawn and hit only when every selected node is transformable and the session can change, so a selection with a locked node shows none; a single level or upright line keeps the two edge handles along its length; the cursor follows the pointer after clicks and drags; `rotate` drawn by the editor as an image cursor; new labels `command.move`, `command.resize`, `command.rotate`, `command.flip`. T-22 (moving) and the handle and cursor tests in `session/tools/select/tests.rs`; T-25 as the golden scenes `overlay-rotated`, `overlay-multi` and `overlay-small` (`chromavel-cli` golden tests, which now draw the session's overlay for these scenes). `set_viewport` rebuilds the overlay |
| 2026-12-17 | Steps 11 – 13 done (T-0198): resizing by a handle from the opposite one (an edge changes one axis), `Shift` proportional (the larger factor at a corner; the other axis about its center line at an edge), `Alt` about the center, flipping once the pointer passes the anchor, at least one unit along a changed axis (a single line may keep a zero height); the grab offset kept so a handle does not jump; images proportional by default with `Shift` inverting it; a single text node scaled proportionally at its corners (font size) and resized in width at its side handles; rotating from the zones about the box's center with `Shift` snapping the result to 15° steps. T-22 (resize, rotate, `Escape`, multi-selection) and T-23 in `session/tools/select/tests.rs` |
| 2026-12-17 | Steps 14 – 15 done (T-0199): arrow keys nudge by 1 or 10 page units in one tool interaction that a nudge more than 500 ms after the previous one, any other pointer or key input, or any command commits (`ToolContext::time` and `ToolContext::interaction_active`); ignored during a pointer gesture; `MoveBy`, `ResizeTo`, `ResizeBy`, `RotateBy`, `Flip` and `SetTransform` as registered resolvers through `Plan::ops`, with `selection.empty` (severity info), `selection.locked` (warning) and `selection.invalid`; `SetTransform` applies the rotation about the box's center, then the size from its top left corner, then the position, and works on any transformable node, selected or not; resolvers get the text extents in `ResolveContext.text`; the `Tool` view model's `readout` (move delta, box size, rotation in (−180°, 180°]) through `Tool::readout`; the snapping hook `transform::snap` is the identity. Tests in `session/transform_commands/tests.rs` (FR-30), T-24 and the readout in `session/tools/select/tests.rs`, and the wire format in `protocol/tests.rs`. The UI (Arrange menu, arrow keys reaching the engine, the readout's drawing, announcements) is T-0200 |
| 2026-12-17 | Step 16 done (T-0200), M3.4 implemented: the Arrange menu (Flip horizontal `Shift`+`H`, Flip vertical `Shift`+`V`, Rotate 90° clockwise and counter-clockwise), enabled with a selection; arrow keys with a selection reach the engine with their default prevented; the readout drawn next to the pointer, hidden from assistive technology; announcements of nudges (the selection's new position) and of the Arrange commands, debounced with the selection's; the editor grid is as wide as the window, so that the header with the Arrange menu fits 512 px (the document title shrinks). T-25 gained `overlay-resize`; T-26 and T-27 in `apps/web/e2e/selection.spec.ts` (axe skipped in Firefox, TD-28); T-28 in `crates/chromavel-engine/tests/input_perf.rs` |
| 2026-12-19 | SPEC-EDT-006 (T-0211) builds on this specification without changing it: the panel's position, size and rotation are read from the box of FR-22 and written through `Plan::ops` as `SetTransform` does, for each selected node by itself; the readout of FR-31 stays and agrees with the panel for a single node (its FR-10 – FR-12, FR-32). An aspect-lock flag (FR-25) did not arrive with the panel: images keep their proportions in numeric resizes too |
| 2026-12-19 | [SPEC-EDT-007](alignment-and-distribution.md) (T-0221) builds on this specification without changing it: `Align` and `Distribute` take a node's bounds from the box of FR-22, move only transformable nodes (FR-33) and give each its translation through `Plan::ops`; the Arrange menu gains an "Align and distribute" submenu after the rotation items |
| 2026-12-20 | [SPEC-EDT-011](rulers-guides-snapping.md) (T-0255, M3.13) fills the snapping hook of section 5: the identity `transform::snap` is replaced by the service `session::snap`, called by the select tool where it computes a move or a resize (its FR-34, FR-36), since a hook from gesture to gesture cannot know which sides a resize moves; nudges and the numeric commands stay unsnapped (its FR-38); a press on a guide comes after the handles and the rotation zone and before nodes (its FR-27); the readout gains the kind `guide`. This specification's text is amended when that is built (T-0259, T-0260) |
| 2026-12-20 | Section 5 amended by SPEC-EDT-011 (T-0259): the identity snapping hook is gone; a move and an upright box's resize snap through `session::snap` (its FR-30, FR-34, FR-36), `Mod` suspending it; nudges and the numeric commands apply their values as given (its FR-38) |
| 2026-12-21 | [SPEC-EDT-012](artboards-and-pages.md) (T-0264, M3.14) adds what this specification left to artboard labels: a press in an artboard's label zone selects the artboard and a drag from it moves it, after the handles, the rotation zones and a guide and before nodes (its FR-27, FR-28), which lifts KL-28 when built; a click on an artboard's background still deselects and the marquee still leaves artboards out (FR-6, FR-10). A move by the pointer reparents top-level nodes to the artboard under their centers in every preview (its FR-30 – FR-34); nudges and the numeric commands do not. The selection holds nodes of the active page only (its FR-5). This specification's text is amended when that is built (T-0267, T-0268) |
| 2026-12-22 | Amended by SPEC-EDT-012 (T-0268): FR-20 names the reparenting of moved top-level nodes and the drag of an artboard by its label, both built; nudges, resizing, rotating and the numeric commands keep every node's parent |
