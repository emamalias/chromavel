# System Overview

How Chromavel is divided into parts, what each part owns, and how they communicate. Reasons for the choices are in [technical-decisions.md](technical-decisions.md); this document describes the result.

## Architecture in one paragraph

A **Rust engine** owns the document, editing logic, tools, rendering and image processing. It compiles natively and to WebAssembly. In the browser it runs inside a **dedicated worker** and draws to an `OffscreenCanvas` through `wgpu`. A **React application** renders the surrounding interface and talks to the engine only through a typed message protocol, the **bridge**. The MVP has no server: projects live in browser storage and in `.chromavel` files. From Phase 6 an **Axum server** adds accounts, cloud projects, assets and background jobs, and reuses the same engine natively for server-side rendering.

## Component diagram

```mermaid
flowchart TB
    subgraph Browser
        subgraph Main["Main thread"]
            UI["React application<br/>panels, menus, dialogs"]
            Client["Engine client<br/>(TypeScript)"]
            Store["UI stores<br/>(view-model mirrors)"]
        end
        subgraph Worker["Engine worker"]
            Wasm["chromavel-wasm<br/>bindings"]
            Engine["chromavel-engine<br/>session, tools"]
            Core["chromavel-core<br/>document, ops, history"]
            Render["chromavel-render<br/>wgpu compositor"]
        end
        Jobs["Job workers<br/>decode, encode"]
        Canvas[("OffscreenCanvas<br/>WebGPU / WebGL2")]
        Local[("OPFS / IndexedDB<br/>local projects")]
    end

    subgraph Server["Server (Phase 6+)"]
        API["chromavel-server<br/>Axum"]
        Queue["Job runner<br/>native engine"]
        PG[("PostgreSQL")]
        S3[("Object storage")]
    end

    UI --> Store
    UI --> Client
    Client <-->|"bridge messages"| Wasm
    Wasm --> Engine --> Core
    Engine --> Render --> Canvas
    Client <--> Jobs
    Client <--> Local
    Client <-->|"HTTPS / WebSocket"| API
    API --> PG
    API --> S3
    API --> Queue
    Queue --> S3
```

## Components and ownership

| Component | Owns | Must not |
| --- | --- | --- |
| `chromavel-core` | Document model, ops, transactions, history, geometry, hit testing, serialization schema | Perform I/O, touch the GPU, know about any UI |
| `chromavel-render` | GPU device, content caches, compositor, adjustment and effect passes, overlay drawing | Mutate the document |
| `chromavel-engine` | Session, commands, tools and interactions, selection, viewport, view models, extension registries | Depend on browser or DOM APIs |
| `chromavel-wasm` | WebAssembly bindings, message decoding, host services for the browser | Contain editing logic |
| `chromavel-cli` | Headless open, render, export, convert, validate | Contain editing logic |
| Engine client (TypeScript) | Worker lifecycle, request and response correlation, event subscription, generated types | Interpret or cache document state beyond view models |
| React application | Panels, menus, dialogs, shortcuts mapping, routing, persistence orchestration | Compute document changes; draw on the editing canvas |
| `chromavel-server` | Identity, workspaces, project and asset records, jobs, collaboration relay | Implement rendering separately from the engine |

Engine internals: [rust-engine-architecture.md](rust-engine-architecture.md). Rendering: [rendering-engine.md](rendering-engine.md). Frontend: [frontend-architecture.md](frontend-architecture.md). Server: [backend-architecture.md](backend-architecture.md).

## The central rule

> **Only the engine changes the document, and only through ops.**

Everything else follows from it:

- The UI sends **commands** (intent) and **input events** (raw pointer and keyboard). It never edits document data.
- The engine resolves a command into a **transaction** of **ops**, applies it, records the inverse for undo, and emits **change events**.
- The renderer observes changes and invalidates caches. It reads the document; it never writes.
- Plugins, AI features, collaboration and automation use the same command and op path, so they are undoable and consistent for free.

```mermaid
sequenceDiagram
    participant UI as React UI
    participant C as Engine client
    participant E as Session (worker)
    participant D as Document
    participant R as Renderer

    UI->>C: dispatch(AlignSelection left)
    C->>E: command message
    E->>E: resolve command → transaction
    E->>D: apply ops
    D-->>E: changes + inverse ops
    E->>E: push to history
    E-->>R: invalidate changed nodes
    E-->>C: events (document changed, history changed, view-model patches)
    C-->>UI: store update → panels re-render
    R->>R: next animation frame: composite
```

## Repository layout

