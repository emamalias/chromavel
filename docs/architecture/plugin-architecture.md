# Plugin Architecture

How Chromavel is extended. Decision: [ADR-015](technical-decisions.md#adr-015-three-tier-extension-model). Third-party plugins ship in Phase 12; the extension points they rely on exist from the MVP because built-in features use them.

## Goals

1. Built-in and third-party features use the same extension points.
2. A plugin cannot corrupt a document, crash the editor, read data it was not granted, or reach the network without permission.
3. Everything a plugin changes is undoable and visible to collaboration.
4. Documents remain openable when a plugin is missing.
5. Simple extensions (a filter preset, a template pack) need no code.

## Three tiers

```mermaid
flowchart LR
    T1["Tier 1<br/>Built-in registries<br/>(Rust traits, compiled in)"] --> T2["Tier 2<br/>Declarative packs<br/>(data, no code)"] --> T3["Tier 3<br/>Sandboxed code plugins<br/>(WebAssembly + optional UI)"]
```

| Tier | What | Trust | Available |
| --- | --- | --- | --- |
| 1 | Rust implementations registered at startup | Full; part of the build | M2.3 onward |
| 2 | Packs of templates, presets, lookup tables, palettes, fonts, icons, shader filters | Data only; validated | M12.1 |
| 3 | Code plugins with a manifest and permissions | Untrusted; sandboxed | M12.2 |

## Tier 1: registries

Defined in [rust-engine-architecture.md](rust-engine-architecture.md#registries).

| Extension point | Trait | Contributes |
| --- | --- | --- |
| Tool | `Tool` | Input handling, overlay, cursor |
| Adjustment | `AdjustmentDef` | Parameters and shader passes |
| Effect | `EffectDef` | Parameters and passes around node content |
| Importer | `Importer` | Bytes → document or nodes, with an import report |
| Exporter | `Exporter` | Document or selection → bytes, with options schema |
| Command | `CommandResolver` | Intent → transaction |
| Node kind | `NodeKindDef` | Data schema, bounds, hit testing, content production |
| Asset provider (server) | `AssetProvider` | Search and fetch from external sources |
| AI provider (server and client) | `AiProvider` | Capabilities and task execution ([SPEC-AI-001](../specifications/ai/provider-abstraction.md)) |

Rules that keep this tier plugin-ready:

- Every registered item has a namespaced ID and a **parameter schema**; generic UI is generated from schemas.
- Registered items are pure with respect to the document: they return ops or pixels, never mutate.
- Core code must not special-case a built-in ID. If it needs to, the extension point is missing a capability.

## Tier 2: declarative packs

A pack is an archive with a manifest and data files:

```json
{
  "id": "com.example.film-looks",
  "name": "Film Looks",
  "version": "1.2.0",
  "license": "CC-BY-4.0",
  "contributes": {
    "presets": ["presets/*.json"],
    "luts": ["luts/*.cube"],
    "templates": ["templates/*.chromavel"],
    "palettes": ["palettes/*.json"],
    "fonts": ["fonts/*.ttf"],
    "filters": ["filters/*.json"]
  }
}
```

| Contribution | Content | Validation |
| --- | --- | --- |
| Presets | Named adjustment stacks | Schema; referenced adjustments must exist |
| Lookup tables | Color lookup tables | Size and format |
| Templates | Project files with metadata | Same checks as any imported project |
| Palettes, fonts, icons | Assets with license metadata | Type sniffing, license field required |
| Shader filters | A WGSL fragment function plus a parameter schema | Parsed and validated with `naga`; restricted to a fixed entry signature; no resource access beyond the provided inputs; complexity limits |

Shader filters give authors real power with a small attack surface: the shader runs on the GPU with only the textures and uniforms the engine binds. Denial of service through heavy shaders is mitigated by limits and by the ability to disable a pack.

## Tier 3: code plugins

### Structure

```mermaid
flowchart TB
    subgraph Host["Chromavel (engine worker)"]
        API["Plugin host API<br/>capability-checked"]
        Session
    end
    subgraph Sandbox1["Logic sandbox"]
        Wasm["Plugin WebAssembly module"]
    end
    subgraph Sandbox2["UI sandbox (optional)"]
        Frame["Sandboxed iframe<br/>plugin's own HTML/JS"]
    end
    Wasm <-->|"host calls<br/>(typed interface)"| API
    API --> Session
    Frame <-->|"postMessage<br/>(structured, validated)"| Wasm
```

- **Logic** runs as a WebAssembly module with no ambient authority: no file system, no network, no DOM. It can only call the host API it was granted.
- **UI**, if any, runs in a sandboxed iframe on a separate origin with a strict content security policy, communicating only by messages relayed through the host.
- The same plugin runs natively (desktop, server automation) under `wasmtime` and in browsers. The exact runtime and interface technology is [OQ-11](open-questions.md#oq-11-plugin-runtime).

### Manifest and permissions

```json
{
  "id": "com.example.qr-code",
  "name": "QR Code",
  "version": "0.3.0",
  "api": "1",
  "entry": "plugin.wasm",
  "ui": "ui/index.html",
  "permissions": ["document:read-selection", "document:write", "ui:panel"],
  "contributes": {
    "commands": [{ "id": "insert", "title": "Insert QR code" }],
    "panels": [{ "id": "main", "title": "QR Code" }]
  }
}
```

| Permission | Grants |
| --- | --- |
| `document:read-selection` | Read properties of selected nodes |
| `document:read` | Read the whole document |
| `document:write` | Submit transactions |
| `assets:read` | Read pixel data of assets and rendered nodes |
| `assets:write` | Add assets |
| `ui:panel`, `ui:dialog` | Show plugin UI |
| `network:<origin>` | Fetch from a declared origin, through the host |
| `storage` | Per-plugin key-value storage |
| `clipboard` | Read or write the clipboard on user gesture |

Users (or workspace administrators) approve permissions at installation. Network access is always per-origin and proxied so the host can enforce it.

### Host API principles

- **Read through snapshots, write through transactions.** A plugin receives serializable node data and submits a list of ops. The engine validates and applies them as one transaction with `Origin::Plugin(id)`, so the edit is undoable and attributed.
- **Asynchronous and budgeted.** Calls are asynchronous; a plugin invocation has time and memory limits and can be terminated.
- **Versioned.** The manifest declares an API version; the host supports the current and previous major versions.
- **Events.** Plugins may subscribe to selection and document change notifications within their read permission.
- **No direct rendering access.** Plugins that generate imagery return pixel buffers or nodes; they do not draw on the canvas. Custom rendering is offered only through shader filters.

### What plugins can contribute

| Contribution | Notes |
| --- | --- |
| Commands | Appear in menus and the command palette |
| Panels and dialogs | Sandboxed UI |
| Generators | Produce nodes or images (for example charts, codes, patterns) |
| Importers and exporters | Bytes in, document data out, and the reverse |
| Asset sources | Search external libraries with a declared network origin |
| AI providers | Implement the provider interface for a service |
| Pixel filters on the CPU | Receive tiles, return tiles; slower than shader filters |

Interactive canvas tools from third parties are deferred: a tool needs low-latency input and overlay drawing across the sandbox boundary, which should be designed after the basic plugin system has real usage.

## Documents and missing plugins

- Plugin-specific data is stored under the plugin's namespace in `extensions` ([data-model.md](data-model.md#extensibility-rules-for-the-model)).
- A node or adjustment contributed by a missing plugin is preserved, shown as unavailable, and rendered using a **baked fallback** when one was stored (a cached raster of the last result) or as pass-through otherwise.
- Files never embed plugin code.

## Distribution and management

| Aspect | Plan |
| --- | --- |
| Packaging | Single archive with manifest, module, UI assets, license |
| Installation scope | Per user locally; per workspace on a server, controlled by administrators |
| Registry | A curated index (Phase 12, [M12.3](../roadmap/phase-12-desktop-and-ecosystem.md)); self-hosted instances can point to their own or disable it |
| Integrity | Archive hash pinned at install; optional publisher signatures |
| Updates | Explicit; permission changes require new approval |
| Removal | Disables contributions; documents keep data and fallbacks |

## Preparing in earlier phases

To avoid retrofitting, the following hold from Phase 2:

- [ ] All built-in tools, adjustments, effects, importers, exporters and commands go through registries.
- [ ] All IDs are namespaced strings.
- [ ] Parameter schemas drive generic UI.
- [ ] Ops and transactions are serializable and carry an origin.
- [ ] Unknown data round-trips.

These are enforced through acceptance criteria in the relevant milestones and through [coding-standards.md](../development/coding-standards.md).
