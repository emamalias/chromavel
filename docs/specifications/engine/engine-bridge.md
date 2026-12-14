# SPEC-ENG-003 — Engine Bridge

| | |
| --- | --- |
| **Status** | Draft |
| **Milestone** | [M1.3](../../roadmap/phase-01-foundation.md#m13--webassembly-pipeline-and-worker-bootstrap) (envelope and lifecycle), [M2.3](../../roadmap/phase-02-core-engine.md#m23--session-and-bridge-protocol) (commands, view models) |
| **Features** | Foundation for all editor features; PR-30, PR-33 |
| **Priority** | P0 |
| **Owner crates and packages** | `chromavel-engine`, `chromavel-wasm`, `packages/engine-client` |
| **Last updated** | 2026-12-15 |

## 1. Feature overview

Defines how a host drives the engine: the `Session` API in Rust and the message protocol that carries it across the worker boundary to TypeScript. It specifies the message envelope, lifecycle, the initial command and query set, events, view models and the error model.

Out of scope: input events and tools (SPEC-EDT-003), commands added by later features (each feature specification adds its own rows to the protocol).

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

## 4. Technical requirements

| ID | Requirement |
| --- | --- |
| TR-1 | Round-trip overhead for a trivial command under 2 ms on the reference laptop. |
| TR-2 | A layer-tree patch for a single-node rename under 1 kB serialized. |
| TR-3 | A full `LayerTree` snapshot for 5,000 nodes under 50 ms to produce and apply. |
| TR-4 | No `any` or untyped casts at the boundary in TypeScript. |
| TR-5 | The protocol must not depend on worker-specific features, so it can run in-process (tests, main-thread fallback per [OQ-04](../../architecture/open-questions.md#oq-04-input-latency-through-the-worker)). |
| TR-6 | Messages must be structured-clone compatible. |

## 5. Architecture considerations

- Decisions: [ADR-005](../../architecture/technical-decisions.md#adr-005-engine-in-a-dedicated-worker-single-threaded), [ADR-006](../../architecture/technical-decisions.md#adr-006-typed-message-bridge-between-ui-and-engine).
- Session design: [rust-engine-architecture.md](../../architecture/rust-engine-architecture.md#session). Client design: [frontend-architecture.md](../../architecture/frontend-architecture.md#engine-client).
- `chromavel-wasm` is a thin adapter: decode message → call `Session` → encode results and drained events. It contains no logic that a native host would need to duplicate.
- Type generation tool and wire encoding are [OQ-07](../../architecture/open-questions.md#oq-07-type-generation-for-the-bridge), resolved in M1.3.
- Commands are an open set: features register `CommandResolver`s. The wire type is a tagged union generated from all built-in commands; plugin commands (Phase 12) use a generic `{ id, params }` variant.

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
  | { kind: "result"; id: number; ok: true; value: CommandOutcome | QueryResult }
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

### Events

```ts
type EngineEvent =
  | { type: "ViewModel"; patch: ViewModelPatch }
  | { type: "DocumentDirty"; revision: number }
  | { type: "Notice"; notice: EngineError }        // non-fatal, not tied to a request
  | { type: "Progress"; task: number; fraction: number; stage: string }
  | { type: "CursorChanged"; cursor: Cursor }      // from M3.2
  | { type: "FrameStats"; stats: FrameStats };     // development builds only
```

### View models

```ts
type LayerRow = {
  id: NodeId; parent: NodeId | PageId; depth: number; index: number;
  name: string; kind: NodeKindTag;
  visible: boolean; locked: boolean; hasChildren: boolean;
};

type ViewModelPatch =
  | { model: "LayerTree"; revision: number; reset?: LayerRow[];
      upsert?: LayerRow[]; remove?: NodeId[]; order?: NodeId[] }
  | { model: "Selection"; revision: number; state: SelectionState }
  | { model: "History"; revision: number; state: HistoryState }
  | { model: "DocumentInfo"; revision: number; state: DocumentInfo }
  | { model: "Viewport"; revision: number; state: ViewportState }   // from M3.1
  | { model: "Tool"; revision: number; state: ToolState };          // from M3.2

type SelectionState = {
  ids: NodeId[];
  bounds: Rect | null;                         // page space
  common: Partial<NodeProps>;                  // values shared by all selected nodes
  mixed: (keyof NodeProps)[];                  // properties that differ
  schemas: ParamSchemaRef[];                   // sections the properties panel should show
};

type HistoryState = { canUndo: boolean; canRedo: boolean; undoLabel?: Label; redoLabel?: Label };

type DocumentInfo = {
  id: DocumentId; name: string; formatVersion: number; readOnly: boolean;
  pages: { id: PageId; name: string }[];
  artboards: { id: NodeId; name: string; size: Size }[];
  missingAssets: AssetHash[]; missingFonts: string[];
};
```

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

### Initial commands (M2.3)

| Command | Parameters | Effect | Undoable |
| --- | --- | --- | --- |
| `NewDocument` | name, artboard size, background | Replace session document; one page, one artboard | No (clears history) |
| `LoadDocument` | serialized document | Replace session document after validation and migration (M2.8) | No |
| `InsertNode` | node data, parent, index | Insert with a fresh ID; selects it | Yes |
| `DeleteNodes` | IDs (default: selection) | Remove subtrees; selection cleared | Yes |
| `SetProps` | IDs, patch | Apply the same patch to each | Yes |
| `Reorder` | IDs, target parent, index, or relative (`Forward`, `Backward`, `Front`, `Back`) | Move nodes | Yes |
| `Group` | IDs | Wrap in a new group at the topmost node's position | Yes |
| `Ungroup` | group IDs | Move children out preserving world transforms; remove group | Yes |
| `Duplicate` | IDs | Deep copy with new IDs, placed above originals | Yes |
| `Select` | IDs, mode (`Replace`, `Add`, `Toggle`, `Remove`) | Change selection | No (editor state) |
| `Undo`, `Redo` | — | History | — |
| `BeginInteraction`, `UpdateInteraction`, `CommitInteraction`, `CancelInteraction` | interaction ID, patch | UI-driven interactions such as slider scrubbing ([SPEC-ENG-002](operations-and-history.md#interaction-semantics)) | One step on commit |

### Initial queries

| Query | Returns |
| --- | --- |
| `GetEngineInfo` | Version, build hash, protocol version, graphics backend |
| `GetViewModel { model }` | Full snapshot of one view model |
| `GetNodeProps { id }` | Complete properties of a node |
| `SerializeDocument` | Document JSON bytes (M2.8) |
| `GetMemoryStats` | Heap, cache and history bytes |

### Client API (TypeScript)

| Member | Description |
| --- | --- |
| `EngineClient.create(options): Promise<EngineClient>` | Start worker, handshake |
| `dispatch(command): Promise<CommandOutcome>` | Rejects with `EngineError` |
| `query(query): Promise<QueryResult>` | Rejects with `EngineError` |
| `sendInput(event): void` | Fire and forget |
| `on(eventType, handler): Unsubscribe` | Event subscription |
| `status` | `starting`, `ready`, `failed`, `disposed` (observable) |
| `dispose()` | Terminate |

View-model patches are applied to stores by the client package; components do not subscribe to raw events.

### Errors

| Code | When |
| --- | --- |
| `bridge.protocol_mismatch` | Client and engine protocol versions differ |
| `bridge.malformed_message` | Message fails to decode |
| `bridge.unknown_command` | Command not registered |
| `bridge.session_poisoned` | Message received after a fatal error |
| `session.read_only` | Mutating command in read-only mode |
| `session.no_document` | Command requires a document and none is loaded |
| `engine.panic` | Fatal; carries the panic message in `debug` |
| `gpu.unavailable`, `gpu.device_lost` | Rendering initialization failure; device lost (notice, recoverable) |

## 8. UI requirements

- While the client status is `starting`, the editor shows a loading state; on `failed`, the recovery or unsupported-device screen ([frontend-architecture.md](../../architecture/frontend-architecture.md#error-handling)).
- A rejected command shows a non-blocking message derived from `code` through the message catalog; unknown codes fall back to a generic message plus the code.
- `Notice` events of severity `warning` or higher are shown as toasts and announced politely.
- Development builds include a bridge inspector listing recent messages with timings.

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

## 10. Testing scenarios

| ID | Level | Scenario | Covers |
| --- | --- | --- | --- |
| T-1 | Unit (Rust) | Encode and decode every message variant | FR-1, FR-7 |
| T-2 | Integration (native) | Script of all initial commands against `Session`; assert view models and undo | FR-9 |
| T-3 | Integration (browser) | Same script through `EngineClient` and a real worker | FR-2, FR-4, TR-5 |
| T-4 | Integration | Rename one of 1,000 nodes: one `upsert` row, size under 1 kB | FR-5, TR-2 |
| T-5 | Integration | Forced panic produces `fatal`; subsequent messages rejected | FR-8 |
| T-6 | Integration | Read-only session rejects each mutating command | FR-12 |
| T-7 | Unit (TypeScript) | Client queues before ready, correlates results, recovers from revision gap | FR-2, FR-6 |
| T-8 | Build | Generated types are up to date (CI regenerates and diffs) | FR-7 |
| T-9 | Performance | Round-trip overhead and 5,000-row snapshot | TR-1, TR-3 |
| T-10 | Fuzz | Random command sequences: no panic, document validates | FR-9 |

## 11. Acceptance criteria

- [ ] The web app shows engine information obtained through `GetEngineInfo` (M1.3).
- [ ] Every initial command works through the worker, updates view models and is undoable where stated (M2.3).
- [ ] TypeScript message types are generated; CI fails when they are stale.
- [ ] A deliberate engine panic leads to the recovery screen, not a frozen UI.
- [ ] The integration script passes unchanged against native and WebAssembly builds.
- [ ] Patches are incremental as specified.

## 12. Dependencies

| Kind | Item |
| --- | --- |
| Requires | SPEC-ENG-001, SPEC-ENG-002; M1.3 for the pipeline |
| Requires (decisions) | OQ-07 |
| Third-party libraries | `wasm-bindgen`, `serde`, `serde-wasm-bindgen`, type generator (candidate `ts-rs`), `console_error_panic_hook` or equivalent |
| Enables | Every UI feature; SPEC-EDT-003 adds input; later specifications add commands |

## 13. Implementation checklist

M1.3:

- [ ] 1. Envelope types in Rust with serialization; type generation wired into the build and CI.
- [ ] 2. Worker entry, module loading, `init` and `ready` handshake with protocol check.
- [ ] 3. `EngineClient` with request correlation, status, queueing before ready.
- [ ] 4. `GetEngineInfo`; panic capture to `fatal`; tests T-1, T-5, T-7.

M2.3:

- [ ] 5. `Session` skeleton, `Host` trait, registries, error model.
- [ ] 6. Command resolvers for the initial set, one at a time with tests (T-2).
- [ ] 7. Selection state and `Select`.
- [ ] 8. View-model builder with incremental patches and revisions; `GetViewModel`.
- [ ] 9. Zustand stores and patch application in `engine-client`.
- [ ] 10. UI-driven interaction commands.
- [ ] 11. Read-only mode; memory stats query.
- [ ] 12. Browser integration tests (T-3, T-4, T-6), performance tests (T-9), fuzz (T-10).
- [ ] 13. Development panel and bridge inspector; update documentation and statuses.

## Open questions

| # | Question | Needed by | Resolution |
| --- | --- | --- | --- |
| 1 | Wire encoding: structured-clone objects versus a compact binary format for large patches | M2.3 | Start with structured clone; measure in T-9 |
| 2 | Should `SelectionState.common` be computed for all properties eagerly? | M3.8 | Decide with the properties panel specification |

## Change log

| Date | Change |
| --- | --- |
| 2026-12-15 | Created |
