# SPEC-IMG-001 — Adjustment Pipeline and Basic Adjustments

| | |
| --- | --- |
| **Status** | Draft |
| **Milestone** | [M4.1](../../roadmap/phase-04-photo-editing.md#m41--adjustment-pipeline) (pipeline), [M4.2](../../roadmap/phase-04-photo-editing.md#m42--basic-adjustments) (six adjustments and UI) |
| **Features** | PH-03, PH-04, PH-05, PH-06; foundation for PH-07 – PH-10, PH-14 |
| **Priority** | P0 |
| **Owner crates and packages** | `chromavel-render` (pipeline, shaders), `chromavel-engine` (registry, commands), `apps/web/src/features/properties` |
| **Last updated** | 2026-12-15 |

## 1. Feature overview

Image nodes carry an ordered stack of non-destructive adjustments. This specification defines the stack, the extension point for adjustments, GPU execution for preview and export, and the first six adjustments with their exact math so results are reproducible across platforms and versions.

Out of scope: neighborhood filters such as blur (M4.5), curves and levels (M4.8), presets (M4.6), adjustment layers (M4.7), crop (M4.3).

## 2. User stories

- **US-1:** As a user, I drag an exposure slider and the photo updates immediately.
- **US-2:** As a user, I can reset any adjustment or all of them and get my original photo back exactly.
- **US-3:** As a user, my adjustments are still editable after saving and reopening.
- **US-4:** As a developer, I add a new adjustment by writing one definition and one shader function.

## 3. Functional requirements

### Pipeline (M4.1)

| ID | Requirement |
| --- | --- |
| FR-1 | An image node has `adjustments: Vec<AdjustmentInstance>`, applied in order, each with an `enabled` flag. |
| FR-2 | The original asset is never modified; removing or disabling all adjustments yields pixels identical to having none. |
| FR-3 | Adjustments are registered through `AdjustmentDef` with an ID, a parameter schema and a WGSL fragment function. |
| FR-4 | An instance with parameters at their defaults must be an exact identity and is skipped by the pipeline. |
| FR-5 | Consecutive per-pixel adjustments are fused into a single shader pass. |
| FR-6 | Each adjustment declares its working space (linear or gamma-encoded); the pipeline inserts conversions and avoids redundant ones between adjacent adjustments sharing a space. |
| FR-7 | Adjustments operate on straight (non-premultiplied) color; alpha is preserved unchanged. |
| FR-8 | Intermediate values are not clamped between adjustments; clamping to the displayable range happens once at the end of the chain. |
| FR-9 | Interactive preview runs on the mip level appropriate to the on-screen size; export runs at the resolution export requires. Per-pixel adjustments must give the same result at every resolution. |
| FR-10 | The adjusted result is cached per node and invalidated when parameters, the stack or the asset change. |
| FR-11 | An unknown adjustment ID is preserved in the document, skipped when rendering, and reported in `DocumentInfo`. |
| FR-12 | Commands exist to add, remove, reorder, enable or disable, set parameters, reset one, and reset all. |
| FR-13 | Parameter scrubbing is an interaction: continuous preview, one history entry. |

### Basic adjustments (M4.2)

| ID | Requirement |
| --- | --- |
| FR-20 | The six adjustments in section 6 are implemented with the stated parameters, ranges and formulas. |
| FR-21 | The basic adjustments are presented as one "Adjust" group in a fixed canonical order (exposure, temperature and tint, contrast, brightness, saturation, hue), independent of the order in which the user touched them. Each is added to the stack on first change. |
| FR-22 | A hold-to-compare control shows the image without adjustments while held. |

## 4. Technical requirements

| ID | Requirement |
| --- | --- |
| TR-1 | [NFR-03](../../product/non-functional-requirements.md#interaction): parameter change to updated preview within 33 ms on a 24 MP image with all six active. |
| TR-2 | Works on the WebGL2 baseline: fragment shaders only ([rendering-engine.md](../../architecture/rendering-engine.md#backend-baseline)). |
| TR-3 | Intermediates use 16-bit float targets where available; with 8-bit fallback, the whole fused chain still runs in one pass so no precision is lost between adjustments ([OQ-06](../../architecture/open-questions.md#oq-06-float-render-targets-on-webgl2)). |
| TR-4 | Shaders are assembled from registered functions and validated with `naga` at build time for every registered combination pattern, and at runtime for dynamically assembled chains. |
| TR-5 | No NaN or infinite values reach the output for any parameter values within range and any input pixel. |
| TR-6 | Cross-backend results match within golden tolerance. |
| TR-7 | Images larger than the maximum texture size are processed in tiles (prepared here; exercised by M4.5 and M8.1). |

## 5. Architecture considerations

- Design: [image-processing.md](../../architecture/image-processing.md#non-destructive-pipeline). Decisions: [ADR-014](../../architecture/technical-decisions.md#adr-014-one-gpu-implementation-of-image-adjustments), [ADR-009](../../architecture/technical-decisions.md#adr-009-color-pipeline).
- The pipeline sits inside the image content producer: `asset texture (mip) → adjustment chain → content`. The compositor is unaware of adjustments.
- **Fusion:** the pipeline builds a shader from a template whose body calls each adjustment's function in order; parameters go into one uniform block. Compiled pipelines are cached by the sequence of adjustment IDs, so moving a slider never recompiles.
- The parameter schema drives the properties panel generically ([frontend-architecture.md](../../architecture/frontend-architecture.md)); the "Adjust" group is a UI grouping declared by the definitions (`group: "basic"`), not special-cased code.
- The same pipeline later serves adjustment layers with the backdrop as input (M4.7).

## 6. Data structures

```rust
pub struct AdjustmentInstance {
    pub id: AdjustmentId,          // "chromavel.adjust.exposure"
    pub enabled: bool,             // default true
    pub params: Params,            // name → value, validated against the schema
}

pub trait AdjustmentDef {
    fn id(&self) -> AdjustmentId;
    fn schema(&self) -> ParamSchema;           // name, type, range, default, step, unit, label key, group
    fn working_space(&self) -> WorkingSpace;   // Linear | Gamma
    fn footprint(&self, params: &Params) -> Footprint; // PerPixel for all in this spec
    fn shader_fn(&self) -> ShaderFn;           // WGSL: fn name(c: vec3f, p: ParamsStruct) -> vec3f
    fn is_identity(&self, params: &Params) -> bool;
}
```

### Definitions of the basic adjustments

Notation: `c` is an RGB triple, straight alpha, in the stated working space. Luma `Y(c) = 0.2126 r + 0.7152 g + 0.0722 b`.

| ID suffix | Parameter | Range | Default | Space | Formula |
| --- | --- | --- | --- | --- | --- |
| `exposure` | `stops` | −5 … +5 | 0 | Linear | `c' = c × 2^stops` |
| `temperature` | `temperature`, `tint` | −100 … +100 each | 0 | Linear | `c' = c × g`, with gains `g = normalize(1 + 0.3t − 0.05n, 1 + 0.25n·(−1), 1 − 0.3t − 0.05n)` where `t = temperature/100`, `n = tint/100`, and `normalize` rescales the gains so that `Y(g) = 1` |
| `contrast` | `amount` | −100 … +100 | 0 | Gamma | `k = tan((amount/100 + 1) × π/4)`; `c' = (c − 0.5) × k + 0.5` |
| `brightness` | `amount` | −100 … +100 | 0 | Gamma | `c' = c + amount/100 × 0.5` |
| `saturation` | `amount` | −100 … +100 | 0 | Linear | `s = 1 + amount/100`; `c' = mix(vec3(Y(c)), c, s)` |
| `hue` | `degrees` | −180 … +180 | 0 | Gamma | Rotate `c` about the gray axis by `degrees` using the luma-preserving rotation matrix in YIQ space |

Notes:

- The temperature model is a simple perceptual white-balance gain, positive values warmer (more red, less blue) and positive tint toward magenta. It is not a color-temperature-in-kelvin model; a physically based version may be added later as a separate adjustment so existing documents keep their look.
- These formulas are **normative**: changing one changes how saved documents look and therefore requires a new adjustment ID or a format migration.
- During implementation each formula is checked against reference images; if a formula is revised before the MVP ships, this table is updated in the same change.

**File-format impact:** additive within version 1 (the `adjustments` array on image nodes is already defined in [SPEC-ENG-004](../engine/project-file-format.md)).

## 7. API or engine interfaces

| Interface | Kind | Description |
| --- | --- | --- |
| `AddAdjustment { node, id, index, params }` | Command | Undoable |
| `RemoveAdjustment { node, index }`, `ReorderAdjustment { node, from, to }` | Command | Undoable |
| `SetAdjustmentParams { node, index \| id, params }` | Command | Undoable; used inside interactions for scrubbing |
| `SetAdjustmentEnabled { node, index, enabled }` | Command | Undoable |
| `ResetAdjustments { node, id: Option }` | Command | Removes one or all |
| `SetComparePreview { node, show_original }` | Command (editor state) | Hold-to-compare; not undoable, not saved |
| `ListAdjustments` | Query | Registered definitions with schemas |
| `SelectionState.schemas` | View model | Includes the adjustment sections for selected image nodes |
| `ImagePatch { adjustments }` | Op payload | Whole-stack replacement in the op; resolvers compute it |

| Code | When |
| --- | --- |
| `adjust.unknown` | Adding an adjustment whose ID is not registered |
| `adjust.invalid_params` | Parameter missing, wrong type or out of range (values are clamped on load, rejected on command) |
| `adjust.not_applicable` | Target node is not an image |

## 8. UI requirements

- **Location:** an "Adjust" section in the properties panel when one or more image nodes are selected.
- **Controls per parameter:** labeled slider with a numeric field and unit; double-click or a reset button returns to default; keyboard: arrows step, `Shift` for larger steps, `Home` for default.
- **Section actions:** "Reset all"; "Hold to compare" button that also has a keyboard shortcut (`\`).
- **Indicators:** a dot next to parameters that differ from default; a badge on the image's layer row when it has active adjustments.
- **Multi-selection:** controls show mixed values; changing one applies to all selected images.
- **Unknown adjustments:** listed as "Unavailable adjustment" with the ID; can be removed.
- **Accessibility:** sliders expose value text with units ("Exposure, plus 0.4 stops").

## 9. Edge cases

| Case | Expected behavior |
| --- | --- |
| All parameters at default | No pass runs; content equals the unadjusted image exactly |
| Extreme exposure then negative exposure in sequence | No clipping between them (FR-8); result equals the net effect |
| Fully transparent pixels | Remain fully transparent; color channels do not produce artifacts at edges after re-premultiplication |
| Image with an alpha channel | Alpha unchanged |
| Device without float render targets | Single fused pass; result within tolerance of the float path for the basic set |
| Adjustment stack contains an unknown ID between known ones | Known ones run in order around it; unknown preserved |
| Slider dragged very fast | Preview coalesces to the latest value per frame; one history entry |
| Selection changes during a scrub | The interaction commits first |
| 24 MP image zoomed out | Processing runs on a small mip; cost is proportional to on-screen pixels |
| Same image used by several nodes with different adjustments | Separate cached results sharing one asset texture |
| Cache eviction of an adjusted result | Recomputed on next draw without visible error |

## 10. Testing scenarios

| ID | Level | Scenario | Covers |
| --- | --- | --- | --- |
| T-1 | Unit | Schema validation, defaults, `is_identity` | FR-3, FR-4 |
| T-2 | Golden | Each adjustment at −100%, −50%, +50%, +100% of range on a reference photo and on a synthetic color chart | FR-20 |
| T-3 | Numeric | Each formula evaluated on known pixels against values computed independently on the CPU | FR-20, TR-5 |
| T-4 | Golden | Identity: default parameters produce byte-identical output to no adjustments | FR-2, FR-4 |
| T-5 | Integration | Six adjustments compile to one pass (pass counter) | FR-5 |
| T-6 | Golden | Same adjustments at mip levels 0, 1, 2: downsampled results match within tolerance | FR-9 |
| T-7 | Golden | Order matters where expected; canonical order used by the basic group | FR-1, FR-21 |
| T-8 | Integration | Unknown adjustment round trip and rendering | FR-11 |
| T-9 | Input script | Scrub produces one history entry; undo restores previous parameters | FR-13 |
| T-10 | Cross-backend | Golden set on WebGPU, WebGL2 and the software adapter; with float targets disabled | TR-2, TR-3, TR-6 |
| T-11 | Fuzz | Random parameters within range on random pixels: no invalid values | TR-5 |
| T-12 | Performance | Slider-to-preview latency on a 24 MP image | TR-1 |
| T-13 | End-to-end | Journey J2 including save, reload and export | US-1 – US-3 |
| T-14 | Accessibility | Slider semantics and keyboard operation | Section 8 |

## 11. Acceptance criteria

- [ ] The original asset bytes are unchanged after any sequence of adjustments.
- [ ] Each basic adjustment at default is an exact identity.
- [ ] Preview and export match within tolerance for all six.
- [ ] Six active adjustments execute as one pass.
- [ ] Slider scrubbing meets the latency target on a 24 MP image and creates one undo step.
- [ ] Adjustments persist through save and reload and render identically in the CLI.
- [ ] A seventh adjustment can be added by registering a definition, with no pipeline or UI code changes (demonstrated by the `invert` test adjustment).

## 12. Dependencies

| Kind | Item |
| --- | --- |
| Requires | SPEC-AST-001 (image producer, mip textures), SPEC-RND-001, SPEC-EDT-006 for the panel (M4.2 only) |
| Requires (decisions) | ADR-014 confirmation, OQ-06 outcome |
| Third-party libraries | None new (`wgpu`, `naga`) |
| Enables | M4.3 – M4.8, M5.7 effects (shared pass infrastructure), SVG and PDF export of adjusted images |

## 13. Implementation checklist

M4.1:

- [ ] 1. `AdjustmentInstance` in the model with serialization and validation; `ImagePatch` support.
- [ ] 2. `AdjustmentDef`, registry and `ParamSchema` extensions (group, unit, step).
- [ ] 3. Shader assembly: template, uniform packing, working-space conversions, pipeline cache.
- [ ] 4. Pipeline execution in the image producer; result caching and invalidation.
- [ ] 5. `invert` test adjustment; identity skipping; pass counter (T-4, T-5).
- [ ] 6. Commands and resolvers; scrubbing through interactions (T-9).
- [ ] 7. Unknown-ID handling (T-8).
- [ ] 8. Export-resolution execution and tiling hook (T-6).
- [ ] 9. Schema-driven panel section (generic).

M4.2:

- [ ] 10. Exposure and brightness with numeric and golden tests.
- [ ] 11. Contrast and saturation.
- [ ] 12. Temperature and tint; hue.
- [ ] 13. Basic group ordering; reset and compare controls.
- [ ] 14. Cross-backend, fuzz, performance and accessibility tests (T-10 – T-12, T-14).
- [ ] 15. End-to-end J2 (T-13); update statuses.

## Open questions

| # | Question | Needed by | Resolution |
| --- | --- | --- | --- |
| 1 | Are the temperature gains above pleasing across typical photos, or should the coefficients be tuned? | M4.2 step 12 | Tune against a photo set before the MVP ships, then freeze |
| 2 | Should brightness be a midtone-preserving curve instead of an offset? | M4.2 | Leaning: keep the simple offset in `brightness`; offer tone controls in M4.8 |
| 3 | Gamma-space contrast pivot at 0.5 versus a perceptual mid-gray | M4.2 | Decide with reference comparisons |

## Change log

| Date | Change |
| --- | --- |
| 2026-12-15 | Created |
