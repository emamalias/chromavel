# SPEC-EXP-001 — Raster Export (PNG and JPEG)

| | |
| --- | --- |
| **Status** | Draft |
| **Milestone** | [M3.12](../../roadmap/phase-03-editor.md#m312--raster-export-png-and-jpeg) |
| **Features** | IO-01, IO-02, IO-11, IO-12 |
| **Priority** | P0 |
| **Owner crates and packages** | `chromavel-io` (exporters), `chromavel-engine` (export task), `chromavel-render` (export mode), `apps/web/src/features/export`, `chromavel-cli` |
| **Last updated** | 2026-12-15 |

## 1. Feature overview

Exports an artboard to a PNG or JPEG file that matches the canvas. Introduces the exporter extension point and the export task (render, read back, encode, deliver) that later formats reuse.

Out of scope: other formats, per-layer and multi-artboard export, export presets stored in the document (all M7.1).

## 2. User stories

- **US-1:** As a user, I export my design as an image with one dialog and get exactly what I see.
- **US-2:** As a user, I export at 2× for high-density screens or with a transparent background for a logo.
- **US-3:** As a developer, I export a project file from the command line with the same result.

## 3. Functional requirements

| ID | Requirement |
| --- | --- |
| FR-1 | Export one artboard (the MVP document has one) at a scale factor between 0.5 and 4.0. |
| FR-2 | Output pixel size is `ceil(artboard size × scale)` per dimension; the dialog shows it before export. |
| FR-3 | PNG: 8-bit RGBA when the result has transparency or the user requests transparency; 8-bit RGB otherwise. |
| FR-4 | JPEG: baseline, 8-bit, quality 1 – 100 (default 90), chroma subsampling 4:2:0 below quality 90 and 4:4:4 from 90. Transparency is flattened onto a background color (default: the artboard background, or white if none). |
| FR-5 | "Transparent background" option (PNG only) omits the artboard background paint. |
| FR-6 | Hidden nodes are not exported; editor overlays, the pasteboard and artboard decorations are never exported. Content outside the artboard is clipped regardless of `clip_content`. |
| FR-7 | Export renders vector and text content at the exact export scale, and images and adjustments at full required resolution, not from screen caches at other scales. |
| FR-8 | Files carry no personal metadata. PNG includes an sRGB chunk; JPEG is untagged sRGB. |
| FR-9 | The task reports progress (render, encode stages) and can be cancelled; cancelling leaves no partial file. |
| FR-10 | Editing remains possible during export; the export uses the document state at the moment it started. |
| FR-11 | The default file name is the document name, sanitized, with an `@2x`-style suffix when scale is not 1, plus the extension. |
| FR-12 | The result is delivered through the host: save dialog where the File System Access API exists, otherwise a download. |
| FR-13 | The CLI exposes the same options: `chromavel export <file> --format png|jpeg --scale --quality --transparent --background -o <out>`. |
| FR-14 | Exporters are registered in the exporter registry with an options schema; the dialog is generated from the schema. |

## 4. Technical requirements

| ID | Requirement |
| --- | --- |
| TR-1 | [NFR-20](../../product/non-functional-requirements.md#export): reference document to PNG at 1× within 3 s. |
| TR-2 | [NFR-22](../../product/non-functional-requirements.md#export): output matches the canvas at the equivalent zoom within golden tolerance; [NFR-23](../../product/non-functional-requirements.md#export): browser and native outputs match. |
| TR-3 | Output dimensions up to 16,384 px per side are supported by tiled rendering when above the device's maximum texture size; larger requests fail with a clear error before work begins. |
| TR-4 | Encoding runs in a job worker; the engine thread yields at least once per frame during rendering slices. |
| TR-5 | Peak additional memory is bounded by about 1.5 × the uncompressed output size; when tiling, rows are streamed to the encoder where the encoder supports it. |
| TR-6 | Un-premultiplication for PNG is exact for opaque pixels and correctly rounded for semi-transparent ones; no dark fringes. |

## 5. Architecture considerations

- Export rendering: [rendering-engine.md](../../architecture/rendering-engine.md#export-rendering); renderer export mode in [SPEC-RND-001](../rendering/compositor.md).
- Exporter registry: [rust-engine-architecture.md](../../architecture/rust-engine-architecture.md#registries). An exporter declares what it needs (`RasterImage` in this milestone; later `VectorScene` for SVG and PDF), so the task knows whether to rasterize.
- **Snapshot:** to satisfy FR-10 without blocking, the task clones the document at start. Documents are small (pixels live in assets and caches), so a clone is acceptable for the MVP; revisit when raster layers arrive ([TD-07](../../tasks/technical-debt.md)).
- The task is a state machine advanced a slice at a time on the engine thread (render tiles), then hands pixels to an encode job. It emits `Progress` events and resolves the original request.
- The server and CLI use the same task synchronously.

## 6. Data structures

```rust
pub trait Exporter {
    fn id(&self) -> FormatId;                 // "chromavel.export.png"
    fn media_type(&self) -> &str;
    fn extensions(&self) -> &[&str];
    fn options_schema(&self) -> ParamSchema;
    fn input(&self) -> ExportInput;           // Raster in this milestone
    fn encode(&self, image: RasterImage, options: &Params, sink: &mut dyn Write)
        -> Result<(), ExportError>;
}

pub struct ExportRequest {
    pub target: ExportTarget,                 // Artboard(id) in the MVP
    pub scale: f64,
    pub format: FormatId,
    pub options: Params,                      // quality, transparent, background…
}

pub struct RasterImage { width: u32, height: u32, pixels: PixelSource /* RGBA8 premultiplied, rows */ }

pub struct ExportResult { bytes: Bytes, media_type: String, suggested_name: String, size: (u32, u32) }
```

Options:

| Format | Option | Type | Default |
| --- | --- | --- | --- |
| PNG | `transparent` | bool | false |
| PNG | `compression` | `fast`, `balanced`, `small` | `balanced` |
| JPEG | `quality` | integer 1 – 100 | 90 |
| JPEG | `background` | color | artboard background or white |

**File-format impact:** none. Last-used export settings are UI preferences, not document data, until M7.1.

## 7. API or engine interfaces

| Interface | Kind | Description |
| --- | --- | --- |
| `Export { request }` | Command (long-running, not a document change) | Resolves with `ExportResult`; bytes transferred, not copied |
| `CancelTask { task }` | Command | Cancels a running export |
| `ListExporters` | Query | IDs, names, extensions, option schemas |
| `EstimateExport { request }` | Query | Output pixel size, validity, rough byte estimate |
| `Progress` event | Event | Stage and fraction |
| `chromavel export` | CLI | FR-13 |

| Code | When |
| --- | --- |
| `export.target_not_found` | Artboard does not exist |
| `export.too_large` | Output exceeds TR-3 limits; params: requested and maximum sizes |
| `export.invalid_options` | Options fail the schema |
| `export.cancelled` | Cancelled by the user (not shown as an error) |
| `export.encode_failed` | Encoder error |
| `export.out_of_memory` | Allocation failed; advises a smaller scale |

## 8. UI requirements

- **Entry points:** "Export" button in the menu bar; File menu; shortcut `Mod`+`Shift`+`E`.
- **Dialog:** format (PNG, JPEG); scale (preset buttons 0.5×, 1×, 2×, 3×, 4× and a custom field); format-specific options generated from the schema; live summary line with output pixel size and an approximate file size; Export and Cancel buttons.
- **States:** validation message when the size is too large; during export, a progress bar with stage text and a Cancel button; the dialog may be closed while export continues, with progress shown in the status bar; on completion, a confirmation with the file name; on failure, the localized error with a suggestion.
- **Accessibility:** dialog focus management; progress exposed as a progress bar with text; completion and failure announced.
- **Persistence:** the last-used format, scale and options are remembered per browser.

## 9. Edge cases

| Case | Expected behavior |
| --- | --- |
| Artboard with fractional size × scale | Dimensions rounded up; content is not stretched (the extra partial pixel column shows content or transparency) |
| Fully transparent artboard exported as JPEG | Solid background color |
| Asset still loading or missing at export time | Export waits for loading assets; missing assets are exported as transparent and a warning is included in the result |
| Missing font | Exported with the substituted font and a warning |
| Document edited during export | Export reflects the snapshot at start |
| User cancels during encode | Job terminated; no file delivered |
| Device lost during export | The task retries once after recovery, then fails with a clear error |
| Save dialog dismissed by the user | Treated as cancelled; no error |
| File name with characters invalid on some platforms | Sanitized |
| Scale that makes output exceed limits | `EstimateExport` marks the request invalid; the Export button is disabled with an explanation |
| Semi-transparent edges on PNG | Correct straight-alpha values (TR-6) |

## 10. Testing scenarios

| ID | Level | Scenario | Covers |
| --- | --- | --- | --- |
| T-1 | Golden | Reference document exported at 1× and 2× equals screen-mode render at 100% and 200% | FR-7, TR-2 |
| T-2 | Golden | Transparent PNG: alpha channel and edge pixels verified numerically | FR-3, FR-5, TR-6 |
| T-3 | Unit | JPEG flattening onto each background choice | FR-4 |
| T-4 | Integration | Decode outputs with an independent decoder; dimensions, color type, absence of metadata | FR-2, FR-3, FR-8 |
| T-5 | Golden | Forced small maximum texture size: tiled export has no seams | TR-3 |
| T-6 | Integration | Cancel during render and during encode; no result delivered | FR-9 |
| T-7 | Integration | Edit during export; result equals the snapshot | FR-10 |
| T-8 | Integration | Browser export and CLI export of the same file compared | FR-13, TR-2 |
| T-9 | Unit | Option validation and `EstimateExport` limits | FR-1, TR-3 |
| T-10 | End-to-end | Dialog flow by keyboard only; file downloaded | Section 8 |
| T-11 | Performance | Reference export time; frame times of the editor during export | TR-1, TR-4 |
| T-12 | Unit | File-name generation and sanitization | FR-11 |

## 11. Acceptance criteria

- [ ] PNG export at 1× matches the canvas at 100% zoom within tolerance.
- [ ] Transparent PNG has correct alpha and no fringes.
- [ ] JPEG quality and background options take effect.
- [ ] Exports above the maximum texture size are seamless.
- [ ] Export can be cancelled, and editing continues during export.
- [ ] CLI and browser outputs match within tolerance.
- [ ] Adding another raster format requires only a new `Exporter` implementation.

## 12. Dependencies

| Kind | Item |
| --- | --- |
| Requires | SPEC-RND-001 export mode; M2.5 – M2.7 so all node kinds render; SPEC-ENG-003 for tasks and transfers |
| Third-party libraries | `png` (MIT OR Apache-2.0), `jpeg-encoder` (MIT OR Apache-2.0) or the `image` crate's encoders |
| Enables | M7.1 export framework, server-side export (M6.5), the MVP exit journey |

## 13. Implementation checklist

- [ ] 1. `Exporter` trait, registry, options schemas; PNG and JPEG exporters with unit tests (T-3, T-9).
- [ ] 2. Straight-alpha conversion with correct rounding (T-2).
- [ ] 3. Export task state machine: snapshot, exact-scale render, read-back.
- [ ] 4. Tiled rendering path and row streaming (T-5).
- [ ] 5. Encode job; progress events; cancellation (T-6).
- [ ] 6. `Export`, `CancelTask`, `ListExporters`, `EstimateExport` in the bridge.
- [ ] 7. CLI `export` subcommand (T-8).
- [ ] 8. Export dialog generated from schemas; persistence of last-used settings.
- [ ] 9. Delivery through save dialog or download; file naming (T-12).
- [ ] 10. Golden, integration, end-to-end and performance tests (T-1, T-4, T-7, T-10, T-11).
- [ ] 11. Update statuses.

## Open questions

| # | Question | Needed by | Resolution |
| --- | --- | --- | --- |
| 1 | Offer 16-bit PNG output? | After [OQ-09](../../architecture/open-questions.md#oq-09-color-management-beyond-srgb) | Not in the MVP |
| 2 | Embed an ICC profile instead of the sRGB chunk? | M7.1 | Open |

## Change log

| Date | Change |
| --- | --- |
| 2026-12-15 | Created |
