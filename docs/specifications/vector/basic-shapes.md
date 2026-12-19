# SPEC-VEC-001 — Basic Shapes

| | |
| --- | --- |
| **Status** | Implemented |
| **Milestone** | [M2.6](../../roadmap/phase-02-core-engine.md#m26--vector-shape-rendering) (rendering), [M3.5](../../roadmap/phase-03-editor.md#m35--creation-tools-shapes-images-text-placement) (creation tools, with SPEC-EDT-004) |
| **Features** | LY-03, VG-01, VG-07 (solid) |
| **Priority** | P0 |
| **Owner crates and packages** | `chromavel-core` (geometry), `chromavel-render` (rasterizer, producer) |
| **Last updated** | 2026-12-19 |

## 1. Feature overview

Parametric shapes — rectangle, ellipse, line, polygon, star — with solid fill and stroke, rendered anti-aliased and sharp at any zoom. This specification defines the geometry of each shape, the `Rasterizer` abstraction, and the caching behavior across zoom levels.

Out of scope: gradients, stroke alignment and dashes (M5.1); arbitrary paths (M5.2); creation gestures (SPEC-EDT-004).

## 2. User stories

- **US-1:** As a user, I add rectangles, circles, lines, polygons and stars and they look crisp at every zoom level.
- **US-2:** As a user, I can round a rectangle's corners and change a polygon's side count after drawing it.
- **US-3:** As an engine developer, I can replace the rasterizer without touching shape or compositor code.

## 3. Functional requirements

| ID | Requirement |
| --- | --- |
| FR-1 | Each geometry must produce an outline path in local coordinates within the box `(0, 0)–(width, height)` as defined in section 6. |
| FR-2 | Fill uses the non-zero winding rule. |
| FR-3 | Stroke is centered on the outline with the node's width, cap, join and miter limit. |
| FR-4 | A shape may have fill only, stroke only, both, or neither (invisible but selectable through the layers panel). |
| FR-5 | Rectangle corner radii are per corner and are clamped so that adjacent radii never exceed the side length (proportional scaling as in CSS). |
| FR-6 | Rendered edges must be anti-aliased. |
| FR-7 | After zooming settles, shapes must be re-rasterized so edges are as sharp as a direct rasterization at that scale. |
| FR-8 | During a zoom gesture the previous raster may be shown scaled. |
| FR-9 | Changing fill color alone must not require re-tessellating geometry (may still re-rasterize). |
| FR-10 | Geometry parameters must be editable after creation through `SetProps`. |
| FR-11 | Geometry bounds and stroke-expanded visual bounds must be available to the document model (SPEC-ENG-001 FR-8). |

## 4. Technical requirements

| ID | Requirement |
| --- | --- |
| TR-1 | Output identical within golden tolerance on all backends (rasterization is on the CPU, so this should be exact up to upload and compositing). |
| TR-2 | Re-rasterizing 500 visible shapes after a zoom change completes within 250 ms of wall time spread over frames. Refinement is limited per frame by a texel budget (1,000,000 texels, about 4 ms in the browser by the ADR-024 measurements), so that frame time does not depend on a clock the core may not read; content a node has never had is produced at once, regardless of the budget. |
| TR-3 | Content texture size is bounded: a shape whose raster would exceed 4,096 texels on a side is rasterized only for the visible region, snapped outward to a 256-texel grid plus one grid cell of margin, so that small pans reuse it. |
| TR-4 | Rasterization runs on the engine thread within the frame budget. Offloading to job workers is not needed at the measured speeds (ADR-024) and is left to a later milestone (open question 2). |
| TR-5 | The `Rasterizer` trait exposes nothing specific to one library. |

## 5. Architecture considerations

- Decision and rationale: [ADR-004](../../architecture/technical-decisions.md#adr-004-vector-and-text-content-rasterized-into-cached-textures). Rasterizer choice: [OQ-02](../../architecture/open-questions.md#oq-02-vector-rasterizer), resolved by the benchmark in this milestone.
- Caching and scale buckets: [rendering-engine.md](../../architecture/rendering-engine.md#vector-content).
- Geometry generation lives in `chromavel-core` (needed for bounds and hit testing without a renderer); rasterization lives in `chromavel-render`.
- The same producer path is reused by text (SPEC-TYP-001) and paths (M5.2), so its interface takes a generic list of filled and stroked paths.
- Colors are passed to the rasterizer as gamma-encoded sRGB with straight alpha, as the document stores them; the rasterizer produces premultiplied pixels and performs no color-space conversion.
- **Settling.** The compositor has no gesture state. A frame whose screen scale differs from the previous frame's is *moving*: content whose key misses is drawn from the node's previous content, scaled, and the frame reports `Refining` (FR-8). The next frame at an unchanged scale is *settled* and re-rasterizes within the texel budget (FR-7, TR-2), most recently missed first in traversal order. Export frames always produce final content.
- **Producer interface.** `ContentProducer::cache_key` and `produce` take a `ProduceRequest` with the scale bucket and the node's visible region in local units, so a producer can key and rasterize a region (TR-3); SPEC-RND-001's producers ignore the region.

## 6. Data structures

Model types are defined in [SPEC-ENG-001](../engine/document-model.md#6-data-structures) (`ShapeData`, `ShapeGeometry`, `Stroke`).

### Geometry definitions

For a box of width `w` and height `h`:

| Geometry | Outline |
| --- | --- |
| Rectangle | Rounded rectangle over the box with radii `[tl, tr, br, bl]` after clamping; corners are circular arcs approximated by cubic Béziers |
| Ellipse | Ellipse inscribed in the box, center `(w/2, h/2)`, radii `(w/2, h/2)` |
| Line | Open segment from `(0, 0)` to `(w, 0)`; `h` is 0; direction and angle come from the node transform; never filled |
| Polygon | Regular `n`-gon inscribed in the ellipse of the box, first vertex at the top center, vertices clockwise |
| Star | `2 × points` vertices alternating between the outer ellipse and an inner ellipse scaled by `inner_ratio`, first outer vertex at the top center |

Polygons and stars inscribed in a non-square box are stretched (vertices lie on the ellipse), which keeps resizing predictable.

### Rasterizer abstraction

```rust
// chromavel_render::raster
pub struct PathDraw<'a> {
    pub path: &'a BezPath,
    pub fill: Option<FillStyle>,       // color (straight alpha) + rule
    pub stroke: Option<StrokeStyle>,   // color + width, cap, join, miter limit
}

pub struct RasterRequest<'a> {
    pub draws: &'a [PathDraw<'a>],
    pub transform: Affine,             // local units → texels
    pub clip: TexelRect,               // texel region to produce
}

pub trait Rasterizer {
    /// Premultiplied RGBA8 pixels for `clip`; `out` becomes the clip's size.
    fn rasterize(&mut self, request: &RasterRequest<'_>, out: &mut PixelBuffer);
}

pub fn rasterizer() -> Box<dyn Rasterizer>; // the one place naming vello_cpu (ADR-024)

// chromavel_render (SPEC-RND-001): sqrt(2)-spaced buckets, scale = 2^(index / 2).
pub struct ScaleBucket(pub i32);
```

Content padding: the raster covers the visual bounds (geometry bounds expanded by half the stroke width times the miter factor) plus one texel on each side for anti-aliasing.

**File-format impact:** none beyond version 1.

## 7. API or engine interfaces

| Interface | Kind | Description |
| --- | --- | --- |
| `ShapeGeometry::outline(size) -> BezPath`, `ShapeData::outline()` | Core | Section 6 definitions |
| `clamp_corner_radii(radii, size)` | Core | FR-5 |
| `ShapeData::visual_bounds()` | Core | Stroke-expanded |
| `Rasterizer` | Render trait | Replaceable implementation |
| `VectorProducer` | `ContentProducer` | Shapes now; paths and text later; replaces SPEC-RND-001's rectangle producer (TD-34) |
| `ProduceRequest { scale_bucket, visible }` | Render | Argument of `ContentProducer::cache_key` and `produce` |
| `SetProps` with `ShapePatch { geometry, size, fill, stroke }` | Command (existing) | Edit parameters |
| `ConvertToPath` | Command | Reserved for M5.2 |

No new error codes; invalid parameter values are rejected by `op.invalid_value`.

## 8. UI requirements

Creation tools and toolbar entries are specified in SPEC-EDT-004; properties in [SPEC-EDT-006](../editor/properties-panel.md). Parameter controls required for shapes: corner radius (single value with an option to edit corners independently; the option is not in M3.8, [KL-33](../../tasks/known-limitations.md#kl-33--the-properties-panel-sets-all-four-corner-radii-together)), polygon sides (3 – 64), star points (3 – 64) and inner ratio (5% – 95%), fill color with on/off, stroke color with on/off, stroke width, cap and join.

## 9. Edge cases

| Case | Expected behavior |
| --- | --- |
| Zero width or height with a stroke | Rectangle and ellipse degenerate to a line, whose stroke is drawn; with both zero nothing is drawn |
| Zero width or height without a stroke | Nothing drawn; node still exists |
| Stroke wider than the shape | Drawn as specified; overlapping stroke regions are not double-blended (single coverage) |
| Semi-transparent fill and stroke | Stroke is drawn over the fill; the overlap shows the stroke color over the fill color (standard painter's order) |
| Corner radius larger than half the side | Clamped per FR-5; a square with maximal radii becomes a circle |
| Sharp star points with miter join | Miter limit applies; beyond it the join becomes a bevel |
| Non-uniform scale in the node transform | Stroke width scales with the transform, like any transformed content; plain resizing changes `size` instead and keeps stroke width |
| Very large shape at high zoom | Only the visible region is rasterized (TR-3); panning produces new regions with the old ones shown until ready |
| Extremely small shape on screen (under one device pixel) | Rasterized at minimum one texel; coverage-based alpha keeps it faintly visible |
| Negative scale (flip) | Geometry mirrored; rendering correct |

## 10. Testing scenarios

| ID | Level | Scenario | Covers |
| --- | --- | --- | --- |
| T-1 | Unit | Outline vertices for each geometry against computed values | FR-1 |
| T-2 | Unit | Corner-radius clamping cases | FR-5 |
| T-3 | Unit | Visual bounds include stroke and miter extension | FR-11 |
| T-4 | Golden | Each geometry: fill only, stroke only, both | FR-2 – FR-4, FR-6 |
| T-5 | Golden | Caps and joins on lines, polygons, stars | FR-3 |
| T-6 | Golden | Extreme aspect ratios, zero-size with stroke, hairline strokes | Edge cases |
| T-7 | Golden | Rotated and flipped shapes | FR-1 |
| T-8 | Comparison | After settle at zoom 10%, 100%, 800%, 6,400%: screen raster equals direct rasterization at that scale | FR-7 |
| T-9 | Integration | During zoom gesture no rasterization occurs; after settle each visible shape is rasterized once | FR-8, TR-2 |
| T-10 | Integration | Large shape at high zoom rasterizes only the visible region | TR-3 |
| T-11 | Benchmark | Candidate rasterizers: fill, stroke, 500-shape re-raster, native and WebAssembly | OQ-02, TR-2 |

## 11. Acceptance criteria

- [x] All five geometries render correctly with any combination of fill and stroke.
- [x] Shapes are sharp at 10% and 6,400% zoom after settling.
- [x] Changing shape parameters updates the canvas and is undoable.
- [ ] Re-rasterization after zoom never drops the frame rate below 30 fps on the reference document. (Measured natively: 500 shapes refine in 20.8 ms over two frames on Lavapipe in release; the reference document needs text (M2.7), and its frame rate on the reference laptop is measured with T-0091.)
- [x] The benchmark results are recorded and OQ-02 is resolved by an ADR.
- [x] Replacing the rasterizer implementation requires changes in one module only.

## 12. Dependencies

| Kind | Item |
| --- | --- |
| Requires | SPEC-ENG-001, SPEC-RND-001 |
| Requires (decisions) | OQ-02 (resolved within this milestone) |
| Third-party libraries | `kurbo`; `vello_cpu` (Apache-2.0 OR MIT, ADR-024) |
| Enables | SPEC-TYP-001 (glyph rendering), M2.9 precise hit testing, M3.5, M5.1 – M5.4 |

## 13. Implementation checklist

- [x] 1. `ShapeGeometry::outline` for rectangle and ellipse with tests T-1, T-2.
- [x] 2. Line, polygon and star outlines.
- [x] 3. Visual bounds with stroke; integrate with document bounds (T-3).
- [x] 4. `Rasterizer` trait and `PixelBuffer`; adapter for the first candidate.
- [x] 5. Benchmark harness; adapter for the second candidate; run T-11; write the ADR.
- [x] 6. `VectorProducer`: cache key, padding, upload.
- [x] 7. Scale buckets and settle-then-refine scheduling with a per-frame budget (T-8, T-9).
- [x] 8. Visible-region rasterization for oversized content (T-10).
- [x] 9. Golden test set (T-4 – T-7).
- [x] 10. Update specification status and milestone.

## Open questions

| # | Question | Needed by | Resolution |
| --- | --- | --- | --- |
| 1 | Should strokes ignore non-uniform node scale (constant visual width)? | M5.1 | Resolved 2026-12-16 (maintainer's standing instruction): no, strokes follow the transform (section 9); a constant-width option can come with M5.1 |
| 2 | Offload rasterization to job workers by default? | After T-11 | Resolved 2026-12-16 (maintainer's standing instruction): no; 500 shapes re-rasterize in 28 – 186 ms in WebAssembly (ADR-024), within TR-2 on the engine thread |

## Change log

| Date | Change |
| --- | --- |
| 2026-12-15 | Created |
| 2026-12-16 | Steps 4 and 5 done by the T-0048 spike: the `Rasterizer` trait in `chromavel-render::raster`, `vello_cpu` and `tiny-skia` adapters, `just raster-bench` (T-11); `vello_cpu` chosen ([ADR-024](../../architecture/technical-decisions.md#adr-024-vello_cpu-as-the-vector-rasterizer)) |
| 2026-12-16 | Reviewed and approved under the maintainer's standing instruction of 2026-12-16 (T-0049): colors reach the rasterizer with straight alpha; settling detected from the screen scale between frames; a per-frame texel budget instead of a time budget; visible regions snapped to a 256-texel grid; `ProduceRequest` for producers; zero-by-zero shapes draw nothing; open questions 1 and 2 resolved; checklist mapped to T-0157 – T-0159. Steps 1 – 3 done (T-0157) |
| 2026-12-16 | Steps 6 and 9 done (T-0158): `VectorProducer` with the content atlas; `ProduceRequest`; the engine's WebAssembly build with `simd128` and the rasterizer at `opt-level = 3`; golden scenes `shapes`, `caps-joins`, `shape-edges` and `shape-transforms` natively and in browsers |
| 2026-12-16 | Steps 7, 8 and 10 done (T-0159): settling from the screen scale, stale content from the cache's latest entry per node, `RendererConfig::refine_texel_budget` (T-8, T-9, TR-2 in `chromavel-render`'s `vector_tests`), visible regions (T-10), shape changes with undo through the session. Acceptance criteria verified except the reference document's frame rate, which waits for text (M2.7) and T-0091. Status Implemented |
| 2026-12-19 | Section 8: the parameter controls are specified in SPEC-EDT-006 (T-0211) as its `rectangle`, `polygon`, `star`, `fill` and `stroke` parameter sets; editing the four corner radii one by one is not in M3.8 (KL-33) |
