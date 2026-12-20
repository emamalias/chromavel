# Data Model

Three related models: the in-memory **document** (engine), the **project file format**, and the **server schema** (Phase 6). Detailed, normative definitions for the first two are in [SPEC-ENG-001](../specifications/engine/document-model.md) and [SPEC-ENG-004](../specifications/engine/project-file-format.md). This document gives the overall shape and the rules that keep them evolvable.

## Document model

```mermaid
classDiagram
    class Document {
        id: DocumentId
        revision: Revision
        name: String
        color_space: ColorSpace
        pages: Vec~PageId~
        assets: Map~AssetHash, AssetRef~
        nodes: Map~NodeId, Node~
    }
    class Page {
        id: PageId
        name: String
        children: Vec~NodeId~
    }
    class Node {
        id: NodeId
        name: String
        parent: ParentRef
        transform: Affine
        opacity: f32
        blend_mode: BlendMode
        visible: bool
        locked: bool
        mask: Option~Mask~
        effects: Vec~Effect~
        kind: NodeKind
        extensions: Map
    }
    class NodeKind {
        <<enumeration>>
        Artboard
        Group
        Shape
        Image
        Text
        Path
        Raster
        Adjustment
    }
    Document "1" --> "*" Page
    Document "1" --> "*" Node
    Page "1" --> "*" Node : children
    Node "1" --> "*" Node : children
    Node --> NodeKind
```

### Structure

