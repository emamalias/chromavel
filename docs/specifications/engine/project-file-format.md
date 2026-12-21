# SPEC-ENG-004 — Project File Format

| | |
| --- | --- |
| **Status** | Implemented |
| **Milestone** | [M2.8](../../roadmap/phase-02-core-engine.md#m28--project-file-format) |
| **Features** | IO-13; PR-10, PR-11, PR-15 |
| **Priority** | P0 |
| **Owner crates and packages** | `chromavel-io`, `chromavel-core` (schema types) |
| **Last updated** | 2026-12-16 |

## 1. Feature overview

Defines format version 1 of the `.chromavel` container and the JSON encoding of the document, plus the rules for validation, migration and forward compatibility. This document is the public format specification required by [PR-15](../../product/product-requirements.md#projects-and-data).

Out of scope: browser storage layout (SPEC-EDT-009) and server storage (Phase 6), both of which reuse the same `document.json`.

## 2. User stories

- **US-1:** As a user, I want one file that contains my whole project so that I can back it up or send it to someone.
- **US-2:** As a user, I want old files to keep opening in new versions.
- **US-3:** As a developer, I want to read and generate project files with ordinary tools.

## 3. Functional requirements

| ID | Requirement |
| --- | --- |
| FR-1 | A project file must be a ZIP archive with the entries in section 6. |
| FR-2 | `document.json` must fully describe the document model of SPEC-ENG-001. |
| FR-3 | Every asset referenced by the document must be present under `assets/` named by its SHA-256 hash (with an extension for convenience, ignored on read), unless marked external by a future version. |
| FR-4 | The writer must omit properties equal to their defaults and must write object keys in a stable order. |
| FR-5 | Saving a loaded document without changes must produce a semantically identical `document.json`. |
| FR-6 | The reader must preserve unknown members of the document, of pages and of nodes, and unknown node kinds, and write them back unchanged. Nested values (paints, strokes, geometry, text style and box, asset entries) are closed in version 1: an unknown member there is a schema error, and adding one needs a format version. |
| FR-7 | The reader must apply migrations in sequence from the file's version to the current version before deserialization. |
| FR-8 | The reader must refuse files with a `format_version` greater than it supports, reporting both versions. |
| FR-9 | The reader must validate limits (section 4) before allocating memory proportional to untrusted values. |
| FR-10 | A document with missing or corrupt assets must still open; affected assets are reported. |
| FR-11 | The writer must include a thumbnail when a renderer is available. |
| FR-12 | Writing must be atomic from the caller's perspective: either a complete valid archive is produced or an error. |

## 4. Technical requirements

| ID | Requirement |
| --- | --- |
| TR-1 | Limits enforced on read (defaults, configurable): archive entries ≤ 10,000; `document.json` ≤ 64 MB uncompressed; single asset ≤ 256 MB; total uncompressed ≤ 4 GB; compression ratio per entry ≤ 200:1, checked once an entry exceeds 1 MB uncompressed (small, repetitive entries compress beyond any ratio); JSON nesting depth ≤ 192 (a node at the deepest allowed depth, 64, sits at JSON depth 131, with its values below it). |
| TR-2 | Entry names are matched against the allowed patterns; names are never used as file system paths ([security.md](../../architecture/security.md#untrusted-content)). Duplicate names, and entries whose local and central headers disagree, make the archive corrupt. |
| TR-3 | Serialization and deserialization of the reference document excluding asset bytes under 100 ms. |
| TR-4 | Assets are streamed; the whole archive is never required in memory at once. |
| TR-5 | The loader is fuzz-tested and never panics. |
| TR-6 | Floating-point values are written with the shortest representation that round-trips. |

## 5. Architecture considerations

- Decision: [ADR-008](../../architecture/technical-decisions.md#adr-008-project-file-is-a-zip-container-with-json-and-content-addressed-assets). Overview: [data-model.md](../../architecture/data-model.md#project-file-format).
- The JSON encoding lives next to the model in `chromavel-core` (`format`: the serde representations of the op format, nested, with `document_to_value` and `document_from_value` on a `serde_json::Value`); the bytes, the container, migrations and limits live in `chromavel-io`, on the `zip` crate (MIT) with Deflate through `flate2`, which the engine already contains.
- Archives are read and written where the files are: by `chromavel-io` in the CLI, and in the browser by the host side that owns the asset store (SPEC-EDT-009). The session sees only `document.json` (`SerializeDocument`, `LoadDocument`) and takes asset bytes from its asset store as before.
- Migrations operate on a generic JSON value tree, not on Rust model types, so old shapes never need to exist as Rust structs.
- The same `document.json` encoding is the payload for clipboard node data (subset), autosave and server versions.
- Compatibility policy: [release-strategy.md](../../development/release-strategy.md#file-format-compatibility).

## 6. Data structures

### Container

| Entry | Required | Content |
| --- | --- | --- |
| `manifest.json` | Yes; must be the first entry | See below |
| `document.json` | Yes | The document |
| `assets/<sha256-hex>.<ext>` | Per referenced asset | Original bytes. The extension follows the media type (`png`, `jpg`, `webp`, `gif`, otherwise `bin`); readers ignore it and also accept the hash alone. Stored without recompression when already compressed (the image types), deflated otherwise |
| `thumbnail.png` | No | At most 512 px on the longest side |
| `rasters/…` | Reserved | Phase 8 |
| Any other entry | — | Ignored on read and not written back ([KL-26](../../tasks/known-limitations.md)) |

### `manifest.json`

```json
{
  "format": "chromavel",
  "format_version": 1,
  "generator": { "name": "Chromavel", "version": "0.1.0" },
  "document_id": "0f3c9a1e5b7d4c2a9e8f7a6b5c4d3e2f",
  "created": "2026-12-15T10:00:00Z",
  "modified": "2026-12-15T10:42:11Z"
}
```

### `document.json` (abridged example)

```json
{
  "id": "0f3c9a1e5b7d4c2a9e8f7a6b5c4d3e2f",
  "name": "Summer sale",
  "color_space": "srgb",
  "assets": {
    "3f2a…c1": { "media_type": "image/jpeg", "byte_length": 2481930, "name": "beach.jpg",
                 "image": { "width": 4032, "height": 3024, "has_alpha": false,
                            "orientation": 1, "has_color_profile": false } }
  },
  "pages": [
    {
      "id": "a1…", "name": "Page 1",
      "children": [
        {
          "id": "b2…", "kind": "artboard", "name": "Post",
          "size": [1080, 1080],
          "background": { "type": "solid", "color": [1, 1, 1, 1] },
          "children": [
            { "id": "c3…", "kind": "image", "name": "beach",
              "transform": [1, 0, 0, 1, 0, 180], "size": [1080, 810],
              "asset": "3f2a…c1",
              "adjustments": [
                { "id": "chromavel.adjust.exposure", "params": { "stops": 0.4 } }
              ] },
            { "id": "d4…", "kind": "shape", "name": "Banner",
              "transform": [1, 0, 0, 1, 90, 760], "size": [900, 200],
              "geometry": { "type": "rectangle", "corner_radii": [24, 24, 24, 24] },
              "fill": { "type": "solid", "color": [0.1, 0.2, 0.6, 1] } },
            { "id": "e5…", "kind": "text", "name": "Headline",
              "transform": [1, 0, 0, 1, 130, 810],
              "content": "Summer sale",
              "style": { "family": "Inter", "weight": 700, "size": 96,
                         "fill": { "type": "solid", "color": [1, 1, 1, 1] } },
              "box": { "mode": "fixed_width", "width": 820 },
              "align": "center" }
          ]
        }
      ]
    }
  ]
}
```

### Encoding rules

| Topic | Rule |
| --- | --- |
| Tree | Nodes are nested in `children` arrays in back-to-front order; `parent` is implied by nesting and not written |
| Members | A node has the members of the op format (SPEC-ENG-002 section 6) without `parent`, so both formats share one encoding; an unknown kind writes its tag in `kind` and its other members beside the common ones. An unknown kind's `children` hold nodes only when every element is an object; otherwise they are data |
| Document | `id`, `name`, `color_space` (`srgb`), `dpi` (omitted when 96), `assets` (by hash; each entry is SPEC-AST-001's asset reference without its hash), `pages` |
| Page | `id`, `name`, `children` (omitted when empty), `guides` (from M3.13, omitted when empty: objects `{ id, axis: "horizontal" \| "vertical", position }` in page order, which keep unknown members; [SPEC-EDT-011](../editor/rulers-guides-snapping.md) section 6), `extensions` |
| Key order | Members sorted by name (Unicode code point order), at every level |
| Layout | Two-space indentation, as written by `serde_json`'s pretty printer; readers accept any whitespace |
| IDs | 32 lowercase hexadecimal characters |
| Node kind | `kind` string tag: `artboard`, `group`, `shape`, `image`, `text`; unknown tags preserved |
| Transform | Array of six numbers `[a, b, c, d, e, f]` (column-major affine); omitted when identity |
| Sizes and points | Two-element arrays |
| Colors | Four-element arrays, sRGB, non-premultiplied, 0 to 1 |
| Enumerations | `snake_case` strings |
| Defaults | Omitted: `opacity` 1, `visible` true, `locked` false, `blend_mode` `normal`, empty arrays and maps |
| Tagged unions | Object with a `type` member |
| Extensions | `"extensions": { "<namespace>": <any JSON> }` on document, page or node |
| Text | JSON strings (UTF-8); no normalization applied |
| Numbers | Finite only; `NaN` and infinities are invalid. `f32` values (opacity, color components) are written with the shortest digits that read back as the same `f32` |

A machine-readable JSON Schema for version 1, [project-file-format.schema.json](project-file-format.schema.json), is generated from the Rust types (`just gen-schema`; a test fails while it is stale) and committed next to this specification. It describes what this version writes: unknown members of the document, pages and nodes, and nodes of unknown kinds, are allowed; nested values are closed.

**File-format impact:** this specification defines version 1.

## 7. API or engine interfaces

| Interface | Kind | Description |
| --- | --- | --- |
| `chromavel_io::write_project(doc, assets, thumbnail, writer)` | Rust | Streams an archive |
| `chromavel_io::read_project(reader, limits) -> LoadedProject` | Rust | Manifest, migrated document, asset index, load report |
| `chromavel_io::document_to_json(doc)`, `document_from_json(bytes, version, limits)` | Rust | Document only, with migrations and limits; used by the session, autosave and the server |
| `chromavel_core::document_to_value(doc)`, `document_from_value(value, limits)` | Rust | The encoding on a JSON value, after migration; validation and clamping |
| `Migration` trait and registry | Rust | `fn migrate(&self, value: &mut JsonValue) -> Result<()>` from version N to N+1 |
| `SerializeDocument` | Query | Returns `document.json` bytes |
| `LoadDocument` | Command | Loads `document.json` bytes; replaces the document and clears history and selection; non-undoable; returns the `LoadReport`, and emits it as a notice when it is not clean |
| `chromavel validate <file>` | CLI | Exit status and report: counts, then one line per kind of thing the load report noticed |
| `chromavel convert <in> <out> [--adapter any\|software] [--no-thumbnail]` | CLI | Re-save at the current version through a temporary file renamed over `<out>`; the manifest keeps its times; the thumbnail is the first artboard rendered to fit 512 px, or the input's when rendering is off or fails |
| `chromavel render <file.chromavel>` | CLI | Exports an artboard of a project file, as of a command script (SPEC-RND-001) |

`LoadReport`: source version, migrations applied, unknown kinds and members preserved, missing assets, damaged assets (hash mismatch or unreadable, treated as missing), missing fonts, clamped values, ignored entries.

| Code | When |
| --- | --- |
| `format.not_a_project` | Not a ZIP or manifest missing or wrong `format` |
| `format.too_new` | File version greater than supported; params: file and supported versions |
| `format.corrupt` | Invalid JSON or archive structure |
| `format.limit_exceeded` | Any limit in TR-1; params name the limit |
| `format.invalid_document` | Post-migration validation failed; carries violations |
| `format.migration_failed` | A migration returned an error; params: version |
| `format.asset_hash_mismatch` | Asset bytes do not match their name (reported as a missing asset; load continues) |

## 8. UI requirements

Specified with the project lifecycle (SPEC-EDT-009). Requirements originating here: a `format.too_new` error must tell the user to update the application and state both versions; a non-clean `LoadReport` must be shown once after opening, listing missing assets and fonts with their names.

## 9. Edge cases

| Case | Expected behavior |
| --- | --- |
| Archive contains `../` or absolute entry names | Entry ignored; never written to disk by name |
| Duplicate entry names | Refused with `format.corrupt`: an archive that two readers could read differently is not opened |
| Asset present but unreferenced | Ignored on load; not written on next save |
| Asset referenced but absent | Document opens; asset listed as missing; node shows placeholder; the reference is kept on save |
| Unknown node kind with unknown members | Preserved; rendered as a placeholder; can be moved, reordered and deleted |
| Known node with an unknown member | Member preserved on that node |
| Out-of-range value (for example opacity 3) | Clamped and reported; never a load failure for cosmetic properties. Structural problems (cycles, duplicate IDs) fail with `format.invalid_document` |
| Empty `pages` | Fails validation |
| File created by a newer minor build with only additive members | Opens (unknown members preserved) because `format_version` is unchanged |
| Interrupted write | Caller receives an error; any previous file is untouched (caller writes to a temporary target) |
| Very large document near limits | Loads or fails with `format.limit_exceeded`; never exhausts memory |

## 10. Testing scenarios

| ID | Level | Scenario | Covers |
| --- | --- | --- | --- |
| T-1 | Property | Random valid document: write, read, structurally equal | FR-2, FR-5 |
| T-2 | Unit | Defaults omitted; key order stable; byte-identical output for identical documents | FR-4 |
| T-3 | Unit | Unknown members and kinds survive a load and save cycle | FR-6 |
| T-4 | Unit | Synthetic version 0 fixture migrates to 1 | FR-7 |
| T-5 | Fixture | Every file in `tests/fixtures/format/` opens with the current build and renders to its golden image | FR-7, PR-11 |
| T-6 | Unit | Version 2 manifest refused with both versions reported | FR-8 |
| T-7 | Unit | Each limit triggered by a crafted archive (including a decompression bomb) | FR-9, TR-1 |
| T-8 | Unit | Path traversal and duplicate names | TR-2 |
| T-9 | Unit | Missing and hash-mismatched assets | FR-10 |
| T-10 | Fuzz | Loader on mutated archives and JSON | TR-5 |
| T-11 | Integration | File written by the browser build opens in the CLI and renders identically | PR-10 |
| T-12 | Performance | Reference document save and load times | TR-3 |

## 11. Acceptance criteria

- [x] A saved file reopens to a structurally equal document for all MVP node kinds and properties.
- [x] A hand-edited file with unknown members and one unknown node kind loads, displays the rest, and preserves the unknown data on save.
- [x] A file marked with a higher version is refused with `format.too_new`.
- [x] Crafted hostile archives fail safely with `format.limit_exceeded` or `format.corrupt`.
- [x] The fixture for version 1 is committed and tested in CI.
- [x] The JSON Schema is generated and committed.
- [x] `chromavel validate` and `chromavel convert` work.

## 12. Dependencies

| Kind | Item |
| --- | --- |
| Requires | SPEC-ENG-001, SPEC-ENG-002 (non-undoable load), SPEC-AST-001 (asset references) |
| Third-party libraries | `zip` (MIT), `serde_json` (MIT OR Apache-2.0), `sha2` (MIT OR Apache-2.0), JSON Schema generator (candidate `schemars`) |
| Enables | M3.10 (clipboard serialization), M3.11, M3.12 (CLI export of files), Phase 6 storage |

## 13. Implementation checklist

- [x] 1. Serde representations for all model types following the encoding rules; test T-2.
- [x] 2. Unknown-member capture on nodes, pages and document; `Unknown` node kind; test T-3.
- [x] 3. `document_to_json` and `document_from_json` with post-load validation and clamping; test T-1.
- [x] 4. Migration registry and runner; synthetic fixture; test T-4.
- [x] 5. Container writer (streaming, manifest first, stored versus deflated).
- [x] 6. Container reader with limits and entry-name checks; tests T-6 – T-9.
- [x] 7. `LoadReport`; `SerializeDocument` and `LoadDocument` in the session.
- [x] 8. Thumbnail generation hook.
- [x] 9. CLI `validate` and `convert`.
- [x] 10. Version 1 fixture and golden image; JSON Schema generation; tests T-5, T-11.
- [x] 11. Fuzz target and CI budget; performance test.
- [x] 12. Update specification status, milestone, and the format section of release strategy if anything changed.

## Open questions

| # | Question | Needed by | Resolution |
| --- | --- | --- | --- |
| 1 | Should asset entries carry a file extension for the convenience of people unzipping the archive? | M2.8 | Yes: `assets/<hash>.<ext>`, the extension ignored on read (maintainer's standing instruction, 2026-12-16: take the recommended option) |
| 2 | Media type registration and file-association details | M12.4 | Open |
| 3 | Reserve fields for color profile and bit depth now? | Before v1.0 | [OQ-09](../../architecture/open-questions.md#oq-09-color-management-beyond-srgb) |

## Change log

| Date | Change |
| --- | --- |
| 2026-12-15 | Created |
| 2026-12-16 | Reviewed, completed and approved (maintainer's standing instruction, 2026-12-16): asset entries carry an extension (question 1); document and node members, key order and layout stated; nested values closed in version 1; JSON depth limit 192 so that the deepest allowed node fits; duplicate entry names refused; `document_to_value` and `document_from_value` in `chromavel-core`; `LoadDocument` takes `document.json`, and archives are handled by `chromavel-io` where the files are; unknown entries not written back (KL-26) |
| 2026-12-16 | Steps 7 – 9 (T-0167): `LoadDocument` and `SerializeDocument` in the session and bridge, with `DocumentInfo.formatVersion`; the thumbnail hook; `chromavel validate`, `convert`, and `render` of project files |
| 2026-12-16 | Steps 10 – 12 (T-0168): the version 1 fixture `tests/fixtures/format/v1/all-kinds.chromavel` with its golden image; the JSON Schema; the loader fuzz test (T-10, 20,000 cases in CI); the save and load times (T-12); T-11 as the same archive digest written natively and in WebAssembly. Status Implemented; M2.8 done |
| 2026-12-19 | [SPEC-EDT-008](../editor/clipboard-shortcuts-and-context-menus.md) (T-0064) uses the encoding for the clipboard, as section 5 foresaw: a fragment is an envelope (`chromavel_clipboard`, a fragment ID, `format_version`, the source) around a whole `document.json` of one page that holds the copied nodes, written and read by `chromavel_io::clipboard` with this specification's migrations, limits and validation. The format and its version do not change; fragments are not stored in project files |
| 2026-12-20 | Image nodes gain the optional member `adjustments` of [SPEC-IMG-001](../image-processing/adjustment-pipeline.md) section 6, additive within version 1: absent for an empty stack; an instance is closed; a stack that breaks FR-15 of that specification is a schema error. The JSON Schema is regenerated and the loader fuzz test's document carries a stack (T-0245) |
| 2026-12-20 | Pages gain the optional member `guides` of [SPEC-EDT-011](../editor/rulers-guides-snapping.md) section 6 (ADR-028), additive within version 1: absent when a page has none; a guide keeps unknown members; a malformed `guides` member, a repeated guide ID, a position beyond 1e9 and more than 1,000 guides on a page are schema errors (`format.invalid_document`, as too many nodes are); the schema regenerated; the fixture `tests/fixtures/format/v1/guides.chromavel` (T-0256) |
| 2026-12-22 | The fixture `tests/fixtures/format/v1/pages.chromavel` with several pages and artboards ([SPEC-EDT-012](../editor/artboards-and-pages.md) T-13, T-0266), with its golden image. The format does not change |
