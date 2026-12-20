# Technical Decisions

Architecture decision records (ADRs). **This is the source of truth for why the system is built the way it is.** An architectural change is not allowed without adding or superseding a record here.

## Status values

| Status | Meaning |
| --- | --- |
| **Accepted** | In force. |
| **Proposed** | Recommended and assumed by the plan, but must be confirmed by the named spike or milestone before dependent work proceeds. |
| **Open** | No decision yet; tracked in [open-questions.md](open-questions.md). |
| **Superseded** | Replaced by a later record, which is linked. |

## Index

| ADR | Decision | Status | Confirmed by |
| --- | --- | --- | --- |
| [001](#adr-001-rust-engine-as-the-single-implementation-of-editing-logic) | Rust engine is the only implementation of editing logic | Accepted | — |
| [002](#adr-002-single-repository-with-cargo-and-pnpm-workspaces) | Monorepo with Cargo and pnpm workspaces | Accepted | — |
| [003](#adr-003-wgpu-as-the-rendering-backend) | `wgpu` rendering, WebGPU with WebGL2 fallback | Proposed | M1.4 |
| [004](#adr-004-vector-and-text-content-rasterized-into-cached-textures) | Vector and text rasterized into cached textures behind a trait | Accepted | M2.6 ([ADR-024](#adr-024-vello_cpu-as-the-vector-rasterizer)) |
| [005](#adr-005-engine-in-a-dedicated-worker-single-threaded) | Engine in a dedicated worker, single-threaded | Accepted | M1.4, M3.1 (T-0023) |
| [006](#adr-006-typed-message-bridge-between-ui-and-engine) | Typed message bridge; UI holds no document truth | Accepted | — |
| [007](#adr-007-node-tree-with-stable-ids-mutated-only-by-reversible-ops) | Node tree, stable IDs, reversible ops | Accepted | — |
| [008](#adr-008-project-file-is-a-zip-container-with-json-and-content-addressed-assets) | ZIP container with JSON document and content-addressed assets | Accepted | — |
| [009](#adr-009-color-pipeline) | sRGB working space, gamma-space compositing, linear-light filters | Proposed | M2.4, M4.1 (fused chain), M4.5 (float intermediates) |
| [010](#adr-010-text-stack) | Parley and Skrifa for text, system fonts off; monochrome emoji in the MVP | Accepted | M2.7 spike (T-0050) |
| [011](#adr-011-frontend-stack) | React, TypeScript, Vite, Zustand, React Aria Components, CSS Modules | Accepted | — |
| [012](#adr-012-the-mvp-is-local-first-with-no-backend) | MVP is local-first without a backend | Accepted | — |
| [013](#adr-013-backend-stack) | Axum, SQLx and PostgreSQL, object storage abstraction, REST | Accepted | — |
| [014](#adr-014-one-gpu-implementation-of-image-adjustments) | Image adjustments have one implementation, on the GPU | Proposed | M4.1 |
| [015](#adr-015-three-tier-extension-model) | Three-tier extension model | Proposed | M12.1, M12.2 |
| [016](#adr-016-desktop-through-tauri) | Desktop through Tauri wrapping the web build | Proposed | M12.4 |
| [017](#adr-017-tools-and-interaction-logic-live-in-the-engine) | Tools and interactions live in the engine | Accepted | — |
| [018](#adr-018-postgresql-backed-job-queue-redis-optional) | PostgreSQL job queue; Redis optional | Accepted | — |
| [019](#adr-019-mit-license-for-the-whole-project) | MIT license for the whole project | Accepted | — |
| [020](#adr-020-project-name-chromavel) | The project is named Chromavel | Accepted | — |
| [021](#adr-021-developer-certificate-of-origin-for-contributions) | Contributions under a Developer Certificate of Origin sign-off | Accepted | — |
| [022](#adr-022-bridge-types-generated-with-ts-rs-sent-as-structured-clone-objects) | Bridge types generated with ts-rs; messages sent as structured-clone objects | Accepted | — |
| [023](#adr-023-host-requests-as-a-session-outbox-and-jobs-for-imaging) | Host requests as a session outbox; jobs for imaging; `chromavel-engine` may use `chromavel-imaging`; the `image` crate for decoders | Accepted | — |
| [024](#adr-024-vello_cpu-as-the-vector-rasterizer) | `vello_cpu` as the vector rasterizer, curves flattened by the adapter; WebAssembly SIMD and `opt-level = 3` for the rasterizer | Accepted | M2.6 spike (T-0048) |
| [025](#adr-025-text-input-through-a-hidden-textarea-proxy) | Text input and IME composition through a hidden `textarea` proxy at the caret | Accepted | M3.6 (T-0209) |
| [026](#adr-026-raster-encoders-in-chromavel-imaging-the-exporter-registry-in-chromavel-engine) | Raster encoders (PNG, JPEG through `jpeg-encoder`) in `chromavel-imaging`; the `Exporter` trait and registry in `chromavel-engine`; `chromavel-io` not involved | Accepted | — |
| [027](#adr-027-adjustment-definitions-and-their-registry-in-chromavel-render) | `AdjustmentDef` and the adjustment registry in `chromavel-render`, owned by the session and lent to the renderer; the stack as plain data in `chromavel-core` | Accepted | — |
| [028](#adr-028-guides-are-page-data-with-their-own-ops) | Guides are page data in `chromavel-core`, changed by three ID-addressed ops (`InsertGuide`, `RemoveGuide`, `SetGuideProps`) and saved as the additive page member `guides`; showing, locking and snapping are editor state | Accepted | — |

## Record format

New records use this structure and the next free number:

```markdown
## ADR-0NN: Title
**Status:** Proposed | Accepted | Superseded by ADR-0MM · **Date:** YYYY-MM-DD
**Context:** the forces at play.
**Decision:** what is done.
**Alternatives:** what was rejected and why.
**Consequences:** what becomes easier, harder, or must be watched.
```

---

## ADR-001: Rust engine as the single implementation of editing logic

**Status:** Accepted · **Date:** 2026-12-15

**Context:** The product must run in browsers, on desktops, on servers and headless, with identical results.

**Decision:** All document, editing, rendering and image-processing logic is written once in Rust and compiled to native targets and `wasm32-unknown-unknown`. No feature is reimplemented in TypeScript.

**Alternatives:** TypeScript engine on a canvas library (fast start; ties the model to the browser, weaker performance ceiling, no native reuse). C++ with Emscripten (proven by Figma; weaker safety and tooling fit for this project).

**Consequences:** One behavior everywhere. Costs: WebAssembly boundary design, binary size, a smaller pool of browser-rendering examples in Rust. Every web API the engine needs must be abstracted behind the `Host` trait.

## ADR-002: Single repository with Cargo and pnpm workspaces

**Status:** Accepted · **Date:** 2026-12-15

**Decision:** One repository containing Rust crates under `crates/`, applications under `apps/`, shared TypeScript packages under `packages/` and all documentation. Layout in [system-overview.md](system-overview.md#repository-layout).

**Alternatives:** Separate engine repository (cleaner reuse story, but generated types and atomic cross-boundary changes become painful this early).

**Consequences:** Atomic changes across the bridge. The engine can be split out later because crate boundaries are already enforced.

## ADR-003: wgpu as the rendering backend

**Status:** Accepted by the maintainer on the evidence of the M1.4 [spike report](#spike-report-m14-2026-12-15) (Chromium and Firefox on Linux, both backends), without the Safari and second-OS runs; those runs ([T-0107](../tasks/backlog.md)) reopen this decision if they contradict it · **Date:** 2026-12-15

**Context:** Rendering must be GPU-accelerated, work in browsers and natively, and survive devices without WebGPU.

**Decision:** Use `wgpu`. In browsers prefer the WebGPU backend and fall back to WebGL2. Natively use Vulkan, Metal or DirectX 12, and a software adapter in CI. All baseline rendering must work within WebGL2-level limits: no compute shaders, no storage textures, fragment-shader passes only. Features needing more are optional accelerations with a baseline equivalent.

**Alternatives:**

| Option | Why not |
| --- | --- |
| Canvas 2D | No custom shaders, so no GPU adjustments or blend-mode control; not available natively; results differ across browsers |
| Skia through CanvasKit or `skia-safe` | Mature and complete, but C++, a large binary, awkward to combine with a Rust `wasm32-unknown-unknown` build, and contrary to ADR-001 |
| Vello as the only renderer | Promising but requires compute shaders in its main path, leaving no WebGL2 fallback; API still evolving |
| Raw WebGL2 and WebGPU written twice | Double implementation |
| CPU-only rendering | Too slow for large canvases and photo adjustments |

**Consequences:** One shader language (WGSL, translated by `naga`). The WebGL2 baseline restricts design: every effect needs a fragment-shader formulation. `wgpu` adds noticeable binary size ([OQ-05](open-questions.md#oq-05-webassembly-binary-size)). Devices with neither API are unsupported.

**Confirmation criteria:** the M1.4 spike renders textured, blended quads to an `OffscreenCanvas` inside a worker on both backends in Chrome, Firefox and Safari, with a 16-bit float intermediate target, and reports binary size and frame time.

### Spike report (M1.4, 2026-12-15)

**What ran.** `chromavel-render` (module `spike`, `wgpu` 31.0.1) on an `OffscreenCanvas` in a dedicated worker, driven through `RenderSpike` in `chromavel-wasm` by the spike worker in `packages/engine-client/src/render-spike/`, at the route `/dev/render-spike` of development and test-hooks builds. The scene draws six textured, rotated and scaled, semi-transparent quads (one instanced draw, premultiplied blending) into an intermediate target, then one custom fragment-shader pass (vignette in linear light, ordered dither) to the surface. It follows canvas size and device-pixel ratio, selects the backend at run time (`?backend=auto|webgpu|webgl2`), can force the 8-bit intermediate (`?intermediate=unorm8`), simulates device loss (WebGPU `device.destroy()`, WebGL2 `WEBGL_lose_context`) and reads frames back. Both backends get the WebGL2 limits (`Limits::downlevel_webgl2_defaults()`), so the WebGPU path cannot rely on more than the baseline. Tests: renderer unit tests and shader translation to GLSL ES 3.0 (`naga`), worker-logic unit tests, and the browser tests in `apps/web/e2e/render-spike.spec.ts`.

**Browser and backend matrix.** Linux (Wayland), AMD Radeon RX 9060 XT, Playwright's headless browsers; canvas 1264 × 630 device pixels at ratio 1. First frame: from the worker receiving `start` to the first presented frame, development server, warm cache. Difference: channels of a 256 × 256 readback differing by more than 2 code values from Chromium on WebGPU, of 262,144. Recovery: from noticing the loss to the next presented frame; WebGL2 figures include the 200 ms the spike waits before restoring a simulated context loss.

| Browser | Backend | Surface / intermediate | First frame | Frames per second (longest interval) | CPU per frame | Difference | Recovery |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Chromium 159.0.8154.6, GPU flags (see finding 7) | WebGPU | `Rgba8Unorm` / `Rgba16Float` | 27 ms | 60 (16.9 ms) | 0.1 ms | reference | 17 ms |
| Chromium, GPU flags | WebGL2 (ANGLE, Vulkan) | `Rgba8Unorm` / `Rgba16Float` | 58 ms | 60 (17.0 ms) | 0.2 ms | 0 (identical) | 212 ms |
| Chromium, GPU flags, `unorm8` forced | WebGL2 | `Rgba8Unorm` / `Rgba8Unorm` | 55 ms | 60 (17.1 ms) | 0.2 ms | 0 (at most 1 code value) | 213 ms |
| Chromium, default headless | WebGL2 (SwiftShader) | `Rgba8Unorm` / `Rgba16Float` | 57 ms | 45 (29.5 ms) | 0.3 ms | 46 | 224 ms |
| Firefox 159.0, `dom.webgpu.enabled` | WebGPU | `Bgra8Unorm` / `Rgba16Float` | 34 ms | 60 (18.0 ms) | 0.1 ms | 0 (identical) | 17 ms |
| Firefox 159.0 | WebGL2 | `Rgba8Unorm` / `Rgba16Float` | 34 ms | 60 (18.0 ms) | 0.3 ms | 3 | 211 ms |

Every configuration started, rendered, recovered from two device losses without a reload and, with GPU access disabled (Chromium with WebGL and the GPU turned off), reported `gpu.unavailable`. In the production test-hooks build the browser tests measured 53 to 100 ms from page start to first frame. Frame rates are display-limited; frame time on the reference laptop is not yet measured.

**Not covered yet:** Safari, Chrome and Edge on macOS and Windows, mobile devices and the reference laptop ([T-0107](../tasks/backlog.md)). In CI (Linux, no GPU) the rendering tests run in Chromium only: Firefox and Playwright's WebKit cannot render in a worker there (finding 9). Playwright's WebKit is not Safari in any case.

**Binary size** ([OQ-05](open-questions.md#oq-05-webassembly-binary-size)): the release engine grew from 44.1 kB to 647.5 KiB with Brotli. The WebGL2 fallback (`wgpu-core`, the GLES backend and `naga`'s WGSL to GLSL translation) is most of it: a build with the WebGPU backend only is 91.4 KiB.

**Findings.**

1. **Surface formats.** Every backend offers an 8-bit non-sRGB format (`Rgba8Unorm`, or `Bgra8Unorm` on Firefox's WebGPU), so gamma-encoded values are stored as they are, as [SPEC-RND-001](../specifications/rendering/compositor.md) requires; readback swaps BGRA.
2. **Firefox and `getContext`.** In a worker, Firefox throws `InvalidStateError` when `getContext` is called a second time on a transferred `OffscreenCanvas`; Chromium returns the existing context. `wgpu` calls it for every surface it creates, so re-creating a surface (device-loss recovery) fails in Firefox unless the first context is returned. The spike worker wraps the canvas's `getContext` ([TD-25](../tasks/technical-debt.md)).
3. **WebGL2 context loss is not reported by `wgpu`.** The host must watch `webglcontextlost` (and call `preventDefault`, or the browser never restores the context) and `isContextLost()`, drop the renderer, and create a new one on `webglcontextrestored`. A lost context returns `null` from `getExtension`. A WebGPU loss arrives through the device-lost callback. Recovery creates a new adapter, device and surface on the same canvas in 15 to 17 ms.
4. **Readback on WebGL2** completes only when the browser has returned to its event loop (fence status changes between tasks), so mapping is polled once per task; a future that polls in a loop would never finish.
5. **Backend detection.** Headless Chromium on Linux exposes `navigator.gpu` without an adapter, so `auto` must request one (`wgpu::util::new_instance_with_webgpu_detection`). A forced backend that is unavailable fails with `gpu.unavailable`.
6. **WebGL2 output matches WebGPU.** On hardware, both backends produce identical frames in Chromium and in Firefox. SwiftShader and Firefox's WebGL2 differ only on a few edge pixels of the quads, which are not anti-aliased; golden tolerances ([M1.6](../roadmap/phase-01-foundation.md#m16--headless-cli-and-golden-image-harness)) need a differing-pixel budget for that.
7. **WebGPU in automated tests.** Headless Chromium on Linux gets WebGPU only with `--enable-unsafe-webgpu --enable-features=Vulkan --use-angle=vulkan` and a hardware GPU; Firefox needs the preference `dom.webgpu.enabled`. CI runners have no GPU, so CI covers WebGL2 on SwiftShader, and the WebGPU comparison runs locally with `CHROMAVEL_E2E_GPU=1` ([testing-strategy.md](../development/testing-strategy.md#ui-and-end-to-end-tests)).
8. **Device-pixel size.** Safari lacks `devicePixelContentBoxSize`, and Playwright's device-scale emulation reports it in CSS pixels; the canvas host checks it against CSS size × ratio and falls back to that product.
9. **No software WebGL2 in workers outside Chromium.** On a Linux machine without a GPU (the CI runners), Firefox offers no WebGL2 at all, and Playwright's WebKit offers it on the main thread but not in a worker; only Chromium has a software adapter (SwiftShader) everywhere. Both browsers then get `gpu.unavailable` and the unsupported-device message, which is the intended behavior ([KL-12](../tasks/known-limitations.md#kl-12--gpu-required)). The rendering tests skip themselves in that case, except in Chromium. Whether Safari renders in a worker is part of T-0097.

**Recommendation:** nothing found contradicts this decision or the rendering half of ADR-005. Accept both once T-0097 confirms Safari and a second operating system. (The maintainer accepted them on 2026-12-15 without those runs, which continue as T-0107.)

## ADR-004: Vector and text content rasterized into cached textures

**Status:** Accepted 2026-12-16 on the M2.6 rasterizer spike ([ADR-024](#adr-024-vello_cpu-as-the-vector-rasterizer)): 500 shapes re-rasterize within TR-2's 250 ms in WebAssembly, and the trait kept both candidates to one module each · **Date:** 2026-12-15

**Context:** Shapes and text must be anti-aliased, sharp at any zoom, and work on the WebGL2 baseline.

**Decision:** Vector and text content is rasterized per node into textures by a `Rasterizer` trait and cached; the compositor only blends textures. The first implementation is a CPU rasterizer. Textures are re-rasterized when the zoom level crosses a scale bucket. A GPU rasterizer can replace the implementation later without changing the compositor.

**Alternatives:** Tessellate to triangles with `lyon` (anti-aliasing quality and stroking complexity). Signed-distance-field text (poor for large sizes and effects). Vello GPU (see ADR-003).

**Consequences:** Simple compositor; predictable quality; identical output on all backends. Costs: CPU time and texture memory for large or numerous vector nodes, texture upload on re-rasterization, and a visible sharpen-after-zoom step. The choice of CPU rasterizer is [OQ-02](open-questions.md#oq-02-vector-rasterizer).

## ADR-005: Engine in a dedicated worker, single-threaded

**Status:** Accepted — rendering in a worker with ADR-003 on the M1.4 [spike report](#spike-report-m14-2026-12-15); input latency on the M3.1 [latency report](#latency-report-m31-2026-12-17), under the maintainer's standing instruction of 2026-12-16. Both were measured on Linux in Chromium and Firefox; the Safari and second-OS runs (T-0107) reopen this decision if they contradict it · **Date:** 2026-12-15, accepted 2026-12-17

**Decision:** The engine and renderer run in one dedicated worker with an `OffscreenCanvas`. The engine is single-threaded. CPU-heavy jobs (decode, encode) run in additional workers with separate WebAssembly instances and transferable buffers. `SharedArrayBuffer` and WebAssembly threads are not used.

**Alternatives:** Engine on the main thread (synchronous queries and lowest input latency, as Figma does; but any slow engine operation freezes the whole UI). WebAssembly threads with `rayon` (requires cross-origin isolation, which complicates embedding third-party fonts, images and identity providers).

**Consequences:** The UI stays responsive regardless of engine load. All engine queries are asynchronous. Pointer events take one message hop; latency must be measured ([OQ-04](open-questions.md#oq-04-input-latency-through-the-worker)). Editor overlays are drawn by the engine so they cannot lag behind content. Text input needs a main-thread proxy element for IME.

### Latency report (M3.1, 2026-12-17)

Task T-0023, [OQ-04](open-questions.md#oq-04-input-latency-through-the-worker), SPEC-EDT-001 T-10 (`apps/web/e2e/viewport.spec.ts`, "t10 input latency while panning").

**Method.** The canvas host sends each input with its event time (`performance.timeOrigin + event.timeStamp`). The worker's host reads the same clock (`Host::now_ms`). A debug session reports `FrameStats` after each drawn frame, with the time from the oldest input the frame drew to its submission. The display shows that frame at the next vertical blank, so one refresh interval, measured with `requestAnimationFrame`, is added. The test sends 120 wheel pans over the canvas, 8 ms apart, on the editor's new 1,920 × 1,080 design in a 1,280 × 800 window. The test-hooks build was used, with an optimized engine.

**Machine.** A Linux desktop (AMD Radeon RX 9060 XT, Mesa) under Playwright 1.65: headless Chromium on its default adapter, and Firefox with WebGL2. It is not the reference laptop; [T-0091](../tasks/backlog.md) repeats the scenario there.

| Browser | Median, input to frame | 95th percentile | Maximum | Refresh | 95th percentile on screen |
| --- | --- | --- | --- | --- | --- |
| Chromium | 21.5 – 22.0 ms | 22.8 – 23.6 ms | 25 – 34 ms | 16.7 ms | 39.5 – 40.3 ms |
| Firefox | 15 – 17 ms | 17 – 18 ms | 18 ms | 16.1 ms | 33.1 – 34.1 ms |

The ranges cover three runs. Firefox rounds times to whole milliseconds.

**Finding.** Input reaches the screen within NFR-02's 50 ms with 10 – 17 ms to spare. Most of the time is the wait for the worker's next animation frame, which the worker requests when an input changes the view. The message hop itself is not visible in these numbers. The fallback (engine on the main thread) is not needed. Coalesced pointer events and delivering events more directly to the worker were not needed either; they stay options if drags with tools (M3.2) cost more per frame. T-10 keeps the measurement in CI and fails above 50 ms. Frame times on the reference document wait for T-0091, which builds that document.

## ADR-006: Typed message bridge between UI and engine

**Status:** Accepted · **Date:** 2026-12-15

**Decision:** The UI and engine exchange serializable messages: commands, input events and queries in; results, events and view-model patches out. Message types are defined in Rust and TypeScript types are generated from them. The UI stores only view models pushed by the engine. Specification: [SPEC-ENG-003](../specifications/engine/engine-bridge.md).

**Alternatives:** Exposing engine objects directly through `wasm-bindgen` classes (leaks Rust structure into React, impossible across a worker). Sharing the document as JSON with the UI (duplicates the truth and scales badly).

**Consequences:** The same protocol serves the worker, a future desktop shell, tests and remote automation. Every new capability needs a message definition; this is intentional friction.

## ADR-007: Node tree with stable IDs, mutated only by reversible ops

**Status:** Accepted · **Date:** 2026-12-15

**Decision:** A document is a tree of nodes with globally unique, stable IDs. All mutation happens through a small set of ops (`InsertNode`, `RemoveNode`, `MoveNode`, `SetProps` and asset and document equivalents). Every op yields its inverse. Commands produce transactions of ops; history stores transactions. Specifications: [SPEC-ENG-001](../specifications/engine/document-model.md), [SPEC-ENG-002](../specifications/engine/operations-and-history.md).

**Alternatives:** Snapshot-based undo with persistent data structures (simple, but no path to collaboration and expensive for pixel data). Full node-graph model as in Graphite (powerful, far more complex than required). CRDT as the primary model from day one (premature; see [OQ-10](open-questions.md#oq-10-collaboration-model)).

**Consequences:** Undo, collaboration, plugins and change tracking share one mechanism. Ops are property-level so they can later be synchronized. Pixel edits need a specialized op carrying tile deltas (Phase 8).

**Note (2026-12-16, T-0040):** the decision is unchanged; the op names above are the original sketch. The op set is defined in [SPEC-ENG-002](../specifications/engine/operations-and-history.md#6-data-structures): insertion is `InsertSubtree`, which carries a whole subtree so that the inverse of `RemoveNode` is one op; pages have their own ops; text content changes through the ranged `EditText`.

## ADR-008: Project file is a ZIP container with JSON and content-addressed assets

**Status:** Accepted · **Date:** 2026-12-15

**Decision:** A `.chromavel` file is a ZIP archive containing a manifest, a JSON document, assets named by SHA-256 hash and a thumbnail. The schema carries a version and is migrated forward on load. Specification: [SPEC-ENG-004](../specifications/engine/project-file-format.md).

**Alternatives:** Single binary format (smaller and faster; opaque, harder to inspect, diff and recover). SQLite file (good for incremental saves; awkward in browsers and for deduplicated server storage). SVG or PSD as native format (cannot represent the model).

**Consequences:** Inspectable, recoverable and friendly to backup tools. JSON parsing cost grows with node count; acceptable to tens of thousands of nodes, to be measured ([TD-03](../tasks/technical-debt.md)).

## ADR-009: Color pipeline

**Status:** Proposed — compositing confirmed in M2.4; the fused adjustment chain confirms in M4.1, float intermediates with the first multi-pass chain in M4.5 · **Date:** 2026-12-15

**M2.4 confirmation (2026-12-16):** the compositor composites premultiplied, gamma-encoded sRGB in 8-bit targets, and the computed expected values of SPEC-RND-001 T-5 hold on the software adapter, WebGL2 and WebGPU (T-13). Float intermediates and dithering are confirmed with the first adjustment chain in M4.1 (SPEC-RND-001 open question 3).

**M4.1 confirmation (2026-12-20):** the fused chain computes in `f32` and writes 8 bits once; an identity is byte-identical and runs no pass, and the chains' results match the CPU reference within one code value (SPEC-IMG-001 T-3, T-4). Float intermediates and dithering stay for M4.5 and M4.2 as below.

**M4.1 scope (2026-12-20, maintainer's standing instruction of 2026-12-16):** every adjustment of M4.1 and M4.2 is per-pixel, and a chain of them is fused into one pass that computes in `f32` and writes its 8-bit result once ([SPEC-IMG-001](../specifications/image-processing/adjustment-pipeline.md) TR-3), so no intermediate target exists yet and nothing loses precision between adjustments on any backend. M4.1 confirms that; the `Rgba16Float` intermediates of this record are built and confirmed with the first chain that needs more than one pass (M4.5). The fused pass does not dither in M4.1; whether it must is SPEC-IMG-001's open question 4, decided in M4.2.

**M4.2 decision (2026-12-20, maintainer's standing instruction of 2026-12-16):** the fused pass stays without dithering ([SPEC-IMG-001](../specifications/image-processing/adjustment-pipeline.md) open question 4). Its sources are 8-bit, it computes in `f32` and quantizes once, so the steps that a strong chain shows on a gradient are the source's own, which a dither of the output cannot restore; and a dither would end the byte-exact golden images and the equality of screen and export. The dithered final pass of this record is decided again with float intermediates (M4.5) or with sources decoded at more than 8 bits per channel.

**Decision:**

- Documents are sRGB, 8 bits per channel for stored raster assets. The document records its color space so others can be added.
- Compositing and blend modes operate on **gamma-encoded** sRGB values with premultiplied alpha, matching CSS, SVG, PDF and the default behavior of mainstream design tools, so imported designs look as intended.
- Operations that model light (blur, resampling, exposure, white balance) convert to **linear light** internally.
- Intermediate render targets use 16-bit float where available to avoid banding in adjustment chains: `Rgba16Float` when the adapter reports it renderable and blendable, otherwise `Rgba8Unorm` with dithering in the final pass ([OQ-06](open-questions.md#oq-06-float-render-targets-on-webgl2), measured in M1.4).

**Alternatives:** Linear-light compositing everywhere (physically nicer gradients and blurs; makes opacity and blend results differ from every reference tool and file format). 8-bit intermediates (banding after several adjustments).

**Consequences:** Predictable interchange. Wide gamut, ICC profiles, CMYK and high bit depth are deferred ([OQ-09](open-questions.md#oq-09-color-management-beyond-srgb)). The WebGL2 backend needs a float-render-target extension; behavior without it must be defined ([OQ-06](open-questions.md#oq-06-float-render-targets-on-webgl2)).

## ADR-010: Text stack

**Status:** Accepted 2026-12-16 on the M2.7 text-stack spike (T-0050), under the maintainer's standing instruction of 2026-12-16 ([OQ-03](open-questions.md#oq-03-text-stack)) · **Date:** 2026-12-15

**Decision:** Use the Linebender text stack: **Parley 0.14** for layout (shaping through HarfRust, bidirectional text, line breaking, alignment, font selection and fallback through Fontique, caret and selection geometry) and **Skrifa 0.50** for font data and glyph outlines. Glyphs are drawn as vector outlines through the rasterizer of ADR-004. All of it sits behind `chromavel-text`'s own API. Fonts are supplied to the engine as bytes; Fontique's system-font access is off (`default-features = false`, `CollectionOptions::system_fonts = false`), so the engine never queries system fonts on any platform. Parley's dictionary-based breaking of Thai, Khmer, Lao and Myanmar (`complex-scripts`) is not enabled in the MVP. Emoji render from a monochrome outline font (Noto Emoji); color glyph formats are not drawn ([KL-23](../tasks/known-limitations.md#kl-23--emoji-are-drawn-in-one-color)).

**Alternatives:** `cosmic-text` 0.19 (measured in the same spike, below: correct on the corpus, 37% smaller, but half as fast, no line height from the font, fallback lists of static family names, and no per-run variation coordinates for drawing variable-font outlines). Browser text rendering through Canvas 2D (not portable, cannot match native output, no outlines for effects).

**Consequences:** Identical text on every platform and in exports: the spike's glyph positions were bit-identical between the native and WebAssembly builds. Text-on-path and outline effects become possible. Costs: all editing behavior (caret movement, selection, IME) is Chromavel's responsibility on top of Parley's geometry; Parley and Skrifa are 0.x and break their APIs between releases, so only `chromavel-text` may name them; the stack adds about 430 KB Brotli to the engine (NFR-10 allows 3 MB; the engine was about 1,075 KB); color emoji need a color-glyph renderer later.

### Spike report (M2.7, 2026-12-16)

**What ran.** Both candidates behind one trait in `crates/chromavel-text/src/spike/` (`text-spike` feature), over the same fonts with system fonts off: Inter (variable) as the requested family, and Noto Sans Arabic, Hebrew, Devanagari, SC and Noto Emoji as script and emoji fallbacks. `just text-bench` lays out the corpus (on the files now bundled in `assets/fonts/`, T-0160) and two 5,000-character paragraphs natively and in WebAssembly in Node, and measures each candidate's Brotli size over a baseline probe. Native: release build on an AMD Ryzen 7 7700 desktop (x86-64), Linux. WebAssembly: Node 26 (V8), the engine's `wasm-release` profile (`opt-level = "z"`, LTO, `simd128`). The median of 20 runs after 3 warm-up runs, each building the layout from the text (shaping included).

| Scenario (median ms) | Parley native | cosmic-text native | Parley Wasm | cosmic-text Wasm |
| --- | ---: | ---: | ---: | ---: |
| 5,000 Latin characters, wrapped at 600 units | 0.84 | 1.87 | **2.34** | 3.92 |
| 5,000 mixed-script characters (Latin, Arabic, Hebrew, Devanagari, CJK), wrapped | 1.01 | 2.69 | 2.94 | 5.77 |
| 5,000 Latin characters, auto-width | 0.81 | 1.87 | 2.27 | 3.76 |
| The nine corpus samples | 0.17 | 0.27 | 0.54 | 0.62 |

SPEC-TYP-001 TR-1 allows 20 ms for 5,000 characters in WebAssembly; Parley needs about an eighth of it.

**Correctness on the corpus** (32 units; both candidates):

| Sample | Result |
| --- | --- |
| Latin, wrapped at 400 | 3 lines; ligatures and kerning applied; no `.notdef` glyph |
| Arabic, Hebrew | Shaped, joined (Arabic), right-to-left runs in visual order; no `.notdef` |
| Devanagari | Conjuncts and reordered vowel signs shaped; no `.notdef` |
| CJK, wrapped at 170 | Breaks between ideographs (5 lines, none wider than the box); no `.notdef` |
| Emoji with a skin tone, a ZWJ family and a flag | Fall back to the emoji font; no `.notdef` |
| Mixed direction ("Version 2 of שלום עולם ships with مرحبا today.") | Each right-to-left run reordered inside the left-to-right paragraph |
| One 34-letter word in a 120-unit box | Broken inside the word (5 lines, widest 118.2) |
| Explicit and trailing line breaks | 5 lines, the last one empty |
| "Weight" at 400 and 700 in variable Inter | 105.33 and 111.20 units: the weight axis is applied, without synthesis |

Line heights differ: Parley takes them from the font's metrics (an Arabic line is 67.6 units at size 32, as Noto Sans Arabic asks), as SPEC-TYP-001 FR-8 requires; `cosmic-text` uses one line height that the caller supplies (38.4 here). Caret positions at every cluster boundary of "office café AV" (a ligature, a combining mark, kerning), the hit test just right of each caret, and the selection rectangle were identical in both; both treat "é" with its combining accent as one cluster.

**Identical output across builds (TR-3).** A hash of every glyph's ID, line and position bits per corpus sample was the same natively and in WebAssembly for all nine samples, for both candidates.

**Size.** Each candidate alone in a WebAssembly probe that lays out a wrapped, centered line, places a caret and reads every glyph's outline with Skrifa (`examples/text_size_*`), after `wasm-opt -Oz`, Brotli, minus a probe that only takes font bytes (4.9 KB):

| Candidate | Raw | Brotli over the baseline |
| --- | ---: | ---: |
| Parley 0.14 + Skrifa 0.50 | 1,250 KB | +428 KB |
| `cosmic-text` 0.19 (its Skrifa 0.40) | 858 KB | +269 KB |

Most of Parley's extra size is ICU4X's segmentation and normalization data.

**APIs the specification needs (FR-12).** Parley: `Layout::lines` with per-line metrics, `Cursor::from_byte_index(..).geometry`, `Cursor::from_point`, `Selection::geometry`, alignment `Start`, `End`, `Center` and `Justify` with direction-aware start and end, `OverflowWrap::Anywhere` for long words, per-script fallback (`FallbackKey`) and an emoji family, and each glyph run's font, size and normalized variation coordinates, which Skrifa needs to draw a variable font's outline at the chosen weight. Parley reports synthetic bold and oblique as a suggestion only; `chromavel-text` ignores it (FR-9). `cosmic-text`: `Buffer::hit`, `cursor_position`, `LayoutRun::highlight` and `Align`; fallback through a trait returning `&'static str` family names, and glyphs carry a font ID and weight but no variation coordinates.

**Color emoji (OQ-03's related unknown).** Skrifa reads COLRv0 and COLRv1 paint graphs and bitmap strikes (CBDT, sbix), but drawing them needs gradients, clips and images in the rasterizer, which SPEC-VEC-001's `Rasterizer` does not have. The MVP uses Noto Emoji, an outline font, and draws emoji in the text's fill color (KL-23).

**License and maintenance.** Parley, Fontique, Skrifa, Read-fonts, HarfRust, ICU4X and `cosmic-text`: Apache-2.0, MIT, or Unicode-3.0 (ICU4X data); `cargo deny check licenses bans` passes. Parley and Skrifa are developed by the Linebender organization (as `vello_cpu`, ADR-024) and used by Chromium (Skrifa) and Xilem; both are 0.x.

## ADR-011: Frontend stack

**Status:** Accepted · **Date:** 2026-12-15

**Decision:**

| Concern | Choice | Reason |
| --- | --- | --- |
| Framework | React with TypeScript (strict) | Required by the project brief; large ecosystem |
| Build | Vite | Fast, first-class worker and WebAssembly support |
| Package manager | pnpm workspaces | Strict, fast, monorepo-friendly |
| Client state | Zustand | Small; selector subscriptions suit high-frequency engine updates |
| Server state | TanStack Query (from Phase 6) | Caching and invalidation |
| Accessible primitives | React Aria Components | Strong keyboard and screen-reader behavior for application-style UI |
| Styling | CSS Modules, custom properties, cascade layers, container queries | Modern CSS without a runtime; design tokens as variables |
| Routing | TanStack Router | Type-safe; few routes needed |
| Tests | Vitest, Testing Library, Playwright | See [testing-strategy.md](../development/testing-strategy.md) |

**Alternatives:** Radix UI primitives (comparable; fewer complex widgets). Tailwind CSS (fast, but utility classes obscure a token-driven design system for a dense application UI). Redux Toolkit (more ceremony than needed since the engine holds the real state).

**Consequences:** Details in [frontend-architecture.md](frontend-architecture.md).

## ADR-012: The MVP is local-first with no backend

**Status:** Accepted · **Date:** 2026-12-15

**Decision:** v0.1 has no server. Projects are autosaved to the Origin Private File System (with IndexedDB for the project index) and can be saved to and opened from disk as `.chromavel` files. The web app is a static site.

**Alternatives:** Build accounts and cloud storage first (delays proof of the engine by months and adds operational burden before there is a product).

**Consequences:** Faster MVP; offline works by construction; anyone can host the MVP on static hosting. Browser storage can be evicted, so file export must be prominent ([KL-03](../tasks/known-limitations.md)). Cloud sync later must merge with existing local projects.

## ADR-013: Backend stack

**Status:** Accepted · **Date:** 2026-12-15 · **Applies from:** Phase 6

**Decision:** Axum on Tokio; SQLx with PostgreSQL and SQL migrations; the `object_store` crate for S3-compatible and local-filesystem storage; REST with JSON and an OpenAPI document generated from code; WebSocket for collaboration and job progress. Details: [backend-architecture.md](backend-architecture.md), [api-design.md](api-design.md).

**Alternatives:** Actix Web (comparable; Axum aligns with Tower middleware and the Tokio ecosystem). GraphQL (flexible queries not needed; complicates caching and authorization). gRPC (poor browser fit). An ORM such as SeaORM or Diesel (SQLx's checked SQL is sufficient and more transparent). SQLite for small installs (a second database to support and test).

**Consequences:** One language across engine and server; the engine links directly into server jobs.

## ADR-014: One GPU implementation of image adjustments

**Status:** Accepted 2026-12-20 on the evidence of M4.1 ([SPEC-IMG-001](../specifications/image-processing/adjustment-pipeline.md) section 11), under the maintainer's standing instruction of 2026-12-16 · **Date:** 2026-12-15

**M4.1 evidence (2026-12-20):** one WGSL implementation per adjustment, fused into one pass, serves the canvas and the export: the export at 1×, 2× and 0.5× equals the canvas at 100%, 200% and 50% within the cross-backend tolerance, tiled exports equal untiled ones byte for byte, `chromavel export` gives the bytes of the export task, and the golden scenes match on the software adapter and on WebGL2 in Chromium and Firefox (T-6, T-10, T-17). A parameter change reaches a frame in 4.9 ms at the 95th percentile natively (T-12), and no CPU implementation exists.

**Decision:** Each adjustment and filter is implemented once as WGSL fragment-shader passes, used for both interactive preview (on a proxy) and full-resolution export (tiled when needed). Native and server builds use the same shaders through native `wgpu`. CPU implementations exist only for operations that are inherently CPU-bound (codecs, flood fill, selection algorithms, healing).

**Alternatives:** CPU and GPU implementations of everything (guaranteed availability; double work and inevitable drift between preview and export).

**Consequences:** Preview and export cannot diverge. A GPU (or software adapter) is mandatory everywhere, including servers. Golden tests need tolerances for cross-GPU differences.

## ADR-015: Three-tier extension model

**Status:** Proposed — confirm in Phase 12 · **Date:** 2026-12-15

**Decision:** (1) Compile-time registries implemented by built-in features from the MVP onward; (2) declarative extension packs (templates, presets, lookup tables, fonts, shader filters with parameter schemas); (3) sandboxed code plugins as WebAssembly modules with declared permissions, with optional UI in sandboxed iframes. Details: [plugin-architecture.md](plugin-architecture.md).

**Alternatives:** JavaScript plugins in the main realm (unsafe). Lua or another embedded scripting language (adds a runtime; weaker ecosystem than WebAssembly).

**Consequences:** Registries must exist from Phase 2, which keeps built-in features honest. The plugin runtime choice is [OQ-11](open-questions.md#oq-11-plugin-runtime).

## ADR-016: Desktop through Tauri

**Status:** Proposed — confirm in [M12.4](../roadmap/phase-12-desktop-and-ecosystem.md#m124--desktop-application) · **Date:** 2026-12-15

**Decision:** The desktop application is a Tauri shell hosting the same web build and WebAssembly engine, with native commands for file access, fonts and heavy exports using the native engine.

**Alternatives:** Electron (bundled Chromium gives consistent WebGPU; much larger). Native UI with the native engine (best performance; a second UI). Tauri with a native `wgpu` surface under the webview (best of both in theory; complex windowing).

**Consequences:** Small installers and shared code. Risk: system webviews differ in GPU support, particularly on Linux ([OQ-19](open-questions.md#oq-19-desktop-webview-gpu-support)). An installable progressive web app provides a desktop-like experience earlier at low cost.

## ADR-017: Tools and interaction logic live in the engine

**Status:** Accepted · **Date:** 2026-12-15

**Decision:** Tools (select, shape, text, pen, brush) are state machines in `chromavel-engine` that consume normalized input events. Snapping, constraint modifiers, handle hit testing and cursor selection are engine concerns. The UI forwards input and renders what the engine reports.

**Alternatives:** Tools in TypeScript calling low-level engine functions (quicker UI iteration; duplicates geometry logic, chatty bridge, no reuse on desktop or in tests).

**Consequences:** Whole editing sessions can be tested headlessly by replaying input events. UI iteration on tool feel requires rebuilding WebAssembly; the build must stay fast.

## ADR-018: PostgreSQL-backed job queue; Redis optional

**Status:** Accepted · **Date:** 2026-12-15 · **Applies from:** Phase 6

**Decision:** Background jobs use a PostgreSQL table with `SELECT … FOR UPDATE SKIP LOCKED`. Redis is not required for a single-node deployment. It becomes an optional component when multiple application nodes need shared publish and subscribe for collaboration, or for distributed rate limiting.

**Alternatives:** Redis-based queue from the start (one more mandatory service for self-hosters). A message broker (unjustified at this scale).

**Consequences:** The smallest deployment is one application container, PostgreSQL and a storage location. Queue throughput is limited by the database, which is adequate for rendering jobs.

## ADR-019: MIT license for the whole project

**Status:** Accepted · **Date:** 2026-12-15 · **Resolves:** [OQ-01](open-questions.md#oq-01-project-license)

**Context:** The license determines which dependencies are usable, who may embed or host Chromavel, and what contributors agree to. It had to be settled before any code is published.

**Decision:** Every part of Chromavel (engine crates, web application, server, desktop application, documentation) is licensed under the MIT License. The text is in the root `LICENSE` file. Decided by the project owner.

**Alternatives:** Apache-2.0 or dual MIT OR Apache-2.0 (adds an explicit patent grant; common in the Rust ecosystem). AGPL-3.0 for the application and server (would require hosted forks to publish changes). MPL-2.0 (file-level copyleft). A split between a permissive engine and a copyleft application.

**Consequences:**

- Anyone may use, embed, modify and host Chromavel, including in closed-source products and competing hosted services, provided the copyright notice is kept.
- MIT contains no explicit patent grant and no patent retaliation clause, unlike Apache-2.0.
- Dependencies must be permissively licensed (MIT, Apache-2.0, BSD, ISC, Zlib, Unicode), with MPL-2.0 acceptable for unmodified use. GPL, AGPL and LGPL code cannot be included, copied or translated; `cargo deny` enforces this ([Adding a dependency](../development/development-guidelines.md#adding-a-dependency)).
- Bundled fonts, assets and AI models need licenses that allow redistribution alongside MIT code; each is recorded next to the asset.
- A third-party notices file is generated for releases, because permissive dependencies still require attribution.
- Contributions are accepted under a Developer Certificate of Origin sign-off ([ADR-021](#adr-021-developer-certificate-of-origin-for-contributions)).

## ADR-020: Project name Chromavel

**Status:** Accepted · **Date:** 2026-12-15 · **Resolves:** [OQ-22](open-questions.md#oq-22-product-name-clearance)

**Context:** The project was planned under the name "Prismora". A check before any code existed found that name in use by an open-source design system holding the `@prismora` npm scope and a `.design` domain, plus several unrelated products and domains.

**Decision:** The project is named **Chromavel**. Crates are `chromavel-*`, npm packages are published under `@chromavel`, the project file extension is `.chromavel`, and identifiers for built-in extensions use the `chromavel.` prefix. Decided by the project owner.

**Alternatives:** Keep "Prismora" with a different npm scope (lasting confusion with a same-field project). Other candidates checked: Limnwright (free but hard to spell), Pixmere, Tintwright (an existing app), Vexelry (too close to an established design platform).

**Consequences:** The rename cost only a documentation change because it happened before M1.1. The name is not legally cleared: official trademark registers have not been searched, and no domain, npm organization or crate name is reserved yet. Both are owner actions listed under OQ-22.

## ADR-021: Developer Certificate of Origin for contributions

**Status:** Accepted · **Date:** 2026-12-15 · **Resolves:** [OQ-21](open-questions.md#oq-21-contribution-agreement)

**Context:** The project needs a rule for what contributors agree to before code contributions are accepted. The license is MIT ([ADR-019](#adr-019-mit-license-for-the-whole-project)) and there is no plan to relicense or dual-license.

**Decision:** Contributors certify the [Developer Certificate of Origin 1.1](https://developercertificate.org/) by adding a `Signed-off-by:` line to every commit (`git commit -s`). Contributions are licensed under MIT. There is no contributor license agreement and no copyright assignment; contributors keep their copyright. Decided by the project owner, following the recommendation in OQ-21.

**Alternatives:** A contributor license agreement (allows the project to relicense or dual-license; adds a signing step and deters some contributors). No formal statement (leaves provenance of contributions undocumented).

**Consequences:**

- Low friction: no separate document to sign.
- A sign-off check runs in CI on every pull request, added with the other gates in M1.2; the contribution guide and the pull request template explain it.
- The project cannot change its license without the consent of every contributor whose work remains in the code. Under MIT this is rarely a practical problem, since MIT code can be included in works under other licenses, but a true relicense would need that consent.

## ADR-022: Bridge types generated with ts-rs, sent as structured-clone objects

**Status:** Accepted · **Date:** 2026-12-15 · **Resolves:** [OQ-07](open-questions.md#oq-07-type-generation-for-the-bridge)

**Context:** [ADR-006](#adr-006-typed-message-bridge-between-ui-and-engine) requires the TypeScript message types to be generated from Rust. The protocol ([SPEC-ENG-003](../specifications/engine/engine-bridge.md)) uses internally tagged enums, an untagged result body flattened into its envelope and discriminated by a literal `ok`, `#[serde(other)]` fallbacks, optional fields, and custom-serialized types (`NodeId` as 32 hex characters). The crate rules forbid `wasm-bindgen` below `chromavel-wasm` ([system-overview.md](system-overview.md#crate-dependency-rules)).

**Decision:**

- **Generator:** `ts-rs` 12, derived on the protocol types in `chromavel-engine` only under `cfg(test)` (a dev-dependency). `just gen-types` writes `packages/engine-client/src/generated/protocol.ts` and formats it with Prettier; the file is committed, and `just gen-types-check` (in `just check` and CI) regenerates it and fails on any difference.
- **Wire encoding:** structured-clone-compatible plain objects, produced by `serde-wasm-bindgen` with `Serializer::json_compatible()` and sent with `postMessage`. No JSON strings and no binary format.
- **Rules for wire types:** integers fit in 32 bits (`u32`, or `f64` where a number is fractional); 64-bit and 128-bit values, such as IDs, are serialized as strings. Shapes `ts-rs` does not infer from serde attributes are annotated: `#[ts(type = "true")]` for literal discriminants, `#[ts(optional)]` for fields skipped when `None`, `#[ts(skip)]` for `#[serde(other)]` fallback variants.

**Evidence (spike T-0022, 2026-12-15).** Each candidate exported the M1.3 envelope plus a representative M2.3 `LayerTree` patch:

| Candidate | Output | Problems |
| --- | --- | --- |
| `ts-rs` 12.0.1 | Correct tagged unions, flatten as intersection, literal `ok`, optional fields | Ignores `#[serde(other)]` and `#[serde(default)]`; maps `u64` to `bigint` without warning; needs the annotations above |
| `specta` 2.0.0-rc.29 | Most serde-faithful: separate serialize and deserialize types | No literal types, so `ok` is `boolean` and results do not narrow; every type emitted twice; release candidate with a changing API |
| `tsify` 0.5.8 | Compact and close to ideal, literal `ok` | Types `BTreeMap` as `Map` (the encoder sends objects); a normal dependency on `wasm-bindgen`, `js-sys` and `serde-wasm-bindgen` in the crate that defines the types, which the crate rules forbid in `chromavel-engine`; types exist only in WebAssembly builds |

Cost of a 1,000-row `LayerTree` reset patch from engine to UI, median of 200 runs, Node 26.15 (V8), release WebAssembly:

| Encoding | Encode | `postMessage` | Parse | Total |
| --- | --- | --- | --- | --- |
| Plain object (`serde-wasm-bindgen`) | 0.87 ms | 0.54 ms | — | about 1.4 ms |
| JSON string (`serde_json`) | 0.69 ms | 0.01 ms | about 0.25 ms | about 0.95 ms |

The patch is 193 KiB as JSON; a single-row rename patch is 296 bytes (TR-2 requires under 1 kB). Extrapolated to the 5,000-row snapshot of TR-3 (50 ms budget), objects cost about 7 ms. Decoding a 1,000-row object in WebAssembly took 2.8 ms against 1.3 ms for JSON, but messages towards the engine are small commands.

**Alternatives:** `specta` and `tsify`, rejected for the reasons in the table. JSON strings: about 0.5 ms faster per 1,000 rows, rejected because it adds a second encoding and parsing step on each side for a gain far inside the budget. A compact binary format: unnecessary at these sizes.

**Consequences:**

- No runtime or binary-size cost: `ts-rs` is not compiled into any build.
- A new wire type needs `#[cfg_attr(test, derive(ts_rs::TS))]` and an entry in `protocol/typescript.rs`; a shape `ts-rs` gets wrong needs an annotation, so review generated diffs. A type with only a fallback variant (such as `Command` before M2.3) is not declared; the field that uses it is typed `never`.
- Measurements were taken in Node only. The browser benchmark T-9 (M2.3) re-checks the encoding in Chrome, Firefox and Safari; if a budget fails there, revisit the encoding, not the generator.

## ADR-023: Host requests as a session outbox, and jobs for imaging

**Status:** Accepted · **Date:** 2026-12-16 · **Decided by:** maintainer's standing instruction, 2026-12-16 ([SPEC-AST-001](../specifications/assets/local-asset-store.md))

**Context:** M2.5 needs the engine to ask its host for work that takes time: hashing and storing imported bytes, and decoding images. [rust-engine-architecture.md](rust-engine-architecture.md#host-interface) sketched `request_asset` and `spawn_job` as `Host` methods with reply callbacks. The engine runs single-threaded in a worker and must not block; a reply that calls back into the session from inside a `Host` method would re-enter it. Decoding needs `chromavel-imaging`, which the hosts (`chromavel-wasm`, `chromavel-cli`) may not depend on directly, and which `chromavel-engine` could not depend on either ([system-overview.md](system-overview.md#crate-dependency-rules)).

**Decision:**

- **Outbox, not callbacks.** The session queues `HostRequest`s with an ID in an outbox; the host drains it (`Session::take_host_requests`), performs each request, and answers with `Session::host_reply(id, reply)`. The bridge sends them as `host_request` messages and receives `host_reply` messages, the envelope SPEC-ENG-003 already reserved. `Host` keeps only synchronous services (random values, frame requests).
- **Jobs own the bytes.** `ImportAsset { bytes }` hashes, probes and puts the bytes into the host's store; `DecodeImage { hash, max_dimension }` reads them from the store. The engine never holds asset bytes beyond the import command, so there is no asset-bytes request.
- **`chromavel-engine` may depend on `chromavel-imaging`.** `chromavel_engine::jobs::run` executes jobs with `chromavel-imaging`; native hosts call it, and the browser's job worker calls the same function through `chromavel-wasm`.
- **Decoders:** the `image` crate (0.25, no default features; `png`, `jpeg` through `zune-jpeg`, `webp` through `image-webp`, `gif`), which also reads EXIF orientation and resizes; `sha2` for hashing. All MIT or Apache-2.0 (or Zlib), pure safe Rust.

**Alternatives:** callbacks on `Host` (re-entrancy, and the browser host would need to queue anyway); a separate asset-bytes request with decoding in the engine worker (blocks the engine thread, TR-2); the hosts depending on `chromavel-imaging` directly (two places that must agree on the job format); individual decoder crates with `kamadak-exif` and `fast_image_resize` (more dependencies to vet for the same behavior).

**Consequences:** native callers (CLI, tests, command scripts) drive the outbox with `chromavel_engine::host::LocalHost`, which performs requests synchronously; a command whose work is a job (`ImportImage`) is answered when the job finishes, not at once. The decoders add to the WebAssembly binary, which the job worker loads as a second instance of the same module.

## ADR-024: vello_cpu as the vector rasterizer

**Status:** Accepted · **Date:** 2026-12-16 · **Decided by:** maintainer's standing instruction, 2026-12-16, on the T-0048 spike ([OQ-02](open-questions.md#oq-02-vector-rasterizer))

**Context:** ADR-004 rasterizes vector and text content on the CPU behind the `Rasterizer` trait (SPEC-VEC-001 section 6). OQ-02 asked which library: `tiny-skia` (mature, development slowed), `vello_cpu` (new, actively developed by the team behind Parley and Skrifa, ADR-010) or `vello_hybrid` (GPU-assisted, least mature; not measured, as its WebGL2 path is not yet usable on the baseline). The budget is SPEC-VEC-001 TR-2: 500 visible shapes re-rasterized within 250 ms after a zoom.

**Decision:**

- **`vello_cpu` 0.5** (Apache-2.0 OR MIT), without default features (`std`, `u8_pipeline`), single-threaded, is the implementation of `chromavel_render::raster::Rasterizer`. `raster::rasterizer()` is the one place that names it.
- **The adapter flattens curves itself** at 0.01 texel and widens strokes with `kurbo` in local units before filling them; `vello_cpu`'s own quarter-texel flattening covers small curves short (below).
- **The engine's WebAssembly build enables SIMD** (`simd128`, in every supported browser, NFR-40) and builds the rasterizer's crates at `opt-level = 3` inside the size-optimized profile; applied with the shape producer in T-0049.
- The `tiny-skia` adapter and the benchmark stay behind the `raster-spike` feature, outside every build, for the next comparison ([TD-39](../tasks/technical-debt.md)).

**Alternatives:** `tiny-skia` (the OQ-02 default): misses TR-2 in the production WebAssembly profile and has coarser edges, though about 43 KB smaller. `vello_hybrid`: GPU rasterization would remove the CPU cost, but it is the least mature and the trait allows moving to it later. Tessellation with `lyon` was rejected in ADR-004.

**Consequences:** Shapes rasterize in 6 – 28 ms per 500 in the browser with the profile above, so a zoom settles within a few frames under a 4 ms per-frame budget. The rasterizer adds about 102 KB Brotli to the engine (with SIMD; NFR-10 allows 3 MB). `vello_cpu` is 0.x and breaks its API between releases; the adapter is one module. Native builds detect AVX2 or NEON at run time and the browser uses `simd128`, so CLI and browser output may differ by a code value at edges; golden tolerances cover that. The same library family can rasterize glyph runs for M2.7.

### Spike report (M2.6, 2026-12-16)

**What ran.** Both adapters behind the trait in `crates/chromavel-render/src/raster/`, the shared behavior tests in `raster/tests.rs` (both pass), and the benchmark `just raster-bench` (`examples/raster_bench*`): each scenario rasterizes every shape into its own buffer, as the producer will; the median of 20 runs after 3 warm-up runs. Native: release build on an AMD Ryzen 7 7700 desktop (x86-64, AVX2), Linux. WebAssembly: Node 26 (V8), the engine's `wasm-release` profile (`opt-level = "z"`, LTO), then with `simd128`, then with `opt-level = 3` as well. The machine was shared with other work, so single figures vary by up to 1.5×; the ratios held across runs.

| Scenario (median ms) | tiny-skia native | vello_cpu native | tiny-skia Wasm | vello_cpu Wasm | tiny-skia Wasm SIMD | vello_cpu Wasm SIMD | tiny-skia Wasm SIMD O3 | vello_cpu Wasm SIMD O3 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Fill, 500 shapes of 120 × 80 at 1× | 6.7 | 3.8 | 48.3 | 32.4 | 48.5 | 16.0 | 11.9 | 5.6 |
| Stroke 4 px, 500 shapes at 1× | 15.6 | 7.2 | 151.6 | 59.4 | 154.3 | 25.3 | 26.7 | 10.8 |
| Fill and stroke, 500 shapes at 2× (re-raster after zoom, TR-2) | 45.2 | 18.3 | **429.0** | 185.7 | **428.4** | 82.5 | 79.0 | 28.5 |
| One 2,048 px ellipse, fill and stroke | 1.6 | 1.4 | 9.0 | 11.1 | 9.0 | 7.9 | 1.6 | 1.1 |
| 500 icons of 8 px, fill and 1 px stroke | 2.3 | 4.5 | 18.3 | 13.7 | 19.1 | 6.1 | 3.9 | 4.1 |

Native vello_cpu figures are with the adapter's flattening; without it vello_cpu was 1.3 – 5.6× faster than tiny-skia, and the flattening costs most on tiny shapes (the icon row). `tiny-skia`'s `simd` feature has no WebAssembly path, so `simd128` does not speed it up.

**Quality.** Coverage of a 64 × 64 rasterization against an exact 16 × 16 supersampled inside test: mean and largest alpha error in code values, and the error of the total coverage.

| Case | tiny-skia | vello_cpu, own flattening | vello_cpu, adapter flattening (chosen) |
| --- | --- | --- | --- |
| Circle, radius 10.3 | 0.15 / 28, −0.48% | 0.59 / 65, −2.86% | 0.02 / 4, −0.09% |
| Circle, radius 2.7 | 0.04 / 24, −2.30% | 0.14 / 51, −10.07% | 0.01 / 4, −0.43% |
| Five-point star | 0.40 / 32, +0.04% | 0.05 / 6, +0.00% | 0.05 / 6, +0.00% |

`tiny-skia` samples coverage 4 × 4 per texel, so edges step in sixteenths; `vello_cpu` computes exact area coverage of the flattened outline, so it is exact on straight edges and as good on curves as the flattening.

**Size.** Each candidate alone in a WebAssembly probe that fills and strokes one path (`examples/raster_size_*`), after `wasm-opt -Oz`, Brotli, minus a probe without a rasterizer:

| Profile | tiny-skia | vello_cpu |
| --- | ---: | ---: |
| `opt-level = "z"` | +67.3 KB | +131.0 KB |
| `opt-level = "z"`, `simd128` | +58.8 KB | +101.9 KB |
| `opt-level = 3`, `simd128` | +66.4 KB | +118.3 KB |

**License and maintenance.** `vello_cpu`, `vello_common`, `peniko`, `color`, `fearless_simd`: Apache-2.0 OR MIT; `tiny-skia`: BSD-3-Clause; `cargo deny check licenses bans` passes with both. `vello_cpu` is at 0.5, developed in the Vello repository by the Linebender organization, which also maintains Parley and Skrifa; `tiny-skia` 0.12 belongs to the same organization and changes slowly.

## ADR-025: Text input through a hidden textarea proxy

**Status:** Accepted 2026-12-18 on SPEC-TYP-002 T-13 – T-15 in Chromium, Firefox and WebKit (T-0209): typing, keys, the clipboard and undo go through the proxy, composition for Japanese, Chinese and Korean strings is applied in place and commits and cancels correctly, and the proxy is a labeled text box that passes axe; T-16, typing into 2,000 characters within two frames, measured in Chromium and Firefox (WebKit on Linux has no graphics in a worker, TD-29) · **Date:** 2026-12-18 · **Decided by:** maintainer's standing instruction, 2026-12-16 ([OQ-23](open-questions.md#oq-23-text-input-and-ime-proxy), [SPEC-TYP-002](../specifications/typography/text-editing.md))

**Context:** the engine lays out and draws text itself (ADR-010) and owns editing (ADR-017), but keyboard text on every platform, input-method composition for Japanese, Chinese and Korean, mobile keyboards, dictation, the clipboard and screen readers all expect a focused DOM editing element. The engine runs in a worker (ADR-005) and has no DOM. OQ-23 listed three ways in: a hidden `textarea` at the caret, a `contenteditable` proxy, or the EditContext API.

**Decision:**

- **A hidden, focused `textarea` in the canvas host** is the editing element while a text node is edited. It mirrors the node's content and the engine's selection (in UTF-16 code units, from the `Tool` view model's `textInput`), and sits at the caret rectangle the engine reports, so candidate windows and screen readers attach there.
- **The engine stays the only editor.** The host cancels the proxy's `beforeinput` events and forwards them as `TextInput` and `TextDelete` input; composition events, which cannot be cancelled, become `Composition` and `CompositionEnd`, and the host restores the mirror after each composition; clipboard events become the same input, with copied text from the view model; navigation keys go to the engine as `KeyDown`. The proxy's own value is never the source of truth.
- **EditContext later.** Where supported, the EditContext API can replace the `textarea` behind the same input events; the engine would not change.

**Alternatives:** a `contenteditable` proxy: richer native selection, but browsers mutate its DOM in ways that differ between engines and are hard to cancel, and it offers nothing a plain-text proxy needs. EditContext alone: designed for exactly this, but at decision time not available in Firefox or Safari, so a fallback is needed anyway. Drawing the editing element itself (a visible `textarea` over the canvas): two renderings of the same text that never match the engine's layout.

**Consequences:** text input, composition and the clipboard work through events every target browser supports; the input method draws its candidate window at the caret; screen readers read a labeled text box. The mirror costs one copy of the node's content per change in the main thread. Composition text is applied to the document as an uncommitted preview, so it is laid out and drawn in place. The decision is confirmed when SPEC-TYP-002 T-14 passes in Chromium, Firefox and WebKit (T-0209); the manual matrix with real input methods is T-0210.

## ADR-026: Raster encoders in chromavel-imaging; the exporter registry in chromavel-engine

**Status:** Accepted · **Date:** 2026-12-20 · **Decided by:** maintainer's standing instruction, 2026-12-16 ([SPEC-EXP-001](../specifications/export/raster-export.md))

**Context:** M3.12 adds the first exporters, PNG and JPEG. The planned layout gave "importers, exporters" to `chromavel-io` ([system-overview.md](system-overview.md#repository-layout)), which was written before the crates existed. Since then `chromavel-io` has become the project container and the clipboard envelope: it depends on `chromavel-core` and on no codec. `chromavel-imaging` holds the decoders, the `image` crate and the PNG encoder of the clipboard's picture. Registries are created with the session in `chromavel-engine`, and an exporter's options schema is a `ParamSchema`, a protocol type of that crate, which `chromavel-io` may not depend on ([crate dependency rules](system-overview.md#crate-dependency-rules)). Encoding must run as a job outside the engine's thread, by the function that already runs jobs, `chromavel_engine::jobs::run` (ADR-023).

**Decision:**

- **Raster encoders live in `chromavel-imaging`:** PNG on the `png` crate, used directly for the `sRGB` chunk and the compression levels, and JPEG on `jpeg-encoder`, because the `image` crate's JPEG encoder always subsamples chroma 4:2:2. Both crates are MIT OR Apache-2.0 and pure Rust. They are functions from premultiplied pixels and options to bytes, with no knowledge of documents.
- **The `Exporter` trait, the exporter registry and the built-in exporters live in `chromavel-engine`.** An exporter pairs an options schema with an encoder; the session's export task and the `EncodeImage` job find it through the registry.
- **`chromavel-io` is not involved in raster export.** It stays the home of the `.chromavel` container and the clipboard envelope. Where the writers of document formats (SVG, PDF) live is decided with their specifications (M7.3, M7.4); they will register as exporters in the same registry.
- **`chromavel-core` gains nothing:** no I/O and no codec.

**Alternatives:** the exporters in `chromavel-io` as planned (it would need the codecs, or a dependency on `chromavel-imaging`, and could not name `ParamSchema` without a dependency on the engine, which the rules forbid; the trait would have to move down with a schema type of its own). A new `chromavel-export` crate (a boundary with nothing on the other side yet: two small exporters and a trait). The browser's encoders, `canvas.toBlob` and `convertToBlob` (a second implementation whose bytes and quality scale differ from the native build's, against ADR-001 and NFR-23).

**Consequences:** the direction of dependencies does not change (`chromavel-engine` already depends on `chromavel-imaging`, ADR-023), and `just deps-check` needs no new rule. `jpeg-encoder` is a new dependency and adds to the WebAssembly binary, which every worker loads. The crate tables and the repository layout are corrected with this record. A plugin exporter (Phase 12) registers with the engine as built-in ones do.

## ADR-027: Adjustment definitions and their registry in chromavel-render

**Status:** Accepted · **Date:** 2026-12-20 · **Decided by:** maintainer's standing instruction, 2026-12-16 ([SPEC-IMG-001](../specifications/image-processing/adjustment-pipeline.md))

**Context:** M4.1 adds the adjustment extension point. The planned layout put the adjustment registry with the other registries in `chromavel-engine` ([rust-engine-architecture.md](rust-engine-architecture.md#registries)) and the pipeline in `chromavel-render`. But the renderer needs every definition while it draws (its shader function, working space, identity test and uniform values), and `chromavel-render` may not depend on `chromavel-engine` ([crate dependency rules](system-overview.md#crate-dependency-rules)). The engine needs the same definitions to validate commands and to describe parameters to the properties panel, and it already depends on the renderer.

**Decision:**

- **The `AdjustmentDef` trait and `AdjustmentRegistry` live in `chromavel_render::adjust`**, with the built-in definitions and their WGSL. A definition describes its parameters with plain numbers (range, default, step, precision, unit) and knows no protocol type.
- **The session owns the registry**, created with the built-in definitions when the session starts, as every registry is; it lends it to the renderer in each `RenderRequest`, as it lends the typesetter. The renderer keeps only what it derives from it (compiled pipelines).
- **The engine exposes the definitions:** it validates the adjustment commands against them, answers `ListAdjustments`, and registers one parameter set per definition, mapping the definition's parameters to `ParamSchema`.
- **`chromavel-core` holds the stack as plain data** (`AdjustmentInstance`: an ID, a flag and JSON parameters) and validates its structure only. It gains no registry.

**Alternatives:** the trait in `chromavel-engine` with a second, renderer-side trait that the engine adapts each definition to (two descriptions of one adjustment that must agree, for no gain). The trait in `chromavel-core` (the core would hold shader sources and a GPU-facing contract, against its rule of no GPU knowledge). A new crate below both for the definitions (a boundary for one trait and, in the MVP, six small definitions).

**Consequences:** the direction of dependencies does not change, and `just deps-check` needs no new rule. A plugin adjustment (Phase 12) registers with the session as a built-in one does. The `Registries` sketch in the engine architecture names where the type lives.

## ADR-028: Guides are page data with their own ops

**Status:** Accepted · **Date:** 2026-12-20 · **Decided by:** maintainer's standing instruction, 2026-12-16 ([SPEC-EDT-011](../specifications/editor/rulers-guides-snapping.md))

**Context:** M3.13 adds guides, which the phase file makes document data: they are saved with the design and, later, shared between the people who edit it. The document model has no place for them, the op set has no op that reaches them, and both change only through a record here. Two shapes were possible: the page's list of guides as one more page property, replaced whole by `SetPageProps` through `PagePatch`, or guides as addressable things with ops of their own. The first is how the adjustment stack of an image changes (`ImagePatch.adjustments`), and it is recorded as debt there ([TD-51](../tasks/technical-debt.md)) because two people who change the stack at the same time overwrite each other. The same milestone also needs to know which of "shown", "locked" and "snapped to" belong to the file.

**Decision:**

- **A page holds an ordered list of guides**, `Page.guides` in `chromavel-core`: each a `GuideId` (128-bit, from the `IdGenerator`), an axis (`horizontal` or `vertical`) and a position in page units. At most 1,000 per page; validation gains invariant I-13.
- **Three ops change them**, each naming the page and the guide by ID: `InsertGuide { page, guide, index }`, `RemoveGuide { page, id }` and `SetGuideProps { page, id, patch }`, with `GuidePatch` holding the position. Each has an exact inverse, reports a page change with the new mask bit `GUIDES`, and has a defined outcome in tolerant mode ([SPEC-COL-001](../specifications/collaboration/collaboration-readiness.md) FR-8). They are additive in op format version 1: no op is persisted or sent yet, and a reader that does not know a kind rejects the whole transaction.
- **The file format gains the page member `guides`**, omitted when empty and read as empty when absent, within `format_version` 1 ([file format compatibility](../development/release-strategy.md#file-format-compatibility), rule 2). A guide object keeps unknown members, so that a per-guide property can be added later without a version.
- **Only the guides themselves are document data.** Whether guides, grids and rulers are shown, whether guides are locked, the unit, the grid's spacing and what snapping uses are editor state in the session (the view options), remembered per device by the interface, as [rust-engine-architecture.md](rust-engine-architecture.md#session) already lists guide visibility.

**Alternatives:** the list replaced whole through `PagePatch` (no new op, but concurrent additions overwrite each other, every preview of a guide drag carries the whole list, and the debt of TD-51 is taken a second time on data that is added to far more often than an adjustment stack). Guides as nodes of a new kind (they would enter the layer tree, hit testing, bounds, the clipboard and export, each of which would then have to leave them out). Guides as extension data of the page (no validation, no typed ops, and nothing a second build could rely on). Lock and visibility in the file (one person hiding the guides would hide them for everyone, and looking at a design would change it).

**Consequences:** guides are undoable, saved and ready to synchronize like every other document change, and two people can add guides to one page at once. The op set grows by three kinds and the change mask by one bit; view models and the overlay react to `GUIDES`, and the renderer's content does not. The insert's index is a list position of the kind [OQ-18](open-questions.md#oq-18-child-ordering-representation) will revisit with child order. SPEC-ENG-001, SPEC-ENG-002, SPEC-ENG-004 and SPEC-COL-001 are amended by the task that builds the ops (T-0256), as the adjustment stack's were.
