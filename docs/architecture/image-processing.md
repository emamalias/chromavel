# Image Processing

Architecture for photo adjustments, filters, codecs and pixel editing. Rendering context: [rendering-engine.md](rendering-engine.md). First implementation: [SPEC-IMG-001](../specifications/image-processing/adjustment-pipeline.md).

## Two kinds of image work

| Kind | Examples | Model | Phase |
| --- | --- | --- | --- |
| **Parametric (non-destructive)** | Exposure, curves, blur, crop, masks, adjustment layers | Parameters stored in the document; pixels recomputed | 4, 5 |
| **Pixel (destructive)** | Brush, eraser, clone, heal, fill | Pixels stored in a raster layer; edits recorded as tile deltas | 8 |

The product defaults to the parametric kind. Pixel tools always target a raster layer; applying a brush to a photo first offers to create a raster layer above it or to convert the image, so the original asset is never altered.

## Non-destructive pipeline

An image node's rendered content is a pure function of its inputs:

```mermaid
flowchart LR
    A["Asset<br/>(original bytes)"] --> B["Decode<br/>+ orient"]
    B --> C["Crop<br/>(geometry only)"]
    C --> D["Adjustment stack<br/>ordered, each can be disabled"]
    D --> E["Mask"]
    E --> F["Effects"]
    F --> G["Compositor"]
```

Only parameters are stored. Changing the third adjustment recomputes from the cached output of the second where possible.

### Adjustment definition

Each adjustment registers a definition:

```rust
pub trait AdjustmentDef {
    fn id(&self) -> &str;                       // e.g. "chromavel.adjust.exposure"
    fn params(&self) -> &[AdjustmentParam];     // names, ranges, defaults, steps, units
    fn working_space(&self) -> WorkingSpace;    // Gamma or Linear
    fn footprint(&self, values: &[f64]) -> Footprint; // per-pixel, or a neighborhood radius
    fn shader(&self) -> ShaderFn;               // one WGSL function of a color and its uniforms
    fn is_identity(&self, values: &[f64]) -> bool;
    fn uniforms(&self, values: &[f64]) -> [f32; 4];
}
```

