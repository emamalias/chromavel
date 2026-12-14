# Performance Guidelines

How Chromavel stays fast: where the budgets are defined, how each frame's time is spent, how to measure, and the rules for performance-sensitive code. The targets themselves live in [non-functional-requirements.md](../product/non-functional-requirements.md) and are not repeated here beyond what is needed to explain the budgets.

## Stance

- Performance is a feature with acceptance criteria, not a later phase. Every milestone has a performance field; it is verified like any other criterion.
- **Measure first.** No optimization is merged without a benchmark or trace showing the problem and the improvement. No performance claim about a technology is accepted without the measurement the roadmap asks for.
- **Simple first, with a recorded exit.** The MVP deliberately uses simple structures (full-tree traversal, per-node text textures, JSON documents). Each is listed in [technical-debt.md](../tasks/technical-debt.md) with the trigger that says when to replace it. Replace on the trigger, not on a hunch.
- Budgets are set on the reference laptop with an integrated GPU, not on a developer workstation.

## Frame budget

The interaction target is 60 frames per second: 16.7 ms per frame ([NFR-01](../product/non-functional-requirements.md#interaction)). The browser needs part of that. The working split for the engine worker while dragging nodes in the reference document:

| Stage | Budget | Notes |
| --- | --- | --- |
| Input handling and tool logic | 1 ms | Coalesce pointer events: only the latest position per frame is processed |
| Applying ops and producing change records | 1 ms | |
| View-model diffing and posting | 1 ms | Only changed models; throttled to once per frame |
| Scene update (dirty nodes only) | 2 ms | |
| Content production (rasterizing changed vector or text) | 3 ms | Larger work is spread over frames; stale content is shown meanwhile |
| Compositing and overlay (CPU side: building passes, uploads) | 3 ms | |
| Headroom for the browser, GPU and garbage collection | 5.7 ms | |

The main thread must never have a task over 50 ms caused by Chromavel ([NFR-06](../product/non-functional-requirements.md#interaction)); React updates triggered by a view model should complete within 4 ms on average.

These numbers are starting budgets. M2.4 and M3.4 measure the real split and correct this table.

## Other budgets

| Area | Budget | Source |
| --- | --- | --- |
| WebAssembly binary (Brotli) | ≤ 3 MB | NFR-10 |
| Editor JavaScript and CSS (compressed) | ≤ 350 kB | NFR-11 |
| Cold start to interactive | ≤ 4 s | NFR-12 |
| WebAssembly heap, reference document | ≤ 600 MB | NFR-30 |
| Adjustment preview latency, 24 MP | ≤ 33 ms | NFR-03 |
| Export of the reference document | ≤ 3 s | NFR-20 |

**GPU memory.** The renderer has explicit budgets for cached content textures and for intermediate targets, chosen from the device's reported limits at startup, with defaults of 512 MB for content caches and 256 MB for intermediates on desktop-class devices and half of that when the device reports itself as low-power. Caches evict least-recently-used entries; eviction must never cause an error, only a re-render ([rendering-engine.md](../architecture/rendering-engine.md)).

## Rules for the engine

### Document and ops

- Cost of an edit is proportional to what changed, not to document size. Anything that walks the whole tree on every edit needs a justification and a debt entry ([TD-05](../tasks/technical-debt.md)).
- Derived data (world transforms, bounds, text layout) is cached per node and invalidated through change records, never recomputed speculatively.
- Undo stores inverses, not snapshots. Large payloads (pixels, long text) are shared by reference, not copied into history.
- No serialization on the interaction path. Saving serializes off the frame path, in slices or in a job.

### Rendering

- Draw only when something changed. An idle editor uses no CPU or GPU.
- Viewport-only changes (pan, zoom) re-composite cached content and never re-rasterize synchronously; sharper content arrives in following frames ([ADR-004](../architecture/technical-decisions.md#adr-004-vector-and-text-content-rasterized-into-cached-textures)).
- Cull nodes outside the viewport before any other work.
- Minimize passes and state changes: batch draws that share a pipeline; allocate an intermediate target only for groups that need isolation (opacity, blend mode, effects, masks).
- Reuse GPU resources through pools. No per-frame creation of textures, buffers, bind groups or pipelines. Pipelines are created at startup or on first use and cached.
- Texture uploads are budgeted per frame (start with 8 MB); larger uploads are split across frames.
- Shader compilation must not happen during a gesture: warm the pipelines an interaction needs when the tool is activated.
- Use mip levels so that work scales with on-screen pixels, not source pixels.

### Image processing

- Preview at screen resolution; full resolution only for export or when zoomed to it.
- Fuse per-pixel adjustments into one pass ([SPEC-IMG-001](../specifications/image-processing/adjustment-pipeline.md)); cache results per node and invalidate precisely.
- Decode images in a job worker, never on the engine thread; downscale at decode when the source exceeds limits.
- CPU pixel loops, where they exist (encoding, readback conversion), are written over slices with no bounds checks in the inner loop and are benchmarked.

### Memory

- WebAssembly memory never shrinks. Peak usage is what matters: avoid transient large allocations (for example, holding the encoded and decoded forms of an image and a copy at once).
- Transfer large buffers across the worker boundary; do not copy them ([engine bridge specification](../specifications/engine/engine-bridge.md)).
- Every cache has a byte budget, an eviction policy and a counter visible in the debug overlay.
- Respond to memory pressure and device loss by releasing caches and rebuilding ([NFR-36](../product/non-functional-requirements.md#memory-and-limits)).

### Single-threaded engine

The engine runs on one thread in the browser ([ADR-005](../architecture/technical-decisions.md#adr-005-engine-in-a-dedicated-worker-single-threaded)). Therefore:

- Any operation that can exceed about 8 ms is written as a task advanced in slices between frames, or sent to a job worker if it does not need the document.
- Long tasks report progress and are cancellable.
- Native builds may use threads for the same jobs, behind the same interface, but results must be identical.

## Rules for the web app

- The UI receives view models, not the document. Each view model is small and changes only when its content changes; components subscribe to the narrowest slice.
- Lists that can be long (layers, fonts, assets) are virtualized.
- Values that change every frame during a gesture (zoom percentage, drag readouts) are drawn by the engine overlay or written directly to the DOM, not routed through React state.
- Code-split by route and by heavy feature (export dialog, later the template browser). The engine WebAssembly is fetched in parallel with the application shell and compiled by streaming.
- Fonts, icons and thumbnails are loaded lazily and cached; no layout shift when they arrive.
- No synchronous work over a few milliseconds in event handlers; no layout thrashing (read, then write).

## Rules for the server (from Phase 6)

- Requests do bounded work; anything slower than about a second is a job ([backend-architecture.md](../architecture/backend-architecture.md#background-jobs)).
- Uploads and downloads go directly between the client and object storage through signed URLs where the deployment allows it.
- List endpoints are paginated; no unbounded queries. Every query used by a list has an index and an `EXPLAIN` checked in review.
- Server-side rendering jobs have memory, time and output-size limits per job.

## Measuring

### Tools

| Tool | Use |
| --- | --- |
| Criterion (`just bench`) | Micro-benchmarks of engine functions: op application, hit testing, layout, serialization, rasterization |
| Frame-time harness | Replays an input script against a document natively or in a browser and reports frame-time percentiles per stage |
| Engine debug overlay | Live: frame time by stage, draw calls, passes, cache sizes and hit rates, texture uploads |
| `tracing` spans with a Chrome-trace exporter | Timeline of one interaction; opened in the browser's performance panel or Perfetto |
| Browser performance panel | Main-thread long tasks, React commits, memory |
| `twiggy` and bundle analyzer | What contributes to WebAssembly and JavaScript size |
| Playwright timing | Startup and load metrics on a throttled profile |

### Method

1. State the scenario and the budget (which NFR or milestone criterion).
2. Reproduce on a release build (`--release`, production web build). Debug builds are never used for timing.
3. Measure several runs; report the median and the 95th percentile, and the machine used.
4. Find the cause with a trace before changing code.
5. Change one thing; measure again; include before and after numbers in the pull request.
6. Add or update a benchmark so that the improvement cannot silently regress.

### Standard scenarios

Kept as input scripts in the repository and run by the harness:

| Scenario | Checks |
| --- | --- |
| Pan and zoom across the reference document | NFR-01 |
| Drag 20 selected nodes | NFR-01, NFR-02 |
| Marquee over 1,000 nodes | Selection cost |
| Scrub exposure on a 24 MP image | NFR-03 |
| Type 200 characters into a text node | Text layout and rasterization cost |
| Undo and redo 100 steps | NFR-05 |
| Open the reference document | NFR-14 |
| Export the reference document | NFR-20 |
| Idle for 10 seconds | No frames drawn |

## Regression control

- **Size budgets gate every change:** CI fails when the compressed WebAssembly or editor bundle exceeds its budget, and comments the delta on every pull request.
- **Timing baselines** are stored per scenario from nightly runs on a fixed CI machine class. A change labeled `perf`, and every nightly run, is compared with the baseline; a regression beyond the noise margin (start with 10%) fails and opens a task.
- Shared CI machines are noisy and have no real GPU. They catch large regressions in CPU-side work; GPU-side performance is verified on real hardware at each milestone's acceptance and before each release, and the results are recorded in the release notes.
- When a budget is exceeded for a good reason, change the budget in the NFR document through a pull request that explains the trade; do not raise it silently in CI configuration.

## Common pitfalls

- Benchmarking a debug build, or on a workstation far above the reference laptop.
- Optimizing the engine when the time is in a React re-render, or the reverse. Trace first.
- Caches without budgets, which turn a speed problem into a memory problem.
- Reading pixels back from the GPU during interaction; readback is for export and tests.
- Rasterizing vector content at screen resolution on every zoom step instead of using scale buckets.
- Sending large view models every frame; send diffs or only what changed.
- Assuming WebGPU: the WebGL2 path is the baseline and must meet the same budgets on the reference laptop.
