# SPEC-RND-001 — Compositor

| | |
| --- | --- |
| **Status** | Draft |
| **Milestone** | [M2.4](../../roadmap/phase-02-core-engine.md#m24--compositor) |
| **Features** | ED-01 (rendering), LY-05, LY-09 |
| **Priority** | P0 |
| **Owner crates and packages** | `chromavel-render`; wiring in `chromavel-engine`, `chromavel-cli` |
| **Last updated** | 2026-12-15 |

## 1. Feature overview

The first production version of the renderer: it draws a document's pasteboard, artboards and nodes with correct transforms, order, clipping and opacity, to a screen surface or an offscreen image. It establishes the structures later rendering work extends: scene build, content cache, composite plan, invalidation and frame scheduling.

In this milestone the only content producer draws solid rectangles; images (M2.5), shapes (M2.6) and text (M2.7) add producers without changing the compositor. Out of scope: blend modes other than normal (M4.4), adjustments (M4.1), effects, masks, overlays (M3.2).

## 2. User stories

- **US-1:** As a user, I see my design drawn correctly and smoothly at any zoom.
- **US-2:** As a user, what I export matches what I see.
- **US-3:** As an engine developer, I can add a new kind of content by implementing one producer.

## 3. Functional requirements

| ID | Requirement |
| --- | --- |
| FR-1 | Render a page for a given viewport transform and target size, drawing visible nodes back to front. |
| FR-2 | Draw the pasteboard background and, for each artboard, its background paint; draw an artboard outline or shadow only in screen mode, never in export mode. |
| FR-3 | Clip an artboard's descendants to its bounds when `clip_content` is true. |
| FR-4 | Apply each node's opacity. A group's opacity must apply to the group as a whole: overlapping children of a 50% group must not show through each other. |
| FR-5 | Skip invisible nodes and their descendants. |
| FR-6 | Composite using premultiplied alpha in gamma-encoded sRGB ([ADR-009](../../architecture/technical-decisions.md#adr-009-color-pipeline)). |
| FR-7 | Support two modes: **screen** (viewport transform, pasteboard, device-pixel-ratio scaling) and **export** (one artboard or region at a scale, transparent or filled background, no editor decoration). |
| FR-8 | Provide read-back of an offscreen target as RGBA8 with correct row order and no padding. |
| FR-9 | Redraw only when something is dirty; when idle, perform no GPU work. |
| FR-10 | Invalidate according to the table in section 6 using change records. |
| FR-11 | Recover from device loss by rebuilding GPU state and re-rendering. |
| FR-12 | Report a capability error when no suitable adapter exists. |
| FR-13 | Content production must be delegated to `ContentProducer` implementations registered per node kind. |

## 4. Technical requirements

| ID | Requirement |
| --- | --- |
| TR-1 | Runs on WebGPU, WebGL2 and native backends within the baseline capability set ([rendering-engine.md](../../architecture/rendering-engine.md#backend-baseline)). |
| TR-2 | 1,000 rectangles composite in under 4 ms on the reference laptop. |
| TR-3 | GPU memory for caches and pooled targets stays within a configurable byte budget; least-recently-used eviction. |
| TR-4 | Output differs between backends by no more than the golden-image tolerance. |
| TR-5 | No per-frame heap allocation proportional to node count after warm-up (reuse draw lists and buffers). |
| TR-6 | WGSL shaders validate with `naga` in CI. |
| TR-7 | Target sizes above the device's maximum texture dimension are rendered in tiles (required for export in M3.12; structure prepared here). |

## 5. Architecture considerations

- Pipeline stages and principles: [rendering-engine.md](../../architecture/rendering-engine.md#pipeline).
- The renderer receives `&Document`, the viewport and a `ChangeSet` per update; it holds no reference to the document between frames and never mutates it.
- **Isolation rule in this milestone:** a group needs an offscreen target only when its opacity is below 1 and it has more than one drawable descendant. A leaf's opacity is applied when its content is drawn. Later milestones add reasons to isolate.
- **Draw batching:** consecutive draws into the same target using the same pipeline are batched into one instanced draw of textured quads; each instance carries its transform, texture region and opacity.
- **Clipping:** artboard clipping uses a scissor rectangle when the artboard is axis-aligned in the target (always true in version 1, since artboards cannot be rotated) and is otherwise implemented with an isolated target.
- **Surface format:** an sRGB-encoded 8-bit surface is *not* used for blending, because compositing must happen on gamma-encoded values; the surface is treated as linear storage of already-encoded values. This must be verified per backend in M1.4 and in golden tests.
- The M1.4 spike code is reused only if it satisfies this specification and the coding standards.

## 6. Data structures

```rust
pub struct Renderer { /* device, queue, pipelines, caches, pools */ }

pub struct RenderRequest<'a> {
    pub document: &'a Document,
    pub page: PageId,
    pub mode: RenderMode,
}

pub enum RenderMode {
    Screen { viewport: Viewport, device_pixel_ratio: f64 },
    Export { region: Rect, scale: f64, background: Option<Color> },
}

/// Content of one node in its local space.
pub struct Content {
    pub texture: TextureHandle,
    pub local_rect: Rect,        // where the texture maps in node-local units
    pub uv: Rect,                // sub-region for atlased or padded textures
    pub scale: f64,              // texels per local unit this was produced at
}

pub trait ContentProducer {
    fn kind(&self) -> NodeKindTag;
    /// Key that changes whenever the produced pixels would change.
    fn cache_key(&self, node: &Node, scale_bucket: ScaleBucket) -> ContentKey;
    /// Produce or schedule production. May return Pending with a placeholder.
    fn produce(&self, ctx: &mut ProduceContext, node: &Node, scale_bucket: ScaleBucket)
        -> ProduceResult;
}

pub enum ProduceResult { Ready(Content), Pending { placeholder: Option<Content> } }

enum DrawItem {
    Quad { content: Content, transform: Affine, opacity: f32 },
    PushIsolated { bounds: Rect },            // begin offscreen group
    PopIsolated { opacity: f32 },             // composite group into parent
    PushClip { rect: Rect }, PopClip,
    Fill { rect: Rect, color: Color },        // backgrounds
}
```

### Invalidation

| Change (from `ChangeKind` and `PropMask`) | Action |
| --- | --- |
| `Props(TRANSFORM)` , `Props(OPACITY)`, `Props(VISIBILITY)`, `Moved`, `Props(ORDER)` | Mark frame dirty; keep content |
| `Props(GEOMETRY)`, `Props(PAINT)`, `Props(TEXT)`, `Props(ADJUSTMENTS)` | Drop that node's content entries; mark dirty |
| `Inserted` | Mark dirty; content produced on demand |
| `Removed` | Drop content entries; mark dirty |
| `Props(NAME)`, `Props(LOCK)`, `Props(EXTENSIONS)` | No action |
| `Assets` | Drop dependent asset textures |
| Viewport change | Mark dirty |

**File-format impact:** none.

## 7. API or engine interfaces

| Interface | Kind | Description |
| --- | --- | --- |
| `Renderer::new(surface_or_headless, config) -> Result<Renderer, RenderError>` | Rust | Adapter selection with backend preference |
| `Renderer::resize(size, device_pixel_ratio)` | Rust | Screen mode |
| `Renderer::apply_changes(&ChangeSet)` | Rust | Invalidation |
| `Renderer::render(request) -> FrameOutcome` | Rust | `Complete` or `Refining` (content pending) |
| `Renderer::render_to_image(request) -> Result<ImageBuffer, RenderError>` | Rust | Export mode with read-back; asynchronous where the platform requires |
| `Renderer::register_producer(Box<dyn ContentProducer>)` | Rust | Extension point |
| `Renderer::memory_stats()` | Rust | Cache and pool bytes |
| `Session::render_frame()` | Engine | Called on the host's frame callback |
| `chromavel render <file> --page --artboard --scale -o out.png` | CLI | Export mode |

| Code | When |
| --- | --- |
| `gpu.unavailable` | No adapter or required capability missing |
| `gpu.device_lost` | Notice; renderer recovers |
| `render.target_too_large` | Requested size exceeds limits even with tiling |
| `render.out_of_memory` | Allocation failed after cache eviction |

## 8. UI requirements

No direct UI. Visible conventions fixed here: the pasteboard color comes from the UI theme through `SessionConfig`; artboards show a one-device-pixel outline in screen mode; transparent artboard backgrounds show a checkerboard in screen mode only.

## 9. Edge cases

| Case | Expected behavior |
| --- | --- |
| Zero-size target (collapsed panel) | Skip rendering; resume on resize |
| Group at opacity 1, or with a single drawable descendant | No isolation; opacity multiplied into the descendant |
| Nested semi-transparent groups | Nested isolation; pooled targets reused |
| Node opacity 0 | Skipped entirely (not drawn, not isolated) |
| Node far outside the target | Culled; no content production |
| Isolated group larger than the target | Isolation target is clipped to the visible region |
| Fractional device-pixel ratio | Target size rounded to whole pixels; no blurring from mismatched sizes |
| Content pending | Placeholder drawn; `FrameOutcome::Refining`; another frame requested |
| Cache budget exceeded within a single frame | Evict entries not used this frame; if still exceeded, draw anyway and report a notice |
| Device lost mid-frame | Frame abandoned; state rebuilt; next frame complete |
| Artboard with transparent background in export | Transparent output unless a background color is requested |

## 10. Testing scenarios

| ID | Level | Scenario | Covers |
| --- | --- | --- | --- |
| T-1 | Golden | Three overlapping rectangles: order | FR-1 |
| T-2 | Golden | Nested groups with rotation and scale | FR-1 |
| T-3 | Golden | Child extending beyond artboard, clip on and off | FR-3 |
| T-4 | Golden | Group opacity versus per-child opacity (must differ) | FR-4 |
| T-5 | Golden | Semi-transparent color over color: premultiplied, gamma-space result equals computed expected values | FR-6 |
| T-6 | Golden | Screen mode at device-pixel ratio 1, 1.5, 2 | FR-7 |
| T-7 | Golden | Export mode with transparent background; alpha channel verified | FR-7, FR-8 |
| T-8 | Unit | Invalidation table: each change kind produces the specified cache action (using a counting producer) | FR-10 |
| T-9 | Integration | No draw calls issued across idle frames | FR-9 |
| T-10 | Integration | Simulated device loss then successful render | FR-11 |
| T-11 | Stress | Cache stays within budget with 5,000 distinct contents | TR-3 |
| T-12 | Performance | 1,000 rectangles frame time | TR-2 |
| T-13 | Cross-backend | Golden set on WebGPU, WebGL2 (browser) and the CI software adapter | TR-1, TR-4 |

## 11. Acceptance criteria

- [ ] All golden tests pass on every backend in the test matrix.
- [ ] A 50% group with overlapping children renders as a flattened group.
- [ ] Changing only a node's transform or opacity produces no content production (verified by the counting producer).
- [ ] An idle editor issues no GPU commands.
- [ ] The CLI renders a document to a PNG matching the browser's rendering within tolerance.
- [ ] A new node kind can be rendered by registering a producer, with no compositor changes.

## 12. Dependencies

| Kind | Item |
| --- | --- |
| Requires | M1.4 (accepted rendering ADRs), M1.6 (golden harness), SPEC-ENG-001, change records from SPEC-ENG-002 |
| Third-party libraries | `wgpu` (MIT OR Apache-2.0), `bytemuck` |
| Enables | M2.5 – M2.7 producers, M3.x overlays, M3.12 export, all later rendering milestones |

## 13. Implementation checklist

- [ ] 1. Device and surface management with backend selection, resize, headless mode.
- [ ] 2. Texture and render-target pools with byte accounting.
- [ ] 3. Quad pipeline (instanced, premultiplied blending) and solid-fill pipeline; shader validation in CI.
- [ ] 4. Scene build: visible traversal, world transforms, culling, draw-list generation without isolation.
- [ ] 5. Solid-rectangle producer; first golden tests (T-1, T-2).
- [ ] 6. Artboard backgrounds, clipping, screen decorations (T-3).
- [ ] 7. Group-opacity isolation with pooled targets (T-4, T-5).
- [ ] 8. Export mode and read-back; CLI `render` (T-7).
- [ ] 9. Content cache with keys, LRU eviction and budget (T-11).
- [ ] 10. Invalidation from change sets; dirty tracking; idle behavior (T-8, T-9).
- [ ] 11. Frame scheduling through the host; `FrameOutcome`; placeholder path.
- [ ] 12. Device-loss recovery (T-10); capability errors.
- [ ] 13. Cross-backend golden run and performance test (T-12, T-13).
- [ ] 14. Update specification status and milestone.

## Open questions

| # | Question | Needed by | Resolution |
| --- | --- | --- | --- |
| 1 | Surface format handling per backend so that gamma-space blending is exact | M1.4 | From the spike report |
| 2 | Whether screen-mode rendering should use a persistent artboard cache texture to speed up panning | After measurements in M3.1 | Open; premature until measured |

## Change log

| Date | Change |
| --- | --- |
| 2026-12-15 | Created |
