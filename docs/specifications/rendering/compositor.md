# SPEC-RND-001 — Compositor

| | |
| --- | --- |
| **Status** | Implemented (2026-12-16); approved under the maintainer's standing instruction of 2026-12-16 |
| **Milestone** | [M2.4](../../roadmap/phase-02-core-engine.md#m24--compositor) |
| **Features** | ED-01 (rendering), LY-05, LY-09 |
| **Priority** | P0 |
| **Owner crates and packages** | `chromavel-render`; wiring in `chromavel-engine`, `chromavel-cli` |
| **Last updated** | 2026-12-16 |

## 1. Feature overview

The first production version of the renderer: it draws a document's pasteboard, artboards and nodes with correct transforms, order, clipping and opacity, to a screen surface or an offscreen image. It establishes the structures later rendering work extends: scene build, content cache, composite plan, invalidation and frame scheduling.

In this milestone the only content producer draws solid rectangles (shapes of rectangle geometry with a solid fill); images (M2.5), shapes (M2.6) and text (M2.7) add producers without changing the compositor. Out of scope: blend modes other than normal (M4.4), adjustments (M4.1), effects, masks, overlays (M3.2).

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
- **Clipping:** artboard clipping uses a scissor rectangle when the artboard is axis-aligned in the target and is otherwise to be implemented with an isolated target; until T-0272 the children of a turned artboard are clipped to its bounds in the target (TD-56).
- **Surface format:** an sRGB-encoded 8-bit surface is *not* used for blending, because compositing must happen on gamma-encoded values; the surface is treated as linear storage of already-encoded values. This must be verified per backend in M1.4 and in golden tests.
- The M1.4 spike code is reused only if it satisfies this specification and the coding standards.
- **Target formats in M2.4.** Every compositor target (the surface, export targets and isolation targets) is 8-bit and not sRGB-encoded: `Rgba8Unorm`, or `Bgra8Unorm` where a browser surface offers only that (spike report, finding 1). Content in M2.4 is 8-bit, so blending exactly in 8 bits loses nothing and T-5 can check computed values. The 16-bit float intermediates of [ADR-009](../../architecture/technical-decisions.md#adr-009-color-pipeline) arrive with the first chain of passes that carries more than 8 bits of precision from one pass to the next (M4.5; the fused adjustment chain of M4.1 is a single pass and needs none, [SPEC-IMG-001](../image-processing/adjustment-pipeline.md) TR-3), together with the dithered final pass.
- **Swatches.** A solid color is content too: the renderer keeps a swatch atlas, one texel per color, sampled at the texel's center. Solid content, artboard backgrounds and outlines therefore share one texture and batch into one instanced draw; `DrawItem::Fill` is drawn by the quad pipeline with a swatch, so there is no separate fill pipeline. Gradients (M5.1) are produced as textures like other content.
- **Producers.** Shapes are drawn by SPEC-VEC-001's `VectorProducer` (M2.6), which replaced the M2.4 `SolidRectangleProducer` ([TD-34](../../tasks/technical-debt.md), resolved); images by `ImageProducer` (SPEC-AST-001). Producers receive a `ProduceRequest` with the scale bucket and the visible region in local units, and may place small content in the shared content atlas (`ProduceContext::upload_content`: up to 256 texels a side, on 2,048-texel pages with a transparent gutter) so that many nodes batch into one draw.
- **Drawable descendants.** For the isolation rule, a descendant is drawable when it is visible, has an opacity above 0, is not culled, and its kind has a producer, or it is an artboard with a background. The rule applies to artboards as well as groups; an unknown container kind composites its children like a group.
- **Isolation targets** cover the group's bounds in target pixels, rounded out to whole pixels and clipped to the target (edge case "isolated group larger than the target"). They come from a pool keyed by power-of-two size classes and are reused within and across frames.
- **Screen space.** The viewport follows [SPEC-EDT-001](../editor/viewport-navigation.md#6-data-structures): `origin` is the page point at the target's top-left and `zoom` CSS pixels per page unit. A page point `p` lands at device pixel `(p - origin) × zoom × device_pixel_ratio`. The target size and ratio come from `Renderer::resize`, for a surface and for headless screen-mode rendering alike.
- **Testing on a GPU.** Tests that need an adapter (golden images, and the renderer's integration tests T-9 – T-11) run on the software adapter in the golden job; `just test-golden` runs both. T-8 needs no GPU: invalidation is tested on the renderer's bookkeeping with a counting producer.
- **Browser rendering.** The editor's canvas, its transfer to the worker and `SetCanvasSize` belong to [SPEC-EDT-001](../editor/viewport-navigation.md) (M3.1). For T-13 and the CLI-versus-browser criterion, the browser test replays each golden scene script as commands in the editor's live session of the test-hooks build, and a test hook (`Session::debug_capture`, test-hooks builds only) sets the canvas to the scene's size and exact view, draws, and once no font load, decode or refinement is pending reads the same frame back (or exports the first artboard); the test compares it with the reference using `chromavel compare --tolerance cross-backend`. Until T-0177 the scenes ran through a separate harness on `/dev/compositor`, which is removed with the M1.4 spike ([TD-35](../../tasks/technical-debt.md), [TD-37](../../tasks/technical-debt.md)).
- **Lost WebGL2 context.** `wgpu` does not report it as a lost device, so the engine worker watches the editor's canvas: no frames while the context is lost, and the canvas is attached again (a new renderer) once the browser restores it ([TD-42](../../tasks/technical-debt.md), resolved).

## 6. Data structures

```rust
pub struct Renderer { /* device, queue, pipelines, caches, pools */ }

pub struct RendererConfig {
    pub pasteboard: Color,           // from the UI theme; the bridge carries it from M3.1
    pub artboard_outline: Color,     // screen mode only
    pub cache_budget_bytes: u64,     // content cache and pooled targets (TR-3)
}

pub enum RenderTarget {              // what Renderer::new draws to
    Surface { instance: wgpu::Instance, surface: wgpu::Surface<'static> },
    Headless { adapter: AdapterPreference },   // native: CLI, tests; render() draws into a kept texture
}

pub struct Viewport {
    pub origin: Point,               // page point at the target's top-left
    pub zoom: f64,                   // CSS px per page unit
}

pub struct RenderRequest<'a> {
    pub document: &'a Document,
    pub page: PageId,
    pub mode: RenderMode<'a>,
    pub text: &'a Typesetter,                 // SPEC-TYP-001
    pub adjustments: &'a AdjustmentRegistry,  // lent by the session (SPEC-IMG-001, ADR-027)
    pub unadjusted: &'a BTreeSet<NodeId>,     // images drawn without their chains: the compare preview (SPEC-IMG-001 FR-22); `NO_NODES` elsewhere
}

pub enum RenderMode<'a> {
    Screen { viewport: Viewport },   // size and device-pixel ratio from resize()
    Export {
        area: ExportArea<'a>,
        scale: f64,
        background: Option<Color>,
        omit_artboard_background: bool, // leaves the exported artboard's background out
        tile: Option<PixelRect>,         // a whole-pixel part of the output as the target
    },
}

/// Part of an export's output, in output pixels (SPEC-EXP-001 FR-22).
pub struct PixelRect { pub x: u32, pub y: u32, pub width: u32, pub height: u32 }

pub enum ExportArea<'a> {
    Artboard(NodeId),                // that artboard and its descendants only
    Region(Rect),                    // everything on the page within a page-space rectangle
    Nodes(&'a [NodeId]),             // these subtrees alone, in order, with their ancestors'
                                     // transforms, over the union of their visual bounds;
                                     // hidden ones left out (SPEC-EDT-008 FR-24)
}

pub enum FrameOutcome { Complete, Refining, Skipped }  // Skipped: zero-size target or nothing dirty

pub enum NodeKindTag { Artboard, Group, Shape, Image, Text, Unknown }

pub struct ContentKey(pub u64);      // node ID and producer key hashed together
pub struct ScaleBucket(pub i32);     // texels per local unit = sqrt(2)^bucket

/// Content of one node in its local space.
pub struct Content {
    pub texture: TextureHandle,      // a texture or a swatch-atlas page
    pub local_rect: Rect,            // where the texture maps in node-local units
    pub uv: Rect,                    // sub-region for atlased or padded textures
    pub scale: f64,                  // texels per local unit this was produced at
}

pub trait ContentProducer {
    fn kind(&self) -> NodeKindTag;
    /// Key that changes whenever the produced pixels would change.
    fn cache_key(&self, node: &Node, scale_bucket: ScaleBucket) -> ContentKey;
    /// Produce or schedule production. May return Pending with a placeholder.
    /// `Empty`: the node draws nothing (for example, it has no fill).
    fn produce(&self, ctx: &mut ProduceContext, node: &Node, scale_bucket: ScaleBucket)
        -> ProduceResult;
}

pub enum ProduceResult { Ready(Content), Empty, Pending { placeholder: Option<Content> } }

/// What a producer can allocate: textures from RGBA8 premultiplied pixels, and swatches.
impl ProduceContext<'_> {
    pub fn upload(&mut self, width: u32, height: u32, rgba: &[u8]) -> Result<TextureHandle, RenderError>;
    pub fn swatch(&mut self, color: Color) -> Content;  // a unit-square content of one color
}

enum DrawItem {
    Quad { content: Content, transform: Affine, opacity: f32 },
    PushIsolated { bounds: Rect },            // begin offscreen group
    PopIsolated { opacity: f32 },             // composite group into parent
    PushClip { rect: Rect }, PopClip,
    Fill { rect: Rect, color: Color },        // backgrounds, outlines; a swatch quad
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
| `Renderer::new(target: RenderTarget, config) -> Result<Renderer, RenderError>` | Rust | Adapter selection with backend preference; asynchronous in browsers |
| `Renderer::resize(size, device_pixel_ratio)` | Rust | Screen mode |
| `Renderer::apply_changes(&ChangeSet)` | Rust | Invalidation |
| `Renderer::render(request) -> Result<FrameOutcome, RenderError>` | Rust | Screen mode to the surface: `Complete`, `Refining` (content pending) or `Skipped` |
| `Renderer::render_to_image(request) -> Result<PendingReadback, RenderError>` | Rust | Either mode into an offscreen target with read-back (FR-8); polled in browsers, `wait()` natively |
| `Renderer::render_to_image_settled(request) -> Result<(PendingReadback, bool), RenderError>` | Rust | The same, and whether content was still loading when the target was drawn: the export task draws such a tile again (SPEC-EXP-001 FR-20) |
| `export_output_size(width, height, scale) -> Option<[u32; 2]>` | Rust | An export's output size: each side times the scale, rounded up, except that a product within 0.000001 of a whole number is that number; at least 1 (SPEC-EXP-001 FR-2) |
| `PendingReadback::block()` | Rust, native | Waits until the read-back has completed, so that the next `poll` has the image |
| `Renderer::register_producer(Box<dyn ContentProducer>)` | Rust | Extension point |
| `Renderer::memory_stats()` | Rust | Cache and pool bytes |
| `Renderer::stats()` | Rust | Draw calls, content productions and evictions of the last frame, and whether it exceeded the budget after eviction, for T-8 – T-11 and `FrameStats` (M3.1); adjustment passes of the last frame, and pipelines compiled and chains failed since the device was created (SPEC-IMG-001) |
| `Host::request_frame()` | Engine | Added to `Host` (SPEC-ENG-003): the session asks for a frame callback when the document, viewport or pending content needs one; hosts without a display ignore it |
| `Session::attach_renderer(Renderer)`, `Session::render_frame() -> Option<Result<FrameOutcome, RenderError>>` | Engine | The session feeds each transaction's `ChangeSet` to the renderer and requests a frame; the host calls `render_frame` on its frame callback; `None` without a renderer or document. The browser canvas is attached in M3.1 |
| `Session::set_viewport(Viewport)` | Engine | The view `render_frame` draws, of the document's first page, until the viewport commands and page switching of SPEC-EDT-001 (M3.1) |
| `Renderer::recover()`, `Session::recover_renderer()` | Rust, Engine | Asynchronous: a new adapter and device after `gpu.device_lost`, with empty caches; the size, settings and producers stay (FR-11) |
| `Renderer::needs_frame()`, `Renderer::invalidate()` | Rust | Whether something is dirty; drop all content and mark dirty for another document |
| `chromavel render <script.json> [--page N] [--artboard N] [--scale S] [--background RRGGBBAA] -o out.png` | CLI | Export mode. The script is a JSON array of bridge commands (`Command`, SPEC-ENG-003) executed by a session; pages and artboards are numbered from 0; without `--page`, the page that is active when the script ends, and a project file's first page (SPEC-EDT-012); without `--artboard`, the page's first artboard. Project files replace scripts as input in M2.8. Without a script, `--scene spike` renders the M1.4 scene as before |

| Code | When |
| --- | --- |
| `gpu.unavailable` | No adapter or required capability missing |
| `gpu.error` | A GPU validation error or a failed surface |
| `gpu.device_lost` | Notice; renderer recovers |
| `render.target_too_large` | Requested size exceeds limits even with tiling |
| `render.invalid_request` | A request the renderer cannot serve: a scale that is not finite and positive, an artboard not on the page, an export through `render` instead of `render_to_image` |
| `render.out_of_memory` | Allocation failed after cache eviction |

## 8. UI requirements

No direct UI. Visible conventions fixed here: the pasteboard color comes from the UI theme through `RendererConfig` (carried by `SessionConfig` from M3.1); artboards show a one-device-pixel outline in screen mode; transparent artboard backgrounds show a checkerboard in screen mode only.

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
| T-13 | Cross-backend | Golden set in the browser through the editor's session (WebGL2 on SwiftShader in CI's Chromium and in Firefox, WebGPU in Chromium locally with `CHROMAVEL_E2E_GPU=1`) and on the CI software adapter; a lost WebGL2 context is followed by a frame within tolerance | TR-1, TR-4, FR-11 |
| T-14 | Unit | Isolation rule: single drawable descendant, opacity 1 and opacity 0 produce no isolation; nested semi-transparent groups produce nested isolation | Section 5, edge cases |
| T-15 | Unit | Scene build: hidden subtree skipped, node far outside the target culled without production, zero-size target skipped | FR-5, edge cases |

## 11. Acceptance criteria

- [x] All golden tests pass on every backend in the test matrix: the software adapter (Lavapipe, `just test-golden`), WebGL2 in Chromium (SwiftShader) and Firefox, and WebGPU in Chromium on a GPU (`apps/web/e2e/compositor.spec.ts` with `CHROMAVEL_E2E_GPU=1`); WebKit runs in CI.
- [x] A 50% group with overlapping children renders as a flattened group (T-4, `compositor_group_opacity`).
- [x] Changing only a node's transform or opacity produces no content production (verified by the counting producer, `changes_drop_or_keep_content_by_the_table`).
- [x] An idle editor issues no GPU commands: verified on the renderer (T-9) and through the session (`render_frame` returns `Skipped` without encoding); the editor canvas attaches the session's renderer in M3.1.
- [x] The CLI renders a document to a PNG matching the browser's rendering within tolerance: `chromavel render tests/golden/scenes/export.json --scale 2` and the browsers' export of the same script (WebGPU and WebGL2 in Chromium, WebGL2 in Firefox) differ in 0 of 40,000 pixels.
- [ ] A new node kind can be rendered by registering a producer, with no compositor changes.

## 12. Dependencies

| Kind | Item |
| --- | --- |
| Requires | M1.4 (accepted rendering ADRs), M1.6 (golden harness), SPEC-ENG-001, change records from SPEC-ENG-002 |
| Third-party libraries | `wgpu` (MIT OR Apache-2.0), `bytemuck` |
| Enables | M2.5 – M2.7 producers, M3.x overlays, M3.12 export, all later rendering milestones |

## 13. Implementation checklist

- [x] 1. Device and surface management with backend selection, resize, headless mode.
- [x] 2. Texture and render-target pools with byte accounting.
- [x] 3. Quad pipeline (instanced, premultiplied blending); solid fills are swatch quads on it (section 5); shader validation in CI.
- [x] 4. Scene build: visible traversal, world transforms, culling, draw-list generation without isolation.
- [x] 5. Solid-rectangle producer; first golden tests (T-1, T-2).
- [x] 6. Artboard backgrounds, clipping, screen decorations (T-3).
- [x] 7. Group-opacity isolation with pooled targets (T-4, T-5).
- [x] 8. Export mode and read-back; CLI `render` (T-7).
- [x] 9. Content cache with keys, LRU eviction and budget (T-11).
- [x] 10. Invalidation from change sets; dirty tracking; idle behavior (T-8, T-9).
- [x] 11. Frame scheduling through the host; `FrameOutcome`; placeholder path.
- [x] 12. Device-loss recovery (T-10); capability errors.
- [x] 13. Cross-backend golden run (through `/dev/compositor`, through the editor's session since T-0177) and performance test (T-12, T-13).
- [x] 14. Update specification status and milestone.

## Open questions

| # | Question | Needed by | Resolution |
| --- | --- | --- | --- |
| 1 | Surface format handling per backend so that gamma-space blending is exact | M1.4 | Resolved by the [spike report](../../architecture/technical-decisions.md#spike-report-m14-2026-12-15), finding 1: every backend offers an 8-bit non-sRGB surface format (`Rgba8Unorm`, or `Bgra8Unorm` on Firefox's WebGPU); readback swaps BGRA |
| 2 | Whether screen-mode rendering should use a persistent artboard cache texture to speed up panning | After measurements in M3.1 | Open; premature until measured |
| 3 | Float intermediate targets in the compositor | M2.4 | Not in M2.4: all content is 8-bit, so targets are 8-bit (section 5); float intermediates arrive with the first multi-pass adjustment chain (M4.5, SPEC-IMG-001 TR-3; first planned for M4.1). Maintainer's standing instruction, 2026-12-16 |

## Change log

| Date | Change |
| --- | --- |
| 2026-12-15 | Created |
| 2026-12-16 | Reviewed against ADR-003, ADR-009, the M1.4 spike report, SPEC-ENG-001 – 003 and SPEC-EDT-001, and approved under the maintainer's standing instruction (2026-12-16): 8-bit targets in M2.4, swatch atlas instead of a fill pipeline, the M2.4 producer's scope, drawable descendants, isolation-target pool, screen space as in SPEC-EDT-001, GPU tests in the golden job, `/dev/compositor` for browser goldens, the spike kept until M3.1; data structures and interfaces made concrete (`RendererConfig`, `RenderTarget`, `ExportArea`, `FrameOutcome::Skipped`, `ProduceResult::Empty`, `ProduceContext`, `Renderer::stats`, `Host::request_frame`, `Session::attach_renderer`, CLI scripts); T-14 and T-15 added; open question 1 resolved, 3 added and resolved; steps mapped to T-0147 – T-0150 and T-0046 |
| 2026-12-16 | Steps 1 – 7 done (T-0147): `chromavel-render` with `Renderer`, `RendererConfig`, `RenderTarget`, the swatch atlas, pooled targets, the quad pipeline, the scene build and `SolidRectangleProducer`. The `DrawItem` list is executed as a tree of layers, one per target (`frame.rs`). Golden scenes are command scripts in `tests/golden/scenes/` (T-1 – T-6 in `crates/chromavel-cli/tests/golden.rs`); T-14 and T-15 are GPU tests in `chromavel-render`, run by `just test-golden` |
| 2026-12-16 | Step 8 done (T-0148): `RenderMode::Export` with `ExportArea`, scale and background, read back through `render_to_image`; error code `render.invalid_request` added; `chromavel render <script.json>` exports an artboard of a command script, and without a script still draws the spike scene. T-7 is the golden `export-transparent` and a CLI end-to-end test |
| 2026-12-16 | Steps 9 – 10 done (T-0149): least-recently-used eviction of content not used in the current frame while content and pooled targets exceed the budget, with `RenderStats::evictions` and `over_budget` (the "notice" of the budget edge case); productions counted per frame; `Renderer::apply_changes` by the invalidation table, with `Document` changes taking no action and `Assets` marking dirty until images (M2.7); `render` skips a frame with nothing dirty and the same page, viewport and size; a headless renderer's `render` draws into a texture it keeps, for tests and benchmarks. T-8 is a unit test of the table and a GPU test with a counting producer; T-9 and T-11 are GPU tests |
| 2026-12-16 | Steps 11 – 12 done (T-0150): `Host::request_frame`; `Session::attach_renderer`, `render_frame`, `set_viewport` (added: the view the session draws until M3.1) and `recover_renderer`; every change set of a command, undo, redo, interaction preview or cancel, and remote transaction goes to the renderer, and another document invalidates it; `Refining` asks for another frame. `Renderer::recover` asks for a new adapter, since a browser adapter gives one device only. Natively a destroyed device is reported from the device's maintenance, so `Gpu::check` polls without blocking. Capability errors (FR-12) are `gpu.unavailable` from `Renderer::new`, as since step 1. T-10 is a renderer GPU test and a session test |
| 2026-12-16 | Steps 13 – 14 done (T-0046); status Implemented. The command scripts moved to `chromavel_engine::script` (feature `script`) so that the browser runs the same scripts: `CompositorHarness` in `chromavel-wasm` (TD-37), the compositor worker and client in `engine-client`, and `/dev/compositor`. T-13 is `apps/web/e2e/compositor.spec.ts`: every golden reference within the cross-backend tolerance on WebGL2 (Chromium with SwiftShader, Firefox) and WebGPU (Chromium on a GPU). T-12 is `perf_1000_rectangles_composite_in_under_4_ms`, measured at 0.23 ms per frame (1920 × 1080, 3 draw calls) on a desktop AMD Radeon RX 9060 XT; the reference laptop was not available |
| 2026-12-16 | SPEC-VEC-001 (T-0158): `ContentProducer::cache_key` and `produce` take a `ProduceRequest` (scale bucket and visible region); `VectorProducer` replaces `SolidRectangleProducer`; the content atlas keeps shapes batched (T-12: 0.29 ms, 3 draw calls); leaves are culled by visual bounds, which include strokes |
| 2026-12-16 | SPEC-EDT-001 (T-0070): the pasteboard color follows the theme through a `SetPasteboard` command and `Renderer::set_pasteboard` instead of `SessionConfig`, which cannot follow a theme switch; the editor canvas attaches the session's renderer in M3.1 |
| 2026-12-17 | T-0177: T-13 runs through the editor's live session in the test-hooks build (`Session::debug_capture`, `debugCaptureScreen` and `debugCaptureExport` in `chromavel-wasm`, the worker's `debug_capture` message); the session picks the backend, so WebGL2 is no longer forced where WebGPU exists. `CompositorHarness`, `/dev/compositor` and the M1.4 spike are removed (TD-24, TD-35, TD-37). A lost WebGL2 context is handled by the engine worker (TD-42), checked in `compositor.spec.ts`. |
| 2026-12-18 | T-0191: FR-2's screen-mode shadow is drawn: rings of one device pixel outside the artboard outline, 12 CSS pixels wide, fading outward, in `RendererConfig::artboard_shadow` (never under the artboard, never in export mode); the screen-mode golden references are regenerated |
| 2026-12-19 | [SPEC-EDT-008](../editor/clipboard-shortcuts-and-context-menus.md) (T-0064) plans one addition to export mode, built by T-0225: `ExportArea::Nodes`, a set of subtrees drawn alone with their page transforms over the union of their visual bounds, for the picture of the selection on the clipboard; M3.12 can use it for exporting a selection |
| 2026-12-19 | `ExportArea::Nodes(&'a [NodeId])` built (T-0225), so `RenderMode` and `ExportArea` take a lifetime: the nodes are drawn with their ancestors' transforms but without their ancestors' opacity or clipping, nodes that are hidden or have a hidden ancestor are left out, and a set with nothing to draw is `render.invalid_request`. Golden `selection` (SPEC-EDT-008 T-13) |
| 2026-12-20 | [SPEC-EXP-001](../export/raster-export.md) (T-0081) plans two additions to export mode, built by T-0240 and taken into section 6 then: `omit_artboard_background`, which leaves the exported artboard's background paint out (the transparent PNG), and `tile`, a whole-pixel rectangle of the output that becomes the target, so that the export task renders outputs of any size in tiles of at most 2,048 px and stitches them (TR-7, TD-36). The export size rounds up, except that a product within 0.000001 of a whole number is that number. An untiled request above the device's limit still fails with `render.target_too_large` |
| 2026-12-20 | T-0240 builds the two additions to export mode in section 6: `omit_artboard_background` leaves the background paint of an exported artboard out, and `tile` renders one whole-pixel rectangle of the output into a target of its size, the page-to-pixel transform moved by the tile's origin, so that stitched tiles are the untiled picture (SPEC-EXP-001 T-5). The output size is `export_output_size`; a tile outside the output is `render.invalid_request`. `render_to_image_settled` also reports whether content was loading. TR-7 holds through the export task, which never asks for a target above the device's limit; TD-36 is resolved. Asset textures shown by cached content are no longer evicted by the frame that draws that content, which drew a freed texture under a small asset budget (found by SPEC-EXP-001 T-15) |
| 2026-12-20 | [SPEC-IMG-001](../image-processing/adjustment-pipeline.md) (T-0244): the fused adjustment chain of M4.1 is one pass into 8-bit content, so the float intermediates of section 5 and open question 3 move to the first multi-pass chain (M4.5). It plans additions built by T-0247 and taken into section 6 then: `RenderRequest.adjustments`, `ProduceRequest.adjustments`, and three counters in `RenderStats` |
| 2026-12-20 | T-0247 builds the additions SPEC-IMG-001 planned: `RenderRequest.adjustments` (and `text`, which section 6 lacked), `ProduceRequest.adjustments`, and `RenderStats::adjustment_passes` (of the last frame), `adjustment_pipelines` and `adjustment_failures` (since the device was created), with `Renderer::take_adjustment_failures` for the session's notice. The image producer runs an image's chain as one pass into a content texture of its own; `Props(ADJUSTMENTS)` drops that node's content as the invalidation table states. Device-loss recovery rebuilds the pipeline cache |
| 2026-12-20 | T-0252 ([SPEC-IMG-001](../image-processing/adjustment-pipeline.md) FR-22, TR-15): `RenderRequest.unadjusted`, the set of image nodes drawn as if their chains were empty (`NO_NODES`, an empty set, for every request but the session's screen frame), carried to `ProduceRequest.unadjusted`, which the image producer reads in `cache_key` and `produce` alike; and `Renderer::invalidate_nodes`, which drops the content of the nodes that enter or leave the set |
| 2026-12-22 | T-0268: section 5 no longer says that artboards cannot be rotated, which the select tool allows since M3.4; the clip of a turned artboard is its bounds until T-0272 builds the isolated one (TD-56, KL-53) |
