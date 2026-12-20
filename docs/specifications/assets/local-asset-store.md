# SPEC-AST-001 — Local Asset Store and Image Import

| | |
| --- | --- |
| **Status** | Implemented |
| **Milestone** | [M2.5](../../roadmap/phase-02-core-engine.md#m25--image-nodes-and-asset-store) |
| **Features** | LY-01, AS-01 |
| **Priority** | P0 |
| **Owner crates and packages** | `chromavel-imaging` (hashing, sniffing, probing, decoding), `chromavel-core` (`AssetRef`, `ImageMeta`), `chromavel-engine` (`ImportImage`, host requests, jobs, the in-memory store), `chromavel-render` (asset textures, image producer), `chromavel-wasm` and `packages/engine-client` (job worker, OPFS store), `chromavel-cli` (directory store) |
| **Last updated** | 2026-12-16 |

## 1. Feature overview

Defines how binary assets are identified, stored and retrieved without a server, and how an image file becomes an image node on the canvas: hashing, limits, decoding in a job, texture upload with mipmaps, and rendering. The same asset identity scheme is later used by the server ([data-model.md](../../architecture/data-model.md#assets)).

Out of scope: the cloud asset library (M6.4), adjustments (SPEC-IMG-001), fonts (stored by the same mechanism from M5.6), the import entry points of the editor (file picker, drop, paste: SPEC-EDT-004, M3.5), and saving assets into project files (SPEC-ENG-004, M2.8, which uses the live-asset set of FR-12).

## 2. User stories

- **US-1:** As a user, I drop a photo on the canvas and see it quickly, even if it is large.
- **US-2:** As a user, using the same photo ten times does not make my project ten times bigger.
- **US-3:** As a user, a broken image file gives me a clear message instead of a crash.

## 3. Functional requirements

| ID | Requirement |
| --- | --- |
| FR-1 | An asset is identified by the SHA-256 hash of its exact bytes, written as 64 lowercase hexadecimal characters. |
| FR-2 | A store must offer: put bytes under their hash, get bytes by hash, existence check, delete, and list. The browser store is asynchronous; native stores may be synchronous, since they run in host jobs. |
| FR-3 | Putting bytes that already exist must not store a second copy. |
| FR-4 | Supported import formats: PNG, JPEG, WebP, GIF (first frame). The format is detected from content, not from file name or declared type. |
| FR-5 | Before decoding, the header must be read and dimensions checked against limits. |
| FR-6 | Images whose longest side exceeds the working limit (8,192 px, or the device's texture limit if lower) are rendered from a downscaled **working copy**; the original bytes are still stored as the asset, and a notice is emitted at import. |
| FR-7 | EXIF orientation must be applied so the image appears upright; the document stores the oriented dimensions. |
| FR-8 | Hashing, probing and decoding must run in a host job, not on the engine thread. |
| FR-9 | `ImportImage` must create the `AssetRef`, then an image node sized to the image's pixel dimensions, scaled down to fit the target artboard if larger, centered at the requested point; in one transaction, one undo step. Without an explicit target, a requested point (a page point, or a canvas point converted when the command is submitted) chooses the target and order of [SPEC-EDT-004](../editor/creation-tools.md) FR-2 and FR-3. |
| FR-10 | While an asset is decoding or unavailable, the node must render a placeholder with its bounds. |
| FR-11 | Rendering must use mipmapped sampling so minified images do not alias. |
| FR-12 | The **live assets** of a document are the hashes referenced by a node, or by a node that undoing a recorded step would restore (steps that only redo can reapply do not count). The engine computes them (`Session::live_assets`); saving (M2.8) writes only live assets, and the import transaction itself adds the `AssetRef`, so undoing an import removes it from the asset table and redoing restores it. |
| FR-13 | Failed imports must produce an error with a specific code and leave the document unchanged. |

## 4. Technical requirements

| ID | Requirement |
| --- | --- |
| TR-1 | [NFR-15](../../product/non-functional-requirements.md#loading-and-size): preview visible within 1.5 s for a 24 MP JPEG on the reference laptop. M2.5 measures it natively (T-10); the browser measurement on the reference laptop is part of the MVP performance verification (T-0091). |
| TR-2 | The engine thread is never blocked for more than one frame by an import: it only dispatches jobs and uploads finished pixels. |
| TR-3 | Limits (defaults): file size ≤ 100 MB; decoded dimensions ≤ 30,000 px per side and ≤ 250 MP for header acceptance; decoder allocations ≤ 1 GiB; working copy ≤ 8,192 px longest side. |
| TR-4 | Decoded pixel buffers are released after GPU upload; decoded data is not retained in the engine's WebAssembly heap ([OQ-08](../../architecture/open-questions.md#oq-08-large-image-strategy)). |
| TR-5 | Decoders are memory-safe Rust and fuzz-tested ([security.md](../../architecture/security.md#untrusted-content)). |
| TR-6 | Hashing 100 MB never blocks the engine or the UI: it happens in the import job. |

## 5. Architecture considerations

- **Host requests** ([ADR-023](../../architecture/technical-decisions.md#adr-023-host-requests-as-a-session-outbox-and-jobs-for-imaging)). The engine asks the host for work by queuing `HostRequest`s in the session's outbox; the host drains it, performs each request, and answers with `Session::host_reply(id, reply)`. In the browser the bridge sends them as `host_request` messages and receives `host_reply` ([SPEC-ENG-003](../engine/engine-bridge.md#envelope)); natively, `chromavel_engine::host::LocalHost` performs them synchronously against an `AssetStore`. The engine never touches storage APIs.
- **Jobs.** Two job kinds, both executed by `chromavel_engine::jobs::run` (natively) or the same Rust code in the browser's job worker:
  - `ImportAsset { bytes, max_dimension }`: size check, SHA-256, format sniffing, header probe with limits, EXIF orientation, a full decode (so that a corrupt file fails before a node exists, FR-13, and the first texture needs no second decode), then **put into the store**. The engine never needs the bytes back, so there is no "asset bytes" request.
  - `DecodeImage { hash, max_dimension }`: reads the bytes from the store (`asset.missing` if absent), decodes, orients, converts to premultiplied RGBA8, downscales to the working limit, and builds the mip chain.
- **Store implementations:** browser — a directory `assets/` in the Origin Private File System, one file per hash (shared across local projects), used from the job worker; native — a directory (`chromavel-cli`); tests and command scripts — in memory (`chromavel-engine`).
- **The browser's jobs.** `EngineClient` receives each `host_request` on the main thread and passes it to its `host` (`JobHost.run`), which posts it to the **job worker**: a second instance of the engine's WebAssembly module. The job worker does the store I/O itself and calls the engine's Rust job functions for the rest: `importJob(bytes, maxDimension)` (`jobs::import_asset`), then `put` into the OPFS store; `get` from the store, then `decodeJob(hash, bytes, maxDimension)` (`jobs::decode_asset`). Import bytes and decoded pixels are transferred between threads, not copied; the bridge sends bytes as `Uint8Array`. Jobs run one at a time in arrival order. The OPFS store writes `<hash>.partial` and renames it where `FileSystemFileHandle.move` exists; elsewhere it writes in place, and a stored file of the wrong length is written again (decoding checks the hash).
- **Working copy** for oversized images is derived data: produced by the decode job on every decode and never stored (not an asset, not saved in project files). Persisting it is open question 2.
- **Mipmaps on the CPU.** The decode job produces the full mip chain (2 × 2 box filter in premultiplied space) and the renderer uploads every level. This keeps the result identical on WebGPU, WebGL2 and Vulkan for golden tests and keeps the work off the engine thread; GPU generation can replace it later without a format change.
- **Asset textures** are a cache of the renderer, separate from the content cache: keyed by hash, least recently used under their own byte budget (`RendererConfig::asset_budget_bytes`, 512 MiB by default), never evicting textures used in the current frame; content showing an evicted texture is dropped with it. The image producer looks textures up through `ProduceContext::asset`; a miss draws the placeholder and marks the asset *wanted*. After each frame the session takes the wanted assets (`Renderer::take_wanted_assets`) and queues a `DecodeImage` job for each that is neither being decoded nor known to fail, so decodes follow what is drawn: after attach, after changes of the asset table or of image nodes, and after an eviction. A frame that waits only for an upload is complete, not refining: it asks for no further frames, and the upload (`Renderer::upload_image`) marks the renderer dirty and requests one. `ImportImage` uploads the pixels of its import job directly. Natively, `chromavel render` decodes every image asset of the document before exporting. An image with an active adjustment chain ([SPEC-IMG-001](../image-processing/adjustment-pipeline.md) section 5) reads the same asset texture: the chain's pass takes the mip level that covers the scale bucket, or a visible region of it above 4,096 texels a side, and its result is content of the node, so the asset texture stays shared and unchanged.
- **Live assets** (FR-12) are computed, not stored: from the document's image nodes and the image nodes and image patches in the inverse transactions of the undo stack.
- **Rust decoding only** in M2.5 (open question 1). A browser-native decode path (`createImageBitmap`) may be added if T-0091 shows TR-1 failing in browsers; its results would have to match the Rust decoders within tolerance or it is not used for export.

## 6. Data structures

```rust
// chromavel-core: the document's view of an asset (additive fields, file-format version 1).
pub struct AssetHash([u8; 32]);

pub struct AssetRef {
    hash: AssetHash,
    media_type: String,            // sniffed: image/png, image/jpeg, image/webp, image/gif
    byte_length: u64,
    name: Option<String>,          // original file name, informational; absent when unknown
    image: Option<ImageMeta>,      // absent for non-image assets
}

pub struct ImageMeta {
    pub width: u32,                // after orientation
    pub height: u32,
    pub has_alpha: bool,
    pub orientation: u8,           // EXIF value applied, 1 – 8
    pub has_color_profile: bool,   // informational until color management exists
}

// chromavel-imaging
pub struct Probe { pub hash: AssetHash, pub media_type: MediaType, pub byte_length: u64,
                   pub meta: ImageMeta, pub animated: bool, pub cmyk: bool }

pub struct DecodedImage {           // decode job result
    pub width: u32, pub height: u32,          // level 0, after orientation and downscale
    pub levels: u32,                          // full mip chain down to 1 × 1
    pub pixels: Vec<u8>,                      // RGBA8 premultiplied, all levels concatenated
    pub downscaled_from: Option<(u32, u32)>,
}

// chromavel-engine
pub trait AssetStore {              // native stores; the browser's OPFS store is the TypeScript twin
    fn put(&mut self, hash: AssetHash, bytes: &[u8]) -> Result<(), StoreError>;
    fn get(&self, hash: AssetHash) -> Result<Option<Vec<u8>>, StoreError>;
    fn contains(&self, hash: AssetHash) -> Result<bool, StoreError>;
    fn delete(&mut self, hash: AssetHash) -> Result<(), StoreError>;
    fn list(&self) -> Result<Vec<AssetHash>, StoreError>;
}

pub enum HostRequest { Job { job: Job } }
pub enum Job { ImportAsset { bytes: ByteBuf, max_dimension: u32 }, DecodeImage { hash: AssetHash, max_dimension: u32 }, CheckAssets { hashes: Vec<AssetHash> }, EncodeImage { width: u32, height: u32, pixels: ByteBuf, format: String, options: Params } }
pub enum HostReply { Imported { asset: ImportedAsset, image: DecodedPixels }, Decoded { image: DecodedPixels }, AssetsChecked { present: Vec<AssetHash> }, Encoded { bytes: ByteBuf }, Failed { error: EngineError } }
```

**File-format impact:** additive only. `AssetRef` gains the optional `name` and `image` members, omitted when absent; documents written before M2.5 load unchanged ([file format compatibility](../../development/release-strategy.md#file-format-compatibility)). They appear in the document's `assets` table and in `add_asset` ops.

## 7. API or engine interfaces

| Interface | Kind | Description |
| --- | --- | --- |
| `ImportImage { bytes, name, target?, at? }` | Command | Starts an import job; its `result` is sent when the import finishes: `created` holds the new node, or the error of the table below. One undo step. `target` is an artboard or group (default: the first page's first artboard, else the page); `at` is a page point (default: the target's center) |
| `ImportAsset { bytes, max_dimension }` | Host job | Hash, probe, decode and put; returns the probe and the pixels |
| `DecodeImage { hash, max_dimension }` | Host job | Returns `DecodedImage` |
| `CheckAssets { hashes }` | Host job | Returns `AssetsChecked { present }`: the asked hashes the store holds, by its existence check (FR-2); a store error is `Failed` with `asset.storage_failed`. Asked by `Paste` ([SPEC-EDT-008](../editor/clipboard-shortcuts-and-context-menus.md) FR-11) |
| `EncodeImage { width, height, pixels, format, options }` | Host job | Returns `Encoded { bytes }`: an export's premultiplied pixels encoded by exporter `format` of the built-in registry ([SPEC-EXP-001](../export/raster-export.md) FR-23); the buffer must hold `width × height × 4` bytes within the export limits, or the reply is `Failed` with `export.encode_failed`. Needs no store; the browser runs it in an encode worker of its own, never in the job worker |
| `host_request` / `host_reply` | Bridge | The job requests and their replies ([SPEC-ENG-003](../engine/engine-bridge.md#envelope)) |
| `DocumentInfo.missingAssets` | View model | Hashes in the asset table whose decode failed with `asset.missing`, in hash order; cleared for a new document or renderer, and for a hash whose pixels arrive later (an import of the same file) |
| `Session::live_assets()` | Engine API | The live assets of FR-12, for saving |
| Notice `asset.downscaled` | Event | `{ width, height, workingWidth, workingHeight }` |
| Notice `asset.animation_unsupported` | Event | Animated GIF or WebP; the first frame is used |
| Notice `asset.color_profile_ignored` | Event | Embedded profile; pixels used as-is ([KL-05](../../tasks/known-limitations.md)) |
| Notice `asset.cmyk_converted` | Event | CMYK JPEG converted to RGB by the decoder's basic conversion |

| Code | When |
| --- | --- |
| `asset.unsupported_format` | Content is not a supported image type |
| `asset.too_large` | File size or header dimensions exceed limits |
| `asset.decode_failed` | Corrupt or truncated data, or the decoder's allocation limit |
| `asset.missing` | Bytes for a referenced hash are unavailable |
| `asset.storage_failed` | Store write failed (for example quota) |

Validation errors of the command itself (read-only session, no document, a target that is not an artboard or group) use the existing codes of SPEC-ENG-003 and are answered at once.

## 8. UI requirements

Import entry points are specified in SPEC-EDT-004 (M3.5). Requirements from this specification, implemented with those entry points: a progress indication appears if an import takes longer than 300 ms; the downscale notice names the original and working sizes; missing assets are listed in the document-information view; error messages name the file. In M2.5 the canvas shows pending and missing assets as a neutral placeholder filling the node's bounds; since M3.11 a missing asset's placeholder carries an icon ([SPEC-EDT-009](../editor/project-lifecycle.md) FR-74).

## 9. Edge cases

| Case | Expected behavior |
| --- | --- |
| Same file imported twice | One asset; two nodes |
| File with wrong extension | Detected by content and imported if supported |
| Animated GIF or WebP | First frame; notice `asset.animation_unsupported` |
| 16-bit PNG | Reduced to 8 bits per channel |
| CMYK JPEG | Converted by the decoder's basic conversion; notice `asset.cmyk_converted` |
| Embedded non-sRGB profile | Pixels used as-is in the MVP; `has_color_profile` recorded; notice once per import ([KL-05](../../tasks/known-limitations.md)) |
| Truncated file | `asset.decode_failed`; nothing inserted |
| Header claims enormous dimensions | Rejected by FR-5 before allocation |
| Import cancelled or document closed during the job | Job result discarded; no node created |
| Storage quota exceeded on put | `asset.storage_failed`; document unchanged |
| Undo of an import, then save | Asset no longer in the table or the live set; omitted from the saved file; bytes may remain in the shared local store until collection |
| Image node deleted, history still holds it | Asset stays live until the history entry is dropped |
| Import undone, then redone after a save | Redo restores the node and the `AssetRef`; the bytes are still in the local store |
| GPU texture limit below 8,192 | Working copy limited to the device maximum |
| Decode fails after the node exists (bytes changed or gone) | Placeholder stays; `asset.missing` lists the hash in `missingAssets`, other failures emit the error as a notice |

## 10. Testing scenarios

| ID | Level | Scenario | Covers |
| --- | --- | --- | --- |
| T-1 | Unit | Hashing matches known vectors; put is idempotent | FR-1 – FR-3 |
| T-2 | Unit | Format sniffing on a corpus including mislabeled files | FR-4 |
| T-3 | Unit | All eight EXIF orientations decode upright | FR-7 |
| T-4 | Unit | Header limits reject oversized declarations without allocating | FR-5, TR-3 |
| T-5 | Golden | Image node at 100%, 25% and 400% zoom, natively and in browsers | FR-11 |
| T-6 | Integration | Oversized image: working copy created, original stored, notice emitted | FR-6 |
| T-7 | Integration | Import, undo: asset absent from the table and the live set; redo restores | FR-12 |
| T-8 | Integration | Placeholder shown while decode is delayed (reply withheld) | FR-10 |
| T-9 | Fuzz | Probe and decode on mutated inputs (bit flips, truncation, splices) within a CI case budget | TR-5 |
| T-10 | Performance | 24 MP import timings natively; engine-thread work per import | TR-1, TR-2 |
| T-11 | Memory | Ten 24 MP imports: peak and retained allocation natively within [NFR-30](../../product/non-functional-requirements.md#memory-and-limits), no pixels retained after upload | TR-4 |
| T-12 | Store conformance | The same cases pass for the in-memory and directory stores (Rust) and the OPFS store (browsers) | FR-2 |

## 11. Acceptance criteria

- [x] Importing the same file twice stores one asset.
- [x] A 24 MP JPEG shows within the time budget and the UI stays responsive. (Natively, T-10: 0.25 s for the job, at most 6.4 ms of engine-thread work; the browser measurement on the reference laptop is T-0091, per TR-1.)
- [x] Oversized images import downscaled with a notice, and the original bytes are in the store and the live-asset set.
- [x] All EXIF orientations display upright.
- [x] Malformed files never crash or hang; each failure maps to an error code.
- [x] Minified images show no aliasing in golden tests.

## 12. Dependencies

| Kind | Item |
| --- | --- |
| Requires | SPEC-RND-001 (producer interface), SPEC-ENG-003 (host requests) |
| Third-party libraries | `sha2`; `image` 0.25 without default features, with `png`, `jpeg` (`zune-jpeg`), `webp` (`image-webp`) and `gif`; it also reads EXIF orientation and resizes, so no separate EXIF reader or resizer is needed. Each passes the dependency checklist ([ADR-023](../../architecture/technical-decisions.md#adr-023-host-requests-as-a-session-outbox-and-jobs-for-imaging)) |
| Enables | SPEC-IMG-001, M3.5 placement, SPEC-ENG-004 asset packaging, M6.3 uploads |

## 13. Implementation checklist

- [x] 1. `AssetHash`, `AssetRef` with `name` and `ImageMeta`; in-memory store; conformance suite. ([T-0151](../../tasks/backlog.md))
- [x] 2. Format sniffing and header probing with limits. (T-0151)
- [x] 3. Decoders behind one `decode(bytes, max_dimension)` function; orientation; premultiplication; downscale; mip chain. (T-0151)
- [x] 4. Fuzz tests for probe and decode. (T-0151)
- [x] 5. Host requests and jobs: the session outbox, `host_reply`, `LocalHost`, `jobs::run`. ([T-0152](../../tasks/backlog.md))
- [x] 6. Directory store (native) and OPFS store (browser); conformance tests. (T-0152 directory, [T-0154](../../tasks/backlog.md) OPFS)
- [x] 7. Asset texture cache with mip upload and budget. ([T-0153](../../tasks/backlog.md))
- [x] 8. Image content producer with placeholder and pending states. (T-0153)
- [x] 9. `ImportImage` command with fit-to-artboard sizing; error mapping; notices. (T-0152)
- [x] 10. Live-asset computation. (T-0152)
- [x] 11. Golden (native T-0153, browsers T-0154), memory and performance tests ([T-0155](../../tasks/backlog.md)); update statuses.

## Open questions

| # | Question | Needed by | Resolution |
| --- | --- | --- | --- |
| 1 | Use browser-native decoding for preview speed with Rust decoding for export, or Rust only? | M2.5 | Rust only; revisit if T-0091 measures TR-1 failing in browsers (maintainer's standing instruction, 2026-12-16) |
| 2 | Persist working copies between sessions? | M3.11 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): no; they are derived again at each decode, and a cache is added if T-0091 measures the opening time failing because of them ([SPEC-EDT-009](../editor/project-lifecycle.md) open question 15) |
| 3 | Minimal color-profile handling in the MVP | M2.5 | Pixels used as-is, `has_color_profile` recorded and a notice ([OQ-09](../../architecture/open-questions.md#oq-09-color-management-beyond-srgb) stays open for later releases; maintainer's standing instruction, 2026-12-16) |

## Change log

| Date | Change |
| --- | --- |
| 2026-12-15 | Created |
| 2026-12-16 | Reviewed against the architecture and SPEC-RND-001, completed and approved under the maintainer's standing instruction of 2026-12-16 (T-0047). Decisions: host requests as a session outbox and two jobs, `ImportAsset` (hash, probe, put) and `DecodeImage` (reads the store), so the engine never asks for bytes ([ADR-023](../../architecture/technical-decisions.md#adr-023-host-requests-as-a-session-outbox-and-jobs-for-imaging)); `chromavel-engine` may depend on `chromavel-imaging`; `ImportImage` answers when the import finishes; the `image` crate for decoding, orientation and resizing; the mip chain built on the CPU in the decode job; Rust decoding only (open question 1); FR-12 restated as the computed live-asset set; notices for animation and CMYK; the 1 GiB decoder allocation limit; the store trait synchronous natively; T-9 as property-based mutation tests; checklist mapped to T-0151 – T-0155 |
| 2026-12-16 | T-0153: decode scheduling stated as driven by the image producer's wanted assets after each frame, which covers attach, asset and node changes, and eviction; a frame waiting only for an upload completes instead of refining; the asset-texture budget and `missingAssets` made precise. Maintainer's standing instruction, 2026-12-16 |
| 2026-12-16 | T-0154: the browser's jobs stated: the main thread passes host requests to a job worker that does the OPFS I/O and calls the engine's `importJob` and `decodeJob`; transfers; serial jobs; the OPFS write strategy. Maintainer's standing instruction, 2026-12-16 |
| 2026-12-16 | T-0155: T-10 and T-11 in `crates/chromavel-engine/tests/imports.rs`, run in release by `just test-rust`; every acceptance criterion verified; status Implemented |
| 2026-12-17 | T-0202 (SPEC-EDT-004 step 5): FR-9 extended: `ImportImage` gains `canvas`, a canvas point converted to a page point at submission; with a point and no target, the image goes into the artboard under the point, directly above the selected child, as SPEC-EDT-004 FR-2 and FR-3 |
| 2026-12-19 | [SPEC-EDT-008](../editor/clipboard-shortcuts-and-context-menus.md) (T-0064) plans a third job, built by T-0225: `CheckAssets { hashes }`, answered with the hashes the store holds (the existence check of FR-2), so that a paste leaves out image nodes whose files are not in the store. A fragment carries asset entries, never asset bytes; pasting adds the entries with `AddAsset` in its transaction, so FR-12's live assets need no change |
| 2026-12-19 | [SPEC-EDT-008](../editor/clipboard-shortcuts-and-context-menus.md) (T-0225): a third job, `CheckAssets { hashes }`, answered with `AssetsChecked { present }`, natively by `LocalHost` and in the job worker against the OPFS store, so that a paste learns which of its images the store holds |
| 2026-12-19 | [SPEC-EDT-009](../editor/project-lifecycle.md) (T-0065): open question 2 resolved (working copies are not persisted). Planned by that specification, without a change to this one's requirements: the job worker also owns project storage and serves it before queued jobs; unused assets are deleted from the store 24 h after they were stored when no project names them; the missing-image icon of section 8 is its FR-74 (T-0206) |
| 2026-12-20 | [SPEC-EXP-001](../export/raster-export.md) (T-0081) plans a fourth job, built by T-0240: `EncodeImage { width, height, pixels, format, options }`, answered with `Encoded { bytes }`, which encodes an export's pixels with the exporter of that ID. It reads and writes no asset. Natively `LocalHost` runs it; in the browser it runs in an encode worker started for the export, not in the job worker, so that decodes and project storage do not wait for it; `HostReply::Failed` then carries an `export.*` code |
| 2026-12-20 | [SPEC-EXP-001](../export/raster-export.md) (T-0240): a fourth job, `EncodeImage`, answered with `Encoded { bytes }`, run by `chromavel_engine::jobs::run` natively and by `encodeJob` in the browser's encode worker (T-0242); the job worker answers it with `export.encode_failed`, so that an encoding never holds up imports and decodes |
| 2026-12-20 | T-0247 ([SPEC-IMG-001](../image-processing/adjustment-pipeline.md)): the image producer runs an image's adjustment chain over its asset texture, from the mip level that covers the scale bucket, into content of the node; an image without an active chain is produced as before |
| 2026-12-20 | T-0252 ([SPEC-IMG-001](../image-processing/adjustment-pipeline.md) FR-22): the image producer draws a node in `ProduceRequest.unadjusted` as an image without an active chain, the asset's texture with no pass |
