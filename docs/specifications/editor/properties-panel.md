# SPEC-EDT-006 — Properties Panel

| | |
| --- | --- |
| **Status** | Implemented |
| **Milestone** | [M3.8](../../roadmap/phase-03-editor.md#m38--properties-panel) |
| **Features** | LY-08, LY-09, VG-07, TY-05 |
| **Priority** | P0 |
| **Owner crates and packages** | `chromavel-engine` (`session::params`: the parameter sets, `SetParam`, the selection's values; `session::creation`: last-used styles), `packages/engine-client` (generated types, the selection store's new fields), `packages/ui` (`NumberField`, `ColorField`), `apps/web/src/features/properties` (the panel), `apps/web/src/editor` (panel resizing), `apps/web/src/stores` (preferences) |
| **Last updated** | 2026-12-19 |

## 1. Feature overview

The properties panel shows the properties of the selection in the editor's right panel and lets the user change them with numbers and colors: position, size and rotation; opacity; fill and stroke; the parameters of rectangles, polygons and stars; and the style of text. With several nodes selected it shows the values they share and marks the others as mixed; a value entered into a mixed field applies to every selected node.

The panel holds no document state and no property logic. The engine reports which *parameter sets* apply to the selection, the values the selected nodes share and the ones that differ, in the `Selection` view model of [SPEC-ENG-003](../engine/engine-bridge.md); each set describes its parameters in a schema, and the panel generates its sections from those schemas. Every edit is one engine command, `SetParam`, previewed live inside an interaction while a field is scrubbed, so that one edit is one undo step. A parameter set registered later (the adjustments of M4.1 and M4.2) appears in the panel without panel code.

This specification also covers two things that were waiting for the panel: resizing the two editor panels and remembering their layout ([T-0105](../../tasks/backlog.md), from [SPEC-EDT-010](application-shell.md) section 1), and the last-used style of each creation tool ([T-0205](../../tasks/backlog.md), from [SPEC-EDT-004](creation-tools.md) open question 1).

Out of scope: gradients, several fills or strokes per node, stroke alignment, dashes and the miter limit (M5.1); the eyedropper (M8.7); document swatches (M9.6); blend modes (M4.4, when a second mode exists); corner radii edited one corner at a time ([KL-33](../../tasks/known-limitations.md#kl-33--the-properties-panel-sets-all-four-corner-radii-together)); a toggle that locks the aspect ratio (the project format has no such flag; images keep their proportions, FR-12); line height, letter spacing and styles for part of a text (M5.5); a preview of each font in the family list; the properties of the document, of a page, or of nothing selected; the floating contextual toolbar above the canvas that the visual design names (no MVP milestone builds it); the adjustments section (M4.1, which registers its parameter sets on what this specification builds); Undo and Redo menu items ([T-0146](../../tasks/backlog.md)).

## 2. User stories

- **US-1:** As a user, I select an element and see its position, size, rotation, opacity and style as numbers and colors.
- **US-2:** As a user, I type a value, or a small calculation such as `120+16` or `300/2`, to place and size an element exactly.
- **US-3:** As a user, I drag on a field's label or press the arrow keys to change a value and watch the canvas follow, and one undo takes the whole change back.
- **US-4:** As a user, I pick a color with a picker or as a hex code, and find the colors I used recently.
- **US-5:** As a user, I select several elements, see which values they share, and give all of them the same value at once.
- **US-6:** As a user, I set the font family, size, weight, italic, color and alignment of a text, and am told when its font is missing.
- **US-7:** As a user, the next shape or text I draw looks like the one I last styled.
- **US-8:** As a user, I make the panels wider or narrower, and the editor remembers it.
- **US-9:** As a keyboard-only or screen-reader user, I reach every field, hear its name and value, change it and hear when an entry was not accepted.
- **US-10:** As a contributor, I register a parameter set in the engine and its section appears in the panel.

## 3. Functional requirements

A *parameter set* (a *set*) is a named group of parameters registered in the engine, with a schema (section 6). A *parameter* is one value of a set, such as the stroke width. Set and parameter IDs are namespaced strings; the built-in ones start with `chromavel.props.`, which this specification leaves out: `stroke.width` is `chromavel.props.stroke.width`. The *targets* of an edit are the selected nodes that the parameter's set applies to. `Mod` is Cmd on Apple platforms and Ctrl elsewhere. Commands in `code font` are engine commands of SPEC-ENG-003 section 7 or of section 7 below.

### What the panel shows

| ID | Requirement |
| --- | --- |
| FR-1 | The panel must show one section for each entry of `SelectionState.schemas`, in that order, generated from that set's schema: a heading with the set's name and one control for each parameter, of the kind its schema declares (FR-16). It must show what the view model and the schemas report and nothing else: no section, control, value, range or choice of its own. A set whose schema the panel does not have is skipped. |
| FR-2 | A control must show the parameter's value from `SelectionState.common`. A parameter listed in `SelectionState.mixed` must be shown as mixed (FR-22). A parameter in neither has no value for this selection (the fill color of a shape without a fill): its control is shown disabled and empty. |
| FR-3 | Displayed values are always the engine's. A control shows a local draft only while the user is typing in it or while its interaction is open (FR-18, FR-19); when the edit ends it shows the value the engine reports, whatever was typed. |
| FR-4 | With an empty selection, or without a document, the panel must show its localized empty state instead of sections. |
| FR-5 | In a read-only session the panel must show the sections and values with every control disabled. |

### The engine's side

| ID | Requirement |
| --- | --- |
| FR-6 | The engine must keep a registry of parameter sets. Each set declares its schema, the nodes it applies to, how a parameter is read from a node, and the ops that give a node a value. The session registers the built-in sets of section 6 at its start, in display order. |
| FR-7 | `SelectionState.schemas` must list the IDs of the sets that apply to every selected node, in registration order; it is empty for an empty selection. A set that applies to only some of the selected nodes is not listed. |
| FR-8 | For each parameter of a listed set the engine must read the value of every selected node. Numbers are rounded to the parameter's `precision` first. When every node that has a value has the same one, it is in `common`; when they differ, the parameter's ID is in `mixed`; when no node has a value, it is in neither. A node can itself report a parameter as mixed (a rectangle whose four corner radii differ), which makes the parameter mixed even when it is the only node selected. |
| FR-9 | The `Selection` view model must be sent again whenever one of these values changes, whatever changed it: a panel edit, a canvas gesture and each of its previews, a command, undo, redo or a remote transaction. |
| FR-10 | **Position.** `layout.x` and `layout.y` are the position of the top left corner of the node's box ([SPEC-EDT-002](selection-and-transform.md) FR-22) in the coordinate space of the artboard that contains the node: the offset from the artboard's top left corner, along the artboard's axes. For an artboard, and for a node outside every artboard, they are page coordinates. |
| FR-11 | **Size and rotation.** `layout.width` and `layout.height` are the size of the node's box; `layout.rotation` is the box's rotation in degrees in page space, in (−180, 180], as the transform readout reports it (SPEC-EDT-002 FR-31). |
| FR-12 | **Writing layout.** Setting a layout parameter must change each target as `SetTransform` would change that node alone (SPEC-EDT-002 FR-30), through the same gesture function as the pointer: the position moves the box; a width or height scales the box along that axis from its top left corner; a rotation turns it about its center. Each target takes the value itself: two selected nodes given `x` = 40 both have their corner at 40. An image node resized along one axis is scaled by the same factor along the other (SPEC-EDT-002 FR-25). A box without extent along an axis (the height of a line) is not changed along it. Only transformable targets change (SPEC-EDT-002 FR-33); with none, the command fails with `selection.locked`. |
| FR-13 | **Writing style.** Setting any other parameter must change that one member of each target and leave the rest of the node as it is: a stroke width set on shapes with different stroke colors keeps each color; a font size set on texts in different families keeps each family. |
| FR-14 | **On and off.** `fill.enabled` and `stroke.enabled` set to off remove the fill or stroke; set to on they give a node that has none the default one of its creation tool (FR-33, else [SPEC-EDT-004](creation-tools.md) FR-16; an artboard, white; a stroke where the defaults have none, solid black, 1 unit, butt caps, miter joins). Setting another parameter of a fill or stroke on a node that has none first gives it that default. The model keeps no paint for a fill or stroke that is off ([KL-34](../../tasks/known-limitations.md#kl-34--turning-a-fill-or-stroke-off-forgets-its-color)). |
| FR-15 | **Fonts.** `SelectionState.choices` must give, for `text.family`, the families `ListFonts` reports (registered and bundled, in name order; [SPEC-TYP-001](../typography/text-foundation.md) section 8), and for `text.weight`, the multiples of 100 from 100 to 900 that a face of every target's family covers, where a family that is neither registered nor bundled counts as the default family. When a target's family is neither registered nor bundled, `SelectionState.notes` must carry for `text.family` the label `font.substituted` with the name of the family the text is drawn in. |

### Controls

| ID | Requirement |
| --- | --- |
| FR-16 | The panel must offer one control per parameter kind: `number`, a number field (FR-17 – FR-21), with a slider beside it when the schema asks for one; `toggle`, a switch; `color`, a color field (FR-23 – FR-26); `choice`, a select with the schema's choices, or those of `SelectionState.choices` when it has an entry for the parameter. A set's schema may name one toggle as the set's switch: it is drawn in the section's heading. Consecutive sets of one group form one section, with the resets, the compare button and the changed indicators of [SPEC-IMG-001](../image-processing/adjustment-pipeline.md) section 8. |
| FR-17 | **Number field: typing.** The field shows the value formatted for the locale with at most `precision` decimals and the parameter's unit. `Enter`, or focus leaving the field, commits what was typed: it is evaluated as an expression (FR-20), clamped to the schema's `min` and `max`, rounded to `precision`, and, if it differs from the value shown before, sent as one `SetParam`. `Escape` discards the draft. `Enter` keeps focus in the field with its text selected. |
| FR-18 | **Number field: stepping.** `ArrowUp` and `ArrowDown` change the value by the schema's `step`; with `Shift`, by ten steps; with `Alt`, by a tenth of a step (not below the precision). `PageUp` and `PageDown` are ten steps. The first step opens an interaction and each step replaces its preview; the interaction is committed when 500 ms pass without a step, when focus leaves the field, or on `Enter`, so that a run of steps is one undo step. A step first commits a typed draft. |
| FR-19 | **Number field: scrubbing.** Dragging horizontally on the field's label changes the value by one step for each CSS px, by ten with `Shift` and by a tenth with `Alt`, within `min` and `max`. The drag opens an interaction once the pointer has moved 3 CSS px, replaces its preview at most once per animation frame, and commits it on release: one undo step. `Escape` during the drag, or a cancelled pointer, cancels the interaction and restores the value. The label shows the horizontal resize cursor. A slider's drag behaves the same way, and a run of its key steps is one interaction ([SPEC-IMG-001](../image-processing/adjustment-pipeline.md) section 8). |
| FR-20 | **Arithmetic.** A number field must accept an expression of numbers, `+`, `-`, `*`, `/`, parentheses and a leading sign, with the locale's decimal separator or a period, optionally followed by the parameter's unit, and commit its result. Nothing else is evaluated: no names, no functions. |
| FR-21 | **Invalid input.** Text that is not such an expression, or whose result is not finite (a division by zero), must change nothing: the field returns to the value it showed before, shows a message under itself that is tied to the field for assistive technology, and the editor's polite live region says that the entry was not accepted and names the field. The message goes away with the next edit of the field or after 5 seconds. A value outside `min` and `max` is not invalid: it is clamped. |
| FR-22 | **Mixed.** A mixed number field shows the localized word "Mixed" as its placeholder and is empty; a mixed color field shows a divided swatch and the same word; a mixed toggle is in its indeterminate state; a mixed select shows the word. Typing a value into a mixed field, picking a color, pressing the toggle or choosing an option gives every target that value. A mixed number field cannot be stepped or scrubbed, since it has no value to start from ([KL-35](../../tasks/known-limitations.md#kl-35--mixed-values-cannot-be-stepped-or-scrubbed)). |
| FR-23 | **Color field.** The field shows a swatch of the color, drawn over a checkerboard where it is transparent, and the color as a hex code (`#RRGGBB`, or `#RRGGBBAA` when it is not opaque) in a text field. Typing a hex code of 3, 4, 6 or 8 digits, with or without `#`, and committing it as FR-17 sets the color; anything else is invalid input (FR-21). |
| FR-24 | **Color picker.** Pressing the swatch opens a popover with: an area for saturation and brightness, a hue slider, an opacity slider when the schema allows transparency, the hex field, and the recent colors (FR-26). Dragging in the area or on a slider is one interaction, previewed live and committed on release; from the keyboard the arrow keys step and each run of steps is one interaction, as FR-18. `Escape` during a drag cancels it; otherwise it closes the popover and returns focus to the swatch. |
| FR-25 | Colors are sRGB with straight alpha, as the document stores them ([SPEC-ENG-001](../engine/document-model.md)); the hex code is the 8-bit rounding of the stored components. A color the user did not change is never rewritten by opening the picker. |
| FR-26 | **Recent colors.** Each color committed through a color field joins the recent colors: the twelve most recent distinct colors (by 8-bit components), newest first. They are shown as swatches in every picker, each named by its hex code; pressing one sets the color as one edit. They are a preference: kept across sessions on this device (FR-39), not part of the document. |
| FR-27 | A choice or a toggle changed by the user is one `SetParam`. |
| FR-28 | **Rejected edits.** When the engine rejects an edit, nothing changes, the control shows the engine's value, and the error is reported as every rejected command's is (a toast with the localized `error.<code>` message). An interaction that the engine ended (another command committed it, a remote change cancelled it) ends the control's edit without a message. |
| FR-29 | **Text being edited.** A text parameter set while its text is being edited on the canvas must apply to the whole node and keep the editing session, with the caret where it was ([SPEC-TYP-002](../typography/text-editing.md) FR-27); so must each preview of a scrub. Pressing a panel control does not end text editing. |
| FR-30 | Panel edits must not change the selection, the viewport or the active tool. |

### While the canvas changes

| ID | Requirement |
| --- | --- |
| FR-31 | When the selection or the list of sets changes, the panel must show the new state at once (TR-1). When only values change (a drag on the canvas, a nudge, another control's scrub), the panel must update at most once every 100 ms, always ending on the latest values, so that it follows a gesture without taking frames from it (TR-2). |
| FR-32 | The transform readout next to the pointer (SPEC-EDT-002 FR-31) stays as it is. The readout and the layout fields are computed from the same box in the engine, so that for a single selected node the readout's size and angle are the panel's; with several nodes the readout describes the selection box and the panel each node's own values. |

### Last-used styles

| ID | Requirement |
| --- | --- |
| FR-33 | When a `SetParam` of a style parameter (any parameter of the sets `fill`, `stroke`, `rectangle`, `polygon`, `star` and `text`) becomes a history step, the session must remember, for each creation tool that makes nodes like one of the targets (the rectangle, ellipse, line, polygon and star tools by geometry; the text tool), the style of the frontmost such target as it is after the command: for a shape its fill, its stroke and the parameters of its geometry; for a text its style and alignment. |
| FR-34 | A node made by a creation tool (drawn, placed by a click, or placed by `Enter`) must take the style remembered for that tool in place of the fixed defaults of SPEC-EDT-004 FR-16 and FR-19; everything else about creation is unchanged. |
| FR-35 | Remembered styles are editor state of the session: not document state, not undoable, kept when the document is replaced, gone when the page is reloaded ([KL-36](../../tasks/known-limitations.md#kl-36--the-last-used-style-is-forgotten-when-the-page-reloads)). Styles changed in any other way (undo, a canvas gesture, a remote change) are not remembered. |

### Panel resizing and layout

| ID | Requirement |
| --- | --- |
| FR-36 | Each docked editor panel must have a resize handle along its edge toward the canvas. Dragging it changes the panel's width live; the canvas takes the rest of the row and keeps its view as on any resize of its host ([SPEC-EDT-001](viewport-navigation.md)). |
| FR-37 | Widths are limited to 224 – 480 CSS px for the left panel and 240 – 480 CSS px for the right panel, and a panel never leaves the canvas narrower than 320 CSS px: a stored width that no longer fits is shown smaller and kept. Until the user resizes a panel it has the width of SPEC-EDT-010. A double-click on the handle, or `Enter` with focus on it, returns the panel to that width. |
| FR-38 | The handle must be operable from the keyboard: it is a focusable separator named for its panel, with its width as its value; the arrow keys change the width by 16 CSS px (the key that points toward the canvas widens), `Home` and `End` go to the limits. |
| FR-39 | The editor must remember, on this device and across sessions, the width of each panel, whether each panel is open, and the recent colors (FR-26). They are applied before the editor's first paint, so that the layout does not shift. Stored data that cannot be read is ignored. |
| FR-40 | While panels overlay the canvas (a middle row under 800 CSS px, SPEC-EDT-010 FR-11) they are not resizable and have that requirement's widths; the stored widths are kept for when they dock again. |

## 4. Technical requirements

| ID | Requirement |
| --- | --- |
| TR-1 | From a selection change (a click on the canvas or on a layer row) to the panel showing the new selection's sections and values: at most 50 ms at the 95th percentile in Chromium, on a document of 100 nodes ([NFR-04](../../product/non-functional-requirements.md#interaction)). Held on a developer machine; on CI as the shared runners allow, recorded as debt if only reported (as TD-44 and TD-47). The reference document waits for T-0091. |
| TR-2 | During a canvas drag of one node with the panel open, the panel's components render at most 12 times per second, the mean frame time stays at or under 17.5 ms and no main-thread task exceeds 50 ms ([NFR-01](../../product/non-functional-requirements.md#interaction), [NFR-06](../../product/non-functional-requirements.md#interaction)); measured as SPEC-EDT-005 TR-1 is. |
| TR-3 | Computing `schemas`, `common`, `mixed`, `choices` and `notes` for 1,000 selected shapes adds at most 1 ms to a view-model update (release build, natively), and the drag time of SPEC-EDT-002 T-28 stays within its bound. One pass over the selected nodes; no text layout beyond the extents the selection's bounds already use. |
| TR-4 | A value change renders only the controls whose value changed; a control does not render because another parameter changed. |
| TR-5 | The panel never writes the view-model stores and keeps no copy of a value ([frontend-architecture.md](../../architecture/frontend-architecture.md#state), rules 1 and 3). Its only local values are a control's draft and open interaction, the open picker, and focus. |
| TR-6 | The panel has no code for a particular set or parameter: no set or parameter ID appears in `features/properties` or `packages/ui` outside tests. What a section contains, the kind, range, step, precision and unit of each control, its choices and its notes all come from the schemas and the view model. Parsing what the user typed (expressions, hex codes) and formatting for the locale are input handling, not property logic, and live in `packages/ui`. |
| TR-7 | The protocol changes are additive (section 7): `PROTOCOL_VERSION` does not change, and `just gen-types-check` passes with the regenerated types committed. The op set, the document model and the file format do not change: `SetParam` resolves to the existing `SetProps` ops. |
| TR-8 | `SetParam`, `GetParamSchemas` and the values they carry are bridge messages, hence untrusted: an unknown ID, a value of the wrong type, a number that is not finite or is out of range return an error and never panic. |
| TR-9 | The same `SetParam` on the same document gives the same ops natively and in WebAssembly; the shared command script gains steps for it (SPEC-ENG-003 T-2, T-3). |
| TR-10 | Accessibility: WCAG 2.2 AA for the panel, the picker and the resize handles ([NFR-50](../../product/non-functional-requirements.md#accessibility)); every control reachable and operable without a pointer, including everything scrubbing does, and no keyboard trap (NFR-51); every control has a visible label and an accessible name that contains it; targets at least 24 × 24 CSS px (NFR-54); mixed, disabled, invalid and focused states are distinguishable in both themes, with increased contrast and under forced colors, and do not rely on color alone. |
| TR-11 | Every user-visible string and accessible name comes from the message catalog (SPEC-EDT-010 FR-24): `properties.section.<set>`, `properties.param.<parameter>` (visible label) with an optional `.name` (accessible name), `properties.choice.<parameter>.<value>`, for the built-in IDs without their prefix. Font family names are data and are shown as the engine reports them. A set, parameter or choice without a catalog message shows its ID or value. Engine notes are labels (codes with parameters) formatted by the catalog. |
| TR-12 | The panel stays inside its region's error boundary (SPEC-EDT-010 FR-28). |
| TR-13 | The editor route stays within [NFR-11](../../product/non-functional-requirements.md#loading-and-size) (`just size-check`); the color picker's code loads with the editor, not on first use, so that opening it is immediate. |

## 5. Architecture considerations

- **The UI holds no document state and no property logic** ([frontend-architecture.md](../../architecture/frontend-architecture.md#responsibilities)). What the panel needs that the bridge did not offer is added to the bridge, as that document asks: the selection's values (planned since M2.3 as `SelectionState.common`, `mixed` and `schemas`), the schemas, and one command.
- **Why a new command.** `SetProps` applies one `PropPatch` to every target, and a patch replaces whole members: the fill, the stroke (paint, width, cap and join together), the text style (family, weight, italic, size and color together), the geometry, the transform. Setting the stroke width of two shapes with different stroke colors, or the size of two texts in different families, cannot be one patch, and building one patch per node would put the model's structure, and for layout the geometry, into TypeScript. `SetParam` names one parameter and one value; the engine reads each target and resolves to the same `SetProps` ops as before, one per node, in one transaction. The phase file's deliverable "`SetProps` usage with interaction coalescing" is met at the op level; `SetProps` and `UpdateInteraction` stay for callers that have a whole patch.
- **Interactions.** A scrub is `BeginInteraction`, a `SetParam` with `interaction` for each preview, and `CommitInteraction` or `CancelInteraction`, on the interaction semantics of [SPEC-ENG-002](../engine/operations-and-history.md#interaction-semantics): each preview is resolved against the state at begin and replaces the previous one, so absolute values never accumulate. This is the draft-and-interaction pattern of [frontend-architecture.md](../../architecture/frontend-architecture.md#state), rule 3.
- **Parameter sets are a registry** ([rust-engine-architecture.md](../../architecture/rust-engine-architecture.md#registries), [ADR-015](../../architecture/technical-decisions.md#adr-015-three-tier-extension-model)): `session::params` holds `ParamRegistry` and the `ParamSet` trait; the built-in sets register at session start. `ParamSchema` is the schema type that [image-processing.md](../../architecture/image-processing.md) and [SPEC-IMG-001](../image-processing/adjustment-pipeline.md) expect from the properties panel: M4.1 extends it (groups) and registers one set per adjustment, and the panel shows them unchanged. No central `match` over sets exists in the engine or the UI.
- **Layout goes through the transform code.** The layout parameters read `transform::node_box` and write through `Plan::ops`, the one gesture function of SPEC-EDT-002, so the panel, the handles, the nudges and `SetTransform` cannot disagree. Position relative to the artboard is a change of coordinates done in the engine.
- **Open question 2 of SPEC-ENG-003** ("Should `SelectionState.common` be computed for all properties eagerly?") is resolved here: eagerly, for every parameter of the sets that apply, in the pass that already walks the selection for its bounds (TR-3). Computing only the visible sections would need the panel to tell the engine what is on screen, a second protocol for a cost that is not there. The panel, not the engine, limits how often it renders (FR-31).
- **Where the values travel.** They stay in the `Selection` view model, as planned: its consumers select narrowly (`ids` for the layers panel and the announcer), so that more frequent patches cost them a comparison. The schemas are static for a session and are fetched once with `GetParamSchemas`; only what depends on the selection (values, font choices, notes) is in the view model.
- **Feature folder.** `apps/web/src/features/properties/`: the panel, the section and control components, the hook that throttles the selection's values, the hook that runs an edit (draft, interaction, commit), and their tests. The base controls (`NumberField` with expressions, stepping and scrubbing; `ColorField` with its picker) are in `packages/ui`, on React Aria Components' `NumberField`, `ColorField`, `ColorArea`, `ColorSlider`, `ColorSwatch` and `ColorSwatchPicker`: no new dependency.
- **Preferences.** Panel widths, open panels and recent colors are small and must be known before first paint, as the theme is. They go in one preferences store kept in `localStorage`, which extends the exception SPEC-EDT-010 made for the theme (its open question 2); [frontend-architecture.md](../../architecture/frontend-architecture.md#state) is updated in this change. IndexedDB remains the place for preferences that outgrow it (shortcut overrides, v0.3).
- **Last-used styles are engine state**, since the tools that use them live in the engine ([ADR-017](../../architecture/technical-decisions.md#adr-017-tools-and-interaction-logic-live-in-the-engine)): `session::creation` gains the remembered styles, which the creation tools read in place of the fixed defaults.
- **Decisions forced:** none that needs an ADR. No crate boundary, document type, op or file format changes; the protocol gains additive members, as every milestone since M3.1 has added them.

## 6. Data structures

No document-model type changes. New wire types in `chromavel-engine` (`protocol/params.rs`), generated to TypeScript as the other protocol types are:

```rust
/// The schema of one parameter set: a section of the properties panel.
#[serde(rename_all = "camelCase")]
pub struct ParamSchema {
    pub id: String,                // "chromavel.props.stroke"
    pub params: Vec<ParamSpec>,    // in display order
    pub switch: Option<String>,    // the toggle drawn in the heading (FR-16), by parameter ID
}

pub struct ParamSpec {
    pub id: String,                // "chromavel.props.stroke.width"
    pub kind: ParamKind,
    pub wide: bool,                // takes the whole row instead of half of it
}

#[serde(tag = "type", rename_all = "camelCase")]
pub enum ParamKind {
    Number { min: f64, max: f64, step: f64, precision: u8, unit: ParamUnit, slider: bool },
    Toggle,
    Color { alpha: bool },
    /// Empty `choices`: they depend on the selection and come in `SelectionState.choices`.
    Choice { choices: Vec<ParamValue> },
}

pub enum ParamUnit { None, Length, Degrees, Percent }   // "none" | "length" | "degrees" | "percent"

/// A parameter's value: a JSON number, boolean, string, or four numbers (sRGB and straight alpha, 0 – 1).
#[serde(untagged)]
pub enum ParamValue { Number(f64), Bool(bool), Text(String), Color([f32; 4]) }
```

`SelectionState` gains five members (the first three as SPEC-ENG-003 section 6 planned them, now exact):

```rust
#[serde(rename_all = "camelCase")]
pub struct SelectionState {
    pub ids: Vec<NodeId>,
    pub bounds: Option<ViewRect>,
    /// FR-7: IDs of the sets that apply to every selected node, in display order.
    pub schemas: Vec<String>,
    /// FR-8: parameter ID → the value every selected node that has one shares.
    pub common: BTreeMap<String, ParamValue>,
    /// FR-8: parameters whose values differ, in ID order.
    pub mixed: Vec<String>,
    /// FR-15: parameter ID → its choices for this selection.
    pub choices: BTreeMap<String, Vec<ParamValue>>,
    /// FR-15: parameter ID → a note shown with its control.
    pub notes: BTreeMap<String, Label>,
}
```

In the engine (`session/params.rs`), not on the wire:

```rust
pub trait ParamSet {
    fn schema(&self) -> ParamSchema;
    /// Whether the set applies to the node.
    fn applies(&self, cx: &ParamContext<'_>, id: NodeId) -> bool;
    /// The node's value, rounded by the caller.
    fn read(&self, cx: &ParamContext<'_>, id: NodeId, param: &str) -> ParamRead;
    /// The ops that give the node the value; an error for a value the schema does not allow.
    fn write(&self, cx: &ParamContext<'_>, id: NodeId, param: &str, value: &ParamValue)
        -> Result<Vec<Op>, EngineError>;
    /// FR-15; the default is none.
    fn choices(&self, cx: &ParamContext<'_>, ids: &[NodeId], param: &str) -> Option<Vec<ParamValue>>;
    fn note(&self, cx: &ParamContext<'_>, ids: &[NodeId], param: &str) -> Option<Label>;
}

/// FR-8: no value in the node's state, its value, or values that differ within the node.
pub enum ParamRead { None, Value(ParamValue), Mixed }

/// What a set reads from: the document, text extents, the font registry, the creation styles.
pub struct ParamContext<'a> { /* … */ }

pub struct ParamRegistry { /* sets in registration order; `register` fails with `param.duplicate` */ }
```

**The built-in sets**, in registration order. Lengths are in document units.

| Set | Applies to | Parameter | Kind | Reads and writes |
| --- | --- | --- | --- | --- |
| `layout` | Nodes with a box (`transform::node_box`): artboards, shapes, images, texts, groups with content | `layout.x`, `layout.y` | Number, length, ±1e9, step 1, precision 2 | FR-10, FR-12 |
| | | `layout.width`, `layout.height` | Number, length, 1 – 1e9, step 1, precision 2 | FR-11, FR-12 |
| | | `layout.rotation` | Number, degrees, −360 – 360, step 1, precision 2 | FR-11, FR-12; any value is stored as its equivalent in (−180, 180] |
| `appearance` | Every node | `appearance.opacity` | Number, percent, 0 – 100, step 1, precision 0, slider, wide | `Node::opacity` × 100 |
| `rectangle` | Shapes with `ShapeGeometry::Rectangle` | `rectangle.cornerRadius` | Number, length, 0 – 1e9, step 1, precision 2 | Reads the radius when the four are equal, else `ParamRead::Mixed`; writes all four |
| `polygon` | Shapes with `ShapeGeometry::Polygon` | `polygon.sides` | Number, 3 – 64, step 1, precision 0 | `sides` |
| `star` | Shapes with `ShapeGeometry::Star` | `star.points` | Number, 3 – 64, step 1, precision 0 | `points` |
| | | `star.innerRatio` | Number, percent, 5 – 95, step 1, precision 1 | `inner_ratio` × 100 |
| `text` | Text nodes | `text.family` | Choice, from the selection (FR-15), wide | `TextStyle::family` |
| | | `text.weight` | Choice, from the selection (FR-15) | `TextStyle::weight` |
| | | `text.size` | Number, length, 1 – 2000, step 1, precision 2 | `TextStyle::size` |
| | | `text.italic` | Toggle | `TextStyle::italic` |
| | | `text.align` | Choice: `start`, `center`, `end`, `justify` | `TextData::align` |
| | | `text.color` | Color with alpha, wide | `TextStyle::fill` (solid) |
| `fill` (switch: `fill.enabled`) | Shapes other than lines; artboards (their background) | `fill.enabled` | Toggle | FR-14 |
| | | `fill.color` | Color with alpha, wide | The solid paint's color; no value when there is no fill |
| `stroke` (switch: `stroke.enabled`) | Shapes | `stroke.enabled` | Toggle | FR-14 |
| | | `stroke.color` | Color with alpha, wide | `Stroke::paint`; no value when there is no stroke, as for the three below |
| | | `stroke.width` | Number, length, 0 – 1000, step 1, precision 2 | `Stroke::width` |
| | | `stroke.cap` | Choice: `butt`, `round`, `square` | `Stroke::cap` |
| | | `stroke.join` | Choice: `miter`, `round`, `bevel` | `Stroke::join` |

In the web application:

```ts
// apps/web/src/stores/preferences.ts — persisted in localStorage under "chromavel.preferences" (FR-39).
export interface Preferences {
  version: 1;
  panels: Record<PanelSide, { open: boolean; width: number | null }>;  // null: the default width
  recentColors: string[];                                              // "#rrggbbaa", newest first, at most 12
}

// apps/web/src/features/properties — an edit in progress (FR-17 – FR-19, FR-24).
type Edit =
  | { phase: "idle" }
  | { phase: "typing"; draft: string }
  | { phase: "interaction"; interaction: number; draft: ParamValue };
```

The `ui` store's `panels` moves to the preferences store, and its `ActionKind` gains `invalidValue`, whose announcement names the field (FR-21).

**File-format impact:** none.

## 7. API or engine interfaces

All additions are additive: the protocol version does not change (SPEC-ENG-003 section 6).

| Interface | Kind | Description |
| --- | --- | --- |
| `SetParam { ids?, param, value, interaction? }` | Command | Gives every target the value `value` of the parameter `param`. The targets are the nodes of `ids` (default: the selection, with the usual rule for a node and its ancestor) that the parameter's set applies to, for layout parameters the transformable ones. Resolves to `SetProps` ops, one transaction. Without `interaction`: one history step, labeled `command.set_props` `{count}`, or as `SetTransform` labels a move, resize or rotation for layout parameters. With `interaction`: replaces the preview of that client interaction, as `UpdateInteraction` does, and records nothing until `CommitInteraction`. A command that changes nothing succeeds without a history step. The selection is unchanged. |
| `GetParamSchemas` | Query | `{ type: "ParamSchemas", schemas: ParamSchema[] }`: the schema of every registered set, in registration order. Static for a session. |
| `SelectionState.schemas`, `common`, `mixed`, `choices`, `notes` | View-model fields | Section 6; empty for an empty selection |
| `ParamSet`, `ParamRegistry`, `Session::register_param_set` | Rust API | Section 6; registration before the first document, as tools |
| `CommandKind::SetParam` | Command registry | The resolver of `SetParam` without `interaction`; the session handles the preview |
| `session::creation::Styles` | Rust (editor state) | FR-33 – FR-35 |
| `EngineClient` selection store | Client | Its initial state gains the five members, empty |
| `NumberField` | `@chromavel/ui` component | Extended: expressions, clamping, the stepping modifiers, scrubbing by its label, the mixed state, the invalid message; callbacks for commit, and for the start, change and end of a continuous edit |
| `evaluateExpression(text, locale)` | `@chromavel/ui` function | FR-20: the number, or `null` |
| `ColorField` | `@chromavel/ui` component | FR-23 – FR-26: swatch, hex field and picker popover; the same callbacks; recent colors passed in |
| `Switch` | `@chromavel/ui` component | A toggle with an indeterminate state, on React Aria Components' `CheckboxField`, drawn as a switch: ARIA's `switch` role has no mixed state, so it is a checkbox to assistive technology |
| `ResizeHandle` | `apps/web/src/editor` component | FR-36 – FR-38 |
| `view.resetPanels` "Reset panel sizes" | Registry command, View menu | Both panels back to their default widths |

`SetParam` in a read-only session fails with `session.read_only`, as `SetProps` does; with `interaction` naming an interaction that is not the client's active one, with `session.no_interaction`.

Error codes introduced:

| Code | When |
| --- | --- |
| `param.unknown` | `SetParam` names a parameter no registered set has |
| `param.invalid` | The value is of another type than the parameter's kind, is not finite, is outside the schema's range, or is not one of its choices (for `text.family`: an empty string) |
| `param.not_applicable` | The parameter's set applies to none of the targets |
| `param.duplicate` | A set is registered with an ID, or a parameter ID, that is already registered (Rust API) |

Existing codes a user can meet through the panel: `selection.locked` (layout of locked or hidden nodes), `session.read_only`, `session.nothing_selected`, `op.node_not_found`, each with its catalog message. `font.substituted` is a label code for notes, not an error.

## 8. UI requirements

The visual system is [apps/web/DESIGN.md](../../../apps/web/DESIGN.md); this section says what the panel contains and how it behaves.

- **Place.** The right panel of SPEC-EDT-010 (FR-9, FR-11), under its heading "Properties", toggled by the header's button and "Properties panel" in the View menu. The sections fill the panel below the heading and scroll vertically.
- **Sections.** Each is a group named by its heading (level 3), with its controls in a grid of two columns; a control marked wide takes a row. The sections follow one another with a divider. A set's switch sits at the end of its heading and is named "Fill" or "Stroke" like the section; with the switch off, the section's other controls are disabled (they have no value, FR-2).
- **Labels.** Every control has a visible label from the catalog, short where the place is narrow ("X", "Y", "W", "H"), and an accessible name that begins with it and says more ("X position", "Width"). Units are shown in the field ("°", "%"); lengths show no unit.
- **Number fields.** A text field with its label before it; the label is the scrub handle, shown by its cursor alone, and is not a tab stop (stepping is the keyboard's scrub). The field is a spin button to assistive technology with its value, minimum and maximum. The field's stepper buttons are not shown in the panel. Focus selects the field's text.
- **Sliders.** Opacity has a slider and a number field for the same parameter; both show the engine's value.
- **Color fields.** A swatch button named "Fill color, #D9D9D9" (the parameter's name and the hex code, or "mixed"), the hex field, and the popover of FR-24, a dialog named for the parameter. In the popover: the area (named "Saturation and brightness", operable with the arrow keys in two dimensions), the hue and opacity sliders, the hex field, and a list named "Recent colors", absent while there are none.
- **Selects.** The base `Select`; the font family list shows the family names in the interface font; a family that is not in the choices (a missing font) is shown as the current value with the note below it.
- **Notes.** A note (FR-15) is shown under its control with a warning icon and text ("Missing font. Shown in Inter."), tied to the control as its description.
- **Mixed.** FR-22. The word "Mixed" is in the catalog and is announced as the control's value.
- **Invalid input.** FR-21: the message under the field ("Enter a number or a calculation such as 120+16." or "Enter a hex color such as #D9D9D9."), the field marked invalid while it shows, and the announcement "X position: not accepted".
- **Keyboard.** `Tab` moves through the controls in reading order. In a number field: FR-17, FR-18. `Mod`+`Z` in a field with a draft is the field's own undo; without a draft it is the editor's, when T-0146 adds it. Tool shortcuts and the other registry shortcuts with `suspendInTextFields` do not run while a field has focus. F6 reaches the panel as a region.
- **Resize handles.** A 1 px line that widens to a 4 px accent bar on hover, focus and drag, with a pointer target 8 CSS px wide and 24 high at least; the column resize cursor; names "Resize Layers panel" and "Resize Properties panel". They follow their panel in the tab order.
- **Menus.** View gains "Reset panel sizes" after the two panel toggles.
- **States.** Empty (FR-4): the panel's muted sentence "Select a layer to see its properties." under the heading. Read-only (FR-5). Engine starting or failed: the empty state.
- **Announcements.** A successful edit announces nothing: the control's own value is the feedback. Invalid input is announced (FR-21). Rejected commands are toasts, which are announced as toasts are.
- **Localization.** TR-11. Numbers are parsed and formatted for the locale; hex codes are not localized. Layout uses logical properties; in a right-to-left interface the grid mirrors, scrubbing toward the end of the line still increases, and the resize handles' arrow keys swap.
- **Touch and pen.** Fields are typed into; scrubbing works with a pen and by touch on the label. Tablets are not a supported device yet ([KL-15](../../tasks/known-limitations.md)).

## 9. Edge cases

| Case | Expected behavior |
| --- | --- |
| Nothing selected, or no document | Empty state (FR-4) |
| A rectangle and a text selected | Sections `layout` and `appearance` only (FR-7) |
| A rectangle and an ellipse | `layout`, `appearance`, `fill`, `stroke`; no `rectangle` |
| A line | `layout` (height 0, not editable in effect, FR-12), `appearance`, `stroke`; no `fill` |
| An artboard | `layout` in page coordinates, `appearance`, `fill` (its background) |
| An empty group, a node of an unknown kind | `appearance` only: they have no box |
| A node inside a rotated group inside an artboard | Position of its box's top left corner in the artboard's coordinates; rotation in page space (FR-10, FR-11) |
| A rotated node | `x` and `y` are its box's own top left corner, which is not the corner of its bounds on the page |
| A node dragged from one artboard into another on the canvas | Its position is reported in the artboard that contains it after the change |
| 1,000 nodes selected | One pass (TR-3); a typed value is one `SetParam` and one history step |
| Two shapes with the same fill color, one of them with its fill off | `fill.enabled` mixed; `fill.color` is the common color of the one that has a fill (FR-8) |
| A color picked while `fill.enabled` is mixed | Every target gets a fill of that color (FR-14) |
| Corner radius larger than half the shorter side | Stored as typed; the shape is drawn with the radius it can have ([SPEC-VEC-001](../vector/basic-shapes.md)) |
| A rectangle whose four radii differ (a loaded file) | Shown as mixed; a typed value sets all four ([KL-33](../../tasks/known-limitations.md#kl-33--the-properties-panel-sets-all-four-corner-radii-together)) |
| Width or height typed as 0 or a negative number | Clamped to 1 (FR-17) |
| Rotation typed as 270 | Stored and shown as −90 |
| `10/0`, `abc`, an empty field committed | Invalid (FR-21); an empty field that was mixed stays mixed without a message |
| `1,5` in a locale whose decimal separator is a comma; `1.5` in the same locale | Both 1.5 (FR-20) |
| The same value committed again | Nothing is sent; no history step |
| A typed value that rounds to the value shown | Nothing is sent |
| Width typed for a selection of two images | Each image takes that width and keeps its proportions (FR-12) |
| Width typed for a text node | As a side handle does: the wrap width (SPEC-EDT-002 FR-24); the field then shows the engine's value |
| Height typed for a single text node | The engine applies what the transform code does for it; the field shows the resulting value, which may be the old one |
| Layout field edited with every target locked or hidden | The engine answers `selection.locked`: toast, value restored (FR-28) |
| Fill edited on a locked node selected from the layers panel | Applied: locking protects against the pointer and the transform commands, not against style commands (SPEC-EDT-005 FR-35) |
| Scrub in progress when a remote transaction arrives | The preview is applied again over the new state, or the interaction is cancelled when it no longer applies ([SPEC-COL-001](../collaboration/collaboration-readiness.md) FR-12); a cancelled one ends the scrub silently (FR-28) |
| Scrub in progress when a shortcut runs a command, or the canvas is pressed | The engine commits the interaction first (SPEC-ENG-002 rule 5); the control's next preview fails with `session.no_interaction` and the scrub ends, showing the engine's value |
| The selection changes during a scrub (a remote delete of a target) | The previews keep targeting the selection as it is; with no target left the engine answers `param.not_applicable` and the scrub ends |
| The panel is closed, or the selection changes, while a field has a draft | The draft is discarded; an open interaction is committed |
| Focus leaves a field by pressing the canvas | The draft is committed first (blur), then the canvas takes the press |
| Text style changed while that text is being edited | FR-29 |
| A text in a family that is neither registered nor bundled | The family field shows that family's name with the note of FR-15; choosing a family from the list replaces it; weights are those of the default family |
| Italic set on a text whose family has no italic face | Stored; the text is drawn upright, as SPEC-TYP-001 FR-9 has it; the toggle shows the stored value |
| A weight stored in a file that the family does not have (350) | Shown as the current value, which is not among the choices; choosing one replaces it |
| A bundled family chosen whose file is not loaded yet | The engine asks the host for it and the text is laid out again when it arrives (SPEC-TYP-001); the panel shows the stored family at once |
| A schema ID in `schemas` that `GetParamSchemas` did not return | That section is skipped (FR-1) |
| A parameter kind the panel does not know (a later engine) | That control is skipped; the rest of the section is shown |
| A hex code of 3 or 4 digits | Expanded (`#abc` is `#aabbcc`) |
| Opacity slider dragged to 0 on a color | The color keeps its hue in the picker while it is open; the document stores what the engine reports |
| Twelve recent colors and a thirteenth committed | The oldest leaves; a color already in the list moves to the front |
| `localStorage` unavailable or holding invalid data | Defaults are used; nothing is remembered; no error is shown (FR-39) |
| A stored panel width on a window too narrow for it | Shown at the width that leaves the canvas 320 CSS px; the stored width is kept (FR-37) |
| Window resized across 800 px of middle row while a handle is dragged | The drag ends; the panels overlay (FR-40) |
| Read-only session | FR-5; `SetParam` would fail with `session.read_only` |
| Last-used style: a fill turned off, then a rectangle drawn | The new rectangle has no fill (FR-33, FR-34) and is still selected and outlined |
| Last-used style: a line's stroke changed, then a rectangle drawn | The rectangle has its own tool's style: styles are per tool |
| `NewDocument` or `LoadDocument` | The panel shows the empty state; remembered styles and preferences stay |

## 10. Testing scenarios

Component tests run with a mock engine client, as SPEC-EDT-005's do: its view-model stores are filled by the test and its `dispatch` and `query` are recorded. End-to-end tests run against the real engine in Chromium, Firefox and WebKit, in `apps/web/e2e/properties.spec.ts`.

| ID | Level | Scenario | Covers |
| --- | --- | --- | --- |
| T-1 | Unit (Rust) | The registry: the built-in sets in order with the schemas of section 6; unique IDs and `param.duplicate`; the wire format of `ParamSchema`, `ParamValue`, the new `SelectionState` members, `SetParam` and `GetParamSchemas`; the generated TypeScript is current | FR-6, TR-7 |
| T-2 | Session | `schemas` for an empty selection, for each node kind and geometry, and for mixed selections (the table's first rows of section 9), in registration order | FR-7 |
| T-3 | Session | `common` and `mixed`: equal values, differing values, values some nodes lack, rounding to the precision; a new `Selection` patch after `SetProps`, a tool drag's preview, undo, redo and `apply_remote`, and none when no value changed; `choices` for family and weight (a variable family, a single-weight family, two families, a missing family); `notes` for a missing family | FR-8, FR-9, FR-15 |
| T-4 | Session | Layout: position read and written for a node in an artboard, in a rotated group, on the page, and for an artboard; a rotated node; size and rotation equal to the readout's during a gesture; each target of a multi-selection takes the value itself; an image keeps its proportions; a text takes a wrap width; a line's height; locked targets are skipped and all locked fails with `selection.locked`; every write equals `SetTransform` on that node | FR-10 – FR-12, FR-32 |
| T-5 | Session | Every style parameter: the value is stored and no other member of the node changes, on targets that differed in the other members; fill and stroke on and off with the defaults; a member set on a node without a fill or stroke; the four radii; each error code of section 7; read-only; one history step that undo reverses exactly; a command that changes nothing records none | FR-13, FR-14, TR-8 |
| T-6 | Session | `SetParam` with `interaction`: 500 previews give one history step; cancel restores the state at begin; previews are resolved against the state at begin; another command commits it and the next preview fails with `session.no_interaction`; a text parameter previewed and set while its text is edited keeps the editing session and the caret | FR-18, FR-19, FR-29 |
| T-7 | Property (Rust) | On random documents, selections, parameters and allowed values: after `SetParam`, `common` holds the value (within the precision) and the parameter is not mixed; no node outside the targets changed; undo restores the document exactly; random values of any type and range never panic | FR-8, FR-12, FR-13, TR-8 |
| T-8 | Performance (Rust, release) | The view-model update with 1,000 selected shapes, with and without the values: the difference is at most 1 ms; SPEC-EDT-002 T-28 still holds. The shared script's `SetParam` steps give the same view models natively and in WebAssembly | TR-3, TR-9 |
| T-9 | Session (input script) | Last-used styles: a fill, a stroke and a corner radius set on a rectangle, then a rectangle drawn, placed by a click and placed by `Enter`: each has them, and an ellipse drawn after has its own defaults; a text style, then a text placed; a cancelled interaction is not remembered, and an edit that was recorded and then undone stays remembered; the styles survive `NewDocument` | FR-33 – FR-35 |
| T-10 | Unit (ui) | `evaluateExpression`: numbers, the four operators with precedence, parentheses, a leading sign, both decimal separators, a trailing unit; `null` for letters, an empty text, unbalanced parentheses and a division by zero | FR-20 |
| T-11 | Component (ui) | `NumberField`: commit by `Enter` and by blur, `Escape`; an expression; clamping and rounding; an unchanged value commits nothing; invalid text restores the value and shows the tied message, which leaves on the next edit; each stepping key and modifier with the start, change and end callbacks and the 500 ms burst (fake timers); a scrub by pointer with its threshold, modifiers, one change per frame, release and `Escape`; the mixed state (placeholder, typing commits, no stepping, no scrubbing); disabled; its role, name, value and limits | FR-17 – FR-22, TR-10 |
| T-12 | Component (ui) | `ColorField`: the swatch and hex code of a color, with and without alpha; hex codes of 3, 4, 6 and 8 digits; an invalid code; the popover's area and sliders by pointer and by keyboard with the start, change and end callbacks; `Escape` during a drag and without one; the mixed state; recent swatches shown and pressed; the popover's roles and names; `Switch` with its indeterminate state | FR-22 – FR-26, TR-10 |
| T-13 | Component | Sections from schemas: the built-in schemas and a made-up set with one control of each kind render with no code for them; the order of `schemas`; an unknown schema ID and an unknown kind are skipped; the switch in the heading; a parameter without a value is disabled; choices from the schema and from `choices`; a note under its control; the empty state; read-only | FR-1, FR-2, FR-4, FR-5, FR-16, TR-6, US-10 |
| T-14 | Component | Mixed values: each kind of control shows the mixed state for a parameter in `mixed`; a typed value, a picked color, a pressed toggle and a chosen option each send one `SetParam` without `ids`; the control then shows the store's value | FR-22, FR-27 |
| T-15 | Component | The edit protocol: a typed value sends one `SetParam`; a scrub sends `BeginInteraction`, `SetParam` with the interaction for each change, and `CommitInteraction`; `Escape` sends `CancelInteraction`; a stepping burst is one interaction; while an interaction is open the control shows its draft and other patches do not move it; after the edit it shows the store's value, also when that differs from what was typed; a rejected `SetParam` restores the value and raises the toast; `session.no_interaction` ends the scrub silently; invalid input sends nothing and announces; closing the panel commits an open interaction | FR-3, FR-17 – FR-19, FR-21, FR-28, TR-5 |
| T-16 | Component (performance) | 60 `Selection` patches in one second that change only `layout.x` render the panel's controls at most 12 times and end on the last value; a patch that changes `ids` or `schemas` renders at once; a patch that changes one parameter renders one control (render counts) | FR-31, TR-2, TR-4 |
| T-17 | Component | Preferences: widths, open panels and recent colors are written and read back by a new store; invalid, partial and oversized stored data fall back to defaults without an error; recent colors keep twelve, newest first, without duplicates. Resize handle: pointer drag, the arrow keys, `Home`, `End`, the limits, the canvas minimum, reset by double-click, `Enter` and the command, its role, name and value, and its absence while the panels overlay | FR-26, FR-36 – FR-40 |
| T-18 | End-to-end | A rectangle on the artboard: each of X, Y, W, H, rotation, opacity, fill color (hex), stroke on with width, cap and join, and corner radius is typed in; after each, the canvas capture changed, `GetNodeProps` holds the value (X and Y relative to the artboard) and one undo restores the capture. A typed calculation. An invalid entry leaves the document and the history unchanged and shows its message | FR-10 – FR-14, FR-17, FR-20, FR-21; criteria 1, 3 |
| T-19 | End-to-end | Scrubbing: a drag on the W label over 60 CSS px changes the canvas during the drag (a capture taken mid-drag differs from the first), and adds exactly one history step whose undo restores the first capture; the same for the opacity slider, for a drag in the color area, and for a run of `ArrowUp` presses; `Escape` mid-drag adds none | FR-18, FR-19, FR-24; criterion 1 |
| T-20 | End-to-end | Two rectangles with different fills and widths: the fields show "Mixed"; a hex code and a width typed in apply to both in one undo step each; a rectangle and a text show only position, size, rotation and opacity. A polygon's sides and a star's points and ratio | FR-7, FR-8, FR-22; criterion 2 |
| T-21 | End-to-end | Text: family (each bundled family is offered), size, weight (only the family's weights are offered), italic, color and alignment change the canvas capture and the node; a style change while the text is being edited keeps the caret and the next typed character lands where it was; a document loaded with an unknown family shows the note naming the family drawn | FR-15, FR-29, US-6 |
| T-22 | End-to-end (performance) | With the panel open, a 2-second pointer drag of a node: the X and Y fields change during the drag and end on the values `GetNodeProps` gives; frame times and long tasks as TR-2; the time from a canvas click to the panel showing the clicked node, over 30 clicks on a document of 100 nodes | FR-31, TR-1, TR-2 |
| T-23 | End-to-end (keyboard only) | Without a pointer: reach the panel with F6, move through the controls, type a value, step one, toggle a switch, choose from a select, open the picker, change the hue and close it, and resize the Properties panel with its handle | TR-10, FR-38, US-9 |
| T-24 | Accessibility | axe in light and dark on the editor with the panel filled for a shape and for a text, with the picker open, with an invalid message shown and with mixed values; names, roles, values and descriptions of the controls and handles; increased contrast and forced colors; the pseudo-locale test of SPEC-EDT-010 with the panel filled; every set, parameter and static choice that `GetParamSchemas` returns has a catalog message | TR-10, TR-11 |
| T-25 | End-to-end | Layout memory: a panel resized by its handle and the other closed are as they were after a reload, with no layout shift (the measure of SPEC-EDT-010 T-14); recent colors are offered after a reload. Last-used style: a fill and a stroke set in the panel, then a rectangle drawn with the tool has them | FR-34, FR-36, FR-39 |

## 11. Acceptance criteria

- [x] Editing any field updates the canvas live and commits one undo step: a scrub, a slider or picker drag and a run of key steps preview on the canvas while they last and are one step; a typed value applies when it is committed and is one step (T-6, T-15, T-18, T-19).
- [x] Mixed values are shown as mixed and can be overwritten for all selected nodes (T-3, T-14, T-20).
- [x] Invalid input reverts to the previous value with an accessible message (T-11, T-12, T-15, T-18, T-24).
- [x] The panel contains no property logic that is not derived from engine view models and schemas: a set registered in a test appears as a section without panel code, and no set or parameter ID occurs in the panel's sources (T-13; TR-6 checked by a search of `features/properties` and `packages/ui`).
- [x] Position is shown and set relative to the containing artboard, and the layout fields agree with the transform readout (T-4, T-18).
- [x] Text controls offer only registered and bundled families and the weights the family has, and a missing font is indicated with the family that is drawn (T-3, T-21).
- [x] During a canvas drag the panel follows at a throttled rate and the frame rate holds; a selection change reaches the panel within 50 ms (T-16, T-22).
- [x] Every control and both resize handles are operable from the keyboard, and the automated accessibility checks pass (T-23, T-24).
- [x] Panel widths, open panels and recent colors are remembered across a reload without a layout shift (T-17, T-25).
- [x] The next node of a creation tool takes the style last set for that tool in the panel (T-9, T-25).

## 12. Dependencies

| Kind | Item |
| --- | --- |
| Requires | [SPEC-ENG-003](../engine/engine-bridge.md) (view models, commands, interactions; M2.3), [SPEC-ENG-002](../engine/operations-and-history.md) (interaction semantics), [SPEC-EDT-002](selection-and-transform.md) (the box, `Plan::ops`, `SetTransform`, the readout; M3.4), [SPEC-EDT-004](creation-tools.md) (creation defaults; M3.5), [SPEC-TYP-001](../typography/text-foundation.md) (font registry, `ListFonts`, missing fonts; M2.7), [SPEC-TYP-002](../typography/text-editing.md) (style changes while editing; M3.6), [SPEC-VEC-001](../vector/basic-shapes.md) (shape parameters; M2.6), [SPEC-EDT-010](application-shell.md) (panels, registry, catalog, base components; M1.5), [SPEC-EDT-005](layers-panel.md) (the panel frame, the mock client of its tests; M3.7) |
| Requires (decisions) | None open; SPEC-ENG-003 open question 2 is resolved here |
| Third-party libraries | None new: `react-aria-components` 1.23.0 (`NumberField`, `ColorField`, `ColorArea`, `ColorSlider`, `ColorSwatch`, `ColorSwatchPicker`, `Switch`; Apache-2.0), already in `packages/ui` |
| Enables | M3.9 (alignment controls beside the layout section), M4.1 and M4.2 (adjustments as parameter sets, SPEC-IMG-001 steps 2 and 9), M5.1 (gradients and stroke options extend `fill` and `stroke`), M5.5 (paragraph controls), J1 |

## 13. Implementation checklist

Tasks in the [backlog](../../tasks/backlog.md): this specification is T-0211; T-0077 is split into T-0217 (steps 1 – 3), T-0218 (steps 4 – 5), T-0219 (steps 6 – 8) and T-0220 (steps 11 – 12); step 9 is T-0105 and step 10 is T-0205.

- [x] 1. `protocol/params.rs` with the wire types, `SetParam` and `GetParamSchemas` in the protocol, the five `SelectionState` members, the generated types and the client store's initial state; `session::params` with `ParamSet`, `ParamRegistry` and the selection's values in the view-model builder (T-1, and T-2 and T-3 with a test set).
- [x] 2. The built-in sets, one at a time with their tests: `layout`, `appearance`, `rectangle`, `polygon`, `star`, `text` with its choices and note, `fill`, `stroke` (T-2 – T-5).
- [x] 3. The `SetParam` resolver, its preview inside a client interaction, the error codes with catalog messages, the shared script's steps, the property and performance tests (T-5 – T-8); SPEC-ENG-003 and the architecture documents updated for what was built.
- [x] 4. `evaluateExpression` and the extended `NumberField` in `packages/ui`, shown in `/dev/components` (T-10, T-11).
- [x] 5. `ColorField` with its picker, and `Switch`, in `packages/ui`, shown in `/dev/components` (T-12).
- [x] 6. `features/properties`: the schemas fetched once, sections and controls generated from them, the throttled values, the empty and read-only states (T-13, T-14, T-16).
- [x] 7. The edit hook: drafts, interactions, commits, rejected and invalid edits, the announcement (T-15); editing end to end (T-18 – T-20).
- [x] 8. The preferences store with the recent colors, wired to the color fields (T-17, its preferences part).
- [x] 9. Panel resizing: `ResizeHandle`, the widths and open panels in the preferences store, "Reset panel sizes" (T-17, its handle part; T-25, its layout part). [T-0105](../../tasks/backlog.md).
- [x] 10. Last-used styles in `session::creation` and the creation tools (T-9; T-25, its style part); SPEC-EDT-004 FR-16 and FR-19 verified as amended. [T-0205](../../tasks/backlog.md).
- [x] 11. Text end to end, the performance, keyboard and accessibility tests (T-21 – T-24).
- [x] 12. Verify the acceptance criteria; update statuses, the feature inventory, the limitations, `CLAUDE.md` and the command table (`just test-e2e` gains `properties.spec.ts`).

## Open questions

| # | Question | Needed by | Resolution |
| --- | --- | --- | --- |
| 1 | Is `SelectionState.common` computed for all properties eagerly, or only for the sections on screen (SPEC-ENG-003 open question 2)? | Step 1 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): eagerly, for every parameter of the sets that apply to the selection, in one pass over the selected nodes (TR-3); the panel limits its own rendering (FR-31). Lazy sections would need a second protocol for a cost that measurement must first show |
| 2 | How does an edit reach the document: `SetProps` with a patch built in the panel, or a command that names one parameter? | Step 1 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): `SetParam`. A patch replaces whole members (stroke, text style, transform), so per-node patches would put the model's structure and the layout geometry in TypeScript, against the invariants. `SetParam` resolves to `SetProps` ops; the op set is unchanged |
| 3 | How is a scrub previewed: a new field on `UpdateInteraction`, or on `SetParam`? | Step 3 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): `SetParam` takes an optional `interaction`; with it the command replaces that interaction's preview. One command and one resolver serve both, and `UpdateInteraction` is untouched |
| 4 | Do the planned `common: Partial<NodeProps>` and `mixed: (keyof NodeProps)[]` keep that shape? | Step 1 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): they keep their names and are keyed by parameter ID (`Record<string, ParamValue>`, `string[]`), since the panel's unit is the parameter, not the node member; `schemas` is the list of set IDs, with the schemas themselves fetched once by `GetParamSchemas`. `choices` and `notes` are added for what depends on the selection |
| 5 | Which sets does M3.8 register beyond the milestone's list (position, size, rotation, opacity, fill, stroke color and width, corner radius, text)? | Step 2 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): also polygon sides, star points and ratio, and stroke cap and join, which SPEC-VEC-001 section 8 requires of this panel and which cost a schema row each; and the artboard's background as its `fill`. Corner radii one by one wait (KL-33); blend mode waits for a second mode (M4.4) |
| 6 | In a multi-selection, do X, Y, W and H describe the selection box or each node? | Step 2 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): each node, shown as common or mixed like every other parameter, and a typed value is taken by each node (FR-12). Moving or scaling the selection as a whole stays with the handles, the nudges and `MoveBy`, `ResizeTo` |
| 7 | What is the transform readout's relation to the layout fields? | Step 2 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): both stay. The readout is at the pointer during a gesture and shows the gesture's own quantity (the move's delta); the fields show absolute values, throttled. Both read the same box in the engine (FR-32) |
| 8 | Is a typed value previewed while typing? | Step 7 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): no; half-typed numbers (`1`, `12`, `120`) would flash on the canvas. Typing applies on commit; scrubbing, stepping, sliders and the picker preview live. The milestone's first criterion is read so (section 11) |
| 9 | Is a run of arrow-key steps one undo step or one per key? | Step 4 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): one per run, closed after 500 ms, on blur or on `Enter` (FR-18), the rule arrow-key nudges already follow (SPEC-EDT-002) |
| 10 | Can a mixed number field be stepped or scrubbed? | Step 4 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): no; relative edits ("each node 10 wider") would need a second command. Typing sets all. Recorded as KL-35 |
| 11 | What does the color picker contain? | Step 5 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): a saturation and brightness area, hue and opacity sliders, the hex field and twelve recent colors, all from React Aria Components; no RGB or HSL number fields, no eyedropper (M8.7), no swatches (M9.6) |
| 12 | Where are the panel layout and the recent colors kept? | Step 8 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): in `localStorage`, in one preferences store, since they are small and the layout must be known before first paint; this extends the theme's exception (SPEC-EDT-010 open question 2), and frontend-architecture.md is updated. No IndexedDB store is built for them |
| 13 | Does panel resizing get its own specification text in SPEC-EDT-010? | Approval | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): no; FR-36 – FR-40 here specify it, SPEC-EDT-010 section 1 points here, and T-0105 stays its own task (step 9) |
| 14 | What is remembered as a tool's last-used style, and where? | Step 10 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): the whole style of the frontmost target after a recorded panel edit, per creation tool, in the session (FR-33 – FR-35); whole styles avoid replaying single parameters in an order that matters (a color after "off"). Not persisted (KL-36). T-0205 stays its own task (step 10) |
| 15 | Is the family list a plain select or a searchable combobox with previews? | Step 6 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): the generic select, which has type-ahead; the MVP offers nine bundled families. A font picker with search and previews comes with uploaded fonts (M5.6) |
| 16 | Do layout edits apply to locked nodes? | Step 2 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): no, as every transform command (SPEC-EDT-002 FR-33); the fields stay enabled and the engine's `selection.locked` message explains (FR-28). Style edits apply, as style commands do (SPEC-EDT-005 FR-35) |

## Change log

| Date | Change |
| --- | --- |
| 2026-12-20 | [SPEC-IMG-001](../image-processing/adjustment-pipeline.md) section 8 (T-0253) extends the panel, additively: consecutive sets of one `ParamSchema.group` are one section with the group's heading (`properties.group.<group>`), its actions "Hold to compare" and "Reset all", and one named group per set with a subheading only for a set of several parameters and a reset button; a parameter whose schema has a `default` shows the changed indicator, described as "Changed from default", when its value differs from it or is mixed; the selection's unknown adjustments are listed with a remove button. A slider (FR-16, FR-19) now also cancels its drag with `Escape` and a cancelled pointer, makes a run of key steps one interaction committed after `STEP_BURST_MS` or on blur and cancelled by `Escape`, sets the default with `Home` and a double-click on the thumb, and reads its value in words with its unit (`properties.valueText.*`). Lifts KL-49. Tested by SPEC-IMG-001 T-25 in `AdjustSection.test.tsx` |
| 2026-12-20 | [SPEC-IMG-001](../image-processing/adjustment-pipeline.md) (T-0248) registers one parameter set per adjustment definition, with parameter IDs `<adjustment ID>.<name>`; `ParamSchema` gains the optional `group` (the panel section an adjustment belongs to) and `ParamSpec` the optional `default` (the value a reset gives). Writing an adjustment parameter edits the first instance of that adjustment on each target image, or appends one; a default value on an image without one records nothing. The panel shows these sets unchanged; their browser tests follow with T-0249 |
| 2026-12-19 | [SPEC-EDT-007](alignment-and-distribution.md) (T-0221) builds on this specification without changing it: an alignment bar is shown in the right panel above the generated sections while the selection is not empty; it is its own feature (`features/arrange`), not a parameter set, so TR-6 is untouched; `SelectionState` gains `arrange` |
| 2026-12-19 | Steps 11 – 12 done (T-0220); status Implemented. T-21 in `properties-text.spec.ts` (italic is checked in Inter, as JetBrains Mono has no italic face and is drawn upright); T-22 in `properties-performance.spec.ts`, Chromium, on 100 shapes: during a drag the panel changed in 9.7 – 9.9 frames a second, the mean frame time was 16.6 – 16.7 ms and no long task was recorded; a canvas click reached the panel in 41 – 45 ms at the 95th percentile (TR-1, TR-2 held on a developer machine); the panel's renders are observed as the frames in which its DOM changed. T-23 and T-24 in `properties-a11y.spec.ts`, axe in Chromium (Firefox's content process crashes under axe, TD-28); the pseudo-locale check of the filled panel and the open picker in `pseudo-locale.spec.ts`, where React Aria's own "Color picker" suffix of the color area's name is accepted as its other strings are (SPEC-EDT-010 open question 6). T-4's comparison with the readout during a gesture, missed by step 2, added as a select-tool test. Every acceptance criterion verified against these tests |
| 2026-12-19 | Step 10 done (T-0205): `session::creation::Styles` holds one shape per geometry kind (fill, stroke, geometry) and the text tool's style and alignment; the creation tools build new nodes from it, else from the defaults. It is filled after a `SetParam` that records ops (directly, or by committing a client interaction that previewed one), from the targets of the parameter's set when the set is a style set (`ParamSet::style`, true for the six style sets), frontmost first per tool. SPEC-EDT-004 FR-16 and FR-19 hold as amended. T-9 passes as five session tests through pointer and key input; T-25's style part passes in Chromium and Firefox (`properties.spec.ts`) |
| 2026-12-19 | Step 9 done (T-0105): `ResizeHandle` on both docked panels, the open panels and widths moved from the `ui` store into the preferences store and applied before the first paint, the widths fitted in `editor/panel-layout.ts` (a stored width that does not fit shrinks the Properties panel first, then the Layers panel, never below their limits), and "Reset panel sizes" in the View menu, in its own group after the panel toggles because a group of checkable items holds only those. Each handle is the last element of its panel's region, an 8 px target along the panel's inner edge toward the canvas, so that every element stays in a landmark (axe's `region` rule) and the handle follows its panel in the tab order; the bar is drawn inside that edge. The handle part of T-17 passes in Vitest; T-25's layout part, T-17 in the browser and T-25's recent colors pass in Chromium and Firefox (`panels.spec.ts`, `properties.spec.ts`) |
| 2026-12-19 | Steps 6 – 8 done (T-0219): `features/properties` with sections and controls generated from the schemas (fetched once per client), the values throttled to 100 ms while structure changes show at once, the empty and read-only states, the edit protocol in `edit.ts` (typed values, interactions for bursts, scrubs and picker drags, rejected edits as toasts, `session.no_interaction` ending an edit silently, invalid input announced), and the preferences store with the recent colors (`chromavel.preferences`; the panel widths join it with T-0105); T-13 – T-16, the preferences part of T-17, and T-18 – T-20 in Chromium and Firefox pass |
| 2026-12-19 | Steps 4 – 5 done (T-0218): `evaluateExpression`, the hex codes, `NumberField` as a spin button of its own (React Aria's number field refuses expressions; SPEC-EDT-010 FR-32 amended), `ColorField` with React Aria's color area and sliders, and `Switch` on `CheckboxField` (section 7 amended: a switch has no mixed state in ARIA), under the maintainer's standing instruction of 2026-12-16; shown in `/dev/components`; T-10 – T-12 pass. The area is one two-dimensional slider, as React Aria builds it |
| 2026-12-19 | Steps 1 – 3 done (T-0217): the wire types, `SelectionState`'s new members, `session::params` with the eight built-in sets, `SetParam` with previews resolved against the state at begin (through the interaction's rebase), `GetParamSchemas`, the `param.*` codes with catalog messages, the shared script's steps; T-1 – T-8 pass (T-8: 0.23 ms for 1,000 shapes in release) |
| 2026-12-19 | Created, completed and approved under the maintainer's standing instruction of 2026-12-16 (T-0211): sections generated from parameter-set schemas registered in the engine; `SelectionState.schemas`, `common`, `mixed`, `choices` and `notes`; `SetParam` with previews inside client interactions and `GetParamSchemas`, all additive; eight built-in sets; number fields with expressions, stepping and scrubbing, the color field with its picker and recent colors; updates throttled to 100 ms during gestures; last-used styles per creation tool (T-0205); panel resizing and the remembered layout in a `localStorage` preferences store (T-0105); SPEC-ENG-003 open question 2 resolved; KL-33 – KL-36 recorded; open questions 1 – 16 resolved; checklist mapped to T-0217 – T-0220, T-0105 and T-0205 |
