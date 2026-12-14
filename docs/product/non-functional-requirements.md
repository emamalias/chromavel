# Non-Functional Requirements

Measurable quality targets. Targets marked **MVP** must hold at v0.1; others apply from the stated release. How to measure and protect them is described in [performance-guidelines.md](../development/performance-guidelines.md) and [testing-strategy.md](../development/testing-strategy.md).

The numbers are engineering targets set before any code exists. They must be validated in Phase 1 and Phase 2 and revised here, with a note in [technical-decisions.md](../architecture/technical-decisions.md), if a target proves wrong.

## Reference environments

| Name | Definition |
| --- | --- |
| **Reference laptop** | Four-core CPU from the last five years, integrated GPU, 8 GB RAM, 1920 × 1080 display at 1× or 2× |
| **Reference document** | One 3840 × 2160 artboard with 100 nodes: 10 photos of 12 MP, 40 text nodes, 50 shapes |
| **Large document** | 1,000 nodes, 30 photos, 10 artboards (from v0.2) |
| **Large photo** | 24 MP (6000 × 4000) JPEG |

## Interaction

| ID | Requirement | Target | From |
| --- | --- | --- | --- |
| NFR-01 | Frame rate while panning, zooming or dragging nodes in the reference document on the reference laptop | 60 fps; 95th percentile frame time ≤ 16.7 ms | MVP |
| NFR-02 | Pointer input to visible response | ≤ 50 ms | MVP |
| NFR-03 | Adjustment slider change to updated preview on a large photo | ≤ 33 ms | MVP |
| NFR-04 | Selection change to updated properties panel | ≤ 50 ms | MVP |
| NFR-05 | Undo or redo of a typical edit | ≤ 16 ms engine time | MVP |
| NFR-06 | Main thread long tasks during editing | None over 50 ms caused by Chromavel | MVP |
| NFR-07 | Frame rate in the large document | ≥ 30 fps, 60 fps when only the viewport changes | v0.2 |
| NFR-08 | Brush stroke latency | ≤ 30 ms pointer-to-pixel | v1.0 |

## Loading and size

