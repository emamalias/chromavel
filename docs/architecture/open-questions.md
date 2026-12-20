# Open Questions

Unresolved decisions and planned investigations. **This is the source of truth for what is not yet decided.** When a question is resolved, record the outcome as an ADR in [technical-decisions.md](technical-decisions.md), mark it resolved here with a link, and update affected documents.

Do not silently resolve one of these while implementing a feature. Raise it, decide it, document it.

## Index

| ID | Question | Decide by | Blocks |
| --- | --- | --- | --- |
| [OQ-01](#oq-01-project-license) | Project license | **Resolved: MIT** | — |
| [OQ-02](#oq-02-vector-rasterizer) | Vector rasterizer | **Resolved: `vello_cpu`** | — |
| [OQ-03](#oq-03-text-stack) | Text stack | **Resolved: Parley and Skrifa** | — |
| [OQ-04](#oq-04-input-latency-through-the-worker) | Input latency through the worker | **Resolved: the worker stands** | — |
| [OQ-05](#oq-05-webassembly-binary-size) | WebAssembly binary size | Measured in M1.4; tracked on every pull request | Load time |
| [OQ-06](#oq-06-float-render-targets-on-webgl2) | Float render targets on WebGL2 | **Resolved: float where renderable, 8-bit with dithering otherwise** | — |
| [OQ-07](#oq-07-type-generation-for-the-bridge) | Type generation for the bridge | **Resolved: ts-rs, structured clone** | — |
| [OQ-08](#oq-08-large-image-strategy) | Large image strategy | M4.1, M8.1 | Photo editing |
| [OQ-09](#oq-09-color-management-beyond-srgb) | Color management beyond sRGB | Before v1.0 format freeze | Print, wide gamut |
| [OQ-10](#oq-10-collaboration-model) | Collaboration model | M9.1 | Real-time editing |
| [OQ-11](#oq-11-plugin-runtime) | Plugin runtime | M12.2 | Plugins |
| [OQ-12](#oq-12-boolean-path-operations) | Boolean path operations library | M5.4 | Boolean operations |
| [OQ-13](#oq-13-pdf-library) | PDF library | M7.4 | PDF export |
| [OQ-14](#oq-14-lossy-webp-encoding) | Lossy WebP encoding | M7.1 | WebP export |
| [OQ-15](#oq-15-font-embedding-in-project-files) | Font embedding in project files | M5.6 | Portability |
| [OQ-16](#oq-16-font-catalog-hosting) | Font catalog hosting | M5.6 | Font catalog |
| [OQ-17](#oq-17-browser-storage-limits) | Browser storage limits | **Resolved: measured; OPFS with moved partial files, Web Locks** | — |
| [OQ-18](#oq-18-child-ordering-representation) | Child ordering representation | M9.1 | Collaboration |
| [OQ-19](#oq-19-desktop-webview-gpu-support) | Desktop webview GPU support | M12.4 | Desktop |
| [OQ-20](#oq-20-local-ai-model-licensing) | Local AI model licensing | M10.2 | AI features |
| [OQ-21](#oq-21-contribution-agreement) | Contribution agreement | **Resolved: DCO** | — |
| [OQ-22](#oq-22-product-name-clearance) | Product name clearance | **Resolved: renamed to Chromavel** | — |
| [OQ-23](#oq-23-text-input-and-ime-proxy) | Text input and IME proxy | **Resolved: hidden `textarea` proxy** | — |
| [OQ-24](#oq-24-layout-constraints-for-resize) | Layout constraints for resize | After v1.0 | Magic resize |

---

## OQ-01: Project license

**Resolved 2026-12-15:** MIT for the whole project, decided by the project owner. Recorded as [ADR-019](technical-decisions.md#adr-019-mit-license-for-the-whole-project). The analysis below is kept for the record.

**Why it matters:** determines which dependencies are usable, whether GPL code may be studied or reused, and whether third parties may run closed hosted forks.

| Option | Effect |
| --- | --- |
| Apache-2.0 (or MIT OR Apache-2.0) for everything | Maximum adoption and embedding; matches the Rust ecosystem; permits closed forks and competing hosted services |
| AGPL-3.0 for everything | Hosted forks must publish changes; discourages commercial embedding of the engine and some corporate contributors |
| Split: engine crates permissive, application and server AGPL-3.0 | Engine is embeddable; the product is protected; more complex to explain and enforce |
| MPL-2.0 | File-level copyleft; middle ground used by Penpot |

**Recommendation:** Apache-2.0 for the engine crates in every case. Choose between Apache-2.0 and AGPL-3.0 for the application and server based on whether protection against closed hosted forks matters to the project owner. This is a business decision for the owner, not an engineering one.

**Owner:** project owner.

## OQ-02: Vector rasterizer

**Resolved 2026-12-16:** `vello_cpu`, with curves flattened by the adapter, after the T-0048 spike, under the maintainer's standing instruction of 2026-12-16. Recorded as [ADR-024](technical-decisions.md#adr-024-vello_cpu-as-the-vector-rasterizer) with the measurements; ADR-004 is accepted. The question as planned is kept below for the record.

**Why it matters:** quality and speed of all shapes and text; see [ADR-004](technical-decisions.md#adr-004-vector-and-text-content-rasterized-into-cached-textures).

**Options:** `tiny-skia` (mature, stable, CPU, development has slowed); `vello_cpu` (newer, actively developed, same team as the text stack); `vello_hybrid` (GPU-assisted, targets WebGL2-class hardware, least mature).

**Investigation (M2.6):** benchmark fill, stroke, gradients and glyph runs on native and WebAssembly with SIMD; compare output quality, binary size and API stability; confirm license.

**Default if the spike is inconclusive:** `tiny-skia`, because stability matters more than speed for the MVP and the trait boundary allows replacement.

## OQ-03: Text stack

**Resolved 2026-12-16:** Parley 0.14 with Skrifa 0.50, system fonts off, monochrome emoji, after the T-0050 spike, under the maintainer's standing instruction of 2026-12-16. ADR-010 is accepted with the measurements ([spike report](technical-decisions.md#spike-report-m27-2026-12-16)); color emoji are [KL-23](../tasks/known-limitations.md#kl-23--emoji-are-drawn-in-one-color). The question as planned is kept below for the record.

**Why it matters:** see [ADR-010](technical-decisions.md#adr-010-text-stack).

**Options:** Parley with Skrifa; `cosmic-text`.

**Investigation (M2.7):** lay out the test corpus (Latin, Arabic, Hebrew, Devanagari, CJK, emoji, mixed direction); verify line breaking, fallback, hit testing and caret geometry APIs; measure binary size and layout time for a 5,000-character paragraph.

**Related unknown:** color emoji fonts (bitmap and layered color glyph formats) need explicit support in the glyph renderer; scope it during the spike and record unsupported formats in [known-limitations.md](../tasks/known-limitations.md).

## OQ-04: Input latency through the worker

**Resolved 2026-12-17:** input to screen within 40 ms at the 95th percentile in Chromium and 34 ms in Firefox on Linux (NFR-02: 50 ms), measured in T-0023 under the maintainer's standing instruction of 2026-12-16. ADR-005 is accepted ([latency report](technical-decisions.md#latency-report-m31-2026-12-17)); Safari and the reference laptop follow in T-0107 and T-0091. The question as planned is kept below for the record.

**Why it matters:** [ADR-005](technical-decisions.md#adr-005-engine-in-a-dedicated-worker-single-threaded) adds a message hop between pointer events and rendering.

**Investigation (M3.1):** measure pointer-to-present latency for dragging on the reference laptop in each browser. Evaluate coalesced pointer events, sending raw events without waiting for React, and whether pointer events can be delivered to the worker more directly.

**Fallback if the target (NFR-02) cannot be met:** run the engine on the main thread and move only heavy jobs to workers. The bridge protocol stays identical, so this is a deployment change rather than a redesign.

## OQ-05: WebAssembly binary size

**Why it matters:** load time (NFR-10). `wgpu`, shader translation, text layout and codecs are all large.

**Investigation (M1.4, then tracked continuously):** measure the spike binary; apply size optimization (`opt-level`, link-time optimization, `wasm-opt`, removing unused `wgpu` backends and features, panic strategy); evaluate lazy-loading codecs and rarely used features as separate modules.

**Baseline (M1.3, before rendering):** the release engine is 124.2 KiB raw and 44.1 kB with Brotli (`just size-check`; CI reports the change on every pull request).

**Measured (M1.4 spike, `wgpu` 31.0.1, release profile, `wasm-opt -Oz`):**

| Build | Raw | Brotli |
| --- | --- | --- |
| M1.3 baseline, no renderer | 124.2 KiB | 44.1 kB |
| Spike, WebGPU and WebGL2 backends (shipped) | 2,067.2 KiB | 647.5 KiB |
| Spike, WebGPU backend only | 266.6 KiB | 91.4 KiB |
| Spike, WebGL2 backend only | 1,982.7 KiB | 625.7 KiB |

The WebGL2 fallback (`wgpu-core`, the GLES backend and `naga`'s WGSL-to-GLSL translation) is about 85 % of the binary; the WebGPU path adds about 47 KiB, because the browser compiles WGSL itself.

**Decision (M1.4):** no action; both backends stay in one module, at about a fifth of the 3 MB trigger. If the trigger approaches, the first measure is to load the WebGL2 backend only on devices without WebGPU (a second engine build chosen at start-up, or a separately loaded module), which would save about 556 KiB compressed on WebGPU devices. Tracking continues on every pull request.

**Trigger for action:** compressed size over 3 MB.

## OQ-06: Float render targets on WebGL2

**Why it matters:** [ADR-009](technical-decisions.md#adr-009-color-pipeline) wants 16-bit float intermediates; on WebGL2 this depends on an extension.

**Investigation (M1.4):** check availability through `wgpu` on the WebGL2 backend across target browsers and devices.

**Default if unavailable on a device:** fall back to 8-bit intermediates with dithering on that device and note the quality difference in [known-limitations.md](../tasks/known-limitations.md). Export remains correct if the export path can use float targets; otherwise the same limitation applies.

**Measured (M1.4):** `Rgba16Float` was renderable and blendable in every configuration tested: Chromium's WebGL2 on ANGLE (Vulkan, AMD) and on SwiftShader, Firefox's WebGL2 (AMD), and WebGPU in Chromium and Firefox. The 8-bit fallback, forced with `?intermediate=unorm8`, renders the spike scene within one code value of the float path ([spike report](technical-decisions.md#spike-report-m14-2026-12-15)). Mobile and older GPUs are not yet measured ([T-0107](../tasks/backlog.md)).

**Decision (M1.4):** the default above is the rule: an intermediate target is `Rgba16Float` when the adapter reports the format renderable and blendable, otherwise `Rgba8Unorm`, with dithering when writing 8-bit output. A known limitation is added when a supported device is found without float targets. Recorded in [ADR-009](technical-decisions.md#adr-009-color-pipeline).

## OQ-07: Type generation for the bridge

**Resolved 2026-12-15:** `ts-rs`, with structured-clone objects on the wire, after the T-0022 spike. Recorded as [ADR-022](technical-decisions.md#adr-022-bridge-types-generated-with-ts-rs-sent-as-structured-clone-objects). The question as planned is kept below for the record.

**Why it matters:** [ADR-006](technical-decisions.md#adr-006-typed-message-bridge-between-ui-and-engine) requires TypeScript types generated from Rust.

**Options:** `ts-rs`, `specta`, `tsify`; serialization through `serde-wasm-bindgen` into structured-clone objects versus JSON strings versus a binary format.

**Investigation (M1.3):** generate types for a representative command set including tagged enums; measure message cost for a 1,000-node layer tree patch. **Default:** `ts-rs` with `serde-wasm-bindgen`.

## OQ-08: Large image strategy

**Why it matters:** WebAssembly has a 4 GB address space; GPUs limit texture dimensions (commonly 8,192 or 16,384 px); a 100 MP photo is 400 MB uncompressed at 8 bits.

**Plan:** MVP caps the longest side at 8,192 px and downsamples on import ([NFR-32](../product/non-functional-requirements.md#memory-and-limits)). Later: tiled textures and mip pyramids, keeping the original compressed bytes as the asset and decoding regions on demand.

**Investigation (M4.1 for proxies, M8.1 for tiles):** memory profile of decode paths; whether the decoded original must live in the WebAssembly heap or can live only on the GPU; behavior on GPU memory pressure.

**M4.1 (2026-12-20):** the adjustment pipeline adds no copy of an image in the WebAssembly heap: it runs on the GPU from the asset's mip chain, on the level the screen or the export needs, and an adjusted result is at most 4,096 texels on a side (64 MiB), by visible region above that ([SPEC-IMG-001](../specifications/image-processing/adjustment-pipeline.md) FR-19). Results are counted in the content cache's budget. Still open: where the decoded original lives, and behavior under GPU memory pressure (M8.1).

## OQ-09: Color management beyond sRGB

**Why it matters:** print (CMYK), wide-gamut displays (Display P3), embedded ICC profiles in photos, and high bit depth all affect the file format and every pipeline stage.

**Current position:** sRGB only. Images with other embedded profiles are converted to sRGB on import (requires a color management module such as `moxcms`; if absent in the MVP, the profile is ignored and a warning is shown).

**Must decide before the v1.0 format freeze:** which fields the format reserves (document color space, per-asset profile, bit depth), and whether Display P3 working space is supported in 1.x.

## OQ-10: Collaboration model

**Why it matters:** determines the sync protocol, server responsibilities and undo semantics.

| Option | Notes |
| --- | --- |
| Server-authoritative, property-level last-writer-wins with ordered child positions (the Figma approach) | Simple, predictable, needs an online server; offline edits rebase on reconnect |
| CRDT library (`loro`, `yrs`, `automerge`) | Offline-first merges, peer-to-peer possible; larger documents, tree-move semantics and integration with the existing op model need care |

**Current position:** the document model is kept compatible with both ([SPEC-COL-001](../specifications/collaboration/collaboration-readiness.md)). **Leaning:** server-authoritative property-level sync, because the product already has a server at that point and the model maps directly onto existing ops.

**Decide by:** M9.1 prototype.

## OQ-11: Plugin runtime

**Why it matters:** safety, performance and developer experience of third-party code.

**Options:** WebAssembly component model with interface definitions, hosted by `wasmtime` natively and transpiled with `jco` for browsers; plain WebAssembly modules with a hand-written interface; JavaScript in a sandboxed realm.

**Unknowns:** browser support for the component model is indirect; cost of calls across the plugin boundary; how plugin modules reach the engine worker; resource limits (memory, time) in the browser.

**Decide by:** M12.2 prototype.

## OQ-12: Boolean path operations

**Options:** `i_overlay`; boolean operations in the Linebender ecosystem if available by then; porting an established algorithm.

**Requirements:** union, subtract, intersect, exclude on curved paths with correct winding and no degenerate output. **Unknown:** whether to keep curves or flatten to polylines and refit. **Decide by:** M5.4.

## OQ-13: PDF library

**Options:** `krilla` (high level, handles fonts and color), `pdf-writer` (low level).

**Requirements:** vector text with embedded subset fonts, vector paths and gradients, images, transparency; raster fallback for unsupported effects. **Unknown:** PDF/X and CMYK output depend on OQ-09. **Decide by:** M7.4.

## OQ-14: Lossy WebP encoding

**Why it matters:** mature pure-Rust WebP encoding is lossless only; lossy encoding relies on the C library `libwebp`.

**Options:** use the browser's encoder through the host (canvas or WebCodecs) in the web build and `libwebp` natively; compile `libwebp` to WebAssembly; ship lossless only.

**Risk:** browser and native encoders differ, so byte-identical output across platforms is impossible; only visual equivalence can be tested. **Decide by:** M7.1.

## OQ-15: Font embedding in project files

**Why it matters:** portability ([PR-10](../product/product-requirements.md#projects-and-data)) versus font licenses.

**Proposal:** embed font files used by the document in the `.chromavel` container when the font's embedding permissions allow it; otherwise store the font identity and fall back with a notice when missing. Bundled and catalog fonts are referenced by identity, not embedded. **Decide by:** M5.6.

## OQ-16: Font catalog hosting

**Why it matters:** loading fonts from Google's servers discloses user IP addresses to a third party, which conflicts with privacy requirements and has been ruled unlawful without consent in at least one European jurisdiction.

**Proposal:** build a catalog from the openly licensed font repository, host the files with the application (hosted service and self-hosted alike), and let operators choose the subset. **Unknowns:** storage size of the full catalog, update process, subsetting. **Decide by:** M5.6.

## OQ-17: Browser storage limits

**Resolved 2026-12-19:** measured for T-0065 under the maintainer's standing instruction of 2026-12-16, and designed on in [SPEC-EDT-009](../specifications/editor/project-lifecycle.md). No ADR was needed: the choices lie inside the browser host and change no crate boundary, format or protocol. The table of what users can expect per browser is in [KL-03](../tasks/known-limitations.md#kl-03--browser-storage-is-not-a-backup). The question as planned is kept below for the record.

Measured on Linux with Playwright 1.65.1, headless, each run in a fresh context (a new profile) on a secure origin, in Chromium 159.0.8154.6 and Firefox 159.0:

| Question | Chromium | Firefox |
| --- | --- | --- |
| Quota of an empty profile (`navigator.storage.estimate()`) | 10,737,418,240 bytes (10 GiB); grows with the disk | 1,634,915,123 bytes (about 1.6 GB), its limit for one site's best-effort storage |
| Usage after writing 64 MiB to OPFS | The 64 MiB are reported (`usageDetails.fileSystem`) | The 64 MiB are reported |
| `navigator.storage.persisted()` at first | `false` | `false` |
| `navigator.storage.persist()` | Resolves `false` at once, without asking; granted only by the browser's own heuristics (engagement, an installed application, a bookmark) | Asks the user; the promise stays pending until the answer (never resolved within 3 s headless) |
| OPFS from a dedicated worker: `createSyncAccessHandle` | Works; a second handle on the same file fails with `NoModificationAllowedError` | The same |
| `FileSystemFileHandle.move(name)`, on the page and in workers | Exists; moving onto an existing name replaces it (the destination held the source's content) | The same |
| Web Locks (`navigator.locks`) | `ifAvailable` gives `null` while another holder has the lock; `steal` takes it, and the earlier holder's request rejects with `AbortError` | The same |
| `BroadcastChannel` | Works | Works |
| File System Access pickers (`showSaveFilePicker`, `showOpenFilePicker`) | Exist | Absent: download and file input instead |

Outcome: projects are stored in OPFS and indexed in IndexedDB; a save writes a flushed partial file and moves it into place; one Web Lock per open project, with a save sequence in the index as a second line; persistence is requested at the first creation or import and never awaited; quota exhaustion shows a banner with a download, and is tested by fault injection rather than by filling a disk. Safari could not be measured (no macOS device): its documented behavior (OPFS with synchronous access handles in workers, Web Locks, no file pickers, script-written storage removed after seven days without a visit unless the site is installed) is marked unverified in KL-03 and is checked when WebKit runs in CI again (T-0215).

**Why it matters:** local-first projects depend on OPFS and IndexedDB quotas and eviction behavior, which differ by browser, particularly Safari.

**Investigation (M3.11):** measure quotas; request persistent storage; define behavior on quota exhaustion; confirm OPFS access from workers in all target browsers.

## OQ-18: Child ordering representation

**Why it matters:** ordered child arrays are simple; concurrent reordering in collaboration is easier with fractional position keys.

**Current position:** ordered arrays in memory and in file format version 1; ops address positions by index. Migrating to position keys is a format migration plus an op change, recorded as [TD-02](../tasks/technical-debt.md). **Decide by:** M9.1.

## OQ-19: Desktop webview GPU support

**Why it matters:** Tauri uses the system webview; GPU API availability and performance vary, and Linux webviews are the weakest.

**Investigation (M12.4):** test the web build in each platform webview. **Fallbacks:** Electron for affected platforms, or a native rendering surface.

## OQ-20: Local AI model licensing

**Why it matters:** several widely used segmentation and upscaling models are restricted to non-commercial use, which is incompatible with an open-source product others may operate commercially.

**Action (M10.2):** select models with permissive licenses for weights as well as code; record each model's license and source; allow operators to substitute their own.

## OQ-21: Contribution agreement

**Resolved 2026-12-15:** Developer Certificate of Origin sign-off, decided by the project owner. Recorded as [ADR-021](technical-decisions.md#adr-021-developer-certificate-of-origin-for-contributions). The analysis below is kept for the record.

**Options:** Developer Certificate of Origin sign-off (lightweight; the project cannot relicense without contributor consent); contributor license agreement (allows relicensing or dual licensing; deters some contributors).

**Recommendation:** DCO unless the owner intends to dual-license. Tied to OQ-01.

## OQ-22: Product name clearance

**Resolved 2026-12-15:** the project was renamed from "Prismora" to **Chromavel** by the project owner, before any code or packages existed. Recorded as [ADR-020](technical-decisions.md#adr-020-project-name-chromavel).


**Why it mattered:** a name that collides with an existing product in the same field causes confusion, blocks package names and domains, and can force a rename after release.

**Check of the original name "Prismora", 2026-12-15** (package registries, GitHub, domains, app stores and web search; no official trademark register was queried directly):

| Area | Finding |
| --- | --- |
| npm | Unscoped `prismora` is free. The **`@prismora` scope is taken**: `@prismora/elements`, `@prismora/cli`, `@prismora/icons`, `@prismora/fonts`, `@prismora/mcp` and `create-prismora`, all first published 2026-12-03 or later by one maintainer, MIT, about 2,300 downloads of `@prismora/elements` in the week of 2026-12-07 |
| Same-field project | Those packages belong to **"Prismora", an open-source design system** (web components, themes, icons, fonts) at `prismora.design`, repository `axxra/prismora`. It is new (created 2026-12-03) but it is open-source design tooling under the same name and the same license |
| crates.io, PyPI | `prismora` and `prismora-*` crate names are free; `prismora` is free on PyPI |
| GitHub | User `prismora` is taken (inactive since 2022). About 55 repositories use the name, including an AI image-editing app, games, and a "Prismora AI" organization |
| Docker Hub | User `prismora` is taken |
| Domains | `.com` (a membership community), `.app` (an AI product-engineering company), `.design` (the design system), `.ai`, `.dev`, `.org`, `.net` are registered; `.io` was in its redemption period and may become available |
| App stores | Three "Prismora" puzzle games on the Apple App Store |
| Trademarks | No "PRISMORA" filing surfaced in web search of trademark aggregators. Similar marks exist in unrelated classes: PRISORA (US, class 9 electronics, pending), PRIZMORA (US, furniture), PRIMORA (UK). This is not a clearance: USPTO, EUIPO and WIPO must be searched directly, and unregistered use can also create rights |

**Why "Prismora" was dropped:** no registered trademark was found, but the name was crowded and one existing user was an open-source design project that already held the natural npm scope and the `.design` domain.

**Check of "Chromavel", 2026-12-15:**

| Area | Finding |
| --- | --- |
| crates.io, npm, PyPI, Docker Hub | `chromavel` free on all four; `chromavel-core` free on crates.io; no npm packages under an `@chromavel` scope |
| GitHub | No user or organization named `chromavel`; no repositories using the name |
| Domains | `.com`, `.net`, `.app`, `.dev`, `.io`, `.design` and `.ai` unregistered at the time of the check; `.org` could not be verified |
| App stores, web | No product found; the nearest match is "Chromasvelt", a food supplement |
| Trademarks | Nothing surfaced in web search. No official register was queried directly |

**Still to do (project owner):** search USPTO, EUIPO and WIPO directly before the first public release; register the domain, the npm organization and the crate names when M1.1 starts, since none of them is reserved yet.

## OQ-23: Text input and IME proxy

**Why it matters:** the engine draws text itself, but composition input (IME), mobile keyboards, spellcheck and accessibility expect a DOM editing element.

**Options:** hidden `textarea` positioned at the caret; `contenteditable` proxy; the EditContext API where supported with a fallback.

**Investigation (M3.6):** composition events for Japanese, Chinese and Korean input in each browser; mobile keyboards; caret position reporting for IME candidate windows. **Default:** hidden `textarea` positioned at the caret.

**Approach chosen (2026-12-17):** the default, as specified in [SPEC-EDT-003](../specifications/editor/tool-system.md#5-architecture-considerations) section 5: a hidden `textarea` proxy at the caret rectangle the engine reports, forwarding `TextInput`, `Composition` and `CompositionEnd` input; EditContext may replace it later behind the same events. The question stays open until the SPEC-TYP-002 prototype (M3.6) confirms it across browsers. **2026-12-18:** [SPEC-TYP-002](../specifications/typography/text-editing.md) specifies the proxy and [ADR-025](technical-decisions.md#adr-025-text-input-through-a-hidden-textarea-proxy) records it as Proposed; it is accepted when SPEC-TYP-002 T-14 passes in the three browsers (T-0209).

**Resolved 2026-12-18:** the proxy in `apps/web/src/editor/text-proxy.ts` passes SPEC-TYP-002 T-13 – T-15 in Chromium, Firefox and WebKit, and T-16 where the engine worker has graphics, with composition driven through the DevTools protocol in Chromium and by composition events elsewhere; ADR-025 is accepted. Real input methods typed by a person (T-17) are T-0210.

## OQ-24: Layout constraints for resize

**Why it matters:** resizing a design to another format (a headline Canva feature) and responsive templates need constraints or layout rules in the document model.

**Current position:** not planned before 1.0. The node model should not preclude a per-node `constraints` property. Revisit after v1.0 together with template evolution.
