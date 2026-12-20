# SPEC-EXP-001 — Raster Export (PNG and JPEG)

| | |
| --- | --- |
| **Status** | Implemented |
| **Milestone** | [M3.12](../../roadmap/phase-03-editor.md#m312--raster-export-png-and-jpeg) |
| **Features** | IO-01, IO-02, IO-11, IO-12 |
| **Priority** | P0 |
| **Owner crates and packages** | `chromavel-imaging` (the PNG and JPEG encoders), `chromavel-engine` (the `Exporter` trait and registry, the two exporters, the export task, `Export`, `CancelTask`, `ListExporters`, `EstimateExport`, the `EncodeImage` job), `chromavel-render` (export mode: the artboard's background left out, tiles), `chromavel-wasm` (the task's step and the encode job for the workers), `chromavel-cli` (`export`), `packages/engine-client` (generated types, `EngineClient.export`, the engine worker's stepping, the encode worker), `packages/ui` (`ProgressBar`), `apps/web/src/features/export` (the dialog, delivery, file names, the status bar's progress), `apps/web/src/commands` (`file.export`), `apps/web/src/stores` (the remembered settings) |
| **Last updated** | 2026-12-21 |

## 1. Feature overview

Exports the artboard of a design to a PNG or JPEG file that matches the canvas: one dialog with the format, a scale from 0.5× to 4×, the format's options, the resulting pixel size and a rough file size, then a file on the user's disk. The same export runs from the command line. It is the last step of the MVP journey ([J1](../../product/user-journeys.md#j1--first-design-from-a-blank-canvas)).

The specification introduces two things later formats reuse: the **exporter** extension point (a registered format with an options schema, from which the dialog is generated) and the **export task** (snapshot, render in tiles at the exact scale, read back, encode off the engine thread, deliver), with progress and cancellation.

Already specified and only used here: the renderer's export mode ([SPEC-RND-001](../rendering/compositor.md)), which gains two additive fields; deferred commands, host requests, jobs and the `Progress` event ([SPEC-ENG-003](../engine/engine-bridge.md), [SPEC-AST-001](../assets/local-asset-store.md)); parameter schemas and the controls generated from them ([SPEC-EDT-006](../editor/properties-panel.md)); the command registry, menus, dialogs and toasts ([SPEC-EDT-010](../editor/application-shell.md)); the shortcut map ([SPEC-EDT-008](../editor/clipboard-shortcuts-and-context-menus.md)); the save picker with its download form and the file-name rule ([SPEC-EDT-009](../editor/project-lifecycle.md) FR-47, FR-49).

Out of scope: other formats, per-layer, selection and multi-artboard export, export presets stored in the document, a file size estimated from the content (all M7.1); 16-bit output and embedded color profiles (open questions 1 and 2); exporting from the home screen without opening the design; server-side export (M6.5).

## 2. User stories

- **US-1:** As a user, I export my design as an image with one dialog and get exactly what I see.
- **US-2:** As a user, I export at 2× for high-density screens or with a transparent background for a logo.
- **US-3:** As a developer, I export a project file from the command line with the same result.
- **US-4:** As a user, I see how large the image will be before I export it, and I am told before any work starts when it would be too large.
- **US-5:** As a user, I keep working while a large export runs, I see how far it is, and I can cancel it.
- **US-6:** As a keyboard-only or screen-reader user, I export without a pointer and hear when the file is ready or why it is not.
- **US-7:** As a developer, I add another raster format by implementing one trait and registering it.

## 3. Functional requirements

Commands, queries and events in `code font` are those of [SPEC-ENG-003](../engine/engine-bridge.md) section 7 or of section 7 below. `Mod` is Cmd on Apple platforms and Ctrl elsewhere. Terms used throughout:

- An **exporter** is a registered output format (FR-14); this milestone has two, `chromavel.export.png` and `chromavel.export.jpeg`.
- An **export request** names a target artboard, a scale, an exporter and its options (section 6).
- The **output** is the picture the request describes; its **size** is in pixels (FR-2).
- The **export task** is the work of one `Export` command, from its submission to its answer (FR-9, section 5). The **snapshot** is the document as the task drew it (FR-10).
- A **tile** is a part of the output rendered into one GPU target (FR-22).
- The **encode worker** is the worker that turns the output's pixels into the file's bytes in the browser (FR-23).

### Output

| ID | Requirement |
| --- | --- |
| FR-1 | **Target and scale.** An export must draw one artboard, named by its node ID, at a scale factor from 0.5 to 4.0 inclusive (output pixels per document unit). The interface exports the first artboard of the first page, which is the only one in the MVP ([KL-13](../../tasks/known-limitations.md#kl-13--one-artboard)). |
| FR-2 | **Size.** The output's width and height must each be the artboard's side multiplied by the scale, rounded up to a whole pixel; a product within 0.000001 of a whole number is that number, so that 1,080 at 1.1× is 1,188 and never 1,189. The content is not stretched to the rounded size: the scale applies to both axes, and a partial last column or row shows content or transparency. The dialog shows the size before the export (FR-18). |
| FR-3 | **PNG.** The PNG exporter must write an 8-bit, non-interlaced PNG with straight (not premultiplied) alpha: truecolor with alpha (RGBA) when the `transparent` option is on or any pixel of the output is not opaque, truecolor (RGB) otherwise. |
| FR-4 | **JPEG.** The JPEG exporter must write a baseline (sequential, Huffman-coded), 8-bit, three-component YCbCr JFIF file at a quality from 1 to 100 (default 90), with chroma subsampling 4:2:0 below quality 90 and 4:4:4 from 90. JPEG has no transparency: what is not opaque after the artboard and its content are drawn is flattened onto the `background` option's color (default white). An artboard with an opaque background therefore never shows that color. |
| FR-5 | **Transparent background.** The PNG exporter's `transparent` option must leave the artboard's own background paint out, so that the artboard's content stands on transparency. Without the option the artboard's background is drawn as on the canvas; an artboard that has no background, or a translucent one, still gives a PNG with transparency (FR-3). |
| FR-6 | **What is drawn.** The output must hold the artboard's background (unless FR-5) and its descendants as the canvas shows them: hidden nodes and the descendants of hidden nodes are left out, locked nodes are drawn. Never drawn: the pasteboard, other artboards and nodes outside the artboard's subtree, the artboard's outline and shadow, the transparency checkerboard, selection outlines, handles, the caret and every other overlay. Content is clipped to the artboard's bounds whatever its `clip_content` says. |
| FR-7 | **Exact scale.** Vector and text content must be rasterized at the export scale, not taken from content cached for the screen at another scale; images must be drawn from their working-resolution textures (SPEC-AST-001), never from a placeholder of an image still loading (FR-20). |
| FR-8 | **Metadata.** Files must carry no personal or environmental metadata: no text, time, software, author, location or resolution fields. A PNG holds an `sRGB` chunk with the perceptual rendering intent, and may hold the `gAMA` and `cHRM` chunks the PNG specification recommends beside it; it holds no `tEXt`, `zTXt`, `iTXt`, `tIME`, `eXIf`, `pHYs` or `iCCP` chunk. A JPEG holds the JFIF header and no EXIF, XMP, ICC or comment segment: untagged, to be read as sRGB. |
| FR-26 | **PNG compression.** The PNG exporter's `compression` option must be one of `fast`, `balanced` (default) and `small`. It changes the file's size and the encoding time only: the decoded pixels are the same for all three. |

### The export task

| ID | Requirement |
| --- | --- |
| FR-9 | **Progress and cancellation.** The task must report its progress with `Progress { task, fraction, stage }` events, where `task` is the request ID of its `Export` command, `stage` is `prepare`, `render` or `encode`, and `fraction` never decreases: 0 while preparing, from 0 to 0.7 by the share of tiles read back, and 0.7 from the start of encoding until the answer. `CancelTask { task }` must end the task at any stage: `Export` is answered with `export.cancelled` at once, a reply that arrives for it later is dropped, and no bytes are delivered. Cancelling a task that has ended, or an unknown one, succeeds and does nothing. |
| FR-10 | **Snapshot.** The task must draw the document as it was when `Export` was submitted, the preview of an interaction in progress included. Commands, undo, redo and input are handled between the task's steps and change the editor's document and canvas as always; they never change the output. |
| FR-19 | **One at a time.** A session must run at most one export task. `Export` while one runs is refused with `export.busy`. |
| FR-20 | **Settling.** Before a tile is accepted, every image the snapshot's artboard shows must have its texture or be known to be missing or undecodable, and every font its texts need must be loaded or known to be unavailable. The task asks for what is not loaded through the existing decode and font requests and waits in the `prepare` stage. A tile drawn while an image was still loading is drawn again. |
| FR-21 | **Missing images and fonts.** An image whose asset is missing or cannot be decoded must be exported as the canvas shows it, with its placeholder and icon (SPEC-EDT-009 FR-74), and a text whose font is unavailable with its substituted font (SPEC-TYP-001). The result then carries the warnings `export.missing_assets { count }` and `export.missing_fonts { count }`. The export does not fail for either. |
| FR-22 | **Tiles.** The output must be rendered in tiles of at most 2,048 px per side, and never more than the device's maximum texture dimension, left to right and top to bottom, each read back and copied to its place in one buffer of the output's size. The result must be the picture an untiled render of the same request gives: no seam, no shifted or doubled pixel at a tile boundary. An output of at most one tile's size is one tile. |
| FR-23 | **Encoding.** The output's pixels must be encoded outside the engine's thread. In the browser the task hands them to the host as the job `EncodeImage`, which runs in an encode worker started for this export and ended with it; ending the worker is how an encoding in progress is cancelled. Natively the same job runs synchronously (`LocalHost`). |
| FR-24 | **Failures.** The task must fail, with nothing delivered: with `export.device_lost` when the GPU device is lost before the last tile is read back (it is not retried; the user exports again after the canvas has recovered); with `gpu.unavailable` when the session has no renderer; with `export.out_of_memory` when the output's buffer cannot be reserved; with `export.encode_failed` when the encoder or its worker fails; and with `export.cancelled` when `NewDocument` or `LoadDocument` replaces the document or the session is disposed. |
| FR-25 | **Result.** `Export` must be answered with the file's bytes, its media type and file extension, the output's size, and the warnings of FR-21. Bytes cross every worker boundary by transfer, not by copy (SPEC-ENG-003 FR-11). |
| FR-33 | **Sessions.** `Export`, `CancelTask`, `ListExporters` and `EstimateExport` must be allowed in read-only sessions: an export changes nothing in the document, records no history step and emits no `DocumentDirty`. Without a document they fail with `session.no_document`. |

### Exporters, options and limits

| ID | Requirement |
| --- | --- |
| FR-14 | **Registry.** Every format must be an `Exporter` registered in the session's exporter registry under its ID, with its media type, file extension and options schema (a `ParamSchema` of SPEC-EDT-006). The task, the queries, the dialog and the CLI's `export` find formats and their options only through the registry: none of them names PNG or JPEG or one of their options in code. |
| FR-15 | **Limits.** An output must be at most 16,384 px per side ([NFR-34](../../product/non-functional-requirements.md#memory-and-limits)) and at most 67,108,864 pixels in all (64 Mpx, 256 MiB of pixels; [KL-46](../../tasks/known-limitations.md#kl-46--exports-are-limited-to-64-megapixels)). A larger request fails with `export.too_large`, which carries the requested size and both limits, before a snapshot is taken or anything is rendered. The limits are the same in the browser and natively. |
| FR-16 | **Options.** An export request's options must be checked against the exporter's schema before any work: an option the request leaves out takes its default; an unknown option, a value of the wrong kind, a number outside its range or not a whole number where the schema's precision is 0, and a choice not offered fail with `export.invalid_options`, naming the option. Nothing is clamped silently. A scale outside FR-1, or not a finite number, fails the same way; an exporter that is not registered fails with `export.unknown_format`; a target that is not an artboard of the document with `export.target_not_found`. |
| FR-17 | **`ListExporters`.** The query must answer with every registered exporter in registration order (PNG, then JPEG): its ID, media type, file extension, options schema, the defaults of its options, and whether its files can hold transparency. |
| FR-18 | **`EstimateExport`.** The query must answer, for an export request and without rendering: the output's size (FR-2); the error `Export` would fail with at once (FR-15, FR-16), if any; the largest scale, to two decimals rounded down, at which this artboard stays within FR-15 and FR-1; and a rough estimate of the file's size in bytes from the pixel count and the options alone (section 6). The estimate is a guide, not a promise: it does not look at the content. |

### Interface and delivery

| ID | Requirement |
| --- | --- |
| FR-27 | **Entry points.** The editor command `file.export` ("Export…") must open the export dialog. It is in the File menu after "Save to file…", has the shortcut `Mod`+`Shift`+`E`, and is the "Export" button at the end of the editor's header. It is enabled when a document with at least one artboard is open. While an export runs it opens the dialog in its running state (FR-30). |
| FR-28 | **Dialog.** The dialog must offer: the format, one entry per exporter of `ListExporters`; the scale, as the presets 0.5×, 1×, 2×, 3× and 4× and a field for any value of FR-1 with two decimals; the chosen exporter's options, as controls generated from its schema; a summary with the output's size in pixels and the estimated file size ("1,920 × 1,080 px · about 2.1 MB"); and the buttons "Export" and "Cancel". A change of any value updates the summary from `EstimateExport`. Adding an exporter or an option to a schema changes the dialog without a change to its code, beyond catalog messages. |
| FR-29 | **Validity.** While `EstimateExport` reports an error, "Export" must be disabled and the error's message shown in the dialog; for `export.too_large` it names the limit and the largest scale possible. When the document has missing images or unavailable fonts, the dialog says before the export that they will show as on the canvas (FR-21). |
| FR-30 | **Running.** While the task runs, the dialog must show a progress bar with the stage as text ("Preparing…", "Rendering…", "Encoding…") and "Cancel export"; its fields are disabled. The dialog may be closed while the export continues: the status bar then shows "Exporting… {percent}" with a button that opens the dialog again. Editing stays possible throughout (FR-10). |
| FR-31 | **Outcome.** On success the dialog must close, and a toast "Exported {file}" appears; warnings of FR-21 are a second toast with their counts. On failure the dialog, reopened if it was closed, shows the localized message of the error's code with what the user can do, and keeps the settings. A cancelled export shows no error: the dialog returns to its settings. |
| FR-11 | **File name.** The suggested file name must be the design's name by the rule of SPEC-EDT-009 FR-49 (characters that file systems refuse replaced by `-`, at most 100 characters, "Untitled design" when nothing is left), followed by `@{scale}x` when the scale is not 1, with the scale in its shortest decimal form (`@2x`, `@0.5x`, `@1.25x`), and the exporter's extension (`.png`, `.jpg`). |
| FR-12 | **Delivery.** The file must reach the user through the host. Where the browser has `showSaveFilePicker`, "Export" opens the picker first, within the user's action, with the suggested name and the format's type; the export starts when a file is chosen and its bytes are written through that handle when it ends; a dismissed picker starts nothing and shows nothing. Elsewhere the export starts at once and its bytes are handed to the browser as a download of the suggested name. Nothing is written before the task has succeeded: a cancelled or failed export leaves no partial file (section 9 has the empty file a picker may have created). |
| FR-32 | **Remembered settings.** The last used format, scale and each exporter's options must be remembered per browser in the preferences store and prefill the dialog. Stored values the current schemas refuse fall back to the defaults. Nothing of them is stored in the document. |
| FR-13 | **Command line.** `chromavel export <file> -o <out>` must export an artboard of a project file (or of a command script, as `chromavel render` does) through the same export task, with `--format png\|jpeg` (default: from the extension of `<out>`), `--scale`, `--quality`, `--background <RRGGBB>`, `--transparent`, `--compression fast\|balanced\|small`, `--page`, `--artboard` and `--adapter`. `--format` names an exporter of the registry by the last part of its ID or by its extension (`png`, `jpeg`, `jpg`), and each option flag sets the option of the chosen exporter's schema whose ID ends in the flag's name, so the command holds no list of formats. An option that the chosen format does not have, and every failure of FR-15 and FR-16, exits non-zero with the error's code and message and writes no file. Warnings (FR-21) are printed to standard error and do not change the exit status. |

The command this specification registers:

| Command ID | Title | Screens | What it does | Shortcut |
| --- | --- | --- | --- | --- |
| `file.export` | Export… | Editor | FR-27 | `Mod`+`Shift`+`E` |

The editor's File menu holds, in this order: New design…, Open file…; a separator; Save to file…, Export…, Rename design; a separator; Place image…; a separator; Back to your designs. The shortcut joins the map of SPEC-EDT-008 FR-36, matched by `key`.

## 4. Technical requirements

| ID | Requirement |
| --- | --- |
| TR-1 | **Time** ([NFR-20](../../product/non-functional-requirements.md#export)). The reference document exports to PNG at 1× within 3 s on the reference laptop, from the `Export` command to its answer. The reference document waits for T-0091; until then the time is measured on the 500-node design of the M3.11 tests (SPEC-EDT-009 T-30) at 1× and 2×, natively and in Chromium, and recorded (T-11). The bound is held on the reference document by T-0091. |
| TR-2 | **Fidelity.** [NFR-22](../../product/non-functional-requirements.md#export): the output at scale *s* matches the canvas at a zoom of *s* × 100% over the artboard within the "export versus screen" tolerance of the [testing strategy](../../development/testing-strategy.md#golden-image-tests). [NFR-23](../../product/non-functional-requirements.md#export): the browser's and the CLI's outputs of the same project file match within the cross-backend tolerance. |
| TR-3 | **Large outputs.** Outputs up to the limits of FR-15 are supported on every device by tiled rendering (FR-22), whatever the device's maximum texture size; this closes [TD-36](../../tasks/technical-debt.md). Larger requests fail with a clear error before work begins (FR-15). |
| TR-4 | **Responsiveness** ([NFR-21](../../product/non-functional-requirements.md#export)). Encoding never runs on the engine's thread or the page's. The task advances in steps, each at most one tile's render or one readback poll with its copy, and the engine's thread returns to its message loop after every step, so that input, commands and screen frames are served between steps. With the 500-node design in Chromium on the development machine, during an export at 2×: no main-thread task of the page attributable to the export exceeds 50 ms ([NFR-06](../../product/non-functional-requirements.md#interaction)), and input-to-frame latency of a pan that spans the export stays within [NFR-02](../../product/non-functional-requirements.md#interaction) (T-11). On CI these times are reported, and recorded as debt if they cannot be held there. |
| TR-5 | **Memory.** The output's buffer (4 bytes per pixel) is reserved fallibly before the first tile is rendered; a refusal is `export.out_of_memory`, not a panic. At no time do more than two copies of the uncompressed output exist across the workers, beside the encoded bytes and one tile: encoders convert the buffer in place and do not allocate a second one of its size. Rows are not streamed to the encoder in this milestone ([TD-49](../../tasks/technical-debt.md)). The encode worker's memory is released when the worker ends; the engine worker's WebAssembly memory, once grown for an output, stays grown until the page is reloaded and is reused. |
| TR-6 | **Straight alpha.** PNG pixels are un-premultiplied exactly for opaque pixels (unchanged) and fully transparent ones (0, 0, 0, 0), and rounded to nearest otherwise: `(v × 255 + a / 2) / a` in integers, capped at 255. Flattening for JPEG is `v + (b × (255 − a) + 127) / 255` per channel in integers, on the premultiplied value `v` and the background's channel `b`. Semi-transparent edges show no dark fringe. |
| TR-7 | **Untrusted input** ([security.md](../../architecture/security.md#untrusted-content)). Export requests are bridge messages: no request, option value or `CancelTask` makes the engine panic. The `EncodeImage` job checks that the pixel buffer holds exactly `width × height × 4` bytes and that the size is within FR-15 before it encodes. |
| TR-8 | **Additive protocol.** The bridge changes of section 7 are additive: `PROTOCOL_VERSION` does not change, and `just gen-types-check` passes with the regenerated types committed. `Progress` is the event SPEC-ENG-003 already declares. The op set, the document model and the file format do not change. |
| TR-9 | **Determinism.** For the same pixels and options, each encoder gives the same bytes natively and in WebAssembly, on every run: no time, random value or thread count enters a file. `EstimateExport` and the output's size are pure functions of the request and the artboard's size. The rendered pixels differ between backends only within TR-2. |
| TR-10 | **One implementation.** Rendering, tiling, un-premultiplication, flattening and encoding exist once, in Rust, and are the same code in the browser, the CLI and later the server. TypeScript moves bytes, shows progress and names the file; it never touches a pixel. The browser's own encoders (`canvas.toBlob`, `OffscreenCanvas.convertToBlob`) are not used. |
| TR-11 | **Licenses and size.** New dependencies are permissively licensed and pass `just deny` (section 12). The engine's WebAssembly binary stays within [NFR-10](../../product/non-functional-requirements.md#loading-and-size) and the editor route within NFR-11 (`just size-check`). |
| TR-12 | **Accessibility.** WCAG 2.2 AA for the dialog, the header button and the status bar's progress ([NFR-50](../../product/non-functional-requirements.md#accessibility)); everything is operable without a pointer, with no keyboard trap (NFR-51); controls are React Aria Components, each labeled; targets are at least 24 CSS px (NFR-54); progress is a progress bar with a text value; the start, completion, cancellation and failure are announced. |
| TR-13 | **Localization.** Every user-visible string and accessible name comes from the message catalog (SPEC-EDT-010 FR-24): the command's title, the dialog's texts, the exporters' names (`export.format.<id>`), option labels and choice labels keyed by the parameter IDs, stage names, the status bar's text, toasts and announcements, and the messages of the new codes. Pixel sizes, file sizes, percentages and scales are formatted with `Intl` in the negotiated locale. File names are the user's content. |
| TR-14 | **Browsers.** Chromium and Firefox are verified on Linux (section 10). WebKit runs the same code and cannot be run on the development machine; it is tested when CI returns (T-0215). No requirement depends on a device that is not Linux. The save picker is used only where it exists (Chromium); every flow has the download form. |
| TR-15 | **Privacy.** An export is made in the browser and written only where the user chose; nothing is sent anywhere. |

## 5. Architecture considerations

- **Export rendering** is the renderer's export mode ([rendering-engine.md](../../architecture/rendering-engine.md#export-rendering), SPEC-RND-001 FR-7): `RenderMode::Export` with `ExportArea::Artboard`, read back through `render_to_image`, with vector and text content refined without a texel budget, so at the exact scale (FR-7). It already draws no decoration and no overlay (FR-6), and a target the size of the artboard clips to it.
- **Two additive fields of export mode,** specified here and taken into SPEC-RND-001 by the task that builds them: `omit_artboard_background`, which leaves out the background paint of the exported artboard (FR-5; today it is always drawn), and `tile`, a whole-pixel rectangle of the output that becomes the target, with the page-to-pixel transform moved by its origin (FR-22). Tile origins are whole pixels and content is rasterized in node space at the same scale for every tile, so a stitched output is the untiled picture. The output's size moves to one function with the rounding of FR-2. An untiled request above the device's limit still fails with `render.target_too_large`: the export task never makes one, and SPEC-RND-001 TR-7 is met by it.
- **Where the code lives** ([ADR-026](../../architecture/technical-decisions.md#adr-026-raster-encoders-in-chromavel-imaging-the-exporter-registry-in-chromavel-engine)). The encoders are codecs and live in `chromavel-imaging`, which already holds the decoders and the PNG encoder of the clipboard's picture. The `Exporter` trait, the registry ([rust-engine-architecture.md](../../architecture/rust-engine-architecture.md#registries)) and the two exporters live in `chromavel-engine`: registries are created with the session there, and an options schema is a `ParamSchema`, an engine protocol type. `chromavel-io` is not involved, and `chromavel-core` stays free of I/O.
- **An exporter declares what it needs.** `Exporter::input` is `Raster` for both formats of this milestone; `VectorScene` for SVG and PDF comes with those formats. For raster input the exporter also gives a `RasterPlan` from its options: whether the artboard's background is left out. The task knows nothing else about a format.
- **`Export` is a submitted command** (`Session::submit`), like `ImportImage` and `Paste`: answered later, through `take_completed`, and refused by `Session::dispatch` with `session.deferred_command`. Its request ID is the task ID of `Progress` and `CancelTask`, so the protocol needs no second identifier.
- **The task is a state machine owned by the session** (`session::export`): *prepare* (validate, snapshot, reserve the buffer, settle), *render* (one tile at a time: submit its frame, poll its readback, copy it into the buffer), *encode* (the `EncodeImage` host request with the buffer, answered by `HostReply::Encoded`), then the answer. `Session::step_export` advances it by one step and says whether more can be done now. The engine worker calls it once per macrotask while a task is active, after pending messages, so the engine's thread yields after every step (TR-4) and the task keeps running when the page is hidden and animation frames stop. Readbacks are polled once per task, as the selection's picture and the thumbnail are.
- **Snapshot** ([TD-07](../../tasks/technical-debt.md)). The task clones the document when it starts. Documents are small, since pixels live in assets and caches, so a clone is acceptable until raster layers arrive. The renderer takes its document by reference per request (SPEC-RND-001 section 6), so drawing the snapshot between frames of the live document needs no second renderer; the task computes the text extents of the snapshot once. Content is cached by node and content key, so the snapshot's content and the live document's do not replace each other (T-7 checks the canvas as well as the output).
- **Settling** follows the decode scheduling of SPEC-AST-001: a frame that draws a loading placeholder marks its asset wanted, the session queues the decode, and the task draws that tile again when the reply has arrived (FR-20). It is the wait the test hook `Session::debug_capture` already does before it reads a frame back.
- **Encoding in a worker of its own.** `EngineClient` passes `EncodeImage` to an encode worker: a second instance of the job worker's script, started when the export starts and ended when it ends. The shared job worker runs one step at a time and also owns project storage (SPEC-EDT-009 FR-9), so an encoding of several seconds there would hold up autosave and image decodes, and it could not be stopped without stopping them. A worker per export is cancelled by ending it, and gives its memory back. Both workers call the same Rust function, `chromavel_engine::jobs::run`, which finds the exporter in the built-in registry; natively `LocalHost` calls it synchronously.
- **Pixels move once per boundary.** The output leaves the engine's WebAssembly memory as one `Uint8Array` (a copy), which is transferred to the page and on to the encode worker, and copied into that worker's memory; the encoded bytes take the way back and are transferred to the page with the answer. That is the two copies of TR-5. Sending tiles to the encoder as they are read back would need one copy and a stateful job; it is recorded as TD-49.
- **Flattening on the CPU.** The task renders JPEG exports on transparency like PNG exports and the encoder flattens (TR-6), instead of asking the renderer to clear the target with the background color: the arithmetic is then the same on every backend and is tested with numbers (T-3), and the renderer's `background` stays what `chromavel render` uses.
- **The dialog is generated.** `apps/web/src/features/export` asks `ListExporters` once, draws each option with the control the properties panel uses for its `ParamKind` (SPEC-EDT-006 FR-16: number field with slider, switch, color field, select), and holds the values as the request's `options`. It holds no knowledge of a format beyond catalog messages. The command is a `CommandSpec`; the File menu is generated from the registry ([frontend-architecture.md](../../architecture/frontend-architecture.md#commands-shortcuts-and-menus)).
- **Delivery reuses the project files' pickers** (`apps/web/src/editor/project-files.ts`: `showSaveFilePicker` where it exists, a download elsewhere, a dismissed picker as a cancellation) and the file-name rule (`file-name.ts`). The name is made in the interface, as the project file's is: the engine gives the extension, and the CLI takes `-o`.
- **The CLI** opens the file as `render` does, submits `Export` to its session and steps the task to its end with `LocalHost`. `chromavel render` stays the raw export of the golden harness.
- **Decisions forced:** ADR-026 for the crate placement, which changes the planned role of `chromavel-io`. Everything else is additive or inside a host: two fields of export mode, one job and one reply, three commands and queries, and the encode worker, recorded here.

## 6. Data structures

No document-model type changes.

The extension point (`chromavel-engine`; illustrative, the code is the reference):

```rust
pub type Params = BTreeMap<String, ParamValue>;      // by parameter ID

pub trait Exporter {
    fn id(&self) -> &FormatId;                        // "chromavel.export.png"
    fn media_type(&self) -> &str;                     // "image/png"
    fn extension(&self) -> &str;                      // "png"
    fn options_schema(&self) -> ParamSchema;          // its id is the exporter's
    fn defaults(&self) -> Params;                     // a value for every option
    fn alpha(&self) -> bool;                          // files can hold transparency
    fn input(&self) -> ExportInput;                   // Raster in this milestone
    /// How to render for these (validated) options.
    fn raster_plan(&self, options: &Params) -> RasterPlan;
    /// FR-18: bytes, from the pixel count and the options alone.
    fn estimate(&self, size: [u32; 2], options: &Params) -> u64;
    fn encode(&self, image: RasterImage, options: &Params) -> Result<Vec<u8>, EngineError>;
}

pub enum ExportInput { Raster }
pub struct RasterPlan { pub omit_artboard_background: bool }

/// RGBA8, premultiplied, gamma-encoded sRGB, rows top to bottom without padding.
pub struct RasterImage { pub width: u32, pub height: u32, pub pixels: Vec<u8> }

pub struct ExportLimits { pub max_side: u32, pub max_pixels: u64, pub tile: u32 }
// 16_384, 67_108_864, 2_048; tests construct smaller ones
```

Option validation is not the exporter's: the registry checks a request's options against `options_schema` and fills in `defaults` (FR-16) before an exporter sees them.

The options:

| Exporter | Parameter ID | Kind | Default | Label |
| --- | --- | --- | --- | --- |
| `chromavel.export.png` | `chromavel.export.png.transparent` | `Toggle` | off | Transparent background |
| `chromavel.export.png` | `chromavel.export.png.compression` | `Choice` of `"fast"`, `"balanced"`, `"small"` | `"balanced"` | Compression: Fast, Balanced, Smallest file |
| `chromavel.export.jpeg` | `chromavel.export.jpeg.quality` | `Number`, 1 – 100, step 1, precision 0, with a slider | 90 | Quality |
| `chromavel.export.jpeg` | `chromavel.export.jpeg.background` | `Color` without alpha | white | Background |

`compression` maps onto the `png` crate's `Fast`, `Balanced` and `High` levels. Every `ParamKind` used exists (SPEC-EDT-006 section 6); none is added.

The estimate of FR-18, in bytes per output pixel, before rounding to a whole number of bytes:

| Exporter | Bytes per pixel |
| --- | --- |
| PNG | 0.5, multiplied by 1.25 with `transparent`, and by 1.6 for `fast` or 0.95 for `small` |
| JPEG | Linear between these points of quality: 1 → 0.03, 50 → 0.1, 75 → 0.15, 90 → 0.3, 100 → 0.8 |

The numbers are a calibration for designs that mix flat areas, text and photos; a flat design gives a much smaller PNG and a full-bleed photo a larger one. T-0239 measured the 32 golden references, which are flat synthetic scenes of 128 – 800 px: PNG at `balanced` gave 0.01 – 0.29 bytes per pixel (median about 0.07), `fast` about 1.6 times that, `small` about 0.95 times; JPEG gave 0.02 – 0.17 at quality 50, 0.03 – 0.36 at 90 and 0.03 – 0.75 at 100. The table sits above those numbers because photos, which the scenes lack, give several times more; T-0243 measured the 500-node design of T-11 (499 flat rectangles on a white 1,920 × 1,080 px artboard): PNG at `balanced` was 9 KiB at 1× and 30 KiB at 2×, against estimates of 1,012 KiB and 4,050 KiB, about 0.004 bytes per pixel. That is the flat case the paragraph describes, so the table is unchanged; it may be corrected through this change log once the reference document (T-0091) gives a design with photos ([KL-48](../../tasks/known-limitations.md#kl-48--the-estimated-file-size-of-an-export-is-rough)).

The encoders (`chromavel-imaging`; illustrative):

```rust
pub enum PngCompression { Fast, Balanced, Small }
pub struct PngOptions { pub compression: PngCompression, pub keep_alpha: bool }
/// Straight alpha (TR-6); RGB when `keep_alpha` is off and every pixel is opaque (FR-3);
/// an sRGB chunk and no other metadata (FR-8). Converts `pixels` in place.
pub fn encode_png_image(width: u32, height: u32, pixels: Vec<u8>, options: &PngOptions)
    -> Result<Vec<u8>, EncodeError>;

pub struct JpegOptions { pub quality: u8, pub background: [u8; 3] }
/// Flattens onto `background` (TR-6); baseline, 4:2:0 below quality 90, 4:4:4 from 90 (FR-4).
pub fn encode_jpeg_image(width: u32, height: u32, pixels: Vec<u8>, options: &JpegOptions)
    -> Result<Vec<u8>, EncodeError>;

pub enum EncodeError { Size, OutOfMemory, Encoder(String) }
```

`encode_png` (the clipboard's picture and the thumbnail) keeps its signature and its output, always RGBA, and shares the un-premultiplication.

Renderer (`chromavel-render`; the two new fields of FR-5 and FR-22):

```rust
pub enum RenderMode<'a> {
    Screen { viewport: Viewport },
    Export {
        area: ExportArea<'a>,
        scale: f64,
        background: Option<Color>,
        omit_artboard_background: bool,   // new; false draws it, as before
        tile: Option<PixelRect>,          // new; None renders the whole output, as before
    },
}
pub struct PixelRect { pub x: u32, pub y: u32, pub width: u32, pub height: u32 }
```

Wire additions (illustrative; the generated types are the reference):

```ts
type ExportTarget = { type: "Artboard"; id: NodeId };
type ExportRequest = {
  target: ExportTarget;
  scale: number;                              // 0.5 – 4 (FR-1)
  format: string;                             // an exporter's ID
  options?: Record<string, ParamValue>;       // by parameter ID; defaults for the rest
};

type Command =
  | …
  | { type: "Export"; request: ExportRequest }          // submitted; FR-9
  | { type: "CancelTask"; task: number };               // the request ID of the Export

type CommandOutcome = {
  …;
  exported?: { bytes: Uint8Array; mediaType: string; extension: string;   // Export's answer
               size: [number, number]; warnings: EngineError[] };
};

type Query =
  | …
  | { type: "ListExporters" }
  | { type: "EstimateExport"; request: ExportRequest };

type QueryResult =
  | …
  | { type: "Exporters"; exporters: ExporterInfo[] }
  | { type: "ExportEstimate"; size: [number, number] | null;   // null without a valid target or scale
      bytes: number | null;                                     // null when the request is invalid
      maxScale: number | null;                                  // null when no scale of FR-1 fits
      error?: EngineError };                                    // what Export would fail with at once

type ExporterInfo = { id: string; mediaType: string; extension: string;
                      schema: ParamSchema; defaults: Record<string, ParamValue>; alpha: boolean };

type Job =
  | …
  | { type: "EncodeImage"; width: number; height: number; pixels: Uint8Array;
      format: string; options: Record<string, ParamValue> };
type HostReply =
  | …
  | { type: "Encoded"; bytes: Uint8Array };

// The Progress event of SPEC-ENG-003, as this task emits it:
// { type: "Progress"; task: number; fraction: number; stage: "prepare" | "render" | "encode" }
```

The remembered settings (`apps/web/src/stores/preferences.ts`; an additive field of preferences version 1, absent until the first export):

```ts
type ExportPreference = {
  format: string;                                           // an exporter's ID
  scale: number;
  options: Record<string, Record<string, ParamValue>>;      // by exporter ID, then parameter ID
};
```

**File-format impact: none.** Export settings are preferences of the browser, not document data, until M7.1.

## 7. API or engine interfaces

All bridge additions are additive: the protocol version does not change (SPEC-ENG-003 section 6).

| Interface | Kind | Description |
| --- | --- | --- |
| `Export { request }` | Command, submitted | Starts the export task (FR-9 – FR-25) and is answered when it ends, with `Exported { bytes, mediaType, extension, size, warnings }`; the bytes are transferred. Not a document change: no ops, no history step, nothing to undo, no `DocumentDirty`. Preconditions: a document, no task running, a valid request. Errors: the table below, `session.no_document`, `gpu.unavailable`; `Session::dispatch` refuses it with `session.deferred_command` |
| `CancelTask { task }` | Command | Ends the export task whose request ID is `task` (FR-9); answered `Done` at once, also for a task that has ended or never existed. No ops, no history step |
| `ListExporters` | Query | `Exporters { exporters }` (FR-17). Allowed without a document |
| `EstimateExport { request }` | Query | `ExportEstimate { size, bytes, maxScale, error? }` (FR-18). Never fails for an invalid request: the failure is its `error`. `session.no_document` without a document |
| `Progress { task, fraction, stage }` | Event | FR-9: one event when a stage begins and one per tile read back |
| `Job::EncodeImage { width, height, pixels, format, options }` → `HostReply::Encoded { bytes }` | Host job | FR-23. Run by `chromavel_engine::jobs::run` with the built-in exporter registry; a failure is `HostReply::Failed` with `export.encode_failed` or `export.out_of_memory` |
| `Session::step_export()` | Engine API | Advances the task by one step (section 5); says whether it is idle, waiting for a reply or a readback, or has more to do now |
| `LocalHost::run_export(&mut session, request)` | Engine API (native) | Submits `Export`, steps the task to its end and answers with its result; the CLI and the native tests use it |
| `Exporter`, `Registries::exporters`, `exporters::builtin()` | Rust API | Section 6. Built-in exporters register themselves when the session is created |
| `chromavel_imaging::encode_png_image`, `encode_jpeg_image` | Rust API | Section 6 |
| `RenderMode::Export { …, omit_artboard_background, tile }` | Renderer API | Section 6; SPEC-RND-001 is amended by the task that builds it |
| `stepExport`, `encodeJob` | `chromavel-wasm` | The task's step for the engine worker; the encode job for the encode worker |
| `EngineClient.export(request, onProgress?)` | `@chromavel/engine-client` | `{ task: number; result: Promise<Exported>; cancel(): void }`: submits `Export`, starts the encode worker, routes `EncodeImage` to it, and ends it when the task ends; `cancel` sends `CancelTask` and ends the worker. `listExporters()` and `estimateExport(request)` wrap the queries |
| `file.export` | Registry command | FR-27 |
| `ExportDialog`, `ExportStatus` | `apps/web` components | FR-28 – FR-31; the status bar's progress |
| `ProgressBar` | `@chromavel/ui` | React Aria's `ProgressBar` in the design system: a labeled bar with a value text, determinate or indeterminate |
| `chromavel export` | CLI | FR-13 |
| `chromavel compare` | CLI (changed) | Also reads JPEG files, decoded by `chromavel-imaging`, so that T-8 compares JPEG exports |
| Test hooks (test-hooks build only): `exports.pauseEncode(on)`, `exports.last()` | `window` hooks of `apps/web/src/app/test-hooks.ts` | The encode worker holds its reply until released, so that T-10 can cancel and edit during an export; the bytes and name of the last delivered export, for browsers without a way to read a download |

Error codes introduced:

| Code | Severity | When |
| --- | --- | --- |
| `export.target_not_found` | Error | The target is not an artboard of the document |
| `export.too_large` | Warning | The output exceeds FR-15; params: `width`, `height`, `maxSide`, `maxPixels`, `maxScale` |
| `export.invalid_options` | Error | An option or the scale fails FR-16; params: `option` |
| `export.unknown_format` | Error | No exporter of that ID |
| `export.busy` | Warning | An export task is already running (FR-19) |
| `export.cancelled` | Info | Cancelled (FR-9, FR-24); never shown as an error |
| `export.device_lost` | Error | The GPU device was lost during the task (FR-24) |
| `export.encode_failed` | Error | The encoder or the encode worker failed; the cause is the debug detail |
| `export.out_of_memory` | Error | The output's buffer or the encoder's could not be reserved; the message advises a smaller scale |
| `export.missing_assets`, `export.missing_fonts` | Warning | In `Exported.warnings` only (FR-21); params: `count` |

Existing codes used: `session.no_document`, `session.deferred_command`, `gpu.unavailable`. Each new code has a catalog message under `error.<code>`: "The artboard to export no longer exists.", "This image would be {width} × {height} px. The largest export is {maxSide} px per side and 64 megapixels; for this design that is a scale of {maxScale}×.", "An export setting is not valid.", "This file format is not available.", "An export is already running.", "Export cancelled.", "The graphics device was reset during the export. Export again.", "The image could not be encoded.", "There is not enough memory for an image of this size. Try a smaller scale.", "{count} missing images were exported as placeholders." and "{count} texts were exported with a substitute font."

## 8. UI requirements

The visual system is [apps/web/DESIGN.md](../../../apps/web/DESIGN.md); this section says what the controls are and how they behave.

- **Entry points.** FR-27: the File menu's "Export…" with its shortcut shown; the "Export" button at the end of the editor's header, before the properties toggle, with the same accessible name and a tooltip that shows the shortcut; `Mod`+`Shift`+`E`, which prevents the browser's own action (T-10 checks Chromium and Firefox; a browser that keeps the shortcut for itself is recorded under [KL-08](../../tasks/known-limitations.md#kl-08--shortcuts-reserved-by-the-browser)). All three are disabled without a document or an artboard.
- **Dialog.** A modal `Dialog` titled "Export", focus starting on the format. In order:
  - **Format:** a `Select` with one item per exporter, named from the catalog ("PNG", "JPEG").
  - **Scale:** a group labeled "Scale" of five toggle buttons (0.5×, 1×, 2×, 3×, 4×), of which the one equal to the value is pressed, and a number field "Custom scale" with the suffix "×", from 0.5 to 4 in steps of 0.25 by the arrow keys, two decimals; typing a value that is not a preset leaves no button pressed.
  - **Options:** the chosen exporter's controls in schema order, each labeled from the catalog; they change with the format, and values of the other format are kept for when the user switches back.
  - **Summary:** one line, "{width} × {height} px · about {size}", in a `status` region so that a change is announced politely, at most once per second.
  - **Notes:** the validity message of FR-29 as an inline error tied to the "Export" button (`aria-describedby`); the note on missing images and fonts.
  - **Buttons:** "Export" (primary, the default of `Enter`) and "Cancel".
- **States.** *Settings* as above. *Invalid:* "Export" disabled, the message shown. *Picker* (Chromium): the browser's save dialog over the dialog; dismissing it returns to the settings. *Running:* the fields are disabled; a `ProgressBar` labeled "Export progress" with the stage as its value text and a percentage, determinate while rendering and indeterminate while preparing and encoding; "Cancel export"; and "Close", which hides the dialog and leaves the export running. `Escape` while running closes the dialog and does not cancel. *Failed:* the error's message and suggestion as an alert, with the settings enabled again.
- **Status bar.** While an export runs and the dialog is closed: "Exporting… {percent}" as a button that opens the dialog, next to the save state. It is not a live region.
- **Outcome.** FR-31: the toasts "Exported {file}" and, with warnings, their counts; a failure while the dialog is closed opens the dialog in its failed state and moves focus to it.
- **Announcements.** Polite: "Export started", "Exported {file}", "Export cancelled". Assertive: the failure's message. Progress is exposed by the progress bar and is not announced step by step.
- **Keyboard.** `Tab` moves through format, scale buttons (one tab stop, arrow keys between them), the custom field, the options and the buttons; `Enter` in a field exports when "Export" is enabled; `Escape` closes. No pointer is needed anywhere (T-10).
- **Persistence.** FR-32: the dialog opens with the last used format, scale and options of this browser.
- **Localization.** TR-13. Layout uses logical properties.
- **Safari** (documentation only, unverified): no `showSaveFilePicker`, so the download form applies.

## 9. Edge cases

| Case | Expected behavior |
| --- | --- |
| Artboard with a fractional size × scale | The size is rounded up (FR-2); content is not stretched: the partial last column or row shows content or transparency (or the JPEG background) |
| A product a rounding error above a whole number (1,050 at 1.7×) | The whole number (FR-2) |
| Fully transparent artboard exported as JPEG | A solid picture of the background color |
| PNG without `transparent`, of an artboard with no background or a translucent one | RGBA with the transparency the artboard has (FR-5) |
| PNG with `transparent`, where content covers every pixel opaquely | Still RGBA (FR-3) |
| An image still loading when the export starts | The task waits in `prepare` and draws it at working resolution (FR-20); a loading placeholder is never exported |
| A missing or undecodable image | Exported as its placeholder with the icon, as on the canvas; `export.missing_assets` in the result (FR-21); the dialog said so before (FR-29) |
| A missing font | Exported with the substituted font; `export.missing_fonts` in the result |
| An asset texture evicted between two tiles | The tile that needs it draws a loading placeholder, is not accepted, and is drawn again after the decode (FR-20) |
| Document edited, undone or its selection changed during the export | The output is the snapshot (FR-10); the canvas shows the edits |
| Export started during a drag or while a text is edited | The snapshot holds the preview, as `SerializeDocument` gives it; the caret and the selection are overlays and are not exported |
| The exported artboard is deleted during the export | The output is unaffected (FR-10) |
| A hidden artboard | Drawn as the canvas draws it (FR-6): nothing. The output is fully transparent, or the background color for JPEG; the export does not fail |
| A second `Export` while one runs | `export.busy`; the interface never sends one: `file.export` opens the running dialog (FR-27) |
| User cancels while preparing or rendering | The task ends at its next step; the tile in flight is dropped; `export.cancelled` |
| User cancels during encoding | The encode worker is ended, which stops the encoder and frees its memory; `Export` is answered `export.cancelled`; no bytes are delivered. Natively the job is synchronous and cannot be interrupted: a host that answers after a cancellation has its reply dropped |
| `CancelTask` arrives after the task has answered | Succeeds and does nothing; the file is delivered |
| Device lost during the export | `export.device_lost`; the canvas recovers as always (SPEC-RND-001), and the user exports again ([KL-47](../../tasks/known-limitations.md#kl-47--an-export-interrupted-by-a-graphics-reset-is-not-resumed)) |
| No renderer (`gpu.unavailable`) | `Export` fails with `gpu.unavailable`; the dialog shows its message. `EstimateExport` still answers |
| A scale that makes the output exceed the limits | `EstimateExport` reports `export.too_large` with the largest scale; "Export" is disabled with the message (FR-29) |
| An artboard so large that no scale from 0.5 fits (above 16,384 px, which the interface cannot create) | `maxScale` is `null`; the message says the design is too large to export |
| The buffer cannot be reserved | `export.out_of_memory` before any tile is rendered; the message advises a smaller scale |
| The encode worker fails to start or stops with an error | `export.encode_failed`; the dialog offers to try again |
| Save picker dismissed by the user | Treated as a cancellation before the start: nothing runs, no message |
| The export is cancelled or fails after a file was chosen in the picker | Nothing is written to it. Chromium creates an empty file when a new name is chosen: the interface removes it where the handle allows (`FileSystemHandle.remove`) and otherwise leaves it empty; an existing file that was chosen to be replaced keeps its content |
| Writing through the chosen handle fails (permission withdrawn, disk full) | The error's message in the dialog, with the bytes offered as a download instead |
| The design is renamed during the export | The file has the name suggested when "Export" was pressed |
| File name with characters invalid on some platforms, or empty | Sanitized by the rule of FR-11; "Untitled design@2x.png" |
| The editor is left, or the tab closed, during an export | The session is disposed and the export ends without a file; leaving does not ask. Autosave is unaffected by an export |
| `NewDocument` or `LoadDocument` during an export | `export.cancelled` (FR-24) |
| An autosave or an image import during an export | Unaffected: encoding is not in the job worker (section 5) |
| Stored settings name an exporter or option that no longer exists | The defaults (FR-32) |
| Semi-transparent edges in a PNG | Correct straight-alpha values (TR-6) |
| Very small output (an artboard of 1 × 1 at 0.5×) | 1 × 1 px |
| Read-only session | Exports as any other (FR-33) |
| Remote transactions during an export (later milestones) | Applied to the live document; the output is the snapshot |

## 10. Testing scenarios

Encoder tests are in `crates/chromavel-imaging`; exporter, registry and task tests in `crates/chromavel-engine/src/session/export.rs` and `crates/chromavel-engine/src/exporters/`; golden and GPU tests run with `just test-golden` on the software adapter, scenes and references in `tests/golden/`; CLI tests in `crates/chromavel-cli/tests/`. Web unit and component tests run with a mock engine client. End-to-end tests run against the real engine in Chromium and Firefox on Linux, and in WebKit when CI returns: `apps/web/e2e/export.spec.ts`. No test needs a device that is not Linux.

The reference document does not exist until T-0091: T-1 runs on the existing golden scenes, and T-11 on the 500-node design of the M3.11 tests.

| ID | Level | Scenario | Covers |
| --- | --- | --- | --- |
| T-1 | Golden (engine, GPU; and in browsers) | The golden scenes `shapes`, `text-latin`, `image-100`, `clipping` and `group-opacity`, exported through the export task at 1× and 2×, decoded, equal the screen-mode render of the same scene at 100% and 200% over the artboard, within the "export versus screen" tolerance, leaving out the one-pixel border where screen mode draws the artboard's outline. In browsers, through the editor's session of the test-hooks build: the dialog's PNG of the `export` scene against the canvas capture at 100% and against its golden reference | FR-6, FR-7, TR-2 |
| T-2 | Golden and unit | Transparent PNG of the `premultiplied` and `shape-edges` scenes: the alpha channel equals the reference; edge pixels have the straight color of the shape, not a darker one, checked by number; the artboard's background is absent with `transparent` and present without; a hidden artboard gives a fully transparent output. Unit: un-premultiplication for alpha 0, 255 and every other alpha against the formula of TR-6, and a round trip to premultiplied within 1 | FR-3, FR-5, TR-6 |
| T-3 | Unit (imaging) | JPEG flattening: premultiplied pixels of several alphas onto white, black and a color equal the formula of TR-6 before encoding; an opaque picture is unchanged by any background; quality 89 gives 4:2:0 and 90 gives 4:4:4, read from the file's frame header; the file is baseline; a higher quality gives a larger file and a smaller error against the source | FR-4, TR-6 |
| T-4 | Integration (imaging, engine) | Outputs are read by code other than the encoder's: the PNG's chunks are walked by hand (signature, `IHDR` size, bit depth 8, color type 2 or 6, no interlace; only `IHDR`, `sRGB`, `gAMA`, `cHRM`, `IDAT`, `IEND` present; `sRGB` present) and its pixels decoded by the `png` decoder; the JPEG's segments are walked by hand (only JFIF `APP0`, tables, frame, scan; no `APP1`, `APP2`, `COM`) and it is decoded by `zune-jpeg`. Dimensions equal FR-2; RGB when opaque and RGBA otherwise; the three compression levels decode to the same pixels and `small` is not larger than `fast` on the scenes | FR-2, FR-3, FR-8, FR-26 |
| T-5 | Golden (engine, GPU) | Tiled export: with limits of 64 px per tile, the scenes of T-1 and a 2× export of `text-zoom-800` equal the single-tile export of the same request on the same adapter within the same-backend tolerance, and the rows and columns at tile boundaries differ no more than the rest; an output larger than the device's maximum texture dimension (forced small) succeeds; a size that is not a multiple of the tile has narrower last tiles | FR-22, TR-3 |
| T-6 | Integration (engine) | Cancel while preparing, between two tiles and with the encode request outstanding (the test drives the outbox by hand): `Export` is answered `export.cancelled` at once, the late `Encoded` reply is dropped, nothing is in `take_completed` twice, and a new `Export` starts afterwards. `CancelTask` for an ended and for an unknown task succeeds. `Progress` events: stages in order, `fraction` never decreasing, one per tile, the task ID equal to the request ID | FR-9, FR-19 |
| T-7 | Integration (engine, GPU) | Edit during export: between tiles the test moves, recolors and deletes nodes, undoes, and deletes the artboard; the output equals the export of the unedited document, and a screen frame drawn between tiles shows the edited document. A second `Export` during the first is `export.busy`. `NewDocument` during an export answers `export.cancelled`. No history step and no `DocumentDirty` from an export; the same in a read-only session | FR-10, FR-19, FR-24, FR-33 |
| T-8 | Integration (CLI; end-to-end) | CLI: `chromavel export` of the version 1 fixture and of a scene script, as PNG and JPEG, equals byte for byte what `LocalHost::run_export` gives for the same request. End-to-end: a design with shapes, a text and an image is exported from the dialog as PNG at 1× and 2× and as JPEG, saved to a `.chromavel` file, and exported from that file by `chromavel export` with the same options; `chromavel compare` finds each pair within the cross-backend tolerance (a looser one for JPEG only with its reason stated in the test), and the sizes are equal | FR-13, TR-2, US-3 |
| T-9 | Unit and property (engine) | Options: defaults fill in; unknown IDs, wrong kinds, quality 0, 101 and 89.5, an unknown compression and scales of 0.49, 4.01, NaN and infinity are `export.invalid_options` naming the option; an unknown format and a target that is a shape or absent have their codes. Limits: 16,384 and 16,385 per side, 67,108,864 and one more pixel, with the params of `export.too_large`. Sizes by FR-2, with the products that round. `EstimateExport`: size, error, `maxScale` (and `null`), the bytes of section 6's table. A property test sends arbitrary requests and option values: no panic, only the codes of section 7 | FR-1, FR-2, FR-15, FR-16, FR-18, TR-3, TR-7 |
| T-10 | End-to-end, keyboard only (`export.spec.ts`) | Without a pointer: `Mod`+`Shift`+`E` opens the dialog and the browser does nothing of its own; choose JPEG, a scale of 2× and a quality; the summary shows the size; `Enter` exports; the toast names the file, and the delivered file (the download, and in Chromium a stubbed `showSaveFilePicker`) has the suggested name and decodes in the browser at the summary's size. From the File menu and the header button as well. With `exports.pauseEncode`: the dialog shows progress, is closed, the status bar shows the export, a shape is drawn meanwhile, the dialog is reopened and "Cancel export" delivers nothing; a dismissed picker starts nothing; a scale that is too large disables "Export" with its message; the settings are there again after a reload | US-1, US-5, US-6, FR-12, FR-27 – FR-32, section 8 |
| T-11 | Performance (Chromium, `export.spec.ts`; Rust, release) | With the stored 500-node design: the time from `Export` to its answer for PNG at 1× and 2×, natively (software adapter and, where present, a hardware one) and in Chromium, reported and held to 3 s at 1× on the development machine; during the 2× export in Chromium, the longest main-thread task (none over 50 ms) and input-to-frame latency of a pan that spans the export, within NFR-02. NFR-20 on the reference document is measured by T-0091 | TR-1, TR-4 |
| T-12 | Unit (web) | File names: ordinary, empty, long and forbidden-character design names; scales 1, 2, 0.5, 1.25 and 1.5 give no suffix, `@2x`, `@0.5x`, `@1.25x`, `@1.5x`; both extensions; the suffix and extension survive the 100-character cut | FR-11 |
| T-13 | Unit (engine) | The registry: `ListExporters` gives PNG then JPEG with their schemas, defaults, media types, extensions and `alpha`; a third exporter registered by the test (a raw dump with one option) is listed, estimated and exported by `Export` without any other change, and its job runs through `jobs::run` with the test's registry | FR-14, FR-17, US-7 |
| T-14 | Unit (imaging; WebAssembly) | Determinism: a fixed picture with transparency encoded as PNG at each compression and as JPEG at qualities 50 and 95 has the SHA-256 the test states, natively and in the `chromavel-wasm` tests in Node; encoding twice gives the same bytes. A buffer of the wrong length is `EncodeError::Size`, never a panic | TR-7, TR-9 |
| T-15 | Integration (engine, GPU) | Settling: with a host that holds a decode reply, the task stays in `prepare` and accepts no tile; after the reply the output shows the image. A missing asset and an undecodable one are exported as placeholders with `export.missing_assets { count }`; a text in an unavailable font with `export.missing_fonts`; an asset texture evicted between tiles is decoded again and the tile redrawn | FR-20, FR-21 |
| T-16 | Unit and memory (engine, release) | A reservation that fails (a limit injected by the test) answers `export.out_of_memory` before any tile. Peak allocation during a 16 Mpx PNG export, measured natively as SPEC-AST-001 T-11 measures imports, is at most twice the output's bytes plus the file and one tile, and nothing of the output is retained after the answer | FR-24, TR-5 |
| T-17 | Integration (engine, GPU) | Device loss between two tiles (the renderer's test switch): `export.device_lost`, no bytes, the session recovers its renderer and a following `Export` succeeds. A session without a renderer answers `gpu.unavailable` and still answers `EstimateExport` | FR-24 |
| T-18 | Integration (CLI) | `chromavel export`: the format from `--format` (`png`, `jpeg`, `jpg`) and from the extension of `-o`, neither gives an error; `--quality` with PNG and `--transparent` with JPEG are refused; `--scale 5` exits non-zero with `export.too_large` or `export.invalid_options` and writes no file; `--page` and `--artboard` out of range; a project with a missing image writes the file, prints the warning to standard error and exits 0; `chromavel compare` reads two JPEG files | FR-13 |
| T-19 | Component (web) | The dialog with a mock client: formats from `ListExporters`; each `ParamKind` drawn with its control and label; an exporter and an option added by the test appear without a change to the component; switching format keeps each format's values; presets and the custom field stay in step; every change queries `EstimateExport` and updates the summary; an estimate with an error disables "Export" and shows its message; the missing-content note; the request sent by "Export"; running, closing and reopening, the status bar's entry; success, warnings, failure while closed, cancellation; `file.export` enabled only with an artboard, and its place in the File menu; the shortcut map's test with the new row | FR-27 – FR-31 |
| T-20 | Unit (web, engine-client) | Delivery: with a picker, it opens before `Export` is sent, a dismissal sends nothing, the bytes are written to the handle only after success, a cancellation and a failure write nothing and remove a file the picker created, a failed write offers the download; without a picker, one download of the suggested name. Preferences: the settings are stored after an export, restored, and replaced by defaults when a schema refuses them. `EngineClient.export`: the encode worker is started, receives the `EncodeImage` job by transfer, and is ended on success, failure and `cancel`; a worker error becomes `export.encode_failed` | FR-12, FR-23, FR-32 |
| T-21 | Accessibility (end-to-end, `export.spec.ts`) | axe finds no violation in the dialog in its settings, invalid, running and failed states and on the header button and the status bar's entry; the progress bar has a name and a value text; the announcements of section 8 reach the live regions; the pseudo-locale test covers the dialog and its messages | TR-12, TR-13 |

## 11. Acceptance criteria

The first seven are the milestone's.

- [x] PNG export at 1× matches the canvas at 100% zoom within tolerance, and at 2× at 200% (T-1).
- [x] Transparent PNG has correct alpha and no fringes (T-2).
- [x] JPEG quality and background options take effect (T-3, T-10).
- [x] Exports above the maximum texture size are seamless (T-5).
- [x] Export can be cancelled at every stage, and editing continues during export without changing the output (T-6, T-7, T-10).
- [x] CLI and browser outputs match within tolerance (T-8).
- [x] Adding another raster format requires only a new `Exporter` implementation and its registration (T-13, T-19, and by reading: the export task, the queries, the dialog and the CLI's `export` name no format and no option of one).
- [x] Files carry no metadata beyond the sRGB tagging of FR-8 and are read by decoders other than the encoder's (T-4).
- [x] Requests beyond the limits and invalid options are refused before any work, and no request makes the engine panic (T-9).
- [x] Loading images are waited for; missing images and fonts are exported as on the canvas with a warning (T-15).
- [x] The dialog is generated from the exporters' schemas, shows the pixel size and an estimate, remembers its settings, and delivers through the save picker or a download with the specified file name (T-12, T-19, T-20, T-10).
- [x] The whole flow works by keyboard alone, has no axe violation and no string outside the catalog (T-10, T-21). Axe in Chromium; in Firefox its runs crash the content process (TD-28).
- [x] Encoders give the same bytes natively and in WebAssembly (T-14), and memory stays within TR-5 (T-16).
- [x] A lost device fails the export with a clear message and the next export works (T-17).
- [x] Export of the 500-node design at 1× takes at most 3 s, and the editor stays responsive during an export (T-11). NFR-20 on the reference document is verified by T-0091, not by this milestone.
- [ ] The flows run in Chromium, Firefox and WebKit (T-1, T-8, T-10, T-21; WebKit when CI returns, T-0215). Verified in Chromium and Firefox; WebKit not verified.

## 12. Dependencies

| Kind | Item |
| --- | --- |
| Requires | [SPEC-RND-001](../rendering/compositor.md) export mode and read-back (M2.4); M2.5 – M2.7 so that all node kinds render ([SPEC-AST-001](../assets/local-asset-store.md) jobs and decode scheduling, SPEC-VEC-001, SPEC-TYP-001); [SPEC-ENG-003](../engine/engine-bridge.md) for submitted commands, host requests, `Progress` and transfers; [SPEC-EDT-006](../editor/properties-panel.md) for `ParamSchema` and its controls and the preferences store; [SPEC-EDT-009](../editor/project-lifecycle.md) for stored projects, the pickers, the file-name rule and the 500-node test design; [SPEC-EDT-010](../editor/application-shell.md) and [SPEC-EDT-008](../editor/clipboard-shortcuts-and-context-menus.md) for commands, dialogs, toasts and the shortcut map |
| Requires (decisions) | [ADR-026](../../architecture/technical-decisions.md#adr-026-raster-encoders-in-chromavel-imaging-the-exporter-registry-in-chromavel-engine), recorded with this specification; [ADR-023](../../architecture/technical-decisions.md#adr-023-host-requests-as-a-session-outbox-and-jobs-for-imaging); [ADR-009](../../architecture/technical-decisions.md#adr-009-color-pipeline) (sRGB output) |
| Third-party libraries | `png` 0.18 (PNG encoding with the `sRGB` chunk and compression levels; MIT OR Apache-2.0; pure Rust, builds for WebAssembly; already in the lockfile through `image`, now a direct dependency of `chromavel-imaging`). `jpeg-encoder` (baseline JPEG with selectable sampling factors, which the `image` crate's encoder does not offer; MIT OR Apache-2.0; pure Rust without dependencies, builds for WebAssembly; new: the task that adds it pins the version and confirms the license with `just deny` and the [dependency checklist](../../development/development-guidelines.md#adding-a-dependency)). No new npm package: React Aria's `ProgressBar` is part of `react-aria-components` |
| Enables | M7.1 (export framework, more formats, presets), server-side export (M6.5), T-0090 (the MVP journeys end to end), J1 |

## 13. Implementation checklist

Tasks in the [backlog](../../tasks/backlog.md): this specification's completion and approval is part of T-0081, which is split into T-0239 (steps 1 – 4, the encoders and the exporter registry), T-0240 (steps 5 – 9, the renderer and the export task), T-0241 (step 10, the CLI), T-0242 (steps 11 – 14, the engine client and the dialog) and T-0243 (steps 15 – 16, the browser tests and closing).

- [x] 1. `chromavel-imaging`: the PNG encoder on the `png` crate with straight alpha in place, RGB or RGBA, the `sRGB` chunk, the three compression levels and no other metadata; `encode_png` kept on the shared un-premultiplication (T-2's unit part, T-4's PNG part). Task: T-0239.
- [x] 2. `chromavel-imaging`: the JPEG encoder on `jpeg-encoder` (added with its license check) with flattening, quality and the subsampling rule (T-3, T-4's JPEG part); the determinism test natively and in WebAssembly (T-14). Task: T-0239.
- [x] 3. `chromavel-engine`: the `Exporter` trait, `Registries::exporters` with `exporters::builtin()`, the PNG and JPEG exporters with their schemas, defaults, plans and estimates; option validation and the limits (T-9, T-13). Task: T-0239.
- [x] 4. `ListExporters` and `EstimateExport` with their wire types, the generated types, and SPEC-ENG-003's tables; the calibration of the estimate recorded (T-9). Task: T-0239.
- [x] 5. `chromavel-render`: `omit_artboard_background` and `tile` in export mode, the size rule of FR-2 in one function; SPEC-RND-001 amended (T-2's golden part, T-5's renderer part). Task: T-0240.
- [x] 6. The export task in `session::export`: `Export` as a submitted command, the snapshot, the reserved buffer, tiles with read-back and stitching, `Session::step_export`, `Progress`; TD-36 closed (T-1 natively, T-5, T-16). Task: T-0240.
- [x] 7. Settling, and the warnings for missing images and fonts (T-15). Task: T-0240.
- [x] 8. `Job::EncodeImage` and `HostReply::Encoded` in `jobs::run` and `LocalHost`, with `LocalHost::run_export`; `CancelTask`, `export.busy`, and the failures of FR-24 (T-6, T-7, T-17). Task: T-0240.
- [x] 9. The wire types of `Export` and `CancelTask`, the generated types, SPEC-ENG-003's and SPEC-AST-001's tables; `stepExport` and `encodeJob` in `chromavel-wasm` with their tests in Node. Task: T-0240.
- [x] 10. `chromavel export`, and JPEG input for `chromavel compare` (T-8's CLI part, T-18); the command tables of `CLAUDE.md` and the development guidelines. Task: T-0241.
- [x] 11. `packages/engine-client`: the engine worker steps the task once per macrotask; `EngineClient.export`, `listExporters` and `estimateExport`; the encode worker and its routing (T-20's client part). Task: T-0242.
- [x] 12. `ProgressBar` in `packages/ui`; `file.export` with its menu entry, shortcut and header button; the dialog generated from the schemas with the summary and validity (T-19). Task: T-0242.
- [x] 13. Delivery through the save picker or a download, file names, and the remembered settings in the preferences store (T-12, T-20). Task: T-0242.
- [x] 14. The running state, the status bar's progress, cancellation, outcomes, toasts and announcements; the catalog messages of the new codes; the test hooks (T-19). Task: T-0242.
- [x] 15. `apps/web/e2e/export.spec.ts`: T-1's browser part, T-8's end-to-end part, T-10, T-11 and T-21, with the pseudo-locale test extended. Task: T-0243.
- [x] 16. Verify the acceptance criteria; update this specification's status, the milestone, the feature inventory (IO-01, IO-02, IO-11, IO-12), SPEC-EDT-008's shortcut map, the limitations (KL-04, KL-06, KL-46 – KL-48) and debt registers (TD-07, TD-36, TD-49), `CLAUDE.md` and the command table (`just test-e2e` gains `export.spec.ts`; `just test-rust` gains T-9's property test, T-14 and T-16; `just test-golden` gains T-1, T-2 and T-5). Task: T-0243.

## Open questions

All are resolved for this milestone; none blocks implementation.

| # | Question | Needed by | Resolution |
| --- | --- | --- | --- |
| 1 | Offer 16-bit PNG output? | After [OQ-09](../../architecture/open-questions.md#oq-09-color-management-beyond-srgb) | Not in the MVP: every compositor target is 8-bit until M4.1, so there is nothing more to write. Reconsidered with OQ-09 |
| 2 | Embed an ICC profile instead of the sRGB chunk? | M7.1 | Resolved for M3.12, 2026-12-20 (maintainer's standing instruction, 2026-12-16): the `sRGB` chunk for PNG and untagged JPEG (FR-8), which every viewer reads as sRGB and which adds no bytes that vary. Embedding a profile is decided with M7.1 and OQ-09 and would be an exporter option |
| 3 | Which crates hold the encoders and the exporter registry? | Step 1 | Resolved 2026-12-20 (maintainer's standing instruction, 2026-12-16): the encoders in `chromavel-imaging`, the trait, the registry and the exporters in `chromavel-engine`; `chromavel-io` is not involved (ADR-026) |
| 4 | Which JPEG encoder? | Step 2 | Resolved 2026-12-20 (maintainer's standing instruction, 2026-12-16): `jpeg-encoder`. The `image` crate's encoder always subsamples chroma 4:2:2 and cannot meet FR-4. The version and license are confirmed with `just deny` when it is added |
| 5 | How does `Export` run without blocking the engine? | Step 6 | Resolved 2026-12-20 (maintainer's standing instruction, 2026-12-16): a submitted command whose task the session owns and the engine worker steps once per macrotask, one tile or one readback poll per step; its request ID is the task ID of `Progress` and `CancelTask` |
| 6 | Is the output streamed to the encoder in rows (the draft's TR-5, 1.5 × the output)? | Step 6 | Resolved 2026-12-20 (maintainer's standing instruction, 2026-12-16): no. The tiles are stitched into one buffer that is encoded whole, at about twice the output in memory. Streaming is TD-49, due when outputs above 64 Mpx are wanted or with M7.1 |
| 7 | What are the size limits? | Step 3 | Resolved 2026-12-20 (maintainer's standing instruction, 2026-12-16): 16,384 px per side (NFR-34) and 64 Mpx in all, because a WebAssembly memory cannot hold 16,384² pixels twice. The same natively, so that a request is valid or not everywhere (KL-46) |
| 8 | How large is a tile? | Step 5 | Resolved 2026-12-20 (maintainer's standing instruction, 2026-12-16): at most 2,048 px per side, below every device's limit, so that tiling is the one path that every export above that size exercises, and a step stays short |
| 9 | Where is the pixel data encoded in the browser? | Step 11 | Resolved 2026-12-20 (maintainer's standing instruction, 2026-12-16): in an encode worker started for the export and ended with it, not in the shared job worker, where a long encoding would hold up autosave and decodes and could not be cancelled (section 5). The job and its Rust code are the same |
| 10 | What does cancelling during encoding do? | Step 8 | Resolved 2026-12-20 (maintainer's standing instruction, 2026-12-16): the request is answered `export.cancelled` at once and a late reply is dropped; in the browser the encode worker is ended, which stops the work. Natively the synchronous job cannot be interrupted |
| 11 | What happens when the device is lost during an export? | Step 8 | Resolved 2026-12-20 (maintainer's standing instruction, 2026-12-16): the export fails with `export.device_lost` and is not retried; the user exports again (KL-47). The draft's single retry would need the task to rebuild its place in a recovered renderer for a rare event |
| 12 | Are missing images exported as transparency (the draft) or as their placeholder? | Step 7 | Resolved 2026-12-20 (maintainer's standing instruction, 2026-12-16): as the placeholder with its icon, as SPEC-EDT-009 FR-74 already says for export, so that the file is what the canvas shows; the dialog warns before and the result carries a warning |
| 13 | Who flattens a JPEG onto its background, and what is the default? | Step 2 | Resolved 2026-12-20 (maintainer's standing instruction, 2026-12-16): the encoder, on the CPU, with stated integer arithmetic (TR-6), the same on every backend. The default is white: the artboard's own background is drawn before, so the draft's "artboard background, or white" is what results, without a default that depends on the document |
| 14 | When is a PNG written as RGB? | Step 1 | Resolved 2026-12-20 (maintainer's standing instruction, 2026-12-16): when `transparent` is off and every pixel is opaque, found by a scan in the encoder (FR-3) |
| 15 | How is the file size estimated? | Step 3 | Resolved 2026-12-20 (maintainer's standing instruction, 2026-12-16): from the pixel count and the options by the table of section 6, shown as "about"; no trial encoding. An estimate from the content waits for M7.1 (KL-48) |
| 16 | Is the file name made by the engine or the interface? | Step 13 | Resolved 2026-12-20 (maintainer's standing instruction, 2026-12-16): the interface, with the rule and code of the project file's name (SPEC-EDT-009 FR-49) and the scale suffix; the engine gives the extension. The draft's `suggested_name` leaves `ExportResult` |
| 17 | May two exports run at once? | Step 8 | Resolved 2026-12-20 (maintainer's standing instruction, 2026-12-16): no. One task per session; a second `Export` is `export.busy`, and the interface opens the running dialog instead |
| 18 | When does the save picker open? | Step 13 | Resolved 2026-12-20 (maintainer's standing instruction, 2026-12-16): before the export starts, within the user's action, as "Save to file…" does: after an export of several seconds the browser would refuse a picker. The bytes are written to the chosen handle at the end |
| 19 | Does the engine accept scales outside 0.5 – 4? | Step 3 | Resolved 2026-12-20 (maintainer's standing instruction, 2026-12-16): no, the range of FR-1 is checked by the engine for every host, the CLI included; wider ranges and fixed pixel sizes come with M7.1's presets |
| 20 | Is a new `ParamKind` needed for the options? | Step 3 | Resolved 2026-12-20 (maintainer's standing instruction, 2026-12-16): no. `Number`, `Toggle`, `Color` and `Choice` exist (SPEC-EDT-006) and cover the four options |
| 21 | How are T-1 and T-11 run before the reference document exists? | Step 15 | Resolved 2026-12-20 (maintainer's standing instruction, 2026-12-16): T-1 on existing golden scenes; T-11 on the 500-node design of the M3.11 tests, with NFR-20 on the reference document left to T-0091 and said so in the acceptance criteria |

## Change log

| Date | Change |
| --- | --- |
| 2026-12-20 | Approved under the maintainer's standing instruction, 2026-12-16 |
| 2026-12-20 | T-0239: steps 1 – 4 done. The estimate table of section 6 corrected from 1.0 bytes per pixel for PNG (× 1.25 fast, × 0.9 small) and 0.12 – 1.8 for JPEG to the values measured on the golden references; `jpeg-encoder` 0.7.1 is "(MIT OR Apache-2.0) AND IJG": the IJG license is permissive and asks for an acknowledgement, given in `README.md`, with a named exception in `deny.toml` |
| 2026-12-20 | Completed (T-0081): the export task as a submitted command stepped by the engine worker, with its snapshot, settling, tiles of 2,048 px stitched into one buffer, progress and cancellation; encoders in `chromavel-imaging` and the exporter registry in `chromavel-engine` (ADR-026), JPEG through `jpeg-encoder`; limits of 16,384 px per side and 64 Mpx (KL-46); encoding in a worker of its own per export; `ListExporters`, `EstimateExport` with a stated heuristic (KL-48), `export.busy`, `export.unknown_format` and `export.device_lost` (KL-47, replacing the draft's retry); missing images exported as placeholders; the dialog, delivery, file names and remembered settings specified; FR-15 – FR-33, TR-7 – TR-15 and T-13 – T-21 added. Changed from the draft: TR-5 is about twice the output without row streaming (TD-49); the JPEG background defaults to white; `suggested_name` left the result; `Exporter::encode` returns bytes instead of writing to a sink. T-0081 split into T-0239 – T-0243 |
| 2026-12-15 | Created |
| 2026-12-20 | T-0240 (steps 5 – 9): the renderer's `omit_artboard_background` and `tile`, the export task in `session::export` with `Session::step_export`, settling, the warnings, `Job::EncodeImage` with `HostReply::Encoded`, `LocalHost::run_export`, `CancelTask`, `export.busy`, the failures of FR-24, the wire and generated types, and `stepExport` and `encodeJob` in `chromavel-wasm`. Three choices made while building, by the maintainer's standing instruction, 2026-12-16: `Export` is answered in the field `exported` of `CommandOutcome`, which is one struct on the wire, rather than as a variant of its own (section 6 updated); the stage of `Progress` is the type `TaskStage`; and until the encode worker of T-0242 exists, the job worker answers `EncodeImage` with `export.encode_failed`, so that no encoding runs there (section 5). T-5 forces the tile limit small (32 and 64 px) rather than the device's maximum texture dimension, which no adapter lets a test lower; the task takes the smaller of the two, so the same code path is tested. T-15 found a renderer fault, fixed in the same change (SPEC-RND-001 change log): under a small asset budget a texture shown by cached content was evicted by the frame that drew it. T-16's peak for a 16 Mpx PNG export natively is 111 MiB, within the bound of 144 MiB (two outputs, one tile and the file); 31 MiB of the renderer's reusable memory stays after the answer and does not grow with a second export. T-11's times and the estimate's calibration on the 500-node design move to T-0243, where that design exists (the browser tests) |
| 2026-12-20 | T-0241 (step 10): `chromavel export` in `chromavel-cli/src/export.rs`, through `LocalHost::run_export`; `--format` and the option flags resolved through the registry; warnings on standard error. `chromavel compare` reads JPEG through `chromavel-imaging`. Two choices by the maintainer's standing instruction, 2026-12-16: without `--format`, an output whose extension no exporter has is refused with `export.unknown_format` rather than written as PNG; and the CLI checks only that an option flag's text is a value of the option's kind, leaving ranges and choices to the engine's check (FR-16), so that every refusal has the engine's code. Tests: the flag and format unit tests in `src/export.rs` and `src/image_file.rs`, and `tests/export.rs` (T-8's CLI part, T-18) in `just test-golden` |
| 2026-12-20 | T-0242 (steps 11 – 14): the engine worker steps the task once per macrotask; `EngineClient.export`, `listExporters` and `estimateExport`, with an encode worker per export (the job worker's script, named `chromavel-encode`) to which `EncodeImage` is routed; `ProgressBar` and `ToggleButtonGroup` in `packages/ui`; `file.export` with `Mod`+`Shift`+`E`, its File menu entry and the header's "Export" button; the dialog, delivery, file names and the remembered settings in `apps/web/src/features/export`; the status bar's "Exporting… {percent}"; the catalog messages and the test hooks. Choices by the maintainer's standing instruction, 2026-12-16: the job worker's server encodes any `EncodeImage` it is sent, and FR-23 is held by the client, which sends it only to the export's encode worker (the T-0240 refusal is gone); the file a picker created is removed after a cancellation or failure only while it is empty, read through `getFile`, so that a replaced file keeps its content; the settings are stored when the export starts, after the picker; "Export started" and "Export cancelled" are announced by a polite region inside the dialog, since the editor behind a modal is hidden from assistive technology, and "Exported {file}" by its toast; the warnings' toast joins their messages; leaving the editor cancels a running export and drops its outcome; `EstimateExport`'s largest scale is `max_scale` on the wire, as T-0239 generated it. Tests: T-12 in `apps/web/src/editor/file-name.test.ts`, T-19 in `features/export/ExportDialog.test.tsx`, T-20 in `features/export/deliver.test.ts`, `stores/preferences.test.ts` and the engine client's tests |
| 2026-12-20 | Implemented (T-0243, steps 15 – 16): `apps/web/e2e/export.spec.ts` with T-1's browser part, T-8's end-to-end part, T-10, T-11's browser part and T-21, the pseudo-locale test extended, and T-11 natively in `crates/chromavel-engine/tests/export_time.rs`. Choices made while testing, by the maintainer's standing instruction, 2026-12-16: T-1's canvas comparison uses the `shapes` scene, whose artboard is opaque, because the `export` scene's artboard is transparent and the canvas shows the pasteboard through it; the `export` scene is compared with its golden reference instead; both pictures leave out a border of 2 × the scale, where the canvas draws the artboard's outline. T-8 compares JPEG at quality 100, where a difference of one level in a pixel cannot move a block's coefficients across a quantization step, which the cross-backend tolerance is not made for. T-11 pans during a 4× export, because a 2× export of the design ends before a pan can span it. Found while testing and fixed: the format select was disabled until the exporters were known, so its initial focus was lost; it mounts again once they are known and when the settings return after an export. `Enter` in a number field did not export, because the field keeps the key to commit its text; the form is submitted after the render that holds the committed value. Starting an export disabled the focused field and left focus outside the dialog, where `Escape` did nothing; "Cancel export" now takes focus. The progress bar sets `aria-valuetext` itself while indeterminate, since React Aria drops it there, and the test hook's last delivery carries a serial so that two equal exports can be told apart. The estimate was calibrated on the 500-node design (section 6), and the table is unchanged. Verified natively and in Chromium and Firefox: fifteen of the sixteen acceptance criteria; T-21's axe runs are skipped in Firefox, where axe crashes the content process (TD-28). Not verified: WebKit, which waits for CI (T-0215) |
| 2026-12-21 | [SPEC-EDT-012](../editor/artboards-and-pages.md) (T-0264, M3.14): with several artboards the dialog exports the current artboard (the selected one, or the one holding the selection, else the active page's first) and names it; `file.export` needs an artboard on the active page (its FR-49). One artboard per export and the request stay as they are; a chooser and several files are M7.1's. FR-1's sentence about the interface and FR-27 are amended when that is built (T-0270) |
