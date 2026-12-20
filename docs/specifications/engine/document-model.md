# SPEC-ENG-001 — Document Model

| | |
| --- | --- |
| **Status** | Implemented (2026-12-16, M2.1) |
| **Milestone** | [M2.1](../../roadmap/phase-02-core-engine.md#m21--document-model) |
| **Features** | LY-01 – LY-09 (data side), ED-01, ED-02 (data side) |
| **Priority** | P0 |
| **Owner crates and packages** | `chromavel-core` |
| **Last updated** | 2026-12-16 |

## 1. Feature overview

Defines the in-memory representation of a design: document, pages, nodes and their properties, with the invariants that every other part of the engine relies on. This specification covers data and read-only queries. Mutation is [SPEC-ENG-002](operations-and-history.md); serialization is [SPEC-ENG-004](project-file-format.md); rendering is [SPEC-RND-001](../rendering/compositor.md).

Out of scope for version 1 of the model: paths, raster layers, adjustment layers, gradients, effects, masks, blend modes other than normal. Properties that later milestones introduce (page guides in M3.13, image crop in M4.3, image adjustments in M4.1, text style runs in M5.5, stroke alignment and dashes in M5.1) are not defined here. They are added by those milestones as additive fields with defaults, which the [file format compatibility rules](../../development/release-strategy.md#file-format-compatibility) allow without restructuring.

## 2. User stories

- **US-1:** As an engine developer, I want a single authoritative data structure for designs so that rendering, editing, saving and plugins agree on what a document is.
- **US-2:** As a contributor adding a node kind, I want to add it without modifying unrelated code.
- **US-3:** As a user, I want files created today to open in future versions, including data my version does not understand.

## 3. Functional requirements

| ID | Requirement |
| --- | --- |
| FR-1 | A document must contain an ordered list of pages; a new document has exactly one page. |
| FR-2 | A page must contain an ordered list of top-level nodes of any kind. |
| FR-3 | Nodes of kind `Artboard` and `Group` must be able to contain ordered children; an `Unknown` node keeps the children it was loaded with; all other kinds are leaves. |
| FR-4 | Artboards must only appear as top-level nodes of a page (no nested artboards in version 1). |
| FR-5 | Every node must have a unique, immutable `NodeId`; every page a unique, immutable `PageId`. |
| FR-6 | Every node must have the common properties in section 6 with the stated defaults. |
| FR-7 | The model must provide: lookup by ID, parent, children, ancestors, descendants (pre-order, back-to-front), containing artboard, containing page. |
| FR-8 | The model must compute for any node: local-to-parent transform, local-to-page transform, local geometry bounds, and page-space axis-aligned visual bounds, by the rules in [Bounds](#bounds). |
| FR-9 | Group bounds must be the union of the bounds of visible children; a group with no visible children that have bounds has no bounds. |
| FR-10 | `Document::validate()` must check every invariant in section 6 and return all violations. |
| FR-11 | The model must hold, opaquely, node kinds and object members it does not understand, at document, page and node level, so that the loader ([SPEC-ENG-004](project-file-format.md), M2.8) can return them unchanged on save. |
| FR-12 | Documents must be comparable for structural equality (used by tests and undo verification). |

## 4. Technical requirements

| ID | Requirement |
| --- | --- |
| TR-1 | No dependency on `wgpu`, I/O, time, randomness sources other than an injected ID generator, or platform APIs. |
| TR-2 | Compiles for `wasm32-unknown-unknown` and native targets with identical behavior. |
| TR-3 | Node lookup by ID is O(1) expected; child access is O(1); bounds and world transform for one leaf node are O(depth). |
| TR-4 | A full bounds pass (visual bounds of every node) on a 10,000-node document completes in under 5 ms in a native release build. |
| TR-5 | Iteration order of any API that returns multiple nodes, pages or violations is deterministic (never hash-map order). |
| TR-6 | All public items are documented; no `unsafe`. |

## 5. Architecture considerations

- Position in the system: [data-model.md](../../architecture/data-model.md#document-model), [rust-engine-architecture.md](../../architecture/rust-engine-architecture.md).
- Decision: [ADR-007](../../architecture/technical-decisions.md#adr-007-node-tree-with-stable-ids-mutated-only-by-reversible-ops).
- Fields are not public. External code reads through accessors and changes the document only through ops (M2.2), so the visibility boundary enforces the central rule of the architecture. Constructors for detached values (a `Node`, a `Paint`) are public, because commands build them to put into ops; a `Document` itself is changed only by `Document::apply`.
- Storage is a map from `NodeId` to `Node`, with parent and child links stored on nodes. A separate insertion-ordered structure is not needed because order lives in child lists. The maps use a fixed, non-random hasher, and no public API exposes map iteration order (TR-5).
- Node kind data is an enum for built-in kinds plus an `Unknown` variant holding raw data. Third-party node kinds (Phase 12) are a later extension and must not be designed here beyond not being precluded.
- **Opaque values.** Unknown kinds, unknown members and `extensions` hold `serde_json::Value`. `chromavel-io` parses `document.json` with `serde_json` (M2.8), so preserved data stays in the parser's own representation and no conversion layer exists. `serde_json` performs no I/O. Its default map is ordered by key, so preserved members are written back in sorted key order: equal as JSON, not byte for byte.
- **Text bounds.** A text node's extent comes from text layout (`chromavel-text`, M2.7), which `chromavel-core` must not depend on. Layout results are derived data, which [SPEC-COL-001](../collaboration/collaboration-readiness.md) FR-17 keeps out of the document. Bounds queries therefore take a `TextExtents` provider that returns a text node's laid-out size, if known. In M2.1 and in tests, a fixed implementation supplies it; from M2.7 the engine implements it over its layout cache. See open question 3.
- **Geometry.** Polygon and star vertex positions follow [SPEC-VEC-001](../vector/basic-shapes.md) section 6. `chromavel-core` computes them for bounds; the same function later serves hit testing and rasterization input.
- Collaboration readiness constraints: [SPEC-COL-001](../collaboration/collaboration-readiness.md). In this milestone: IDs are 128-bit values from an injected generator (FR-1 there), and editor state (selection, viewport, tool) has no place in the document (FR-10 there).

## 6. Data structures

```rust
// Illustrative; names are normative, exact field types may be refined.

pub struct NodeId(u128);          // random 128-bit; Display and parse as 32 lowercase hex chars
pub struct PageId(u128);          // same
pub struct DocumentId(u128);      // same

pub trait IdGenerator { fn next_id(&mut self) -> u128; }
// Production: random, seeded from the Host (chromavel-engine). Tests: SequentialIds, from 1.

pub struct Document {
    id: DocumentId,
    name: String,
    color_space: ColorSpace,      // Srgb only in v1
    dpi: f64,                     // default 96.0; informational; > 0
    pages: Vec<PageId>,           // order of pages
    page_data: Map<PageId, Page>,
    nodes: Map<NodeId, Node>,
    assets: BTreeMap<AssetHash, AssetRef>,
    extensions: ExtensionMap,
    unknown: UnknownMembers,
}

pub struct Page {
    id: PageId,
    name: String,
    children: Vec<NodeId>,        // back to front
    guides: Vec<Guide>,           // from M3.13 (SPEC-EDT-011 section 6); empty by default
    extensions: ExtensionMap,
    unknown: UnknownMembers,
}

pub enum ParentRef { Page(PageId), Node(NodeId) }

pub struct Node {
    id: NodeId,
    name: String,
    parent: ParentRef,
    transform: Affine,            // local-to-parent, 2x3, f64; default identity
    opacity: f32,                 // 0.0..=1.0, default 1.0
    blend_mode: BlendMode,        // only Normal in v1; M4.4 adds the other modes
    visible: bool,                // default true
    locked: bool,                 // default false
    kind: NodeKind,
    extensions: ExtensionMap,
    unknown: UnknownMembers,
}

pub enum NodeKind {
    Artboard(ArtboardData),
    Group(GroupData),
    Shape(ShapeData),
    Image(ImageData),
    Text(TextData),
    Unknown(UnknownKind),         // preserved verbatim
}

pub struct ArtboardData {
    size: Size,                   // > 0 in both dimensions
    background: Option<Paint>,    // None = transparent; default solid white
    clip_content: bool,           // default true
    children: Vec<NodeId>,
}

pub struct GroupData { children: Vec<NodeId> }

pub struct ShapeData {
    geometry: ShapeGeometry,
    size: Size,                   // >= 0; Line uses width as length, height 0
    fill: Option<Paint>,
    stroke: Option<Stroke>,
}

pub enum ShapeGeometry {
    Rectangle { corner_radii: [f64; 4] },        // tl, tr, br, bl; each >= 0
    Ellipse,
    Line,
    Polygon { sides: u32 },                       // 3..=64
    Star { points: u32, inner_ratio: f64 },       // 3..=64, 0.05..=0.95
}

pub struct ImageData {
    asset: AssetHash,
    size: Size,                   // displayed size in local units, >= 0
    adjustments: Vec<AdjustmentInstance>, // from M4.1 (SPEC-IMG-001 section 6); empty by default
}

pub struct TextData {
    content: String,
    style: TextStyle,             // single style in v1; runs added in M5.5
    box_mode: TextBoxMode,        // AutoWidth | FixedWidth { width }   (width > 0)
    align: TextAlign,             // Start | Center | End | Justify; default Start
}

pub struct TextStyle {            // fields and ranges as in SPEC-TYP-001 section 6
    family: String,               // requested family name, kept even if missing
    weight: u16,                  // 100..=900, default 400
    italic: bool,                 // default false
    size: f64,                    // 1.0..=2000.0, default 32.0
    fill: Paint,                  // default solid black
}

pub struct UnknownKind {
    kind: String,                 // the unrecognized `kind` tag
    data: Map<String, Value>,     // all members except the common ones and `children`
    children: Vec<NodeId>,        // nodes loaded from its `children` member, if any
}

pub type ExtensionMap = BTreeMap<String, Value>;   // namespace -> plugin or future data
pub type UnknownMembers = BTreeMap<String, Value>; // members this build does not know
// Value is serde_json::Value (section 5).

pub struct AssetHash([u8; 32]);   // SHA-256 of the bytes
pub struct AssetRef {             // name and image added by SPEC-AST-001 in M2.5
    hash: AssetHash,
    media_type: String,
    byte_length: u64,
    name: Option<String>,         // original file name; omitted when absent
    image: Option<ImageMeta>,     // oriented size, alpha, orientation, profile; omitted when absent
}

pub enum Paint { Solid(Color) }   // gradients M5.1, image/pattern M5.9
pub struct Color { r: f32, g: f32, b: f32, a: f32 } // sRGB, non-premultiplied, 0..=1

pub struct Stroke {
    paint: Paint,
    width: f64,                   // >= 0
    cap: LineCap,                 // Butt | Round | Square; default Butt
    join: LineJoin,               // Miter | Round | Bevel; default Miter
    miter_limit: f64,             // >= 1, default 4.0
    // alignment and dashes arrive in M5.1; v1 is center-aligned, solid
}

pub struct Limits { max_depth: usize, max_nodes: usize } // defaults 64 and 100,000
```

`Affine`, `Rect`, `Size` and `Point` are `kurbo`'s types, re-exported. `Affine` coefficients `[a, b, c, d, e, f]` are the column-major order used by the file format.

### Defaults for new nodes

The model provides constructors that fill every property with the defaults in this section and the `default` comments above. Names are given by the caller: the table below is what command resolvers produce, not something the model does.

| Kind | Defaults |
| --- | --- |
| Artboard | Name "Artboard N"; white background; `clip_content` true |
| Group | Name "Group N" |
| Shape | Name from geometry ("Rectangle N"); fill mid-gray `#D9D9D9`; no stroke; lines have no fill and a 2 px black stroke |
| Image | Name from the source file name without extension |
| Text | Name mirrors the first 30 characters of content unless renamed by the user |

Auto-generated names use the lowest unused number per kind within the page. Naming is performed by command resolvers, not by the model. The words ("Artboard", "Group") are display text, so the client sends them, localized, as base names, and the resolver adds the number ([SPEC-ENG-003](engine-bridge.md) FR-13).

### Bounds

A node's **geometry bounds** are in its local space and exclude stroke. Its **visual bounds** are a page-space axis-aligned rectangle that contains everything the node paints. Bounds are `Option<Rect>`: `None` means the node has no extent, which is different from a zero-area rectangle (a zero-size shape still has a position). Unions ignore `None`.

| Kind | Geometry bounds (local) | Visual bounds (page space) |
| --- | --- | --- |
| Shape: rectangle, ellipse, line | `(0, 0, w, h)` | Local rectangle grown by the stroke extent `e`, transformed to page space, then its axis-aligned box |
| Shape: polygon, star | Bounding box of the vertices (SPEC-VEC-001) | As above |
| Image | `(0, 0, w, h)` | Geometry bounds transformed to page space, then its axis-aligned box |
| Text | `(0, 0, w, h)` of the size from `TextExtents`; `None` when it has none | As image |
| Artboard | `(0, 0, w, h)` | Its transformed rectangle; when `clip_content` is false, united with the visual bounds of its visible children |
| Group | Union of the visible children's bounds in group space | Union of the visible children's visual bounds |
| Unknown | Union of its visible children's bounds, as for a group | As for a group |

Stroke extent `e`: no stroke or zero width gives 0. Otherwise `e` is half the width, multiplied by `miter_limit` for polygons and stars with miter joins (a conservative bound on miter spikes, as in SPEC-VEC-001). For lines, `e` applies to both axes, which is exact for round and square caps and conservative for butt caps.

Visual bounds of a rotated or skewed node are the box around its transformed local rectangle, so they can be larger than the painted area (for example a rotated ellipse). Exact containment tests are hit testing (M2.9). A node's own bounds do not depend on its `visible` flag; only unions skip hidden children. Opacity 0 counts as visible.

### Invariants

| # | Invariant |
| --- | --- |
| I-1 | Every ID in any child list exists in `nodes`, and that node's `parent` points back to the owner of the list. |
| I-2 | Every node appears in exactly one child list. (A duplicated ID can only show up this way, because a map holds each key once.) |
| I-3 | The parent relation has no cycles. |
| I-4 | Only artboards, groups and unknown kinds have children. |
| I-5 | Artboards are direct children of a page. |
| I-6 | Every floating-point value is finite and within ±1e9. Sizes, stroke widths and corner radii are non-negative; artboard sizes, `dpi` and fixed text widths are positive; `opacity` and color components are within 0 to 1; `miter_limit` is at least 1; polygon sides, star points, star inner ratio, text weight and text size are within the ranges in section 6. |
| I-7 | Every transform is invertible with a finite inverse. Zero size is expressed by `size`, never by a singular transform. |
| I-8 | Every `AssetHash` referenced by a node has an entry in `assets`. |
| I-9 | The document has at least one page. |
| I-10 | Tree depth does not exceed `max_depth` (a top-level node has depth 1); the node count does not exceed `max_nodes`. |
| I-11 | `pages` lists every key of `page_data` exactly once, and nothing else. |
| I-12 | Every image's adjustment stack has the structure of [SPEC-IMG-001](../image-processing/adjustment-pipeline.md) FR-15: at most 64 instances, at most 64 parameters per instance, parameter names of 1 to 64 bytes (IDs are valid by construction). From M4.1. |
| I-13 | On every page, guide IDs are distinct, there are at most 1,000 guides, and every position is finite and at most 1e9 in magnitude ([SPEC-EDT-011](../editor/rulers-guides-snapping.md) FR-17). From M3.13. |

**File-format impact:** defines version 1 ([SPEC-ENG-004](project-file-format.md)).

## 7. API or engine interfaces

Read-only API of `chromavel-core` (mutation is specified in SPEC-ENG-002):

| Interface | Kind | Description |
| --- | --- | --- |
| `Document::new(ids: &mut dyn IdGenerator, name, first_page_name)` | Constructor | One empty page, no nodes |
| `Document::pages() -> &[PageId]`, `page(id) -> Option<&Page>` | Query | Pages in order |
| `Document::node(id) -> Option<&Node>`, `node_count()` | Query | Lookup |
| `Document::parent(id) -> Option<ParentRef>` | Query | Parent of a node |
| `Document::children(parent: ParentRef) -> &[NodeId]` | Query | Back-to-front order; empty for leaves and unknown IDs |
| `Document::ancestors(id)`, `descendants(id)` | Query | Deterministic iterators: ancestors nearest first; descendants in back-to-front pre-order, excluding the node itself |
| `Document::artboard_of(id) -> Option<NodeId>` | Query | Containing artboard (an artboard is its own) |
| `Document::page_of(id) -> Option<PageId>` | Query | Containing page |
| `Node` accessors, including `transform()` | Query | Local-to-parent transform and every other field |
| `Document::local_to_page(id) -> Option<Affine>` | Query | Product of ancestor transforms |
| `Document::geometry_bounds(id, &dyn TextExtents) -> Option<Rect>` | Query | Local, excludes stroke ([Bounds](#bounds)) |
| `Document::visual_bounds(id, &dyn TextExtents) -> Option<Rect>` | Query | Page-space box, includes stroke |
| `TextExtents::text_size(id) -> Option<Size>` | Trait | Laid-out size of a text node; `NoTextExtents` returns `None` |
| `Document::validate()`, `validate_with(&Limits)` | Query | All invariants; `Result<(), ValidationError>` |
| `IdGenerator`, `SequentialIds` | Trait, test type | Injected source of new IDs |
| `ArtboardData::with_children`, `GroupData::with_children`, `UnknownKind::with_children` | Constructor | A container with its child list, for building a whole subtree to insert with `InsertSubtree` (T-0130) |

Queries given an ID that does not exist return `None` or an empty slice; they never panic.

| Code | When |
| --- | --- |
| `document.invalid` | Validation fails; `ValidationError` carries every `Violation` (invariant number, affected node or page, detail), in tree order and then by ID |

## 8. UI requirements

Not applicable. The model has no UI; it is surfaced through view models defined in [SPEC-ENG-003](engine-bridge.md).

## 9. Edge cases

| Case | Expected behavior |
| --- | --- |
| Zero-width or zero-height shape | Valid; bounds are degenerate but present; rendering draws the stroke only (a zero-size rectangle with a stroke is a dot or line) |
| Negative scale in transform (flip) | Valid; bounds computed correctly; `size` stays non-negative |
| Empty group | Valid; no bounds; not hit-testable; shown in the layers panel |
| Group whose children are all hidden | Valid; no bounds |
| Node partly or fully outside its artboard | Valid; clipped at render time if `clip_content` |
| Loose node on the pasteboard (no artboard) | Valid; rendered unclipped; `artboard_of` returns `None` |
| Text with empty content | Valid in the model; removal of empty text nodes is an editing rule in SPEC-TYP-002 |
| Text node not yet laid out | Valid; `TextExtents` returns `None`, so it has no bounds |
| Unknown node kind with children | Children are preserved and remain in the tree; the unknown node renders as a placeholder |
| Extremely large coordinates | Finite values accepted up to ±1e9; beyond that validation fails (I-6) |
| Asset entry present but bytes unavailable | Valid model; rendering shows a missing-asset placeholder and `DocumentInfo` reports it |

## 10. Testing scenarios

| ID | Level | Scenario | Covers |
| --- | --- | --- | --- |
| T-1 | Unit | Bounds of each shape geometry, with and without stroke, including miter joins and line caps | FR-8 |
| T-2 | Unit | `local_to_page` and visual bounds through nested rotated, scaled and flipped groups | FR-8 |
| T-3 | Unit | Group bounds with hidden children and with no children; artboard bounds with and without `clip_content`; text with and without extents | FR-9 |
| T-4 | Unit | Each invariant violated in isolation is reported with its number; several violations are all reported, in a deterministic order | FR-10, TR-5 |
| T-5 | Property | Randomly generated valid trees pass `validate()` | FR-1 – FR-6, FR-10 |
| T-6 | Property | Descendant iteration visits each node once in back-to-front pre-order | FR-7, TR-5 |
| T-7 | Performance | Full bounds pass on 10,000 nodes within budget, in a release build | TR-4 |
| T-8 | Build | Crate builds for the WebAssembly target and with documentation warnings denied | TR-2, TR-6 |
| T-9 | Unit | ID display and parse round trip as 32 lowercase hex characters; sequential generator; malformed IDs are rejected (SPEC-COL-001 T-1) | FR-5 |
| T-10 | Unit | Unknown kinds, unknown members and extensions are kept and compare equal | FR-11, FR-12 |

## 11. Acceptance criteria

- [x] All types in section 6 exist with the stated fields and defaults.
- [x] Mutable state is not publicly writable from outside `chromavel-core`.
- [x] `validate()` detects every invariant violation in tests T-4.
- [x] Bounds and transforms match hand-computed values in tests T-1 – T-3.
- [x] Property tests T-5 and T-6 pass in CI.
- [x] The full bounds pass on 10,000 nodes completes in under 5 ms (T-7).
- [x] The crate compiles for `wasm32-unknown-unknown` and native targets, and `cargo doc` builds without warnings (T-8).
- [x] The crate has no dependencies outside the list in section 12.

## 12. Dependencies

| Kind | Item |
| --- | --- |
| Requires | M1.1 |
| Requires (decisions) | ADR-007 (accepted) |
| Third-party libraries | `kurbo` (geometry; MIT OR Apache-2.0), `serde_json` (opaque values only; MIT OR Apache-2.0), `thiserror` (MIT OR Apache-2.0); `serde` (MIT OR Apache-2.0), whose derives on the model types carry the op format of SPEC-ENG-002 (M2.2). Test-only: `proptest` (MIT OR Apache-2.0) |
| Enables | SPEC-ENG-002, SPEC-ENG-004, SPEC-RND-001, hit testing |

## 13. Implementation checklist

- [x] 1. ID types with display and parsing, `IdGenerator` trait, sequential test generator (T-9).
- [x] 2. Geometry primitives: re-export `kurbo` types (`Affine`, `Rect`, `Size`, `Point`); `Color`, `Paint`, `Stroke`.
- [x] 3. `Node`, `NodeKind` and per-kind data with defaults and accessors; `AssetHash`, `AssetRef`.
- [x] 4. `Document`, `Page`, storage and lookup; crate-private construction helpers for tests.
- [x] 5. Tree queries (parent, children, ancestors, descendants, artboard, page) with deterministic order.
- [x] 6. Transforms and bounds per kind, `TextExtents`; group bounds (T-1 – T-3).
- [x] 7. `validate()` with all invariants and violation reporting (T-4).
- [x] 8. `Unknown` kind, `ExtensionMap` and unknown members as opaque preserved values (T-10).
- [x] 9. Structural equality; proptest generators for valid documents, reused by later specifications (T-5, T-6).
- [x] 10. Documentation pass; performance test (T-7); WebAssembly build (T-8); update this specification's status and the milestone.

## Open questions

| # | Question | Needed by | Resolution |
| --- | --- | --- | --- |
| 1 | Should `name` uniqueness be encouraged for automation (J8), or should automation address nodes by a separate optional `key` property? | M12.5 | Resolved in T-0040: no `key` in version 1. An optional field with a default is an additive change that needs no format version bump, so M12.5 adds it when its specification defines how it is used |
| 2 | Is `f32` sufficient for colors when wide gamut arrives ([OQ-09](../../architecture/open-questions.md#oq-09-color-management-beyond-srgb))? | v1.0 format freeze | Open |
| 3 | Where does a text node's size come from? [SPEC-TYP-001](../typography/text-foundation.md) section 5 stores the last computed size in the model, written by a system-origin transaction, which conflicts with SPEC-COL-001 FR-17 (no derived data written by ops) | M2.1 (bounds) | Resolved in T-0040 by the maintainer: bounds queries take a `TextExtents` provider (section 5); the model stores no layout result; SPEC-TYP-001 section 5 changes when it is approved (T-0051) |
| 4 | How are unknown members inside known nested values (a paint, a stroke, a text style) and unknown variants of known enumerations (a newer paint type) preserved? This specification preserves unknown data at document, page and node level only | M2.8 | Open; decide with SPEC-ENG-004 |

## Change log

| Date | Change |
| --- | --- |
| 2026-12-15 | Created |
| 2026-12-16 | Reviewed against the spike results and SPEC-COL-001 (T-0040). Deferred page guides, image crop and adjustments, and blend modes other than normal to the milestones that introduce them. Added `TextStyle` fields, unknown members, `AssetRef` fields for M2.1, `Limits`, a bounds section with `Option<Rect>` bounds and the `TextExtents` provider, invariant I-11 and clarified I-6, I-7 and I-10. Added `parent`, `page_of`, `pages` and `validate_with`. Added tests T-9 and T-10 and the performance and build criteria from M2.1. Chose `serde_json::Value` for opaque data. Resolved open question 1; added 3 and 4 |
| 2026-12-16 | Approved by the maintainer; open question 3 resolved with the `TextExtents` provider |
| 2026-12-16 | Implemented in M2.1 (T-0108 – T-0117); every acceptance criterion verified. The node and page maps use an unkeyed ID hasher for speed (TD-31) |
| 2026-12-16 | Defaults for new nodes: base names come from the client and resolvers add the number (SPEC-ENG-003 FR-13, T-0044); no change to the model |
| 2026-12-16 | API: `with_children` on the container kinds, so a subtree can be built outside `chromavel-core` (T-0130, M2.3) |
| 2026-12-16 | `AssetRef` gains the optional `name` and `image` (`ImageMeta`) members of SPEC-AST-001, additive within version 1 (T-0151, M2.5) |
| 2026-12-20 | `ImageData.adjustments` and invariant I-12 for the adjustment stack of [SPEC-IMG-001](../image-processing/adjustment-pipeline.md), additive within version 1 (T-0245, M4.1) |
| 2026-12-20 | `Page.guides` (`Guide`, `GuideId`, `GuideAxis`), `Page::guides`, `Document::guide` and invariant I-13 for the guides of [SPEC-EDT-011](../editor/rulers-guides-snapping.md) (ADR-028), additive within version 1 (T-0256, M3.13) |
