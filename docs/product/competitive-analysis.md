# Competitive Analysis

This analysis informs scope and positioning. It describes products as understood at the time of writing (December 2026); verify specifics before relying on them for a decision.

## Products

### Canva

- **Positioning:** template-driven design for non-designers; very large content library; team and brand features; growing AI suite. Proprietary, cloud-only. Canva also owns the Affinity suite.
- **Strengths:** time-to-first-design, templates, resize-to-format, brand kits, collaboration, approachable UI.
- **Weaknesses:** closed format, no self-hosting, no offline, shallow photo editing, limited vector editing, cannot be extended freely.
- **Take:** the workflow (pick a size or template, drop in content, export) is the benchmark for approachability. Do not compete on content volume.

### Photopea

- **Positioning:** Photoshop-like editor in the browser, single developer, closed source, ad-supported, runs client-side.
- **Strengths:** proves a full raster editor is viable in the browser; exceptional PSD, AI, XD, Sketch and other format compatibility; familiar to Photoshop users.
- **Weaknesses:** Photoshop's complexity carried over; no design-tool workflow; closed; no collaboration; no extension model comparable to a platform.
- **Take:** validates client-side architecture. Its format compatibility is the product of years of work and is not a realistic target.

### GIMP

- **Positioning:** long-standing open-source raster editor (GPL), desktop, GEGL-based processing; version 3 brought non-destructive filters.
- **Strengths:** depth, plugin ecosystem, scripting, color management.
- **Weaknesses:** steep learning curve, dated interaction model, desktop only, slow architectural change.
- **Take:** shows that a non-destructive graph should be the foundation from the start rather than retrofitted.

### Krita

- **Positioning:** open-source digital painting (GPL), desktop; excellent brush engine, strong color management, animation.
- **Strengths:** brushes, tablet support, resource bundles, filter and fill layers.
- **Weaknesses:** painting focus; not a layout or design tool; desktop only.
- **Take:** brush-engine depth is out of scope. Its tiled raster storage and resource-bundle concepts are worth studying as ideas.

### Figma

- **Positioning:** collaborative interface design; proprietary; C++ engine compiled to WebAssembly with a custom GPU renderer; server-authoritative multiplayer.
- **Strengths:** performance, multiplayer, plugin model (sandboxed logic plus iframe UI), precision editing, components.
- **Weaknesses:** not for photo editing; closed; cloud-dependent.
- **Take:** the closest architectural precedent: a compiled engine in the browser, GPU rendering, a property-level sync model and a two-part plugin sandbox. Chromavel follows this shape with Rust.

### Inkscape

- **Positioning:** open-source vector editor (GPL), SVG as native format, desktop.
- **Strengths:** path operations, node editing, SVG fidelity, extensions.
- **Weaknesses:** performance on complex documents, desktop only, SVG-as-model limits features.
- **Take:** do not use SVG as the internal model. Import and export it well.

### Affinity Photo

- **Positioning:** professional raster editor, proprietary, desktop and iPad; fast, fully non-destructive (live filters, adjustment layers), now part of Canva.
- **Strengths:** performance, non-destructive depth, polished UX for professionals.
- **Weaknesses:** closed, no web version, not approachable for non-designers.
- **Take:** the quality bar for non-destructive editing and responsiveness.

### Also relevant

| Project | Why it matters |
| --- | --- |
| **Penpot** (open source) | Open-source design tool with self-hosting; has been moving its renderer to Rust and WebAssembly. Confirms demand for open design tooling and the viability of the stack. UI-design focus leaves the Canva-style space open. |
| **Graphite** (open source, Rust) | Node-based graphics editor in Rust and WebAssembly under a permissive license. The most relevant reference codebase for architecture ideas. |
| **Polotno**, **Fabric.js**, **Konva** | JavaScript canvas frameworks used to build Canva-like editors. Fast to start but tie the document model to the browser and to JavaScript, which conflicts with a portable Rust engine. |

## Feature comparison

