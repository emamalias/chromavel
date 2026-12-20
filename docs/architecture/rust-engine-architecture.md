# Rust Engine Architecture

Internal structure of the engine. For its place in the system see [system-overview.md](system-overview.md); for rendering see [rendering-engine.md](rendering-engine.md).

Code in this document is **illustrative**: it fixes names, responsibilities and shapes of interfaces. Exact signatures are settled in the specifications and during implementation.

## Crates

| Crate | Responsibility | Key dependencies (candidates) | First milestone |
| --- | --- | --- | --- |
| `chromavel-core` | Document model, ops, transactions, history, geometry, hit testing, schema and migrations | `kurbo`, `serde`, `thiserror` | M2.1 |
| `chromavel-render` | GPU device management, content caches, compositor, passes, overlay | `wgpu`, rasterizer | M1.4 |
| `chromavel-text` | Font registry, shaping, layout, caret and selection geometry | `parley`, `skrifa` | M2.7 |
| `chromavel-imaging` | Decode and encode (the PNG and JPEG encoders of export, [ADR-026](technical-decisions.md#adr-026-raster-encoders-in-chromavel-imaging-the-exporter-registry-in-chromavel-engine)), resampling, CPU pixel algorithms | `image`, `png`, `jpeg-encoder` | M2.5 |
| `chromavel-io` | `.chromavel` container, clipboard envelope | `zip`, `serde_json`, `sha2` | M2.8 |
| `chromavel-engine` | `Session`, commands, tools, selection, viewport, view models, registries; the bridge protocol types | all of the above | M1.3 (protocol module only), M2.3 (session) |
| `chromavel-wasm` | Bindings and browser host | `wasm-bindgen`, `web-sys` | M1.3 |
| `chromavel-cli` | Headless commands | `clap` | M1.6 |

Dependency rules: [system-overview.md](system-overview.md#crate-dependency-rules).

## Layers inside the engine

```mermaid
flowchart TB
    subgraph engine["chromavel-engine"]
        Session
        Commands["Command resolvers"]
        Tools["Tools and interactions"]
        VM["View-model builder"]
        Reg["Registries"]
    end
    subgraph core["chromavel-core"]
        Doc["Document"]
        Ops["Ops and transactions"]
        Hist["History"]
        Geo["Geometry and hit testing"]
    end
    Renderer["chromavel-render"]
    Host["Host trait"]

    Session --> Commands --> Ops
    Session --> Tools --> Commands
    Tools --> Geo
    Ops --> Doc
    Ops --> Hist
    Doc -->|change set| VM
    Doc -->|change set| Renderer
    Session --> Host
    Session --> Reg
```

## Session

A `Session` is one engine instance editing one document. It is the only public entry point for hosts.

```rust
pub struct Session { /* document, history, selection, viewport, tools, renderer handle */ }

impl Session {
    pub fn new(config: SessionConfig, host: Box<dyn Host>) -> Result<Self, EngineError>;

    /// User intent. Resolved into a transaction and applied.
    pub fn dispatch(&mut self, command: Command) -> Result<CommandOutcome, EngineError>;

    /// Raw input, interpreted by the active tool.
    pub fn handle_input(&mut self, event: InputEvent);

    /// Read-only questions that are not covered by pushed view models.
    pub fn query(&self, query: Query) -> Result<QueryResult, EngineError>;

    /// Draw the current state if anything changed since the last frame.
    pub fn render_frame(&mut self) -> FrameOutcome;

    /// Events accumulated since the last call.
    pub fn drain_events(&mut self) -> Vec<EngineEvent>;
}
```

Session state is divided by lifetime:

| State | Persisted in file | Undoable | Examples |
| --- | --- | --- | --- |
| Document | Yes | Yes | Nodes, properties, asset references |
| Editor state | No (may be stored as UI preference) | No | Selection, viewport, active tool, guides visibility, the active page (from M3.14, [SPEC-EDT-012](../specifications/editor/artboards-and-pages.md)) |
| Transient state | No | No | Interaction in progress, hover, caches |

Selection is deliberately not part of the document, so that collaboration can give each participant a selection and undo does not fight with selection changes. History entries remember the selection before and after so undo restores it.

## Commands, transactions, ops

Three levels, from intent to mutation:

| Level | Example | Defined by | Serializable |
| --- | --- | --- | --- |
| **Command** | `AlignSelection { edge: Left }` | [SPEC-ENG-003](../specifications/engine/engine-bridge.md) and feature specs | Yes |
| **Transaction** | Ordered ops with a label and origin | [SPEC-ENG-002](../specifications/engine/operations-and-history.md) | Yes |
| **Op** | `SetProps { id, patch: { transform } }` | [SPEC-ENG-002](../specifications/engine/operations-and-history.md) | Yes |

Rules:

1. A command resolver is a pure function from `(document, selection, command)` to a `Transaction` or an error. It never mutates.
2. `Document::apply(op)` is the only function that mutates the document. It validates, applies, and returns the inverse op and a change record.
3. A transaction applies atomically: if any op fails validation, already applied ops are rolled back and the command fails.
4. Commands that only change editor state (`SetZoom`, `SelectNodes`) produce no transaction.

The op set (`InsertSubtree`, `RemoveNode`, `MoveNode`, `SetProps`, `EditText`, page, document and asset ops, and from M3.13 the guide ops of [ADR-028](technical-decisions.md#adr-028-guides-are-page-data-with-their-own-ops)) and the `Transaction` type (ops, label, `Origin`, base revision) are defined in [SPEC-ENG-002](../specifications/engine/operations-and-history.md#6-data-structures).

`PropPatch` is a typed set of optional property values, not a string-keyed map, so invalid property and type combinations cannot be expressed.

## History

- History holds a stack of applied transactions with their inverses and the selection before and after.
- **Undo** applies the inverse transaction; **redo** reapplies the original. A new transaction clears the redo stack.
- **Coalescing:** an interaction (drag, slider scrub, typing burst) previews changes continuously but commits one transaction at the end. See [Interactions](#tools-and-interactions).
- **Budget:** history is bounded by memory, not by count; the oldest entries are dropped first ([NFR-35](../product/non-functional-requirements.md#memory-and-limits)).
- History is per session and is not saved in the file.
- For collaboration, undo must only revert the local user's transactions; `Origin` is recorded from the start for that reason ([SPEC-COL-001](../specifications/collaboration/collaboration-readiness.md)).

## Change tracking

Applying an op yields `Change` records:

```rust
pub struct Change {
    pub node: NodeId,
    pub kind: ChangeKind, // Inserted, Removed, Moved, Props(PropMask)
}
```

Consumers:

| Consumer | Uses changes to |
| --- | --- |
| Renderer | Invalidate content caches and dirty regions ([rendering-engine.md](rendering-engine.md#invalidation)) |
| View-model builder | Send minimal patches to the UI |
| Autosave | Mark the document dirty |
| Collaboration (later) | Broadcast ops |
| Plugins (later) | Deliver change notifications |

`PropMask` distinguishes visual, geometric and metadata changes so that renaming a layer does not trigger a re-render.

## Tools and interactions

A tool is a state machine implementing:

```rust
pub trait Tool {
    fn id(&self) -> &str;
    fn triggers(&self) -> &[Trigger] { &[] }   // temporary switching: Space, middle button
    fn on_input(&mut self, ctx: &mut ToolContext<'_>, input: &ToolInput);
    fn cursor(&self) -> Cursor;
    fn overlay(&self, view: &ToolView<'_>, out: &mut OverlayList) {}
    fn cancel(&mut self);
}
```

`InputEvent` is platform-neutral: pointer down, move, up, cancel and leave (with position in canvas CSS pixels, pressure, pointer type, buttons, modifiers), wheel, pinch, key down and up, focus loss, and (from M3.6) text input and composition events. The session's gesture recognizer turns pointer events into `ToolInput` (hover, press, drag start, drag, drag end, click with a click count, modifier changes, keys) for the tool in charge, and handles Escape and cancelled pointers itself by reverting the tool's interaction. Details: [SPEC-EDT-003](../specifications/editor/tool-system.md).

**Interactions** make continuous gestures both smooth and undoable:

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Active: begin (pointer down + drag threshold)
    Active --> Active: update → apply preview transaction
    Active --> Idle: commit → one history entry
    Active --> Idle: cancel (Escape) → revert preview
```

While active, the tool keeps a *preview transaction* that is reverted and replaced on each update, so the document always equals "state at begin plus current preview". Commit pushes the final transaction to history. Because the preview goes through real ops, rendering, panels and (later) collaborators all see live feedback through the normal change path.

The tool set grows by phase: select (M3.3, M3.4), shape, image and text placement (M3.5), text editing (M3.6), crop (M4.3), pen and node editing (M5.2, M5.3), brushes and pixel selections (Phase 8).

## View models

The UI needs summaries, not the document. The engine maintains and pushes:

| View model | Contents | Updated when |
| --- | --- | --- |
| `LayerTree` | Flat list of node summaries: ID, parent, depth, name, kind, visible, locked, thumbnail revision | Structure or summary properties change |
| `SelectionState` | Selected IDs, combined bounds, the parameter sets that apply, common and mixed parameter values for the properties panel ([SPEC-EDT-006](../specifications/editor/properties-panel.md)), whether `Align` and `Distribute` would run ([SPEC-EDT-007](../specifications/editor/alignment-and-distribution.md)) | Selection or relevant properties change |
| `HistoryState` | Can undo, can redo, labels of the next undo and redo | History changes |
| `ViewportState` | Zoom, pan, visible rectangle | Viewport changes |
| `ToolState` | Active tool, tool options, cursor | Tool changes |
| `DocumentInfo` | Name, artboards, dirty flag, missing assets and fonts | Document metadata changes |

Each view model carries a revision number. Patches are sent as replace-by-key updates; large lists send only changed rows. Details: [SPEC-ENG-003](../specifications/engine/engine-bridge.md).

## Host interface

The engine never calls platform APIs directly.

```rust
pub trait Host {
    /// Random values for identifiers.
    fn random_u128(&mut self) -> u128;
    /// Ask the host to schedule another frame.
    fn request_frame(&mut self) {}
    // Later: monotonic time, clipboard, text-input proxy and similar capabilities.
}

impl Session {
    /// Work the engine asks of the host: jobs such as hashing, storing and decoding assets.
    pub fn take_host_requests(&mut self) -> Vec<(HostRequestId, HostRequest)>;
    /// The host's answer to one request.
    pub fn host_reply(&mut self, id: HostRequestId, reply: HostReply);
}
```

Implementations: browser worker (`chromavel-wasm`, with a job worker and the OPFS asset store), CLI and tests (`chromavel_engine::host::LocalHost`, synchronous, with an in-memory or directory store), server jobs, later the desktop shell.

Because WebAssembly in the engine worker is single-threaded and cannot block, every host call that may take time is **asynchronous by message**: a request in the session's outbox and a later reply ([ADR-023](technical-decisions.md#adr-023-host-requests-as-a-session-outbox-and-jobs-for-imaging)), never a blocking call. The engine models pending work explicitly (for example an image node whose asset is still loading renders a placeholder).

Commands whose answer waits for such a reply are *submitted* (`Session::submit`) rather than dispatched: `ImportImage` waits for its import job, and `Paste` for the `CheckAssets` job that tells it which of a fragment's images the store holds ([SPEC-EDT-008](../specifications/editor/clipboard-shortcuts-and-context-menus.md)). The system clipboard itself stays with the interface, which only carries the bytes: the engine writes a copied selection as a fragment (`SerializeSelection`, the envelope of `chromavel_io::clipboard` around a one-page `document.json`) and reads it back as untrusted input (`Paste`), and draws the selection's picture through the renderer's export mode (`Session::render_selection`, `ExportArea::Nodes`).

## Registries

Features plug into the engine through registries created at session start:

```rust
pub struct Registries {
    pub tools: Registry<ToolId, Box<dyn Tool>>, // one instance per session (SPEC-EDT-003)
    pub adjustments: AdjustmentRegistry, // the type and `AdjustmentDef` are `chromavel-render`'s (ADR-027)
    pub effects: Registry<EffectId, Box<dyn EffectDef>>,
    pub importers: Registry<FormatId, Box<dyn Importer>>,
    pub exporters: Registry<FormatId, Box<dyn Exporter>>,
    pub commands: Registry<CommandId, Box<dyn CommandResolver>>,
    pub params: Registry<ParamSetId, Box<dyn ParamSet>>, // sections of the properties panel (SPEC-EDT-006)
}
```

Exporters, their trait and their registry live in this crate and encode through `chromavel-imaging` (ADR-026; [SPEC-EXP-001](../specifications/export/raster-export.md)). Adjustment definitions and their registry type live in `chromavel-render`, which executes them; the session owns the registry and lends it to the renderer ([ADR-027](technical-decisions.md#adr-027-adjustment-definitions-and-their-registry-in-chromavel-render); [SPEC-IMG-001](../specifications/image-processing/adjustment-pipeline.md)). Built-in features register themselves the same way plugins eventually will ([plugin-architecture.md](plugin-architecture.md)). Identifiers are namespaced strings such as `chromavel.adjust.exposure`; unknown identifiers found in a file are preserved and rendered as pass-through so that documents survive missing plugins.

## Errors

- Library crates return `Result<T, E>` with typed errors (`thiserror`). No `unwrap` or `expect` on fallible paths outside tests.
- `EngineError` has a stable machine-readable `code`, parameters and a severity. The UI maps codes to localized messages.
- Invalid commands (for example referring to a deleted node) are ordinary errors, not panics.
- Panics indicate bugs. The WebAssembly boundary catches them, marks the session poisoned, and reports a fatal event so the UI can offer recovery from autosave ([NFR-64](../product/non-functional-requirements.md#reliability-and-data-safety)).

## Memory management

| Resource | Strategy |
| --- | --- |
| Document nodes | Owned by the document map; small |
| Decoded images | Not kept in the WebAssembly heap after upload to the GPU where avoidable; re-decoded from asset bytes on demand ([OQ-08](open-questions.md#oq-08-large-image-strategy)) |
| GPU textures | Owned by renderer caches with a byte budget and least-recently-used eviction |
| History | Byte budget; pixel deltas stored compressed (Phase 8) |
| Asset bytes | Held by the host (browser storage or disk), streamed on request |

The engine reports its memory use through a query so the UI and tests can observe it.

## Concurrency model

- One session is used from one thread. No interior locking.
- Parallelism comes from host jobs with message passing, which works identically in WebAssembly and natively.
- Native builds may later parallelize inside pure functions (for example encoding) with a thread pool behind a feature flag; results must be identical to the single-threaded path.

## Determinism

The engine must produce the same document state from the same sequence of commands on every platform. This requires: no dependence on hash-map iteration order in outputs, explicit ordering of selections, and no platform-dependent floating-point shortcuts in geometry that feeds document data. Rendering is deterministic up to GPU rounding, covered by tolerances in tests.

## Testing hooks

- `Session` can be constructed with a null renderer for pure logic tests.
- Input-event scripts replay whole interactions headlessly.
- The CLI renders any document to an image for golden tests.

See [testing-strategy.md](../development/testing-strategy.md).
