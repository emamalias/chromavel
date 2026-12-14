# SPEC-AST-001 — Local Asset Store and Image Import

| | |
| --- | --- |
| **Status** | Draft |
| **Milestone** | [M2.5](../../roadmap/phase-02-core-engine.md#m25--image-nodes-and-asset-store) |
| **Features** | LY-01, AS-01 |
| **Priority** | P0 |
| **Owner crates and packages** | `chromavel-imaging`, `chromavel-engine`, `chromavel-render` (image producer), `chromavel-wasm` and `chromavel-cli` (host stores) |
| **Last updated** | 2026-12-15 |

## 1. Feature overview

Defines how binary assets are identified, stored and retrieved without a server, and how an image file becomes an image node on the canvas: hashing, limits, decoding in a job, texture upload with mipmaps, and rendering. The same asset identity scheme is later used by the server ([data-model.md](../../architecture/data-model.md#assets)).

Out of scope: the cloud asset library (M6.4), adjustments (SPEC-IMG-001), fonts (stored by the same mechanism from M5.6).

## 2. User stories

- **US-1:** As a user, I drop a photo on the canvas and see it quickly, even if it is large.
- **US-2:** As a user, using the same photo ten times does not make my project ten times bigger.
- **US-3:** As a user, a broken image file gives me a clear message instead of a crash.

## 3. Functional requirements

| ID | Requirement |
| --- | --- |
| FR-1 | An asset is identified by the SHA-256 hash of its exact bytes, written as 64 lowercase hexadecimal characters. |
| FR-2 | The store must offer: put bytes (returning the hash), get bytes by hash, existence check, delete, and list, all asynchronous. |
| FR-3 | Putting bytes that already exist must not store a second copy. |
| FR-4 | Supported import formats: PNG, JPEG, WebP, GIF (first frame). The format is detected from content, not from file name or declared type. |
| FR-5 | Before decoding, the header must be read and dimensions checked against limits. |
| FR-6 | Images whose longest side exceeds the import limit (8,192 px) must be imported with a downscaled **working copy**; the original bytes are still stored as the asset, and a notice is shown. |
| FR-7 | EXIF orientation must be applied so the image appears upright; the document stores the oriented dimensions. |
| FR-8 | Decoding must run in a host job, not on the engine thread. |
| FR-9 | `ImportImage` must create the `AssetRef`, then an image node sized to the image's pixel dimensions, scaled down to fit the target artboard if larger, centered at the requested point. |
| FR-10 | While an asset is decoding or unavailable, the node must render a placeholder with its bounds. |
| FR-11 | Rendering must use mipmapped sampling so minified images do not alias. |
| FR-12 | An asset must be removed from a document's asset table when no node references it and no history entry can restore a reference. |
| FR-13 | Failed imports must produce an error with a specific code and leave the document unchanged. |

## 4. Technical requirements

| ID | Requirement |
| --- | --- |
| TR-1 | [NFR-15](../../product/non-functional-requirements.md#loading-and-size): preview visible within 1.5 s for a 24 MP JPEG on the reference laptop. |
| TR-2 | The engine thread is never blocked for more than one frame by an import. |
| TR-3 | Limits (defaults): file size ≤ 100 MB; decoded dimensions ≤ 30,000 px per side and ≤ 250 MP for header acceptance; working copy ≤ 8,192 px longest side. |
| TR-4 | Decoded pixel buffers are released after GPU upload; decoded data is not retained in the WebAssembly heap ([OQ-08](../../architecture/open-questions.md#oq-08-large-image-strategy)). |
| TR-5 | Decoders are memory-safe Rust and fuzz-tested ([security.md](../../architecture/security.md#untrusted-content)). |
| TR-6 | Hashing 100 MB completes without blocking the UI (performed in a job or with a streaming API). |

## 5. Architecture considerations

- Host abstraction: [rust-engine-architecture.md](../../architecture/rust-engine-architecture.md#host-interface). The engine asks the host for bytes by hash and for decode jobs; it never touches storage APIs.
- Store implementations: browser — a directory `assets/` in the Origin Private File System, one file per hash (shared across local projects); native — a directory; tests — in-memory.
- The **working copy** for oversized images is a derived cache keyed by `(hash, max_dimension)`. It is not an asset and is not saved in project files; it is regenerated when missing. This keeps the original for future versions that support tiling.
- Decode job output is transferred to the engine worker as a buffer and uploaded immediately; mip levels are generated on the GPU (render-based downsampling, compatible with the WebGL2 baseline).
- Asset reference counting for FR-12 is computed, not stored: on save and on history eviction the engine recomputes the set of referenced hashes.
- A browser-native decode path (`createImageBitmap`) may be offered by the host as an optimization; results must match the Rust decoders within tolerance or it is not used for export.

## 6. Data structures

```rust
pub struct AssetHash([u8; 32]);

pub struct AssetRef {
    pub hash: AssetHash,
    pub media_type: MediaType,     // sniffed
    pub byte_length: u64,
    pub name: Option<String>,      // original file name, informational
    pub image: Option<ImageMeta>,
}

pub struct ImageMeta {
    pub width: u32,                // after orientation
    pub height: u32,
    pub has_alpha: bool,
    pub orientation: u8,           // EXIF value applied
    pub has_color_profile: bool,   // informational until color management exists
}

pub trait AssetStore {              // host side, asynchronous
    fn put(&self, bytes: Bytes) -> AssetHash;
    fn get(&self, hash: AssetHash) -> Option<Bytes>;
    fn contains(&self, hash: AssetHash) -> bool;
    fn delete(&self, hash: AssetHash);
}

pub struct DecodedImage {           // job result
    pub width: u32, pub height: u32,
    pub pixels: Bytes,              // RGBA8, premultiplied
    pub downscaled_from: Option<(u32, u32)>,
}
```

**File-format impact:** none beyond version 1 ([SPEC-ENG-004](../engine/project-file-format.md)); `AssetRef` fields appear in the document's `assets` table.

## 7. API or engine interfaces

| Interface | Kind | Description |
| --- | --- | --- |
| `ImportImage { bytes \| hash, name, target: Option<NodeId>, at: Option<Point> }` | Command | Stores the asset if needed, probes, creates the node; one undo step |
| `ProbeImage(bytes)` | Host job | Format, dimensions, orientation, alpha; header only |
| `DecodeImage { hash, max_dimension }` | Host job | Returns `DecodedImage` |
| `HostRequest::AssetBytes { hash }` | Bridge | Engine asks the host for bytes |
| `DocumentInfo.missingAssets` | View model | Hashes whose bytes are unavailable |
| `Notice asset.downscaled` | Event | Original and working dimensions |

| Code | When |
| --- | --- |
| `asset.unsupported_format` | Content is not a supported image type |
| `asset.too_large` | File size or header dimensions exceed limits |
| `asset.decode_failed` | Corrupt or truncated data |
| `asset.missing` | Bytes for a referenced hash are unavailable |
| `asset.storage_failed` | Store write failed (for example quota) |

## 8. UI requirements

Import entry points are specified in SPEC-EDT-004 (M3.5). Requirements from this specification: a progress indication appears if an import takes longer than 300 ms; the downscale notice names the original and working sizes; missing assets are shown on canvas as a neutral placeholder with an icon and listed in the document-information view; error messages name the file.

## 9. Edge cases

| Case | Expected behavior |
| --- | --- |
| Same file imported twice | One asset; two nodes |
| File with wrong extension | Detected by content and imported if supported |
| Animated GIF or WebP | First frame; notice that animation is not supported yet |
| 16-bit PNG | Reduced to 8 bits per channel |
| CMYK JPEG | Converted with a basic conversion and a notice, or rejected with `asset.unsupported_format` if conversion is not available in the decoder |
| Embedded non-sRGB profile | Pixels used as-is in the MVP; `has_color_profile` recorded; notice once per import ([KL-05](../../tasks/known-limitations.md)) |
| Truncated file | `asset.decode_failed`; nothing inserted |
| Header claims enormous dimensions | Rejected by FR-5 before allocation |
| Import cancelled or document closed during decode | Job result discarded; no node created or placeholder removed |
| Storage quota exceeded on put | `asset.storage_failed`; document unchanged |
| Undo of an import, then save | Asset no longer referenced; omitted from the saved file; bytes may remain in the shared local store until collection |
| GPU texture limit below 8,192 | Working copy limited to the device maximum |

## 10. Testing scenarios

| ID | Level | Scenario | Covers |
| --- | --- | --- | --- |
| T-1 | Unit | Hashing matches known vectors; put is idempotent | FR-1 – FR-3 |
| T-2 | Unit | Format sniffing on a corpus including mislabeled files | FR-4 |
| T-3 | Unit | All eight EXIF orientations decode upright | FR-7 |
| T-4 | Unit | Header limits reject oversized declarations without allocating | FR-5, TR-3 |
| T-5 | Golden | Image node at 100%, 25% and 400% zoom | FR-11 |
| T-6 | Integration | Oversized image: working copy created, original stored, notice emitted | FR-6 |
| T-7 | Integration | Import, undo, save: asset absent from file; redo restores | FR-12 |
| T-8 | Integration | Placeholder shown while decode is delayed (injected delay) | FR-10 |
| T-9 | Fuzz | Decoders on mutated inputs within a CI time budget | TR-5 |
| T-10 | Performance | 24 MP import timings; frame times during import | TR-1, TR-2 |
| T-11 | Memory | Ten 24 MP imports stay within [NFR-30](../../product/non-functional-requirements.md#memory-and-limits) | TR-4 |
| T-12 | Store conformance | The same suite passes for in-memory, directory and OPFS stores | FR-2 |

## 11. Acceptance criteria

- [ ] Importing the same file twice stores one asset.
- [ ] A 24 MP JPEG shows within the time budget and the UI stays responsive.
- [ ] Oversized images import downscaled with a notice, and the original bytes are in the saved project.
- [ ] All EXIF orientations display upright.
- [ ] Malformed files never crash or hang; each failure maps to an error code.
- [ ] Minified images show no aliasing in golden tests.

## 12. Dependencies

| Kind | Item |
| --- | --- |
| Requires | SPEC-RND-001 (producer interface), SPEC-ENG-003 (host requests, jobs) |
| Third-party libraries | `sha2`; decoders: `png`, `zune-jpeg` or `image`'s JPEG decoder, `image-webp`, `gif`; EXIF reader (candidate `kamadak-exif`); `fast_image_resize`. Each passes the dependency checklist |
| Enables | SPEC-IMG-001, M3.5 placement, SPEC-ENG-004 asset packaging, M6.3 uploads |

## 13. Implementation checklist

- [ ] 1. `AssetHash`, `AssetRef`, `ImageMeta`; in-memory store; conformance suite skeleton.
- [ ] 2. Format sniffing and header probing with limits.
- [ ] 3. Decoders behind one `decode(bytes, max_dimension)` function; orientation; premultiplication; downscale.
- [ ] 4. Fuzz targets for probe and decode.
- [ ] 5. Job plumbing through `Host::spawn_job`; native synchronous and browser worker implementations.
- [ ] 6. Directory store (native) and OPFS store (browser); conformance tests.
- [ ] 7. Asset texture cache with GPU mip generation.
- [ ] 8. Image content producer with placeholder and pending states.
- [ ] 9. `ImportImage` command with fit-to-artboard sizing; error mapping.
- [ ] 10. Referenced-asset computation for save and history eviction.
- [ ] 11. Golden, memory and performance tests; update statuses.

## Open questions

| # | Question | Needed by | Resolution |
| --- | --- | --- | --- |
| 1 | Use browser-native decoding for preview speed with Rust decoding for export, or Rust only? | M2.5 | Measure first; Rust only if TR-1 is met |
| 2 | Persist working copies between sessions? | M3.11 | Leaning: yes, in a cache directory outside the project |
| 3 | Minimal color-profile handling in the MVP | M2.5 | [OQ-09](../../architecture/open-questions.md#oq-09-color-management-beyond-srgb) |

## Change log

| Date | Change |
| --- | --- |
| 2026-12-15 | Created |