| Capability | Canva | Photopea | GIMP | Krita | Figma | Inkscape | Affinity Photo | Chromavel target |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Templates | ●●● | ○ | ○ | ○ | ●● | ○ | ○ | ●● by v0.4 |
| Layout and artboards | ●●● | ● | ○ | ○ | ●●● | ●● | ● | ●●● |
| Photo adjustments | ● | ●●● | ●●● | ●● | ○ | ○ | ●●● | ●● by v0.2 |
| Non-destructive editing | ●● | ●● | ●● | ●● | ●●● | ●● | ●●● | ●●● |
| Pixel tools | ○ | ●●● | ●●● | ●●● | ○ | ○ | ●●● | ●● by v1.0 |
| Vector editing | ● | ●● | ● | ● | ●●● | ●●● | ● | ●● by v0.3 |
| Typography | ●● | ●● | ● | ● | ●●● | ●● | ●● | ●● by v0.3 |
| Real-time collaboration | ●●● | ○ | ○ | ○ | ●●● | ○ | ○ | ●● after 1.0 |
| Plugins | ●● | ● | ●●● | ●● | ●●● | ●● | ● | ●● after 1.0 |
| Web-native | ●●● | ●●● | ○ | ○ | ●●● | ○ | ○ | ●●● |
| Open source | ○ | ○ | ●●● | ●●● | ○ | ●●● | ○ | ●●● |
| Self-hosting | ○ | ● | n/a | n/a | ○ | n/a | n/a | ●●● |
| Headless automation | ● | ● | ●● | ● | ●● | ●● | ○ | ●●● |

○ none · ● basic · ●● good · ●●● leading

## Features worth implementing

| Feature | Seen in | Why |
| --- | --- | --- |
| Start from a size preset or template | Canva | Shortest path to a result |
| Non-destructive adjustments and adjustment layers | Affinity, Photopea | Core promise; cheap when designed in from the start |
| Engine-drawn selection, snapping and smart guides | Figma | Precision and feel |
| Image-in-shape frames with drag-to-replace | Canva, Figma | Makes templates work |
| Property-level document ops | Figma | Enables undo, collaboration and plugins with one mechanism |
| Sandboxed plugins with separate UI | Figma | Safety and stability |
| Command palette, keyboard-first operation | Figma, modern editors | Speed and accessibility |
| Resize a design to another format | Canva | High value for social content; needs layout constraints (post-1.0 candidate) |
| Batch generation from data | Canva (bulk create), design APIs | Natural fit for a headless engine |
| Brand kits (colors, fonts, logos per workspace) | Canva | Team value with modest engineering |

## Features to defer or avoid

