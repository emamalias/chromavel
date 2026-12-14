# SPEC-ENG-004 — Project File Format

| | |
| --- | --- |
| **Status** | Draft |
| **Milestone** | [M2.8](../../roadmap/phase-02-core-engine.md#m28--project-file-format) |
| **Features** | IO-13; PR-10, PR-11, PR-15 |
| **Priority** | P0 |
| **Owner crates and packages** | `chromavel-io`, `chromavel-core` (schema types) |
| **Last updated** | 2026-12-15 |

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
| FR-3 | Every asset referenced by the document must be present under `assets/` named by its SHA-256 hash, unless marked external by a future version. |
| FR-4 | The writer must omit properties equal to their defaults and must write object keys in a stable order. |
| FR-5 | Saving a loaded document without changes must produce a semantically identical `document.json`. |
| FR-6 | The reader must preserve unknown object members and unknown node kinds and write them back unchanged. |
| FR-7 | The reader must apply migrations in sequence from the file's version to the current version before deserialization. |
| FR-8 | The reader must refuse files with a `format_version` greater than it supports, reporting both versions. |
| FR-9 | The reader must validate limits (section 4) before allocating memory proportional to untrusted values. |
| FR-10 | A document with missing or corrupt assets must still open; affected assets are reported. |
| FR-11 | The writer must include a thumbnail when a renderer is available. |
| FR-12 | Writing must be atomic from the caller's perspective: either a complete valid archive is produced or an error. |

## 4. Technical requirements

| ID | Requirement |
| --- | --- |
| TR-1 | Limits enforced on read (defaults, configurable): archive entries ≤ 10,000; `document.json` ≤ 64 MB uncompressed; single asset ≤ 256 MB; total uncompressed ≤ 4 GB; compression ratio per entry ≤ 200:1; JSON nesting depth ≤ 128. |
| TR-2 | Entry names are matched against the allowed patterns; names are never used as file system paths ([security.md](../../architecture/security.md#untrusted-content)). |
| TR-3 | Serialization and deserialization of the reference document excluding asset bytes under 100 ms. |
| TR-4 | Assets are streamed; the whole archive is never required in memory at once. |
| TR-5 | The loader is fuzz-tested and never panics. |
| TR-6 | Floating-point values are written with the shortest representation that round-trips. |

## 5. Architecture considerations

- Decision: [ADR-008](../../architecture/technical-decisions.md#adr-008-project-file-is-a-zip-container-with-json-and-content-addressed-assets). Overview: [data-model.md](../../architecture/data-model.md#project-file-format).
- The JSON schema types live next to the model in `chromavel-core` (serde representations); the container, migrations and limits live in `chromavel-io`.
- Migrations operate on a generic JSON value tree, not on Rust model types, so old shapes never need to exist as Rust structs.
- The same `document.json` encoding is the payload for clipboard node data (subset), autosave and server versions.
- Compatibility policy: [release-strategy.md](../../development/release-strategy.md#file-format-compatibility).

## 6. Data structures

### Container

| Entry | Required | Content |
| --- | --- | --- |
| `manifest.json` | Yes; must be the first entry | See below |
| `document.json` | Yes | The document |
| `assets/<sha256-hex>` | Per referenced asset | Original bytes; no extension required (type is in the document's asset table); stored without recompression when already compressed |
| `thumbnail.png` | No | At most 512 px on the longest side |
| `rasters/…` | Reserved | Phase 8 |
| Any other entry | — | Ignored on read, preserved on write when feasible |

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
    "3f2a…c1": { "media_type": "image/jpeg", "byte_length": 2481930,
                 "width": 4032, "height": 3024, "name": "beach.jpg" }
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
| Numbers | Finite only; `NaN` and infinities are invalid |

A machine-readable JSON Schema for version 1 is generated from the Rust types and committed next to this specification when M2.8 is implemented.

**File-format impact:** this specification defines version 1.

## 7. API or engine interfaces

| Interface | Kind | Description |
| --- | --- | --- |
| `chromavel_io::write_project(doc, assets, thumbnail, writer)` | Rust | Streams an archive |
| `chromavel_io::read_project(reader, limits) -> LoadedProject` | Rust | Manifest, migrated document, asset index, load report |
| `chromavel_io::document_to_json(doc)`, `document_from_json(bytes)` | Rust | Document only; used by autosave and the server |
| `Migration` trait and registry | Rust | `fn migrate(&self, value: &mut JsonValue) -> Result<()>` from version N to N+1 |
| `SerializeDocument` | Query | Returns `document.json` bytes |
| `LoadDocument` | Command | Loads bytes; non-undoable; emits a `LoadReport` notice when not clean |
| `chromavel validate <file>` | CLI | Exit status and report |
| `chromavel convert <in> <out>` | CLI | Re-save at the current version |

`LoadReport`: source version, migrations applied, unknown kinds and members preserved, missing assets, missing fonts, clamped values.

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
| Duplicate entry names | First occurrence wins; reported |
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

- [ ] A saved file reopens to a structurally equal document for all MVP node kinds and properties.
- [ ] A hand-edited file with unknown members and one unknown node kind loads, displays the rest, and preserves the unknown data on save.
- [ ] A file marked with a higher version is refused with `format.too_new`.
- [ ] Crafted hostile archives fail safely with `format.limit_exceeded` or `format.corrupt`.
- [ ] The fixture for version 1 is committed and tested in CI.
- [ ] The JSON Schema is generated and committed.
- [ ] `chromavel validate` and `chromavel convert` work.

## 12. Dependencies

| Kind | Item |
| --- | --- |
| Requires | SPEC-ENG-001, SPEC-ENG-002 (non-undoable load), SPEC-AST-001 (asset references) |
| Third-party libraries | `zip` (MIT), `serde_json` (MIT OR Apache-2.0), `sha2` (MIT OR Apache-2.0), JSON Schema generator (candidate `schemars`) |
| Enables | M3.10 (clipboard serialization), M3.11, M3.12 (CLI export of files), Phase 6 storage |

## 13. Implementation checklist

- [ ] 1. Serde representations for all model types following the encoding rules; test T-2.
- [ ] 2. Unknown-member capture on nodes, pages and document; `Unknown` node kind; test T-3.
- [ ] 3. `document_to_json` and `document_from_json` with post-load validation and clamping; test T-1.
- [ ] 4. Migration registry and runner; synthetic fixture; test T-4.
- [ ] 5. Container writer (streaming, manifest first, stored versus deflated).
- [ ] 6. Container reader with limits and entry-name checks; tests T-6 – T-9.
- [ ] 7. `LoadReport`; `SerializeDocument` and `LoadDocument` in the session.
- [ ] 8. Thumbnail generation hook.
- [ ] 9. CLI `validate` and `convert`.
- [ ] 10. Version 1 fixture and golden image; JSON Schema generation; tests T-5, T-11.
- [ ] 11. Fuzz target and CI budget; performance test.
- [ ] 12. Update specification status, milestone, and the format section of release strategy if anything changed.

## Open questions

| # | Question | Needed by | Resolution |
| --- | --- | --- | --- |
| 1 | Should asset entries carry a file extension for the convenience of people unzipping the archive? | M2.8 | Leaning: yes, `assets/<hash>.<ext>` with the extension ignored on read |
| 2 | Media type registration and file-association details | M12.4 | Open |
| 3 | Reserve fields for color profile and bit depth now? | Before v1.0 | [OQ-09](../../architecture/open-questions.md#oq-09-color-management-beyond-srgb) |

## Change log

| Date | Change |
| --- | --- |
| 2026-12-15 | Created |
