# Phase 4 — Photo Editing

**Goal:** real, non-destructive photo editing inside design documents.

**Release:** M4.1 – M4.2 in v0.1 (MVP); M4.3 – M4.8 in v0.2 · **Status:** see [milestones.md](milestones.md#phase-4--photo-editing)

**Architecture to read first:** [image-processing.md](../architecture/image-processing.md), [rendering-engine.md](../architecture/rendering-engine.md).

**Phase exit:** journey [J2](../product/user-journeys.md#j2--quick-photo-fix) passes end to end on a 24 MP photo within the interaction budgets; adjustment layers, blend modes and filters render identically in browser and CLI.

```mermaid
flowchart LR
    M41["M4.1 Adjustment pipeline"] --> M42["M4.2 Basic adjustments"]
    M41 --> M43["M4.3 Crop"]
    M41 --> M45["M4.5 Detail filters"]
    M42 --> M46["M4.6 Presets + LUTs"]
    M42 --> M48["M4.8 Tone tools"]
    M44["M4.4 Blend modes + isolation"] --> M47["M4.7 Adjustment layers"]
    M41 --> M47
```

---

## M4.1 — Adjustment pipeline

- **Objective:** image nodes carry an ordered, non-destructive adjustment stack executed on the GPU for preview and export.
- **Scope:** adjustment stack in the document model (ID, parameters, enabled flag); `AdjustmentDef` registry with parameter schemas; fusion of per-pixel adjustments into one pass that computes in floating point (float intermediate targets and pass descriptions arrive with the first multi-pass chain, M4.5); execution on proxy mip levels for interaction and at the resolution export requires, by visible region for large results (tiled execution of images above the texture limit is prepared only, TD-50); result caching and invalidation; unknown adjustments preserved and skipped; one trivial adjustment (invert), in test builds only, to prove the path. Out of scope: the user-facing adjustments (M4.2), neighborhood filters (M4.5), adjustment layers (M4.7).
- **Features:** foundation for PH-03 – PH-10, PH-14; PR-02.
- **Technical considerations:** follow [SPEC-IMG-001](../specifications/image-processing/adjustment-pipeline.md); confirm [ADR-014](../architecture/technical-decisions.md#adr-014-one-gpu-implementation-of-image-adjustments) and, of [ADR-009](../architecture/technical-decisions.md#adr-009-color-pipeline), that a fused chain loses no precision between adjustments (its float intermediates confirm in M4.5); WGSL validated at build time; linear and gamma working spaces declared per adjustment; begin work on [OQ-08](../architecture/open-questions.md#oq-08-large-image-strategy) (proxy memory).
- **Dependencies:** M2.5.
- **Deliverables:** pipeline, `AdjustmentDef` and the registry type in `chromavel-render` ([ADR-027](../architecture/technical-decisions.md#adr-027-adjustment-definitions-and-their-registry-in-chromavel-render)); the session's registry in `chromavel-engine` with commands to add, remove, reorder, enable, set parameters of and reset adjustments; schema-driven panel section.
- **Testing:** reference-image tests; identity test for neutral parameters; preview-versus-export equality for per-pixel adjustments; fusion test (N per-pixel adjustments produce one pass); round trip of unknown adjustments.
- **Performance:** [NFR-03](../product/non-functional-requirements.md#interaction): parameter change to preview within 33 ms on a 24 MP image; six fused adjustments cost one pass.
- **Acceptance criteria:**
  - [x] The original asset is never modified.
  - [x] Preview and export of per-pixel adjustments match within tolerance.
  - [x] Adding an adjustment requires implementing one definition and registering it, with no changes to the pipeline or UI code.
  - [x] A document with an unknown adjustment loads, renders without it, and saves it back unchanged.
  - [x] ADR-014 is accepted or replaced.
- **Complexity:** Large

## M4.2 — Basic adjustments

- **Objective:** the six MVP adjustments are available with responsive sliders.
- **Scope:** exposure, brightness, contrast, saturation, hue, temperature and tint, each with defined math, ranges and defaults; adjustments section in the properties panel with sliders, numeric input, per-adjustment reset, reset all and hold-to-compare-original; slider scrubbing as a single undo step. Out of scope: curves and levels (M4.8), presets (M4.6).
- **Features:** PH-03, PH-04, PH-05, PH-06.
- **Technical considerations:** formulas specified in SPEC-IMG-001 so results are reproducible; exposure and temperature in linear light, the others as specified; fixed canonical order for the basic set regardless of the order of user interaction; values clamp only at output.
- **Dependencies:** M4.1, M3.8.
- **Deliverables:** six adjustment definitions and shaders; panel UI; documentation of formulas.
- **Testing:** reference images per adjustment at several parameter values; extremes produce no invalid values; end-to-end J2 journey.
- **Performance:** NFR-03 with all six active.
- **Acceptance criteria:**
  - [x] Each adjustment at its default value is an exact identity.
  - [x] Dragging a slider updates the canvas continuously and creates one undo step.
  - [x] Adjustments persist across save and reload and render identically in the CLI.
  - [x] All controls are keyboard-operable with announced values.
- **Complexity:** Medium

## M4.3 — Crop, straighten and resample

- **Objective:** images can be cropped and straightened non-destructively.
- **Scope:** crop mode for image nodes with handles, aspect-ratio presets, rule-of-thirds overlay, drag to reposition the image within the crop, straighten angle; crop stored as parameters (rectangle and rotation in image space); reset crop; artboard crop ("crop canvas to selection"); explicit "resample image" command to reduce stored resolution, which creates a new asset. Out of scope: perspective correction (M8.8), content-aware anything.
- **Features:** PH-01, PH-02 (straighten).
- **Technical considerations:** write SPEC-IMG-002 first; crop is geometry in the content producer, not an adjustment pass; the crop tool is a modal tool with its own overlay; resampling uses a high-quality filter in a job worker.
- **Dependencies:** M4.1, M3.4.
- **Deliverables:** crop tool and commands; panel controls; resample command.
- **Testing:** input scripts for crop gestures; golden images of cropped and straightened images; round trip.
- **Performance:** crop preview at 60 fps.
- **Acceptance criteria:**
  - [ ] Re-entering crop mode shows the full original image and the current crop.
  - [ ] Crop composes correctly with node rotation, flips and adjustments.
  - [ ] Resampling is the only operation in this milestone that changes pixel data, and it says so.
- **Complexity:** Medium

## M4.4 — Blend modes and isolated groups

- **Objective:** nodes and groups can use the standard blend modes.
- **Scope:** blend mode property and UI; the separable modes (multiply, screen, overlay, darken, lighten, color dodge, color burn, hard light, soft light, difference, exclusion) and non-separable modes (hue, saturation, color, luminosity); backdrop copy and blend shader path; group isolation semantics with "pass through" for groups; isolation target pooling.
- **Features:** LY-10.
- **Technical considerations:** write SPEC-RND-002 first; formulas from the W3C compositing and blending specification so results match SVG, PDF and other tools; minimize backdrop copies by copying only the node's bounds; premultiplied-alpha handling in blend shaders.
- **Dependencies:** M2.4.
- **Deliverables:** blend pipeline; panel control; golden reference set.
- **Testing:** golden images for each mode against references produced by an independent implementation; nested isolation cases; export parity.
- **Performance:** twenty blended full-artboard layers at 4K composite within the frame budget on the reference laptop, or the measured limit is documented.
- **Acceptance criteria:**
  - [ ] Every mode matches its reference within tolerance.
  - [ ] Pass-through and isolated groups differ as specified.
  - [ ] Normal-mode documents take the fast path with no extra passes.
- **Complexity:** Medium

## M4.5 — Detail filters and vignette

- **Objective:** blur, sharpen, noise reduction and vignette are available as non-destructive adjustments.
- **Scope:** Gaussian blur (separable, downsampled for large radii), unsharp-mask sharpen, bilateral noise reduction (luminance and color strength), vignette (amount, midpoint, roundness, feather); neighborhood footprints in the tiled executor with tile borders; radius scaling for proxies; edge handling.
- **Features:** PH-07, PH-08, PH-09.
- **Technical considerations:** write SPEC-IMG-003 first; these cannot be fused with per-pixel passes, so this milestone builds the multi-pass chain with the float intermediate targets of [ADR-009](../architecture/technical-decisions.md#adr-009-color-pipeline) and confirms them; bounded preview-versus-export difference; noise reduction is deliberately basic.
- **Dependencies:** M4.1.
- **Deliverables:** four adjustment definitions; tiled neighborhood execution.
- **Testing:** reference images; seam tests across tile borders; preview-versus-export difference measured against a stated bound.
- **Performance:** blur radius change previews within 50 ms on a 24 MP image; export of a 24 MP image with blur under 3 s on the reference laptop.
- **Acceptance criteria:**
  - [ ] No visible seams in tiled export.
  - [ ] Preview at any zoom approximates export within the specified bound.
  - [ ] Blur at radius zero is an identity.
- **Complexity:** Large

## M4.6 — Presets and lookup-table filters

- **Objective:** one-click looks.
- **Scope:** preset = named adjustment stack; built-in preset set; apply with intensity; save the current stack as a user preset (stored locally, later synced); 3D lookup-table adjustment loading `.cube` files; preset thumbnails rendered from the current image.
- **Features:** PH-10.
- **Technical considerations:** write SPEC-IMG-004 first; presets are data, designed to be distributed in extension packs later ([plugin-architecture.md](../architecture/plugin-architecture.md#tier-2-declarative-packs)); lookup tables as 3D textures where available, otherwise a 2D atlas (WebGL2 supports 3D textures; verify through `wgpu`).
- **Dependencies:** M4.2.
- **Deliverables:** preset format and storage; lookup-table adjustment; preset browser UI.
- **Testing:** applying a preset equals applying its stack manually; lookup-table identity test; malformed `.cube` files rejected.
- **Performance:** preset thumbnail strip renders progressively without blocking interaction.
- **Acceptance criteria:**
  - [ ] Applying a preset is one undo step and remains fully editable.
  - [ ] User presets survive reload.
  - [ ] An identity lookup table leaves the image unchanged within tolerance.
- **Complexity:** Medium

## M4.7 — Adjustment layers

- **Objective:** adjustments can apply to everything beneath a layer, not just one image.
- **Scope:** `Adjustment` node kind carrying an adjustment stack; applies to the composited backdrop within its parent; optional clip to the node directly below; creation from the layers panel; same panel UI as image adjustments.
- **Features:** PH-14.
- **Technical considerations:** write SPEC-IMG-005 first; implemented as a backdrop filter over an isolated group ([image-processing.md](../architecture/image-processing.md#adjustment-layers)); neighborhood filters on backdrops need padding beyond the visible region; masks for adjustment layers arrive with M5.10.
- **Dependencies:** M4.1, M4.4.
- **Deliverables:** node kind, content path in the compositor, UI entry points.
- **Testing:** golden images: adjustment layer over mixed content equals the same adjustments applied to a flattened render of that content; nesting; export parity.
- **Performance:** one full-artboard adjustment layer adds at most one isolation and one fused pass.
- **Acceptance criteria:**
  - [ ] Moving the adjustment layer in the stack changes which nodes are affected.
  - [ ] Hiding it restores the unadjusted appearance exactly.
  - [ ] Round trip and CLI rendering match.
- **Complexity:** Large

## M4.8 — Tone tools, histogram and auto-enhance

- **Objective:** the tonal controls power users expect.
- **Scope:** levels (black, white, gamma, per channel), curves (per channel, editable points, lookup texture), highlights and shadows; histogram display for the selected image or the artboard; auto levels and auto white balance as commands that set parameters of regular adjustments.
- **Features:** PH-13, PH-15.
- **Technical considerations:** write SPEC-IMG-006 first; the histogram is computed from a reduced-resolution read-back asynchronously; the curve editor must be keyboard-operable; auto functions are deterministic.
- **Dependencies:** M4.2.
- **Deliverables:** three adjustment definitions; histogram query; curve editor component.
- **Testing:** reference images; curve identity; histogram correctness on synthetic images; accessibility checks of the curve editor.
- **Performance:** histogram updates within 100 ms after interaction stops.
- **Acceptance criteria:**
  - [ ] Curves with only the default points are an exact identity.
  - [ ] Auto commands produce ordinary, editable adjustment parameters.
  - [ ] The curve editor is fully operable by keyboard.
- **Complexity:** Medium