The trait and its registry are in `chromavel-render` ([ADR-027](technical-decisions.md#adr-027-adjustment-definitions-and-their-registry-in-chromavel-render)); the exact definition, the shader contract and how values are read are in [SPEC-IMG-001](../specifications/image-processing/adjustment-pipeline.md#6-data-structures).

- The parameters drive the properties panel generically: the engine turns them into a parameter set, so a new adjustment appears in the UI without UI code.
- A per-pixel adjustment is one shader function. Consecutive per-pixel adjustments are **fused** into one shader pass by the pipeline, so a stack of six basic adjustments costs one pass. Adjustments that need passes of their own (neighborhood filters, M4.5) extend the trait with a pass description when they arrive.
- `footprint` tells the tiled executor how much border each tile needs (zero for color operations, the kernel radius for blurs).

### Planned adjustments and filters

| Group | Items | Footprint | Milestone |
| --- | --- | --- | --- |
| Light | Exposure, brightness, contrast | Per-pixel | M4.2 |
| Color | Saturation, hue, temperature and tint | Per-pixel | M4.2 |
| Tone | Highlights, shadows, levels, curves | Per-pixel (curves through a lookup texture) | M4.8 |
| Detail | Gaussian blur, sharpen (unsharp mask), noise reduction (bilateral) | Neighborhood | M4.5 |
| Style | Vignette, lookup-table filters, presets | Per-pixel | M4.5, M4.6 |
| Automatic | Auto levels, auto white balance | Analysis pass then per-pixel | M4.8 |

Definitions of the math (formulas, parameter ranges, order of operations) belong in each feature's specification so that results are reproducible.

### Preview and full resolution

| Mode | Input | Used for |
| --- | --- | --- |
| **Interactive** | The mip level closest to on-screen size | Slider dragging; meets [NFR-03](../product/non-functional-requirements.md#interaction) |
| **Settled** | The mip level needed for the current zoom, refined after interaction stops | Normal viewing |
| **Export** | Full resolution, tiled if larger than the maximum texture size | Output |

Neighborhood filters scale their radius with the mip level so the preview approximates the final result. Small differences between preview and export for such filters are expected and bounded; per-pixel adjustments match exactly.

### Adjustment layers

An adjustment layer applies its stack to the composited result of everything beneath it in its parent group, optionally limited by a mask or clipped to the node below. In the compositor this is a backdrop filter: the group is isolated, the backdrop is run through the stack, and compositing continues. Introduced in M4.7 after isolation exists (M4.4).

## GPU execution

- One implementation in WGSL ([ADR-014](technical-decisions.md#adr-014-one-gpu-implementation-of-image-adjustments)).
- Float intermediates where available, between the passes of a chain that needs several ([ADR-009](technical-decisions.md#adr-009-color-pipeline)); a fused per-pixel chain has none and computes in `f32` within its one pass.
- Separable kernels (Gaussian blur) run as horizontal and vertical passes; large radii downsample first.
- Shaders are authored as small composable functions and assembled per fused pass; `naga` validates them at build time in CI, and each assembled chain before its pipeline is created.

## CPU work

Operations that do not fit fragment shaders run in `chromavel-imaging`, usually as host jobs:

| Operation | Notes |
| --- | --- |
| Decode and encode | See [Codecs](#codecs) |
| Resampling for import and proxies | High-quality filters; SIMD where available |
| Histogram | Computed from a reduced-resolution read-back |
| Flood fill, magic wand | Scanline algorithms on tile data (Phase 8) |
| Selection outlines (marching ants) | Contour tracing of the selection mask |
| Healing | Patch synthesis; evaluate algorithms and their legal status ([competitive-analysis.md](../product/competitive-analysis.md#licensing-restrictions)) |
| Inference pre- and post-processing | For local AI models (Phase 10) |

## Codecs

Codecs are importers and exporters registered in the engine ([rust-engine-architecture.md](rust-engine-architecture.md#registries)); the decoders and encoders themselves are in `chromavel-imaging` ([ADR-026](technical-decisions.md#adr-026-raster-encoders-in-chromavel-imaging-the-exporter-registry-in-chromavel-engine)).

| Format | Decode | Encode | Notes |
| --- | --- | --- | --- |
| PNG | MVP | MVP | 8-bit output in the MVP; 16-bit input reduced to 8 |
| JPEG | MVP | MVP | EXIF orientation applied on decode; progressive files supported; quality parameter |
| WebP | MVP | M7.1 | Lossy encoding constraint, see [OQ-14](open-questions.md#oq-14-lossy-webp-encoding) |
| GIF | MVP (first frame) | M7.5 | Animation in Phase 11 |
| AVIF, TIFF, HEIC | M7.7 | Evaluate | HEIC has patent and licensing concerns; may rely on the host platform |
| SVG | M7.2 | M7.3 | Converted to nodes, not treated as an image |
| PSD | M7.6 | M7.8 | Scoped; see [competitive-analysis.md](../product/competitive-analysis.md#psd-feasibility) |
| RAW | Not planned | — | Candidate for an importer plugin |

Decoding rules:

- Decode in a job worker, never on the engine thread.
- Enforce limits on dimensions, decoded size and decode time before allocating ([security.md](security.md#untrusted-content)).
- Preserve the original bytes as the asset; decoded pixels are a cache.
- Record metadata (dimensions, orientation, color profile presence) with the asset.
- Strip location and personal metadata on export by default.

## Large images

Constraints and the current plan ([OQ-08](open-questions.md#oq-08-large-image-strategy)):

| Stage | Strategy |
| --- | --- |
| MVP | Images over 8,192 px on the longest side are downscaled at import, with a notice. The original bytes are kept in the project so a later version can use them at full size. |
| v0.2 | Proxy-first loading: show a quick low-resolution decode, then replace it. |
| v1.0 | Tiled textures and a mip pyramid for images up to 30,000 px; tiled execution of the adjustment pipeline; region decoding where the codec allows. |

Memory guardrails: a byte budget for decoded data in the WebAssembly heap, immediate release of decode buffers after GPU upload, and refusal with a clear error instead of an out-of-memory crash.

## Raster layers

Introduced in Phase 8.

- **Storage:** fixed-size tiles (256 × 256, RGBA, premultiplied), allocated sparsely; empty tiles cost nothing.
- **Editing:** a stroke renders brush dabs into a GPU stroke buffer, composited onto affected tiles on commit.
- **Undo:** an op carrying before and after copies of changed tiles, compressed; history memory is budgeted ([rust-engine-architecture.md](rust-engine-architecture.md#history)).
- **Persistence:** tiles are stored as images inside the project container, addressed by content hash so unchanged tiles are not rewritten.
- **Selections:** an 8-bit mask in the same tile structure, used to limit tools and to create masks.

## Masks

| Mask type | Representation | Phase |
| --- | --- | --- |
| Vector mask | A path; rasterized to a coverage texture | 5 |
| Clip to node below | Uses the lower node's alpha | 5 |
| Raster mask | 8-bit tiled mask, paintable | 8 |
| AI-generated mask | Raster mask produced by a model | 10 |

A mask multiplies the node's alpha in the compositor. Masks are properties of a node, not separate nodes, which keeps the tree simple.

## Quality checks

- Each adjustment has reference tests: fixed inputs and parameters compared against stored outputs with a tolerance.
- Neutral parameters must be an exact identity.
- Preview-versus-export difference for neighborhood filters is measured and bounded in tests.
- Extreme parameters must not produce invalid values (NaN, infinities) in float targets.
