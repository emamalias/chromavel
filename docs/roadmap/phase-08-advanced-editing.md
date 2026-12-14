# Phase 8 — Advanced Editing

**Goal:** pixel-level editing tools on top of the non-destructive foundation, and a hardened, stable v1.0.

**Release:** v1.0 · **Status:** see [milestones.md](milestones.md#phase-8--advanced-editing)

**Architecture to read first:** [image-processing.md](../architecture/image-processing.md#raster-layers), [rust-engine-architecture.md](../architecture/rust-engine-architecture.md#history).

**Phase exit:** journey [J5](../product/user-journeys.md#j5--professional-composite) passes; the file format is declared stable.

**Principle for this phase:** pixel tools always target a raster layer or a raster mask. They never modify an imported asset. Converting an image node to a raster layer is an explicit command.

```mermaid
flowchart LR
    M81["M8.1 Raster layers"] --> M82["M8.2 Brush engine"]
    M81 --> M83["M8.3 Pixel selections"] --> M84["M8.4 Magic wand"]
    M82 --> M85["M8.5 Raster masks"]
    M82 --> M86["M8.6 Clone + heal"]
    M82 --> M87["M8.7 Gradient, fill, eyedropper"]
    M81 --> M88["M8.8 Free transform + compositing"]
    M88 --> M89["M8.9 v1.0 hardening"]
```

---

## M8.1 — Raster layers and tiled storage

- **Objective:** documents can contain editable pixel layers with efficient storage, rendering and undo.
- **Scope:** `Raster` node kind; sparse tile storage (CPU-side source of truth with GPU tile textures); partial texture updates; tile-delta op with compressed before and after data; history memory budgeting for pixel data; persistence of tiles in the project container by content hash; new empty raster layer; convert image node to raster layer; tiled image support for very large images sharing the same machinery.
- **Features:** foundation for IM-01 – IM-13; NFR-33.
- **Technical considerations:** write SPEC-IMG-007 first; resolve the tiling half of [OQ-08](../architecture/open-questions.md#oq-08-large-image-strategy); tile size, precision (8-bit in 1.0) and alpha convention fixed in the specification; file-format migration adds the `rasters/` area; collaboration implications of pixel ops recorded for Phase 9.
- **Dependencies:** M2.5, M2.2, M4.4.
- **Deliverables:** raster storage module; compositor tile path; ops; format migration.
- **Testing:** property tests for tile-delta undo and redo; save and load round trip with unchanged tiles not rewritten; memory budget tests; golden images.
- **Performance:** a 16,384 × 16,384 sparse layer with 10% coverage stays within the memory budget; panning over it holds 60 fps.
- **Acceptance criteria:**
  - [ ] Undo and redo of pixel edits restore tiles exactly.
  - [ ] Saving after a small edit rewrites only changed tiles.
  - [ ] History never exceeds its memory budget; old pixel steps are dropped cleanly.
  - [ ] Converting an image to a raster layer preserves appearance exactly.
- **Complexity:** Very Large — split into storage, rendering, undo and persistence tasks before starting.

## M8.2 — Brush engine: brush, pencil, eraser

- **Objective:** responsive painting on raster layers.
- **Scope:** stroke pipeline (input smoothing, spacing, dab rendering to a stroke buffer, commit to tiles); brush parameters (size, hardness, opacity, flow, spacing); pressure and tilt mapping to size and opacity; pencil (hard, aliased) and eraser variants; brush cursor; a small preset set; brush settings UI.
- **Features:** IM-05, IM-08, IM-09.
- **Technical considerations:** write SPEC-IMG-008 first; stroke rendered on the GPU into a buffer composited live, committed as one tile-delta op; coalesced and predicted pointer events for latency; selection clipping hook for M8.3; deliberately modest scope (no bristle or texture engines).
- **Dependencies:** M8.1.
- **Deliverables:** stroke engine; three tools; presets.
- **Testing:** recorded-stroke golden tests; determinism of stroke replay; pressure curve tests; undo per stroke.
- **Performance:** [NFR-08](../product/non-functional-requirements.md#interaction): stroke latency under 30 ms; 500-pixel brush at 60 fps on the reference laptop.
- **Acceptance criteria:**
  - [ ] Strokes are smooth with no gaps at high pointer speed.
  - [ ] One stroke is one undo step.
  - [ ] Pen pressure affects size and opacity when available, with sensible defaults otherwise.
- **Complexity:** Large

## M8.3 — Pixel selections

- **Objective:** users can select regions of pixels to limit and direct edits.
- **Scope:** selection as a per-page 8-bit mask; rectangle, ellipse, lasso and polygonal lasso tools; combine modes (replace, add, subtract, intersect); feather, expand, contract, invert, select all, deselect; animated outline; selections constrain brushes, fills and adjustments-as-pixels; copy, cut and paste of selected pixels; delete selected pixels; create mask from selection.
- **Features:** IM-01, IM-02, IM-03.
- **Technical considerations:** write SPEC-IMG-009 first; pixel selection is editor state with its own undo entries (distinct from node selection; naming must avoid confusion in code: `PixelSelection`); outline tracing on the CPU from the mask, cached.
- **Dependencies:** M8.1.
- **Deliverables:** selection model; four tools; selection commands; outline rendering.
- **Testing:** mask operation unit tests; input scripts; golden images of outlines and of constrained painting.
- **Performance:** selection outline for a complex mask at 4K updates within 50 ms; animation costs negligible GPU time.
- **Acceptance criteria:**
  - [ ] All combine modes and modifiers behave as specified.
  - [ ] Painting outside the selection has no effect; feathered selections blend smoothly.
  - [ ] Selection changes are undoable.
- **Complexity:** Large

## M8.4 — Magic wand and color range

- **Objective:** select by color similarity.
- **Scope:** magic wand with tolerance, contiguous toggle, sample-all-layers toggle, anti-alias; select by color range across the layer; grow and similar commands.
- **Features:** IM-04.
- **Technical considerations:** write SPEC-IMG-010 first; scanline flood fill on tile data in a job worker; "sample all layers" reads back the composite for the affected region; color distance metric specified.
- **Dependencies:** M8.3.
- **Deliverables:** wand tool; color-range command.
- **Testing:** synthetic-image unit tests with known regions; tolerance boundaries; tile-border continuity.
- **Performance:** flood fill of a 24 MP region within 300 ms, non-blocking.
- **Acceptance criteria:**
  - [ ] Results are identical regardless of tile boundaries.
  - [ ] Tolerance and contiguity behave as specified on the test images.
- **Complexity:** Medium

## M8.5 — Raster masks

- **Objective:** masks can be painted, completing image masking.
- **Scope:** raster mask on any node; paint on a mask with brush tools; view mask as overlay or grayscale; enable, disable, invert, apply (bake) and delete; create from selection; mask density and feather; link or unlink mask position from the node.
- **Features:** LY-11 (raster), PH-12 (raster).
- **Technical considerations:** write SPEC-IMG-011 first; masks share tile storage and ops with raster layers; the target of painting (layer versus mask) must be unmistakable in the UI.
- **Dependencies:** M8.2, M5.10.
- **Deliverables:** mask storage and compositing; mask editing mode.
- **Testing:** golden images; undo; round trip.
- **Performance:** painting a mask on a 24 MP image meets the brush latency budget.
- **Acceptance criteria:**
  - [ ] Painting black hides and white reveals, with intermediate values partially transparent.
  - [ ] Masks work on image nodes, groups and adjustment layers.
  - [ ] Applying a mask to an image node first converts it to a raster layer, with confirmation.
- **Complexity:** Medium

## M8.6 — Clone stamp and healing brush

- **Objective:** basic retouching.
- **Scope:** clone stamp with source point, aligned mode, sample current or all layers; healing brush that blends cloned texture with destination tone; spot-healing variant if the chosen algorithm supports it.
- **Features:** IM-06, IM-07.
- **Technical considerations:** write SPEC-IMG-012 first; healing algorithm selection includes a review of patent status ([competitive-analysis.md](../product/competitive-analysis.md#licensing-restrictions)); source sampling uses a snapshot taken at stroke start to avoid feedback.
- **Dependencies:** M8.2.
- **Deliverables:** two tools; algorithm decision record.
- **Testing:** golden images from recorded strokes; source-snapshot behavior.
- **Performance:** clone at brush latency budget; healing result within 200 ms of stroke end.
- **Acceptance criteria:**
  - [ ] Clone reproduces source pixels exactly at full hardness and opacity.
  - [ ] Healing blends without visible seams on the test images.
- **Complexity:** Large

## M8.7 — Gradient tool, fill and eyedropper

- **Objective:** remaining everyday pixel and color tools.
- **Scope:** gradient tool drawing into raster layers and masks (linear, radial; uses the gradient model from M5.1) and setting gradient fills on vector nodes; paint bucket with tolerance; eyedropper sampling the composite or current layer, with sample-size option; foreground and background colors; document swatches.
- **Features:** IM-10, IM-11.
- **Technical considerations:** write SPEC-IMG-013 first; eyedropper reads back a small region of the composite; use the browser's eyedropper API as an optional way to sample outside the canvas where available.
- **Dependencies:** M8.2, M5.1.
- **Deliverables:** three tools; swatches model and UI.
- **Testing:** golden images; eyedropper accuracy tests.
- **Performance:** eyedropper sample within one frame.
- **Acceptance criteria:**
  - [ ] The eyedropper returns the exact displayed color under the pointer.
  - [ ] Gradients drawn into masks produce smooth transitions without banding.
- **Complexity:** Medium

## M8.8 — Free transform and compositing commands

- **Objective:** distort pixels and consolidate layers.
- **Scope:** free transform for raster layers and selections (scale, rotate, skew, distort, perspective) with high-quality resampling on commit; warp is evaluated and may be deferred; merge down, merge selected, flatten artboard, rasterize node, stamp visible; perspective correction for image nodes as a non-destructive parameter.
- **Features:** IM-12, IM-13.
- **Technical considerations:** write SPEC-IMG-014 first; transforms preview on the GPU and commit through a resampling pass; destructive commands state clearly what is lost; rasterize resolution derives from document scale.
- **Dependencies:** M8.1, M3.4.
- **Deliverables:** transform tool modes; compositing commands.
- **Testing:** golden images; identity transform leaves pixels unchanged; merge equals visual composite within tolerance.
- **Performance:** perspective preview at 60 fps on a 24 MP layer.
- **Acceptance criteria:**
  - [ ] Merging layers does not change the artboard's appearance beyond tolerance.
  - [ ] Each destructive command is one undo step.
- **Complexity:** Large

## M8.9 — v1.0 hardening

- **Objective:** make the product dependable enough to call 1.0.
- **Scope:** performance pass against every NFR; accessibility audit by a specialist where possible; security review and threat-model revision; file-format review and stability declaration; resolve or explicitly defer every item in [open-questions.md](../architecture/open-questions.md) that affects the format (notably [OQ-09](../architecture/open-questions.md#oq-09-color-management-beyond-srgb) and [OQ-18](../architecture/open-questions.md#oq-18-child-ordering-representation)); pay down or re-plan items in [technical-debt.md](../tasks/technical-debt.md); user documentation; shortcut customization; upgrade tests from every prior release.
- **Features:** all P0 and P1 features scheduled through Phase 8.
- **Technical considerations:** no new features; a bug-fix-only stabilization period; the format freeze follows [release-strategy.md](../development/release-strategy.md#file-format-compatibility).
- **Dependencies:** Phases 1 – 8.
- **Deliverables:** audit reports; format specification 1.0; migration guide; updated limitations and debt registers.
- **Testing:** full regression suite; fixture files from every released version; long-session soak test for memory growth.
- **Performance:** all NFR targets met or formally revised with an ADR.
- **Acceptance criteria:**
  - [ ] Every NFR is measured and passes, or has an accepted revision.
  - [ ] No known data-loss or security defects are open.
  - [ ] The format specification is published and marked stable.
  - [ ] Files from every earlier release open correctly.
- **Complexity:** Large
