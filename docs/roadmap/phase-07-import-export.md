# Phase 7 — Import and Export

**Goal:** Chromavel exchanges work with other tools: vector, print, web and legacy formats.

**Release:** v0.5 · **Status:** see [milestones.md](milestones.md#phase-7--import-and-export)

**Architecture to read first:** [image-processing.md](../architecture/image-processing.md#codecs), [rust-engine-architecture.md](../architecture/rust-engine-architecture.md#registries), [security.md](../architecture/security.md#untrusted-content).

**Phase exit:** a design exports to PNG, JPEG, WebP, SVG, PDF and GIF from one dialog; an SVG logo and a layered PSD import into editable nodes with a report of anything that could not be converted.

**Rules for every importer and exporter in this phase:**

1. Registered through the importer and exporter registries; no format is special-cased in the engine.
2. Importers produce an **import report**: what was converted exactly, approximated, rasterized or dropped.
3. Importers enforce input limits and have a fuzz target before release.
4. Exporters declare an options schema that drives the export dialog.
5. Anything an exporter cannot represent is rasterized at a chosen resolution rather than silently omitted, and the user is told.

---

## M7.1 — Export framework and WebP

- **Objective:** a general export system replacing the MVP's single-purpose dialog.
- **Scope:** export presets per artboard and per node (format, scale, suffix); export selected artboards, selected layers, or individual layers as separate files; batch export to a ZIP archive or a directory; resolution presets (1×, 2×, 3×, custom width or height); WebP encoding (lossless and lossy); background options; tiled export for very large outputs.
- **Features:** IO-03, IO-09, IO-10, IO-11 (complete).
- **Technical considerations:** write SPEC-EXP-002 first; resolve [OQ-14](../architecture/open-questions.md#oq-14-lossy-webp-encoding); export presets are document data; layer export renders the node in isolation with its effects; file naming rules must be deterministic and collision-free.
- **Dependencies:** M3.12, M3.14.
- **Deliverables:** export job model; redesigned export dialog; WebP exporter; CLI support for presets; ADR for OQ-14.
- **Testing:** golden tests per format and scale; batch naming tests; cancellation; lossy WebP visual-difference bound.
- **Performance:** batch of twenty artboards streams results without holding all encoded files in memory.
- **Acceptance criteria:**
  - [ ] Any combination of artboards and layers exports in one action.
  - [ ] Presets persist in the file and are honored by the CLI.
  - [ ] Layer exports include effects and exclude other layers.
- **Complexity:** Medium

## M7.2 — SVG import

- **Objective:** SVG files become editable native nodes.
- **Scope:** import as a new document or as nodes into the current document; mapping of shapes, paths, groups, transforms, fills, strokes, gradients, opacity, clip paths, masks, text, embedded images and blend modes onto Chromavel nodes; simplified handling of `use`, styles and nested viewports through a normalizing parser; unsupported features (filters, patterns beyond supported fills, animation, scripts) rasterized or dropped with a report; SVG upload to the asset library and icon insertion as vectors.
- **Features:** IO-04 (import), VG-05 (import), AS-02, IO-08.
- **Technical considerations:** write SPEC-EXP-003 first; use a normalizing SVG library, then map its simplified tree; SVG is untrusted: no external references, scripts or entity expansion; text import keeps text editable when the font is available and converts to paths otherwise (user choice).
- **Dependencies:** M5.1, M5.2; M5.10 for clip paths and masks.
- **Deliverables:** importer; import report UI; fuzz target; conformance corpus under `tests/fixtures/svg/`.
- **Testing:** render-comparison of imported documents against a reference SVG renderer on a corpus with a per-file tolerance; malicious SVG corpus; report accuracy tests.
- **Performance:** a 5,000-element SVG imports within 2 s.
- **Acceptance criteria:**
  - [ ] Corpus files in the "supported" set match the reference renderer within tolerance and remain editable.
  - [ ] Unsupported features appear in the import report.
  - [ ] No network request is made while importing any SVG.
- **Complexity:** Large

## M7.3 — SVG export

- **Objective:** designs export as clean, standards-compliant SVG.
- **Scope:** export artboards or selections; native mapping for shapes, paths, groups, transforms, fills, strokes, gradients, opacity, clipping, masks, blend modes; text as text with font references or converted to outlines (option); images embedded or linked; rasterized fallback for adjustments, effects and anything without an SVG equivalent, embedded as images; options for precision and ID naming.
- **Features:** IO-04 (export), VG-05 (export).
- **Technical considerations:** write SPEC-EXP-004 first; image nodes with adjustments are exported with adjustments baked into the embedded image; output must not include editor-only data; stable, readable output with layer names as IDs where valid.
- **Dependencies:** M5.2.
- **Deliverables:** exporter; options schema.
- **Testing:** export then render with a reference SVG renderer and compare with Chromavel's own render; re-import round trip for the supported subset; XML validity.
- **Performance:** 5,000 nodes export within 1 s excluding rasterized fallbacks.
- **Acceptance criteria:**
  - [ ] Exported SVG renders in browsers and a reference renderer matching the canvas within tolerance.
  - [ ] Vector content stays vector; only declared fallbacks are rasterized.
  - [ ] Export then import of supported content preserves editability.
- **Complexity:** Medium

## M7.4 — PDF export

- **Objective:** print- and share-ready PDF output.
- **Scope:** one PDF page per artboard; vector paths, gradients and text with embedded subset fonts; images embedded with appropriate compression; transparency; rasterized fallback for adjustments, effects and unsupported blend cases at a chosen resolution; document metadata; optional bleed and crop marks using the document's physical size.
- **Features:** IO-05.
- **Technical considerations:** write SPEC-EXP-005 first; resolve [OQ-13](../architecture/open-questions.md#oq-13-pdf-library); font embedding must respect font permissions; sRGB output only until [OQ-09](../architecture/open-questions.md#oq-09-color-management-beyond-srgb) is decided, stated clearly in the dialog; selectable text is an accessibility benefit and should be preserved wherever possible.
- **Dependencies:** M5.1, M5.5.
- **Deliverables:** exporter; options schema; ADR for OQ-13.
- **Testing:** rasterize exported PDFs with a reference PDF renderer and compare; text extraction test; validation with a PDF checker; fonts-not-embeddable case.
- **Performance:** twenty-page presentation exports within 10 s.
- **Acceptance criteria:**
  - [ ] Text is selectable and uses embedded subset fonts.
  - [ ] Output passes a PDF validity check and renders consistently in common viewers.
  - [ ] Rasterized regions are limited to declared fallbacks at the chosen resolution.
- **Complexity:** Large

## M7.5 — GIF export

- **Objective:** static and simple multi-frame GIF output.
- **Scope:** export an artboard as a static GIF; export several artboards as frames with a per-frame delay; palette quantization and optional dithering; transparency (binary). Timeline-driven animation export is M11.4.
- **Features:** IO-06.
- **Technical considerations:** write SPEC-EXP-006 first; quantization quality and file size trade-offs exposed as a small set of options.
- **Dependencies:** M7.1.
- **Deliverables:** exporter; options schema.
- **Testing:** decode with an independent decoder and compare frames; palette edge cases.
- **Performance:** ten 1080 × 1080 frames encode within 5 s.
- **Acceptance criteria:**
  - [ ] Frames, delays and loop count are correct in independent viewers.
  - [ ] Transparency exports without halo artifacts on the chosen matte color.
- **Complexity:** Small

## M7.6 — PSD import

- **Objective:** bring existing layered Photoshop files into Chromavel with as much structure as is reasonable.
- **Scope:** as defined in the [PSD feasibility table](../product/competitive-analysis.md#psd-feasibility): raster layers, groups, names, visibility, opacity, blend modes, layer masks, clipping masks, the composite preview; best-effort editable text; adjustment layers that have a Chromavel equivalent; everything else rasterized from stored previews or reported. Large-document (PSB) support is evaluated, not promised.
- **Features:** IO-07 (import), IO-08.
- **Technical considerations:** write SPEC-EXP-007 first, including an explicit supported-feature matrix; implement from the published format documentation; raster layers become image nodes referencing extracted assets (or raster layers after M8.1); memory discipline for large files (streaming channel decode); color modes other than 8-bit RGB are converted with a notice or rejected.
- **Dependencies:** M4.4, M4.7, M5.10.
- **Deliverables:** importer; import report; fuzz target; fixture corpus with license-clean files.
- **Testing:** compare the imported document's render with the file's embedded composite for the supported subset; report accuracy; malformed-file corpus; memory ceiling test.
- **Performance:** a 200 MB PSD with 50 layers imports within 15 s and within the memory budget.
- **Acceptance criteria:**
  - [ ] Files using only supported features match the embedded composite within tolerance.
  - [ ] Every unsupported feature encountered is listed in the import report.
  - [ ] No file can crash or hang the importer.
- **Complexity:** Very Large — split by feature group (structure, masks, text, adjustments) before starting.

## M7.7 — Extended raster formats

- **Objective:** accept more image formats users have.
- **Scope:** evaluate and add decoders for AVIF, TIFF and HEIC; 16-bit inputs reduced to the working depth with dithering; animated GIF and WebP import as first frame with notice (frames usable after Phase 11); embedded color profile conversion to sRGB.
- **Features:** IO-08.
- **Technical considerations:** write SPEC-EXP-008 first; HEIC has patent and library-licensing concerns and may be supported only through host platform decoders; each decoder must pass the dependency checks and fuzzing; profile conversion relates to [OQ-09](../architecture/open-questions.md#oq-09-color-management-beyond-srgb).
- **Dependencies:** M2.5.
- **Deliverables:** decoders behind the importer registry; evaluation record per format.
- **Testing:** decode corpora; malformed files; color-profile reference images.
- **Performance:** decode times within 1.5× of JPEG for equal pixel counts, or documented.
- **Acceptance criteria:**
  - [ ] Each added format decodes its corpus correctly and survives fuzzing.
  - [ ] Images with non-sRGB profiles display correctly converted.
  - [ ] Formats not added have a recorded reason in [known-limitations.md](../tasks/known-limitations.md).
- **Complexity:** Medium

## M7.8 — PSD export

- **Objective:** hand layered files to Photoshop users.
- **Scope:** write PSD with groups, layer names, visibility, opacity, blend modes and raster layers; every node rasterized to a layer at document resolution; masks as layer masks; composite preview included. Text, effects and adjustments are flattened into their layers.
- **Features:** IO-07 (export). Priority P3.
- **Technical considerations:** write SPEC-EXP-009 first; verify output in at least two independent PSD readers; state the limitations in the export dialog.
- **Dependencies:** M7.6.
- **Deliverables:** exporter.
- **Testing:** export then import through M7.6 and compare; open in independent readers.
- **Performance:** proportional to pixel count; a 4K document with 50 layers within 20 s.
- **Acceptance criteria:**
  - [ ] Exported files open in independent readers with correct layer structure and appearance.
  - [ ] Round trip through Chromavel's importer preserves structure.
- **Complexity:** Large
