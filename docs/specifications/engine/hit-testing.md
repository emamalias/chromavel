# SPEC-ENG-005 — Hit Testing

| | |
| --- | --- |
| **Status** | Implemented |
| **Milestone** | [M2.9](../../roadmap/phase-02-core-engine.md#m29--hit-testing-and-spatial-queries) |
| **Features** | Supports ED-06, ED-07 |
| **Priority** | P0 |
| **Owner crates and packages** | `chromavel-core` (`hit`) |
| **Last updated** | 2026-12-16 |

## 1. Feature overview

Hit testing answers two questions about a page: which nodes lie under a point, and which nodes a rectangle touches or contains. The select tool (SPEC-EDT-002, M3.3), hover highlighting, and later the creation and text tools use the answers. The queries are pure geometry over the document model in `chromavel-core`. They don't depend on the renderer or the GPU, so they give the same answers natively, in WebAssembly and in headless tests.

Out of scope: what a hit means for the selection (clicks, shift-click, select-behind, marquee behavior; [SPEC-EDT-002](../editor/selection-and-transform.md)); handle and overlay hit testing (SPEC-EDT-002 TR-3, M3.4); alpha-aware hit testing on image pixels (v0.2; SPEC-EDT-002 open question 3); hit testing inside text for carets (SPEC-TYP-001 FR-12, SPEC-TYP-002); path nodes (M5.2); and a spatial index ([TD-05](../../tasks/technical-debt.md#td-05--no-spatial-index)).

## 2. User stories

- **US-1:** As a user, when I click a shape, the thing I clicked is found, even when it is rotated, scaled or nested in groups.
- **US-2:** As a user, clicking inside a stroke-only shape's empty interior doesn't pick it, but clicking near its stroke does, at any zoom level.
- **US-3:** As a user, hidden and locked layers never get in my way on the canvas, and content cut off by an artboard can't be clicked outside the artboard.
- **US-4:** As a user, a click selects the whole group by default, a double-click goes one level in, and a modifier-click goes straight to the deepest node.
- **US-5:** As a user, a marquee picks the nodes it touches, or only those it fully contains.

## 3. Functional requirements

### Point queries

| ID | Requirement |
| --- | --- |
| FR-1 | `hit_point` must return every node of the page that the point hits, at the requested scope (FR-10), ordered front to back (topmost first) and without duplicates. |
| FR-2 | The tolerance must be given in document units. `tolerance_from_screen(pixels, zoom)` must convert a screen-pixel tolerance into document units by dividing it by the zoom (screen pixels per document unit). A negative or non-finite tolerance must count as 0. |
| FR-3 | A shape must count as hit when its fill contains the point (non-zero winding, as the renderer fills) or when the point is within `stroke half-width + tolerance` of its outline. The fill counts whenever the shape has a fill, and the stroke whenever it has a stroke of positive width. Their color and opacity don't matter. A shape with neither fill nor stroke is hit within the tolerance of its outline. |
| FR-4 | A line (an open outline) must be hit only within `stroke half-width + tolerance` of its segment. A line has no fill. |
| FR-5 | Images and text must be hit by their box: an image by `(0, 0)–size`, and a text node by its laid-out size from `TextExtents`, inflated by the tolerance. Transparent image pixels count as hits in the MVP. A text node with no laid-out size can't be hit. |
| FR-6 | An artboard must be hit by its rectangle, inflated by the tolerance. Its rectangle lies behind its children, so the artboard comes after any hit child in the order of FR-1. |
| FR-7 | Groups and nodes of unknown kinds have no geometry of their own. They're hit only through their children. An empty group can't be hit. |
| FR-8 | A node that is hidden, or has a hidden ancestor, must not be hit. A node that is locked, or has a locked ancestor, must not be hit either. Neither one blocks the nodes behind it: a click passes through. |
| FR-9 | A point outside the rectangle of an artboard that clips its content must not hit any of that artboard's descendants. The tolerance doesn't extend the clip. Artboards that don't clip don't restrict their children. |
| FR-10 | The scope decides which node a hit reports. With `Deep`, the node that was hit is reported. With `Top`, the ancestor directly below the page is reported, except that inside an artboard it's the artboard's direct child. The artboard itself is reported only when its own rectangle is hit. With `Within(container)`, a hit inside the container reports the container's direct child that holds it, and a hit outside the container reports as `Top` does. |
| FR-11 | Hits are computed in each node's local space through the inverse of its local-to-page transform. The tolerance is scaled into local units by the transform's mean scale, the square root of the absolute determinant of its linear part. A node with a non-invertible transform must not be hit. |

### Rectangle queries

| ID | Requirement |
| --- | --- |
| FR-20 | `query_rect` must return the page's candidate nodes at the requested scope that the rectangle selects, front to back. |
| FR-21 | The candidates are: with `Top`, the page's direct children and the direct children of its artboards. With `Within(container)`, the container's direct children (or the `Top` candidates if the container doesn't exist on the page). With `Deep`, every node that FR-3 to FR-7 give geometry of its own (shapes, images, text and artboards). Candidates that are hidden or locked, or have a hidden or locked ancestor, are left out. |
| FR-22 | A candidate is tested by its *query bounds*: its visual bounds (SPEC-ENG-001), or for an artboard its own page-space rectangle (its content are separate candidates), intersected with the page-space bounds of every clipping artboard above it. A candidate without query bounds (an empty group, or text without a layout) is never selected. |
| FR-23 | In `Intersect` mode a candidate is selected when its query bounds and the rectangle overlap or touch. In `Contain` mode it's selected when its query bounds lie entirely inside the rectangle, edges included. |
| FR-24 | The rectangle is normalized first, so any two corners describe it. A rectangle with a non-finite coordinate selects nothing. |

### General

| ID | Requirement |
| --- | --- |
| FR-30 | Queries must never panic and must never change the document. An unknown page, a point or rectangle with a non-finite coordinate, or a corrupt tree (a child-list cycle) gives a result that's empty or partial, but always valid. |

## 4. Technical requirements

| ID | Requirement |
| --- | --- |
| TR-1 | A point query on a 1,000-node document takes under 0.5 ms in a release build (phase 2, M2.9 "Performance"). |
| TR-2 | The queries are deterministic and identical natively and in WebAssembly: `f64` arithmetic only, with no clock, randomness or platform dependency (the `chromavel-core` rules of [system-overview.md](../../architecture/system-overview.md#crate-dependency-rules)). |
| TR-3 | Hit tests use the shape outline of SPEC-VEC-001 section 6 (`ShapeGeometry::outline`), the same one the renderer rasterizes, so they can't diverge. Rectangles (radii at most half the shorter side) and ellipses may be decided by exact closed-form tests on the same geometry instead, provided they give the outline's answer everywhere except within the outline's curve tolerance (1e-3 units). A property test checks this. |
| TR-4 | The queries scan the page (no spatial index, [TD-05](../../tasks/technical-debt.md#td-05--no-spatial-index)). They skip a shape's outline unless the point lies within the shape's visual bounds inflated by the tolerance. |

## 5. Architecture considerations

- Hit testing lives in `chromavel-core` beside bounds ([rust-engine-architecture.md](../../architecture/rust-engine-architecture.md), "Geometry and hit testing"). Under [ADR-017](../../architecture/technical-decisions.md#adr-017-tools-and-interaction-logic-live-in-the-engine), tools are engine state machines, so the select tool (M3.3) calls these functions directly inside the engine. M2.9 adds no bridge command, and the UI never hit-tests.
- Text sizes come through the existing `TextExtents` trait. The engine passes its typesetter's implementation (`chromavel_text::DocumentText`), and core tests pass fixed sizes.
- Strokes are approximated by the distance to the outline. Round joins and caps are exact, while miter joins and square caps reach slightly further than the hit area. This is enough for picking and is the norm in design tools, so it's recorded as a precision limit, not as debt.
- Under a non-uniform scale or a skew, the stroke and the tolerance are scaled by the mean scale (FR-11), which is exact for rotation and uniform scale.
- When plugins add node kinds through `NodeKindDef` (Phase 11), the per-kind tests become part of that registry. Until then they're a `match` on `NodeKind` next to the bounds, which is the same as `bounds.rs`.

No architectural decision is needed: the phase file already places hit testing in `chromavel-core`.

## 6. Data structures

```rust
pub enum HitScope {
    /// Report the outermost node below the page, entering artboards.
    Top,
    /// Report the child of this container that holds the hit; elsewhere as `Top`.
    Within(NodeId),
    /// Report the node whose geometry was hit.
    Deep,
}

pub struct HitOptions {
    /// In document units; see `tolerance_from_screen`.
    pub tolerance: f64,
    pub scope: HitScope,
}

pub enum RectMode { Intersect, Contain }
```

The types are query parameters only and aren't persisted.

*File-format impact: none.*

## 7. API or engine interfaces

| Interface | Kind | Description |
| --- | --- | --- |
| `Document::hit_point(page, point, options, text) -> Vec<NodeId>` | Query (`chromavel-core::hit`) | FR-1 – FR-11 |
| `Document::query_rect(page, rect, mode, scope, text) -> Vec<NodeId>` | Query | FR-20 – FR-24 |
| `hit::tolerance_from_screen(pixels, zoom) -> f64` | Function | FR-2 |

These are read-only queries with no ops and no undo. No error codes are introduced: invalid input gives an empty result (FR-30).

## 8. UI requirements

None. The canvas forwards pointer events to the engine's tools, and the tools call these queries (SPEC-EDT-002, SPEC-EDT-003).

## 9. Edge cases

| Case | Expected behavior |
| --- | --- |
| Stroke-only shape, point at the center | Not hit. |
| Stroke-only shape, point 1 unit outside the stroke with tolerance 2 | Hit. |
| Shape with a transparent fill | Hit inside: the fill is geometry (FR-3). |
| Zero-size shape with a stroke | Hit within half the width plus the tolerance of its point. |
| Shape with neither fill nor stroke | Hit within the tolerance of its outline only. |
| Rotated, flipped or nested node | Tested in local space through the inverse transform (FR-11). |
| Transform with determinant 0 | Not hit. |
| Hidden or locked node above another | The node behind is hit (FR-8). |
| Child of a locked group | Not hit, even when the child itself is unlocked. |
| Content of a clipping artboard outside the artboard | Not hit, and not selected by a rectangle outside the artboard (FR-9, FR-22). |
| Child of a non-clipping artboard outside the artboard | Hit normally. |
| Point on the artboard background only | The artboard is the only hit, and SPEC-EDT-002 FR-4 treats it as empty canvas. |
| Two hit leaves in the same top-level group | The group is reported once, at the position of its frontmost hit (FR-1). |
| `Within` a container that was deleted | Behaves as `Top`. |
| Text node without a layout | Not hit, and never selected by a rectangle. |
| Empty group, or a group whose children are all hidden | Not hit. |
| Zero tolerance | Exact geometry: the edge of a fill counts as inside. |
| Point or rectangle with NaN or infinity | Empty result. |
| Tolerance from screen pixels at zoom 0 or a negative zoom | Tolerance 0. |
| Degenerate rectangle (a line or a point) | Valid: `Intersect` selects what it touches, and `Contain` selects only degenerate bounds lying on it. |
| Cycle in the child lists (corrupt document) | Each node is visited at most once, and the query returns. |

## 10. Testing scenarios

| ID | Level | Scenario | Covers |
| --- | --- | --- | --- |
| T-1 | Unit, property | Filled rectangle, ellipse, polygon and star: inside, outside, and near the edge with and without tolerance; the rectangle and ellipse shortcuts agree with the outline | FR-3, TR-3, US-1 |
| T-2 | Unit | Stroke-only shape: center not hit, stroke hit, tolerance band hit; zero-size shape; shape with neither fill nor stroke | FR-3, US-2 |
| T-3 | Unit | Line: hit along the segment within half the width plus the tolerance, not beyond its ends plus that distance | FR-4 |
| T-4 | Unit | Images and text by box; text without a layout not hit | FR-5 |
| T-5 | Unit | Rotated, scaled, flipped and nested nodes; a non-invertible transform; tolerance scaled by the transform | FR-11, US-1 |
| T-6 | Unit | Hidden and locked nodes and descendants excluded, and nodes behind them hit | FR-8, US-3 |
| T-7 | Unit | Clipping artboard: children not hit outside it; non-clipping artboard: children hit outside it; artboard rectangle hit behind its children | FR-6, FR-9, US-3 |
| T-8 | Unit | Overlapping nodes ordered front to back, across groups and artboards; deduplication at `Top` scope | FR-1 |
| T-9 | Unit | Scopes `Top`, `Within` (inside, outside, missing container) and `Deep` | FR-10, US-4 |
| T-10 | Unit | `tolerance_from_screen` at several zooms, and invalid zooms and tolerances | FR-2 |
| T-11 | Unit | Rectangle queries in both modes and every scope, with rotated nodes, clipping artboards and hidden or locked nodes | FR-20 – FR-24, US-5 |
| T-12 | Property | On random documents and rectangles, `query_rect` equals a brute-force filter of the candidates by their clipped visual bounds | FR-21 – FR-23 |
| T-13 | Unit | Unknown page, NaN and infinite inputs, and a child-list cycle give empty or partial results without panicking | FR-30 |
| T-14 | Performance | Point query on a 1,000-node document within 0.5 ms (release) | TR-1 |

## 11. Acceptance criteria

- [x] A stroke-only shape is hit on its stroke and not in its empty interior (`t2_stroke_only_shape_is_hit_on_its_stroke_not_inside`).
- [x] Hidden and locked nodes are excluded according to this specification (FR-8, FR-21) (`t6_hidden_and_locked_nodes_pass_hits_through`, `t11_hidden_locked_and_unbounded_candidates_are_left_out`, and the T-12 property test).
- [x] Content clipped by an artboard is not hit outside the artboard (`t7_clipping_artboard_hides_content_outside_it`, `t11_clipping_artboards_clip_query_bounds`).
- [x] Results are ordered front to back (`t8_results_are_ordered_front_to_back`, and the T-12 property test, which compares order).
- [x] A point query on a 1,000-node document takes under 0.5 ms in release (`t14_point_query_on_1000_nodes_within_half_a_millisecond`: about 140 µs locally in the worst case, a point inside 457 of the 1,002 nodes).

## 12. Dependencies

| Kind | Item |
| --- | --- |
| Requires (milestones or specifications) | M2.1 ([SPEC-ENG-001](document-model.md): tree, transforms, visual bounds), M2.6 ([SPEC-VEC-001](../vector/basic-shapes.md): outlines), M2.7 ([SPEC-TYP-001](../typography/text-foundation.md): `TextExtents`) |
| Requires (decisions or open questions) | [ADR-017](../../architecture/technical-decisions.md#adr-017-tools-and-interaction-logic-live-in-the-engine) (tools in the engine) |
| Third-party libraries | None new: `kurbo` (already a dependency) gives winding numbers and nearest-point distances on Bézier segments |
| Enables | M3.3 selection ([SPEC-EDT-002](../editor/selection-and-transform.md)), M3.5 creation tools, M3.6 text editing (entering a text node) |

## 13. Implementation checklist

- [x] 1. `chromavel-core::hit` with `HitScope`, `HitOptions`, `tolerance_from_screen` and `hit_point`: per-kind tests, visibility, lock, clipping, scopes and ordering (T-1 – T-10, T-13), as [T-0054](../../tasks/backlog.md).
- [x] 2. `query_rect` with `RectMode`, the brute-force property test and the 1,000-node point-query performance test (T-11, T-12, T-14), as [T-0170](../../tasks/backlog.md).
- [x] 3. Verify the acceptance criteria, and update this specification's status, the milestone, the phase file and the feature inventory.

## Open questions

None. Each choice below was made under the maintainer's standing instruction of 2026-12-16.

| # | Question | Needed by | Resolution |
| --- | --- | --- | --- |
| 1 | Do locked nodes block clicks to the nodes behind them? | M2.9 | No: locked nodes are transparent to canvas hits, like hidden ones (FR-8), so SPEC-EDT-002 FR-7 "ignored by canvas selection" holds for click-through too. |
| 2 | Does a transparent fill count as a hit? | M2.9 | Yes: fill and stroke are geometry, whatever their paint (FR-3). |
| 3 | Do rectangle queries test exact geometry or bounds? | M2.9 | Bounds, as SPEC-EDT-002 FR-6 states, clipped by clipping artboards (FR-22). |
| 4 | Does M2.9 add a bridge query? | M2.9 | No: the tools that use hit testing run in the engine (ADR-017). A query can be added when a consumer outside the engine needs one. |

## Change log

| Date | Change |
| --- | --- |
| 2026-12-16 | Steps 2 and 3 done (T-0170): `query_rect` and `RectMode`, T-11, the T-12 property test against a brute-force filter, and the T-14 performance test. FR-22 now says an artboard's query bounds are its own rectangle, because the visual bounds of an artboard that doesn't clip include its content, which are separate candidates. T-14 at first took about 350 µs alone and 570 µs under the parallel test load, so exact closed-form tests for rectangles and ellipses were added (TR-3), with a property test against the outline. Every acceptance criterion was verified; status Implemented |
| 2026-12-16 | Step 1 done (T-0054): `hit_point`, `HitScope`, `HitOptions` and `tolerance_from_screen` in `chromavel-core::hit`, with T-1 – T-10 and T-13 |
| 2026-12-16 | Created, completed and approved under the maintainer's standing instruction of 2026-12-16 (T-0053). The checklist is mapped to T-0054 and T-0170. |
