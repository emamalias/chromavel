# SPEC-IMG-001 — Adjustment Pipeline and Basic Adjustments

| | |
| --- | --- |
| **Status** | Implemented for M4.1 (the pipeline, steps 1 – 9; every M4.1 criterion verified); the M4.2 part (the six adjustments and their interface, steps 10 – 15) is completed and approved by M4.2 |
| **Milestone** | [M4.1](../../roadmap/phase-04-photo-editing.md#m41--adjustment-pipeline) (pipeline), [M4.2](../../roadmap/phase-04-photo-editing.md#m42--basic-adjustments) (six adjustments and UI) |
| **Features** | PH-03, PH-04, PH-05, PH-06; foundation for PH-07 – PH-10, PH-14 |
| **Priority** | P0 |
| **Owner crates and packages** | `chromavel-core` (`adjust`: the stack in the model, `ImagePatch.adjustments`, the encoding), `chromavel-render` (`adjust`: `AdjustmentDef`, `AdjustmentRegistry`, shader assembly, execution in the image producer), `chromavel-engine` (`session::adjust`: the session's registry, commands, parameter sets, unknown adjustments), `chromavel-cli` (the `test-hooks` feature for golden scenes), `apps/web` (catalog messages, the load report; no panel code) |
| **Last updated** | 2026-12-20 |

## 1. Feature overview

Image nodes carry an ordered stack of non-destructive adjustments. This specification defines the stack, the extension point for adjustments, GPU execution for preview and export, and the first six adjustments with their exact math so results are reproducible across platforms and versions.

M4.1 builds the pipeline and proves it with one test adjustment, `chromavel.test.invert`, which exists only in test builds (FR-16). **A production build of M4.1 registers no adjustment:** nothing changes for users until M4.2 registers the six basic ones. Everything a new adjustment needs is in place after M4.1: the model, the ops, the file format, the shader assembly, execution, caching, commands, and a section in the properties panel generated from the definition.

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
| FR-20 | The six adjustments in section 6 are implemented with the stated parameters, ranges and formulas. |
| FR-21 | The basic adjustments are presented as one "Adjust" group in a fixed canonical order (exposure, temperature and tint, contrast, brightness, saturation, hue), independent of the order in which the user touched them. Each is added to the stack on first change. |
| FR-22 | A hold-to-compare control shows the image without adjustments while held. |

## 4. Technical requirements

| ID | Requirement |
| --- | --- |
| TR-1 | [NFR-03](../../product/non-functional-requirements.md#interaction): parameter change to updated preview within 33 ms on a 24 MP image with all six active. M4.1 measures it natively with the test adjustment at fit zoom (T-12); the browser measurement with the six is M4.2's. |
| TR-2 | Works on the WebGL2 baseline: fragment shaders only ([rendering-engine.md](../../architecture/rendering-engine.md#backend-baseline)). The assembled shader uses `textureLoad` with an explicit level, uniform buffers and no feature beyond GLSL ES 3.00. |
| TR-3 | Intermediates use 16-bit float targets where available; with 8-bit fallback, the whole fused chain still runs in one pass so no precision is lost between adjustments ([OQ-06](../../architecture/open-questions.md#oq-06-float-render-targets-on-webgl2)). M4.1 has no intermediate target at all: every chain is one pass that computes in `f32` and writes its 8-bit result (section 5, "Precision"). Float intermediates are built and confirmed with the first chain of more than one pass (M4.5). |
| TR-4 | Shaders are assembled from registered functions and validated with `naga` at build time for every registered combination pattern, and at runtime for dynamically assembled chains. Build time: tests validate every registered definition alone and all of them in registration order, under the WebGL2 capabilities, and translate them to GLSL ES 3.00. Runtime: each assembled chain is parsed and validated by `naga` before its shader module is created (FR-18). |
| TR-5 | No NaN or infinite values reach the output for any parameter values within range and any input pixel. The uniform values of a chain are finite for any stored parameters (FR-14). |
| TR-6 | Cross-backend results match within golden tolerance. |
| TR-7 | Images larger than the maximum texture size are processed in tiles (prepared here; exercised by M4.5 and M8.1). M4.1 prepares it with `AdjustmentDef::footprint` and the region production of FR-19; an asset never exceeds the device's texture limit in the MVP, because images above 8,192 px are downscaled at import ([image-processing.md](../../architecture/image-processing.md#large-images)), so no tiled execution exists yet ([TD-50](../../tasks/technical-debt.md)). |
| TR-8 | The changes to persisted and exchanged data are additive: the file format stays at version 1 (an image node without `adjustments` has an empty stack, and an empty stack is not written), the op format stays at version 1 (`adjustments` is an optional member of an image patch), and `PROTOCOL_VERSION` does not change (new commands, a query, optional members). The version 1 fixture loads and renders as before; `just gen-schema` and `just gen-types` are run and committed. |
| TR-9 | Commands, queries and the values they carry are bridge messages, and stacks arrive in files, clipboard fragments and remote transactions: all untrusted. An unknown ID, a wrong index, a value of the wrong type, a number that is not finite or is out of range return an error or follow FR-14, and never panic. |
| TR-10 | The same command on the same document gives the same ops natively and in WebAssembly; the shared command script gains steps for the adjustment commands (SPEC-ENG-003 T-2, T-3). |
| TR-11 | `chromavel-core` gains no registry, GPU or platform dependency. The direction of crate dependencies does not change (`just deps-check`). |
| TR-12 | Moving a slider never compiles a shader: pipelines are cached by the chain's sequence of adjustment IDs, and parameters are uniforms. At most 64 pipelines are kept, least recently used first out. |
| TR-13 | The engine's WebAssembly build stays within [NFR-10](../../product/non-functional-requirements.md#loading-and-size) (`just size-check`); runtime validation uses the `naga` that `wgpu` already links. |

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
3. For each instance of the chain: convert `c` to the instance's working space if the current space differs (the chain starts in gamma space), then `c = f(c, p)` with the definition's function and the instance's uniform values. No clamp between instances (FR-8).
4. Convert to gamma space if the current space is linear.
5. Clamp `c` to 0 – 1, then write `vec4(c × a, a)`.

The conversions are the sRGB transfer functions, extended to values outside 0 – 1 so that unclamped intermediates survive them: `sign(x) × f(|x|)`, where `f` is the piecewise sRGB function on 0 – 1 and continues with its power branch above 1. They are applied to non-negative arguments only, so they produce no NaN (TR-5). A fully transparent texel stays `(0, 0, 0, 0)`.

**Shader assembly.** The template is one WGSL file, `adjust.wgsl`, with the vertex stage, the uniform block, the helpers every definition may call (`srgb_to_linear`, `linear_to_srgb`, `luma`) and two insertion points: the definitions' functions, each once however often it occurs in the chain, and the body of step 3. A definition's function has the fixed signature `fn <name>(c: vec3<f32>, p: vec4<f32>) -> vec3<f32>`; `<name>`, and the name of every helper the definition's source declares, starts with `adj_` followed by the definition's ID with `.` and `-` replaced by `_`, so that sources of different definitions cannot collide. The uniform block is the same for every chain: one header (the origin of the produced region in texels of the level, and the level) and 64 `vec4<f32>`, one per instance of the chain, so a chain's pipeline layout never depends on its length. A definition therefore has at most four uniform floats (`AdjustmentDef::uniforms`, by default its effective values in parameter order); the six basic adjustments need at most three. The CPU side of an adjustment (the gains of the temperature adjustment, the tangent of the contrast) is computed in `uniforms`, in `f64`, and is part of the definition: it is not a second implementation of the pixel math.

**Execution.** `ImageProducer::produce` resolves the node's chain from the registry in its `ProduceRequest`:

- **Empty chain** (no stack, every instance disabled, unknown or an identity): it returns the asset's texture as content, exactly as before M4.1. No pass runs, no texture is created, and the pixels are identical to those of a node without a stack by construction (FR-2, FR-4, T-4). `cache_key` gives such a node the key it had before M4.1.
- **Otherwise** it creates a content texture the size of the chosen level (or of the visible region, below), draws one full-target triangle with the chain's pipeline and uniforms, and returns that texture as content, sampled bilinearly. The texture is owned by the node's cache entry and counted in the content cache's budget. This is one *adjustment pass*, counted in `RenderStats.adjustment_passes` (T-5).

The asset's texture is not ready: the producer answers as today (placeholder, the asset reported as wanted). A missing asset draws its placeholder and icon without adjustments.

**Resolution** (FR-9, FR-19). The request's scale bucket says how many texels per local unit the content is wanted at, in screen and export mode alike. The producer takes the highest mip level (the smallest texture) whose width and height are both at least the node's size multiplied by the bucket's scale, and level 0 when no level is. Result texels map one to one to texels of that level, so a per-pixel chain gives, at each level, exactly the adjusted texels of that level. When the level is larger than 4,096 texels on a side, only the request's visible region is produced: the region is snapped outward to the 256-texel grid with one cell of margin and clipped to the level, by the function the vector producer uses for oversized shapes (SPEC-VEC-001 TR-3). In export the visible region is the tile being drawn, so an export at level 0 of an 8,192 px image never holds more than a tile's worth of adjusted pixels. While the screen scale changes, the previous level's result is shown until the view settles, by the settling rule of SPEC-VEC-001 section 5; a parameter change drops the node's content, so its next frame shows the new result. An adjusted result has no mip chain: it is minified by at most 2.83 times with bilinear filtering, where the unadjusted image is sampled trilinearly ([TD-52](../../tasks/technical-debt.md)).

**Caching and invalidation** (FR-10). For a node with a chain, the content key holds the asset hash, the node's size, each chain instance's ID and uniform values (as bits), the level and, for a region, its rectangle. A transaction that changes a stack reports `Props(ADJUSTMENTS)`, which drops the node's cached content (SPEC-RND-001 section 6, "Invalidation"); a new upload of the asset drops it as today. Two nodes that show one asset with different stacks have two results and share the asset texture. An evicted result is produced again when it is next drawn. Pipelines, the uniform buffer and results are GPU state: device-loss recovery rebuilds them from the document, and forgets the chains that failed (FR-18).

**Precision** (TR-3, ADR-009). A fused chain converts 8-bit texels to `f32`, computes every instance in `f32` and quantizes once, when the pass writes its `Rgba8Unorm` result: no precision is lost between adjustments, on every backend, without a float target. The result is 8-bit premultiplied like all other content, so the compositor, the content cache's accounting and readback are unchanged. The pass does not dither in M4.1: its output is deterministic for the golden tests and equal on screen and in export, and an identity never runs it. Whether a chain that stretches tones needs dithering against banding is decided in M4.2 on reference photographs (open question 4). ADR-009's float intermediates and the dithered final pass therefore wait for the first chain that cannot be one pass (M4.5); ADR-009 records it.

**Commands and interactions.** The six commands are resolvers in `session::adjust`, registered in the command registry: each reads the target's stack, computes the new one and returns one `SetProps` op per changed node (rule 1 of [Commands, transactions, ops](../../architecture/rust-engine-architecture.md#commands-transactions-ops)). `ResolveContext` gains the adjustment registry. Scrubbing is `BeginInteraction`, then `SetAdjustmentParams` or `SetParam` with `interaction` for each preview, then `CommitInteraction` or `CancelInteraction`: each preview is resolved against the state at begin and replaces the previous one, through the path `Session::preview_param` already implements for `SetParam`.

**Panel** (FR-17, step 9). For each definition the session registers a `ParamSet` after the built-in ones, in the order the definitions were registered:

- Its ID is the adjustment's ID; each parameter's ID is `<adjustment ID>.<parameter name>`. Its schema is generated from the definition: number parameters with the definition's range, step, precision and unit, `slider: true` and `wide: true` (a slider beside its field needs the row for its track, as the opacity slider of SPEC-EDT-006 has), and the new optional members `default` (on `ParamSpec`) and `group` (on `ParamSchema`), which the panel ignores until M4.2.
- It applies to image nodes.
- **Read:** the effective value of the parameter in the first instance of that ID in the node's stack, whether enabled or not; the parameter's default when the stack has no such instance.
- **Write:** the first instance of that ID gets the value; a node without one gets a new enabled instance appended to its stack, holding that parameter. Writing the default to a node without an instance produces no op. Each write is one `SetProps` op with the whole new stack.

`SelectionState.schemas` then lists the set for a selection of image nodes, `common` and `mixed` carry its values, and the panel of SPEC-EDT-006 draws the section: a heading and one number field with a slider per parameter, scrubbed through `SetParam` with `interaction`. No file under `apps/web/src/features/properties` or `packages/ui` changes. Every set and parameter has a catalog message (SPEC-EDT-006 TR-11, checked by its T-24), so the test adjustment's are "Invert" and "Amount"; M4.2 adds the messages of the six, the "Adjust" group, reset and compare controls, and imposes the canonical order of FR-21 on appended instances.

**Loading.** `chromavel-core` reads and writes stacks without knowing definitions. When the session loads a document (`LoadDocument`), it rewrites every stored parameter of a known instance that differs from its effective value to the effective value, before the document is installed, and adds the count to the load report's `clamped`; it lists the unknown IDs in the report. Stacks that arrive by other ways (paste, remote transactions, `SetProps`) are not rewritten: FR-14 makes them safe as they are.

**Decisions forced:** ADR-027. ADR-014 is accepted or replaced at the end of M4.1 on its evidence (section 11).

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
    pub unit: AdjustmentUnit,    // None | Percent | Degrees; mapped to the protocol's `ParamUnit`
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
pub fn builtin() -> AdjustmentRegistry;   // empty in M4.1; the six of M4.2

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

### Definitions of the basic adjustments (M4.2)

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
- The full IDs are `chromavel.adjust.<suffix>`; `contrast` at +100 has an unbounded `k`, which M4.2 bounds when it completes this table (TR-5).

## 7. API or engine interfaces

In every command, `ids` are the target nodes, absent for the selection, as in `SetProps`; the targets are the image nodes among them. `at` is an `AdjustmentRef` (section 6). With `Index`, every target must have an instance at that position; with `Id`, targets without an instance of that ID are skipped, except where stated.

| Interface | Kind | Milestone | Description |
| --- | --- | --- | --- |
| `AddAdjustment { ids?, adjustment, index?, params?, enabled? }` | Command | M4.1 | Inserts a new instance of the registered `adjustment` into each target's stack at `index` (clamped to the stack's length; absent: the end), with `params` (parameter name → `ParamValue`; absent parameters stay unset and take their defaults) and `enabled` (default true). Undoable |
| `RemoveAdjustment { ids?, at }` | Command | M4.1 | Removes the addressed instance from each target; also removes instances of unknown IDs. Undoable |
| `ReorderAdjustment { ids?, from, to }` | Command | M4.1 | Moves the instance at `from` to position `to` (clamped) in each target. Undoable |
| `SetAdjustmentParams { ids?, at, params, interaction? }` | Command | M4.1 | Sets the given parameters of the addressed instance and keeps its others. With `Id`, a target without an instance of that ID gets a new enabled instance appended, holding these parameters. Values are rounded to the parameter's precision. With `interaction`, replaces that client interaction's preview instead of recording a step (FR-13). Undoable |
| `SetAdjustmentEnabled { ids?, at, enabled }` | Command | M4.1 | Undoable |
| `ResetAdjustments { ids?, adjustment? }` | Command | M4.1 | Removes every instance of `adjustment` from each target, or with `adjustment` absent every instance of a known ID. Instances of unknown IDs are kept: they change no pixel, and they are another version's data (removed only by `RemoveAdjustment`). Undoable |
| `SetComparePreview { node, show_original }` | Command (editor state) | M4.2 | Hold-to-compare; not undoable, not saved |
| `ListAdjustments` | Query | M4.1 | `Adjustments { adjustments: Vec<AdjustmentInfo> }`: the registered definitions in registration order. Allowed without a document |
| `SelectionState.schemas`, `common`, `mixed` | View model | M4.1 | Include the adjustment sets for selections of image nodes (FR-17) |
| `GetParamSchemas` | Query (existing) | M4.1 | Includes the adjustment sets, with `default` and `group` |
| `SetParam { ids?, param, value, interaction? }` | Command (existing) | M4.1 | Works on the parameters of the adjustment sets (section 5, "Panel") |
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

A whole command fails without changing anything when one target fails.

## 8. UI requirements

M4.1 adds no interface of its own. With a definition registered (the test adjustment in the test-hooks build), the properties panel shows, for a selection of image nodes, one section per registered adjustment as SPEC-EDT-006 section 8 draws every section: the heading, and per parameter a labeled number field with its slider, mixed values across several images, typing, stepping and scrubbing as one undo step, and the accessibility of those controls. The load notice of SPEC-EDT-009 counts unknown adjustments as content from a newer version (`editor.report.unknown`).

M4.2 builds the rest of this section:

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
| Every instance disabled, or only unknown instances | The same: no pass, the asset's texture (FR-2) |
| Extreme exposure then negative exposure in sequence | No clipping between them (FR-8); result equals the net effect |
| Fully transparent pixels | Remain fully transparent; color channels do not produce artifacts at edges after re-premultiplication |
| Image with an alpha channel | Alpha unchanged |
| Device without float render targets | Single fused pass; result within tolerance of the float path for the basic set. In M4.1 no path uses a float target |
| Adjustment stack contains an unknown ID between known ones | Known ones run in order around it; unknown preserved |
| A stored parameter is out of range, not a number, or missing | Rendered and shown with its effective value (FR-14); rewritten on `LoadDocument` and counted as clamped |
| A stored parameter the definition does not declare | Kept and ignored |
| The same adjustment twice in a stack | Both run, in order; the panel's section and `AdjustmentRef::Id` address the first |
| The first instance of an ID is disabled | The panel shows and changes its values; it stays disabled (M4.2 adds the control that enables it) |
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

## 10. Testing scenarios

Model tests are in `crates/chromavel-core`; definition, assembly and GPU tests in `crates/chromavel-render/src/adjust/` (GPU tests marked for `just test-golden`, on the software adapter); command, parameter-set and loading tests in `crates/chromavel-engine/src/session/` (GPU ones with the `test-hooks` feature); golden scenes and references in `tests/golden/`; the browser tests run against the test-hooks build in Chromium and Firefox, and in WebKit when CI returns. Tests that need an adjustment use `chromavel.test.invert` or a definition of their own.

The column M says which milestone builds the test; "4.1, 4.2" means M4.1 builds the part its description marks and M4.2 the rest.

| ID | Level | M | Scenario | Covers |
| --- | --- | --- | --- | --- |
| T-1 | Unit (render) | 4.1, 4.2 | Schema validation, defaults, `is_identity`. M4.1: the registry refuses each incoherent definition of section 6 and a duplicate ID; `effective` for a missing member, a string, a number below and above the range and an undeclared member; `is_identity` holds for the defaults of every registered definition and fails for another value of `invert`. M4.2: the same for the six | FR-3, FR-4, FR-14 |
| T-2 | Golden | 4.2 | Each adjustment at −100%, −50%, +50%, +100% of range on a reference photo and on a synthetic color chart | FR-20 |
| T-3 | Numeric (GPU) | 4.1, 4.2 | Each formula evaluated on known pixels against values computed independently on the CPU. M4.1: `invert` at 0.25, 0.5 and 1 on opaque, translucent and fully transparent texels, read back and within one code value of the computed premultiplied result; alpha equal. M4.2: the six | FR-7, FR-20, TR-5 |
| T-4 | Golden (GPU) | 4.1 | Identity: default parameters produce byte-identical output to no adjustments. An image with no stack, with `invert` at its default, with `invert` at 1 but disabled, and with only an unknown instance: four frames equal byte for byte, the content is the asset's texture, `adjustment_passes` is 0 | FR-2, FR-4, FR-11 |
| T-5 | Integration (GPU) | 4.1, 4.2 | Six adjustments compile to one pass (pass counter). M4.1: a stack of six active instances of `invert` and of a test definition in linear space, alternating, is one adjustment pass; the assembled source converts only where the space changes; exchanging two instances that do not commute changes the output; a parameter change adds a production and no pipeline; a second node with the same sequence of IDs reuses the pipeline. M4.2: the six basic ones | FR-1, FR-5, FR-6, FR-8, TR-12 |
| T-6 | Golden (GPU) | 4.1 | Same adjustments at mip levels 0, 1, 2: downsampled results match within tolerance. An image at 100%, 50% and 25%, sized so that its on-screen texels are exactly levels 0, 1 and 2, with `invert` at 1: over the image's pixels each frame equals the unadjusted frame at that zoom inverted on the CPU, within one code value; golden scenes `image-invert` (100%) and `image-invert-25` | FR-9 |
| T-7 | Golden | 4.2 | Order matters where expected; canonical order used by the basic group | FR-1, FR-21 |
| T-8 | Integration (core, engine) | 4.1 | Unknown adjustment round trip and rendering. Core: a `document.json` whose image has a known-looking and an unknown instance with nested JSON parameters decodes, and encodes to equal JSON; an op with such a stack round-trips its wire form. Engine: `LoadDocument` reports the unknown ID in the load report and in `DocumentInfo`; the frame equals the one without the unknown instance; known instances around it run in order; `SetAdjustmentParams` on it is `adjust.unknown`; `ResetAdjustments` keeps it and `RemoveAdjustment` removes it; `SerializeDocument` writes it back unchanged | FR-11 |
| T-9 | Integration and shared script (engine) | 4.1 | Scrub produces one history entry; undo restores previous parameters. `BeginInteraction`, twenty `SetAdjustmentParams` with `interaction`, `CommitInteraction`: one history step labeled `command.set_adjustment`; undo restores the stack and redo the last value; `CancelInteraction` restores it without a step; the same through `SetParam`; a frame drawn between two previews shows the preview (GPU). The shared script gains the adjustment commands, run natively, in WebAssembly and in browsers | FR-12, FR-13, TR-10 |
| T-10 | Cross-backend | 4.1, 4.2 | Golden set on WebGPU, WebGL2 and the software adapter; with float targets disabled. M4.1: the scenes `image-invert` and `image-invert-25` through the editor's session in `compositor.spec.ts`, on WebGL2 in Chromium and Firefox (WebGPU with `CHROMAVEL_E2E_GPU=1`), at the cross-backend tolerance. M4.2: the six, and the float comparison where a float path exists | TR-2, TR-3, TR-6 |
| T-11 | Fuzz / property | 4.1, 4.2 | Random parameters within range on random pixels: no invalid values. M4.1: arbitrary JSON parameter maps give finite uniform values within range for every registered definition; arbitrary adjustment commands and `SetParam` values give only the codes of section 7 and no panic; arbitrary stacks in ops and files are accepted or rejected by FR-15 without a panic (the SPEC-ENG-002 property tests and the SPEC-ENG-004 loader fuzz test generate stacks). M4.2: the six formulas on random pixels | FR-14, FR-15, TR-5, TR-9 |
| T-12 | Performance | 4.1, 4.2 | Slider-to-preview latency on a 24 MP image. M4.1, natively in release on the software adapter: a 6,000 × 4,000 image fitted into a 1,280 × 800 canvas with six active instances; from a `SetAdjustmentParams` preview to its drawn frame at most 33 ms at the 95th percentile on the development machine, reported where a shared runner cannot hold it. M4.2: in Chromium with the six | TR-1 |
| T-13 | End-to-end | 4.2 | Journey J2 including save, reload and export | US-1 – US-3 |
| T-14 | Accessibility | 4.2 | Slider semantics and keyboard operation | Section 8 |
| T-15 | Unit and property (core) | 4.1 | The model: FR-15's limits and ID syntax, each broken alone, are `InvalidValue` on apply and invariant I-12 in `validate`; `ImagePatch { adjustments }` applies, reports `Props(ADJUSTMENTS)` and inverts to the previous stack; the op format snapshot `op-format-v1.json` gains a `SetProps` with a stack, an absent member decodes to no change, and the member with another `kind` is refused; an image without `adjustments` decodes to an empty stack and an empty stack is not written; an unknown member of an instance is a schema error; the version 1 fixture decodes as before; the JSON Schema is regenerated and current | FR-1, FR-15, TR-8 |
| T-16 | Integration (engine) | 4.1 | Commands: each of the six on one image and on several, by index and by ID; every error of section 7 with its code and no change; undo and redo of each; a command that changes nothing records no step; a read-only session refuses them; `ListAdjustments` and `GetParamSchemas` list the registered definitions with ranges, defaults and groups, and nothing in a session without definitions | FR-12, TR-9 |
| T-17 | Integration (GPU; CLI) | 4.1 | Preview equals export: an image with `invert` at 0.6, drawn on screen at 100% and exported through `LocalHost::run_export` at 1×, within the "export versus screen" tolerance; exported at 2× it equals the screen at 200%, and exported at 0.5× (level 1) the screen at 50%; with 64 px tiles it equals the untiled export on the same adapter. The document saved with `SerializeDocument` and loaded again renders the same frame. CLI (`test-hooks`): `chromavel export` of the saved project equals `run_export` byte for byte | FR-9, TR-7, US-3 |
| T-18 | Unit (render) and GPU | 4.1 | Shaders: every registered definition alone, and all in registration order, assemble, validate under the WebGL2 capabilities and translate to GLSL ES 3.00 (beside `quad.wgsl` in `shader_tests`); a definition's function appears once however often it is in the chain. A test definition whose source is invalid: `assemble` returns `AdjustmentError::Shader`; registered past the registry's check, its node is drawn unadjusted, `adjustment_failures` is 1 after any number of frames, the session emits `adjust.shader_failed` once, and nothing panics | TR-4, FR-18 |
| T-19 | Integration (GPU) | 4.1 | Cache: a parameter change produces the node's result again and no other node's; a change to another property of another node produces nothing; two nodes with one asset and different stacks hold two results and one asset texture; an evicted result is produced again; after a recreated device the frame equals the one before; a 8,192 px image at 100% in a 1,024 px canvas produces a region no larger than the canvas plus the grid margin, and a pan inside the same grid cell reuses it | FR-10, FR-19 |
| T-20 | Unit (engine) | 4.1 | Parameter sets: an image selection lists the adjustment sets after the built-in ones, a selection with a shape does not; a node without an instance reads the default; `SetParam` appends an instance, updates the first of two, and with the default on a bare node records nothing; two images with different values are mixed; `SetParam` with a value out of range is `param.invalid`; the `Selection` view model is sent again when a stack changes by undo | FR-17 |
| T-21 | End-to-end (`adjustments.spec.ts`, test-hooks build) | 4.1 | With an image placed and selected, the panel shows a section for `chromavel.test.invert` with one slider and field; typing 1 inverts the canvas (a captured pixel) and one undo restores it; a slider drag changes the canvas during the drag and is one undo step; `Escape` during a drag on the field's label restores the value (the slider has no `Escape` of its own in SPEC-EDT-006: KL-49); two images with different values show "Mixed", and a typed value reaches both; save, reload: the value and the pixels are back; axe finds nothing in the section. In the production build the same selection shows no such section, and opening the saved design reports content from a newer version and shows the image unadjusted. No file of `features/properties` or `packages/ui` differs from before M4.1 (checked in review) | FR-3, FR-16, FR-17, US-3, US-4 |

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

- [ ] Each basic adjustment at default is an exact identity.
- [ ] Preview and export match within tolerance for all six.
- [ ] Six active adjustments execute as one pass.
- [ ] Slider scrubbing meets the latency target on a 24 MP image and creates one undo step.
- [ ] Adjustments persist through save and reload and render identically in the CLI.
- [ ] All controls are keyboard-operable with announced values.

## 12. Dependencies

| Kind | Item |
| --- | --- |
| Requires | SPEC-AST-001 (image producer, mip textures), SPEC-RND-001, SPEC-VEC-001 (settling, visible regions), SPEC-EDT-006 (parameter sets, for step 9 and M4.2), SPEC-EXP-001 (the export task, for T-17) |
| Requires (decisions) | ADR-014 confirmation (at the end of M4.1), OQ-06 outcome (decided in M1.4; not exercised before M4.5), ADR-027 |
| Third-party libraries | None new (`wgpu`, `naga`); `naga`, which `wgpu` links, becomes a direct dependency of `chromavel-render` for the runtime validation of TR-4 |
| Amends | SPEC-ENG-001 (the stack, invariant I-12), SPEC-ENG-002 (the patch member, the snapshot), SPEC-ENG-004 (the member's encoding rules, the schema), SPEC-ENG-003 (commands, query, view-model and report members), SPEC-AST-001 and SPEC-RND-001 (the image producer, `RenderRequest`, `RenderStats`), SPEC-EDT-006 (`group`, `default`): each by the task that builds the change |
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
| 4 | Does the fused pass need to dither its 8-bit output against banding when a chain stretches tones (strong exposure or contrast on smooth gradients)? | M4.2 step 14 | Open. M4.1 does not dither (section 5, "Precision"); decide on the reference photographs of T-2, and if it dithers, with a pattern that is the same on screen and in export |
| 5 | Where do the registry and the definitions live, given that the renderer needs them and may not depend on the engine? | M4.1 | Resolved: in `chromavel-render`, owned by the session and lent per frame (ADR-027). Maintainer's standing instruction, 2026-12-16 |
| 6 | How are parameters stored so that unknown adjustments survive and results stay deterministic? | M4.1 | Resolved: JSON values by name in an ordered map; the pipeline uses effective values only (FR-14). Maintainer's standing instruction, 2026-12-16 |
| 7 | Is the test adjustment part of production builds? | M4.1 | Resolved: no; only behind `test-hooks` (FR-16), so that no saved document depends on it. Maintainer's standing instruction, 2026-12-16 |
| 8 | Do float intermediates and tiled execution belong to M4.1? | M4.1 | Resolved: no. A fused chain has no intermediate (TR-3), and no asset exceeds the texture limit in the MVP (TR-7, TD-50); both arrive with M4.5. Maintainer's standing instruction, 2026-12-16 |
| 9 | Should stack edits be finer-grained ops than a whole-stack replacement? | M9.1 | Open: whole-stack replacement in the MVP (TD-51) |
| 10 | Should an adjusted result have mip levels, or be produced at the bucket's exact resolution, to match the trilinear sampling of unadjusted images? | M4.2 step 14 | Open: one level and bilinear sampling in M4.1 (TD-52); decide on the golden scenes at fractional zooms |

## Change log

| Date | Change |
| --- | --- |
| 2026-12-15 | Created |
| 2026-12-20 | Completed for M4.1 and approved for that part under the maintainer's standing instruction of 2026-12-16 (T-0244): the stack as `ImageData.adjustments` with JSON parameters, structure limits in the core (FR-15) and whole-stack replacement in `ImagePatch` (TD-51); definitions and the registry in `chromavel-render`, owned by the session (ADR-027); effective values (FR-14); the fused pass, its uniform block and fixed function signature; level selection from the scale bucket, regions above 4,096 texels (FR-19) and bilinear sampling of results (TD-52); 8-bit results without dithering, float intermediates and tiling deferred to M4.5 (TR-3, TR-7, TD-50); `chromavel.test.invert` only behind `test-hooks` (FR-16); commands addressed by index or ID, with `adjust.not_found`, `adjust.stack_full`, `adjust.duplicate` and `adjust.shader_failed` added; `ListAdjustments`, `DocumentInfo.unknownAdjustments` and the load report; one parameter set per definition for the panel (FR-17); requirements FR-14 – FR-19 and TR-8 – TR-13, tests T-15 – T-21, the acceptance criteria split by milestone, open questions 4 – 10; `SetComparePreview` and section 8's controls marked M4.2; checklist mapped to T-0245 – T-0249 |
| 2026-12-20 | T-0247: steps 4 and 5 done, and step 8 natively (its CLI part follows with T-0249): the chain runs in the image producer as one pass from the level that covers the scale bucket, by visible region above 4,096 texels; T-3 – T-6, T-12 (natively in release on Lavapipe, p95 5.1 ms), T-17 without its CLI part, T-18's GPU part and T-19 in `just test-golden`; the golden scenes `image-invert` and `image-invert-25` need the CLI's `test-hooks` feature. The `adjust.shader_failed` notice is emitted by the session with the other codes in T-0248. Maintainer's standing instruction, 2026-12-16 |
| 2026-12-20 | T-0248: steps 2, 6 and 7 done, and the parameter sets of step 9: the six commands with their resolvers in `session::adjust`, scrubbing by `SetAdjustmentParams` with `interaction`, `ListAdjustments`, one `ParamSet` per definition with `group` and `default` in the schema, `DocumentInfo.unknownAdjustments` and `LoadReport.unknownAdjustments`, effective values written on `LoadDocument` and counted in `clamped`, and the `adjust.shader_failed` notice once per session. T-8, T-9 (with a frame between previews), T-11's command part (64 cases), T-16, T-18's notice and T-20 in the session tests; the codes a production build reaches in the shared script. Maintainer's standing instruction, 2026-12-16 |
| 2026-12-20 | T-0249: steps 8 and 9 done and the M4.1 part implemented, every M4.1 acceptance criterion verified: T-17's CLI part (`chromavel export` of the saved project equals `run_export` byte for byte), T-21 in `adjustments.spec.ts` on both builds in Chromium and Firefox (axe in Chromium, TD-28), and T-10's scenes `image-invert` and `image-invert-25` in `compositor.spec.ts` (0 of 65,536 pixels differ on WebGL2 in Chromium and Firefox); the asset store's bytes unchanged after any sequence of commands added to T-16. Adjustment parameters are `wide` in their schema, since a slider beside its field has no room for its track otherwise, and the test adjustment has the catalog messages "Invert" and "Amount", as SPEC-EDT-006 TR-11 requires of every set. T-21's `Escape` is checked on the label drag: the panel's slider has none (KL-49). ADR-014 accepted; ADR-009's M4.1 scope confirmed. Maintainer's standing instruction, 2026-12-16 |
