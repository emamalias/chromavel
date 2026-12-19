# Frontend Architecture

The React application: what it is responsible for, how it talks to the engine, and how its UI is built. Stack decision: [ADR-011](technical-decisions.md#adr-011-frontend-stack). Boundary decision: [ADR-006](technical-decisions.md#adr-006-typed-message-bridge-between-ui-and-engine).

## Responsibilities

| The frontend does | The frontend does not |
| --- | --- |
| Render panels, toolbars, menus, dialogs | Draw document content or selection handles |
| Capture input and forward it to the engine | Interpret gestures on the canvas |
| Map keyboard shortcuts to commands | Compute geometry, alignment or layout |
| Mirror engine view models in stores | Hold or edit the document |
| Orchestrate persistence (browser storage, files, later the server) | Serialize or migrate documents |
| Localize messages and labels | Decide what is undoable |

If a UI change seems to need document logic in TypeScript, the logic belongs in the engine and the bridge needs a new command or view-model field.

## Packages

| Package | Contents |
| --- | --- |
| `apps/web` | Application shell, routes, features, persistence orchestration |
| `packages/engine-client` | Worker management, typed bridge client, generated message types, the job worker and the OPFS asset store |
| `packages/ui` | Design tokens, base components, icons |

### Application structure

```text
apps/web/src/
├── app/            # bootstrap, providers, routes, error boundaries
├── editor/         # editor screen: layout, canvas host, input capture
├── features/       # one folder per feature
│   ├── layers/
│   ├── properties/
│   ├── toolbar/
│   ├── export/
│   ├── projects/
│   └── …
├── stores/         # Zustand stores mirroring engine view models, UI preferences
├── commands/       # command registry, shortcut map, menus, command palette
├── persistence/    # local project storage, file open and save
├── i18n/           # message catalogs
└── styles/         # global layers, reset, token imports
```

A feature folder contains its components, its styles, its selectors and its tests. Features do not import each other's internals; shared pieces move to `packages/ui` or `stores/`.

## Engine client

```mermaid
flowchart LR
    subgraph Main thread
        Comp["Components"] -->|"useEngine().dispatch(cmd)"| Client
        Client["EngineClient"] -->|events| Stores["Stores"]
        Stores --> Comp
        Input["Canvas input capture"] --> Client
    end
    Client <-->|"postMessage<br/>(structured clone + transferables)"| W["Engine worker"]
```

`EngineClient` responsibilities:

- Start the worker, load the WebAssembly module, transfer the `OffscreenCanvas`, report initialization errors.
- Send commands and queries with correlation IDs; return promises with typed results or typed errors.
- Send input events without awaiting replies.
- Subscribe to engine events and route view-model patches to stores.
- Supervise: detect a crashed or poisoned engine and surface recovery.

Usage sketch:

```ts
const engine = useEngine();

// Intent
await engine.dispatch({ type: "AlignSelection", edge: "left" });

// Mirrored state, with a selector so only affected components re-render
const canUndo = useHistoryStore((s) => s.canUndo);
```

Protocol: [SPEC-ENG-003](../specifications/engine/engine-bridge.md).

## State

| State | Lives in | Examples |
| --- | --- | --- |
| Document | Engine | Nodes, properties |
| Engine view models | Zustand stores written only by `EngineClient` | Layer tree, selection properties, history, viewport, tool |
| UI state | Zustand stores or component state | Open panels, expanded layer groups, dialog state, theme |
| Persistent preferences | IndexedDB through a small preferences store; in `localStorage`, which is synchronous, what must apply before first paint and stays small: the theme override ([SPEC-EDT-010](../specifications/editor/application-shell.md)), and the panel layout with the recent colors ([SPEC-EDT-006](../specifications/editor/properties-panel.md)) | Shortcut overrides, units; theme, panel layout, recent colors |
| Server state (Phase 6+) | TanStack Query | Project lists, assets, templates, user |

Rules:

1. Components never write view-model stores.
2. Components subscribe with narrow selectors; lists are virtualized.
3. No optimistic document updates in the UI. Controls show the engine's value. While dragging a slider or typing in a field, the control keeps a local draft and sends interaction commands (`begin`, `update`, `commit`), so feedback is immediate and the result is one undo step.

## Editor screen layout

```mermaid
flowchart TB
    subgraph Editor
        direction TB
        Menu["Menu bar · document title · undo/redo · export"]
        subgraph Middle
            direction LR
            Tools["Tool rail"]
            Left["Left panel<br/>layers · assets · templates"]
            Canvas["Canvas host<br/>(engine-drawn)"]
            Right["Right panel<br/>properties · adjustments"]
        end
        Status["Status bar · zoom · messages"]
    end
    Menu --> Middle --> Status
```

- The arrangement is the one people know from design editors such as Canva: a coloured header with the menus and the title, a category rail whose items open a flyout panel beside it, the canvas on a calm ground, panels on the right as cards on that ground, selection controls in a floating contextual toolbar above the canvas, and a slim bottom bar with the zoom. The visual system (palette, type, components) is in [apps/web/DESIGN.md](../../apps/web/DESIGN.md).
- Regions are landmarks with accessible names and can be reached with a region-cycling shortcut.
- Panels are resizable and collapsible; the layout adapts with container queries (stacked panels on narrow screens).
- The canvas host is a single element containing the canvas whose control was transferred to the worker, plus DOM-only helpers: the text-input proxy and an ARIA live region.

## Input handling

- The canvas host listens for pointer, wheel, gesture and keyboard events and forwards normalized events to the engine. It uses pointer capture during drags and coalesced events where available. Pointer events go to the engine raw (press, move, release, cancel, leave); the engine's gesture recognizer and tools decide what a drag does ([SPEC-EDT-003](../specifications/editor/tool-system.md)). A browser cancel, or a capture lost while the pointer is down, is sent as a cancel; a second touch point cancels the first one's gesture, and two touch points pan and pinch.
- Coordinates are sent in CSS pixels from the canvas's top-left corner; the engine applies the viewport transform and the device-pixel ratio ([SPEC-EDT-001](../specifications/editor/viewport-navigation.md) FR-1).
- Browser default gestures on the canvas (page zoom, scroll, context menu, drag selection) are suppressed.
- Keyboard events go first to the focused DOM control. Only when focus is on the canvas host, or the event is a global shortcut, is it mapped to a command. Keys reach the engine's tools only by SPEC-EDT-003 FR-4: on the focused canvas when no shortcut handled them; Space and modifiers unless focus is in a text field (Space also not on a control it activates); Escape while a pointer is down on the canvas. Losing window focus sends `Blur`. Pressing on the canvas focuses it.
- The engine reports the cursor in the `Tool` view model; the UI applies it as a CSS cursor.
- A context-menu request is sent to the engine as a query ("what is under this point and which commands apply"); the UI renders the menu.

## Commands, shortcuts and menus

One registry describes every user-invocable action:

```ts
type CommandSpec = {
  id: string;                    // "edit.undo", "arrange.alignLeft"
  titleKey: string;              // i18n key
  defaultShortcut?: Shortcut[];  // per platform
  isEnabled: (ctx: UiContext) => boolean;
  run: (ctx: UiContext) => void | Promise<void>; // usually engine.dispatch(...)
};
```

Menus, context menus, toolbar buttons, the shortcut handler and the command palette are all generated from this registry, which guarantees that every action is keyboard-reachable ([PR-04](../product/product-requirements.md#editing)) and consistently labeled.

Shortcut conventions follow the common ones in design tools (for example `V` select, `T` text, `R` rectangle, platform modifier with `Z` for undo). Conflicts with browser shortcuts are documented in [known-limitations.md](../tasks/known-limitations.md).

## Design system

- **Tokens** as CSS custom properties: color (semantic, not raw), spacing, radius, typography, elevation, motion. Light and dark themes by redefining tokens; high-contrast adjustments under the corresponding media query.
- **Cascade layers** order reset, tokens, base components, features and overrides.
- **Components** in `packages/ui` wrap React Aria Components with Chromavel styling: button, toggle, menu, select, combobox, slider, number field with scrubbing, color field, tabs, tree, dialog, popover, tooltip, toast.
- **Density:** compact by default with a comfortable option; all targets meet [NFR-54](../product/non-functional-requirements.md#accessibility).
- **Icons:** one openly licensed icon set, imported as individual SVG components.
- **Motion:** short, functional, disabled under reduced-motion preference.

## Accessibility

- All chrome is semantic DOM with accessible names; no canvas-drawn controls.
- The **layers panel is the accessible representation of the canvas**: a tree view where each node can be focused, renamed, reordered, selected, hidden, locked and deleted with the keyboard; selecting there selects on the canvas.
- Geometry is editable through numeric fields; arrangement through commands.
- Selection and significant state changes are announced through a polite live region ("3 layers selected", "Undid: move").
- Focus is managed explicitly when dialogs and popovers open and close.
- Automated checks run in component and end-to-end tests ([testing-strategy.md](../development/testing-strategy.md#accessibility-tests)).

## Internationalization

- All strings come from message catalogs using ICU message syntax; English is the source language.
- The engine returns codes with parameters; the UI formats them.
- Numbers, units and dates use `Intl`.
- Layout uses logical CSS properties so right-to-left interface languages work without a second stylesheet.
- A lint rule rejects string literals in JSX outside the catalog mechanism ([NFR-94](../product/non-functional-requirements.md#maintainability)).

## Persistence orchestration

The engine produces and consumes project data; the frontend decides where it goes.

| Operation | Flow |
| --- | --- |
| Autosave | Engine emits "document dirty" → debounce → `engine.query(SerializeDocument)` → write `document.json` to OPFS atomically; new assets are written when imported |
| Save as file | Package OPFS data into a `.chromavel` archive in a job worker → File System Access API where available, otherwise download |
| Open file | Read archive in a job worker → store assets → `engine.dispatch(LoadDocument)` |
| Cloud sync (Phase 6) | Upload missing assets by hash → create project version |

Details: the project lifecycle specification planned for M3.11 ([specifications index](../specifications/README.md)).

## Error handling

| Failure | Behavior |
| --- | --- |
| Command rejected | Non-blocking toast with a localized message; no state change |
| Engine fatal error or panic | Full-screen recovery dialog offering reload from the last autosave; diagnostic details copyable |
| GPU unavailable | Explanatory screen with supported-browser guidance |
| Storage failure | Persistent banner; offer file download |
| React render error | Error boundary per panel so the canvas and other panels stay usable |

## Performance practices

- The engine never waits for React; React never renders per frame. High-frequency values (pointer position, live transform during drag) are throttled to the properties panel.
- Route-level and feature-level code splitting; dialogs and rarely used panels load on demand.
- Large lists (layers, assets, fonts) are virtualized.
- Budgets: [NFR-11](../product/non-functional-requirements.md#loading-and-size), [NFR-06](../product/non-functional-requirements.md#interaction).

## Routes

| Route | Purpose | From |
| --- | --- | --- |
| `/` | Project list and "new design" | MVP |
| `/edit/:projectId` | Editor | MVP |
| `/templates`, `/assets` | Libraries | v0.4 |
| `/settings/*`, `/admin/*` | Account, workspace and instance administration | v0.4 |
| `/share/:token` | Shared view | v1.x |