- A **document** has ordered **pages**. Each page is an unbounded coordinate space.
- A page contains **nodes**. Top-level nodes are usually **artboards**; loose nodes on the pasteboard are allowed.
- From M3.13 a page also holds an ordered list of **guides**: each an ID, an axis and a position, changed by ops of their own ([ADR-028](technical-decisions.md#adr-028-guides-are-page-data-with-their-own-ops), [SPEC-EDT-011](../specifications/editor/rulers-guides-snapping.md)). Whether guides are shown or locked is editor state, not document data.
- **Artboards** and **groups** contain child nodes. Other kinds are leaves.
- Child order is back to front: the first child is drawn first.
- Every node has a stable `NodeId` (128-bit random, serialized as a string). IDs never change and are never reused; copies get new IDs.

### Node kinds

| Kind | Own data | Introduced |
| --- | --- | --- |
| `Artboard` | Size, background paint, clip content flag, export presets | M2.1 |
| `Group` | None (bounds derive from children) | M2.1 |
| `Shape` | Parametric geometry (rectangle with corner radii, ellipse, line, polygon, star), size, fill, stroke | M2.1, rendered M2.6 |
| `Image` | Asset hash, size, crop rectangle, adjustment stack | M2.1, rendered M2.5 |
| `Text` | Text content, style runs, box mode (auto-width, fixed-width, fixed-size), size, paragraph settings | M2.1, rendered M2.7 |
| `Path` | Bézier subpaths, fill rule, fill, stroke | M5.2 |
| `Adjustment` | Adjustment stack applied to the backdrop | M4.7 |
| `Raster` | Tile set reference, size | M8.1 |

"Background layer" from the feature list is the artboard's `background` paint rather than a node kind ([LY-05](../product/feature-inventory.md#b-layers-and-objects-ly)).

### Geometry conventions

| Convention | Rule |
| --- | --- |
| Units | Document pixels, `f64` in the model. A document-level `dpi` gives physical size for print presets. |
| Axes | X right, Y down. Angles clockwise in degrees in the UI, radians in the model. |
| Transform | A 2D affine matrix relative to the parent. Position, rotation, scale and skew are derived for display. |
| Size versus scale | Box-like nodes store an explicit `size`. Resizing changes `size`, not the transform's scale, so strokes, corner radii and font sizes are not distorted. Scale in the matrix appears only through explicit scaling or flips. |
| Bounds | Each node defines local geometry bounds and visual bounds (including stroke and effects). |
| Group bounds | Union of children; groups have no size of their own. |

### Paints, strokes, effects

| Type | Variants | Introduced |
| --- | --- | --- |
| `Paint` | `Solid` (MVP); `LinearGradient`, `RadialGradient` (M5.1); `Image` and `Pattern` (M5.9) | |
| `Stroke` | Paint, width, alignment (center, inside, outside), cap, join, miter limit, dash pattern | Solid center strokes in the MVP |
| `Effect` | Drop shadow, inner shadow, layer blur, background blur | M5.7 |
| `Mask` | Vector path, clip-to-below, raster | M5.10, M8.5 |
| `BlendMode` | Normal (MVP); the standard separable and non-separable modes (M4.4) | |

Colors are stored as four floating-point components with an explicit color space tag, sRGB in version 1.

### Assets

An asset is immutable binary content identified by the SHA-256 hash of its bytes. Documents hold `AssetRef { hash, media_type, byte_length, metadata }`. Benefits: natural deduplication, safe caching, cheap copies of documents, integrity checking. Details: [SPEC-AST-001](../specifications/assets/local-asset-store.md).

### Extensibility rules for the model

1. **Unknown data is preserved.** Fields and node kinds a build does not understand are kept verbatim on load and written back on save. An unknown node kind renders as a labeled placeholder.
2. **Namespaced identifiers.** Adjustments, effects and plugin data use identifiers such as `chromavel.adjust.exposure` or `com.example.plugin.thing`.
3. **`extensions` map.** Every node and the document have a map keyed by namespace for plugin and future data.
4. **Defaults are explicit.** A missing optional field has one documented default; writers omit defaults to keep files small.
5. **No derived data in the model.** Bounds, layouts, thumbnails and caches are recomputed.

## Project file format

A `.chromavel` file is a ZIP archive:

```text
example.chromavel
├── manifest.json          # format version, generator, document id, entry points
├── document.json          # the document model
├── assets/
│   ├── 3f2a…c1.jpg        # original bytes, named by SHA-256 hash
│   └── 9be0…7a.ttf
├── rasters/               # Phase 8: tiles for raster layers
│   └── <node-id>/<tile-hash>.png
└── thumbnail.png          # preview for file browsers and project lists
```

| Property | Rule |
| --- | --- |
| Self-contained | Everything needed to reopen is inside, except fonts and assets referenced by catalog identity ([OQ-15](open-questions.md#oq-15-font-embedding-in-project-files)) |
| Inspectable | JSON is UTF-8, stable key order, human-readable |
| Atomic save | Write to a temporary file, then rename or replace |
| Compression | Deflate for JSON; already-compressed assets are stored without recompression |
| Integrity | Asset file names are their hashes; readers verify on load |
| Media type | `application/vnd.chromavel+zip` (unregistered) |

### Versioning and migration

- `manifest.json` carries `format_version` (integer). Version 1 ships with the MVP.
- Each change to the schema that old readers cannot ignore increments the version and adds a **migration function** from the previous version, operating on the JSON tree before deserialization.
- Opening a file runs all migrations in sequence up to the current version.
- A file newer than the application is refused with a clear message ([NFR-63](../product/non-functional-requirements.md#reliability-and-data-safety)).
- Every released version has a fixture file in `tests/fixtures/format/`; a test opens every fixture with the current build.
- Until v1.0 the format may change in any release (always with migration). At v1.0 the format is declared stable: additive changes only within a major version. Policy: [release-strategy.md](../development/release-strategy.md#file-format-compatibility).

## Local storage (browser)

| Store | Contents |
| --- | --- |
| IndexedDB | The project index: the database `chromavel`, object store `projects`, one record per project with its name, times, size, artboard size, format version, asset hashes, thumbnail and save sequence ([SPEC-EDT-009](../specifications/editor/project-lifecycle.md) section 6) |
| Origin Private File System | Per project: `projects/<projectId>/document.json`; a shared `assets/` directory keyed by hash |
| `localStorage` | Application preferences (`apps/web/src/stores/preferences.ts`) |

The local layout mirrors the container so that "save as file" is a packaging step. Autosave rewrites only `document.json` and adds new assets. Unreferenced assets are collected when no local project references them. Limits and eviction: [OQ-17](open-questions.md#oq-17-browser-storage-limits).

## Server schema

Introduced in Phase 6. Conceptual model; column-level detail is defined in the M6.x specifications and SQL migrations.

```mermaid
erDiagram
    USER ||--o{ MEMBERSHIP : has
    ORGANIZATION ||--o{ MEMBERSHIP : has
    ORGANIZATION ||--o{ WORKSPACE : owns
    USER ||--o| WORKSPACE : "personal"
    WORKSPACE ||--o{ FOLDER : contains
    WORKSPACE ||--o{ PROJECT : contains
    FOLDER ||--o{ PROJECT : groups
    PROJECT ||--o{ PROJECT_VERSION : has
    PROJECT_VERSION }o--o{ ASSET_BLOB : references
    WORKSPACE ||--o{ LIBRARY_ASSET : contains
    LIBRARY_ASSET }o--|| ASSET_BLOB : "points to"
    LIBRARY_ASSET }o--o{ TAG : tagged
    WORKSPACE ||--o{ TEMPLATE : publishes
    TEMPLATE }o--|| PROJECT_VERSION : "snapshot of"
    PROJECT ||--o{ SHARE_LINK : has
    PROJECT ||--o{ COMMENT : has
    USER ||--o{ SESSION : has
    USER ||--o{ API_TOKEN : has
    WORKSPACE ||--o{ JOB : runs
    ORGANIZATION ||--o| PLAN_ASSIGNMENT : has
    WORKSPACE ||--o{ USAGE_COUNTER : tracks
    WORKSPACE ||--o{ AUDIT_EVENT : records
```

| Entity | Purpose | Notes |
| --- | --- | --- |
| `user` | Identity | Password hash or external identity; no credentials stored in plain form |
| `organization`, `membership` | Teams and roles | Roles: owner, admin, editor, viewer |
| `workspace` | Container for projects and assets | One personal workspace per user, many per organization |
| `project` | A design | Points to its current version |
| `project_version` | Immutable snapshot of `document.json` | Stored in object storage; row holds metadata and the list of asset hashes |
| `asset_blob` | One row per unique content hash | Reference-counted; bytes in object storage under the hash |
| `library_asset` | A workspace's named, taggable asset | Many library entries can share one blob |
| `template` | Published project snapshot with category and search metadata | |
| `share_link` | Capability link with role and expiry | Phase 9 |
| `comment` | Threaded, anchored to a node or position | Phase 9 |
| `job` | Background work with status and progress | Rendering, thumbnails, AI |
| `plan_assignment`, `usage_counter` | Entitlements and quotas | Subscription-ready, no payment data |
| `audit_event` | Security-relevant actions | |

Design rules:

- **Tenant isolation:** every workspace-scoped table carries `workspace_id`; every query filters on it; enforced in a shared data-access layer and tested ([security.md](security.md#authorization)).
- **Documents are opaque to SQL.** The server stores and versions `document.json` but does not query inside it. Search metadata (name, text content, tags) is extracted by a job.
- **Immutable versions.** Saving creates a new version; old versions are pruned by retention policy. This gives version history (CO-05) without extra machinery.
- **Content-addressed assets** are shared across projects in a workspace and reference-counted for garbage collection. Deduplication never crosses workspaces unless the operator enables it, to avoid leaking the existence of content between tenants.
- **Identifiers** are UUID version 7 (time-ordered) for rows.

## How the three models relate

| Concept | Engine | File | Server |
| --- | --- | --- | --- |
| Document | `Document` struct | `document.json` | `project_version` blob |
| Asset | `AssetRef` + bytes from host | `assets/<hash>` | `asset_blob` + object |
| Project metadata | `DocumentInfo` | `manifest.json` | `project` row |
| Thumbnail | Rendered on demand | `thumbnail.png` | Object produced by a job |
