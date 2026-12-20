# SPEC-IMG-001 — Adjustment Pipeline and Basic Adjustments

| | |
| --- | --- |
| **Status** | Implemented: M4.1 (the pipeline, steps 1 – 9) and M4.2 (the six adjustments and their interface, steps 10 – 15), every acceptance criterion verified; the M4.2 part completed and approved on 2026-12-20 under the maintainer's standing instruction of 2026-12-16 (T-0250) |
| **Milestone** | [M4.1](../../roadmap/phase-04-photo-editing.md#m41--adjustment-pipeline) (pipeline), [M4.2](../../roadmap/phase-04-photo-editing.md#m42--basic-adjustments) (six adjustments and UI) |
| **Features** | PH-03, PH-04, PH-05, PH-06; foundation for PH-07 – PH-10, PH-14 |
| **Priority** | P0 |
| **Owner crates and packages** | `chromavel-core` (`adjust`: the stack in the model, `ImagePatch.adjustments`, the encoding), `chromavel-render` (`adjust`: `AdjustmentDef`, `AdjustmentRegistry`, shader assembly, execution in the image producer; `adjust::basic`: the six definitions), `chromavel-engine` (`session::adjust`: the session's registry, commands, parameter sets, unknown adjustments, the compare preview), `chromavel-cli` (the `test-hooks` feature for golden scenes), `apps/web` (catalog messages, the load report; in M4.2 the grouped section in `features/properties`, the layer badge in `features/layers` and the compare command), `packages/ui` (the slider's default, larger steps, `Escape` and value text, M4.2) |
| **Last updated** | 2026-12-20 |

## 1. Feature overview

Image nodes carry an ordered stack of non-destructive adjustments. This specification defines the stack, the extension point for adjustments, GPU execution for preview and export, and the first six adjustments with their exact math so results are reproducible across platforms and versions.

M4.1 builds the pipeline and proves it with one test adjustment, `chromavel.test.invert`, which exists only in test builds (FR-16). **A production build of M4.1 registers no adjustment:** nothing changes for users until M4.2 registers the six basic ones. Everything a new adjustment needs is in place after M4.1: the model, the ops, the file format, the shader assembly, execution, caching, commands, and a section in the properties panel generated from the definition.

M4.2 registers the six basic adjustments in every build (FR-20) and completes the interface: the six appear as one "Adjust" section of the properties panel, in a fixed order, with resets, a hold-to-compare control, indicators of changed values, a list of unknown adjustments and a badge on the layer row (FR-21 – FR-27, section 8). From M4.2 on, the statement above no longer describes a production build; a document made by an M4.2 build may contain the six IDs of section 6, whose formulas are frozen there.

Already specified and only used here: the content producers, the content cache, invalidation and export mode ([SPEC-RND-001](../rendering/compositor.md)); asset textures with their mip chains and the image producer ([SPEC-AST-001](../assets/local-asset-store.md)); settling and visible regions of oversized content ([SPEC-VEC-001](../vector/basic-shapes.md)); ops, transactions and interactions ([SPEC-ENG-002](../engine/operations-and-history.md)); commands, queries and view models ([SPEC-ENG-003](../engine/engine-bridge.md)); parameter sets, `SetParam` and the panel generated from schemas ([SPEC-EDT-006](../editor/properties-panel.md)); the export task ([SPEC-EXP-001](../export/raster-export.md)).

Out of scope: neighborhood filters such as blur (M4.5), curves and levels (M4.8), presets (M4.6), adjustment layers (M4.7), crop (M4.3).

## 2. User stories

- **US-1:** As a user, I drag an exposure slider and the photo updates immediately.
- **US-2:** As a user, I can reset any adjustment or all of them and get my original photo back exactly.
- **US-3:** As a user, my adjustments are still editable after saving and reopening.
- **US-4:** As a developer, I add a new adjustment by writing one definition and one shader function.

## 3. Functional requirements

Terms used throughout:

- An **instance** is one entry of a stack: an adjustment ID, an `enabled` flag and parameters (section 6).
- A **definition** is a registered `AdjustmentDef`; an instance is **known** when a definition with its ID is registered in this build, otherwise **unknown**.
- The **effective value** of a parameter is the value the instance is rendered and shown with (FR-14).
- An instance is **active** when it is known, enabled and not an identity for its effective values. The **chain** of a node is the sequence of its active instances, in stack order.

### Pipeline (M4.1)

| ID | Requirement |
| --- | --- |
| FR-1 | An image node has `adjustments: Vec<AdjustmentInstance>`, applied in order, each with an `enabled` flag. The same adjustment ID may occur more than once in a stack. |
| FR-2 | The original asset is never modified; removing or disabling all adjustments yields pixels identical to having none. A node whose chain is empty is drawn exactly as an image without a stack: the same asset texture, no pass (section 5, "Execution"). |
| FR-3 | Adjustments are registered through `AdjustmentDef` with an ID, a parameter schema and a WGSL fragment function (section 6). Registering a definition is the only change needed for a new adjustment: the pipeline, the commands and the properties panel hold no code for a particular adjustment. |
| FR-4 | An instance with parameters at their defaults must be an exact identity and is skipped by the pipeline: every definition's `is_identity` holds for its defaults, and an identity instance is not part of the chain. |
| FR-5 | Consecutive per-pixel adjustments are fused into a single shader pass. In M4.1 every definition is per-pixel, so a chain of any length is one pass. |
| FR-6 | Each adjustment declares its working space (linear or gamma-encoded); the pipeline inserts conversions and avoids redundant ones between adjacent adjustments sharing a space. |
| FR-7 | Adjustments operate on straight (non-premultiplied) color; alpha is preserved unchanged. |
| FR-8 | Intermediate values are not clamped between adjustments; clamping to the displayable range happens once at the end of the chain. |
| FR-9 | Interactive preview runs on the mip level appropriate to the on-screen size; export runs at the resolution export requires. Per-pixel adjustments must give the same result at every resolution. The level is chosen from the scale the content is asked for, in screen and export mode alike (section 5, "Resolution"). |
| FR-10 | The adjusted result is cached per node and invalidated when parameters, the stack or the asset change. |
| FR-11 | An unknown adjustment ID is preserved in the document with its parameters as they were read, skipped when rendering, and reported in `DocumentInfo.unknownAdjustments` and in the load report (section 7). |
| FR-12 | Commands exist to add, remove, reorder, enable or disable, set parameters, reset one, and reset all (section 7). Each is one transaction of `SetProps` ops with `ImagePatch { adjustments }` and one undo step; a command that changes nothing records nothing. |
| FR-13 | Parameter scrubbing is an interaction: continuous preview, one history entry. `SetAdjustmentParams` and `SetParam` take the `interaction` of an open client interaction and replace its preview, as `SetParam` does today (SPEC-EDT-006 section 5, "Interactions"). |
| FR-14 | **Effective values.** For a known instance, the effective value of each parameter of its definition is the stored value when it is a number, clamped to the parameter's range; the parameter's default when the member is absent or is not a number. Stored members that the definition does not declare are kept and ignored. Rendering, `is_identity`, cache keys and the values the panel shows use effective values only, so no stored data can make the pipeline fail. |
| FR-15 | **Structure.** `chromavel-core` validates the structure of a stack and nothing else, since it has no registry: at most 64 instances; an ID of 1 to 128 characters, made of segments of ASCII letters, digits, `_` and `-` separated by single `.`, with at least two segments; at most 64 parameters per instance, each name 1 to 64 bytes; any JSON value as a parameter's value. An op or a file that breaks a rule is rejected (section 7). |
| FR-16 | **The test adjustment.** `chromavel.test.invert` (section 6) is compiled and registered only in test builds: behind the `test-hooks` feature of `chromavel-render`, `chromavel-engine`, `chromavel-wasm` and `chromavel-cli`. In a production build its ID is unknown, so a document that contains it follows FR-11. No document made by a production build contains it. |
| FR-17 | **Parameter sets.** Every registered definition is exposed as one parameter set of SPEC-EDT-006, applying to image nodes, so that the properties panel shows one section per registered adjustment without panel code (section 5, "Panel"). |
| FR-18 | **A chain that cannot be compiled** (its assembled shader fails validation or pipeline creation) never fails a frame: the node is drawn without adjustments, the failure is counted and reported once as the notice `adjust.shader_failed`, and the chain is not compiled again until the device is recreated. |
| FR-19 | **Bounded results.** The adjusted result of a node is at most 4,096 texels on a side: where the chosen level is larger, only the visible region is produced (section 5, "Resolution"). |

### Basic adjustments (M4.2)

| ID | Requirement |
| --- | --- |
| FR-20 | The six adjustments in section 6 are implemented with the stated parameters, ranges and formulas. They are definitions in `chromavel_render::adjust::basic`, registered by `adjust::builtin()` in the canonical order: exposure, temperature, contrast, brightness, saturation, hue. Each has the group `basic`. Every build registers exactly these six as built-in definitions; a test-hooks build registers the test adjustment after them (FR-16). |
| FR-21 | **Canonical order.** The basic adjustments are presented as one "Adjust" group in a fixed canonical order (exposure, temperature and tint, contrast, brightness, saturation, hue), independent of the order in which the user touched them. Each is added to the stack on first change. The order is the registration order of the definitions that share a group, and it holds in the stack as well as in the panel: when a write creates an instance of a definition that has a group (`SetParam` on one of its parameters, `SetAdjustmentParams` addressed by ID to a target without an instance, or `AddAdjustment` without `index`), the instance is inserted before the first instance in the stack whose definition has the same group and was registered later, and at the end of the stack when there is none. An instance of a definition without a group is appended, as in M4.1. `AddAdjustment` with `index` and `ReorderAdjustment` place an instance where they are told to, and nothing reorders a stack afterwards: the stack order is what is rendered (FR-1). The panel shows the sets in registration order whatever the stack's order is. |
| FR-22 | **Hold to compare.** A hold-to-compare control shows the image without adjustments while held: `SetComparePreview` (section 7) names image nodes that are drawn as if their chains were empty. The preview is editor state: it is not an op, not undoable, not saved, does not make the document dirty, is allowed in a read-only session, and never reaches an export, a thumbnail or the selection's picture. It ends when the control is released, when a document is loaded or replaces the current one, and, for a node, when that node is deleted. |
| FR-23 | **A change made in the panel is visible.** A write through an adjustment's parameter set (`SetParam`) enables the instance it writes: the first instance of that ID, if it was disabled, becomes enabled in the same op. While the first instance of an ID is disabled in some selected image, its parameters carry the note `adjust.off` in `SelectionState.notes`. The M4.2 interface has no control that disables an instance; a disabled instance comes from a command (`SetAdjustmentEnabled`), a script or another version. |
| FR-24 | **Reset.** Each adjustment of the group has a reset control (`ResetAdjustments` with its ID) and the group has "Reset all" (`ResetAdjustments` without an ID), each for the selected images and one undo step. After a reset of everything, the images are drawn byte for byte as before any adjustment (FR-2). A reset control is enabled only when it would change what the panel shows: some parameter it covers differs from its default or is mixed. |
| FR-25 | **Controls.** Every parameter of an adjustment has a number field and a slider for the same value (SPEC-EDT-006 FR-16). A parameter whose schema has a `default` shows an indicator while its value differs from the default or is mixed, and its slider returns to the default on a double-click and on `Home`. A slider steps with the arrow keys, by a larger step with `Shift` and with `Page Up` and `Page Down`, cancels its drag or its run of key steps on `Escape`, and exposes its value as text with the unit in words (section 8). These are behaviors of the panel and of the base slider for any parameter set, driven by the schema: no code names an adjustment, a group or a parameter (FR-3). |
| FR-26 | **Unknown adjustments in the selection.** `SelectionState.unknownAdjustments` lists the distinct unknown IDs in the stacks of the selected images; the panel lists each as "Unavailable adjustment" with its ID and a control that removes it (`RemoveAdjustment` by ID). |
| FR-27 | **Layer badge.** `LayerRow.adjusted` is true for an image node whose chain is not empty; the layers panel marks such a row. |

## 4. Technical requirements

| ID | Requirement |
| --- | --- |
| TR-1 | [NFR-03](../../product/non-functional-requirements.md#interaction): parameter change to updated preview within 33 ms on a 24 MP image with all six active. M4.1 measures it natively with the test adjustment at fit zoom (T-12); the browser measurement with the six is M4.2's. |
| TR-2 | Works on the WebGL2 baseline: fragment shaders only ([rendering-engine.md](../../architecture/rendering-engine.md#backend-baseline)). The assembled shader uses `textureLoad` with an explicit level, uniform buffers and no feature beyond GLSL ES 3.00. |
| TR-3 | Intermediates use 16-bit float targets where available; with 8-bit fallback, the whole fused chain still runs in one pass so no precision is lost between adjustments ([OQ-06](../../architecture/open-questions.md#oq-06-float-render-targets-on-webgl2)). M4.1 has no intermediate target at all: every chain is one pass that computes in `f32` and writes its 8-bit result (section 5, "Precision"). Float intermediates are built and confirmed with the first chain of more than one pass (M4.5). |
| TR-4 | Shaders are assembled from registered functions and validated with `naga` at build time for every registered combination pattern, and at runtime for dynamically assembled chains. Build time: tests validate every registered definition alone and all of them in registration order, under the WebGL2 capabilities, and translate them to GLSL ES 3.00. Runtime: each assembled chain is parsed and validated by `naga` before its shader module is created (FR-18). |
| TR-5 | No NaN or infinite values reach the output for any parameter values within range and any input pixel. The uniform values of a chain are finite for any stored parameters (FR-14). M4.2: a stack may hold up to 64 instances with gains (exposure at +5 is × 32, contrast at +100 is × 25.45), so an unbounded intermediate could overflow `f32` and turn into NaN in a later instance; the fused pass therefore bounds `c` to ± 10^15 per channel after every instance (section 5, "Fusion", step 3), which no chain that stays within a displayable result can reach. Every divisor and every argument of a transcendental function is computed on the CPU in `uniforms` (section 6), where the ranges keep them finite. |
| TR-6 | Cross-backend results match within golden tolerance. |
| TR-7 | Images larger than the maximum texture size are processed in tiles (prepared here; exercised by M4.5 and M8.1). M4.1 prepares it with `AdjustmentDef::footprint` and the region production of FR-19; an asset never exceeds the device's texture limit in the MVP, because images above 8,192 px are downscaled at import ([image-processing.md](../../architecture/image-processing.md#large-images)), so no tiled execution exists yet ([TD-50](../../tasks/technical-debt.md)). |
| TR-8 | The changes to persisted and exchanged data are additive: the file format stays at version 1 (an image node without `adjustments` has an empty stack, and an empty stack is not written), the op format stays at version 1 (`adjustments` is an optional member of an image patch), and `PROTOCOL_VERSION` does not change (new commands, a query, optional members). The version 1 fixture loads and renders as before; `just gen-schema` and `just gen-types` are run and committed. |
| TR-9 | Commands, queries and the values they carry are bridge messages, and stacks arrive in files, clipboard fragments and remote transactions: all untrusted. An unknown ID, a wrong index, a value of the wrong type, a number that is not finite or is out of range return an error or follow FR-14, and never panic. |
| TR-10 | The same command on the same document gives the same ops natively and in WebAssembly; the shared command script gains steps for the adjustment commands (SPEC-ENG-003 T-2, T-3). |
| TR-11 | `chromavel-core` gains no registry, GPU or platform dependency. The direction of crate dependencies does not change (`just deps-check`). |
| TR-12 | Moving a slider never compiles a shader: pipelines are cached by the chain's sequence of adjustment IDs, and parameters are uniforms. At most 64 pipelines are kept, least recently used first out. |
| TR-13 | The engine's WebAssembly build stays within [NFR-10](../../product/non-functional-requirements.md#loading-and-size) (`just size-check`); runtime validation uses the `naga` that `wgpu` already links. |
| TR-14 | M4.2's changes to exchanged data are additive, and `PROTOCOL_VERSION`, the file format and the op format do not change: the `ParamUnit` member `stops`, the command `SetComparePreview`, `SelectionState.unknownAdjustments` and `LayerRow.adjusted` (both absent means empty and false), and the note code `adjust.off`. The engine and its client ship together, so a client always knows the units its engine sends. `just gen-types` is run and committed. |
| TR-15 | The compare preview changes no document state: no transaction, no history entry, no `DocumentDirty`, no autosave. It reaches the renderer only through the screen frame's `RenderRequest`; export mode, the thumbnail and `Session::render_selection` never carry it. |
| TR-16 | The properties panel and `packages/ui` stay generic (FR-3): the grouped section, its resets, the indicators and the slider behaviors are driven by `ParamSchema.group`, `ParamSpec.default` and the view model. No file under `apps/web/src/features/properties` or `packages/ui` contains an adjustment ID, a parameter name or the group name `basic`; headings and labels are catalog lookups by ID. |
| TR-17 | The layer tree is not sent again for a parameter change that leaves every row's `adjusted` as it was, so a scrub sends it at most when the chain becomes empty or stops being empty. |

## 5. Architecture considerations

- Design: [image-processing.md](../../architecture/image-processing.md#non-destructive-pipeline). Decisions: [ADR-014](../../architecture/technical-decisions.md#adr-014-one-gpu-implementation-of-image-adjustments), [ADR-009](../../architecture/technical-decisions.md#adr-009-color-pipeline), [ADR-027](../../architecture/technical-decisions.md#adr-027-adjustment-definitions-and-their-registry-in-chromavel-render).
- The pipeline sits inside the image content producer: `asset texture (mip) → adjustment chain → content`. The compositor is unaware of adjustments.
- The parameter schema drives the properties panel generically ([frontend-architecture.md](../../architecture/frontend-architecture.md)); the "Adjust" group is a UI grouping declared by the definitions (`group: "basic"`), not special-cased code.
- The same pipeline later serves adjustment layers with the backdrop as input (M4.7).

**Where things live** (ADR-027). `chromavel-engine` depends on `chromavel-render` and not the reverse, and the renderer needs each definition's shader function, working space, identity test and uniform values. So `AdjustmentDef` and `AdjustmentRegistry` are in `chromavel_render::adjust`. The session owns the registry, as it owns the typesetter, and lends it to the renderer with every `RenderRequest`; the engine reads the same definitions to validate commands, to answer `ListAdjustments` and to build the parameter sets. `chromavel-core` holds the stack as data and knows no definition.

**Model.** `ImageData` gains `adjustments`, and `ImagePatch` gains `adjustments: Option<Vec<AdjustmentInstance>>`, a whole-stack replacement: the op's inverse is the previous stack, and the change is reported with `PropMask::ADJUSTMENTS`, which the model and the renderer's invalidation table have reserved since M2.2 and M2.4. Whole-stack replacement keeps the op set unchanged and makes every stack edit trivially reversible; two collaborators who edit different adjustments of one image at once would overwrite each other, which is recorded as [TD-51](../../tasks/technical-debt.md) for the sync model (M9.1). Stacks travel with their node through `InsertNode`, `Duplicate`, the clipboard and remote transactions without further code.

**Fusion.** The pipeline builds a shader from a template whose body calls each adjustment's function in order; parameters go into one uniform block. Compiled pipelines are cached by the sequence of adjustment IDs, so moving a slider never recompiles (TR-12). The fragment stage of a chain is, in order:

1. Load the source texel with `textureLoad` at the chosen level: premultiplied, gamma-encoded sRGB, as asset textures are stored.
2. Unpremultiply: `c = rgb / a` when `a > 0`, else `c = 0` (FR-7).
3. For each instance of the chain: convert `c` to the instance's working space if the current space differs (the chain starts in gamma space), then `c = f(c, p)` with the definition's function and the instance's uniform values. No clamp to the displayable range between instances (FR-8). From M4.2, the instance is followed by `c = clamp(c, −10^15, 10^15)`, which keeps every later step finite (TR-5): the bound is far outside any value that can come back into 0 – 1, its 2.4th power still fits `f32`, and it changes no result of M4.1.
4. Convert to gamma space if the current space is linear.
5. Clamp `c` to 0 – 1, then write `vec4(c × a, a)`.

The conversions are the sRGB transfer functions, extended to values outside 0 – 1 so that unclamped intermediates survive them: `sign(x) × f(|x|)`, where `f` is the piecewise sRGB function on 0 – 1 and continues with its power branch above 1. They are applied to non-negative arguments only, so they produce no NaN (TR-5). A fully transparent texel stays `(0, 0, 0, 0)`.

**Shader assembly.** The template is one WGSL file, `adjust.wgsl`, with the vertex stage, the uniform block, the helpers every definition may call (`srgb_to_linear`, `linear_to_srgb`, `luma`) and two insertion points: the definitions' functions, each once however often it occurs in the chain, and the body of step 3. A definition's function has the fixed signature `fn <name>(c: vec3<f32>, p: vec4<f32>) -> vec3<f32>`; `<name>`, and the name of every helper the definition's source declares, starts with `adj_` followed by the definition's ID with `.` and `-` replaced by `_`, so that sources of different definitions cannot collide. The uniform block is the same for every chain: one header (the origin of the produced region in texels of the level, and the level) and 64 `vec4<f32>`, one per instance of the chain, so a chain's pipeline layout never depends on its length. A definition therefore has at most four uniform floats (`AdjustmentDef::uniforms`, by default its effective values in parameter order); the six basic adjustments need at most three. The CPU side of an adjustment (the power of two of the exposure, the gains of the temperature adjustment, the tangent of the contrast, the cosine and sine of the hue) is computed in `uniforms`, in `f64`, and is part of the definition: it is not a second implementation of the pixel math. The shader functions of the six use only `+`, `−`, `×`, `dot`, `mix` and the template's `luma`, so that backends cannot differ in how they evaluate a transcendental function (section 6).

**Execution.** `ImageProducer::produce` resolves the node's chain from the registry in its `ProduceRequest`:

- **Empty chain** (no stack, every instance disabled, unknown or an identity): it returns the asset's texture as content, exactly as before M4.1. No pass runs, no texture is created, and the pixels are identical to those of a node without a stack by construction (FR-2, FR-4, T-4). `cache_key` gives such a node the key it had before M4.1.
- **Otherwise** it creates a content texture the size of the chosen level (or of the visible region, below), draws one full-target triangle with the chain's pipeline and uniforms, and returns that texture as content, sampled bilinearly. The texture is owned by the node's cache entry and counted in the content cache's budget. This is one *adjustment pass*, counted in `RenderStats.adjustment_passes` (T-5).

The asset's texture is not ready: the producer answers as today (placeholder, the asset reported as wanted). A missing asset draws its placeholder and icon without adjustments.

**Resolution** (FR-9, FR-19). The request's scale bucket says how many texels per local unit the content is wanted at, in screen and export mode alike. The producer takes the highest mip level (the smallest texture) whose width and height are both at least the node's size multiplied by the bucket's scale, and level 0 when no level is. Result texels map one to one to texels of that level, so a per-pixel chain gives, at each level, exactly the adjusted texels of that level. When the level is larger than 4,096 texels on a side, only the request's visible region is produced: the region is snapped outward to the 256-texel grid with one cell of margin and clipped to the level, by the function the vector producer uses for oversized shapes (SPEC-VEC-001 TR-3). In export the visible region is the tile being drawn, so an export at level 0 of an 8,192 px image never holds more than a tile's worth of adjusted pixels. While the screen scale changes, the previous level's result is shown until the view settles, by the settling rule of SPEC-VEC-001 section 5; a parameter change drops the node's content, so its next frame shows the new result. An adjusted result has no mip chain: it is minified by at most 2.83 times with bilinear filtering, where the unadjusted image is sampled trilinearly ([TD-52](../../tasks/technical-debt.md)). M4.2 keeps this (open question 10): the level covers the bucket, so the minification is bounded, and producing a second level would add work to every slider preview. No scene at a fractional zoom has shown aliasing so far, and none was built to look for it, so TD-52 stays open with its trigger.

**Caching and invalidation** (FR-10). For a node with a chain, the content key holds the asset hash, the node's size, each chain instance's ID and uniform values (as bits), the level and, for a region, its rectangle. A transaction that changes a stack reports `Props(ADJUSTMENTS)`, which drops the node's cached content (SPEC-RND-001 section 6, "Invalidation"); a new upload of the asset drops it as today. Two nodes that show one asset with different stacks have two results and share the asset texture. An evicted result is produced again when it is next drawn. Pipelines, the uniform buffer and results are GPU state: device-loss recovery rebuilds them from the document, and forgets the chains that failed (FR-18).

**Precision** (TR-3, ADR-009). A fused chain converts 8-bit texels to `f32`, computes every instance in `f32` and quantizes once, when the pass writes its `Rgba8Unorm` result: no precision is lost between adjustments, on every backend, without a float target. The result is 8-bit premultiplied like all other content, so the compositor, the content cache's accounting and readback are unchanged. The pass does not dither: its output is deterministic for the golden tests and equal on screen and in export, and an identity never runs it. M4.2 decided that it stays so (open question 4): the sources are 8-bit, the chain computes in `f32` and quantizes once, so the banding that strong exposure or contrast can show on a smooth gradient is the source's own 8-bit steps pulled apart, which dithering the output cannot put back; a dither would also end the byte-exact golden images and the equality of screen and export. The question returns with sources of more than 8 bits per channel. ADR-009's float intermediates and the dithered final pass therefore wait for the first chain that cannot be one pass (M4.5); ADR-009 records it.

**Commands and interactions.** The six commands are resolvers in `session::adjust`, registered in the command registry: each reads the target's stack, computes the new one and returns one `SetProps` op per changed node (rule 1 of [Commands, transactions, ops](../../architecture/rust-engine-architecture.md#commands-transactions-ops)). `ResolveContext` gains the adjustment registry. Scrubbing is `BeginInteraction`, then `SetAdjustmentParams` or `SetParam` with `interaction` for each preview, then `CommitInteraction` or `CancelInteraction`: each preview is resolved against the state at begin and replaces the previous one, through the path `Session::preview_param` already implements for `SetParam`.

**Panel** (FR-17, step 9). For each definition the session registers a `ParamSet` after the built-in ones, in the order the definitions were registered:

- Its ID is the adjustment's ID; each parameter's ID is `<adjustment ID>.<parameter name>`. Its schema is generated from the definition: number parameters with the definition's range, step, precision and unit, `slider: true` and `wide: true` (a slider beside its field needs the row for its track, as the opacity slider of SPEC-EDT-006 has), and the new optional members `default` (on `ParamSpec`) and `group` (on `ParamSchema`), which the panel ignores until M4.2.
- It applies to image nodes.
- **Read:** the effective value of the parameter in the first instance of that ID in the node's stack, whether enabled or not; the parameter's default when the stack has no such instance.
- **Write:** the first instance of that ID gets the value; a node without one gets a new enabled instance appended to its stack, holding that parameter. Writing the default to a node without an instance produces no op. Each write is one `SetProps` op with the whole new stack. From M4.2, the new instance is placed by the canonical order instead of appended (FR-21), and a write enables a disabled first instance (FR-23).

`SelectionState.schemas` then lists the set for a selection of image nodes, `common` and `mixed` carry its values, and the panel of SPEC-EDT-006 draws the section: a heading and one number field with a slider per parameter, scrubbed through `SetParam` with `interaction`. No file under `apps/web/src/features/properties` or `packages/ui` changes. Every set and parameter has a catalog message (SPEC-EDT-006 TR-11, checked by its T-24), so the test adjustment's are "Invert" and "Amount". M4.2 adds the messages of the six and builds the grouped section below.

**The basic definitions** (M4.2, FR-20). `chromavel_render::adjust::basic` holds six unit structs, one per row of the table in section 6, and `builtin()` registers them in that order; nothing else in the renderer or the engine names them. `AdjustmentUnit` gains `Stops`, mapped to the protocol's `ParamUnit::Stops`. Each definition keeps the default `is_identity` (all values at their defaults) and overrides `uniforms` where the table gives a computed value. Registering the six changes what the M4.1 tests see of a production registry: `builtin()` is no longer empty, `ListAdjustments` and `GetParamSchemas` list six sets in a production build and seven in a test-hooks build, and the production build's panel shows the Adjust section; those tests are updated by the task that registers the definitions (T-0251), and T-4, T-16, T-18, T-20 and T-21 then cover the six by iterating the registry, as they already do.

**Canonical order** (FR-21). The rank of a definition is its position in the registry. `session::adjust` has one function that inserts a new instance into a stack: for a definition with a group it returns the position of the first instance whose ID is registered, has the same group and a higher rank, or the stack's length; for a definition without a group, the stack's length. The parameter set's write, `SetAdjustmentParams` by ID and `AddAdjustment` without `index` all use it, so a stack built only through the panel is always in canonical order, whatever the order of the user's changes, and two images adjusted in different orders with the same values have equal stacks and share a pipeline. Instances of unknown IDs and of other groups are not moved and do not count: with `[contrast, X]` in a stack, a new saturation goes to the end, after `X`, and a new exposure goes before the contrast. Interaction previews are resolved against the state at begin (FR-13), so a scrub that creates an instance inserts it at the same position in every preview.

**Compare preview** (FR-22, TR-15). The session holds a set of node IDs, empty by default. `SetComparePreview` with `showOriginal: true` replaces it with the image nodes among the targets; with `false` it empties it. When the set changes, the session invalidates the content of the nodes that entered or left it, as `Props(ADJUSTMENTS)` does, and requests a frame. A screen frame's `RenderRequest` carries the set as `unadjusted`; the image producer treats a node in it as a node with an empty chain, in `produce` and in `cache_key` alike, so the frame shows the asset's texture and runs no pass for it (FR-2), and releasing the control produces the adjusted result again from the same pipeline. The session empties the set on `NewDocument` and `LoadDocument`, and drops a node from it when a transaction (a local one, an undo or a remote one) deletes the node. The export task, the thumbnail and `render_selection` build their requests with an empty set. The set is not part of any view model: the control that holds it is the only writer, and it releases on pointer up, key up and loss of focus (section 8).

**The grouped section** (M4.2, FR-21, FR-24 – FR-26, TR-16). The panel walks `SelectionState.schemas` as before. Consecutive sets whose schemas have the same `group` are drawn as one section: its heading is the message `properties.group.<group>`, and each set is a labeled group of controls inside it, named by the set's own message `properties.section.<set ID>`. A set without `group` is a section of its own, as in M4.1. The section's heading holds "Reset all" and "Hold to compare" when at least one of its parameters has a `default`; the unknown adjustments of FR-26 are listed at the end of the last grouped section, or after the last section when no set has a group. Whether a value "differs from its default" is the comparison of `SelectionState.common[param]` with `ParamSpec.default`, or the parameter being in `mixed`; the panel computes nothing else. The base slider gains the props this needs (a reset value, value text, a cancel callback) and no knowledge of adjustments.

**Loading.** `chromavel-core` reads and writes stacks without knowing definitions. When the session loads a document (`LoadDocument`), it rewrites every stored parameter of a known instance that differs from its effective value to the effective value, before the document is installed, and adds the count to the load report's `clamped`; it lists the unknown IDs in the report. Stacks that arrive by other ways (paste, remote transactions, `SetProps`) are not rewritten: FR-14 makes them safe as they are.

**Decisions forced:** ADR-027. ADR-014 is accepted or replaced at the end of M4.1 on its evidence (section 11). M4.2 forces no new decision record: its choices are within ADR-009, ADR-014 and ADR-027 and are recorded in the open questions below; ADR-009 notes that the fused pass stays without dithering.

## 6. Data structures

### Model (`chromavel-core`, module `adjust`)

```rust
pub struct AdjustmentInstance {
    pub id: AdjustmentId,          // "chromavel.adjust.exposure"; syntax of FR-15
    pub enabled: bool,             // default true; written only when false
    pub params: AdjustmentParams,  // name → JSON value; written only when not empty
}

pub struct AdjustmentId(String);                       // validated on construction and on decode
pub type AdjustmentParams = BTreeMap<String, Value>;   // `Value` is the model's JSON value (`extension`)

pub const MAX_ADJUSTMENTS: usize = 64;        // instances per stack
pub const MAX_ADJUSTMENT_PARAMS: usize = 64;  // parameters per instance

pub struct ImageData { asset, size, adjustments: Vec<AdjustmentInstance> }   // `adjustments()`, `with_adjustments()`
pub struct ImagePatch { asset, size, adjustments: Option<Vec<AdjustmentInstance>> }
```

Parameters are JSON values so that an unknown adjustment's parameters are kept exactly as read, whatever their kinds; the map is ordered by name, so a stack is written deterministically. Invariant I-12 joins [SPEC-ENG-001](../engine/document-model.md) section 6: every stack satisfies FR-15. `Document::apply` rejects a patch whose stack breaks it with `InvalidValue`; the history's memory accounting counts the stacks an op holds.

**Encoding.** In `document.json` an image node has the member `adjustments`, an array of objects `{ "id", "enabled"?, "params"? }`; the member is absent for an empty stack. An instance is a closed value ([SPEC-ENG-004](../engine/project-file-format.md) FR-6): an unknown member of an instance, or a stack that breaks FR-15, is a schema error. On a node of another kind `adjustments` stays an unknown member, preserved as before. In the op format an image patch has the optional member `adjustments` with the same array; it needs `kind: "image"`, as `asset` does. A build without this member rejects such a transaction whole, as SPEC-COL-001 TR-3 requires of anything it does not know.

**File-format impact:** additive within version 1 (the `adjustments` array on image nodes is already shown in [SPEC-ENG-004](../engine/project-file-format.md)). A build older than M4.1 keeps the member as an unknown member of the node and writes it back.

### Definitions (`chromavel-render`, module `adjust`)

```rust
pub trait AdjustmentDef {
    fn id(&self) -> &str;                       // "chromavel.adjust.exposure"
    fn params(&self) -> &[AdjustmentParam];     // in display order; at most 64
    fn group(&self) -> Option<&str> { None }    // "basic": a grouping for the panel (M4.2)
    fn working_space(&self) -> WorkingSpace;    // Linear | Gamma
    fn footprint(&self, values: &[f64]) -> Footprint { Footprint::PerPixel }
    fn shader(&self) -> ShaderFn;               // WGSL: fn name(c: vec3<f32>, p: vec4<f32>) -> vec3<f32>
    /// `values` are effective values, in `params()` order. By default: all equal their defaults.
    fn is_identity(&self, values: &[f64]) -> bool;
    /// The instance's `vec4<f32>`. By default: the first four values.
    fn uniforms(&self, values: &[f64]) -> [f32; 4];
}

pub struct AdjustmentParam {     // numbers only in M4.1; other kinds arrive with the adjustments that need them
    pub name: &'static str,      // "stops"
    pub min: f64, pub max: f64, pub default: f64,
    pub step: f64, pub precision: u8,
    pub unit: AdjustmentUnit,    // None | Percent | Degrees | Stops (M4.2); mapped to the protocol's `ParamUnit`
}

pub enum WorkingSpace { Linear, Gamma }
#[non_exhaustive] pub enum Footprint { PerPixel }      // a neighborhood radius joins in M4.5
pub struct ShaderFn { pub name: &'static str, pub source: &'static str }

pub struct AdjustmentRegistry { /* definitions by ID, in registration order */ }
impl AdjustmentRegistry {
    pub fn register(&mut self, def: Arc<dyn AdjustmentDef>) -> Result<(), AdjustmentError>;
    pub fn get(&self, id: &str) -> Option<&Arc<dyn AdjustmentDef>>;
    pub fn iter(&self) -> impl Iterator<Item = &Arc<dyn AdjustmentDef>>;
}
pub fn builtin() -> AdjustmentRegistry;   // empty in M4.1; from M4.2 the six of `adjust::basic`, in canonical order

pub fn effective(def: &dyn AdjustmentDef, params: &AdjustmentParams) -> Vec<f64>;   // FR-14
pub fn assemble(chain: &[&dyn AdjustmentDef]) -> Result<String, AdjustmentError>;   // validated WGSL (TR-4)
```

`register` refuses a duplicate ID, an ID that breaks FR-15, a parameter whose range, default, step or precision is not coherent (a default outside the range, a range that is not finite), defaults that are not an identity, a function name without the definition's prefix, and a source that does not validate alone (`AdjustmentError::Duplicate`, `InvalidDefinition`, `Shader`). A registered definition is never removed or replaced, so an ID names one definition for the life of a registry.

Additive members elsewhere in the renderer: `RenderRequest.adjustments: &AdjustmentRegistry` and `ProduceRequest.adjustments`; `RenderStats.adjustment_passes` (adjustment passes of the last frame), `adjustment_pipelines` (pipelines compiled since the device was created) and `adjustment_failures` (chains that failed, FR-18); `Renderer::take_adjustment_failures()` for the session's notice.

### The test adjustment

`chromavel_render::adjust::testing::Invert`, behind the crate's `test-hooks` feature and in its own tests:

| ID | Parameter | Range | Default | Step, precision | Space | Formula |
| --- | --- | --- | --- | --- | --- | --- |
| `chromavel.test.invert` | `amount` | 0 … 1 | 0 | 0.01, 2 | Gamma | `c' = mix(c, 1 − c, amount)` |

`chromavel-engine`'s `test-hooks` feature enables the renderer's and makes `Session::new` register it after the built-in definitions; `chromavel-wasm`'s feature already forwards to the engine's, and `chromavel-cli` gains a `test-hooks` feature that does the same, for the golden scenes. Tests that need a second definition (the other working space, an invalid shader) define it themselves and register it through `Session::register_adjustment` or the registry.

### Protocol (`chromavel-engine`, `protocol/adjust.rs`)

```rust
/// Which instance of a stack a command addresses.
#[serde(untagged)]
pub enum AdjustmentRef {
    Index { index: u32 },   // the instance at this position
    Id { id: String },      // the first instance with this adjustment ID
}

#[serde(rename_all = "camelCase")]
pub struct AdjustmentInfo {
    pub id: String,
    pub schema: ParamSchema,          // the adjustment's parameter set
    pub working_space: String,        // "linear" | "gamma"
}

pub struct ParamSchema { id, params, switch, pub group: Option<String> }      // `group` new, optional
pub struct ParamSpec   { id, kind, wide, pub default: Option<ParamValue> }    // `default` new, optional
pub struct DocumentInfo { …, pub unknown_adjustments: Vec<String> }   // distinct unknown IDs in the document, in ID order
pub struct LoadReport   { …, pub unknown_adjustments: Vec<String> }   // the same, of the loaded document; not clean when not empty
```

### Protocol additions of M4.2

```rust
pub enum ParamUnit { None, Length, Degrees, Percent, Stops }   // `stops` new: photographic stops

// Command (editor state); section 7
SetComparePreview { ids: Option<Vec<NodeId>>, show_original: bool }   // wire: `showOriginal`

pub struct SelectionState { …, pub unknown_adjustments: Vec<String> }   // FR-26; `#[serde(default)]`
pub struct LayerRow       { …, pub adjusted: bool }                      // FR-27; `#[serde(default)]`
```

`SelectionState.unknownAdjustments` holds the distinct unknown IDs in the stacks of the selected nodes, in ID order, when every selected node is an image, and is empty otherwise, as the adjustment sets apply only then (SPEC-EDT-006 FR-7). `LayerRow.adjusted` is computed with the session's registry from the document as it is drawn, so an interaction's preview counts and the compare preview does not.

In the renderer: `RenderRequest.unadjusted: &BTreeSet<NodeId>` and its counterpart on `ProduceRequest`, the nodes drawn without their chains (section 5, "Compare preview"). In the session: `Session::compare_preview() -> &BTreeSet<NodeId>`.

### Definitions of the basic adjustments (M4.2)

`chromavel_render::adjust::basic`. The full IDs are `chromavel.adjust.<suffix>`; the rows are in registration order, which is the canonical order of FR-21; every definition has `group() = Some("basic")`, the footprint `PerPixel` and the default `is_identity`.

Notation: `c` is an RGB triple, straight alpha, in the stated working space, not clamped (FR-8). Luma `Y(c) = 0.2126 r + 0.7152 g + 0.0722 b`, the template's `luma`. `p` is the instance's `vec4<f32>`: each component is computed by `uniforms` in `f64` from the effective values and then converted to `f32`; components not listed are 0.

**Parameters.**

| ID suffix | Parameter | Range | Default | Step | Precision | Unit |
| --- | --- | --- | --- | --- | --- | --- |
| `exposure` | `stops` | −5 … +5 | 0 | 0.01 | 2 | `Stops` |
| `temperature` | `temperature` | −100 … +100 | 0 | 1 | 0 | `None` |
| `temperature` | `tint` | −100 … +100 | 0 | 1 | 0 | `None` |
| `contrast` | `amount` | −100 … +100 | 0 | 1 | 0 | `None` |
| `brightness` | `amount` | −100 … +100 | 0 | 1 | 0 | `None` |
| `saturation` | `amount` | −100 … +100 | 0 | 1 | 0 | `None` |
| `hue` | `degrees` | −180 … +180 | 0 | 1 | 0 | `Degrees` |

**Formulas.**

| ID suffix | Space | Uniforms (`f64`, then `f32`) | Function `c' = f(c, p)` |
| --- | --- | --- | --- |
| `exposure` | Linear | `p.x = 2^stops` | `c' = c × p.x` |
| `temperature` | Linear | `t = temperature / 100`, `n = tint / 100`; `r = (1 + 0.3 t − 0.05 n, 1 − 0.25 n, 1 − 0.3 t − 0.05 n)`; `p.xyz = r / Y(r)` | `c' = c × p.xyz`, per channel |
| `contrast` | Gamma | `p.x = k = tan((1 + 0.95 × amount / 100) × π / 4)` | `c' = (c − 0.5) × p.x + 0.5` |
| `brightness` | Gamma | `p.x = amount / 100 × 0.5` | `c' = c + p.x` |
| `saturation` | Linear | `p.x = s = 1 + amount / 100` | `c' = mix(vec3(Y(c)), c, p.x)`, that is `Y(c) × (1 − s) + c × s` |
| `hue` | Gamma | `θ = degrees × π / 180`; `p.x = cos θ`, `p.y = sin θ` | `c' = H(p.x, p.y) × c`, with the matrix below |

The hue matrix, with `C = p.x` and `S = p.y`, applied to the column vector `(r, g, b)`:

```text
        | 0.213 + 0.787 C − 0.213 S    0.715 − 0.715 C − 0.715 S    0.072 − 0.072 C + 0.928 S |
H(C,S) = | 0.213 − 0.213 C + 0.143 S    0.715 + 0.285 C + 0.140 S    0.072 − 0.072 C − 0.283 S |
        | 0.213 − 0.213 C − 0.787 S    0.715 − 0.715 C + 0.715 S    0.072 + 0.928 C + 0.072 S |
```

The constants are written in the shader exactly as here, with three decimals.

Values that follow from the formulas, for the numeric tests (T-3):

| Adjustment | Parameters | Uniforms |
| --- | --- | --- |
| `exposure` | `stops` 1; −5; 5 | `p.x` 2; 0.03125; 32 |
| `temperature` | `temperature` 100, `tint` 0 | `r = (1.3, 1, 0.7)`, `Y(r) = 1.04212`, `p.xyz ≈ (1.24746, 0.95958, 0.67171)` |
| `temperature` | `temperature` 0, `tint` 100 | `r = (0.95, 0.75, 0.95)`, `p.xyz ≈ (1.17726, 0.92941, 1.17726)` |
| `contrast` | `amount` 100; 50; −100 | `k ≈ 25.4517`; `2.2862`; `0.039290` |
| `brightness` | `amount` 100; −50 | `p.x` 0.5; −0.25 |
| `saturation` | `amount` −100; 100 | `s` 0; 2 |
| `hue` | `degrees` 90; 180 | `(C, S) = (0, 1)`; `(−1, 0)` within `f64` rounding |

Notes:

- **Exposure** multiplies linear light, as a longer exposure of the sensor would; one stop doubles it. The power is taken on the CPU, so the shader has no `pow` of its own.
- **Temperature** is a simple perceptual white-balance gain, positive values warmer (more red, less blue) and positive tint toward magenta (less green). The gains are normalized so that their luma is 1, which keeps a neutral gray's luminance. Within the ranges every component of `r` is at least 0.65 and `Y(r)` at least 0.76, so the division is safe. It is not a color-temperature-in-kelvin model; a physically based version may be added later as a separate adjustment with its own ID, so existing documents keep their look.
- **Contrast** scales the distance from the pivot 0.5 of the gamma-encoded value. The factor 0.95 bounds `k`: at +100 it is about 25.45 and at −100 its reciprocal, about 0.0393, so −100 leaves a faint image instead of a flat gray and +100 is close to a threshold without an unbounded slope (TR-5). At 0 the angle is π/4 and `k` is 1.
- **Brightness** is an offset of the gamma-encoded value: ±100 moves every channel by half the range.
- **Saturation** mixes each linear channel with the linear luma: −100 is the gray of equal luminance, +100 doubles the distance from it.
- **Hue** uses the hue-rotation matrix of the W3C Filter Effects Module Level 1 (`feColorMatrix` with `type="hueRotate"`, which is also CSS `hue-rotate()`), applied to gamma-encoded values as CSS applies it by default: a positive angle turns red toward yellow and green. Its rows sum to 1, so grays are fixed, and up to the rounding of its constants it keeps the weighted sum `0.213 r + 0.715 g + 0.072 b` of the encoded values. −180 and +180 give the same result. This replaces the "rotation in YIQ space" of the draft, which named no matrix and so was not reproducible (revised before the MVP ships, as the draft's notes allowed; maintainer's standing instruction, 2026-12-16).
- These formulas are **normative** and, with M4.2, frozen: changing a constant, a working space or the range of a parameter changes how saved documents look and therefore requires a new adjustment ID or a format migration. They were judged on the synthetic reference images of section 10, not on photographs ([TD-53](../../tasks/technical-debt.md)); a revision before v0.1 ships is still a change to this table in the same change, and after v0.1 it is a new ID.
- At their defaults the uniforms are the identity of each function (`p.x` 1, gains 1, `k` 1, offset 0, `s` 1, `(C, S) = (1, 0)`) up to rounding, but an instance at its defaults never runs: the identity of FR-4 is the skip, not the arithmetic.

## 7. API or engine interfaces

In every command, `ids` are the target nodes, absent for the selection, as in `SetProps`; the targets are the image nodes among them. `at` is an `AdjustmentRef` (section 6). With `Index`, every target must have an instance at that position; with `Id`, targets without an instance of that ID are skipped, except where stated.

| Interface | Kind | Milestone | Description |
| --- | --- | --- | --- |
| `AddAdjustment { ids?, adjustment, index?, params?, enabled? }` | Command | M4.1 | Inserts a new instance of the registered `adjustment` into each target's stack at `index` (clamped to the stack's length; absent: the end, and from M4.2 the canonical position of FR-21), with `params` (parameter name → `ParamValue`; absent parameters stay unset and take their defaults) and `enabled` (default true). Undoable |
| `RemoveAdjustment { ids?, at }` | Command | M4.1 | Removes the addressed instance from each target; also removes instances of unknown IDs. Undoable |
| `ReorderAdjustment { ids?, from, to }` | Command | M4.1 | Moves the instance at `from` to position `to` (clamped) in each target. Undoable |
| `SetAdjustmentParams { ids?, at, params, interaction? }` | Command | M4.1 | Sets the given parameters of the addressed instance and keeps its others. With `Id`, a target without an instance of that ID gets a new enabled instance appended (from M4.2: inserted at the canonical position of FR-21), holding these parameters. Values are rounded to the parameter's precision. With `interaction`, replaces that client interaction's preview instead of recording a step (FR-13). Undoable |
| `SetAdjustmentEnabled { ids?, at, enabled }` | Command | M4.1 | Undoable |
| `ResetAdjustments { ids?, adjustment? }` | Command | M4.1 | Removes every instance of `adjustment` from each target, or with `adjustment` absent every instance of a known ID. Instances of unknown IDs are kept: they change no pixel, and they are another version's data (removed only by `RemoveAdjustment`). Undoable |
| `SetComparePreview { ids?, showOriginal }` | Command (editor state) | M4.2 | Hold to compare (FR-22). With `showOriginal: true`, the image nodes among the targets (`ids`, absent: the selection) become the nodes drawn without their chains, replacing any earlier set; with `false`, no node is, and `ids` is ignored. Records nothing: no transaction, no history step, no dirty state. Allowed in a read-only session and while an interaction is open. Fails with `session.no_document`, with `session.nothing_selected` when `ids` is absent and nothing is selected, with the op error of a missing node, and with `adjust.not_applicable` when no target is an image; `false` fails only without a document |
| `ListAdjustments` | Query | M4.1 | `Adjustments { adjustments: Vec<AdjustmentInfo> }`: the registered definitions in registration order. Allowed without a document |
| `SelectionState.schemas`, `common`, `mixed` | View model | M4.1 | Include the adjustment sets for selections of image nodes (FR-17) |
| `SelectionState.unknownAdjustments` | View model | M4.2 | FR-26; sent with the `Selection` view model whenever it differs |
| `SelectionState.notes` | View model (existing) | M4.2 | Carries `adjust.off` for the parameters of an adjustment whose first instance is disabled in a selected image (FR-23) |
| `LayerRow.adjusted` | View model | M4.2 | FR-27, TR-17 |
| `ParamUnit::Stops` (`stops`) | Protocol value | M4.2 | The unit of the exposure's parameter |
| `RenderRequest.unadjusted`, `Session::compare_preview()` | Rust API | M4.2 | Section 5, "Compare preview" |
| `adjust::basic` (six definitions), `AdjustmentUnit::Stops` | Rust API (`chromavel-render`) | M4.2 | Section 6; registered by `adjust::builtin()` |
| `GetParamSchemas` | Query (existing) | M4.1 | Includes the adjustment sets, with `default` and `group` |
| `SetParam { ids?, param, value, interaction? }` | Command (existing) | M4.1 | Works on the parameters of the adjustment sets (section 5, "Panel"); from M4.2 it places a new instance by FR-21 and enables a disabled one (FR-23) |
| `DocumentInfo.unknownAdjustments` | View model | M4.1 | FR-11; sent again when a transaction changes a stack or inserts or removes nodes and the list differs |
| `LoadReport.unknownAdjustments`, `clamped` | Command result, notice | M4.1 | Section 5, "Loading" |
| `ImagePatch { adjustments }` | Op payload | M4.1 | Whole-stack replacement in the op; resolvers compute it |
| `Session::register_adjustment(def)`, `Session::adjustments()` | Engine API | M4.1 | Registers a definition and its parameter set; the session's registry |
| `AdjustmentDef`, `AdjustmentRegistry`, `adjust::builtin()`, `effective`, `assemble` | Rust API (`chromavel-render`) | M4.1 | Section 6 |
| `chromavel-cli` feature `test-hooks` | Build | M4.1 | FR-16; `just test-golden` runs the golden tests with it |

History labels (the undo step's name), each with a catalog message: `command.add_adjustment` ("Add adjustment"), `command.remove_adjustment` ("Remove adjustment"), `command.reorder_adjustment` ("Reorder adjustments"), `command.set_adjustment` ("Change adjustment"; also the label of `SetParam` on an adjustment's parameter), `command.toggle_adjustment` ("Turn adjustment on or off"), `command.reset_adjustments` ("Reset adjustments").

Error codes introduced:

| Code | Severity | When |
| --- | --- | --- |
| `adjust.unknown` | Error | Adding an adjustment whose ID is not registered; setting parameters of an instance whose ID is not registered |
| `adjust.invalid_params` | Error | A parameter the definition does not declare, a value that is not a number, is not finite or is out of range (values are clamped on load, rejected on command); params: `param` |
| `adjust.not_applicable` | Error | No target node is an image |
| `adjust.not_found` | Error | `at` or `from` addresses no instance: an index beyond a target's stack, or (for `RemoveAdjustment` and `SetAdjustmentEnabled`) an ID no target has |
| `adjust.stack_full` | Warning | The command would give a target more than 64 instances |
| `adjust.duplicate` | Error | `Session::register_adjustment` of an ID already registered, or a definition the registry refuses (the cause is the debug detail); never sent over the bridge |
| `adjust.shader_failed` | Error (notice) | FR-18; once per session |

Existing codes used: `session.no_document`, `session.read_only`, `session.nothing_selected`, the op errors of SPEC-ENG-002 (a missing node), `param.unknown`, `param.invalid` and `param.not_applicable` for `SetParam`. Catalog messages under `error.<code>`: "This adjustment is not available in this version.", "That value is not allowed for this adjustment.", "Adjustments apply to images only.", "That adjustment is no longer on the image.", "This image has the most adjustments an image can have.", "An adjustment with that name is already registered." and "An adjustment could not be applied on this device and is not shown."

M4.2 adds no error code and no history label: the resets, the removal of an unknown adjustment and the slider edits use the commands and labels above. It adds the note code `adjust.off`, with the catalog message "This adjustment is turned off. Changing a value turns it on."

A whole command fails without changing anything when one target fails.

## 8. UI requirements

M4.1 adds no interface of its own. With a definition registered (the test adjustment in the test-hooks build), the properties panel shows, for a selection of image nodes, one section per registered adjustment as SPEC-EDT-006 section 8 draws every section: the heading, and per parameter a labeled number field with its slider, mixed values across several images, typing, stepping and scrubbing as one undo step, and the accessibility of those controls. The load notice of SPEC-EDT-009 counts unknown adjustments as content from a newer version (`editor.report.unknown`).

M4.2 builds the rest of this section. Everything below is drawn by the generic panel from the schemas and the `Selection` view model (TR-16); the names are catalog messages, given here in English with their IDs. Colors, sizes and spacing follow `apps/web/DESIGN.md`; every pointer target is at least 24 CSS px.

### The Adjust section

- **Location.** In the properties panel, after the built-in sections, when every selected node is an image (SPEC-EDT-006 FR-7). The six sets share the group `basic`, so they are one section with the heading "Adjust" (`properties.group.basic`). In a test-hooks build the test adjustment has no group and stays a section of its own after it.
- **Heading row.** The heading, then two actions: "Hold to compare" (`properties.adjust.compare`) and "Reset all" (`properties.adjust.resetAll`).
- **Sets.** Inside the section, each set is a group of controls (`role="group"`) named by its message: "Exposure", "Temperature and tint", "Contrast", "Brightness", "Saturation", "Hue" (`properties.section.chromavel.adjust.<suffix>`). A set with one parameter shows no heading of its own, since its one row carries the same name; a set with several parameters ("Temperature and tint") shows its name as a subheading above its rows. Sets appear in registration order, which is the canonical order.
- **Rows.** One row per parameter, across the panel's width: the label, the indicator, the number field, the slider, and at the end of a set's first row its reset button. Labels (`properties.param.chromavel.adjust.<suffix>.<parameter>`): "Exposure", "Temperature", "Tint", "Contrast", "Brightness", "Saturation", "Hue". The number field is the field of SPEC-EDT-006 (typing with expressions, stepping, scrubbing on the label); it shows "°" for degrees and no unit sign for stops and plain numbers.

```text
Adjust                          [Hold to compare] [Reset all]
Exposure     •  [  0.40 ]  ─────────●──────────        [↺]
Temperature and tint
Temperature     [     0 ]  ─────────●──────────        [↺]
Tint            [     0 ]  ─────────●──────────
Contrast        [     0 ]  ─────────●──────────        [↺]
Brightness      [     0 ]  ─────────●──────────        [↺]
Saturation   •  [   −20 ]  ───────●────────────        [↺]
Hue             [     0 ]  ─────────●──────────        [↺]
Unavailable adjustments
vendor.filter.glow                                      [×]
```

### Sliders

These are behaviors of the base slider (`packages/ui`) and of the panel's number control, for every parameter with a slider; the opacity slider of SPEC-EDT-006 gains them too.

- **Pointer.** A drag on the thumb or the track is one interaction: it previews at most once per animation frame and commits on release, one undo step (SPEC-EDT-006 FR-19). `Escape` during the drag, or a cancelled pointer, cancels the interaction and restores the value on the canvas, in the field and on the slider; the rest of that press changes nothing. This closes [KL-49](../../tasks/known-limitations.md#lifted).
- **Keyboard.** `ArrowRight` and `ArrowUp` add one step, `ArrowLeft` and `ArrowDown` subtract one. With `Shift`, and with `Page Up` and `Page Down`, the step is the slider's larger step: a tenth of the range, rounded to a multiple of the step and at least one step (20 for the −100 … +100 parameters, 1 stop for exposure, 36° for hue). `End` goes to the maximum. `Home` goes to the parameter's default when its schema has one, and to the minimum otherwise. A run of key steps is one interaction and one undo step, by the rule of SPEC-EDT-006 FR-18: it commits when 500 ms pass without a step or when focus leaves the slider, and `Escape` before that cancels the run and restores the value.
- **Default.** A double-click on the thumb, or `Home`, sets the default as one `SetParam` and one undo step, after committing an open run; nothing is sent when the value already is the default. A press and release on the thumb without movement changes nothing, so the double-click leaves exactly one step.
- **Mixed values.** The field shows "Mixed" (SPEC-EDT-006 FR-22); the thumb stands at the default when the schema has one, and at the minimum otherwise; the first change applies to every selected image.
- **Value text.** The slider's accessible name is the parameter's name and its `aria-valuetext` a catalog message chosen by the unit and the sign, with the number formatted for the locale at the parameter's precision. For a parameter whose range includes negative values, the sign is a word; otherwise the number is given without one:

| Unit | Positive | Negative | Zero or unsigned |
| --- | --- | --- | --- |
| `none` | "plus 20" | "minus 20" | "0", "20" |
| `stops` | "plus 0.4 stops", "plus 1 stop" | "minus 0.4 stops" | "0 stops" |
| `degrees` | "plus 15 degrees", "plus 1 degree" | "minus 15 degrees" | "0 degrees" |
| `percent` | "plus 20 percent" | "minus 20 percent" | "0 percent", "50 percent" |
| `length` | "plus 20" | "minus 20" | "0", "20" |

The messages are `properties.valueText.<unit>.plus`, `.minus` and `.plain`, with ICU plurals where the unit is a word. A screen reader therefore reads "Exposure, plus 0.4 stops". A mixed value reads "Mixed" (`properties.mixed`).

### Indicators and resets

- **Changed indicator.** A dot beside the label of every parameter whose value differs from its schema's `default` or is mixed. It is a mark that is present or absent, not a color alone, and the field and the slider of that parameter carry the description "Changed from default" (`properties.adjust.changed`) while it shows.
- **Reset one adjustment.** An icon button named "Reset Exposure", "Reset Temperature and tint" and so on (`properties.adjust.reset` with the set's name), with the same text as its tooltip. It sends `ResetAdjustments` with the set's ID for the selection: one undo step, "Reset adjustments". It is available when a parameter of the set shows the indicator.
- **Reset all.** A button "Reset all" in the heading row: `ResetAdjustments` without an ID for the selection, one undo step. It removes every instance of a known ID, so in a test-hooks build the test adjustment's too. It is available when any parameter with a `default` in the panel shows the indicator.
- **Unavailable resets stay focusable.** An unavailable reset has `aria-disabled="true"`, does nothing and keeps its place in the focus order, so that a reset which makes its own button unavailable does not lose the focus.
- **Announcements.** After a reset: "Exposure reset" (`announce.adjust.reset` with the set's name) or "All adjustments reset" (`announce.adjust.resetAll`), through the editor's live region.

### Hold to compare

- **Button.** A toggle-style button "Hold to compare" in the heading row, with the tooltip "Hold to compare (\\)". It is held, not toggled: pointer down sends `SetComparePreview { showOriginal: true }` and pointer up, a cancelled pointer or the loss of pointer capture sends `false`; with focus on it, `Space` or `Enter` down sends `true` (key repeats are ignored) and the key's release, or focus leaving the button, sends `false`. It has `aria-pressed="true"` while held. A long press on a touch screen does not open a context menu on it.
- **Key.** The command `view.showOriginal` ("Show original (hold)", `command.view.showOriginal`) is registered in the command registry with the shortcut `\`, in the editor scope, suspended in text fields, and in no menu, since a menu item cannot be held. It is enabled when the Adjust section is shown. Key down sends `true` (repeats ignored); the release of the key, the window losing focus or the page becoming hidden sends `false`. The key works with focus on the canvas, in the layers panel and on a slider, and the button shows its pressed state while the key is held. The "Keyboard shortcuts" dialog lists it in the View group (SPEC-EDT-008 FR-40).
- **What is compared.** The selected images, all of them, without any adjustment: the canvas shows them as if their stacks were empty (FR-22). The panel's values do not change while held, and the controls stay usable.
- **Announcements.** "Showing original" when it starts and "Showing adjusted image" when it ends (`announce.compare.on`, `announce.compare.off`).
- **Read-only.** Available in a read-only session.
- **Errors.** A rejected `SetComparePreview` raises no toast: the control is only offered where the command applies, and a hold that lost a race with a selection change simply shows nothing.

### Multi-selection, read-only and unknown adjustments

- **Multi-selection.** Controls show the common value or "Mixed"; changing one applies to all selected images, as do the resets and the compare control. A selection that contains a node of another kind shows no Adjust section.
- **Read-only.** Fields, sliders, resets and the removal of unknown adjustments are disabled (SPEC-EDT-006 FR-5); "Hold to compare" stays available.
- **An adjustment that is turned off.** When the first instance of an adjustment is disabled in a selected image, its rows show the note of FR-23 under the control, as the panel draws every entry of `SelectionState.notes` (SPEC-EDT-006 section 8): "This adjustment is turned off. Changing a value turns it on."
- **Unknown adjustments.** When `SelectionState.unknownAdjustments` is not empty, the section ends with a list named "Unavailable adjustments" (`properties.adjust.unknown.list`). Each item shows "Unavailable adjustment" (`properties.adjust.unknown`) and the ID as written in the document, not translated, with an icon button "Remove unavailable adjustment {id}" (`properties.adjust.unknown.remove`). The button sends `RemoveAdjustment` with `at: { id }` for the selection: one undo step, "Remove adjustment", which removes the first instance of that ID from every selected image that has one. An image that held the ID twice keeps the item until the second is removed.

### Layers panel

A row whose `adjusted` is true shows a small adjustments icon after the name, before the lock and visibility buttons. The icon is not a control; the row's accessible description is "Has adjustments" (`layers.adjusted`), which is also the icon's tooltip. It follows the document as drawn: it appears with the first value that changes a pixel, during a scrub too, and disappears when the chain is empty again; holding the compare control does not change it.

### Accessibility

- **Roles and names.** The section is a region named "Adjust"; each set a group named for the adjustment; each number field and slider is named for its parameter (SPEC-EDT-006 section 8), with the value text above; every button has a name from the catalog and a tooltip.
- **Focus order.** The heading's actions, then for each set, row by row: the field, the slider, and after the first row's slider the set's reset button; then the unknown list's buttons. Everything is reachable and operable by keyboard alone: `Tab` between controls, the keys above on a slider, `Enter` or `Space` on buttons.
- **Not by color alone.** The changed indicator, the layer badge and the pressed state of the compare button have a shape or a state exposed to assistive technology.
- **Localization.** Every string is in the message catalog; the pseudo-locale run shows no clipped or untranslated text in the section (the ID of an unknown adjustment is data, not a message).

## 9. Edge cases

| Case | Expected behavior |
| --- | --- |
| All parameters at default | No pass runs; content equals the unadjusted image exactly |
| Every instance disabled, or only unknown instances | The same: no pass, the asset's texture (FR-2) |
| Extreme exposure then negative exposure in sequence | No clipping between them (FR-8); result equals the net effect |
| Fully transparent pixels | Remain fully transparent; color channels do not produce artifacts at edges after re-premultiplication |
| Image with an alpha channel | Alpha unchanged |
| Device without float render targets | Single fused pass; result within tolerance of the float path for the basic set. In M4.1 no path uses a float target |
| Adjustment stack contains an unknown ID between known ones | Known ones run in order around it; unknown preserved |
| A stored parameter is out of range, not a number, or missing | Rendered and shown with its effective value (FR-14); rewritten on `LoadDocument` and counted as clamped |
| A stored parameter the definition does not declare | Kept and ignored |
| The same adjustment twice in a stack | Both run, in order; the panel's section and `AdjustmentRef::Id` address the first |
| The first instance of an ID is disabled | The panel shows its values with the note `adjust.off`; a change made in the panel enables it in the same op (FR-23, from M4.2; in M4.1 it stayed disabled). `SetAdjustmentParams` does not enable it |
| Slider dragged very fast | Preview coalesces to the latest value per frame; one history entry |
| A scrub returns to the default on an image that had no instance | The preview has no op for it; committing records nothing for that image |
| Selection changes during a scrub | The interaction commits first |
| Selection of an image and a shape | No adjustment section (SPEC-EDT-006 FR-7); the commands change the image and skip the shape |
| 24 MP image zoomed out | Processing runs on a small mip; cost is proportional to on-screen pixels |
| Image zoomed in until its level exceeds 4,096 texels | Only the visible region is produced; panning produces the next region, with the old one shown until it is ready (FR-19) |
| Image shown larger than its pixels | Level 0; the compositor magnifies the result as it magnifies the asset |
| Zoom changes while adjusted | The previous level's result is shown until the view settles, then the new level's |
| Same image used by several nodes with different adjustments | Separate cached results sharing one asset texture |
| Cache eviction of an adjusted result | Recomputed on next draw without visible error |
| The asset's texture is evicted or not yet decoded | The placeholder, as for an unadjusted image; the result is produced when the texture arrives |
| Missing asset | Placeholder and icon; the stack is kept and applies once the asset is back |
| A chain fails to compile | The image is drawn unadjusted; `adjust.shader_failed` once (FR-18) |
| Device lost | Pipelines and results are rebuilt with the rest of the GPU state |
| A 65th instance | `adjust.stack_full`; a file or op with more than 64 is rejected |
| `ReorderAdjustment` with `from` equal to the clamped `to` | Nothing changes; no history step |
| Read-only session | Commands are refused with `session.read_only`; the section's controls are disabled (SPEC-EDT-006 FR-5) |
| Document with the test adjustment opened in a production build | Unknown: preserved, not rendered, reported (FR-16) |
| Export while an image has a chain | The export's tiles ask for their regions at the export scale; the output equals the screen within the export tolerance |
| Remote transaction replaces a stack during a scrub | The interaction is cancelled, as for any remote change to a node it previews (SPEC-COL-001) |

M4.2:

| Case | Expected behavior |
| --- | --- |
| Hue changed first, then exposure, through the panel | The stack is `[exposure, hue]`: canonical order, not the order of the changes (FR-21) |
| A stack `[hue, exposure]` made by `AddAdjustment` with indexes or by `ReorderAdjustment` | Kept and rendered in that order; the panel shows exposure before hue and edits each first instance; a new contrast is inserted before the hue, the first instance of the group with a later rank |
| A new basic instance in a stack that also holds an unknown ID or an adjustment of another group | Those instances are not moved and do not count for the position; with none of its group registered later in the stack, the new instance goes to the end |
| Two images adjusted through the panel in different orders, with the same values | Equal stacks; they share one pipeline, and their results are equal |
| Exposure +5 and contrast +100 on a white pixel | The intermediate is far above 1 and is not clamped until the end; the result is white (FR-8) |
| Sixty-four instances of exposure at +5 followed by a saturation or a hue | The intermediate is bounded to ± 10^15 after each instance; the result is a displayable color and no NaN (TR-5) |
| Contrast at −100 | A nearly flat gray around the pivot, with `k ≈ 0.039`: about ten code values of the image remain |
| Contrast at +100 | Nearly a threshold at 0.5 per channel, with `k ≈ 25.45`; finite |
| Saturation at −100 | A gray image of equal linear luminance; at +100 colors may leave the gamut and are clamped at the end |
| Hue at −180 and at +180 | The same result |
| Temperature and tint both at an extreme | Gains stay positive and finite (the smallest unnormalized gain is 0.65) |
| Exposure typed as `0.004` | Rounded to the parameter's precision, 0.00 (SPEC-EDT-006 FR-17): the default, so on an image without an instance nothing is recorded |
| Slider returned to the default by `Home` or a double-click | The instance stays in the stack with the default value and is an identity; when every instance is one, the frame equals the unadjusted one byte for byte. "Reset" removes the instance |
| An instance exists but all its values are the default | No indicator, reset unavailable, no layer badge: nothing is shown as changed, because nothing is |
| `Escape` during a slider drag or a run of key steps | The interaction is cancelled and the old value is back; no undo step |
| `Escape` on a slider with no drag and no run open | Not handled by the slider: the key goes on to whatever handles it next |
| "Reset all" while some images of the selection have no adjustment | Those images are skipped; one undo step for the rest; nothing recorded when no image has an instance of a known ID (the button is then unavailable) |
| "Reset all" on images with unknown adjustments | The unknown instances stay (section 7); they are removed one ID at a time from the list |
| Compare held, then the selection changes | The nodes named at the press stay unadjusted until release; the release clears them all |
| Compare held while a slider is dragged by another pointer, or a value is typed | The command is applied and previewed in the document; the canvas keeps showing the original until release, then shows the new values |
| Compare held, and a compared node is deleted (locally, by undo or remotely) | The node leaves the set; the others stay |
| Compare held, and a document is loaded or a new one made | The set is emptied |
| Compare held, then the window loses focus or the tab is hidden | Released |
| The button is held and `\` is pressed too | One state: the first release of either clears it |
| Export, autosave thumbnail or copy of the selection while compare is held | They show the adjusted image (TR-15) |
| Compare on an image without adjustments | Nothing changes on screen; no error |
| `SetComparePreview` when the selection holds no image | `adjust.not_applicable`; the interface does not offer the control there |
| A keyboard layout on which `\` needs a modifier | The shortcut does not match; the button remains |
| An unknown ID held twice by one image | Listed once; removing it removes the first, and the item stays until the second is removed |
| A selection of two images, one with an unknown adjustment | The ID is listed; removing it changes that image only |
| An image whose only instances are unknown or disabled | No layer badge: its chain is empty |
| A parameter's unit is one the client does not know | Cannot occur: client and engine ship together (TR-14) |

## 10. Testing scenarios

Model tests are in `crates/chromavel-core`; definition, assembly and GPU tests in `crates/chromavel-render/src/adjust/` (GPU tests marked for `just test-golden`, on the software adapter); command, parameter-set and loading tests in `crates/chromavel-engine/src/session/` (GPU ones with the `test-hooks` feature); golden scenes and references in `tests/golden/`; the browser tests run against the test-hooks build in Chromium and Firefox, and in WebKit when CI returns. Tests that need an adjustment use `chromavel.test.invert` or a definition of their own.

M4.2's tests: the definitions' unit, numeric and property tests in `crates/chromavel-render/src/adjust/` (`basic_tests.rs`, and `gpu_tests.rs` for the GPU ones); the engine's in `crates/chromavel-engine/src/session/adjust_tests.rs`, `view_model_tests.rs` and `rendering_tests.rs`, with the shared script `crates/chromavel-engine/tests/script.json`; golden scenes `tests/golden/scenes/adjust-*.json` with their references `tests/golden/adjust-*.png`, run by `crates/chromavel-cli/tests/golden.rs`; component tests (Vitest) in `packages/ui/src/components/Slider.test.tsx`, `apps/web/src/features/properties/PropertiesPanel.test.tsx`, `apps/web/src/features/layers/LayersPanel.test.tsx` and `apps/web/src/commands/`; browser tests in `apps/web/e2e/` as named per scenario. From M4.2 the six are registered in both web builds, so the browser tests of the six run against the production build unless they need the test hooks (captures, timings).

**Reference images** (T-2, T-7, T-10; maintainer's standing instruction, 2026-12-16). The repository holds no photograph, and a third-party one would need its license tracked, so the reference images are synthetic, 128 × 96 px, opaque, 8-bit sRGB, and generated by `crates/chromavel-cli/tests/support/reference_images.rs`. The scenes embed them as PNG bytes in their `ImportImage` steps, as the existing image scenes do, and a test asserts that the embedded bytes decode to the generator's pixels, so the images cannot drift from their definition:

- `chart`: 8 × 6 patches of 16 px. Row 1: red, green, blue, cyan, magenta, yellow, white, black at full value. Row 2: the six colors at value 128, then the grays 64 and 192. Row 3: a gray ramp in eight equal steps from 0 to 255. Row 4: eight skin-like tones, `(255, 224, 196)`, `(241, 194, 125)`, `(224, 172, 105)`, `(198, 134, 66)`, `(141, 85, 36)`, `(92, 56, 37)`, `(240, 200, 180)`, `(60, 40, 30)`. Row 5: the six colors mixed half with white, then `(250, 250, 250)` and `(5, 5, 5)`. Row 6: the six colors mixed three quarters with the gray 128, then `(128, 128, 128)` twice.
- `scene`, the photo-like image: rows 0 – 47 a sky, a vertical gradient from `(70, 130, 220)` to `(230, 235, 245)` with a soft radial highlight; rows 48 – 71 a full hue sweep across the width whose value falls from 1 to 0.5 downward; rows 72 – 95 a horizontal ramp from black to white under a soft elliptical shadow. The generator is its exact definition.

Every T-2 scene is one white artboard of 552 × 216 px at 100% with eight image nodes of 128 × 96 px in two rows (the chart above, the scene below) and four columns, 8 px apart: the parameter at −100%, −50%, +50% and +100% of its range, the adjustment's other parameter at its default.

The column M says which milestone builds the test; "4.1, 4.2" means M4.1 builds the part its description marks and M4.2 the rest.

| ID | Level | M | Scenario | Covers |
| --- | --- | --- | --- | --- |
| T-1 | Unit (render) | 4.1, 4.2 | Schema validation, defaults, `is_identity`. M4.1: the registry refuses each incoherent definition of section 6 and a duplicate ID; `effective` for a missing member, a string, a number below and above the range and an undeclared member; `is_identity` holds for the defaults of every registered definition and fails for another value of `invert`. M4.2 (`basic_tests.rs`): `builtin()` registers exactly the six IDs in the canonical order, each with the group `basic`, the parameters, ranges, defaults, steps, precisions and units of section 6's table and its working space; each is an identity at its defaults and not at one step away from the default in each parameter; `uniforms` gives the values of section 6's table of computed values within 10^−6 relative, the identity uniforms at the defaults, and finite values at every corner of the ranges; `effective` clamps −7 stops to −5 and a hue of 400 to 180 | FR-3, FR-4, FR-14, FR-20 |
| T-2 | Golden | 4.2 | Each adjustment at −100%, −50%, +50%, +100% of range on a reference photo and on a synthetic color chart. Seven scenes, one per parameter, on the two reference images above: `adjust-exposure` (−5, −2.5, 2.5, 5 stops), `adjust-temperature`, `adjust-tint`, `adjust-contrast`, `adjust-brightness`, `adjust-saturation` (−100, −50, 50, 100 each) and `adjust-hue` (−180, −90, 90, 180). Each is rendered by the golden harness on the software adapter and compared with its reference at the harness's tolerance; the references are reviewed once by eye when they are first committed, which is the check of the formulas on reference images that section 6 asks for | FR-20 |
| T-3 | Numeric (GPU) | 4.1, 4.2 | Each formula evaluated on known pixels against values computed independently on the CPU. M4.1: `invert` at 0.25, 0.5 and 1 on opaque, translucent and fully transparent texels, read back and within one code value of the computed premultiplied result; alpha equal. M4.2 (`gpu_tests.rs`): for each of the six, at both ends of each parameter's range and at two values between, a 16 × 16 texture that holds black, white, mid gray, the six primaries and secondaries, two skin tones, translucent texels at alpha 128 and 1 and a fully transparent texel is read back and compared with a reference written in the test in `f64` from section 6's formulas (unpremultiply, convert, apply, convert, clamp, premultiply): every channel within one code value, alpha equal, the transparent texel `(0, 0, 0, 0)`. Two chains as well: exposure +5 then exposure −5 equals the source within one code value (no clamp between them), and all six at non-default values in canonical order against the reference | FR-7, FR-8, FR-20, TR-5 |
| T-4 | Golden (GPU) | 4.1 | Identity: default parameters produce byte-identical output to no adjustments. An image with no stack, with `invert` at its default, with `invert` at 1 but disabled, and with only an unknown instance: four frames equal byte for byte, the content is the asset's texture, `adjustment_passes` is 0 | FR-2, FR-4, FR-11 |
| T-5 | Integration (GPU) | 4.1, 4.2 | Six adjustments compile to one pass (pass counter). M4.1: a stack of six active instances of `invert` and of a test definition in linear space, alternating, is one adjustment pass; the assembled source converts only where the space changes; exchanging two instances that do not commute changes the output; a parameter change adds a production and no pipeline; a second node with the same sequence of IDs reuses the pipeline. M4.2 (`gpu_tests.rs`): an image with all six basic adjustments active in canonical order is one adjustment pass and one pipeline; its assembled source holds exactly four conversions (to linear before exposure, to gamma before contrast, to linear before saturation, to gamma before hue) and none between exposure and temperature or between contrast and brightness; twenty parameter changes across the six add twenty productions and no pipeline | FR-1, FR-5, FR-6, FR-8, TR-12 |
| T-6 | Golden (GPU) | 4.1 | Same adjustments at mip levels 0, 1, 2: downsampled results match within tolerance. An image at 100%, 50% and 25%, sized so that its on-screen texels are exactly levels 0, 1 and 2, with `invert` at 1: over the image's pixels each frame equals the unadjusted frame at that zoom inverted on the CPU, within one code value; golden scenes `image-invert` (100%) and `image-invert-25` | FR-9 |
| T-7 | Golden and integration (engine, GPU) | 4.2 | Order matters where expected; canonical order used by the basic group. Engine (`adjust_tests.rs`): `SetParam` on the six in the order hue, saturation, brightness, contrast, temperature, exposure gives the stack in canonical order, equal to the stack made in canonical order; the same through `SetAdjustmentParams` by ID and through `AddAdjustment` without `index`; `AddAdjustment` with `index` keeps its index; an unknown instance and an instance of a definition without a group are not moved, and a basic instance with no later-ranked one of its group in the stack goes to the end; a scrub that creates an instance has it at the same position in every preview and after the commit. GPU and golden scene `adjust-order`, three images of the `scene` reference: (a) the six set through `SetParam` in reverse order, (b) contrast +50 then exposure +1 by `AddAdjustment` with indexes, (c) exposure +1 then contrast +50; the frame of (a) equals byte for byte that of the same values added in canonical order, and (b) differs from (c) | FR-1, FR-21 |
| T-8 | Integration (core, engine) | 4.1 | Unknown adjustment round trip and rendering. Core: a `document.json` whose image has a known-looking and an unknown instance with nested JSON parameters decodes, and encodes to equal JSON; an op with such a stack round-trips its wire form. Engine: `LoadDocument` reports the unknown ID in the load report and in `DocumentInfo`; the frame equals the one without the unknown instance; known instances around it run in order; `SetAdjustmentParams` on it is `adjust.unknown`; `ResetAdjustments` keeps it and `RemoveAdjustment` removes it; `SerializeDocument` writes it back unchanged | FR-11 |
| T-9 | Integration and shared script (engine) | 4.1 | Scrub produces one history entry; undo restores previous parameters. `BeginInteraction`, twenty `SetAdjustmentParams` with `interaction`, `CommitInteraction`: one history step labeled `command.set_adjustment`; undo restores the stack and redo the last value; `CancelInteraction` restores it without a step; the same through `SetParam`; a frame drawn between two previews shows the preview (GPU). The shared script gains the adjustment commands, run natively, in WebAssembly and in browsers | FR-12, FR-13, TR-10 |
| T-10 | Cross-backend | 4.1, 4.2 | Golden set on WebGPU, WebGL2 and the software adapter; with float targets disabled. M4.1: the scenes `image-invert` and `image-invert-25` through the editor's session in `compositor.spec.ts`, on WebGL2 in Chromium and Firefox (WebGPU with `CHROMAVEL_E2E_GPU=1`), at the cross-backend tolerance. M4.2: the seven `adjust-*` scenes of T-2 and `adjust-order` the same way in `compositor.spec.ts`. No float path exists for a fused chain (TR-3), so the float comparison has nothing to compare before M4.5 | TR-2, TR-3, TR-6 |
| T-11 | Fuzz / property | 4.1, 4.2 | Random parameters within range on random pixels: no invalid values. M4.1: arbitrary JSON parameter maps give finite uniform values within range for every registered definition; arbitrary adjustment commands and `SetParam` values give only the codes of section 7 and no panic; arbitrary stacks in ops and files are accepted or rejected by FR-15 without a panic (the SPEC-ENG-002 property tests and the SPEC-ENG-004 loader fuzz test generate stacks). M4.2 (`basic_tests.rs`, property test, 10,000 cases in release in `just test-rust`): random chains of 1 to 64 instances of the six with random parameters within range, biased to the ends of the ranges, evaluated on random and extreme pixels by a reference of the fused pass written in the test in `f32`, with the bound of TR-5: every intermediate is finite and the result is within 0 – 1; one constructed chain (forty exposures at +5, then a hue at 90) evaluated without the bound gives a value that is not finite, which shows what the bound is for. On the GPU (`gpu_tests.rs`, 64 random chains on a random 16 × 16 texture with every alpha): the alpha read back equals the source's and no color channel exceeds it. The M4.1 parts run over the six by iterating the registry | FR-14, FR-15, TR-5, TR-9 |
| T-12 | Performance | 4.1, 4.2 | Slider-to-preview latency on a 24 MP image. M4.1, natively in release on the software adapter: a 6,000 × 4,000 image fitted into a 1,280 × 800 canvas with six active instances; from a `SetAdjustmentParams` preview to its drawn frame at most 33 ms at the 95th percentile on the development machine, reported where a shared runner cannot hold it. M4.2: the native test repeated with the six basic adjustments, all active, in release in `just test-golden`; and in Chromium (`apps/web/e2e/adjustments-performance.spec.ts`, test-hooks build, which registers the same six and has the frame hooks) a generated 6,000 × 4,000 image as a design fitted into a 1,280 × 800 viewport, all six active, sixty `SetParam` previews of one interaction sent one per frame: from each dispatch to the presented frame that includes it at most 33 ms at the 95th percentile, held on a machine with a GPU (`CHROMAVEL_E2E_GPU=1`) and reported, not held, on the software WebGL2 of a headless run; the drag commits as one history step | TR-1 |
| T-13 | End-to-end | 4.2 | Journey J2 including save, reload and export (`apps/web/e2e/photo-fix.spec.ts`, production build; Chromium and Firefox, WebKit with CI). By pointer: "New design" from an image sizes the artboard to it; with the image selected the panel shows the Adjust section with its six sets in canonical order; dragging the exposure, contrast and temperature sliders changes the canvas during each drag (the layer row shows its badge) and each drag is one undo step; holding "Hold to compare" shows the original and releasing shows the adjusted image again; resetting the contrast alone and undoing the reset; the design autosaves, and after a reload the values in the panel and the stack are as left; "Save to file…" then `chromavel export` of that file, and the editor's PNG export at 1×: equal as SPEC-EXP-001 T-8 compares the two; a JPEG export at quality 90 decodes with the artboard's size; "Reset all", and the PNG export then equals the export of the unadjusted design byte for byte. The same journey by keyboard only: focus reaches the sliders with `Tab`, the arrow keys and `Shift` change them, `\` held compares, `Enter` on the reset buttons resets, `Mod`+`Z` undoes, and the export dialog is driven by keys | US-1 – US-3, FR-21, FR-22, FR-24 |
| T-14 | Accessibility | 4.2 | Slider semantics and keyboard operation (`apps/web/e2e/adjustments-a11y.spec.ts`, production build; axe in Chromium, TD-28). axe finds nothing in the Adjust section, with and without an unknown adjustment, in both themes; every slider has the role `slider`, its parameter's name and the value text of section 8 ("Exposure, plus 0.4 stops", "Hue, minus 15 degrees", "Contrast, 0"); the keys of section 8 on a slider, each with its value and one undo step per run; `Home` returns to the default; `Escape` during a pointer drag and during a run of key steps restores the value with no undo step; the reset buttons keep the focus when they become unavailable and announce the reset; the compare button has `aria-pressed` while held by pointer, by `Space` and through `\`, and both announcements are made; the focus order of section 8; the layer row's description "Has adjustments". The pseudo-locale part, no clipped or untranslated text in the section, the shortcuts dialog's new row and the layer badge, is in `pseudo-locale.spec.ts` | Section 8, FR-25 |
| T-15 | Unit and property (core) | 4.1 | The model: FR-15's limits and ID syntax, each broken alone, are `InvalidValue` on apply and invariant I-12 in `validate`; `ImagePatch { adjustments }` applies, reports `Props(ADJUSTMENTS)` and inverts to the previous stack; the op format snapshot `op-format-v1.json` gains a `SetProps` with a stack, an absent member decodes to no change, and the member with another `kind` is refused; an image without `adjustments` decodes to an empty stack and an empty stack is not written; an unknown member of an instance is a schema error; the version 1 fixture decodes as before; the JSON Schema is regenerated and current | FR-1, FR-15, TR-8 |
| T-16 | Integration (engine) | 4.1 | Commands: each of the six on one image and on several, by index and by ID; every error of section 7 with its code and no change; undo and redo of each; a command that changes nothing records no step; a read-only session refuses them; `ListAdjustments` and `GetParamSchemas` list the registered definitions with ranges, defaults and groups, and nothing in a session without definitions | FR-12, TR-9 |
| T-17 | Integration (GPU; CLI) | 4.1 | Preview equals export: an image with `invert` at 0.6, drawn on screen at 100% and exported through `LocalHost::run_export` at 1×, within the "export versus screen" tolerance; exported at 2× it equals the screen at 200%, and exported at 0.5× (level 1) the screen at 50%; with 64 px tiles it equals the untiled export on the same adapter. The document saved with `SerializeDocument` and loaded again renders the same frame. CLI (`test-hooks`): `chromavel export` of the saved project equals `run_export` byte for byte | FR-9, TR-7, US-3 |
| T-18 | Unit (render) and GPU | 4.1 | Shaders: every registered definition alone, and all in registration order, assemble, validate under the WebGL2 capabilities and translate to GLSL ES 3.00 (beside `quad.wgsl` in `shader_tests`); a definition's function appears once however often it is in the chain. A test definition whose source is invalid: `assemble` returns `AdjustmentError::Shader`; registered past the registry's check, its node is drawn unadjusted, `adjustment_failures` is 1 after any number of frames, the session emits `adjust.shader_failed` once, and nothing panics | TR-4, FR-18 |
| T-19 | Integration (GPU) | 4.1 | Cache: a parameter change produces the node's result again and no other node's; a change to another property of another node produces nothing; two nodes with one asset and different stacks hold two results and one asset texture; an evicted result is produced again; after a recreated device the frame equals the one before; a 8,192 px image at 100% in a 1,024 px canvas produces a region no larger than the canvas plus the grid margin, and a pan inside the same grid cell reuses it | FR-10, FR-19 |
| T-20 | Unit (engine) | 4.1 | Parameter sets: an image selection lists the adjustment sets after the built-in ones, a selection with a shape does not; a node without an instance reads the default; `SetParam` appends an instance, updates the first of two, and with the default on a bare node records nothing; two images with different values are mixed; `SetParam` with a value out of range is `param.invalid`; the `Selection` view model is sent again when a stack changes by undo | FR-17 |
| T-21 | End-to-end (`adjustments.spec.ts`, test-hooks build) | 4.1 | With an image placed and selected, the panel shows a section for `chromavel.test.invert` with one slider and field; typing 1 inverts the canvas (a captured pixel) and one undo restores it; a slider drag changes the canvas during the drag and is one undo step; `Escape` during a drag on the field's label restores the value (the slider has no `Escape` of its own in SPEC-EDT-006: KL-49); two images with different values show "Mixed", and a typed value reaches both; save, reload: the value and the pixels are back; axe finds nothing in the section. In the production build the same selection shows no such section, and opening the saved design reports content from a newer version and shows the image unadjusted. No file of `features/properties` or `packages/ui` differs from before M4.1 (checked in review). From M4.2 the production build registers the six, so its part asserts that no section for `chromavel.test.invert` is shown, and the test-hooks part that the test adjustment's section follows the Adjust section | FR-3, FR-16, FR-17, US-3, US-4 |
| T-22 | Integration and shared script (engine) | 4.2 | The M4.1 tests that assumed an empty production registry are updated: `builtin()` holds the six; `ListAdjustments` and `GetParamSchemas` list six sets in a production build, each with `group: "basic"` and every parameter's `default`, and the exposure's unit `stops`; a production session's `Selection` lists the six sets for an image. Enabling on write (`adjust_tests.rs`): `SetParam` on a parameter of a disabled first instance sets the value and enables it in one op, and undo restores both; `SetAdjustmentParams` leaves it disabled; `SelectionState.notes` has `adjust.off` for that adjustment's parameters and for no other. The shared script gains `SetParam` steps on basic parameters in non-canonical order with the resulting stack, and `SetComparePreview`, with the same results natively, in WebAssembly and in browsers | FR-20, FR-21, FR-23, TR-10, TR-14 |
| T-23 | Integration (engine; GPU) | 4.2 | Compare preview (`adjust_tests.rs`, `rendering_tests.rs`). `SetComparePreview { showOriginal: true }` on a selection of two adjusted images and a shape sets `compare_preview()` to the two images; the next frame equals byte for byte the frame of the same document with empty stacks and runs no adjustment pass; `false` restores the adjusted frame byte for byte and compiles no pipeline. It adds no history step, leaves `DocumentDirty` and `SerializeDocument`'s bytes unchanged, and is accepted in a read-only session and during an open interaction. While it is on, `LocalHost::run_export`, the thumbnail and `render_selection` give the adjusted pixels, and `LayerRow.adjusted` stays true. Deleting one of the nodes, by a command, by undo of its insertion and by `apply_remote`, removes it from the set; `LoadDocument` and `NewDocument` empty it. Errors: no document, nothing selected, a missing node, no image among the targets, each with its code and no change | FR-22, TR-15 |
| T-24 | Unit (engine) | 4.2 | View models (`view_model_tests.rs`, `adjust_tests.rs`). `SelectionState.unknownAdjustments`: empty for images without unknown instances; the distinct unknown IDs of two selected images in ID order; empty when the selection also holds a shape; sent again after `RemoveAdjustment` by ID, and after an undo. `LayerRow.adjusted`: false for an image without a stack, with only identity, disabled or unknown instances, and for every other kind; true with one active instance; it follows an interaction's preview and its cancellation; the layer tree is not sent again for a parameter change between two non-default values (TR-17) | FR-26, FR-27, TR-17 |
| T-25 | Component (ui, web; Vitest) | 4.2 | `Slider.test.tsx`: arrows, `Shift`+arrows, `Page Up`, `Page Down` and `End` with their values for a −100 … +100, a −5 … +5 by 0.01 and a 0 … 100 slider; `Home` goes to the reset value when one is given and to the minimum otherwise; a double-click on the thumb calls the reset callback once and a single press and release calls nothing; `Escape` during a pointer drag calls the cancel callback and later moves of that press change nothing; the value text for every unit and sign of section 8's table, with plurals, and for a mixed value. `AdjustSection.test.tsx` beside `PropertiesPanel.test.tsx`, with schemas made up in the test (two grouped sets, one of them with two parameters, and one ungrouped set), so that the panel is shown to hold no adjustment's name: consecutive grouped sets are one region with the group's heading and one named group per set; the subheading only for the set with two parameters; the indicator and its description for a value that differs from the default and for a mixed one, and none at the default; each reset sends `ResetAdjustments` with its set's ID, "Reset all" without one; unavailable resets are `aria-disabled`, focusable and send nothing; a run of slider key steps is one interaction committed after 500 ms, and `Escape` cancels it; `Home` and the double-click send one `SetParam` with the default; the compare button sends `true` on pointer down and on `Space` down once despite key repeat, `false` on release and on blur, and has `aria-pressed` meanwhile; the unknown list with its remove command; the note of a turned-off adjustment; a read-only document disables everything except the compare button. `LayersPanel.test.tsx`: a row with `adjusted` shows the icon and has the description, a row without has neither. `apps/web/src/editor/compare.test.ts` and `commands/shortcut-map.test.ts`: `view.showOriginal` is enabled only for a selection of images, sends `true` once on key down and `false` on key up, on window blur and when the page is hidden; the shortcut map has no conflict with `\`, and the shortcuts dialog lists it in the View group | FR-22, FR-24 – FR-27, TR-16 |
| T-26 | End-to-end (`adjustments.spec.ts`, on the test-hooks build, which registers the six as the production build does and whose hooks the imports and captures need) | 4.2 | With an image placed and selected: changing hue and then exposure in the panel gives the stack `[exposure, hue]`; "Reset" on one adjustment restores its values and the pixels of the other stay; "Reset all" gives the capture of the unadjusted image; holding the compare button and holding `\` show the unadjusted capture and release shows the adjusted one, with no history step; `Escape` during a slider drag restores the capture and adds no step (KL-49 closed); a double-click on a thumb returns the value to its default as one step; two images with different exposure show "Mixed", the indicator, and a slider change reaches both. A design whose image holds `vendor.filter.glow` between two basic adjustments: the list shows "Unavailable adjustment" with the ID, the remove button removes it as one undo step, and the load notice and `DocumentInfo.unknownAdjustments` follow. The layer row shows its badge with the first changed value and loses it after "Reset all". A read-only session shows the values with the controls disabled and the compare button working (in T-25: the web app opens no read-only session) | FR-21 – FR-27, US-2 |

## 11. Acceptance criteria

M4.1 (the phase file's criteria, with how each is verified):

- [x] The original asset is never modified: the asset store's bytes and hash are unchanged after any sequence of adjustment commands, and removing or disabling every adjustment gives byte-identical frames (T-4, T-16).
- [x] An instance at its defaults is an exact identity and runs no pass (T-1, T-4).
- [x] Preview and export of per-pixel adjustments match within tolerance, at 1× and 2×, tiled and untiled, natively and through `chromavel export` (T-6, T-17).
- [x] Six active instances execute as one pass, and a parameter change compiles nothing (T-5).
- [x] Scrubbing a parameter previews continuously and creates one undo step (T-9, T-21).
- [x] Adding an adjustment requires implementing one definition and registering it, with no changes to the pipeline or UI code: demonstrated by the `invert` test adjustment, which appears in the panel of the test-hooks build (T-21).
- [x] A document with an unknown adjustment loads, renders without it, and saves it back unchanged (T-8, T-21).
- [x] Adjustments persist through save and reload (T-17, T-21).
- [x] The same scenes render within the cross-backend tolerance on WebGL2 in Chromium and Firefox (T-10).
- [x] The parameter-to-frame time of T-12 is within 33 ms natively at fit zoom.
- [x] A production build registers no adjustment and shows no adjustment section (T-16, T-21).
- [x] ADR-014 is accepted or replaced, on the evidence of the criteria above.

M4.2:

- [x] Every build registers the six basic adjustments, with the parameters, ranges, defaults, steps, precisions and units of section 6 (T-1, T-22).
- [x] Each basic adjustment at default is an exact identity: an image with all six at their defaults is byte-identical to the image without a stack and runs no pass (T-1, T-4 over the registry).
- [x] Each formula gives the values computed from section 6 within one code value, alpha unchanged, and the seven reference scenes match their references (T-2, T-3).
- [x] No parameter values within range, in a stack of any length, produce an invalid pixel (T-11).
- [x] Preview and export match within tolerance for all six: on screen, through the export task and through `chromavel export` (T-13, with T-17 over the six).
- [x] Six active adjustments execute as one pass, and a parameter change compiles nothing (T-5).
- [x] The six scenes render within the cross-backend tolerance on WebGL2 in Chromium and Firefox (T-10).
- [x] Slider scrubbing meets the latency target on a 24 MP image with all six active, natively and in Chromium, and creates one undo step (T-12, T-26).
- [x] The stack of an image adjusted through the panel is in canonical order whatever the order of the changes, and an explicit order is kept and rendered (T-7).
- [x] Each adjustment can be reset alone and all together, each as one undo step, and after "Reset all" the image is byte-identical to the original (T-13, T-26).
- [x] Holding the compare control shows the unadjusted image and changes neither the document, the history nor an export (T-23, T-26).
- [x] Adjustments persist through save and reload and render identically in the CLI (T-13).
- [x] All controls are keyboard-operable with announced values; a slider's value text names its unit; `Escape` cancels a slider drag, and KL-49 is lifted (T-14, T-25).
- [x] Unknown adjustments of the selected images are listed and can be removed; an adjusted image's layer row is marked (T-24, T-26).
- [x] The panel and the base components contain no code for a particular adjustment (TR-16; T-25's made-up schemas, and review).
- [x] Journey J2 passes by pointer and by keyboard alone (T-13).

The phase file's four M4.2 criteria are covered by the second, eighth, twelfth and thirteenth of these.

## 12. Dependencies

| Kind | Item |
| --- | --- |
| Requires | SPEC-AST-001 (image producer, mip textures), SPEC-RND-001, SPEC-VEC-001 (settling, visible regions), SPEC-EDT-006 (parameter sets, for step 9 and M4.2), SPEC-EXP-001 (the export task, for T-17 and T-13), SPEC-EDT-005 (the layer rows, for FR-27), SPEC-EDT-008 (the shortcut map and its reference dialog, for the compare key), SPEC-EDT-009 (stored projects and files, for T-13) |
| Requires (decisions) | ADR-014 confirmation (at the end of M4.1), OQ-06 outcome (decided in M1.4; not exercised before M4.5), ADR-027 |
| Third-party libraries | None new (`wgpu`, `naga`); `naga`, which `wgpu` links, becomes a direct dependency of `chromavel-render` for the runtime validation of TR-4 |
| Amends | SPEC-ENG-001 (the stack, invariant I-12), SPEC-ENG-002 (the patch member, the snapshot), SPEC-ENG-004 (the member's encoding rules, the schema), SPEC-ENG-003 (commands, query, view-model and report members), SPEC-AST-001 and SPEC-RND-001 (the image producer, `RenderRequest`, `RenderStats`), SPEC-EDT-006 (`group`, `default`): each by the task that builds the change. M4.2: SPEC-ENG-003 (`SetComparePreview`, `ParamUnit` `stops`, `SelectionState.unknownAdjustments`, `LayerRow.adjusted`, the shared script's steps), SPEC-RND-001 and SPEC-AST-001 (`RenderRequest.unadjusted`, the image producer), SPEC-EDT-005 (the row's `adjusted` and its badge), SPEC-EDT-006 (grouped sections, the reset and compare actions, the changed indicator, notes on adjustment parameters, and the slider's default, larger step, key runs, `Escape` and value text, which also amends its FR-19), SPEC-EDT-010 (the base slider of FR-32), SPEC-EDT-008 (`view.showOriginal` and `\` in the shortcut map): again each by the task that builds the change |
| Enables | M4.2, M4.3 – M4.8, M5.7 effects (shared pass infrastructure), SVG and PDF export of adjusted images |

## 13. Implementation checklist

M4.1 (tasks in the [backlog](../../tasks/backlog.md); T-0244 approved this specification):

- [x] 1. `AdjustmentInstance` in the model with serialization and validation; `ImagePatch` support; the file and op encodings, the snapshot and the JSON Schema (T-15, core part of T-8 and T-11). T-0245.
- [x] 2. `AdjustmentDef` and `AdjustmentRegistry` in `chromavel-render` with effective values (T-1; T-0246); the session's registry, `ListAdjustments` and the `ParamSchema` extensions `group` and `default` (T-0248).
- [x] 3. Shader assembly: template, uniform packing, working-space conversions, validation at build time and at runtime (T-18's unit part, T-11's uniform part). T-0246.
- [x] 4. Pipeline execution in the image producer; the pipeline cache; result caching and invalidation (T-3, T-19, T-18's GPU part). T-0247.
- [x] 5. `invert` test adjustment behind `test-hooks` (T-0246); identity skipping; pass counter (T-4, T-5). T-0247.
- [x] 6. Commands and resolvers; scrubbing through interactions (T-9, T-16, T-11's command part). T-0248.
- [x] 7. Unknown-ID handling: `DocumentInfo`, the load report, effective values on load (T-8). T-0248.
- [x] 8. Export-resolution execution, regions and the tiling hook (T-6, T-17, T-12). T-0247; the CLI part of T-17 with T-0249.
- [x] 9. Schema-driven panel section (generic): the parameter sets (T-20; T-0248), then the browser tests, the golden scenes in browsers and the closing of M4.1 (T-21, T-10). T-0249.

M4.2 (T-0250 approved this part; T-0083 is split into T-0251 – T-0254):

- [x] 10. Exposure and brightness with numeric and golden tests: `adjust::basic` with `builtin()`, `AdjustmentUnit::Stops` and `ParamUnit::Stops`, the bound of TR-5 in the template, the reference images and their generator (T-1, T-3 and T-2 for these two). T-0251.
- [x] 11. Contrast and saturation (T-1, T-3, T-2 for these two). T-0251.
- [x] 12. Temperature and tint; hue (T-1, T-3, T-2); the six together (T-5, T-11's formula part, T-12 natively); the catalog messages of the six sets and their parameters and the panel's unit table, so that the generic panel of M4.1 shows them; the M4.1 tests updated for a registry of six (T-22's first part). T-0251.
- [x] 13. Basic group ordering; reset and compare controls. Engine (T-0252): the canonical insertion (FR-21), enabling on write with its note (FR-23), `SetComparePreview` with `RenderRequest.unadjusted` (FR-22), `SelectionState.unknownAdjustments` (FR-26), `LayerRow.adjusted` (FR-27), the generated types and the shared script (T-7, T-22 – T-24). Interface (T-0253): the grouped section, the resets, the compare button and `view.showOriginal`, the indicators, the slider's default, larger step, key runs, `Escape` and value text, the unknown list, the note and the layer badge, with their messages (T-25, T-26); KL-49 lifted.
- [x] 14. Cross-backend, fuzz, performance and accessibility tests (T-10 – T-12, T-14): the `adjust-*` scenes in `compositor.spec.ts`, T-12 in Chromium, T-14. T-0254; T-11's formula part and T-12's native part come with step 12.
- [x] 15. End-to-end J2 (T-13); the acceptance criteria verified; update statuses: M4.2 and v0.1's milestones, the feature inventory, this specification `Implemented`. T-0254.

## Open questions

| # | Question | Needed by | Resolution |
| --- | --- | --- | --- |
| 1 | Are the temperature gains above pleasing across typical photos, or should the coefficients be tuned? | M4.2 step 12 | Resolved 2026-12-20: the coefficients are kept as written and frozen, with the gains normalized to a luma of 1 (section 6). They are judged on the synthetic reference images of T-2, since the repository has no photographs (TD-53); a model in kelvin would be a new adjustment ID. Maintainer's standing instruction, 2026-12-16 |
| 2 | Should brightness be a midtone-preserving curve instead of an offset? | M4.2 | Resolved 2026-12-20: the offset in gamma space is kept; curves that keep black and white come with the tone tools of M4.8. Maintainer's standing instruction, 2026-12-16 |
| 3 | Gamma-space contrast pivot at 0.5 versus a perceptual mid-gray | M4.2 | Resolved 2026-12-20: the pivot stays 0.5 of the gamma-encoded value, which is close to a perceptual middle and keeps the formula one multiplication; the slope is bounded by the factor 0.95 in its angle (section 6). A pivot chosen from the image belongs to the tone tools of M4.8. Maintainer's standing instruction, 2026-12-16 |
| 4 | Does the fused pass need to dither its 8-bit output against banding when a chain stretches tones (strong exposure or contrast on smooth gradients)? | M4.2 step 14 | Resolved 2026-12-20: no dither (section 5, "Precision"). With 8-bit sources the visible steps are the source's own, which a dither of the output cannot restore, and a dither would end the byte-exact goldens and the equality of screen and export. To be decided again when sources of more than 8 bits per channel are decoded at their depth (M7.7 reduces 16-bit input to the working depth) or float intermediates arrive (M4.5), with a pattern that is the same on screen and in export; ADR-009 records it. Maintainer's standing instruction, 2026-12-16 |
| 5 | Where do the registry and the definitions live, given that the renderer needs them and may not depend on the engine? | M4.1 | Resolved: in `chromavel-render`, owned by the session and lent per frame (ADR-027). Maintainer's standing instruction, 2026-12-16 |
| 6 | How are parameters stored so that unknown adjustments survive and results stay deterministic? | M4.1 | Resolved: JSON values by name in an ordered map; the pipeline uses effective values only (FR-14). Maintainer's standing instruction, 2026-12-16 |
| 7 | Is the test adjustment part of production builds? | M4.1 | Resolved: no; only behind `test-hooks` (FR-16), so that no saved document depends on it. Maintainer's standing instruction, 2026-12-16 |
| 8 | Do float intermediates and tiled execution belong to M4.1? | M4.1 | Resolved: no. A fused chain has no intermediate (TR-3), and no asset exceeds the texture limit in the MVP (TR-7, TD-50); both arrive with M4.5. Maintainer's standing instruction, 2026-12-16 |
| 9 | Should stack edits be finer-grained ops than a whole-stack replacement? | M9.1 | Open: whole-stack replacement in the MVP (TD-51) |
| 10 | Should an adjusted result have mip levels, or be produced at the bucket's exact resolution, to match the trilinear sampling of unadjusted images? | M4.2 step 14 | Resolved 2026-12-20: one level and bilinear sampling are kept; the level covers the bucket, so a result is minified by at most 2.83 times. TD-52 stays open with its trigger, aliasing or shimmer seen on adjusted images at fractional zooms. Maintainer's standing instruction, 2026-12-16 |
| 11 | Which matrix is the hue rotation? | M4.2 step 12 | Resolved 2026-12-20: the hue-rotation matrix of the W3C Filter Effects Module Level 1, on gamma-encoded values, written out in section 6 with its cosine and sine computed on the CPU. It replaces the draft's unnamed rotation in YIQ space. Maintainer's standing instruction, 2026-12-16 |
| 12 | How is the canonical order kept: by sorting stacks, or by where new instances go? | M4.2 step 13 | Resolved 2026-12-20: by the insertion position of instances that a write creates (FR-21). Nothing sorts a stack, so an explicit order survives and the stack order stays the rendering order. Maintainer's standing instruction, 2026-12-16 |
| 13 | What does the compare control compare, and where does its state live? | M4.2 step 13 | Resolved 2026-12-20: the selected images without any adjustment; a set of node IDs in the session, set by `SetComparePreview { ids?, showOriginal }` and passed to screen frames only (FR-22, TR-15). Maintainer's standing instruction, 2026-12-16 |
| 14 | How does a disabled instance become enabled, with no control for it in M4.2? | M4.2 step 13 | Resolved 2026-12-20: a change made through the panel enables it, and the panel notes that it is off (FR-23); a per-adjustment switch can come with adjustment layers (M4.7). Maintainer's standing instruction, 2026-12-16 |
| 15 | What are the reference images, without a photograph in the repository? | M4.2 step 10 | Resolved 2026-12-20: two synthetic images generated by the test harness, a chart and a photo-like scene (section 10); that the formulas were not judged on photographs is TD-53. Maintainer's standing instruction, 2026-12-16 |
| 16 | By how much does a slider move with `Shift` and the page keys? | M4.2 step 13 | Resolved 2026-12-20: by a tenth of the range, the larger step the base slider already has for `Page Up` and `Page Down` (SPEC-EDT-010 FR-32), for `Shift` with the arrows as well; ten steps would be 0.1 stop on a range of ten. The number field keeps its ten steps (SPEC-EDT-006 FR-18). Maintainer's standing instruction, 2026-12-16 |

## Change log

| Date | Change |
| --- | --- |
| 2026-12-15 | Created |
| 2026-12-20 | Completed for M4.1 and approved for that part under the maintainer's standing instruction of 2026-12-16 (T-0244): the stack as `ImageData.adjustments` with JSON parameters, structure limits in the core (FR-15) and whole-stack replacement in `ImagePatch` (TD-51); definitions and the registry in `chromavel-render`, owned by the session (ADR-027); effective values (FR-14); the fused pass, its uniform block and fixed function signature; level selection from the scale bucket, regions above 4,096 texels (FR-19) and bilinear sampling of results (TD-52); 8-bit results without dithering, float intermediates and tiling deferred to M4.5 (TR-3, TR-7, TD-50); `chromavel.test.invert` only behind `test-hooks` (FR-16); commands addressed by index or ID, with `adjust.not_found`, `adjust.stack_full`, `adjust.duplicate` and `adjust.shader_failed` added; `ListAdjustments`, `DocumentInfo.unknownAdjustments` and the load report; one parameter set per definition for the panel (FR-17); requirements FR-14 – FR-19 and TR-8 – TR-13, tests T-15 – T-21, the acceptance criteria split by milestone, open questions 4 – 10; `SetComparePreview` and section 8's controls marked M4.2; checklist mapped to T-0245 – T-0249 |
| 2026-12-20 | T-0247: steps 4 and 5 done, and step 8 natively (its CLI part follows with T-0249): the chain runs in the image producer as one pass from the level that covers the scale bucket, by visible region above 4,096 texels; T-3 – T-6, T-12 (natively in release on Lavapipe, p95 5.1 ms), T-17 without its CLI part, T-18's GPU part and T-19 in `just test-golden`; the golden scenes `image-invert` and `image-invert-25` need the CLI's `test-hooks` feature. The `adjust.shader_failed` notice is emitted by the session with the other codes in T-0248. Maintainer's standing instruction, 2026-12-16 |
| 2026-12-20 | T-0248: steps 2, 6 and 7 done, and the parameter sets of step 9: the six commands with their resolvers in `session::adjust`, scrubbing by `SetAdjustmentParams` with `interaction`, `ListAdjustments`, one `ParamSet` per definition with `group` and `default` in the schema, `DocumentInfo.unknownAdjustments` and `LoadReport.unknownAdjustments`, effective values written on `LoadDocument` and counted in `clamped`, and the `adjust.shader_failed` notice once per session. T-8, T-9 (with a frame between previews), T-11's command part (64 cases), T-16, T-18's notice and T-20 in the session tests; the codes a production build reaches in the shared script. Maintainer's standing instruction, 2026-12-16 |
| 2026-12-20 | T-0249: steps 8 and 9 done and the M4.1 part implemented, every M4.1 acceptance criterion verified: T-17's CLI part (`chromavel export` of the saved project equals `run_export` byte for byte), T-21 in `adjustments.spec.ts` on both builds in Chromium and Firefox (axe in Chromium, TD-28), and T-10's scenes `image-invert` and `image-invert-25` in `compositor.spec.ts` (0 of 65,536 pixels differ on WebGL2 in Chromium and Firefox); the asset store's bytes unchanged after any sequence of commands added to T-16. Adjustment parameters are `wide` in their schema, since a slider beside its field has no room for its track otherwise, and the test adjustment has the catalog messages "Invert" and "Amount", as SPEC-EDT-006 TR-11 requires of every set. T-21's `Escape` is checked on the label drag: the panel's slider has none (KL-49). ADR-014 accepted; ADR-009's M4.1 scope confirmed. Maintainer's standing instruction, 2026-12-16 |
| 2026-12-20 | Completed for M4.2 and approved for that part under the maintainer's standing instruction of 2026-12-16 (T-0250). The six definitions in `adjust::basic`, registered by `builtin()` in canonical order with the group `basic`, with step, precision and unit for every parameter and the new unit `stops`; the formulas made exact and frozen: uniforms computed in `f64` (the power of two, the normalized gains, the tangent, the cosine and sine), contrast bounded by `k = tan((1 + 0.95 × amount/100) × π/4)`, the hue as the hue-rotation matrix of the W3C Filter Effects Module in gamma space instead of an unnamed rotation in YIQ space; intermediates bounded to ± 10^15 after each instance (TR-5). The canonical order as an insertion rule (FR-21); `SetComparePreview { ids?, showOriginal }` with `RenderRequest.unadjusted` in place of the placeholder (FR-22, TR-15); enabling on write (FR-23), resets (FR-24), the slider and indicator behaviors (FR-25), `SelectionState.unknownAdjustments` (FR-26), `LayerRow.adjusted` (FR-27); TR-14 – TR-17; section 8 in full, with `Escape` on sliders (KL-49 to be lifted) and the larger step of a tenth of the range; the M4.2 edge cases; synthetic reference images (TD-53); the M4.2 parts of T-1 – T-3, T-5, T-7, T-10 – T-14 and the new T-22 – T-26; sixteen acceptance criteria; open questions 1 – 4 and 10 resolved (no dither, one level, the pivot, the offset and the gains kept) and 11 – 16 added and resolved; steps 10 – 15 mapped to T-0251 – T-0254 |
| 2026-12-20 | T-0251: steps 10 – 12 done. The six definitions in `adjust::basic`, registered by `builtin()` in canonical order with the group `basic`; `AdjustmentUnit::Stops` and `ParamUnit::Stops`; the bound of TR-5 inserted by the assembly after every instance; the catalog messages of the six sets and parameters; the reference images and the seven `adjust-*` golden scenes, reviewed by eye. T-1 and T-11 (10,000 cases in release in `just test-rust`) in `basic_tests.rs`; T-3, T-5, T-11's GPU part and T-12 natively (p95 4.1 ms on Lavapipe in release) in `gpu_tests.rs`; T-2 in `crates/chromavel-cli/tests/golden.rs`, with a test that the scenes are the generator's output; T-22's first part and T-21's production part updated for a registry of six. Maintainer's standing instruction, 2026-12-16 |
| 2026-12-20 | T-0252: step 13's engine part done. One function, `session::adjust::insertion`, places every new instance by FR-21, with `AdjustmentRegistry::rank`; the parameter set's write enables a disabled first instance and its `note` gives `adjust.off` (FR-23), for which `ParamContext` gained the registry; `SetComparePreview` keeps the session's set, passed as `RenderRequest.unadjusted` to the screen frame and to screen captures of the test-hooks build only, and `Renderer::invalidate_nodes` drops the content of nodes entering or leaving it; `SelectionState.unknownAdjustments` (wire name `unknownAdjustments`, as the rest of `SelectionState` is not renamed) and `LayerRow.adjusted`, computed by `chromavel_render::adjust::active`, the function the image producer's chain uses. T-7 (engine and the golden scene `adjust-order`, reviewed by eye), T-22's enabling and notes, T-23 (engine and GPU) and T-24 pass; the shared script's steps pass natively and in WebAssembly. The interface part of step 13 is T-0253 |
| 2026-12-20 | T-0253: step 13's interface done; KL-49 lifted. The panel draws a group's consecutive sets as one section from `ParamSchema.group` and the defaults of `ParamSpec`, with nothing named after an adjustment (TR-16). The changed indicator keeps its place in the layout whether it shows or not: a wrapper added when a value left its default mounted the slider again in the middle of its drag, whose blur then committed it. Held commands are `CommandSpec.release`, run on the key's release, a lost window focus and a hidden page. The layer badge's text is in the row's accessible name ("…, has adjustments"), since React Aria's tree row takes no `aria-describedby`. The announcements are `announce.adjust.reset`, `announce.adjust.resetAll`, `announce.compare.on` and `announce.compare.off`. T-25's panel part is in `AdjustSection.test.tsx`, its command part in `editor/compare.test.ts`; T-26 runs on the test-hooks build, which registers the six as the production build does and has the hooks its imports and captures need; a read-only session, which the web app never opens, is T-25's. Maintainer's standing instruction, 2026-12-16 |
| 2026-12-20 | T-0254: steps 14 and 15 done, the M4.2 part implemented and every M4.2 acceptance criterion verified. T-10: the seven `adjust-*` scenes in `compositor.spec.ts`, 0 pixels differing on WebGL2 in Chromium and Firefox; T-12 in Chromium in `adjustments-performance.spec.ts`, a generated 6,000 × 4,000 PNG with the six active, p95 19.5 ms on the software adapter (the bound is held only with `CHROMAVEL_E2E_GPU=1`, since a shared runner's software adapter cannot promise it), and natively p95 4.2 ms; T-14 in `adjustments-a11y.spec.ts` and the pseudo-locale part in `pseudo-locale.spec.ts`, which checks that no text of the section is cut off; T-13 in `photo-fix.spec.ts` by pointer and by keyboard, in Chromium and Firefox. Two deviations found by these tests. The "Changed from default" description is on a parameter's number field only: on the slider, whose label is visually hidden, axe reports `label-title-only` for an element named only by a hidden label and described. And on a focused slider the shortcuts with `Mod` and the held commands run (SPEC-EDT-008 FR-38 amended), so that `Mod`+`Z` undoes the run just made from the keyboard; plain keys stay with the slider. Maintainer's standing instruction, 2026-12-16 |
