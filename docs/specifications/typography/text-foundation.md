# SPEC-TYP-001 — Text Foundation

| | |
| --- | --- |
| **Status** | Implemented |
| **Milestone** | [M2.7](../../roadmap/phase-02-core-engine.md#m27--text-foundation) |
| **Features** | LY-02, TY-05, TY-11 |
| **Priority** | P0 |
| **Owner crates and packages** | `chromavel-text`, `chromavel-render` (text producer) |
| **Last updated** | 2026-12-16 |

## 1. Feature overview

Text nodes that lay out and render identically in the browser and natively: font loading, shaping, line breaking, alignment, two box modes, font fallback, and the geometry queries that editing will need. One style applies to a whole text node in this version.

Out of scope: editing (SPEC-TYP-002, M3.6); mixed styles, letter spacing, line height control (M5.5); font upload, catalog and variable-axis UI (M5.6); text on a path (M5.8).

## 2. User stories

- **US-1:** As a user, I add a headline and a paragraph and they look the same on screen, in the exported PNG and on someone else's computer.
- **US-2:** As a user, I resize a text box and the text re-wraps.
- **US-3:** As a user writing in a non-Latin script, my text displays correctly even though I cannot yet fine-tune it.

## 3. Functional requirements

| ID | Requirement |
| --- | --- |
| FR-1 | Fonts are registered from bytes with family, weight, style and stretch read from the font; a variable font registers its whole weight range. The engine never accesses system fonts. |
| FR-2 | A bundled font set must be available without a network service (section 6): the host serves it with the application. The engine asks the host for a bundled file when a layout first needs it. |
| FR-3 | Text is shaped with full OpenType shaping, including ligatures and kerning by default, and bidirectional reordering. |
| FR-4 | **Auto-width** mode: lines break only at explicit line breaks; the node's width and height derive from the content. |
| FR-5 | **Fixed-width** mode: lines wrap at the box width using Unicode line-breaking rules; height derives from the content. |
| FR-6 | A word longer than the box width must break within the word rather than overflow. |
| FR-7 | Alignment `start`, `center`, `end`, `justify` applies per paragraph; `start` and `end` follow the paragraph direction. The last line of a justified paragraph is start-aligned. |
| FR-8 | Style properties in this version: family, weight (100 – 900), italic, size, fill paint (solid). Line height is the font's default line metrics. The default family is Inter. |
| FR-9 | When the requested weight or style is unavailable in the family, the nearest available face is used; synthetic bold and oblique are **not** applied, and the substitution is reported in `DocumentInfo`. |
| FR-10 | Characters missing from the chosen font use fallback fonts from the registered fallback chain, per script, with an emoji font for emoji; a bundled fallback that is not yet registered is requested from the host. If no font covers the character, a visible missing-glyph box is drawn. |
| FR-11 | If the family itself is not registered, the default family is used for rendering, the document keeps the original family name, and the missing font is reported. |
| FR-12 | The layout must expose: per-line metrics, text bounds, caret rectangle for a text offset, text offset for a point, and selection rectangles for a range, in the node's local units with the origin at the top-left of the text box. |
| FR-13 | Text renders as vector glyph outlines through the vector producer, sharp at any zoom. |
| FR-14 | Resizing the node horizontally in fixed-width mode changes the wrap width; switching auto-width text to a dragged width converts it to fixed-width (behavior used by SPEC-EDT-002). |

## 4. Technical requirements

| ID | Requirement |
| --- | --- |
| TR-1 | Layout of a 5,000-character paragraph in under 20 ms on the reference laptop (WebAssembly build). |
| TR-2 | Layout is cached per node and recomputed only when content, style, box width or the font set changes. |
| TR-3 | Browser and native builds produce identical glyph positions (bit-identical layout is the goal; any difference must be within one-hundredth of a unit and investigated). |
| TR-4 | Fonts are untrusted input: parsed only by memory-safe code, with size limits (default 30 MB per font file) ([security.md](../../architecture/security.md#untrusted-content)). |
| TR-5 | The bundled set adds at most 1.5 MB to the initial download; additional fallback fonts load on demand. |
| TR-6 | Text offsets in all APIs are UTF-8 byte offsets on grapheme-cluster boundaries; APIs reject or snap offsets inside a cluster. |

## 5. Architecture considerations

- Decision: [ADR-010](../../architecture/technical-decisions.md#adr-010-text-stack), accepted on the T-0050 spike: Parley 0.14 and Skrifa 0.50, system fonts off ([OQ-03](../../architecture/open-questions.md#oq-03-text-stack), resolved).
- Rendering path: [rendering-engine.md](../../architecture/rendering-engine.md#text). Glyph outlines become one `PathDraw` per text node for the `Rasterizer` of [SPEC-VEC-001](../vector/basic-shapes.md), filled with the style's color, through the content atlas and scale buckets like shapes. Each glyph's outline is read at its run's font size and variation coordinates, so a variable font draws at the chosen weight.
- `chromavel-text` exposes its own types; Parley's and Skrifa's types do not appear in its public API, so the library can be replaced.
- **Typesetter.** The session owns a `Typesetter`: the font registry and a layout cache keyed by node ID, holding each layout with the inputs it was made from (content, style, box mode, alignment, registry revision). A layout is recomputed only when one of them changes (TR-2). The renderer receives the typesetter with each `RenderRequest`, so the text producer and the scene build read the same layouts.
- **Text size is derived, not stored.** Following SPEC-COL-001 FR-17 and SPEC-ENG-001 section 5, the model stores no layout result. The typesetter implements `TextExtents`, so bounds queries, the view models and the renderer get a text node's laid-out size from it. Tools without fonts give text nodes no bounds.
- **Content changes through `EditText`** (SPEC-ENG-002 open question 1); `TextPatch` carries style, box mode and alignment only. Setting the whole content is an `EditText` over the full range.
- **Fonts through the host.** Font bytes arrive through the host like assets. A layout that needs a bundled family or a bundled fallback that is not registered yet records the file; after each command the session lays out the document's text nodes, and asks the host for each such file once with `HostRequest::LoadFont`. The reply registers the font, bumps the registry revision, and the affected layouts, bounds and content are recomputed. Until then the text uses what is registered, and characters no registered font covers draw as missing-glyph boxes. Natively, `LocalHost` reads the files from a font directory (by default the repository's `assets/fonts/`); in the browser, `engine-client` fetches them from the application's build. From M5.6 uploaded fonts are assets referenced by the document.
- **Missing glyphs.** A glyph that no registered font covers is drawn as a box outline of the advance width and the font's cap height, whatever the font's own `.notdef` looks like.
- **Synthesis.** Parley suggests synthetic bold and oblique when a face is missing; `chromavel-text` ignores the suggestion (FR-9).

## 6. Data structures

Model: `TextData` in [SPEC-ENG-001](../engine/document-model.md#6-data-structures), with `TextStyle`:

```rust
pub struct TextStyle {
    pub family: String,         // requested family name, kept even if missing
    pub weight: u16,            // 100..=900, default 400
    pub italic: bool,
    pub size: f64,              // document units, 1.0..=2000.0, default 32.0
    pub fill: Paint,            // default solid black
}
```

`chromavel-text`:

```rust
pub struct FontRegistry { /* faces by family; fallback chain; revision counter */ }

pub struct FontFaceInfo {
    pub family: String,
    pub weight: (u16, u16),     // a range for variable fonts
    pub italic: bool,
    pub stretch: f32,
    pub source: FontSource,     // Bundled(file) | Registered (asset and catalog sources arrive in M5.6)
}

pub struct TextLayout {
    pub size: Size,                         // content box: auto-width (widest line, height);
                                            // fixed-width (width, height)
    pub lines: Vec<LineMetrics>,            // baseline, ascent, descent, text range, direction
    pub runs: Vec<GlyphRun>,                // face, size, variation coordinates, glyph IDs, positions
    pub substitutions: Vec<Substitution>,   // MissingFamily, FaceFallback, MissingGlyphs
}

impl TextLayout {
    pub fn caret_rect(&self, offset: usize, affinity: Affinity) -> Result<Rect, TextError>;
    pub fn offset_at(&self, point: Point) -> (usize, Affinity);
    pub fn selection_rects(&self, range: Range<usize>) -> Result<Vec<Rect>, TextError>;
}

pub struct Typesetter { /* FontRegistry, layout cache by NodeId, wanted bundled files */ }
impl TextExtents for Typesetter-with-document { /* laid-out size of a text node */ }
```

### Bundled fonts

Confirmed in T-0160. Sizes are of the files as served; Brotli is what a browser downloads with compression.

| Role | Family | File | Size | Brotli | License |
| --- | --- | --- | ---: | ---: | --- |
| Default sans-serif, upright, weights 100 – 900 | Inter 4.1 | `Inter-Variable.ttf` | 877 KB | 365 KB | SIL Open Font License 1.1 |
| Default sans-serif, italic, weights 100 – 900 | Inter 4.1 | `Inter-Italic-Variable.ttf` | 907 KB | 401 KB | SIL Open Font License 1.1 |
| Serif, upright, weights 200 – 900 | Source Serif 4 | `SourceSerif4-Variable.ttf` | 1,210 KB | 437 KB | SIL Open Font License 1.1 |
| Monospace, upright, weights 100 – 800 | JetBrains Mono | `JetBrainsMono-Variable.ttf` | 187 KB | 79 KB | SIL Open Font License 1.1 |
| **Initial set (TR-5: at most 1.5 MB)** | | | 3,181 KB | **1,282 KB** | |
| Arabic fallback, on demand | Noto Sans Arabic | `NotoSansArabic-Variable.ttf` | 845 KB | 369 KB | SIL Open Font License 1.1 |
| Hebrew fallback, on demand | Noto Sans Hebrew | `NotoSansHebrew-Variable.ttf` | 113 KB | 62 KB | SIL Open Font License 1.1 |
| Devanagari fallback, on demand | Noto Sans Devanagari | `NotoSansDevanagari-Variable.ttf` | 642 KB | 272 KB | SIL Open Font License 1.1 |
| Han (Simplified Chinese glyphs; also covers kana), on demand | Noto Sans SC | `NotoSansSC-Regular.otf` | 8,331 KB | 6,090 KB | SIL Open Font License 1.1 |
| Emoji, on demand | Noto Emoji (monochrome) | `NotoEmoji-Variable.ttf` | 1,983 KB | 1,094 KB | SIL Open Font License 1.1 |

No display family is bundled in the MVP, and Source Serif 4 and JetBrains Mono have no italic file: an italic request in those families uses the upright face and is reported (FR-9). Each file ships with its license in `assets/fonts/`, listed in `assets/fonts/README.md`, the repository's notice for bundled fonts.

**File-format impact:** none beyond version 1.

## 7. API or engine interfaces

| Interface | Kind | Description |
| --- | --- | --- |
| `FontRegistry::register(bytes, source) -> Result<Vec<FontFaceInfo>, TextError>` | Rust | One file may contain several faces |
| `layout(content, style, box_mode, align, &registry) -> TextLayout` | Rust | Pure function of its inputs |
| `Typesetter::layout(id, &TextData) -> Rc<TextLayout>` | Rust | Cached per node (TR-2) |
| `RenderRequest::text` | Rust | The typesetter the renderer reads layouts from |
| `RegisterFont { bytes }` | Command (editor state, not undoable) | Registers fonts that are not bundled; answers the faces |
| `EditText { id, range, insert }` | Command (undoable) | Replaces a byte range of a text node's content (SPEC-ENG-002 `EditText` op) |
| `ListFonts` | Query | Registered families and their faces, for the font picker |
| `HostRequest::LoadFont { file }` / `HostReply::Font { bytes }` | Bridge | Engine asks for a bundled font file, at first use |
| `SetProps` with `TextPatch { style, box_mode, align }` | Command (existing) | Edit text programmatically |
| `DocumentInfo.missingFonts` | View model | Requested families not registered and not bundled, in name order |

| Code | When |
| --- | --- |
| `font.invalid` | Bytes are not a parseable font |
| `font.too_large` | Exceeds the size limit |
| `text.invalid_offset` | Offset not on a grapheme boundary or out of range |
| `font.unavailable` | The host could not load a bundled font file (notice; the text keeps its substitutes) |

## 8. UI requirements

Text controls are specified with the properties panel (SPEC-EDT-006) and editing (SPEC-TYP-002). Requirements from this specification: the font list shows only registered families; a missing font is indicated next to the family name in the panel with the substituted family named; weight choices are limited to those available in the family.

## 9. Edge cases

| Case | Expected behavior |
| --- | --- |
| Empty content | Layout has one empty line with the font's line height; caret rectangle is valid |
| Trailing line break | Produces an empty final line |
| Only whitespace | Laid out; trailing spaces at a wrap point hang and do not affect alignment |
| Very narrow fixed width (less than one glyph) | One grapheme cluster per line; never an infinite loop |
| Mixed left-to-right and right-to-left text | Reordered per the Unicode bidirectional algorithm; paragraph direction from the first strong character |
| Emoji and color glyphs | Rendered in color if the glyph renderer supports the font's color format; otherwise the monochrome outline or missing-glyph box, recorded in [known-limitations.md](../../tasks/known-limitations.md) |
| Combining marks, zero-width joiner sequences | Treated as single clusters for caret and selection |
| Tab characters | Advance to the next multiple of four space widths, or as Parley lays them out if it cannot; any difference is recorded in known-limitations.md. Parley has no tab stops: a tab is laid out as one space ([KL-24](../../tasks/known-limitations.md#kl-24--a-tab-is-as-wide-as-a-space)) |
| Fallback font arrives later (on demand) | Registry revision changes; affected layouts, bounds and content are recomputed; missing-glyph boxes are replaced |
| A bundled font cannot be loaded (host error) | Not asked for again in the session; the text keeps its fallback or missing-glyph boxes |
| Text size extremely small or large | Clamped to the allowed range by validation |
| Font with unusual or broken metrics | Line metrics clamped to sane bounds relative to font size |

## 10. Testing scenarios

| ID | Level | Scenario | Covers |
| --- | --- | --- | --- |
| T-1 | Unit | Registering valid, invalid and oversized fonts | FR-1, TR-4 |
| T-2 | Unit | Line breaking: spaces, hyphens, long words, explicit breaks, CJK | FR-5, FR-6 |
| T-3 | Unit | Alignment positions for each mode and direction | FR-7 |
| T-4 | Unit | Weight and style fallback selection and reporting | FR-9, FR-11 |
| T-5 | Unit | Caret, hit and selection geometry for left-to-right text, including cluster boundaries | FR-12, TR-6 |
| T-6 | Golden | Latin paragraph in each alignment and both box modes | FR-4, FR-5, FR-7, FR-13 |
| T-7 | Golden | Arabic, Hebrew, Devanagari, CJK and mixed-direction samples | FR-3, FR-10 |
| T-8 | Golden | Missing glyph box; missing family substitution | FR-10, FR-11 |
| T-9 | Golden | Zoom sharpness at 25% and 800% | FR-13 |
| T-10 | Cross-build | Glyph positions equal between native and WebAssembly for the corpus | TR-3 |
| T-11 | Performance | 5,000-character layout; cache hit on unrelated change | TR-1, TR-2 |
| T-12 | Fuzz | Font parsing and layout with random text and widths | TR-4 |

## 11. Acceptance criteria

- [x] Text renders identically within tolerance in browser and CLI for the test corpus.
- [x] Fixed-width text re-wraps on width change; auto-width text never wraps.
- [x] Characters outside the primary font fall back or show a missing-glyph box; nothing disappears.
- [x] Missing families are reported and the original family name is preserved in the document.
- [x] Geometry queries return correct results for left-to-right text.
- [x] The bundled font set, its sizes and licenses are documented; the size budget is met.
- [x] The spike results are recorded and OQ-03 is resolved by an ADR.

## 12. Dependencies

| Kind | Item |
| --- | --- |
| Requires | SPEC-VEC-001 (rasterizer and vector producer), SPEC-ENG-001 |
| Requires (decisions) | OQ-03 (resolved within this milestone) |
| Third-party libraries | Candidates: `parley`, `skrifa`, `fontique`, `swash`; alternative `cosmic-text`. Licenses permissive; confirm at adoption |
| Enables | SPEC-TYP-002 (editing), SPEC-EDT-006 text controls, M5.5 – M5.8, PDF text export |

## 13. Implementation checklist

- [x] 1. Spike: evaluate candidates against the corpus and the geometry API needs; write the ADR.
- [x] 2. `chromavel-text` crate with `FontRegistry` and font registration (T-1).
- [x] 3. Select and package the bundled fonts with licenses; loading through the host. (Fonts, licenses and notice in `assets/fonts/` in T-0160; loading through the host in T-0163.)
- [x] 4. Layout function for auto-width, single style (T-6 subset).
- [x] 5. Fixed-width wrapping and long-word breaking (T-2).
- [x] 6. Alignment and justification (T-3).
- [x] 7. Face matching, fallback chain, substitutions reporting (T-4, T-8).
- [x] 8. On-demand fallback font requests and relayout on registry change.
- [x] 9. Geometry queries (T-5).
- [x] 10. Glyph outline extraction and text producer through the vector path; layout cache (T-9, T-11).
- [x] 11. Text sizes for bounds through `TextExtents` from the typesetter, in the session's view models and the renderer's scene build.
- [x] 12. Script corpus goldens, cross-build comparison, fuzzing (T-7, T-10, T-12).
- [x] 13. Update specification status, limitations and milestone.

## Open questions

| # | Question | Needed by | Resolution |
| --- | --- | --- | --- |
| 1 | Color emoji format support in the chosen glyph renderer | M2.7 spike | Resolved by the T-0050 spike: none in the MVP; emoji come from Noto Emoji, an outline font, in the text's fill ([ADR-010](../../architecture/technical-decisions.md#adr-010-text-stack), KL-23) |
| 2 | Should the stored `size` on text nodes be omitted from files and recomputed on load? | M2.8 | Resolved at approval: no size is stored; it is derived through `TextExtents` (open question 4) |
| 3 | Hyphenation | M5.5 | Not in the MVP |
| 4 | Section 5 and open question 2 store the laid-out size in the model, and section 7 sets content through `TextPatch`. The T-0040 review proposes instead that bounds queries take a layout-size provider ([SPEC-ENG-001](../engine/document-model.md#open-questions) open question 3) and that content changes through the ranged `EditText` op ([SPEC-ENG-002](../engine/operations-and-history.md#open-questions) open question 1), both following SPEC-COL-001 | Approval of this specification (T-0051) | Resolved: the maintainer chose the provider and `EditText` in T-0040 (2026-12-16); sections 5 and 7 changed at approval |

## Change log

| Date | Change |
| --- | --- |
| 2026-12-15 | Created |
| 2026-12-16 | Open question 4: conflicts found in the T-0040 review |
| 2026-12-16 | Step 1 done (T-0050): ADR-010 accepted; open question 1 resolved |
| 2026-12-16 | Steps 4 – 7 and 9 (T-0161): tabs laid out as spaces (KL-24); Thai, Khmer, Lao and Myanmar break without dictionaries (KL-25) |
| 2026-12-16 | Steps 12 – 13 (T-0164): status Implemented. The text goldens run natively and in browsers through `/dev/compositor`, whose harness gets the bundled fonts as bytes (`LocalHost::font_bytes`); T-10 compares glyph-position fingerprints of a corpus with `crates/chromavel-text/tests/cross_build/fingerprints.txt` natively and in WebAssembly; T-12 found a reversed weight axis in damaged fonts (now normalized) and two checks Parley 0.14 makes only in debug builds (TD-41) |
| 2026-12-16 | Steps 3 and 8 (T-0163): code `font.unavailable` for a bundled file the host cannot load; `RegisterFont` answers its faces in `CommandOutcome.fonts`; `ListFonts` also offers bundled families not loaded yet, without faces; `EditText` takes `range: [start, end]` |
| 2026-12-16 | Steps 10 – 11 (T-0162): the renderer reaches the typesetter through `chromavel-render`, which re-exports `chromavel-text`, so the crate dependency rules stay as they are; text is culled by its laid-out box with a margin of the font size |
| 2026-12-16 | Reviewed and approved under the maintainer's standing instruction of 2026-12-16 (T-0160): size through `TextExtents` and content through `EditText` (open questions 2 and 4); the typesetter, `RenderRequest::text`, fonts loaded from the host at first use (`LoadFont`), the `EditText` command, missing-glyph boxes and ignored synthesis; the bundled fonts confirmed with sizes; step 11 changed accordingly |