| ID | Requirement | Target | From |
| --- | --- | --- | --- |
| NFR-10 | Engine WebAssembly binary, compressed with Brotli | ≤ 3 MB; investigate if exceeded, see [OQ-05](../architecture/open-questions.md#oq-05-webassembly-binary-size) | MVP |
| NFR-11 | Application JavaScript and CSS for the editor route, compressed | ≤ 350 kB | MVP |
| NFR-12 | Time to interactive editor on a 20 Mbit/s connection, cold cache | ≤ 4 s | MVP |
| NFR-13 | Time to interactive, warm cache | ≤ 1.5 s | MVP |
| NFR-14 | Open the reference document from local storage | ≤ 2 s to first full render | MVP |
| NFR-15 | Import a large photo | ≤ 1.5 s to visible preview, non-blocking | MVP |

## Export

| ID | Requirement | Target | From |
| --- | --- | --- | --- |
| NFR-20 | Export the reference document as PNG at 1× | ≤ 3 s | MVP |
| NFR-21 | Export never blocks the UI and can be cancelled | Always | MVP |
| NFR-22 | Exported pixels match on-screen rendering at 100% zoom | Within golden-image tolerance | MVP |
| NFR-23 | Browser and native engine builds produce matching output for the same document | Within golden-image tolerance | MVP |

## Memory and limits

| ID | Requirement | Target | From |
| --- | --- | --- | --- |
| NFR-30 | WebAssembly heap for the reference document | ≤ 600 MB | MVP |
| NFR-31 | Hard ceiling on WebAssembly heap before the engine refuses new work gracefully | 1.5 GB | MVP |
| NFR-32 | Maximum imported image dimension | 8192 px on the longest side; larger images are downscaled on import with a notice | MVP |
| NFR-33 | Maximum imported image dimension with tiling | 30,000 px | v1.0 |
| NFR-34 | Maximum artboard size | 16,384 px per side for export; larger with tiled export from v0.5 | MVP |
| NFR-35 | Undo history | At least 200 steps for non-pixel edits; bounded by a memory budget, oldest steps dropped first | MVP |
| NFR-36 | Out-of-memory and GPU device loss | Recover without losing the document: release caches, reinitialize, re-render | MVP |

## Compatibility

| ID | Requirement | Target | From |
| --- | --- | --- | --- |
| NFR-40 | Browsers | Latest two major versions of Chrome, Edge, Firefox and Safari on desktop | MVP |
| NFR-41 | Graphics | WebGPU when available, WebGL2 otherwise, with identical features in the baseline; see [rendering-engine.md](../architecture/rendering-engine.md#backend-baseline) | MVP |
| NFR-42 | No GPU context available | Clear explanatory screen; no partial editor | MVP |
| NFR-43 | Tablets | Usable with touch and pen on iPadOS Safari and Android Chrome | v0.3 |
| NFR-44 | Phones | Open, view and export; editing not guaranteed | v0.4 |
| NFR-45 | Native engine targets | Linux, macOS, Windows on x86-64 and ARM64 | MVP (CLI) |
| NFR-46 | No dependency on cross-origin isolation (`SharedArrayBuffer`) | Editor works without COOP and COEP headers | MVP |
| NFR-47 | Offline | Local projects fully usable offline after first load | MVP |

## Accessibility

| ID | Requirement | Target | From |
| --- | --- | --- | --- |
| NFR-50 | Application chrome (menus, panels, dialogs) | WCAG 2.2 level AA | MVP |
| NFR-51 | Keyboard operation | Every command reachable without a pointer; visible focus; no keyboard traps | MVP |
| NFR-52 | Canvas content | Layers panel acts as the accessible representation: every node is focusable, named and operable there; selection changes are announced | MVP |
| NFR-53 | User preferences | Respect reduced motion, high contrast and color scheme; UI scales to 200% | MVP |
| NFR-54 | Pointer targets | At least 24 × 24 CSS px | MVP |
| NFR-55 | Shortcuts | Documented, discoverable in menus; customizable from v0.3 | MVP |
| NFR-56 | Screen-reader editing of canvas geometry | Numeric fields for position, size and rotation; alignment commands | MVP |

A visual canvas cannot be made fully equivalent for non-visual use; the limits are stated in [known-limitations.md](../tasks/known-limitations.md).

## Reliability and data safety

| ID | Requirement | Target | From |
| --- | --- | --- | --- |
| NFR-60 | Autosave interval for local projects | ≤ 5 s after the last change, debounced | MVP |
| NFR-61 | Save is atomic | A crash during save never corrupts the previous version | MVP |
| NFR-62 | Forward migration | Every released file-format version opens in newer versions; tested with fixtures | MVP |
| NFR-63 | Newer file in older application | Refuse with a clear message; never open and silently drop data | MVP |
| NFR-64 | Engine panics | Caught at the bridge; the UI offers recovery from the last autosave | MVP |
| NFR-65 | Malformed input files | Never crash or hang; bounded memory and time; see [security.md](../architecture/security.md#untrusted-content) | MVP |
| NFR-66 | Server availability target for the reference deployment | 99.9% monthly | v0.4 |
| NFR-67 | Server data durability | Documented backup and restore, tested in CI | v0.4 |

## Scalability (server)

| ID | Requirement | Target | From |
| --- | --- | --- | --- |
| NFR-70 | Smallest supported self-hosted deployment | One application container, one PostgreSQL instance, one storage location; 2 CPU cores and 2 GB RAM | v0.4 |
| NFR-71 | Horizontal scaling | Application server is stateless except for collaboration sessions | v0.4 |
| NFR-72 | API latency for metadata requests | 95th percentile ≤ 150 ms at the reference load | v0.4 |
| NFR-73 | Upload size | Up to 200 MB per asset through multipart uploads, configurable | v0.4 |

## Security and privacy

Controls are specified in [security.md](../architecture/security.md). Headline requirements:

| ID | Requirement | From |
| --- | --- | --- |
| NFR-80 | No telemetry without opt-in; all outbound requests can be disabled | MVP |
| NFR-81 | All file parsers are fuzz-tested | MVP for formats shipped |
| NFR-82 | Dependencies are audited for vulnerabilities and license compliance on every change | MVP |
| NFR-83 | Third-party plugins run with least privilege | Phase 12 |

## Maintainability

| ID | Requirement | Target | From |
| --- | --- | --- | --- |
| NFR-90 | Engine core logic test coverage | ≥ 80% lines in `chromavel-core`; behavior coverage matters more than the number | MVP |
| NFR-91 | Clean build and test from a fresh clone | One documented command per language toolchain | MVP |
| NFR-92 | CI duration for a typical change | ≤ 15 min | MVP |
| NFR-93 | Public engine API documentation | Every public item documented | MVP |
| NFR-94 | Internationalization | No user-visible string hard-coded outside message catalogs | MVP |
