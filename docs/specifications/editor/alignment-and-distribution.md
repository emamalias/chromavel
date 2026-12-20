# SPEC-EDT-007 — Alignment and Distribution

| | |
| --- | --- |
| **Status** | Implemented |
| **Milestone** | [M3.9](../../roadmap/phase-03-editor.md#m39--alignment-and-distribution) |
| **Features** | ED-09 |
| **Priority** | P0 |
| **Owner crates and packages** | `chromavel-engine` (`session::arrange`: the bounds, the participants, the `Align` and `Distribute` resolvers, the availability in the `Selection` view model), `packages/engine-client` (generated types, the selection store's new member), `packages/ui` (`IconButton`'s unavailable state), `apps/web/src/commands` (the eight commands, their shortcuts, the Arrange submenu), `apps/web/src/features/arrange` (the alignment bar) |
| **Last updated** | 2026-12-19 |

## 1. Feature overview

Alignment lines selected elements up along an edge or a center line: left, horizontal center, right, top, vertical middle, bottom. Distribution spaces three or more elements so that the gaps between them are equal, horizontally or vertically. Both are single commands: one press, one undo step. They are the fastest way to make a layout tidy without typing coordinates, and every design tool offers them in the same form.

With several elements selected they are aligned to each other; a single element is aligned to the artboard that contains it. Locked elements are *anchors*: they stay where they are and the others are aligned to them. Elements are moved, never resized or turned, and each stays in its parent.

The engine does all of it. `Align` and `Distribute` are registered commands of [SPEC-ENG-003](../engine/engine-bridge.md) that resolve to the `SetProps` ops a move already uses, through the gesture function of [SPEC-EDT-002](selection-and-transform.md). The engine also reports, in the `Selection` view model, whether each command applies to the selection and why not; the interface shows eight buttons at the top of the properties panel, eight entries in the Arrange menu and eight shortcuts, all generated from the command registry.

Out of scope: aligning to one chosen element of the selection, a key object ([KL-37](../../tasks/known-limitations.md#kl-37--no-alignment-to-a-chosen-element); a locked element serves as one); bounds that include the stroke ([KL-38](../../tasks/known-limitations.md#kl-38--alignment-ignores-strokes)); tidying into a grid, and distributing by a typed spacing or by centers or edges ([KL-39](../../tasks/known-limitations.md#kl-39--no-tidy-up-or-spacing-by-a-typed-value)); aligning a single element to its group or to the page; snapping and smart guides while dragging (M3.13); aligning text inside its box, which is the `text.align` parameter of [SPEC-EDT-006](properties-panel.md); the floating contextual toolbar that the visual design names (no MVP milestone builds it); shortcut customization (v0.3); auto layout (not planned for the MVP).

## 2. User stories

- **US-1:** As a user, I select several elements and line them up along their left edges, their centers or any other side with one press.
- **US-2:** As a user, I select one element and center it on its artboard.
- **US-3:** As a user, I select three or more elements and make the gaps between them equal.
- **US-4:** As a user, I lock an element and align the others to it, and it does not move.
- **US-5:** As a user, one undo takes an alignment back, whatever the number of elements it moved.
- **US-6:** As a user, I see which of the commands apply to my selection, and I am told why one does not.
- **US-7:** As a keyboard-only or screen-reader user, I reach every command by a shortcut, the menu or the panel, and I hear what was done.

## 3. Functional requirements

Coordinates are page units in page space unless stated otherwise. Commands in `code font` are engine commands of SPEC-ENG-003 section 7 or of section 7 below. `Mod` is Cmd on Apple platforms and Ctrl elsewhere. Five terms are used throughout:

- A node's **bounds** are the axis-aligned rectangle in page space around the four corners of its box (FR-1).
- A **mover** is a selected node that the command may move (FR-2).
- An **anchor** is a selected node that takes part but is never moved (FR-3).
- The **participants** are the movers and the anchors.
- The **reference** is the rectangle that `Align` aligns the movers to (FR-8).

### Which nodes take part

| ID | Requirement |
| --- | --- |
| FR-1 | **Bounds.** A node's bounds must be computed from its box as [SPEC-EDT-002](selection-and-transform.md) FR-22 defines it (`transform::node_box`): the node's geometry bounds without its stroke, a text by its laid-out size, a group by its content, mapped through the node's local-to-page transform. The bounds are the smallest axis-aligned page rectangle that contains the box's four corners, so a rotated node takes part with the extent it covers on the page. |
| FR-2 | A selected node must be a mover when it has a box and is transformable as SPEC-EDT-002 FR-33 defines it (`transform::transformable`): it and all its ancestors are visible and unlocked. |
| FR-3 | A selected node must be an anchor when it has a box, it and all its ancestors are visible, and it or one of its ancestors is locked. An anchor is never changed by `Align` or `Distribute`. |
| FR-4 | A selected node that is hidden or has a hidden ancestor, or that has no box (an empty group, a node of unknown kind), must be ignored: it is not moved, and it contributes to no reference, order or count. |
| FR-5 | When the participants are on more than one page, the command must fail with `selection.mixed_pages`. |
| FR-6 | The selected node is what moves. A group moves as a unit, by its own transform, and its children keep their transforms; an artboard moves with everything in it. A node and one of its ancestors are never both selected (SPEC-EDT-002 FR-2), so no node is moved twice. |

### Align

| ID | Requirement |
| --- | --- |
| FR-7 | `Align { alignment }` must move every mover so that one line of its bounds meets the same line of the reference: `left`, the left edges (smallest x); `horizontalCenter`, the centers along x (the mean of the left and right edges); `right`, the right edges; `top`, the top edges (smallest y); `verticalMiddle`, the centers along y; `bottom`, the bottom edges. |
| FR-8 | **Reference.** With at least one anchor, the reference is the union of the anchors' bounds, and the movers' bounds do not contribute. With no anchor and two or more movers, it is the union of the movers' bounds. With no anchor and one mover, it is the bounds of the artboard that contains the mover: its nearest ancestor that is an artboard, which is never the mover itself. With one mover, no anchor and no containing artboard, the command must fail with `selection.no_artboard`. |
| FR-9 | **Movement.** A mover must be translated in page space along one axis only: `left`, `horizontalCenter` and `right` change x and leave y exactly as it was; `top`, `verticalMiddle` and `bottom` change y and leave x. Its size, rotation, flips and every other property stay as they were, and it stays in its parent: the translation is converted to the parent's space through the parent's local-to-page transform, by the gesture function of SPEC-EDT-002 (`Plan::ops`). Nodes in different parents are therefore aligned by where they are on the page. |
| FR-10 | With an empty selection the command must fail with `selection.empty`. With a selection that has no mover (every participant is an anchor, or every selected node is ignored), it must fail with `selection.locked`. |

### Distribute

| ID | Requirement |
| --- | --- |
| FR-11 | `Distribute { axis }` needs at least three participants, and fails with `selection.too_few` with fewer; with no mover among them it fails with `selection.locked`. Along the axis (`horizontal`: x; `vertical`: y) a node's *leading edge* is the smaller coordinate of its bounds, its *trailing edge* the larger, its *extent* their difference and its *center* their mean. The participants are ordered by center, and nodes with equal centers by document order, back to front. |
| FR-12 | **Fixed nodes.** The first and the last participant in that order, and every anchor, must stay where they are. Each run of movers between two consecutive fixed nodes, `a` before it and `b` after it, is placed between them: the *free space* is the leading edge of `b` minus the trailing edge of `a` minus the sum of the run's extents; the *gap* is the free space divided by the number of nodes in the run plus one. When the gap is not negative, the movers are placed in order, each with its leading edge one gap after the trailing edge of the node before it, so that all gaps of the run, including those to `a` and `b`, are equal. With no anchor in the selection there is one run, and the gaps between all the participants are equal. |
| FR-13 | **When the run does not fit.** When the gap of FR-12 would be negative (the run's nodes are together longer than the space between `a` and `b`), the run's movers must instead be placed with their centers at equal steps between the center of `a` and the center of `b`, in the same order. |
| FR-14 | A mover is moved along the axis only, as FR-9 describes; the other axis is untouched. |

### The commands

| ID | Requirement |
| --- | --- |
| FR-15 | Each command must apply as one transaction and one history step, labeled `command.align` or `command.distribute` with the number of nodes it moved. Undo must restore every moved node exactly; redo must apply the same result again. The selection, the viewport and the active tool do not change. |
| FR-16 | **Nothing to move.** A mover whose translation is at most 1e-6 page units in magnitude must be left out of the transaction. When no mover is left, the command must succeed without a transaction and without a history step. Aligning what is already aligned is therefore not an undo step, and a command repeated on its own result changes nothing. |
| FR-17 | Results must not be rounded to whole units, to the pixel grid or to anything else: the document holds the positions FR-7, FR-12 and FR-13 give, in `f64`. The same command on the same document and selection must give the same ops on every platform. |
| FR-18 | A command that fails must change nothing. In a read-only session both commands fail with `session.read_only`; without a document, with `session.no_document`. |
| FR-19 | A command that arrives while an interaction is active (a drag on the canvas, a nudge burst, a scrub in the properties panel, a typing burst) must first commit that interaction, as every document-changing command does ([SPEC-ENG-002](../engine/operations-and-history.md#interaction-semantics), rule 5), and then act on the document as it is. |
| FR-20 | **Availability.** The `Selection` view model must report, for `Align` and for `Distribute`, the code of the error the command would fail with for the current document and selection, or nothing when it would run: `session.read_only`, `selection.empty`, `selection.mixed_pages`, `selection.locked`, `selection.no_artboard` (align), `selection.too_few` (distribute), checked in that order. The view model and the resolvers must take this from one function, so that what is reported is what the command answers. A command that would run but would move nothing (FR-16) is reported as available. |

### The interface

| ID | Requirement |
| --- | --- |
| FR-21 | The editor must register the eight commands of the table below in the command registry, scoped to the editor. Each sends its engine command, which acts on the selection. Their shortcuts are matched by the physical key (`KeyboardEvent.code`) and are suspended while focus is in a text field, which includes the canvas's text-input proxy while a text is edited. |
| FR-22 | **Enabled.** A command is enabled when the engine is ready, a document is open and the `Selection` view model reports no code for its engine command (FR-20). The six align commands share one state and the two distribute commands another. A disabled command is disabled in every menu and in the alignment bar, and does nothing from its shortcut (SPEC-EDT-010 FR-18). |
| FR-23 | **Menu.** The Arrange menu must gain, after its rotation items and a separator, a submenu "Align and distribute" with the six align commands in the order of the table, a separator, and the two distribute commands. Each entry shows its shortcut. |
| FR-24 | **Alignment bar.** While a document is open and the selection is not empty, the right panel must show a toolbar named "Align and distribute" above the sections of the properties panel: six icon buttons for the align commands in the order of the table, a separator, and two for the distribute commands. Each button is generated from its registry command: its name, its tooltip with the shortcut, its state and its action. With an empty selection the bar is absent, and the panel shows the empty state of SPEC-EDT-006 FR-4 alone. |
| FR-25 | **Unavailable, with the reason.** A button of the bar whose command is disabled must stay focusable, be exposed as disabled to assistive technology, and give the reason: its tooltip, shown on hover and on keyboard focus, and its accessible description are the localized message of the code FR-20 reports (`error.<code>`), for example "Select three or more layers to distribute them." Pressing it changes nothing and says the reason in the polite live region. |
| FR-26 | **Announcements.** After a command succeeds, the canvas's polite live region must say what was done: "Aligned left", "Aligned to horizontal center", "Aligned right", "Aligned top", "Aligned to vertical middle", "Aligned bottom", "Distributed horizontally", "Distributed vertically". It is announced through the action announcement of [SPEC-EDT-005](layers-panel.md) FR-33, debounced with the selection's, and also when nothing had to move, since it then describes the state the user asked for. |
| FR-27 | A command the engine rejects (the selection changed between the press and the engine's answer) must change nothing and report its error as every rejected command does: a toast with the localized `error.<code>` message. No announcement of success is made. |
| FR-28 | Pressing a button of the bar must leave focus on that button, so that several alignments can follow one another from the keyboard. |

The commands of FR-21:

| Command ID | Title | Engine command | Shortcut | Announcement |
| --- | --- | --- | --- | --- |
| `arrange.alignLeft` | Align left | `Align { alignment: "left" }` | `Alt`+`A` | Aligned left |
| `arrange.alignHorizontalCenter` | Align horizontal centers | `Align { alignment: "horizontalCenter" }` | `Alt`+`H` | Aligned to horizontal center |
| `arrange.alignRight` | Align right | `Align { alignment: "right" }` | `Alt`+`D` | Aligned right |
| `arrange.alignTop` | Align top | `Align { alignment: "top" }` | `Alt`+`W` | Aligned top |
| `arrange.alignVerticalMiddle` | Align vertical centers | `Align { alignment: "verticalMiddle" }` | `Alt`+`V` | Aligned to vertical middle |
| `arrange.alignBottom` | Align bottom | `Align { alignment: "bottom" }` | `Alt`+`S` | Aligned bottom |
| `arrange.distributeHorizontal` | Distribute horizontal spacing | `Distribute { axis: "horizontal" }` | `Alt`+`Shift`+`H` | Distributed horizontally |
| `arrange.distributeVertical` | Distribute vertical spacing | `Distribute { axis: "vertical" }` | `Alt`+`Shift`+`V` | Distributed vertically |

## 4. Technical requirements

| ID | Requirement |
| --- | --- |
| TR-1 | **Within one frame.** `Align`, and `Distribute`, on 1,000 selected shapes takes at most 8 ms on average in a native release build, from the dispatch of the command to its answer: resolving it, applying the transaction, recording the history step and updating the view models. This is half of a 60 fps frame ([NFR-01](../../product/non-functional-requirements.md#interaction)), which leaves the rest to the WebAssembly build and the frame's drawing. In Chromium on a developer machine the same command, sent from the page, is answered within 16 ms at the median and causes no main-thread task over 50 ms ([NFR-06](../../product/non-functional-requirements.md#interaction)); on CI the browser time is reported, and recorded as debt if it cannot be held there (as TD-44 and TD-47). The reference document waits for T-0091. |
| TR-2 | Computing the availability of FR-20 for 1,000 selected shapes adds at most 0.5 ms to a view-model update (release build, natively): one pass over the selected nodes, no reference and no movement computed. The bounds of SPEC-EDT-006 T-8 and SPEC-EDT-002 T-28 stay held. |
| TR-3 | All math is `f64` in page space and is converted to each node's parent space by `Plan::ops` (SPEC-EDT-002 TR-2). The tolerance of FR-16 is one constant, `arrange::TOLERANCE` = 1e-6 page units, used for nothing else. |
| TR-4 | **Idempotence.** For documents whose coordinates are within ±1e6 and whose ancestor scales are within 0.01 – 100: after `Align`, the aligned line of every mover's bounds is within 1e-6 of the reference's; after `Distribute`, the gaps of each run that fits differ by at most 1e-6; and the same command sent again records no history step and leaves the document identical. |
| TR-5 | The same command on the same document gives the same ops natively and in WebAssembly; the shared command script gains steps for both commands (SPEC-ENG-003 T-2, T-3). The order of FR-11 is total (center, then document order), so that no result depends on the order in which the selection was made. |
| TR-6 | The protocol changes are additive (section 7): `PROTOCOL_VERSION` does not change, and `just gen-types-check` passes with the regenerated types committed. The op set, the document model and the file format do not change: both commands resolve to the existing `SetProps` ops, one per moved node, each naming its node by ID ([SPEC-COL-001](../collaboration/collaboration-readiness.md)). |
| TR-7 | `Align`, `Distribute` and their values are bridge messages, hence untrusted: an unknown alignment or axis is rejected when the message is decoded, and no document, selection or command makes the engine panic, including corrupt trees, transforms that are not finite or cannot be inverted, and IDs that no longer exist. A node whose box cannot be computed is ignored (FR-4); a mover whose parent transform cannot be inverted is left where it is. |
| TR-8 | The interface holds no alignment logic: no bounds, no counts of movable nodes, no rule of FR-2 – FR-13 in TypeScript. Whether a command applies, and why not, comes from the `Selection` view model (FR-20). |
| TR-9 | The alignment bar renders when the selection becomes empty or not empty, when the availability changes and when its commands' other inputs change (the document, read-only mode); a `Selection` patch that changes only values does not render it. |
| TR-10 | Accessibility: WCAG 2.2 AA for the bar ([NFR-50](../../product/non-functional-requirements.md#accessibility)); every command is reachable without a pointer by its shortcut, the Arrange menu and the bar, with no keyboard trap (NFR-51); the bar is a toolbar with one tab stop and arrow-key movement; every button has an accessible name from the catalog and a target of at least 24 × 24 CSS px (NFR-54); the unavailable state is distinguishable in both themes, with increased contrast and under forced colors, and does not rely on color alone. The application defines no `accesskey`, so that `Alt` with a letter is never taken by an element of the page. |
| TR-11 | Every user-visible string and accessible name comes from the message catalog (SPEC-EDT-010 FR-24): the command titles (`command.arrange.*`), the submenu's and the toolbar's name, the history labels `command.align` and `command.distribute` with plural forms, the announcements (`editor.action.*`) and the messages of the three new error codes (`error.selection.*`). |
| TR-12 | The editor route stays within [NFR-11](../../product/non-functional-requirements.md#loading-and-size) (`just size-check`). |

## 5. Architecture considerations

- **The logic lives once, in the engine** ([ADR-017](../../architecture/technical-decisions.md#adr-017-tools-and-interaction-logic-live-in-the-engine); [frontend-architecture.md](../../architecture/frontend-architecture.md#responsibilities)). A new module, `session::arrange`, holds pure functions over the document and the selection: the bounds, the participants, the reference, the translations of each command, and the availability. Nothing in it reads a clock, the host or the viewport.
- **Commands through the registry** ([rust-engine-architecture.md](../../architecture/rust-engine-architecture.md#registries)). `Align` and `Distribute` are `CommandResolver`s registered for two new `CommandKind`s by `arrange::register`, called from `resolvers::register_builtin` as `transform_commands::register` is. The session needs no code for them: `Session::resolve` applies their `Resolution` as one strict user transaction, a resolution without ops records nothing (FR-16), read-only mode rejects every command that has a `CommandKind`, and `Session::dispatch` commits an active interaction before any command that is not on its list of exceptions (FR-19).
- **Movement goes through the transform code.** Each mover's translation is the rigid gesture `Affine::translate(delta)` given to `Plan::ops` for that node alone, the one gesture function of SPEC-EDT-002. The conversion to the parent's space (`P⁻¹ · G · P · M`), the rule that a group takes a rigid gesture in its own transform, and the `SetProps` ops are that code's; alignment adds none of its own. `MoveBy` gives one translation to the whole selection; these commands give each mover its own, which is the only reason they are not expressed as `MoveBy`.
- **Bounds are the box's, not the stroke's.** `transform::node_box` is the box of the selection overlay, of the handles and of the properties panel's X, Y, W and H. Aligning by it means that two shapes aligned left show the same X in the panel whatever their strokes, and that the selection box's edge is the edge that was aligned. The phase file's "visual bounds of rotated nodes" is read as the extent a rotated node covers on the page, which FR-1 takes; `Document::visual_bounds`, which adds the stroke, is not used (open question 1, [KL-38](../../tasks/known-limitations.md#kl-38--alignment-ignores-strokes)).
- **Anchors alone are the reference.** If the reference were the union of anchors and movers, aligning centers would not be idempotent: moving the movers changes the union, and the second press would move them again. With the anchors as the whole reference, the reference cannot change by the command, and the locked element behaves as the key object users expect (open question 2).
- **Availability is a view-model field.** The interface must disable the commands and say why, and the rules (movers, anchors, a containing artboard) are the engine's. They are reported in `SelectionState.arrange`, computed in the pass of `view_models::selection_state` that already walks the selection, by the function the resolvers call first. This follows SPEC-EDT-006, which added the selection's values to the same view model for the same reason.
- **The interface is generated from the command registry** ([frontend-architecture.md](../../architecture/frontend-architecture.md#commands-shortcuts-and-menus)). The eight commands are `CommandSpec`s in `apps/web/src/commands/arrange-commands.ts`; the menu, the shortcut handler and the bar's buttons are generated from them. `CommandSpec` gains one optional member, `disabledReason`, for FR-25.
- **Feature folder.** `apps/web/src/features/arrange/`: `AlignmentBar`, its styles and tests. `editor/EditorScreen.tsx` mounts it in the right panel before `PropertiesPanel`, inside the panel's region and error boundary. It is not a section of the properties panel: that panel stays generated from parameter schemas, with no code for a particular set (SPEC-EDT-006 TR-6), and the two features do not import each other.
- **Decisions forced:** none that needs an ADR. No crate boundary, document type, op or file format changes; the protocol gains two commands, two enumerations, one view-model member and three error codes, all additive, as every milestone since M3.1 has added them.

## 6. Data structures

No document-model type changes. New wire types in `chromavel-engine` (`protocol/mod.rs` and `protocol/view_model.rs`), generated to TypeScript as the other protocol types are:

```rust
/// The line `Align` brings together (FR-7).
#[serde(rename_all = "camelCase")]
pub enum Alignment { Left, HorizontalCenter, Right, Top, VerticalMiddle, Bottom }

/// The axis `Distribute` spaces along (FR-11).
#[serde(rename_all = "camelCase")]
pub enum DistributeAxis { Horizontal, Vertical }

pub enum Command {
    // …
    /// Aligns the selection's movers (SPEC-EDT-007 FR-7).
    Align { alignment: Alignment },
    /// Spaces the selection's movers equally (SPEC-EDT-007 FR-11).
    Distribute { axis: DistributeAxis },
}

/// FR-20: the code each command would fail with; absent when it would run.
#[serde(rename_all = "camelCase")]
pub struct ArrangeState {
    pub align: Option<String>,
    pub distribute: Option<String>,
}

pub struct SelectionState {
    // … `ids`, `bounds`, and the members of SPEC-EDT-006
    #[serde(default)]
    pub arrange: ArrangeState,
}
```

In the engine (`session/arrange.rs`), not on the wire:

```rust
/// FR-16: translations up to this many page units are not applied.
pub const TOLERANCE: f64 = 1e-6;

/// FR-1: the axis-aligned page bounds of the node's box.
pub fn bounds(doc: &Document, id: NodeId, text: &dyn TextExtents) -> Option<Rect>;

/// FR-2 – FR-4: the selection's movers and anchors with their bounds, in document order.
pub struct Participants { pub movers: Vec<(NodeId, Rect)>, pub anchors: Vec<(NodeId, Rect)> }
/// `selection.empty`, `selection.mixed_pages` or `selection.locked` when no command can run.
pub fn participants(doc: &Document, selection: &[NodeId], text: &dyn TextExtents)
    -> Result<Participants, EngineError>;

/// FR-8; `selection.no_artboard` for one mover without anchors outside every artboard.
pub fn reference(doc: &Document, participants: &Participants, text: &dyn TextExtents)
    -> Result<Rect, EngineError>;
/// FR-7, FR-9, FR-16: the page-space translation of each mover that moves.
pub fn align(participants: &Participants, reference: Rect, alignment: Alignment) -> Vec<(NodeId, Vec2)>;
/// FR-11 – FR-14, FR-16; `selection.too_few` with fewer than three participants.
pub fn distribute(participants: &Participants, axis: DistributeAxis)
    -> Result<Vec<(NodeId, Vec2)>, EngineError>;

/// FR-20: what the two commands would answer, without computing any movement.
pub fn availability(doc: &Document, selection: &[NodeId], text: &dyn TextExtents, read_only: bool)
    -> ArrangeState;
```

`CommandKind` gains `Align` and `Distribute`; `resolvers::LABELS` gains `command.align` and `command.distribute`.

In the web application:

```ts
// apps/web/src/commands/registry.ts
export interface CommandSpec {
  // …
  /** Why the command is disabled, localized; null when enabled or when there is nothing to say. */
  disabledReason?: (ctx: CommandContext) => string | null;
}

// apps/web/src/stores/ui.ts — the action announcements gain the eight of FR-26.
export type ArrangeActionKind =
  | "alignedLeft" | "alignedHorizontalCenter" | "alignedRight"
  | "alignedTop" | "alignedVerticalMiddle" | "alignedBottom"
  | "distributedHorizontal" | "distributedVertical";
```

**File-format impact:** none.

## 7. API or engine interfaces

All additions are additive: the protocol version does not change (SPEC-ENG-003 section 6).

| Interface | Kind | Description |
| --- | --- | --- |
| `Align { alignment }` | Command | FR-7 – FR-10. `alignment` is one of `left`, `horizontalCenter`, `right`, `top`, `verticalMiddle`, `bottom`. Acts on the selection; it takes no `ids`, as the transform commands of SPEC-EDT-002 take none. Resolves to one `SetProps` op per moved node, one transaction, one history step labeled `command.align` `{count}`. A command that moves nothing succeeds without a history step. The selection is unchanged. |
| `Distribute { axis }` | Command | FR-11 – FR-14. `axis` is `horizontal` or `vertical`. Otherwise as `Align`; labeled `command.distribute` `{count}`. |
| `SelectionState.arrange` | View-model field | FR-20: `{ align?: string, distribute?: string }`, each an error code or absent. Sent with the `Selection` view model whenever it changes |
| `CommandKind::Align`, `CommandKind::Distribute` | Command registry | The two resolvers, registered by `arrange::register` |
| `session::arrange` | Rust API | Section 6 |
| `EngineClient` selection store | Client | Its initial state gains `arrange` with `selection.empty` for both commands |
| `arrange.alignLeft` … `arrange.distributeVertical` | Registry commands | The table of section 3 |
| `CommandSpec.disabledReason` | Web registry | FR-25; optional, used by the eight commands |
| `IconButton` | `@chromavel/ui` component | Extended: an optional `unavailableReason`. With it the button stays focusable, has `aria-disabled`, takes the reason as its accessible description and in its tooltip under its label, and its press handler is not called; `onUnavailablePress` is called instead |
| `AlignmentBar` | `apps/web/src/features/arrange` component | FR-24, FR-25, FR-28 |

Both commands fail in a read-only session with `session.read_only` and without a document with `session.no_document`, as every registered command does.

Error codes introduced:

| Code | Severity | When |
| --- | --- | --- |
| `selection.no_artboard` | Info | `Align` with one mover, no anchor, and no artboard containing the mover |
| `selection.too_few` | Info | `Distribute` with fewer than three participants |
| `selection.mixed_pages` | Warning | `Align` or `Distribute` with participants on more than one page |

Existing codes the commands use: `selection.empty` (nothing selected; info), `selection.locked` (no mover; warning), `session.read_only`, `session.no_document`. Each has a catalog message; the three new ones are "Select two or more layers, or a layer on an artboard, to align.", "Select three or more layers to distribute them." and "Layers on different pages cannot be aligned or distributed."

## 8. UI requirements

The visual system is [apps/web/DESIGN.md](../../../apps/web/DESIGN.md); this section says what the controls are and how they behave.

- **Place.** The alignment bar is the first thing in the right panel under its heading "Properties", above the sections of SPEC-EDT-006, separated from them by a divider. It does not scroll away with the sections. It is in the panel's region, so F6 reaches it with the panel, and it is hidden with the panel.
- **The bar.** A toolbar (the base `Toolbar`) named "Align and distribute": `Tab` enters it once, the arrow keys move between its buttons, `Home` and `End` go to its ends. Eight icon buttons in the order of the table of section 3, with a separator between the six align buttons and the two distribute buttons. When the panel is too narrow for one row, the distribute buttons wrap to a second row.
- **Buttons.** Each is the base `IconButton` with Lucide's alignment icon for its command, re-exported from `packages/ui/src/icons.ts`. Its accessible name is the command's title ("Align left"); its tooltip is the title and the shortcut ("Align left (Alt+A)"; "⌥A" on Apple platforms, formatted by `formatShortcut`). `Enter` or `Space` runs it; focus stays on it (FR-28).
- **Unavailable.** FR-25. The button is drawn in the disabled style of the design system and keeps its place in the arrow-key order. Its tooltip adds the reason under the title; assistive technology reads the name, "dimmed" or "unavailable" as the platform says it, and the reason as the description. The reasons are the catalog messages of the codes (`selection.empty` does not occur, as the bar is absent then): "Select two or more layers, or a layer on an artboard, to align."; "Select three or more layers to distribute them."; "Locked or hidden layers cannot be moved or resized."; "This design is open for viewing only."; "Layers on different pages cannot be aligned or distributed."
- **Menu.** Arrange › "Align and distribute" (FR-23), a submenu of the base `Menu`. Disabled entries are disabled as every menu entry is; the menu gives no reason.
- **Shortcuts.** The table of section 3. They follow the convention of design tools: `A`, `D`, `W` and `S` are left, right, top and bottom as they lie on the keyboard, `H` and `V` are the horizontal and vertical centers, and `Shift` turns `H` and `V` into distribution. They use `Alt` without `Mod`, so they are the same on every platform, and they are matched by the physical key, because `Alt` with a letter types another character on Apple platforms. `Alt`+`D` (the address bar) and, in Firefox, `Alt`+`H`, `Alt`+`V` and `Alt`+`S` (the browser's menus) are also browser shortcuts on Linux and Windows; the editor prevents the browser's action when it handles the key, and the browser's own action remains while focus is in a text field, where the editor does not handle it. They do not collide with the registry's other shortcuts: `Shift`+`H` and `Shift`+`V` (flip) and `H` and `V` (tools) differ in their modifiers, which are matched exactly.
- **Announcements.** FR-26, through the `ui` store's action announcement and the canvas's polite live region. An unavailable button that is pressed announces its reason there (FR-25). A rejected command is a toast, announced as toasts are (FR-27).
- **States.** No document, the engine starting or failed, an empty selection: no bar, and the commands are disabled. Read-only: the bar is shown with every button unavailable and the read-only reason.
- **Localization.** TR-11. "Left" and "right" are sides of the page, not of the text direction: in a right-to-left interface the bar's layout mirrors with the panel, but the commands, their names and their icons keep their meaning, and the icons are not mirrored.
- **Touch and pen.** The buttons are pressed like any button. Tablets are not a supported device yet ([KL-15](../../tasks/known-limitations.md)).

## 9. Edge cases

| Case | Expected behavior |
| --- | --- |
| Empty selection, or no document | The bar is absent and the commands are disabled; `Align` and `Distribute` answer `selection.empty` or `session.no_document` |
| Read-only session | Every command unavailable with the read-only reason; the engine answers `session.read_only` |
| One node on an artboard | Aligned to the artboard's bounds (FR-8); distribute is unavailable (`selection.too_few`) |
| One node inside a group inside an artboard | Aligned to the artboard, not to the group |
| One top-level node outside every artboard, or one artboard | Align is unavailable with `selection.no_artboard`; the button says why |
| One movable node and one locked node, neither on an artboard | The movable node is aligned to the locked one (FR-8) |
| Two nodes selected | Align runs; distribute is unavailable (`selection.too_few`) |
| Nodes already aligned, or already evenly spaced | The command succeeds, no history step is added, the document is unchanged, and the result is announced (FR-16, FR-26) |
| A rotated node | Takes part with the bounds of its rotated box; only its position changes, so its nearest corner or edge point meets the line (FR-1, FR-9) |
| A flipped node, a node in a rotated or scaled group | As any node: aligned by its bounds on the page; the translation is converted to its parent's space |
| Nodes in different parents, or on different artboards | Aligned in page space; each stays in its parent and its artboard, also when it then lies outside the artboard's rectangle |
| A group | Moves as a unit; its children keep their transforms (FR-6) |
| An artboard among several selected nodes | A mover like the others; it moves with its content |
| A node and its ancestor | Cannot both be selected (SPEC-EDT-002 FR-2) |
| A locked node, or a node inside a locked node, in the selection | An anchor: it is the reference and does not move (FR-3, FR-8) |
| Several locked nodes | The reference is the union of their bounds |
| Every selected node locked | `selection.locked`; unavailable with "Locked or hidden layers cannot be moved or resized." |
| A hidden node, or a node inside a hidden node, in the selection | Ignored (FR-4); with only such nodes selected, `selection.locked` |
| An empty group or a node of unknown kind in the selection | Ignored: it has no box |
| A line (no height), a node without extent along the axis | Takes part with an extent of 0 along that axis |
| Text whose font is still loading | Takes part with the extents the engine has; when the font arrives the text is laid out again and may no longer be aligned, as its box changed |
| A text being edited on the canvas | The shortcuts type into the text (FR-21). From the menu or the bar the command applies to the node: the open typing burst is committed first (FR-19), the node moves, and editing continues with the caret where it was, since nothing of [SPEC-TYP-002](../typography/text-editing.md) FR-9 has happened |
| A pointer gesture or a scrub in progress when a command arrives | The interaction is committed first as its own history step; the command is a second step (FR-19) |
| Distribute: three nodes of different widths | The outer two stay; the middle one is placed so that both gaps are equal |
| Distribute: the nodes overlap and do not fit between the outer two | Their centers are spaced equally between the outer two's centers (FR-13) |
| Distribute: nodes with the same center along the axis | Ordered by document order; the result does not depend on the order of selection |
| Distribute: a locked node in the middle | It stays; the movers on each side of it are spaced equally between it and the outer node of that side (FR-12) |
| Distribute: only the first and last nodes are movable, the rest locked | Succeeds and changes nothing: the first and last are fixed (FR-12) |
| Participants on more than one page | `selection.mixed_pages` (FR-5) |
| 1,000 or 5,000 nodes selected | One command, one transaction, one history step; TR-1 for 1,000 |
| The selection changes between the press and the engine's answer | The engine acts on the selection it has; if the command no longer applies it is rejected with a toast (FR-27) |
| A remote transaction arrives before the command | The command is resolved against the document as it then is. Its transaction is one `SetProps` per moved node, each naming its node by ID, like any local transaction; a later remote change to one of those nodes follows SPEC-COL-001, and the alignment is not applied again |
| A remote transaction deletes a selected node | It leaves the selection (existing filtering) and the availability is reported again |
| Undo after a command, then the command again | The same result and one new history step |
| A transform that is not finite, a parent transform that cannot be inverted, a corrupt tree | No panic: the node is ignored or left where it is (TR-7) |
| A keyboard layout other than QWERTY | The shortcuts are the keys in the positions of `A`, `D`, `W`, `S`, `H` and `V` on a QWERTY keyboard, as with the registry's other shortcuts matched by `code`; menus and tooltips show the QWERTY letters |
| A shortcut pressed with focus in a field of the properties panel | Not handled by the editor (FR-21) |
| The properties panel is closed | The bar is hidden with it; the menu and the shortcuts work |

## 10. Testing scenarios

Engine tests are in `crates/chromavel-engine/src/session/arrange/tests.rs` unless stated otherwise. Component tests run with a mock engine client, as SPEC-EDT-005's and SPEC-EDT-006's do. End-to-end tests run against the real engine in Chromium, Firefox and WebKit on Linux, in `apps/web/e2e/alignment.spec.ts`.

| ID | Level | Scenario | Covers |
| --- | --- | --- | --- |
| T-1 | Unit (Rust) | Bounds and participants: the bounds of an upright, a rotated (30°, 45°, 90°) and a flipped shape, a line, a text, a group and an artboard equal the corners of `node_box`; movers, anchors (locked, inside a locked group) and ignored nodes (hidden, inside a hidden group, an empty group, an unknown kind) are classified as FR-2 – FR-4; participants on two pages give `selection.mixed_pages` | FR-1 – FR-5 |
| T-2 | Unit (Rust) | Each of the six alignments on three upright shapes of different sizes in one parent: the exact resulting positions; the reference is the union of their bounds; the other axis, the sizes and every other property are unchanged | FR-7 – FR-9 |
| T-3 | Unit (Rust) | Rotated and flipped nodes: after each alignment the aligned line of each mover's bounds is the reference's within 1e-9, and its rotation, size and flips are unchanged | FR-1, FR-7, FR-9; criterion 1 |
| T-4 | Unit (Rust) | Nested and mixed parents: a node in a rotated, scaled group, a node on an artboard, a node on another artboard and a node on the page are aligned in page space, each still in its parent; a selected group moves by its own transform and its children's transforms are unchanged; an artboard among the movers moves with its content; only the movers have ops | FR-6, FR-9; criterion 1 |
| T-5 | Unit (Rust) | A single node: on an artboard, each alignment against the artboard's bounds; inside a group on an artboard; outside every artboard and a single artboard give `selection.no_artboard` | FR-8 |
| T-6 | Unit (Rust) | Anchors: one locked node is the reference and is unchanged; several locked nodes, their union; a node inside a locked group; one mover and one anchor outside every artboard; only anchors, and only hidden nodes, give `selection.locked`; a hidden node changes no result | FR-3, FR-4, FR-8, FR-10 |
| T-7 | Unit (Rust) | Distribution, horizontally and vertically: three and five nodes of different extents have equal gaps and the outer two are unchanged; rotated nodes; nodes in different parents; equal centers ordered by document order, and the result is the same for every order of selection; a locked node in the middle splits the runs; a run that does not fit has centers at equal steps; only fixed nodes changes nothing; two participants give `selection.too_few`; no mover gives `selection.locked` | FR-11 – FR-14 |
| T-8 | Session | Each command is one history step with its label and count; undo restores the document exactly and redo applies it again; the selection is unchanged; a command on its own result records no step; each error code of section 7, in the order of FR-20; read-only and no document; an active tool interaction and an active client interaction are committed first and are their own step; a command sent while a text is edited moves the node and keeps the editing session and the caret. The wire format of `Align`, `Distribute` and `SelectionState.arrange`, and an unknown alignment rejected, in `protocol/tests.rs`; the generated TypeScript is current | FR-15, FR-16, FR-18, FR-19, TR-6, TR-7; criterion 2 |
| T-9 | Session | Availability: `SelectionState.arrange` for each row of section 9 that names a code, in a read-only session, and for a selection where both commands run; a new `Selection` patch when it changes (a node is locked, a third node is selected, a node is moved onto an artboard) and none when it does not | FR-20 |
| T-10 | Property (Rust) | On random documents (nested groups, rotations, scales, flips, artboards, locked and hidden nodes), random selections and each alignment: when the command succeeds, every mover's aligned line is the reference's within 1e-6 and no other node changed; the same command again records no history step and leaves the document identical; undo restores the document exactly; the command fails with exactly the code `availability` reports, and succeeds when it reports none; nothing panics. 256 cases | FR-7 – FR-10, FR-16, FR-20, TR-4, TR-7; "aligning twice equals aligning once" |
| T-11 | Property (Rust) | The same for `Distribute` on both axes: in each run that fits, the gaps are equal within 1e-6; in each run that does not, the steps between centers are; fixed nodes are unchanged; the order by center is the same after the command; the command again records no step; undo restores exactly | FR-11 – FR-14, FR-16, TR-4 |
| T-12 | Determinism | The shared command script gains `Align` and `Distribute` steps on rotated nodes in different parents: the same view models natively and in WebAssembly (`tests/script.json`, replayed by `tests/script.rs` and `chromavel-wasm`) | FR-17, TR-5 |
| T-13 | Performance (Rust, release) | In `tests/input_perf.rs`, run by `just test-rust`: `Align` and `Distribute` on 1,000 selected shapes, mean time per dispatched command with its view-model update, at most 8 ms; the view-model update for 1,000 selected shapes with and without the availability differs by at most 0.5 ms | TR-1, TR-2 |
| T-14 | Unit (web) | The commands: the engine command each sends; enabled and `disabledReason` from `arrange`, the document and the engine's status; the six align commands share a state and the two distribute commands another; each shortcut matches by `code` with `Alt`, also when `key` is the character an Apple keyboard types, and does not match with `Mod` or without `Alt`; no two registry commands share a shortcut; suspended in text fields; the Arrange submenu's content and order; the announcement of each after the engine's answer, and none after a rejection; every title, announcement and error message exists in the catalog | FR-21 – FR-23, FR-26, FR-27, TR-11 |
| T-15 | Component (ui) | `IconButton` with `unavailableReason`: it is focusable, has the role button, `aria-disabled` and the reason as its description; the tooltip shows the label and the reason on hover and on focus; a click, `Enter` and `Space` call `onUnavailablePress` and not `onPress`; without the reason it behaves as before; axe | FR-25, TR-10 |
| T-16 | Component | `AlignmentBar`: eight buttons in order with their names and tooltips, the separator, the toolbar's role and name, one tab stop and arrow-key movement; a press sends the command once and focus stays on the button; each availability code makes its buttons unavailable with the code's message, and a press then sends nothing and announces the reason; absent with an empty selection and without a document; read-only; 60 `Selection` patches that change only values do not render it (render count), and a patch that changes `arrange` does | FR-24, FR-25, FR-28, TR-8, TR-9 |
| T-17 | End-to-end | Three rectangles of different sizes, one of them rotated, on the artboard: each of the six align buttons, then both distribute buttons; after each, `GetNodeProps` gives the positions of section 3, the canvas capture changed, and one undo restores the first capture. The same from the Arrange submenu. A single rectangle centered on the artboard with two presses. A rectangle dragged off the artboard: the align buttons are unavailable and show their reason. A rectangle locked from the layers panel and selected with two others: it does not move and the others meet its edge | FR-7, FR-8, FR-12, FR-15, FR-23 – FR-25; criteria 1 – 3 |
| T-18 | End-to-end | Shortcuts: each of the eight, with focus on the canvas, runs its command (the positions change as in T-17) and the browser does nothing of its own: focus is still on the canvas and no browser interface took the key. With focus in a number field of the properties panel, and while a text is edited on the canvas, the positions do not change | FR-21; section 8 |
| T-19 | End-to-end (keyboard only) and accessibility | Without a pointer: select two rectangles, reach the bar with F6 and `Tab`, move along it with the arrow keys, align with `Enter`, and read "Aligned left" from the live region; with one node off the artboard, focus an unavailable button and read its description. axe in light and dark on the editor with the bar available and unavailable (Chromium; Firefox as TD-28 allows); names, roles and descriptions of the toolbar and its buttons; increased contrast and forced colors; the pseudo-locale test of SPEC-EDT-010 with the bar shown and a tooltip open | FR-24 – FR-26, TR-10, TR-11, US-7; criterion 3 |
| T-20 | End-to-end (performance) | 1,000 rectangles made by a script and selected: "Align left" and "Distribute horizontal spacing" sent from the page, the time from dispatch to the answer over 20 runs (each undone), and the long tasks during them, as TR-1; Chromium | TR-1 |

## 11. Acceptance criteria

- [x] Results match this specification for rotated and grouped nodes: a rotated node is aligned by the bounds of its rotated box and keeps its rotation and size; a group moves as a unit; nodes in different parents are aligned in page space (T-3, T-4, T-7, T-10, T-11, T-17).
- [x] One command is one undo step, whatever the number of nodes it moves; undo restores them exactly; a command that has nothing to move adds no step (T-8, T-10, T-17).
- [x] Controls are disabled with an explanation when the selection is insufficient: in the bar each unavailable button gives its reason in its tooltip and to assistive technology, and the menu entries and shortcuts are disabled (T-9, T-14 – T-17, T-19).
- [x] A single node is aligned to its artboard, and a locked node is the reference for the others and does not move (T-5, T-6, T-17).
- [x] Distribution leaves the outer nodes in place and makes the gaps equal (T-7, T-11, T-17).
- [x] Aligning twice equals aligning once, and distributing twice equals distributing once (T-10, T-11).
- [ ] Aligning 1,000 nodes stays within one frame: TR-1's native bound holds, and the browser time is held on a developer machine (T-13, T-20). *Not yet: the native bound holds (under 1 ms for 999 shapes, T-13); in Chromium `Align` answers in 17 – 28 ms at the median, as `MoveBy` does, against 16 ms, and `Distribute` in 4 – 6 ms, with no task over 50 ms (T-20). Recorded as TD-48, for T-0216.*
- [ ] Every command runs from its shortcut in Chromium, Firefox and WebKit, from the Arrange menu and from the bar, by keyboard alone, and is announced (T-14, T-18, T-19). *Verified in Chromium and Firefox; WebKit cannot be launched on the development machine (Playwright's system libraries are missing) and runs again with CI (T-0215).*
- [x] The interface contains no alignment logic: the availability and its reasons come from the `Selection` view model (T-9, T-16; TR-8 checked by reading `features/arrange` and `commands/arrange-commands.ts`).

## 12. Dependencies

| Kind | Item |
| --- | --- |
| Requires | [SPEC-EDT-002](selection-and-transform.md) (the box, `transformable`, `Plan::ops`, the selection rules; M3.4), [SPEC-ENG-003](../engine/engine-bridge.md) (command registry, view models; M2.3), [SPEC-ENG-002](../engine/operations-and-history.md) (transactions, history, interaction semantics), [SPEC-EDT-005](layers-panel.md) (locking and hiding, selecting locked nodes from the panel, the action announcement, the Arrange menu; M3.7), [SPEC-EDT-006](properties-panel.md) (the right panel, the `Selection` view model's members; M3.8), [SPEC-EDT-010](application-shell.md) (command registry, menus, catalog, base components; M1.5) |
| Requires (decisions) | None open |
| Third-party libraries | None new: `react-aria-components` (`Toolbar`, `Button`, `Tooltip`, `Separator`) and `lucide-react` (the alignment icons), both already in `packages/ui` |
| Enables | Snapping and smart guides (M3.13) reuse `arrange::bounds`; the context menus of M3.10 list the eight commands from the registry; J1 |

## 13. Implementation checklist

Tasks in the [backlog](../../tasks/backlog.md): this specification is T-0221; T-0078 is split into T-0222 (steps 1 – 3, the engine), T-0223 (steps 4 – 6, the interface) and T-0224 (steps 7 – 8, the browser tests and closing).

- [x] 1. The wire types `Alignment`, `DistributeAxis` and `ArrangeState`, the commands `Align` and `Distribute`, `SelectionState.arrange`, the three error codes, `CommandKind::Align` and `CommandKind::Distribute`, the generated types and the client store's initial state; `session::arrange` with `bounds` and `participants` (T-1; the wire format of T-8).
- [x] 2. `Align`: `reference`, `align`, the resolver through `Plan::ops` with the tolerance and the label (T-2 – T-6, T-8, T-10).
- [x] 3. `Distribute`: `distribute` and its resolver (T-7, T-11); `availability` in the view-model builder and in both resolvers (T-9); the shared script's steps and the performance tests (T-12, T-13); SPEC-ENG-003's tables and [rust-engine-architecture.md](../../architecture/rust-engine-architecture.md#view-models) updated for what was built.
- [x] 4. `CommandSpec.disabledReason`; the eight commands in `commands/arrange-commands.ts` with their shortcuts; the Arrange submenu; the announcement kinds; the catalog messages (T-14).
- [x] 5. `IconButton`'s unavailable state in `packages/ui`, shown in `/dev/components` (T-15).
- [x] 6. `features/arrange/AlignmentBar`, mounted in the right panel (T-16).
- [x] 7. `apps/web/e2e/alignment.spec.ts`: alignment and distribution end to end, the shortcuts in three browsers, keyboard-only operation and accessibility, the browser timing (T-17 – T-20).
- [x] 8. Verify the acceptance criteria; update this specification's status, the milestone, the feature inventory, the limitations (KL-08's note on these shortcuts, KL-37 – KL-39), `CLAUDE.md` and the command table (`just test-e2e` gains `alignment.spec.ts`; `just test-rust` gains T-13).

## Open questions

All are resolved; none blocks implementation.

| # | Question | Needed by | Resolution |
| --- | --- | --- | --- |
| 1 | Which bounds are aligned: the node's box, or its visual bounds with the stroke? The phase file says "visual bounds of rotated nodes". | Step 1 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): the axis-aligned page bounds of the box of SPEC-EDT-002 FR-22, without the stroke. It is the box of the selection overlay and of the panel's X, Y, W and H, so aligned nodes show equal values there. The phase file's wording is read as the rotated node's extent on the page and is corrected in this change. Recorded as KL-38 |
| 2 | Do locked nodes contribute to the reference together with the movers, or are they the reference? | Step 2 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): with at least one anchor, the anchors alone are the reference (FR-8). A union of anchors and movers changes when the movers move, so aligning centers twice would move them twice, against the milestone's own property test. All anchors: `selection.locked` |
| 3 | What is a single node aligned to, and what happens outside an artboard? | Step 2 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): to the artboard that contains it, through any groups (the milestone's scope); outside every artboard, and for an artboard itself, the command is unavailable with `selection.no_artboard`. Aligning to the parent group or to the page's content is not offered |
| 4 | Are hidden nodes in the selection anchors? | Step 1 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): no; they are ignored (FR-4). Aligning to something that is not drawn would look like an error. They cannot move either, as SPEC-EDT-002 FR-33 has it |
| 5 | Distribution: which nodes stay, in which order are the others placed, and what does a locked node in the middle do? | Step 3 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): ordered by center, then document order; the first and the last stay, as in every design tool; every anchor stays, and the movers of each run between two fixed nodes are spaced equally (FR-12). Leaving locked nodes out would let movers be placed on top of them |
| 6 | Distribution: what if the nodes do not fit between the outer two? | Step 3 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): centers at equal steps (FR-13). Equal negative gaps can reverse the order of nodes of very different sizes, after which a second press gives another result; equal steps between centers keep the order, are the same as equal overlaps for nodes of one size, and keep the command idempotent |
| 7 | Are results rounded to whole units, and what counts as "already aligned"? | Step 2 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): no rounding (FR-17); a translation of at most 1e-6 page units is not applied (FR-16, TR-3). The tolerance is far below a device pixel at any zoom and above the rounding error of `f64` at the coordinates TR-4 names |
| 8 | Where is it decided whether a command applies: in the interface from the `LayerTree` rows, or in the engine? | Step 3 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): in the engine, reported as error codes in `SelectionState.arrange` by the function the resolvers use (FR-20). The rules need boxes, ancestors and artboards, which are not the interface's to compute, and one function cannot disagree with itself |
| 9 | One command with a mode, or two; with `ids` or on the selection? | Step 1 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): two commands, `Align { alignment }` and `Distribute { axis }`, as the milestone's deliverables name them, on the selection only, as the transform commands of SPEC-EDT-002 are. `ids` can be added later without a version change |
| 10 | Where are the controls: a section of the properties panel, a bar in the panel, the header, or a floating toolbar? | Step 6 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): a toolbar at the top of the right panel, above the generated sections, as SPEC-EDT-006 section 12 foresaw. It is not a parameter set, so the panel stays free of code for particular sets. The floating toolbar of the visual design is not built in the MVP; the bar can move into it later, being generated from the registry |
| 11 | Which shortcuts, and do they survive the browsers? | Step 4 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): `Alt` with `A`, `D`, `W`, `S`, `H`, `V`, and `Alt`+`Shift` with `H`, `V`, matched by `code`. None is used by the registry today (checked against `commands/app-commands.ts` and `commands/layer-commands.ts`). `Mod`+`Alt` was not taken: with `H` it hides other applications on macOS, and Ctrl+Alt is AltGr on Windows. Browsers use `Alt`+`D` and Firefox `Alt`+`H`, `V`, `S`; pages may prevent these, which T-18 verifies in Chromium, Firefox and WebKit on Linux. macOS and Windows are not verified, for want of devices; this is added to [KL-08](../../tasks/known-limitations.md#kl-08--shortcuts-reserved-by-the-browser) by step 8 with what T-18 finds |
| 12 | How does a disabled control explain itself, when a disabled button takes no focus and shows no tooltip? | Step 5 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): the bar's unavailable buttons stay focusable with `aria-disabled`, the reason as description and tooltip, and a press that only announces the reason (FR-25). Menu entries are plainly disabled. If React Aria's `Button` cannot carry `aria-disabled` while focusable, `IconButton` builds this state on React Aria's hooks; T-15 decides |
| 13 | What is announced when the command had nothing to move? | Step 4 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): the same announcement ("Aligned left"), which describes the state. The command's answer does not say whether it changed anything, and no field is added for it |
| 14 | What does "within one frame" mean as a number? | Step 3 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): 8 ms on average for the whole command natively in release, 16 ms at the median in Chromium on a developer machine (TR-1). For comparison, a drag step of 20 among 1,000 nodes takes 0.10 ms and the panel's values for 1,000 shapes 0.23 ms |
| 15 | Do artboards take part? | Step 1 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): yes, as movers among several selected nodes, moving with their content, since `Plan::ops` already moves them so. A single artboard has nothing to be aligned to |

## Change log

| Date | Change |
| --- | --- |
| 2026-12-19 | Implemented (T-0224): steps 7 – 8; `alignment.spec.ts` (T-17 – T-20) passes in Chromium and Firefox, and the pseudo-locale test covers the bar with a tooltip; the bar and the properties panel stacked in the right panel so that the sections no longer cover the bar; seven acceptance criteria verified, the browser time (TD-48) and WebKit (until CI returns, T-0215) not |
| 2026-12-19 | Steps 4 – 6 done (T-0223): the eight commands, the Align submenu, `IconButton`'s unavailable state, `Home` and `End` in the base `Toolbar`, and the alignment bar; T-14 – T-16 pass |
| 2026-12-19 | Steps 1 – 3 done (T-0222): the engine's commands, availability, shared-script steps and performance tests; T-1 – T-13 pass |
| 2026-12-19 | Created; written and approved under the maintainer's standing instruction of 2026-12-16 (T-0221): `Align { alignment }` and `Distribute { axis }` as registered commands resolving to `SetProps` through `Plan::ops`; bounds from the box of SPEC-EDT-002 FR-22; movers, anchors and ignored nodes; the reference (anchors, else the movers, else the containing artboard); distribution by equal gaps in runs between fixed nodes, by centers when a run does not fit; a 1e-6 tolerance and no history step when nothing moves; availability as error codes in `SelectionState.arrange`; codes `selection.no_artboard`, `selection.too_few` and `selection.mixed_pages`; eight registry commands with `Alt` shortcuts, the Arrange submenu and the alignment bar at the top of the right panel with unavailable buttons that give their reason; 8 ms for 1,000 nodes; KL-37 – KL-39 recorded; open questions 1 – 15 resolved; checklist mapped to T-0222 – T-0224 |
| 2026-12-20 | Amended by SPEC-EDT-011 (T-0259): `Align` and `Distribute` no longer pass their move through a snapping hook (its FR-38), and snapping takes its bounds from `arrange::bounds`, as section 5 foresaw |
