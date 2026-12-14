# SPEC-ENG-001 — Document Model

| | |
| --- | --- |
| **Status** | Draft |
| **Milestone** | [M2.1](../../roadmap/phase-02-core-engine.md#m21--document-model) |
| **Features** | LY-01 – LY-09 (data side), ED-01, ED-02 (data side) |
| **Priority** | P0 |
| **Owner crates and packages** | `chromavel-core` |
| **Last updated** | 2026-12-15 |

## 1. Feature overview

Defines the in-memory representation of a design: document, pages, nodes and their properties, with the invariants that every other part of the engine relies on. This specification covers data and read-only queries. Mutation is [SPEC-ENG-002](operations-and-history.md); serialization is [SPEC-ENG-004](project-file-format.md); rendering is [SPEC-RND-001](../rendering/compositor.md).

Out of scope for version 1 of the model: paths, raster layers, adjustment layers, gradients, effects, masks, blend modes other than normal. The model reserves their place so they can be added without restructuring.

## 2. User stories

- **US-1:** As an engine developer, I want a single authoritative data structure for designs so that rendering, editing, saving and plugins agree on what a document is.
- **US-2:** As a contributor adding a node kind, I want to add it without modifying unrelated code.
- **US-3:** As a user, I want files created today to open in future versions, including data my version does not understand.

## 3. Functional requirements

| ID | Requirement |
| --- | --- |
| FR-1 | A document must contain an ordered list of pages; a new document has exactly one page. |
| FR-2 | A page must contain an ordered list of top-level nodes of any kind. |
| FR-3 | Nodes of kind `Artboard` and `Group` must be able to contain ordered children; all other kinds are leaves. |
| FR-4 | Artboards must only appear as top-level nodes of a page (no nested artboards in version 1). |
| FR-5 | Every node must have a unique, immutable `NodeId`. |
| FR-6 | Every node must have the common properties in section 6 with the stated defaults. |
| FR-7 | The model must provide: lookup by ID, parent, children, ancestors, descendants (pre-order, back-to-front), containing artboard, containing page. |
| FR-8 | The model must compute for any node: local-to-parent transform, local-to-page transform, local geometry bounds, and page-space axis-aligned visual bounds. |
| FR-9 | Group bounds must be the union of the visual bounds of visible children; an empty group has empty bounds at its origin. |
| FR-10 | `Document::validate()` must check every invariant in section 6 and return all violations. |
| FR-11 | Unknown node kinds and unknown properties encountered on load must be retained and returned unchanged on save. |
| FR-12 | Documents must be comparable for structural equality (used by tests and undo verification). |

## 4. Technical requirements

| ID | Requirement |
| --- | --- |
| TR-1 | No dependency on `wgpu`, I/O, time, randomness sources other than an injected ID generator, or platform APIs. |
| TR-2 | Compiles for `wasm32-unknown-unknown` and native targets with identical behavior. |
| TR-3 | Node lookup by ID is O(1) expected; child access is O(1); bounds and world transform for one node are O(depth). |
| TR-4 | Queries on a 10,000-node document meet the budget in the milestone (under 5 ms for a full bounds pass). |
| TR-5 | Iteration order of any API that returns multiple nodes is deterministic (never hash-map order). |
| TR-6 | All public types are documented; no `unsafe`. |

## 5. Architecture considerations

- Position in the system: [data-model.md](../../architecture/data-model.md#document-model), [rust-engine-architecture.md](../../architecture/rust-engine-architecture.md).
- Decision: [ADR-007](../../architecture/technical-decisions.md#adr-007-node-tree-with-stable-ids-mutated-only-by-reversible-ops).
- Fields that mutate are not public. External code reads through accessors and changes only through ops, so the visibility boundary enforces the central rule of the architecture.
- Storage is a map from `NodeId` to `Node`, with parent and child links stored on nodes. A separate insertion-ordered structure is not needed because order lives in child lists.
- Node kind data is an enum for built-in kinds plus an `Unknown` variant holding raw data. Third-party node kinds (Phase 12) are a later extension and must not be designed here beyond not being precluded.
- Collaboration readiness constraints: [SPEC-COL-001](../collaboration/collaboration-readiness.md).

## 6. Data structures

```rust
// Illustrative; names are normative, exact field types may be refined.

pub struct NodeId(u128);          // random 128-bit; Display as 32 lowercase hex chars
pub struct PageId(u128);
pub struct DocumentId(u128);

pub struct Document {
    id: DocumentId,
    name: String,
    color_space: ColorSpace,      // Srgb only in v1
    dpi: f64,                     // default 96.0; informational
    pages: Vec<PageId>,
    page_data: Map<PageId, Page>,
    nodes: Map<NodeId, Node>,
    assets: BTreeMap<AssetHash, AssetRef>,
    extensions: ExtensionMap,
}

pub struct Page {
    id: PageId,
    name: String,
    children: Vec<NodeId>,        // back to front
    guides: Vec<Guide>,           // used from M3.13; empty before
    extensions: ExtensionMap,
}

pub enum ParentRef { Page(PageId), Node(NodeId) }

pub struct Node {
    id: NodeId,
    name: String,
    parent: ParentRef,
    transform: Affine,            // local-to-parent, 2x3, f64
    opacity: f32,                 // 0.0..=1.0, default 1.0
    blend_mode: BlendMode,        // default Normal; only Normal rendered until M4.4
    visible: bool,                // default true
    locked: bool,                 // default false
    kind: NodeKind,
    extensions: ExtensionMap,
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
    size: Size,                   // > 0
    background: Option<Paint>,    // None = transparent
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
    Rectangle { corner_radii: [f64; 4] },        // tl, tr, br, bl
    Ellipse,
    Line,
    Polygon { sides: u32 },                       // 3..=64
    Star { points: u32, inner_ratio: f64 },       // 3..=64, 0.05..=0.95
}

pub struct ImageData {
    asset: AssetHash,
    size: Size,                   // displayed size in local units
    crop: Option<CropRect>,       // None = whole image; used from M4.3
    adjustments: Vec<AdjustmentInstance>, // used from M4.1; empty before
}

pub struct TextData {
    content: String,
    style: TextStyle,             // single style in v1; runs added in M5.5
    box_mode: TextBoxMode,        // AutoWidth | FixedWidth { width }
    align: TextAlign,             // Start | Center | End | Justify
}

pub enum Paint { Solid(Color) }   // gradients M5.1, image/pattern M5.9
pub struct Color { r: f32, g: f32, b: f32, a: f32 } // sRGB, non-premultiplied, 0..=1

pub struct Stroke {
    paint: Paint,
    width: f64,                   // >= 0
    cap: LineCap,                 // Butt | Round | Square
    join: LineJoin,               // Miter | Round | Bevel
    miter_limit: f64,             // default 4.0
    // alignment and dashes arrive in M5.1; v1 is center-aligned, solid
}
```

### Defaults for new nodes

| Kind | Defaults |
| --- | --- |
| Artboard | Name "Artboard N"; white background; `clip_content` true |
| Group | Name "Group N" |
| Shape | Name from geometry ("Rectangle N"); fill mid-gray `#D9D9D9`; no stroke; lines have no fill and a 2 px black stroke |
| Image | Name from the source file name without extension |
| Text | Name mirrors the first 30 characters of content unless renamed by the user |

Auto-generated names use the lowest unused number per kind within the page. Naming is performed by command resolvers, not by the model.

### Invariants

| # | Invariant |
| --- | --- |
| I-1 | Every ID in any child list exists in `nodes`, and that node's `parent` points back to the owner of the list. |
| I-2 | Every node appears in exactly one child list. |
| I-3 | The parent relation has no cycles. |
| I-4 | Only artboards and groups (and unknown kinds that declare children) have children. |
| I-5 | Artboards are direct children of a page. |
| I-6 | Numeric values are finite; sizes are non-negative; artboard sizes are positive; opacity is within 0 to 1. |
| I-7 | Transforms are invertible, except that a zero-size node is permitted. |
| I-8 | Every `AssetHash` referenced by a node has an entry in `assets`. |
| I-9 | Document has at least one page. |
| I-10 | Tree depth does not exceed 64; total nodes do not exceed the configured limit (default 100,000). |

**File-format impact:** defines version 1 ([SPEC-ENG-004](project-file-format.md)).

## 7. API or engine interfaces

Read-only API of `chromavel-core` (mutation is specified in SPEC-ENG-002):

| Interface | Kind | Description |
| --- | --- | --- |
| `Document::new(id, name)` | Constructor | One empty page, no nodes |
| `Document::node(id) -> Option<&Node>` | Query | Lookup |
| `Document::children(parent) -> &[NodeId]` | Query | Back-to-front order |
| `Document::ancestors(id)`, `descendants(id)` | Query | Deterministic iterators |
| `Document::artboard_of(id) -> Option<NodeId>` | Query | Containing artboard |
| `Document::local_to_page(id) -> Affine` | Query | Product of ancestor transforms |
| `Document::geometry_bounds(id) -> Rect` | Query | Local, excludes stroke |
| `Document::visual_bounds(id) -> Rect` | Query | Page-space AABB, includes stroke |
| `Document::validate() -> Result<(), Vec<Violation>>` | Query | All invariants |
| `IdGenerator` | Trait | Injected source of new IDs (random in production, sequential in tests) |

| Code | When |
| --- | --- |
| `document.invalid` | Validation fails; carries the list of violations with invariant numbers |

## 8. UI requirements

Not applicable. The model has no UI; it is surfaced through view models defined in [SPEC-ENG-003](engine-bridge.md).

## 9. Edge cases

| Case | Expected behavior |
| --- | --- |
| Zero-width or zero-height shape | Valid; bounds are degenerate; rendering draws the stroke only (a zero-size rectangle with a stroke is a dot or line) |
| Negative scale in transform (flip) | Valid; bounds computed correctly; `size` stays non-negative |
| Empty group | Valid; empty bounds; not hit-testable; shown in the layers panel |
| Node partly or fully outside its artboard | Valid; clipped at render time if `clip_content` |
| Loose node on the pasteboard (no artboard) | Valid; rendered unclipped; `artboard_of` returns `None` |
| Text with empty content | Valid in the model; removal of empty text nodes is an editing rule in SPEC-TYP-002 |
| Unknown node kind with children | Children are preserved and remain in the tree; the unknown node renders as a placeholder |
| Extremely large coordinates | Finite values accepted up to ±1e9; beyond that validation fails |
| Asset entry present but bytes unavailable | Valid model; rendering shows a missing-asset placeholder and `DocumentInfo` reports it |

## 10. Testing scenarios

| ID | Level | Scenario | Covers |
| --- | --- | --- | --- |
| T-1 | Unit | Bounds of each shape geometry, with and without stroke | FR-8 |
| T-2 | Unit | `local_to_page` through nested rotated and scaled groups | FR-8 |
| T-3 | Unit | Group bounds with hidden children and with no children | FR-9 |
| T-4 | Unit | Each invariant violated in isolation is reported with its number | FR-10 |
| T-5 | Property | Randomly generated valid trees pass `validate()` | FR-1 – FR-6, FR-10 |
| T-6 | Property | Descendant iteration visits each node once in back-to-front pre-order | FR-7, TR-5 |
| T-7 | Performance | Full bounds pass on 10,000 nodes within budget | TR-4 |
| T-8 | Build | Crate builds for the WebAssembly target and with documentation warnings denied | TR-2, TR-6 |

## 11. Acceptance criteria

- [ ] All types in section 6 exist with the stated fields and defaults.
- [ ] Mutable state is not publicly writable from outside `chromavel-core`.
- [ ] `validate()` detects every invariant violation in tests T-4.
- [ ] Bounds and transforms match hand-computed values in tests T-1 – T-3.
- [ ] Property tests T-5 and T-6 pass in CI.
- [ ] The crate has no dependencies outside the approved list for `chromavel-core`.

## 12. Dependencies

| Kind | Item |
| --- | --- |
| Requires | M1.1 |
| Requires (decisions) | ADR-007 (accepted) |
| Third-party libraries | `kurbo` (geometry; MIT OR Apache-2.0), `serde` (derive only; MIT OR Apache-2.0), `thiserror`. Test-only: `proptest` |
| Enables | SPEC-ENG-002, SPEC-ENG-004, SPEC-RND-001, hit testing |

## 13. Implementation checklist

- [ ] 1. Create ID types, `IdGenerator` trait, sequential test generator.
- [ ] 2. Geometry primitives: re-export or wrap `kurbo` types (`Affine`, `Rect`, `Size`, `Point`); `Color`, `Paint`, `Stroke`.
- [ ] 3. `Node`, `NodeKind` and per-kind data with defaults and accessors.
- [ ] 4. `Document`, `Page`, storage and lookup; crate-private construction helpers for tests.
- [ ] 5. Tree queries (parent, children, ancestors, descendants, artboard, page) with deterministic order.
- [ ] 6. Transform and bounds computation per kind; group bounds.
- [ ] 7. `validate()` with all invariants and violation reporting.
- [ ] 8. `Unknown` kind and `ExtensionMap` as opaque preserved values.
- [ ] 9. Structural equality; proptest generators for valid documents (reused by later specifications).
- [ ] 10. Documentation pass; performance test; update this specification's status and the milestone.

## Open questions

| # | Question | Needed by | Resolution |
| --- | --- | --- | --- |
| 1 | Should `name` uniqueness be encouraged for automation (J8), or should automation address nodes by a separate optional `key` property? | M12.5; cheap to add a `key` field now | Leaning: add optional `key: Option<String>` in version 1 |
| 2 | Is `f32` sufficient for colors when wide gamut arrives ([OQ-09](../../architecture/open-questions.md#oq-09-color-management-beyond-srgb))? | v1.0 format freeze | Open |

## Change log

| Date | Change |
| --- | --- |
| 2026-12-15 | Created |