Planned layout; created in [M1.1](../roadmap/phase-01-foundation.md#m11--repository-and-workspace-scaffold). Crates and packages are added when a milestone first needs them, not all at once.

```text
chromavel/
├── CLAUDE.md
├── Cargo.toml                  # Cargo workspace
├── package.json                # pnpm workspace
├── crates/
│   ├── chromavel-core/          # M2.1  document, ops, history, geometry
│   ├── chromavel-render/        # M1.4  wgpu compositor
│   ├── chromavel-text/          # M2.7  fonts, shaping, layout
│   ├── chromavel-imaging/       # M2.5  codecs (decoders; M3.12 PNG and JPEG encoders), CPU image operations
│   ├── chromavel-io/            # M2.8  project container, clipboard envelope
│   ├── chromavel-engine/        # M1.3  bridge protocol; M2.3 session, commands, tools, registries; M3.12 exporters
│   ├── chromavel-wasm/          # M1.3  wasm-bindgen bindings
│   ├── chromavel-cli/           # M1.6  headless tool
│   └── chromavel-server/        # M6.1  HTTP API and jobs
├── apps/
│   ├── web/                    # M1.5  React application
│   └── desktop/                # M12.4 Tauri shell
├── packages/
│   ├── engine-client/          # M1.3  worker wrapper and generated types
│   └── ui/                     # M1.5  design tokens and components
├── tools/                      # M1.2  repository checks: links, crate rules, licenses, sign-off
├── assets/
│   ├── fonts/                  # bundled open fonts
│   └── shaders/                # WGSL sources
├── tests/
│   ├── fixtures/               # documents and images
│   └── golden/                 # reference renders
└── docs/
```

### Crate dependency rules

Dependencies point downward only. CI enforces this ([testing-strategy.md](../development/testing-strategy.md#ci-gates)) with `just deps-check`, which encodes the graph below and the rules after it in `tools/src/crate-deps.ts`; a crate missing from the graph fails the check. The rules apply to normal and build dependencies; dev-dependencies are exempt, so tests may use harnesses such as `wasm-bindgen-test`.

```mermaid
flowchart TD
    wasm[chromavel-wasm] --> engine
    cli[chromavel-cli] --> engine
    server[chromavel-server] --> engine
    engine[chromavel-engine] --> render
    engine --> io
    engine --> imaging
    engine --> core
    render[chromavel-render] --> core
    render --> text
    render --> imaging
    io[chromavel-io] --> core
    io --> imaging
    text[chromavel-text] --> core
    imaging[chromavel-imaging] --> core
    core[chromavel-core]
```

- `chromavel-core` has no dependency on `wgpu`, on any codec, or on platform APIs.
- Nothing below `chromavel-wasm` depends on `wasm-bindgen`, `web-sys` or `js-sys`. Platform services reach the engine through the `Host` trait ([rust-engine-architecture.md](rust-engine-architecture.md#host-interface)).
- `chromavel-engine` uses `chromavel-imaging` to run host jobs such as image decoding ([ADR-023](technical-decisions.md#adr-023-host-requests-as-a-session-outbox-and-jobs-for-imaging)).
- `chromavel-server` uses the engine only for rendering jobs; its HTTP layer does not depend on rendering.

## Runtime topologies

| Topology | Engine runs | Storage | Available |
| --- | --- | --- | --- |
| **Local web** | WebAssembly in a worker | Browser storage and files | MVP |
| **Headless** | Native CLI | File system | MVP |
| **Cloud web** | WebAssembly in a worker; native on the server for jobs | PostgreSQL and object storage | v0.4 |
| **Self-hosted** | Same as cloud, operated by a third party | Operator's database and storage | v0.4 |
| **Desktop** | WebAssembly inside a Tauri webview; native helpers for files and heavy exports | File system, optional sync | Phase 12 |

## Threads and processes in the browser

| Context | Runs | Notes |
| --- | --- | --- |
| Main thread | React, DOM, input capture, IME text field | Must never run long tasks |
| Engine worker | One `Session`, renderer, `OffscreenCanvas` | Single-threaded; owns all document state |
| Job workers (pool) | Image decode, export encode, hashing | Separate WebAssembly instances; data moves by transferable buffers |

No `SharedArrayBuffer` is required, so the application does not need cross-origin isolation ([ADR-005](technical-decisions.md#adr-005-engine-in-a-dedicated-worker-single-threaded)).

## Data flow for persistent data

```mermaid
flowchart LR
    Doc["Document<br/>(in engine)"] -->|serialize| Json["document.json"]
    Assets["Assets<br/>(content-addressed)"] --> Blobs["assets/&lt;hash&gt;"]
    Json --> Zip[".chromavel container"]
    Blobs --> Zip
    Zip --> OPFS["Browser storage<br/>(autosave)"]
    Zip --> File["User's disk"]
    Zip --> Cloud["Server: project version<br/>+ deduplicated assets"]
```

The same serialized form is used everywhere; the server stores the document JSON and assets separately so assets can be deduplicated. Format: [data-model.md](data-model.md#project-file-format).

## Extension points

Built-in features register through the same registries that plugins will use later:

| Registry | Examples | Introduced |
| --- | --- | --- |
| Node kinds | Shape, image, text | M2.1 |
| Tools | Select, shape, text | M3.2 |
| Adjustments | Exposure, saturation | M4.1 |
| Effects | Drop shadow, blur | M5.7 |
| Importers and exporters | PNG, JPEG, `.chromavel` | M2.8, M3.12 |
| Commands | Align, group | M2.3 |

See [plugin-architecture.md](plugin-architecture.md).

## Cross-cutting concerns

| Concern | Approach | Reference |
| --- | --- | --- |
| Errors | Typed errors in Rust; errors cross the bridge as structured values with stable codes; panics are caught at the boundary | [rust-engine-architecture.md](rust-engine-architecture.md#errors) |
| Logging and diagnostics | `tracing` in Rust; forwarded to the browser console in development; no remote reporting without opt-in | [security.md](security.md#privacy) |
| Internationalization | Engine returns codes and parameters, never display strings; UI formats messages | [frontend-architecture.md](frontend-architecture.md#internationalization) |
| Accessibility | Semantic DOM for all chrome; layers panel mirrors the canvas | [frontend-architecture.md](frontend-architecture.md#accessibility) |
| Performance | Budgets enforced by benchmarks | [performance-guidelines.md](../development/performance-guidelines.md) |
| Security | Untrusted files, plugins and network input treated as hostile | [security.md](security.md) |

## What the architecture deliberately does not include yet

- A node-graph or procedural document model. The model is a tree with ordered effect and adjustment stacks, which covers the planned features and is far simpler.
- Multi-threaded rendering inside WebAssembly.
- A CPU fallback renderer.
- A second implementation of any feature in TypeScript.

Each is recorded with its trigger for reconsideration in [technical-debt.md](../tasks/technical-debt.md) or [open-questions.md](open-questions.md).
