# Rendering Engine

How a document becomes pixels, on screen and in exports. Decisions behind this design: [ADR-003](technical-decisions.md#adr-003-wgpu-as-the-rendering-backend), [ADR-004](technical-decisions.md#adr-004-vector-and-text-content-rasterized-into-cached-textures), [ADR-009](technical-decisions.md#adr-009-color-pipeline), [ADR-014](technical-decisions.md#adr-014-one-gpu-implementation-of-image-adjustments). The first implementation is specified in [SPEC-RND-001](../specifications/rendering/compositor.md).

## Principles

1. **The renderer reads the document and never changes it.**
2. **One pipeline for screen and export.** Export is the same graph at a different scale and target.
3. **Cache content, composite every frame.** Expensive per-node work (decode, rasterize, filter) is cached in textures; a frame is mostly blending.
4. **Baseline first.** Everything must work within WebGL2-level capabilities.
5. **Never block interaction.** If the correct result is not ready, draw the best available approximation and refine.

## Technology evaluation

| Technology | Role in Chromavel | Limitations considered |
| --- | --- | --- |
| **WebGPU** | Preferred backend through `wgpu` | Not available on every device and browser configuration; a fallback is mandatory |
| **WebGL2** | Fallback backend through `wgpu` | No compute shaders or storage textures; float render targets need an extension; lower limits; some driver quirks |
| **Canvas 2D** | Not used for rendering. Used by the host only for incidental tasks such as browser-side image decoding | No custom shaders; inconsistent across browsers; unavailable natively |
| **Rust rendering libraries** | CPU rasterizer for vector and text content; Vello tracked as a future GPU rasterizer | CPU cost for large vectors; Vello's main path needs compute shaders |
| **GPU image processing** | All adjustments, filters, blend modes and effects as fragment-shader passes | Requires a GPU everywhere; cross-GPU rounding differences |
| **SVG rendering** | Not a render path. SVG is imported into native nodes ([M7.2](../roadmap/phase-07-import-export.md)) | Unsupported SVG features are rasterized or reported at import |
| **Text rendering** | Shaped and laid out by `chromavel-text`; glyph outlines rasterized like vectors | Editing behavior is our responsibility; color emoji need special handling |

## Pipeline

```mermaid
flowchart LR
    Doc["Document<br/>+ change set"] --> Scene["Scene build<br/>visible nodes, world transforms, culling"]
    Scene --> Content["Content resolve<br/>per-node textures from cache"]
    Content -->|miss| Produce["Produce content<br/>decode · rasterize · filter"]
    Produce --> Cache[("Content cache")]
    Cache --> Content
    Content --> Plan["Composite plan<br/>draw list + isolated groups"]
    Plan --> Comp["Composite passes"]
    Comp --> Overlay["Overlay pass<br/>selection, handles, guides"]
    Overlay --> Present["Present to surface"]
    Comp --> Readback["Read back<br/>(export only)"]
```

### 1. Scene build

Walk the visible part of the tree, compute world transforms and bounds, cull nodes outside the target rectangle. The MVP traverses the whole tree each frame; a spatial index is added when large documents require it ([TD-05](../tasks/technical-debt.md)).

### 2. Content resolve

Each drawable node has **content**: a texture (or tile set) in the node's local space.

| Node kind | Content source | Cache key includes |
| --- | --- | --- |
| Image | Decoded asset, mip chain, then the adjustment chain | Asset hash, adjustment parameters, mip level |
| Shape, path | Rasterized fill and stroke | Geometry, paint, stroke, scale bucket |
| Text | Rasterized glyph runs | Text layout revision, paint, scale bucket |
| Raster layer (Phase 8) | Tile textures | Tile revision |
| Group | No content of its own unless isolated | — |

### 3. Composite plan

Nodes are drawn back to front. Drawing directly into the parent target with fixed-function premultiplied alpha blending is the fast path. A node or group needs an **isolated offscreen target** when any of these hold:

- group opacity below 1 with more than one child,
- a blend mode other than normal,
- a mask or clip,
- an effect (shadow, blur),
- it is an adjustment layer's backdrop.

Blend modes other than normal cannot use fixed-function blending. The compositor copies the affected backdrop region to a texture and runs a blend shader with both source and backdrop as inputs. This costs one copy per non-normal node and is why isolation is avoided unless required.

### 4. Overlay

Editor chrome is produced by tools and the selection system as an `OverlayList` of primitives (lines, rectangles, handles, labels) in screen space, drawn after the document at device-pixel precision. Rectangles and lines exist (SPEC-EDT-003, `chromavel_render::overlay`): they are solid quads from the swatch atlas appended to the root layer, so they need no pipeline of their own, and a changed overlay redraws the frame without new content; handles and labels come with the tools that need them. Overlays are never part of exports. Drawing them in the engine keeps them perfectly in step with content ([ADR-005](technical-decisions.md#adr-005-engine-in-a-dedicated-worker-single-threaded)).

### 5. Present or read back

On screen the result is presented to the canvas surface. For export the target texture is read back in tiles and handed to an encoder.

## Backend baseline

All required rendering must work with this capability set:

| Capability | Baseline assumption |
| --- | --- |
| Shader stages | Vertex and fragment only |
| Texture formats | `RGBA8Unorm` sampling and rendering; `RGBA16Float` rendering where the device supports it ([OQ-06](open-questions.md#oq-06-float-render-targets-on-webgl2)) |
| Maximum texture size | Queried at runtime; design for 4,096 minimum; larger content is tiled |
| Reading the framebuffer in a shader | Not available; use explicit copies |
| Multisampling | Not relied upon; anti-aliasing comes from the rasterizer |

Optional accelerations (compute-based blur, GPU vector rasterization) may be added for capable devices only when the baseline path exists and both pass the same golden tests.

## Color and precision

Defined by [ADR-009](technical-decisions.md#adr-009-color-pipeline):

- Textures hold premultiplied alpha.
- Compositing uses gamma-encoded sRGB values.
- Passes that need linear light convert on entry and exit.
- Intermediate targets are 16-bit float when available; the final target is 8-bit with dithering when the source had higher precision.

## Vector content

1. The node's geometry (parametric shape or path) is converted to a `kurbo` path in local coordinates.
2. Fill and stroke are rasterized by the `Rasterizer` implementation at the **scale bucket** resolution.
3. The result is uploaded as a texture padded by the stroke and anti-aliasing margin.

**Scale buckets.** Rasterizing at every zoom level would thrash the cache. Content is rasterized at the smallest bucket (powers of √2) not below `zoom × device pixel ratio × node scale`. During a zoom gesture, detected as a screen scale that differs from the previous frame's, the existing texture is scaled by the GPU; when the scale settles, visible nodes are re-rasterized at the new bucket in traversal order, within a per-frame texel budget (`RendererConfig::refine_texel_budget`), and the rest stays scaled until a later frame ([SPEC-VEC-001](../specifications/vector/basic-shapes.md#5-architecture-considerations)). Content a node has never had is produced at once.

**Large nodes.** A shape whose raster would exceed 4,096 texels a side is rasterized only for the visible region, snapped outward to a 256-texel grid plus one grid cell of margin, so that small pans reuse it.

## Text

`chromavel-text` produces a layout: lines, glyph runs with font, size and positions, plus geometry for carets and selections. The renderer rasterizes glyph outlines through the same path as vectors.

- **MVP:** each text node is rasterized as one content texture. Simple and exact, adequate for design documents with tens of text nodes.
- **Later optimization:** a glyph atlas for small text and many repeated glyphs ([TD-06](../tasks/technical-debt.md)).
- Caret and selection highlights are overlay primitives, not part of the text content.
- Fonts are provided as bytes through the font registry; a missing font triggers fallback and a `DocumentInfo` notice.

Scope and behavior: [SPEC-TYP-001](../specifications/typography/text-foundation.md).

## Image content

- Assets are decoded off the engine thread by a host job, downscaled if they exceed limits, uploaded with a full mip chain.
- Drawing selects the mip level matching the on-screen size, which gives good minification quality and cheap previews.
- The adjustment chain runs as passes over the image content and its result is cached; see [image-processing.md](image-processing.md).
- While an asset is loading, a placeholder with the node's bounds is drawn.

## Caches

| Cache | Holds | Eviction |
| --- | --- | --- |
| Asset textures | Decoded images with mips | Least recently used, byte budget |
| Content cache | Rasterized vectors, text, filtered images | Least recently used, byte budget; invalidated by change records |
| Isolation targets | Offscreen targets for groups | Pooled by size class, reused across frames |
| Pipelines and shaders | Compiled render pipelines | Kept for the session |

Budgets derive from device limits and are adjustable; under memory pressure or after device loss all caches can be dropped and rebuilt from the document and assets ([NFR-36](../product/non-functional-requirements.md#memory-and-limits)).

## Invalidation

The renderer consumes change records from the engine:

| Change | Effect |
| --- | --- |
| Transform only | No content invalidation; composite again |
| Opacity, blend mode, visibility, order | Composite again |
| Geometry, paint, stroke, text content | Invalidate that node's content |
| Adjustment parameters | Invalidate the filtered result, keep the decoded asset |
| Asset replaced | Invalidate asset texture and dependants |
| Viewport change | Composite again; maybe re-rasterize at a new scale bucket when idle |

A frame is drawn only when something is dirty; an idle editor consumes no GPU time.

## Frame scheduling

```mermaid
sequenceDiagram
    participant H as Host
    participant S as Session
    participant R as Renderer
    H->>S: input / command
    S->>S: apply ops, mark dirty
    S->>H: request_frame()
    H->>S: animation frame callback
    S->>R: render_frame()
    R->>R: resolve content within time budget
    R->>R: composite + overlay
    R-->>S: outcome (complete | refining)
    S->>H: request_frame() if still refining
```

Content production that exceeds the per-frame budget is spread over later frames; the frame is still presented using stale or lower-resolution content.

## Export rendering

- The same composite plan is executed at the requested scale into an offscreen target.
- The output is rendered in tiles of at most 2,048 px, each read back and stitched into one buffer, so that outputs larger than the device's maximum texture size work on every device.
- Content is rasterized at the exact export scale, not at a bucket.
- Export runs in the engine worker one tile at a time, from a snapshot of the document, so the editor stays responsive; encoding runs in a worker of its own. Natively the same task runs through the CLI and server jobs.

Specification: [SPEC-EXP-001](../specifications/export/raster-export.md).

## Device loss and unsupported devices

- On device loss the renderer recreates the device, drops all GPU caches and rebuilds lazily. The document is unaffected.
- If neither WebGPU nor WebGL2 can be initialized, the engine reports a fatal capability error and the UI shows an explanation ([NFR-42](../product/non-functional-requirements.md#compatibility)).

## Planned evolution

| Capability | Phase | Renderer impact |
| --- | --- | --- |
| Blend modes, isolated groups | 4 | Backdrop copies, blend shaders |
| Filters, adjustment layers | 4 | Multi-pass chains, backdrop filtering |
| Gradients, effects, masks | 5 | Paint servers in the rasterizer, mask textures, shadow passes |
| Tiled raster layers | 8 | Tile cache, partial uploads, brush compositing |
| Spatial index, glyph atlas | As needed | Performance only |
| Time-varying properties | 11 | Evaluation of a document at a time `t` before scene build |
| GPU vector rasterization | Opportunistic | Replace the `Rasterizer` implementation |
