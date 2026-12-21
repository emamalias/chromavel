# SPEC-ENG-003 — Engine Bridge

| | |
| --- | --- |
| **Status** | Approved; M1.3 scope implemented (2026-12-15) except the manual Safari check (T-0096); M2.3 scope implemented (2026-12-16) |
| **Milestone** | [M1.3](../../roadmap/phase-01-foundation.md#m13--webassembly-pipeline-and-worker-bootstrap) (envelope and lifecycle), [M2.3](../../roadmap/phase-02-core-engine.md#m23--session-and-bridge-protocol) (commands, view models) |
| **Features** | Foundation for all editor features; PR-30, PR-33 |
| **Priority** | P0 |
| **Owner crates and packages** | `chromavel-engine`, `chromavel-wasm`, `packages/engine-client` |
| **Last updated** | 2026-12-21 |

## 1. Feature overview

Defines how a host drives the engine: the `Session` API in Rust and the message protocol that carries it across the worker boundary to TypeScript. It specifies the message envelope, lifecycle, the initial command and query set, events, view models and the error model.

Out of scope: input events and tools (SPEC-EDT-003, M3.2), commands added by later features (each feature specification adds its own rows to the protocol).

Deferred from M2.3 to the milestone that needs them, as additive variants and fields (the protocol version does not change): the `DocumentDirty` event (M3.11, autosave); `host_request` and `host_reply` (M2.5, asset bytes); `input` (M3.2); `Progress` (the first long-running task); `FrameStats` (M3.1, with the editor canvas; SPEC-RND-001 renders no frames through the bridge in M2.4); the `Viewport` and `Tool` view models (M3.1, M3.2); `SelectionState.schemas`, `common`, `mixed`, `choices` and `notes`, with the `SetParam` command and the `GetParamSchemas` query (M3.8, [SPEC-EDT-006](../editor/properties-panel.md)); `missingAssets` (M2.5) and `missingFonts` (M2.7).

## 2. User stories

- **US-1:** As a frontend developer, I want typed, promise-based calls and typed events so that I never guess the shape of engine data.
- **US-2:** As an engine developer, I want one protocol for the browser, tests, the CLI and future hosts.
- **US-3:** As a user, I want the interface to stay in step with the canvas and to recover gracefully if the engine fails.

## 3. Functional requirements

| ID | Requirement |
| --- | --- |
| FR-1 | Every message must conform to the envelope in section 6 and carry a protocol version on handshake. |
| FR-2 | Each request (`command` or `query`) must receive exactly one `result` with the same ID, either success or error. |
| FR-3 | Input messages must not receive a result. |
| FR-4 | The engine must emit events in the order the underlying changes occurred, and a request's result must be sent after all events caused by that request. |
| FR-5 | The engine must maintain the view models in section 6 and send patches only for rows or fields that changed. |
| FR-6 | Each view model must carry a monotonically increasing revision; the client must be able to request a full snapshot. |
| FR-7 | All message types must be defined in Rust; TypeScript types must be generated from them. |
| FR-8 | A panic in the engine must result in a `fatal` event, after which the session accepts no further messages. |
| FR-9 | The initial commands and queries in section 7 must be implemented with the stated behavior. |
| FR-10 | The engine must never send display text; it sends codes and parameters. |
| FR-11 | Binary payloads (asset bytes, exported files) must be transferred, not copied, across the worker boundary. |
| FR-12 | The session must support a read-only mode in which every document-mutating command is rejected. |
| FR-13 | Commands that create nodes name them from a base name sent by the client, numbered with the lowest unused number for that base within the page ("Group" → "Group 3"), so that names follow [SPEC-ENG-001](document-model.md#defaults-for-new-nodes) while the engine still sends no display text (FR-10). |
| FR-14 | The session must provide `apply_remote` and `subscribe_transactions` as specified in [SPEC-COL-001](../collaboration/collaboration-readiness.md#7-api-or-engine-interfaces) section 7, and selection must tolerate changes it did not issue (SPEC-COL-001 FR-11). Neither is exposed over the bridge in the MVP. |

## 4. Technical requirements

| ID | Requirement |
| --- | --- |
| TR-1 | Round-trip overhead for a trivial command under 2 ms on the reference laptop. |
| TR-2 | A layer-tree patch for a single-node rename under 1 kB serialized. |
| TR-3 | A full `LayerTree` snapshot for 5,000 nodes under 50 ms to produce and apply. |
| TR-4 | No `any` or untyped casts at the boundary in TypeScript. |
| TR-5 | The protocol must not depend on worker-specific features, so it can run in-process (tests, main-thread fallback per [OQ-04](../../architecture/open-questions.md#oq-04-input-latency-through-the-worker)). |
| TR-6 | Messages must be structured-clone compatible. |
| TR-9 | Integers in messages must fit in 32 bits; 64-bit and 128-bit values, such as IDs, are sent as strings ([ADR-022](../../architecture/technical-decisions.md#adr-022-bridge-types-generated-with-ts-rs-sent-as-structured-clone-objects)). |
| TR-7 | From `EngineClient.create` to `ready`: within 500 ms on the reference laptop with a warm cache, using streaming instantiation (`WebAssembly.instantiateStreaming` through the `wasm-bindgen` loader). |
| TR-8 | The release WebAssembly build uses a size-optimized profile and `wasm-opt`; its Brotli-compressed size is reported on every build and recorded as the [NFR-10](../../product/non-functional-requirements.md#loading-and-size) baseline in M1.3. |

## 5. Architecture considerations

- Decisions: [ADR-005](../../architecture/technical-decisions.md#adr-005-engine-in-a-dedicated-worker-single-threaded), [ADR-006](../../architecture/technical-decisions.md#adr-006-typed-message-bridge-between-ui-and-engine).
- Session design: [rust-engine-architecture.md](../../architecture/rust-engine-architecture.md#session). Client design: [frontend-architecture.md](../../architecture/frontend-architecture.md#engine-client).
- `chromavel-wasm` is a thin adapter: decode message → call `Session` → encode results and drained events. It contains no logic that a native host would need to duplicate.
- Type generation and wire encoding: `ts-rs` and structured-clone objects ([ADR-022](../../architecture/technical-decisions.md#adr-022-bridge-types-generated-with-ts-rs-sent-as-structured-clone-objects)). The generated file is `packages/engine-client/src/generated/protocol.ts`, written by `just gen-types`.
- **Where the protocol lives.** The envelope types, `EngineError`, `EngineInfo` and the message dispatcher are defined in `chromavel-engine` (module `protocol`), which is created in M1.3 with only that module and no dependencies on other Chromavel crates. `chromavel-wasm` decodes a JavaScript value into `ToEngine`, passes it to the dispatcher and encodes the returned `FromEngine` values; native tests drive the same dispatcher in-process (TR-5). In M2.3 the dispatcher gains a `Session`; the envelope does not change. Decided in open question 3.
- **Panics in WebAssembly.** The release profile uses `panic = "abort"`, so a panic cannot be caught as a Rust value. `chromavel-wasm` installs a panic hook that records the panic message; the worker entry catches the resulting trap, posts `fatal` with code `engine.panic` and the recorded message in `debug`, and from then on answers every request itself with `bridge.session_poisoned` without calling into WebAssembly.
- Commands are an open set: features register `CommandResolver`s. The wire type is a tagged union generated from all built-in commands; plugin commands (Phase 12) use a generic `{ id, params }` variant.

### Session (M2.3)

- **`Session`** lives in `chromavel-engine` (module `session`) and owns the document (none until `NewDocument`), the `History<Selection>`, the selection, the active interaction, the view-model builder, the command registry, the event queue and the ID generator. `Bridge` creates it on `init` and passes it every command and query; the envelope does not change.
- **`Host`** in M2.3 has one method, the random source for IDs (M2.4 adds `fn request_frame(&mut self) {}`, a no-op by default; SPEC-RND-001): `fn random_u128(&mut self) -> u128` (SPEC-COL-001 TR-2). The session wraps it in the `IdGenerator` it passes to `chromavel-core`, and draws its `SessionId` and the local `ActorId` from it at start (the actor becomes the signed-in user in Phase 6). The browser host in `chromavel-wasm` uses `crypto.getRandomValues` of the global scope through `js-sys`, and `EngineBridge` fails to construct without it, which the worker reports as `bridge.load_failed`; native tests pass a host with sequential values. Asset requests, time, frame requests, jobs and capabilities are added to `Host` by the milestones that use them (M2.5, M2.4, later), not as placeholders.
- **Registries.** M2.3 creates only the command registry: `CommandKind` → `Box<dyn CommandResolver>`. A resolver is a pure function from the document, the selection and the command to a `Resolution` (the transaction to apply, the selection after it, and the IDs it created) or an `EngineError`; it never mutates (rule 1 of [Commands, transactions, ops](../../architecture/rust-engine-architecture.md#commands-transactions-ops)). The document-changing commands (`InsertNode`, `DeleteNodes`, `SetProps`, `Reorder`, `Group`, `Ungroup`, `Duplicate`) are registered resolvers. `NewDocument`, `Select`, `Undo`, `Redo` and the interaction commands act on session state rather than resolving to one transaction, and are handled by the session itself. Registries for tools, adjustments, effects, importers and exporters come with their features.
- **Applying.** A resolved transaction applies in strict mode, with origin `{ actor, session, kind: User }`, the document's revision as its base, a label from the command (section 7), and is committed to history with the selection before and after. Undo and redo use `History::undo` and `redo` and restore the selection they return, minus nodes that no longer exist.
- **Interactions** follow [SPEC-ENG-002 interaction semantics](operations-and-history.md#interaction-semantics). At most one is active. Any document-changing command, `Undo`, `Redo` or `BeginInteraction` first commits the active interaction (rule 5); `Select` and queries do not.
- **Events and view models.** After each command, undo, redo or remote transaction, the session turns the merged `ChangeSet` and the selection and history changes into at most one patch per view model and queues them, then the result. `Bridge` sends the queued events before the result (FR-4).
- **Remote transactions.** `Session::apply_remote(encoded: &str) -> ApplyOutcome` decodes with `chromavel_core::decode_transaction`; a rejection returns `ApplyOutcome::Rejected(RejectReason)` (a variant added to the core type, as SPEC-COL-001 section 6 has it) and changes nothing; so does a transaction that arrives while the session has no document, rejected with `RejectReason::NoDocument` (`session.no_document`). Otherwise it applies with `Document::apply_remote`, records nothing, drops deleted nodes from the selection, and queues view-model patches. An active interaction is first cancelled (open question 7).
- **Observers.** `Session::subscribe_transactions(observer: Box<dyn FnMut(&Transaction)>)` registers an observer called, in order, with every local transaction that the session applies and keeps: each command's transaction, each undo and redo transaction as applied, and the last preview of each committed interaction. Previews and cancelled interactions are not reported (open question 6). A replica that applies the reported transactions with `apply_remote`, in order, stays equal to the session's document.
- **Document data on the wire.** Node data, property patches, paints, sizes, transforms and labels use the encodings of op format version 1 ([SPEC-ENG-002 section 6](operations-and-history.md#6-data-structures)), so there is one encoding of document data; their members are `snake_case`, unlike the `camelCase` envelope types. Their TypeScript types are generated from the `chromavel-core` types through a `typescript` Cargo feature of `chromavel-core` that derives `ts_rs::TS`; only `chromavel-engine`'s tests enable it (open question 4).

## 6. Data structures

### Envelope

```ts
// Generated from Rust; shown in TypeScript for readability.
type ToEngine =
  | { kind: "init"; protocol: number; config: SessionConfig; canvas?: OffscreenCanvas }
  | { kind: "command"; id: number; command: Command }
  | { kind: "query"; id: number; query: Query }
  | { kind: "input"; event: InputEvent }            // SPEC-EDT-003
  | { kind: "host_reply"; id: number; reply: HostReply }  // answers to engine requests
  | { kind: "dispose" };

type FromEngine =
  | { kind: "ready"; protocol: number; info: EngineInfo; capabilities: Capabilities }
  | { kind: "result"; id: number; ok: true; value: CommandOutcome | QueryResult } // both tagged by `type`
  | { kind: "result"; id: number; ok: false; error: EngineError }
  | { kind: "event"; event: EngineEvent }
  | { kind: "host_request"; id: number; request: HostRequest } // asset bytes, job, clipboard
  | { kind: "fatal"; error: EngineError };

type EngineError = {
  code: string;                    // stable, namespaced: "op.node_not_found"
  params?: Record<string, unknown>;
  severity: "info" | "warning" | "error" | "fatal";
  debug?: string;                  // developer detail, never shown as-is to users
};
```

`protocol` is a single integer, `PROTOCOL_VERSION`, defined once in Rust and exported in the generated types. It starts at `1` and increases on any incompatible change to the envelope or to an existing message; additive variants do not change it.

### Handshake types (M1.3)

```ts
type SessionConfig = {
  locale: string;                  // BCP 47, for engine-side formatting only (FR-10 still applies)
  debug: boolean;                  // development build: enables FrameStats and test hooks if compiled in
};

type EngineInfo = {
  version: string;                 // crate version of chromavel-engine, e.g. "0.1.0"
  buildHash: string;               // git commit of the build, "unknown" outside a git checkout
  protocol: number;                // PROTOCOL_VERSION
  graphicsBackend: "webgpu" | "webgl2" | "software" | "none";  // "none" until M1.4
};

type Capabilities = {
  testHooks: boolean;              // true only when compiled with the `test-hooks` feature
};
```

M2.3 and later specifications add fields to `SessionConfig` and `Capabilities`; fields are added with defaults so the protocol version does not change.

### Session types (M2.3)

```ts
type SessionConfig = {
  locale: string; debug: boolean;          // M1.3
  readOnly: boolean;                       // default false; FR-12
};

type CommandOutcome = {
  type: "CommandOutcome";
  created: NodeId[];                       // nodes the command created, in back-to-front document order; usually empty
};

// Document data: op format version 1 encodings, generated from chromavel-core (section 5).
type NodeId = string; type PageId = string;        // 32 lowercase hex characters (TR-9)
type ParentRef = { page: PageId } | { node: NodeId };
type Size = [number, number];
type PropPatch;                                    // SPEC-ENG-002 section 6
type Paint;
type Node;                                         // with id, parent and children
type NewNode;                                      // a Node without id, parent and children; leaf or empty container
type Label = { code: string; params?: Record<string, JsonValue> };
```

### Events

In M2.3 the engine emits `ViewModel` and `Notice`; the other events come with the milestones in section 1. Since M3.12 it emits `Progress` for an export task ([SPEC-EXP-001](../export/raster-export.md) FR-9): `task` is the request ID of the `Export`, `stage` is `prepare`, `render` or `encode`, and `fraction` never decreases. Since M3.11 it emits `DocumentDirty` after the view-model patches of a message that changed the document's content: a committed transaction, `Undo`, `Redo`, an applied remote transaction, a preview applied, replaced or cancelled, and a committed interaction; at most one per message, never for `NewDocument` and `LoadDocument` ([SPEC-EDT-009](../editor/project-lifecycle.md) FR-12).

```ts
type EngineEvent =
  | { type: "ViewModel"; patch: ViewModelPatch }
  | { type: "DocumentDirty"; revision: string }   // M3.11; a decimal string, as DocumentInfo.revision
  | { type: "Notice"; notice: EngineError }        // non-fatal, not tied to a request
  | { type: "Progress"; task: number; fraction: number; stage: "prepare" | "render" | "encode" } // M3.12
  | { type: "FrameStats"; stats: FrameStats };     // development builds only
```

### View models

```ts
type LayerRow = {
  id: NodeId; parent: ParentRef;
  depth: number;                               // 0 for a node directly on a page
  index: number;                               // position in the parent's child list, 0 = back
  name: string; kind: NodeKindTag;
  visible: boolean; locked: boolean; hasChildren: boolean;
  adjusted: boolean;                           // an image whose adjustment chain is not empty (M4.2; SPEC-IMG-001 FR-27)
};
type NodeKindTag = "artboard" | "group" | "shape" | "image" | "text" | "unknown";

type ViewModelPatch =
  | { model: "LayerTree"; revision: number; reset?: LayerRow[];
      upsert?: LayerRow[]; remove?: NodeId[]; order?: NodeId[] }
  | { model: "Selection"; revision: number; state: SelectionState }
  | { model: "History"; revision: number; state: HistoryState }
  | { model: "DocumentInfo"; revision: number; state: DocumentInfo }
  | { model: "Viewport"; revision: number; state: ViewportState }   // from M3.1
  | { model: "Tool"; revision: number; state: ToolState }           // from M3.2
  | { model: "Guides"; revision: number; state: GuidesState }       // from M3.13 (SPEC-EDT-011 FR-24)
  | { model: "ViewOptions"; revision: number; state: ViewOptionsState } // from M3.13 (FR-3)
  | { model: "Rulers"; revision: number; state: RulersState | null }    // from M3.13 (FR-8); null while the rulers are off or no document is open
  | { model: "Pages"; revision: number; state: PagesState | null };     // from M3.14 (SPEC-EDT-012 FR-9); null without a document

type SelectionState = {
  ids: NodeId[];                               // back-to-front document order
  bounds: Rect | null;                         // page space; null when empty, spread over pages, or without extent
  // From M3.8 (SPEC-EDT-006 section 6), keyed by parameter ID:
  schemas: string[];                           // parameter sets that apply to every selected node: the panel's sections
  common: Record<string, ParamValue>;          // values shared by the selected nodes that have one
  mixed: string[];                             // parameters whose values differ
  choices: Record<string, ParamValue[]>;       // choices that depend on the selection (font families, weights)
  notes: Record<string, Label>;                // a note for a parameter's control (a substituted font)
  // From M3.9 (SPEC-EDT-007 FR-20):
  arrange: { align?: string; distribute?: string }; // the error code each command would fail with; absent: it would run
  // From M4.2 (SPEC-IMG-001 FR-26):
  unknownAdjustments: string[];                // unknown adjustment IDs in the selected images' stacks, in ID order; empty unless every selected node is an image
};
type Rect = { x: number; y: number; width: number; height: number };

type HistoryState = {
  canUndo: boolean; canRedo: boolean; undoLabel?: Label; redoLabel?: Label;
  lastStepUnrecorded: boolean;                 // the last step exceeded the history budget (SPEC-ENG-002)
};

type DocumentInfo = {
  id: DocumentId; name: string;
  revision: string;                            // document revision, a 64-bit count (TR-9; SPEC-COL-001)
  readOnly: boolean;
  pages: { id: PageId; name: string }[];
  artboards: { id: NodeId; page: PageId; name: string; size: Size }[];   // document order
  formatVersion: number;                       // the version the document was read from; the current one for a new document (M2.8)
  missingAssets: AssetHash[];                  // from M2.5
  missingFonts: string[];                      // from M2.7
  unknownAdjustments: string[];               // adjustment IDs of image stacks this build does not know, in ID order (M4.1; SPEC-IMG-001 FR-11)
};
// The `DocumentInfo` patch carries `state: DocumentInfo | null`: null while the session has no document.
// `GuidesState`, `ViewOptionsState` and `RulersState` are defined in SPEC-EDT-011 section 6, `PagesState` in SPEC-EDT-012 section 6.
```

**Rules for view models (M2.3).**

- **Order of layer rows:** pages in document order; within each, a pre-order walk that lists each parent's children front to back (the reverse of the child list), which is the order of the layers panel. `order` is the full list of node IDs in this order.
- **Revisions:** each view model has its own revision, a 32-bit count that starts at 0 for the empty state when the session starts and increases by one with every patch of that model. A client that receives revision `r + 2` after `r` has missed a patch and asks for a snapshot (FR-6, section 9).
- **Snapshots:** `GetViewModel` returns the current state at the current revision without advancing it: a `LayerTree` patch with `reset` and no other members, or the full `state` of the other models. `NewDocument` emits a `reset` and a full state of every model.
- **One page (M3.14):** `LayerTree` lists the rows of the active page only and sends a `reset` when another page becomes active ([SPEC-EDT-012](../editor/artboards-and-pages.md) FR-2). A `reset` says nothing about the document having changed.
- **Incremental `LayerTree` patches (FR-5):** `upsert` holds exactly the rows that were added or whose fields changed (including `depth` and `index`, so a move also updates the siblings whose position changed); `remove` the IDs of removed nodes; `order` is present only when the sequence of rows changed. A rename therefore sends one `upsert` row and nothing else (TR-2).
- **Other models** send their full `state`, and only when it differs from the last one sent.

**File-format impact:** none.

## 7. API or engine interfaces

### Lifecycle

```mermaid
sequenceDiagram
    participant C as EngineClient
    participant W as Worker (chromavel-wasm)
    C->>W: create worker, load module
    C->>W: init {protocol, config, canvas}
    W-->>C: ready {protocol, info, capabilities}
    Note over C,W: Protocol mismatch → fatal "bridge.protocol_mismatch"
    C->>W: command LoadDocument / NewDocument
    W-->>C: event ViewModel (reset of all models)
    W-->>C: result ok
    loop editing
        C->>W: command / query / input
        W-->>C: events…
        W-->>C: result
    end
    C->>W: dispose
```

### M1.3 subset

M1.3 implements only: `init` and `ready` with the protocol check; the query `GetEngineInfo`; `dispose`; `fatal` on panic; and the test hook below. Every other command or query returns `bridge.unknown_command` until the milestone that adds it. `init` sent twice returns `bridge.malformed_message` for the second one; the session continues.

**Test hook.** When `chromavel-engine` is compiled with the Cargo feature `test-hooks`, the query `DebugPanic` panics on purpose and `ready.capabilities.testHooks` is `true`. Builds served to users are compiled without the feature, so the query does not exist there and returns `bridge.unknown_command`. CI builds a separate test-hooks WebAssembly binary for T-5 and T-12; that binary is never deployed.

### Initial commands (M2.3)

Commands are `{ type: "<Name>", ...parameters }`, with `camelCase` parameter names. "Selection" below means the session's selection; an `ids` parameter that is omitted defaults to it, and an empty default fails with `session.nothing_selected`. When both a node and one of its ancestors are targeted, the command acts on the ancestor only. Locked nodes are not protected from commands (locking affects canvas tools, M3.3). A failed command changes nothing: not the document, not the selection, not history; an active interaction that the command committed first (section 5) stays committed.

| Command | Parameters | Effect | Selection after | Label | Undoable |
| --- | --- | --- | --- | --- | --- |
| `NewDocument` | `name`, `pageName`, `artboardName` (base name, FR-13), `artboardSize: Size`, `background?: Paint \| null` (default white) | Replace the session's document with a new one: one page, one artboard at the origin. Cancels an active interaction; clears history; every view model sends a full state | Empty | — | No (clears history) |
| `LoadDocument` | `bytes` (`document.json`), `formatVersion?` (default: the current version) | Replace the document after validation and migration (SPEC-ENG-004 section 7). Cancels an active interaction; clears history; returns `CommandOutcome.report: LoadReport`, also sent as a `format.load_report` notice when it is not clean | Empty | — | No (clears history) |
| `InsertNode` | `node: NewNode` (its `name` is a base name, FR-13), `parent: ParentRef`, `index?` (default: front, the end of the child list) | Insert with a fresh ID | The new node | `command.insert_node` | Yes |
| `DeleteNodes` | `ids?` | Remove the subtrees | Empty | `command.delete_nodes` `{count}` | Yes |
| `SetProps` | `ids?`, `patch: PropPatch` | Apply the same patch to each node; a patch that does not match a node's kind fails the command (`op.kind_mismatch`) | Unchanged | `command.set_props` `{count}` | Yes |
| `Reorder` | `ids?`, `to: ReorderTarget` | Move nodes (below) | Unchanged | `command.reorder` `{count}` | Yes |
| `Group` | `ids?`, `name` (base name, FR-13) | Wrap the nodes in a new group (below) | The group | `command.group` | Yes |
| `Ungroup` | `ids?` | Move each group's children out, preserving their world transforms, and remove the group (below) | The former children | `command.ungroup` `{count}` | Yes |
| `Duplicate` | `ids?` | Deep copy each subtree with new IDs, each copy directly in front of its original in the same parent; names unchanged. The copy of an artboard goes to the free place beside the page's artboards, in front of the page's children ([SPEC-EDT-012](../editor/artboards-and-pages.md) FR-22). `created` is in the originals' order | The copies | `command.duplicate` `{count}` | Yes |
| `Select` | `ids`, `mode: "Replace" \| "Add" \| "Toggle" \| "Remove"` | Change the selection; an unknown ID fails with `op.node_not_found`, the ID of a node on another page than the active one is ignored ([SPEC-EDT-012](../editor/artboards-and-pages.md) FR-5) | As given | — | No (editor state) |
| `Undo`, `Redo` | — | History, in tolerant mode; `history.nothing_to_undo` or `history.nothing_to_redo` when empty | Restored from history, minus nodes that no longer exist | — | — |
| `BeginInteraction` | `interaction: number` (chosen by the client) | Start an interaction (section 5) | Unchanged | — | — |
| `UpdateInteraction` | `interaction`, `ids?`, `patch: PropPatch` | Replace the preview with `SetProps` of the patch, resolved against the state at begin | Unchanged | — | — |
| `CommitInteraction` | `interaction` | One history step with the last preview | Unchanged | `command.set_props` `{count}` | One step on commit |
| `CancelInteraction` | `interaction` | Revert the preview | Unchanged | — | — |
| `SetParam` | `ids?`, `param`, `value: ParamValue`, `interaction?` | Give every target the parameter's value ([SPEC-EDT-006](../editor/properties-panel.md) section 7), resolving to `SetProps` ops; a target that already has the value is left out. With `interaction`, replace that client interaction's preview, resolved against the state at begin. `param.unknown`, `param.invalid`, `param.not_applicable`, `selection.locked` (layout parameters) | Unchanged | `command.set_props` `{count}`; for layout parameters `command.move`, `command.resize` or `command.rotate` | Yes; with `interaction`, one step on commit |
| `Align`, `Distribute` | `alignment: "left" \| "horizontalCenter" \| "right" \| "top" \| "verticalMiddle" \| "bottom"`; `axis: "horizontal" \| "vertical"` | Align or space the selection's movable nodes ([SPEC-EDT-007](../editor/alignment-and-distribution.md) section 7), resolving to one `SetProps` op per moved node; a command that moves nothing records no step. `selection.empty`, `selection.mixed_pages`, `selection.locked`, `selection.no_artboard` (`Align`), `selection.too_few` (`Distribute`) | Unchanged | `command.align` or `command.distribute` `{count}` | Yes |
| `Paste` | `content: { type: "Fragment", bytes } \| { type: "Text", text }`, `placement: { type: "Auto" } \| { type: "InPlace" } \| { type: "At", canvas: [x, y] }` | Insert a copied fragment with new IDs, or plain text as one text node ([SPEC-EDT-008](../editor/clipboard-shortcuts-and-context-menus.md) section 7): one `AddAsset` op per asset entry the table lacks and one `InsertSubtree` op per root; the pasted roots become the selection. Submitted: answered when its `CheckAssets` job finishes, at once when there is nothing to check; `dispatch` refuses it with `session.deferred_command`. `session.read_only`, `session.no_document`, `clipboard.*`, `text.too_long` | The pasted roots | `command.paste` `{count}` | Yes |
| `Export` | `request: ExportRequest` | Start the export task of [SPEC-EXP-001](../export/raster-export.md) (FR-9 – FR-25): a snapshot of the document drawn in tiles, encoded by the host's `EncodeImage` job. Submitted: answered when the task ends, with `CommandOutcome.exported: { bytes, mediaType, extension, size, warnings }`; `dispatch` refuses it with `session.deferred_command`; `Progress` events carry its request ID. Changes nothing in the document and is allowed in read-only sessions. `export.busy`, `export.cancelled`, `export.device_lost`, `export.encode_failed`, `export.out_of_memory`, the request codes of `EstimateExport`, `gpu.unavailable`, `session.no_document` | Unchanged | — | No |
| `CancelTask` | `task` (the request ID of an `Export`) | End that export task: its `Export` is answered with `export.cancelled` at once and a later reply for it is dropped; nothing for a task that has ended or never existed. Allowed in read-only sessions | Unchanged | — | No |
| `AddAdjustment`, `RemoveAdjustment`, `ReorderAdjustment`, `SetAdjustmentParams`, `SetAdjustmentEnabled`, `ResetAdjustments` | `ids?`, and as [SPEC-IMG-001](../image-processing/adjustment-pipeline.md) section 7 gives: `adjustment`, `index?`, `params`, `enabled?`; `at: { index } \| { id }`; `from`, `to`; `interaction?` | Edit the adjustment stacks of the image nodes among the targets (default: the selection) with one `SetProps` op per changed image; `SetAdjustmentParams` with `interaction` replaces that interaction's preview. `adjust.unknown`, `adjust.invalid_params`, `adjust.not_applicable`, `adjust.not_found`, `adjust.stack_full`. A command that changes nothing records nothing | Unchanged | `command.add_adjustment`, `command.remove_adjustment`, `command.reorder_adjustment`, `command.set_adjustment`, `command.toggle_adjustment`, `command.reset_adjustments` | Yes |
| `SetViewOptions` | `options: ViewOptionsPatch` | Sets the view options its patch names ([SPEC-EDT-011](../editor/rulers-guides-snapping.md) FR-1, FR-2). Editor state: no op, no history step, no `DocumentDirty`; allowed in a read-only session, without a document and during an interaction, which it does not commit; kept across `NewDocument` and `LoadDocument`. `view.invalid_option` | Unchanged | — | No |
| `SetActivePage` | `page: PageId` | Makes a page the active page ([SPEC-EDT-012](../editor/artboards-and-pages.md) FR-4): shown at the viewport it was left at, or fitted. Ends a text edit, interrupts a gesture and commits an active interaction, unless the page is already active. Editor state: no op, no history step, no `DocumentDirty`; allowed in a read-only session. `page.not_found`, `session.no_document` | Cleared | — | No |
| `AddPage`, `DuplicatePage`, `RenamePage`, `DeletePage`, `ReorderPage` | `name`, `artboardName`; `page?`, `name`; `page?`, `name`; `page?`; `page?`, `index` | Insert a page after the active one, with an artboard like the current artboard when there is one (answered in `created`), or a copy of a page after it (its top-level nodes in `created`), and make it active; name, remove or move a page ([SPEC-EDT-012](../editor/artboards-and-pages.md) FR-10 – FR-16). Without `page`, the active page. One `InsertPage`, `SetPageProps`, `RemovePage` or `MovePage` op; a command that changes nothing records nothing. `page.not_found`, `page.last`, `page.invalid_name`, `page.limit`, `op.limit_exceeded` | Cleared when the active page changes, else unchanged | `command.add_page`, `command.duplicate_page`, `command.rename_page`, `command.delete_page`, `command.move_page` | Yes |
| `AddArtboard` | `name`, `size: [f64; 2]` | Adds an artboard to the active page at the free place, in front of the page's children, and fits the viewport to it unless it is entirely visible ([SPEC-EDT-012](../editor/artboards-and-pages.md) FR-20). One `InsertSubtree`. `artboard.invalid_size` | The artboard | `command.add_artboard` | Yes |
| `GoToArtboard` | `direction: Next \| Previous` | Selects the next or previous visible artboard of the active page, wrapping round, and fits the viewport to it ([SPEC-EDT-012](../editor/artboards-and-pages.md) FR-24); nothing without one. Interrupts a gesture and commits an active interaction. Editor state: no op, no history step; allowed in a read-only session | The artboard | — | No |
| `AddGuide`, `SetGuide`, `RemoveGuides`, `ClearGuides` | `axis`, `position?`; `id`, `position`; `ids`; none | Add a guide to the shown page (without `position`, at the center of the view, rounded to a whole unit; also sets the view option `guides`), move one, remove some or all, as `InsertGuide`, `SetGuideProps` and `RemoveGuide` ops ([SPEC-EDT-011](../editor/rulers-guides-snapping.md) FR-21 – FR-23). `guide.not_found`, `guide.limit`, `guide.invalid`. A command that changes nothing records nothing | Unchanged | `command.add_guide`, `command.move_guide`, `command.remove_guide`, `command.clear_guides` (the last two with `count`) | Yes |
| `SetComparePreview` | `ids?`, `showOriginal` | Hold to compare ([SPEC-IMG-001](../image-processing/adjustment-pipeline.md) FR-22): with `showOriginal`, the image nodes among the targets (default: the selection) are drawn on screen without their adjustments, replacing the earlier set; without, none is. Editor state: no op, no history step, no `DocumentDirty`; allowed in a read-only session and during an interaction, which it does not commit. The set empties on `NewDocument` and `LoadDocument` and loses deleted nodes. `session.no_document`; with `showOriginal`, `session.nothing_selected`, `op.node_not_found` and `adjust.not_applicable` | Unchanged | — | No |
| `SetDocumentName` | `name` | Set the document's name with one `SetDocumentProps` op ([SPEC-EDT-009](../editor/project-lifecycle.md) FR-13): trimmed; empty or over 200 characters fails with `document.invalid_name`; the same name records nothing | Unchanged | `command.set_document_name` | Yes |
| `EditText` | `id`, `range: [start, end]` (UTF-8 bytes), `insert` | Replace that range of a text node's content (SPEC-TYP-001); both ends must be grapheme boundaries (`text.invalid_offset`); another kind fails with `op.kind_mismatch` | Unchanged | `command.edit_text` | Yes |
| `RegisterFont` | `bytes` | Register the faces in a font file (SPEC-TYP-001 FR-1); answered with `CommandOutcome.fonts: FontFace[]`; `font.invalid`, `font.too_large`. Allowed in read-only sessions | Unchanged | — | No (editor state) |

`UpdateInteraction` carries a property patch only, which covers the UI-driven interactions of M2.3 (slider scrubbing, number-field dragging); tools that drive other changes run inside the engine (M3.2) and do not need the bridge. An interaction command naming an interaction that is not the active one fails with `session.no_interaction`.

**Read-only mode (FR-12).** With `SessionConfig.readOnly`, `InsertNode`, `DeleteNodes`, `SetProps`, `Reorder`, `Group`, `Ungroup`, `Duplicate`, `SetDocumentName`, `Undo`, `Redo`, `Paste` and the four interaction commands fail with `session.read_only`. `NewDocument` and `LoadDocument` open a document rather than change one and are allowed, as are `Select`, every query and `apply_remote`. `DocumentInfo.readOnly` reports the mode.

**`ReorderTarget`:**

| Target | Effect |
| --- | --- |
| `{ type: "Into", parent: ParentRef, index }` | Move the nodes, in back-to-front document order, to consecutive positions in `parent` starting at `index`, counted in the child list without the moved nodes. A node that changes parent keeps its world transform: its transform is set to the inverse of the new parent's page transform times its old page transform. |
| `{ type: "Forward" }`, `{ type: "Backward" }` | Within its parent, each node moves one step in front of (behind) the nearest sibling that is not itself targeted; a node already at the front (back) stays. |
| `{ type: "Front" }`, `{ type: "Back" }` | Within its parent, the targeted nodes move to the front (back), keeping their relative order. |

**`Group`:** all nodes must be on one page (`command.mixed_pages`). The group is inserted in the parent of the front-most targeted node, directly in front of it, with an identity transform; the nodes move into it in back-to-front document order and keep their world transforms. Grouping an artboard fails with `op.invalid_parent`.

**`Ungroup`:** every target must be a group (`command.not_a_group`). Its children replace it in its parent's child list, in order, each with its transform composed with the group's. The group's own opacity, blend mode and visibility are dropped ([KL-20](../../tasks/known-limitations.md#kl-20--ungrouping-drops-the-groups-own-appearance)).

### Initial queries

| Query | Returns |
| --- | --- |
| `GetEngineInfo` | Version, build hash, protocol version, graphics backend |
| `GetViewModel { model: "LayerTree" \| "Selection" \| "History" \| "DocumentInfo" }` | `{ type: "ViewModel", patch }`: a full snapshot of one view model (section 6) |
| `GetNodeProps { id }` | `{ type: "NodeProps", node: Node }`: every property of the node in op format; `op.node_not_found` for an unknown ID; `session.no_document` without a document |
| `SerializeDocument` | `{ type: "Document", bytes, formatVersion }`: the document as `document.json` (SPEC-ENG-004); `session.no_document` without a document |
| `ListFonts` | `{ type: "Fonts", families: FontFamily[] }`: registered families with their faces, and the bundled families that load at first use (no faces yet), in name order (SPEC-TYP-001) |
| `GetParamSchemas` | `{ type: "ParamSchemas", schemas: ParamSchema[] }`: the schema of every registered parameter set, in registration order (SPEC-EDT-006); static for a session |
| `SerializeSelection` | `{ type: "Fragment", bytes, ids, text }`: the selection as a clipboard fragment, the copied roots and their plain text ([SPEC-EDT-008](../editor/clipboard-shortcuts-and-context-menus.md) section 7); `selection.empty`, `session.no_document`, `clipboard.too_large`. Allowed in read-only sessions |
| `GetContextTarget { canvas? }` | `{ type: "ContextTarget", select?, anchor }`: what a context menu at a canvas point, or from the keyboard, acts on and where it opens (SPEC-EDT-008 FR-46); changes nothing; `session.no_document` |
| `ListExporters` | `{ type: "Exporters", exporters: ExporterInfo[] }`: every registered exporter in registration order, with its media type, extension, options schema, defaults and whether its files hold transparency ([SPEC-EXP-001](../export/raster-export.md) FR-17); allowed without a document |
| `EstimateExport { request }` | `{ type: "ExportEstimate", size, bytes, maxScale, error? }`: an export request's output size, a rough file size, the largest scale that fits and the error `Export` would fail with at once, without rendering (SPEC-EXP-001 FR-18); an invalid request is not an error; `session.no_document` without a document |
| `ListAdjustments` | `{ type: "Adjustments", adjustments: AdjustmentInfo[] }`: every registered adjustment in registration order, with its parameter schema and working space ([SPEC-IMG-001](../image-processing/adjustment-pipeline.md) section 7); allowed without a document |
| `GetMemoryStats` | `{ type: "MemoryStats", historyBytes, historyBudget, nodeCount, heapBytes: number \| null }`: history memory and budget, the document's node count, and the size of WebAssembly linear memory (`null` natively). Cache bytes are added with the caches (M2.4) |

### Rust API (M2.3)

| Interface | Description |
| --- | --- |
| `Session::new(config: SessionConfig, host: Box<dyn Host>) -> Session` | A session with no document |
| `Session::dispatch(&mut self, command: Command) -> Result<CommandOutcome, EngineError>` | Executes a command |
| `Session::query(&self, query: &Query) -> Result<QueryResult, EngineError>` | Answers a query |
| `Session::drain_events(&mut self) -> Vec<EngineEvent>` | Events queued since the last call, in order |
| `Session::apply_remote(&mut self, encoded: &str) -> ApplyOutcome` | SPEC-COL-001; section 5 |
| `Session::subscribe_transactions(&mut self, observer: Box<dyn FnMut(&Transaction)>)` | SPEC-COL-001; section 5 |
| `Bridge::new(host: Box<dyn Host>) -> Bridge` | The dispatcher now takes the host for the session it creates on `init` |
| `Session::step_export(&mut self) -> ExportStep` | Advances the export task by one step (SPEC-EXP-001 section 5): `Idle`, `Waiting` for a reply or a read-back, or `More`; `Session::export_readback` is the read-back it waits for |
| `LocalHost::run_export(&mut self, session, request) -> Result<Exported, EngineError>` | Natively: submits `Export`, steps its task to the end while performing its requests, and answers with the file |

### Client API (TypeScript)

| Member | Description |
| --- | --- |
| `EngineClient.create(options): Promise<EngineClient>` | Start worker, handshake; rejects if the engine never becomes ready |
| `EngineClient.start(options): EngineClient` | Same, returning at once with status `starting`; requests are queued; `ready` is a promise for the handshake |
| `dispatch(command): Promise<CommandOutcome>` | Rejects with an `EngineRequestError`, an `Error` whose `error` field is the `EngineError` |
| `viewModels` | M2.3: the view-model stores (`layerTree`, `selection`, `history`, `documentInfo`), vanilla Zustand stores that only the client writes; it applies each patch, and on a revision gap asks for a snapshot with `GetViewModel` |
| `query(query): Promise<QueryResult>` | Rejects with an `EngineRequestError` |
| `sendInput(event): void` | Fire and forget |
| `on(eventType, handler): Unsubscribe` | Event subscription |
| `status` | `starting`, `ready`, `failed`, `disposed`; observed with `onStatusChange(listener): Unsubscribe`; `failure` holds the `EngineError` when `failed` |
| `info`, `capabilities` | From `ready` |
| `dispose()` | Terminate |

View-model patches are applied to stores by the client package; components do not subscribe to raw events. `apps/web` reads the stores with `useStore` and narrow selectors ([frontend-architecture.md](../../architecture/frontend-architecture.md#state)).

### Errors

| Code | When |
| --- | --- |
| `bridge.protocol_mismatch` | Client and engine protocol versions differ |
| `bridge.malformed_message` | Message fails to decode |
| `bridge.unknown_command` | Command not registered |
| `bridge.session_poisoned` | Message received after a fatal error |
| `bridge.load_failed` | The worker or WebAssembly module failed to load or instantiate; reported by `EngineClient` itself, which sets status `failed` |
| `bridge.timeout` | Notice: no result after 30 s for a request not flagged as long-running; the request stays pending |
| `session.read_only` | Mutating command in read-only mode |
| `document.invalid_name` | `SetDocumentName`: empty after trimming, or over 200 characters (warning) |
| `session.no_document` | Command requires a document and none is loaded |
| `session.nothing_selected` | A command that defaults to the selection was sent without IDs while the selection is empty |
| `session.no_interaction` | An interaction command names an interaction that is not active |
| `command.not_a_group` | `Ungroup` of a node that is not a group |
| `command.mixed_pages` | `Group` of nodes on different pages |
| `selection.no_artboard`, `selection.too_few`, `selection.mixed_pages` | `Align` with one movable node outside every artboard; `Distribute` with fewer than three nodes; either on nodes of several pages ([SPEC-EDT-007](../editor/alignment-and-distribution.md) section 7) |
| `clipboard.unreadable`, `clipboard.too_new`, `clipboard.too_large`, `clipboard.empty`, `clipboard.assets_missing` | `Paste` of bytes that are not a fragment, of a fragment from a newer version, over 16 MiB, without content, or whose every node is an image missing from the store; `SerializeSelection` over 16 MiB ([SPEC-EDT-008](../editor/clipboard-shortcuts-and-context-menus.md) section 7) |
| `export.target_not_found`, `export.invalid_options`, `export.unknown_format`, `export.too_large` | An export request names no artboard of the document, an option or scale its exporter's schema refuses (`params.option`), no registered exporter, or an output beyond the limits (`width`, `height`, `maxSide`, `maxPixels`, `maxScale`); in `EstimateExport`'s `error` ([SPEC-EXP-001](../export/raster-export.md) section 7). The task's codes come with `Export` (T-0240) |
| `param.unknown`, `param.invalid`, `param.not_applicable`, `param.duplicate` | `SetParam` names no registered parameter, carries a value its schema does not allow, or applies to none of its targets; a parameter set is registered twice ([SPEC-EDT-006](../editor/properties-panel.md) section 7) |
| `adjust.unknown`, `adjust.invalid_params`, `adjust.not_applicable`, `adjust.not_found`, `adjust.stack_full`, `adjust.duplicate`, `adjust.shader_failed` | The adjustment commands name no registered adjustment, carry a parameter its definition does not declare or allow (`params.param`), have no image among their targets, address an instance no target has, or would exceed the stack limit; a definition registered twice; a chain that failed on the device, sent once per session as a notice ([SPEC-IMG-001](../image-processing/adjustment-pipeline.md) section 7) |
| `page.not_found` | A page command names a page the document does not hold; `params.page` ([SPEC-EDT-012](../editor/artboards-and-pages.md) section 7) |
| `page.last`, `page.invalid_name`, `page.limit` | `DeletePage` on the only page; `RenamePage` with a name that is empty after trimming or longer than 255 characters; `AddPage` or `DuplicatePage` on a document of 1,000 pages ([SPEC-EDT-012](../editor/artboards-and-pages.md) section 7) |
| `artboard.invalid_size` | `AddArtboard` with a side that is not a finite number from 1 to 16,384 ([SPEC-EDT-012](../editor/artboards-and-pages.md) section 7) |
| `view.invalid_option` | `SetViewOptions` with a value out of range or not finite; `params.option` names the member ([SPEC-EDT-011](../editor/rulers-guides-snapping.md) section 7) |
| `guide.not_found`, `guide.limit`, `guide.invalid` | A guide command names an ID that is not a guide of the shown page (`params.guide`); `AddGuide` on a page that holds 1,000 guides; a position that is not finite or beyond 1e9 in magnitude |
| `op.*`, `history.*` | The op and history errors of [SPEC-ENG-002](operations-and-history.md#errors), with `opIndex` and the subject's ID in `params` |
| `engine.panic` | Fatal; carries the panic message in `debug` |
| `gpu.unavailable`, `gpu.device_lost` | Rendering initialization failure; device lost (notice, recoverable) |

## 8. UI requirements

- While the client status is `starting`, the editor shows a loading state; on `failed`, the recovery or unsupported-device screen ([frontend-architecture.md](../../architecture/frontend-architecture.md#error-handling)).
- A rejected command shows a non-blocking message derived from `code` through the message catalog; unknown codes fall back to a generic message plus the code.
- `Notice` events of severity `warning` or higher are shown as toasts and announced politely.
- Development builds include a bridge inspector listing recent messages with timings.
- **Development panel (M2.3).** The development route `/dev/engine` lists the layer tree from the `LayerTree` store, shows the selection, the history labels and the document information, and offers a control for each initial command, so that every command can be exercised in the browser. It holds no document data of its own: it renders the stores and sends commands. Its bridge inspector lists the last 200 messages in both directions with their kind, request ID and the time from request to result. Its strings are in the message catalog and its controls are React Aria Components, as everywhere else.
- The history labels of section 7 (`command.*`) are message codes in the catalog, used by the Undo and Redo menu items of [SPEC-ENG-002](operations-and-history.md#8-ui-requirements).

## 9. Edge cases

| Case | Expected behavior |
| --- | --- |
| Client dispatches before `ready` | Client queues messages and sends after `ready` |
| Result never arrives | Client-side timeout (generous, for diagnostics only) reports a `bridge.timeout` notice; the request stays pending for long tasks flagged as such |
| Worker terminated by the browser | Client status becomes `failed`; recovery offered |
| View-model revision gap detected | Client requests a full snapshot of that model |
| Command targets a node deleted meanwhile | Error `op.node_not_found`; no state change |
| Very large selection (10,000 nodes) | `SelectionState.ids` sent in full; property aggregation remains under [NFR-04](../../product/non-functional-requirements.md#interaction) or is computed lazily for the visible panel sections |
| Two requests in flight | Processed strictly in arrival order |
| Unknown message kind from a newer client | `bridge.malformed_message` error; session continues |
| Worker script or WebAssembly module fails to load (network error, bad MIME type, instantiation error) | `create` rejects with `bridge.load_failed`; status `failed`; queued requests reject with the same error |
| No `ready` within 10 s of `init` | Treated as `bridge.load_failed` |
| Panic during `init` | `fatal` with `engine.panic` instead of `ready`; `create` rejects with that error |
| Requests pending when `fatal` arrives | Each rejects with the fatal `EngineError` |
| Requests after `dispose()` | Reject with `bridge.session_poisoned` without reaching the worker |
| A document command before `NewDocument` | `session.no_document`; `Select` with IDs fails the same way |
| `Select` of a node that is already selected with `Add`, or not selected with `Remove` | No change; no `Selection` patch |
| A command whose transaction changes nothing (`SetProps` with the current values, `Reorder` `Forward` of the front-most node) | Succeeds; no history step (SPEC-ENG-002 FR-10, [TD-32](../../tasks/technical-debt.md)); no view-model patch for unchanged models |
| Undo restores a selection naming nodes deleted since | The selection keeps only existing nodes |
| A remote transaction deletes selected nodes | They leave the selection; one `Selection` patch (SPEC-COL-001 FR-11) |
| A remote transaction arrives during an interaction | The interaction is cancelled first; a later command naming it fails with `session.no_interaction` (open question 7) |
| `NewDocument` during an interaction | The interaction is discarded with the old document |
| `Group` of nodes from different parents on one page | They move into the new group, keeping their world transforms |
| `Reorder` `Into` the subtree of a targeted node | `op.would_create_cycle`; no change |

## 10. Testing scenarios

| ID | Level | Scenario | Covers |
| --- | --- | --- | --- |
| T-1 | Unit (Rust) | Encode and decode every message variant; protocol mismatch, duplicate `init` and unknown query produce the specified errors | FR-1, FR-7 |
| T-2 | Integration (native) | The shared script (below) of all initial commands against `Bridge` and `Session`: view models after each step, undo and redo of every undoable command, and the errors of section 7 | FR-9, FR-13 |
| T-3 | Integration (WebAssembly and browser) | The same script, unchanged, in WebAssembly through `wasm-bindgen-test` in Node, and through `EngineClient` and a real worker in Playwright (Chromium, Firefox, WebKit): events before each result, results correlated | FR-2, FR-4, TR-5 |
| T-4 | Integration | Rename one of 1,000 nodes: one `upsert` row, no `order`, size under 1 kB; insert, move and remove send only the changed rows and `order` | FR-5, TR-2 |
| T-5 | Integration (WebAssembly) | `wasm-bindgen-test` in Node and in headless Chromium and Firefox, in a test binary of its own: with the panic reporter installed, `DebugPanic` traps with its message. A trap leaves the instance unusable, so that the reporter receives the message and later calls are refused is tested with the worker (T-7 suite) and in browsers by T-12 | FR-8 |
| T-6 | Integration | Read-only session rejects each mutating command | FR-12 |
| T-7 | Unit (TypeScript) | Client queues before ready, correlates results, recovers from revision gap | FR-2, FR-6 |
| T-8 | Build | Generated types are up to date (CI regenerates and diffs) | FR-7 |
| T-9 | Performance | Round-trip overhead and 5,000-row snapshot | TR-1, TR-3 |
| T-10 | Fuzz | Random command sequences: no panic, document validates | FR-9 |
| T-11 | Browser (Playwright: Chromium, Firefox, WebKit) | Production build of `apps/web`: the page shows the engine version from `GetEngineInfo`; time to `ready` is recorded | FR-2, TR-5, TR-7 |
| T-12 | Browser (Playwright: Chromium, Firefox, WebKit) | Test-hooks build: `DebugPanic` makes the client status `failed`, the UI shows the panic message, the next request rejects with `bridge.session_poisoned` | FR-8 |
| T-13 | Build | Release WebAssembly size is reported compressed with Brotli and fails CI above the NFR-10 budget | TR-8 |
| T-14 | Unit (Rust) | Each resolver: the transaction it builds, the selection after it, created IDs, numbering from base names, world transforms kept by `Group`, `Ungroup` and `Reorder` `Into`, and each error of section 7 | FR-9, FR-13 |
| T-15 | Integration (native) | `apply_remote`: rejection codes change nothing; no history entry; deleted nodes leave the selection; view models match those of the same ops applied locally. `subscribe_transactions`: a replica fed the reported transactions through `apply_remote` equals the session's document after a random command sequence with undo, redo and interactions | FR-14; SPEC-COL-001 T-6, T-7 (FR-11 rows), T-8 |
| T-16 | Unit (Rust) | Interactions through the session: 500 updates give one history step; cancel restores the state at begin; another command, `Undo` or `BeginInteraction` commits the active one first; `Select` does not | FR-9 |

**The shared script** of T-2 and T-3 is one JSON file in `chromavel-engine`'s tests: a list of steps, each a message to send and the expected result code and view-model states, where an ID created by an earlier step is referred to by a name bound to that step's `created` list. Each runner (native, WebAssembly, browser) reads the same file; IDs differ between hosts, so the runners compare through the bindings, never through literal IDs. The script covers every error of section 7 that a session can reach with the initial commands from one configuration; `session.read_only` needs a read-only session and is T-6, and `command.mixed_pages` needs a second page, which no initial command creates, and is T-14.

WebKit in Playwright stands in for Safari in CI; the M1.3 acceptance check in Safari itself is manual and recorded in the milestone.

## 11. Acceptance criteria

- [x] The web app shows engine information obtained through `GetEngineInfo` (M1.3).
- [ ] The M1.3 round trip and panic report work in Chrome, Firefox and Safari (M1.3). Verified in Chrome and Firefox, and in WebKit through Playwright (T-11, T-12); Safari itself: T-0096.
- [x] Every initial command works through the worker, updates view models and is undoable where stated (M2.3). Verified by the shared script through `EngineClient` and the worker (T-3) in Chromium and Firefox; WebKit in CI.
- [x] Errors reach the UI with stable codes (M2.3). Verified 2026-12-16: every rejection in the shared script carries its stable code (T-2, T-3), and the development panel shows a rejected `Ungroup`'s catalog message, "Only groups can be ungrouped.", with the code `command.not_a_group` in the inspector, in Chromium and Firefox (`dev-engine.spec.ts`; WebKit in CI).
- [x] The development panel reflects engine state without holding document data (M2.3). Verified 2026-12-16 in Chromium and Firefox (`dev-engine.spec.ts`; WebKit in CI): `/dev/engine` renders only the client's view-model stores and sends commands; insert, duplicate, undo and select through the panel update its layer list, selection and history labels.
- [x] The performance budgets TR-1, TR-2 and TR-3 hold in a browser (T-4, T-9). Measured 2026-12-16 in headless Chromium and Firefox on a development machine, not the reference laptop: a trivial command's round trip 0.07 – 0.10 ms on average, a single-node rename patch 245 bytes, a 5,000-row snapshot produced and applied in 16 – 25 ms; CI prints the same measures for every browser.
- [x] `apply_remote` and `subscribe_transactions` behave as specified, and selection tolerates external changes (T-15).
- [x] A read-only session rejects every document-mutating command (T-6).
- [x] TypeScript message types are generated; CI fails when they are stale.
- [x] A deliberate engine panic leads to the recovery screen, not a frozen UI. Verified 2026-12-15 by SPEC-EDT-010 T-19 (M1.5) in Chromium, Firefox and WebKit: the panic opens the recovery alert dialog.
- [x] The integration script passes unchanged against native and WebAssembly builds. Verified natively (T-2), in WebAssembly in Node and in browsers through the worker (T-3).
- [x] Patches are incremental as specified. Verified natively and in browsers (T-4): a rename sends one row and no order; a move, the changed rows and the order; a removal, the removed ID and the order.

## 12. Dependencies

| Kind | Item |
| --- | --- |
| Requires | SPEC-ENG-001, SPEC-ENG-002; M1.3 for the pipeline |
| Requires (decisions) | [ADR-022](../../architecture/technical-decisions.md#adr-022-bridge-types-generated-with-ts-rs-sent-as-structured-clone-objects) (resolved OQ-07) |
| Third-party libraries | `wasm-bindgen`, `serde`, `serde-wasm-bindgen`, `ts-rs` (development only; from M2.3 also an optional dependency of `chromavel-core` behind its `typescript` feature); the panic hook is written in `chromavel-wasm`. M2.3: `crypto.getRandomValues` through `js-sys` in `chromavel-wasm` for the random source; `zustand` (MIT, already used by `apps/web`) in `engine-client`; `proptest` for T-10 and T-15 (development only) |
| Enables | Every UI feature; SPEC-EDT-003 adds input; later specifications add commands |

## 13. Implementation checklist

M1.3:

- [x] 1. `chromavel-engine` with the `protocol` module (envelope, errors, `EngineInfo`, dispatcher); `chromavel-wasm` adapter; WebAssembly build pipeline with size-optimized profile, `wasm-opt` and Brotli size report (T-1, T-13).
- [x] 2. Type-generation spike ([OQ-07](../../architecture/open-questions.md#oq-07-type-generation-for-the-bridge)) and ADR; generated types wired into `just gen-types` and a CI staleness check (T-8).
- [x] 3. Worker entry, module loading, `init` and `ready` handshake with protocol check.
- [x] 4. `EngineClient` with request correlation, status, queueing before ready, timeouts and load failure (T-7).
- [x] 5. `GetEngineInfo` shown in `apps/web`; panic capture to `fatal`; test-hooks build (T-5, T-11, T-12).
- [x] 6. CI: WebAssembly build, `wasm-bindgen-test` job, Playwright job, static-site artifact; record size and ready-time baselines.

M2.3:

- [x] 7. `Session` skeleton in `chromavel-engine` with `Host` and its random source, the ID generator and the error model (op errors with `opIndex` and subject); `Bridge` holds the session; `NewDocument` with FR-13 numbering; `CommandOutcome` on the wire and `EngineClient.dispatch`; the `typescript` feature of `chromavel-core` and the generated document-data types, `NodeId` and `Paint` so far (T-1, T-8). The command registry moves to step 8 with its first resolver, `SessionConfig.readOnly` to step 13 and `ApplyOutcome::Rejected` to step 14, where each is first used.
- [x] 8. The command registry; command resolvers for the initial set, one at a time with tests: `InsertNode`, `DeleteNodes`, `SetProps`, `Reorder`, `Group`, `Ungroup`, `Duplicate` with public construction of containers with children ([T-0130](../../tasks/backlog.md)); `Undo` and `Redo`; history labels in the message catalog (T-14, T-2 natively). Done in [T-0135](../../tasks/backlog.md) and [T-0136](../../tasks/backlog.md); T-2 runs with the shared script (step 15).
- [x] 9. Selection state and `Select`; selection filtered after undo, redo and remote changes. Done in [T-0135](../../tasks/backlog.md), [T-0137](../../tasks/backlog.md) and, for remote changes, [T-0142](../../tasks/backlog.md).
- [x] 10. View-model builder with incremental patches and revisions; `GetViewModel`; `GetNodeProps` (T-4 natively). Done in [T-0138](../../tasks/backlog.md); `DocumentInfo.readOnly` comes with read-only mode in step 13, and the builder's full rebuild per change is [TD-33](../../tasks/technical-debt.md).
- [x] 11. Zustand stores and patch application in `engine-client`, with snapshot recovery on a revision gap (T-7). Done in [T-0139](../../tasks/backlog.md).
- [x] 12. UI-driven interaction commands (T-16). Done in [T-0140](../../tasks/backlog.md); observers of committed interactions in [T-0142](../../tasks/backlog.md).
- [x] 13. Read-only mode with `SessionConfig.readOnly`; memory stats query (T-6). Done in [T-0141](../../tasks/backlog.md).
- [x] 14. `apply_remote` with `ApplyOutcome::Rejected` in `chromavel-core`, and `subscribe_transactions` (SPEC-COL-001 steps 4 and 6; T-15). Done in [T-0142](../../tasks/backlog.md).
- [x] 15. The shared script in WebAssembly and in browsers (T-2, T-3), performance tests (T-9), fuzz (T-10). Done in [T-0143](../../tasks/backlog.md) (native and WebAssembly runners, fuzz) and [T-0145](../../tasks/backlog.md) (browser runner, T-4 and T-9 in browsers).
- [x] 16. Development panel and bridge inspector; update documentation and statuses. Done in [T-0144](../../tasks/backlog.md).

## Open questions

| # | Question | Needed by | Resolution |
| --- | --- | --- | --- |
| 1 | Wire encoding: structured-clone objects versus a compact binary format for large patches | M2.3 | Structured clone ([ADR-022](../../architecture/technical-decisions.md#adr-022-bridge-types-generated-with-ts-rs-sent-as-structured-clone-objects)): about 1.4 ms for a 1,000-row patch in Node; T-9 re-checks in browsers |
| 2 | Should `SelectionState.common` be computed for all properties eagerly? | M3.8 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16) in [SPEC-EDT-006](../editor/properties-panel.md) (its open questions 1 and 4): eagerly, for every parameter of the parameter sets that apply to the selection, in one pass over the selected nodes (at most 1 ms for 1,000 nodes, its TR-3); the panel limits how often it renders. `common` and `mixed` are keyed by parameter ID, and `schemas` lists set IDs whose schemas `GetParamSchemas` returns |
| 3 | Do the protocol types live in `chromavel-engine` (created early, in M1.3) or temporarily in `chromavel-wasm`? | M1.3 | Resolved 2026-12-15: `chromavel-engine`, so native tests and the CLI share them (US-2, TR-5) and nothing moves in M2.3. The crate tables in [system-overview.md](../../architecture/system-overview.md#repository-layout) and [rust-engine-architecture.md](../../architecture/rust-engine-architecture.md#crates) show M1.3 as its first milestone |
| 4 | Document data on the bridge: the op format encodings from `chromavel-core` (`snake_case` members, TypeScript generated through a `typescript` feature of the core), or separate `camelCase` bridge types in `chromavel-engine` converted to and from the core types? | M2.3 | Resolved 2026-12-16 by the maintainer: the op format encodings, so document data has one encoding and no second copy of every property type |
| 5 | Does `SelectionState` in M2.3 carry only `ids` and `bounds`, leaving `common`, `mixed` and `schemas` to the properties panel (M3.8, question 2)? | M2.3 | Resolved 2026-12-16 by the maintainer: yes; the fields are additive |
| 6 | Does `subscribe_transactions` report every interaction preview, or only the committed interaction? | M2.3 | Resolved 2026-12-16 by the maintainer: only the committed interaction (its last preview, which is resolved against the state at begin), so that the outbox sends one transaction per undo step and a replica stays equal |
| 7 | What happens to an active interaction when a remote transaction arrives, until SPEC-COL-001 step 8 (M3.2) re-evaluates previews? | M2.3 | Resolved 2026-12-16 by the maintainer: the interaction is cancelled before the remote transaction applies, which keeps the preview's inverse valid; M3.2 replaces this with FR-12 of SPEC-COL-001 |

## Change log

| Date | Change |
| --- | --- |
| 2026-12-15 | Created |
| 2026-12-15 | M1.3 detail: protocol location, panic mechanism, handshake types, `PROTOCOL_VERSION`, `DebugPanic` test hook, load-failure and timeout errors and edge cases, TR-7, TR-8, tests T-11 – T-13, Safari criterion; M1.3 checklist split into six steps (M2.3 steps renumbered 7 – 15) |
| 2026-12-15 | Approved by the maintainer for the M1.3 scope; the M2.3 scope stays Draft until reviewed against SPEC-ENG-001, SPEC-ENG-002 and the M1.4 spike results |
| 2026-12-15 | Open question 3 resolved: protocol types live in `chromavel-engine` |
| 2026-12-15 | ADR-022 (type generation and encoding): TR-9 added; section 5, dependencies and open question 1 updated; step 2 done |
| 2026-12-15 | M1.3 scope implemented; stays Approved rather than Implemented until the manual Safari check (T-0096) verifies the last M1.3 criterion |
| 2026-12-15 | Step 6 done: CI runs the WebAssembly tests in headless Chrome and Firefox, the size budgets and Playwright, and uploads the static site; baselines in [milestones.md](../../roadmap/milestones.md#notes) |
| 2026-12-15 | T-5 restated: a trap leaves the WebAssembly instance unusable, so T-5 checks the trap and its message in its own test binary; the reporter and the refusal of later calls are covered by the worker tests and T-12. Steps 1 and 5 done |
| 2026-12-15 | Client API: requests reject with `EngineRequestError` carrying the `EngineError` (a rejection is an `Error`); `start`, `ready`, `onStatusChange`, `failure`, `info` and `capabilities` named; steps 3 and 4 done |
| 2026-12-15 | T-11 and T-12 move to the application shell ([SPEC-EDT-010](../editor/application-shell.md) T-18 and T-19, M1.5 step 8): the status region now reads "Engine {version} ready" and the About dialog shows the build, protocol and graphics backend; the panic report is the recovery alert dialog "The engine stopped". The scenarios and what they verify are unchanged |
| 2026-12-16 | M2.3 scope reviewed against SPEC-ENG-001, SPEC-ENG-002, SPEC-COL-001 and the M1.4 and M1.6 results (T-0044): session design in section 5 (`Host` with only the random source, command registry, interactions, events, remote apply, observers, document data in op format); deferrals in section 1; FR-13 (names from client base names, reconciling SPEC-ENG-001 naming with FR-10) and FR-14; session types; LayerRow parent as `ParentRef`; view-model ordering, revision, snapshot and patch rules; command parameters, effects, selection, labels and read-only rules; queries and the Rust API; new errors, edge cases, tests T-14 – T-16 and the shared script; M2.3 acceptance criteria; checklist steps 7 – 16; open questions 4 – 7 |
| 2026-12-16 | Approved by the maintainer for the M2.3 scope, with the proposals of open questions 4 – 7; steps 7 – 16 mapped to T-0134 – T-0144 and T-0130 |
| 2026-12-16 | Step 7 done (T-0134): session skeleton, browser host through `js-sys`, `NewDocument`, `CommandOutcome`, `dispatch`; a bridge that cannot be created fails the load; the registry, `readOnly` and `ApplyOutcome::Rejected` move to steps 8, 13 and 14 |
| 2026-12-16 | Section 7: a failed command leaves committed the active interaction it committed first (T-0140) |
| 2026-12-16 | Section 5: `apply_remote` without a document is rejected with `RejectReason::NoDocument`, code `session.no_document` (maintainer's decision, T-0142) |
| 2026-12-16 | Section 10: which errors of section 7 the shared script cannot reach and where they are tested; step 15 split into T-0143 (native and WebAssembly runners, fuzz) and T-0145 (browser runner, performance) |
| 2026-12-16 | Step 15 done (T-0145): the shared script in browsers through `EngineClient` and the worker; T-4 and T-9 in browsers, whose round trip is the mean of 200 because browsers coarsen `performance.now()` |
| 2026-12-16 | Step 16 done (T-0144): `/dev/engine` with the bridge inspector, which wraps the worker transport in development and test-hooks builds only; the M2.3 acceptance criteria verified. M2.3 scope implemented; the status stays Approved until the Safari check (T-0096) |
| 2026-12-16 | M2.5 (SPEC-AST-001, ADR-023): `host_request` and `host_reply` added with `Job` requests; `ImportImage` added, answered when its import job finishes (`Session::submit`; `Session::dispatch` refuses it with `session.deferred_command`); `command.import_image` joins the history labels; codes `command.not_a_container` and `asset.*` |
| 2026-12-16 | M2.7 (SPEC-TYP-001, T-0163): `LoadFont` host requests answered with `Font { bytes }`; `EditText` and `RegisterFont` commands, `CommandOutcome.fonts`, the `ListFonts` query; `DocumentInfo.missingFonts`; `command.edit_text` joins the history labels; codes `font.*` and `text.invalid_offset` |
| 2026-12-16 | M2.8 (SPEC-ENG-004, T-0167): `LoadDocument` takes `document.json` bytes and returns `CommandOutcome.report`; the `SerializeDocument` query; `DocumentInfo.formatVersion`; code `format.load_report` and the `format.*` errors; `DocumentDirty` moves to M3.11 with autosave |
| 2026-12-16 | `FrameStats` deferred from M2.4 to M3.1: in M2.4 the compositor renders through the CLI, tests and `/dev/compositor`, not through the bridge (SPEC-RND-001 section 5); `Host::request_frame` added by SPEC-RND-001 |
| 2026-12-16 | M3.1 (SPEC-EDT-001, T-0070): planned additions, all additive: the viewport commands (`SetCanvasSize`, `ZoomBy`, `ZoomTo`, `ZoomStep`, `ZoomToFit`, `PanBy`, `SetPasteboard`), the `input` message with `Wheel`, `Pinch` and `Pan` (the pointer events of SPEC-EDT-003 join it in M3.2), the `Viewport` view model, `FrameStats` in debug sessions, `Host::now_ms`; the canvas reaches the worker in an `attach_canvas` message handled by the worker adapter rather than in `init` |
| 2026-12-16 | M3.1 (SPEC-EDT-001, T-0171): the viewport commands `SetCanvasSize`, `ZoomBy`, `ZoomTo`, `ZoomStep`, `ZoomToFit` and `PanBy`; `{ kind: "input"; event }` with `Wheel`, `Pinch` and `Pan`, without a reply; the `Viewport` view model, sent after `DocumentInfo`, `LayerTree`, `Selection` and `History`; `EngineClient.sendInput` |
| 2026-12-17 | M3.1 (SPEC-EDT-001, T-0172): the `SetPasteboard` command; the worker message `{ kind: "attach_canvas"; canvas }`, outside `ToEngine` and taken by the worker's adapter (`ToWorker` in `engine-client`), with `EngineClient.attachCanvas`; `EngineBridge.attachCanvas`, `renderFrame` and `setFrameRequester`; `Bridge::with_session` for host calls that are not messages |
| 2026-12-17 | M3.2 (SPEC-EDT-003, T-0060): planned additions, all additive: pointer, key and `Blur` input; the `SetTool` command; the `Tool` view model, whose `cursor` field replaces the planned `CursorChanged` event; codes `tool.not_found` and `tool.duplicate` |
| 2026-12-17 | M3.2 (SPEC-EDT-003, T-0178): implemented: `PointerDown`, `PointerMove`, `PointerUp`, `PointerCancel`, `PointerLeave`, `KeyDown`, `KeyUp` and `Blur` input; `SetTool`; the `Tool` view model and `ViewModelKind::Tool`; codes `tool.not_found` and `tool.duplicate` |
| 2026-12-17 | M3.2 (T-0180): open question 7's interim rule ends: a remote transaction keeps the active interaction, its preview applied again over the new state, and cancels it only when the preview no longer applies (SPEC-COL-001 FR-12, step 8) |
| 2026-12-17 | M3.4 (SPEC-EDT-002, T-0197 – T-0199): additive: the transform commands `MoveBy`, `ResizeTo`, `ResizeBy`, `RotateBy`, `Flip` and `SetTransform` with `BoxAnchor` and `FlipAxis`; the resize and rotate `Cursor` values; the `Tool` view model's optional `readout`; codes `selection.empty`, `selection.locked` and `selection.invalid`; `ResolveContext.text`. The protocol version does not change |
| 2026-12-19 | M3.8 (SPEC-EDT-006, T-0211): open question 2 resolved. Planned additions, all additive: `SelectionState.schemas`, `common`, `mixed`, `choices` and `notes`; the types `ParamSchema`, `ParamSpec`, `ParamKind`, `ParamUnit` and `ParamValue`; the command `SetParam { ids?, param, value, interaction? }`, which with `interaction` replaces a client interaction's preview; the query `GetParamSchemas`; codes `param.unknown`, `param.invalid`, `param.not_applicable` and `param.duplicate`. Sections 6 and 7 take the commands, the query and the codes into their tables when T-0217 builds them. The protocol version does not change |
| 2026-12-19 | M3.8 (SPEC-EDT-006, T-0217): implemented as planned: `SetParam` and `GetParamSchemas` in the tables of section 7; `ResolveContext.params`; `Session::register_param_set`; `CommandKind::SetParam`. The protocol version does not change |
| 2026-12-19 | M3.9 ([SPEC-EDT-007](../editor/alignment-and-distribution.md), T-0221): planned additions, all additive: the commands `Align { alignment }` and `Distribute { axis }` with the enumerations `Alignment` and `DistributeAxis`, registered resolvers that give `SetProps` ops; `SelectionState.arrange` (`ArrangeState`: the error code each of the two commands would fail with, absent when it would run); codes `selection.no_artboard`, `selection.too_few` and `selection.mixed_pages`. Sections 6 and 7 take them into their tables when T-0222 builds them. The protocol version does not change |
| 2026-12-19 | M3.9 (SPEC-EDT-007, T-0222): implemented as planned: `Align`, `Distribute`, `SelectionState.arrange` and the three codes in the tables of sections 6 and 7; `CommandKind::Align` and `CommandKind::Distribute`. The protocol version does not change |
| 2026-12-19 | M3.10 ([SPEC-EDT-008](../editor/clipboard-shortcuts-and-context-menus.md), T-0064): planned additions, all additive: the queries `SerializeSelection` (answered with `Fragment { bytes, ids, text }`) and `GetContextTarget { canvas? }` (answered with `ContextTarget { select?, anchor }`); the submitted command `Paste { content, placement }` with `PasteContent` and `PastePlacement`, answered when its asset check finishes, as `ImportImage` is; the job `CheckAssets { hashes }` with the reply `AssetsChecked { present }`; the worker message `render_selection`, outside `ToEngine`; codes `clipboard.unreadable`, `clipboard.too_new`, `clipboard.too_large`, `clipboard.empty` and `clipboard.assets_missing`. Sections 6 and 7 take them into their tables when T-0225 builds them. The protocol version does not change |
| 2026-12-19 | M3.10 (SPEC-EDT-008, T-0225): built as planned and taken into the tables of section 7: `Paste`, `SerializeSelection`, `GetContextTarget`, the `CheckAssets` job and the five `clipboard.*` codes; `Paste` is handled by `Session::submit`, as `ImportImage` is, not by the command registry; the worker message `render_selection` is answered on a `MessagePort` it carries. The protocol version does not change |
| 2026-12-19 | M3.11 ([SPEC-EDT-009](../editor/project-lifecycle.md), T-0065): planned additions, all additive: the `DocumentDirty` event, emitted whenever the document's content changed, previews included, with `revision` as a decimal string like `DocumentInfo.revision` (it was planned as a number); the command `SetDocumentName { name }` with the history label `command.set_document_name` and the code `document.invalid_name`; the worker message `render_thumbnail` with `EngineClient.renderThumbnail`, outside `ToEngine` as `render_selection` is. The job worker's project functions are not part of the bridge. The protocol version does not change |
| 2026-12-19 | M3.11 ([SPEC-EDT-009](../editor/project-lifecycle.md), T-0231): built as planned and taken into the tables of section 7: the `DocumentDirty` event, the `SetDocumentName` command and the code `document.invalid_name`; the worker message `render_thumbnail`, answered on its `MessagePort` like `render_selection`. The protocol version does not change |
| 2026-12-20 | M3.12 ([SPEC-EXP-001](../export/raster-export.md), T-0081): planned additions, all additive, built by T-0239 and T-0240 and taken into the tables of section 7 then: the queries `ListExporters` (answered with `Exporters { exporters }`) and `EstimateExport { request }` (answered with `ExportEstimate { size, bytes, maxScale, error? }`); the submitted command `Export { request }`, answered with `Exported { bytes, mediaType, extension, size, warnings }` when its export task ends, as `ImportImage` is when its job ends; the command `CancelTask { task }`, where `task` is the request ID of the `Export`; the `Progress` event, emitted for the first time, with that ID and the stages `prepare`, `render` and `encode`; the job `EncodeImage` with the reply `Encoded { bytes }`; and the `export.*` codes. The protocol version does not change |
| 2026-12-20 | M3.12 (SPEC-EXP-001, T-0239): `ListExporters` and `EstimateExport` built as planned and taken into the tables of section 7, with `ExportRequest`, `ExportTarget` and `ExporterInfo` and the request codes `export.target_not_found`, `export.invalid_options`, `export.unknown_format` and `export.too_large`; the other `export.*` codes are declared and come into use with `Export`. The protocol version does not change |
| 2026-12-20 | M3.12 (SPEC-EXP-001, T-0240): `Export`, `CancelTask`, the `Progress` event (with the stage type `TaskStage`), the job `EncodeImage` and the reply `Encoded` built and taken into section 7. `Export`'s answer is the optional field `exported` of `CommandOutcome`, as `fonts` and `report` are for their commands, not a variant of its own: `CommandOutcome` is one struct on the wire. `Session::step_export` and `LocalHost::run_export` join the Rust API. The protocol version does not change |
| 2026-12-20 | M4.1 ([SPEC-IMG-001](../image-processing/adjustment-pipeline.md), T-0248): the adjustment commands `AddAdjustment`, `RemoveAdjustment`, `ReorderAdjustment`, `SetAdjustmentParams` (with `interaction`), `SetAdjustmentEnabled` and `ResetAdjustments`, addressing an instance by `AdjustmentRef` (`{ index }` or `{ id }`); the query `ListAdjustments` answered with `Adjustments { adjustments: AdjustmentInfo[] }`; `DocumentInfo.unknownAdjustments` and `LoadReport.unknownAdjustments`; the `adjust.*` codes, with `adjust.shader_failed` as a notice; the optional `ParamSchema.group` and `ParamSpec.default`. The shared script covers the codes a production build can reach, and its patterns accept a trailing `"..."` in an array for "starts with" (the test-hooks build registers the test adjustment's parameter set after the built-in ones). All additive; the protocol version does not change |
| 2026-12-20 | M4.2 ([SPEC-IMG-001](../image-processing/adjustment-pipeline.md), T-0252): the command `SetComparePreview`; `SelectionState.unknownAdjustments` and `LayerRow.adjusted` (absent: empty and false); the note `adjust.off` in `SelectionState.notes`; the `ParamUnit` member `stops` (T-0251). All additive; `PROTOCOL_VERSION` is unchanged. The shared script gains `SetParam` steps on the basic adjustments in non-canonical order, with the stack that results, and `SetComparePreview` with its errors, on a document loaded with `LoadDocument` |
| 2026-12-20 | M3.13 ([SPEC-EDT-011](../editor/rulers-guides-snapping.md), T-0257): the commands `SetViewOptions`, `AddGuide`, `SetGuide`, `RemoveGuides` and `ClearGuides`; the view models `Guides`, `ViewOptions` and `Rulers`; codes `view.invalid_option`, `guide.not_found`, `guide.limit` and `guide.invalid`; the labels `command.add_guide`, `command.move_guide`, `command.remove_guide` and `command.clear_guides`. The shared script gains guide and view-option steps. All additive; the protocol version does not change |
| 2026-12-21 | M3.14 ([SPEC-EDT-012](../editor/artboards-and-pages.md), T-0264) adds, without a new protocol version: the commands `SetActivePage`, `AddPage`, `DuplicatePage`, `RenamePage`, `DeletePage`, `ReorderPage`, `AddArtboard` and `GoToArtboard`, the view models `Pages` and `ArtboardLabels`, and five error codes; `Select`, `SelectAll` and the `LayerTree` view model are confined to the active page, and `Duplicate` places copies of artboards beside their originals. Section 7 is amended when they are built (T-0265 – T-0267) |
| 2026-12-22 | M3.14 ([SPEC-EDT-012](../editor/artboards-and-pages.md), T-0265), the active page: the command `SetActivePage`, the view model `Pages`, the code `page.not_found`; `Select`, `SelectAll` and `LayerTree` on the active page. The shared script gains a step. All additive; the protocol version does not change |
| 2026-12-22 | M3.14 ([SPEC-EDT-012](../editor/artboards-and-pages.md), T-0266), the page commands: `AddPage`, `DuplicatePage`, `RenamePage`, `DeletePage` and `ReorderPage` with their five labels and the codes `page.last`, `page.invalid_name` and `page.limit`. The shared script gains their steps. All additive; the protocol version does not change |
| 2026-12-22 | M3.14 ([SPEC-EDT-012](../editor/artboards-and-pages.md), T-0267), artboards: the commands `AddArtboard` and `GoToArtboard`, the label `command.add_artboard`, the view model `ArtboardLabels`, the code `artboard.invalid_size`; `Duplicate` places copies of artboards beside their originals. The shared script gains their steps. All additive; the protocol version does not change |