| Feature | Decision | Reason |
| --- | --- | --- |
| Full PSD fidelity | Avoid | See [PSD feasibility](#psd-feasibility) |
| Components, auto-layout, prototyping | Out of scope | Figma's territory; large and unrelated to the core promise |
| Advanced brush engines | Out of scope | Krita's territory |
| CMYK, spot colors, prepress | Defer past 1.0 | Requires end-to-end color management ([OQ-09](../architecture/open-questions.md#oq-09-color-management-beyond-srgb)) |
| RAW development | Defer | Large domain; evaluate as an importer plugin |
| Video editing | Phase 11 | Different performance and codec problems |
| Own stock library or marketplace | Avoid | Operational, legal and content burden |
| Mobile native apps | Avoid for now | Web first |
| HDR and high-bit-depth documents | Defer | Affects every pipeline stage; keep the door open in the data model |

## Open-source libraries that can accelerate development

Candidates only. Each must pass the checks in [development-guidelines.md](../development/development-guidelines.md#adding-a-dependency) (license, maintenance, WebAssembly support, binary size) at adoption time. Decisions are recorded in [technical-decisions.md](../architecture/technical-decisions.md).

| Area | Candidates | Notes |
| --- | --- | --- |
| GPU abstraction | `wgpu`, `naga` | WebGPU and WebGL2 from one API; native Vulkan, Metal, DirectX |
| 2D geometry | `kurbo` | Paths, Bézier math, affine transforms |
| Vector rasterization | `tiny-skia`, Vello (`vello`, `vello_cpu`, `vello_hybrid`) | CPU path is mature; Vello is the forward-looking GPU option. See [OQ-02](../architecture/open-questions.md#oq-02-vector-rasterizer) |
| Tessellation | `lyon` | Alternative approach to vector rendering on the GPU |
| Text | `parley`, `skrifa`, `swash`, `fontique`, `harfrust`; `cosmic-text` | Shaping, layout, font parsing. See [OQ-03](../architecture/open-questions.md#oq-03-text-stack) |
| SVG | `usvg`, `resvg` | Parse and normalize SVG for import |
| Image codecs | `image`, `zune-*`, `png`, `jpeg-encoder`, `image-webp`, `gif` | Pure Rust, WebAssembly friendly |
| Resampling | `fast_image_resize` | SIMD including WebAssembly SIMD |
| Color | `color` (Linebender), `palette`, `moxcms` | Color spaces and ICC |
| PDF | `krilla`, `pdf-writer` | See [OQ-13](../architecture/open-questions.md#oq-13-pdf-library) |
| Boolean path operations | `i_overlay`, Linebender work | See [OQ-12](../architecture/open-questions.md#oq-12-boolean-path-operations) |
| PSD | `psd` crate | Limited; expect to write much of the importer |
| Spatial index | `rstar` | For large documents |
| Collaboration | `loro`, `yrs`, `automerge` | CRDT options, see [OQ-10](../architecture/open-questions.md#oq-10-collaboration-model) |
| Backend | `axum`, `tokio`, `sqlx`, `object_store`, `utoipa` | |
| Plugin runtime | `wasmtime`, the WebAssembly component model, `jco` | See [OQ-11](../architecture/open-questions.md#oq-11-plugin-runtime) |
| In-browser inference | ONNX Runtime Web | For local AI features |
| UI | React Aria Components, Zustand, TanStack Query | Accessible primitives and state |
| Reference code | Graphite | Compatible permissive license; study before reinventing |

## Where Chromavel can differentiate

1. **Design and photo editing in one non-destructive document**, which neither Canva nor the open-source editors offer.
2. **Open format and self-hosting** for schools, public bodies, privacy-sensitive companies and anyone avoiding lock-in.
3. **Local-first operation**: no account, offline, files on the user's disk.
4. **Headless engine**: CLI and server rendering for automation and bulk generation.
5. **Modern engine**: GPU compositor and a memory-safe core from day one, rather than a legacy codebase.
6. **Provider-independent AI**, including local models, without making the product depend on AI.
7. **Accessibility and keyboard-first design**, which is weak across the whole category.

## Technical challenges

| Challenge | Notes | Where addressed |
| --- | --- | --- |
| Text | Shaping, bidirectional text, font fallback, editing, IME | [rendering-engine.md](../architecture/rendering-engine.md#text), [SPEC-TYP-001](../specifications/typography/text-foundation.md) |
| Large images in WebAssembly | 4 GB address space, GPU texture size limits | [image-processing.md](../architecture/image-processing.md#large-images) |
| Two GPU backends | WebGL2 lacks compute shaders and has format limits | [rendering-engine.md](../architecture/rendering-engine.md#backend-baseline) |
| Render determinism | On-screen and export must match; GPUs differ slightly | [testing-strategy.md](../development/testing-strategy.md#golden-image-tests) |
| Undo for pixel edits | Memory cost of pixel history | [image-processing.md](../architecture/image-processing.md#raster-layers) |
| Real-time collaboration | Conflict resolution on a tree, undo per user | [SPEC-COL-001](../specifications/collaboration/collaboration-readiness.md) |
| Plugin sandboxing in the browser | Component model is not native to browsers | [plugin-architecture.md](../architecture/plugin-architecture.md) |
| Format longevity | Migrations for every schema change | [data-model.md](../architecture/data-model.md#versioning-and-migration) |
| Binary size | Engine plus GPU stack in WebAssembly | [non-functional-requirements.md](non-functional-requirements.md#loading-and-size) |

## PSD feasibility

| Aspect | Feasibility | Plan |
| --- | --- | --- |
| Read flattened composite | Easy | M7.6 |
| Read raster layers, groups, opacity, visibility, blend modes | Moderate | M7.6 |
| Read layer masks and clipping masks | Moderate | M7.6 |
| Read text as editable text | Hard; partial (content, font name, size, color); fidelity not guaranteed | M7.6, best effort with raster fallback |
| Read adjustment layers | Partial; only those with a Chromavel equivalent | M7.6 |
| Read layer styles, smart objects, smart filters | Not feasible at reasonable cost | Rasterized preview where the file contains one; otherwise reported as unsupported |
| Write PSD with raster layers | Moderate | M7.8 (P3) |
| Write PSD with editable text, effects | Not planned | — |

PSD is treated as an **import aid** for bringing existing work in, with an import report listing what was converted, rasterized or dropped. It is never a working format.

## Licensing restrictions

This is an engineering summary, not legal advice. Chromavel itself is MIT-licensed ([ADR-019](../architecture/technical-decisions.md#adr-019-mit-license-for-the-whole-project)).

| Topic | Restriction | Consequence |
| --- | --- | --- |
| GIMP, Krita, Inkscape source code | GPL family | Code cannot be copied into a permissively licensed project. Study behavior and published algorithms only. |
| Photopea, Canva, Figma, Affinity | Proprietary | No code or assets. Avoid imitating distinctive visual design and names. |
| Canva and other template content | Copyrighted | Templates must be original or openly licensed. |
| PSD format | Adobe publishes a specification; "Photoshop" and "PSD" branding are trademarks | Implement from the specification; describe as "PSD import", do not imply endorsement. |
| Fonts | Each font has its own license; embedding permissions are recorded in the font file | Bundle only open fonts (for example SIL OFL). Respect embedding flags when packing fonts into project files. Users are responsible for uploaded fonts. |
| Google Fonts | Fonts are open; fetching from Google's servers discloses visitor IP addresses | Self-host font files ([OQ-16](../architecture/open-questions.md#oq-16-font-catalog-hosting)). |
| Stock photo APIs (Unsplash, Pexels, Pixabay) | Terms require attribution or tracking calls, rate limits, and restrict building competing libraries | Integrate through provider plugins configured with the operator's own key; follow each provider's terms. |
| Icon and illustration sets | Varies: MIT, ISC, Apache-2.0, CC BY, CC BY-SA; some forbid redistribution in bulk | Bundle only sets whose license permits redistribution; record attribution. |
| AI models | Several popular background-removal and upscaling models are licensed for non-commercial use only | Check every model's license before shipping it; prefer permissive models. See [OQ-20](../architecture/open-questions.md#oq-20-local-ai-model-licensing). |
| Video codecs (H.264, HEVC, AAC) | Patent pools | Use platform encoders through WebCodecs and open codecs (VP9, AV1, Opus) rather than bundling encoders. |
| Color libraries (for example Pantone) | Proprietary | Do not ship proprietary swatch libraries. |
| Retouching algorithms | Some content-aware techniques have been patented | Review before implementing healing and content-aware fill. |
| Dependencies | MPL, LGPL and GPL crates impose conditions | Enforced automatically with a license allow-list in CI ([testing-strategy.md](../development/testing-strategy.md#ci-gates)). |

## Recommended direction

- **MVP:** the scope in [mvp-definition.md](mvp-definition.md). Small, local-first, architecturally complete.
- **Through 1.0:** grow depth where Chromavel is differentiated — non-destructive photo editing, typography and vector basics, open format — then add the platform and interchange formats, then pixel tools.
- **After 1.0:** collaboration and AI to reach parity with expectations set by Canva, then motion and the plugin ecosystem.

The sequencing is in [roadmap/overview.md](../roadmap/overview.md).
