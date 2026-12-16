# SPEC-TYP-001 — Text Foundation

| | |
| --- | --- |
| **Status** | Draft |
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
| FR-1 | Fonts are registered from bytes with family, weight, style and stretch read from the font. The engine never accesses system fonts. |
| FR-2 | A bundled font set must be available offline (section 6). |
| FR-3 | Text is shaped with full OpenType shaping, including ligatures and kerning by default, and bidirectional reordering. |
| FR-4 | **Auto-width** mode: lines break only at explicit line breaks; the node's width and height derive from the content. |
| FR-5 | **Fixed-width** mode: lines wrap at the box width using Unicode line-breaking rules; height derives from the content. |
| FR-6 | A word longer than the box width must break within the word rather than overflow. |
| FR-7 | Alignment `start`, `center`, `end`, `justify` applies per paragraph; `start` and `end` follow the paragraph direction. The last line of a justified paragraph is start-aligned. |
| FR-8 | Style properties in this version: family, weight (100 – 900), italic, size, fill paint (solid). Line height is the font's default line metrics. |
| FR-9 | When the requested weight or style is unavailable in the family, the nearest available face is used; synthetic bold and oblique are **not** applied, and the substitution is reported in `DocumentInfo`. |
| FR-10 | Characters missing from the chosen font use fallback fonts from the registered fallback chain; if none covers the character, a visible missing-glyph box is drawn. |
| FR-11 | If the family itself is not registered, the default family is used for rendering, the document keeps the original family name, and the missing font is reported. |
| FR-12 | The layout must expose: per-line metrics, text bounds, caret rectangle for a text offset, text offset for a point, and selection rectangles for a range. |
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
- Rendering path: [rendering-engine.md](../../architecture/rendering-engine.md#text). Glyph outlines become `PathDraw` items for the `Rasterizer` of [SPEC-VEC-001](../vector/basic-shapes.md).
- `chromavel-text` exposes its own types; the layout library's types do not appear in its public API, so the library can be replaced.
- The font registry belongs to the session. Font bytes arrive through the host like assets; from M5.6 uploaded fonts are assets referenced by the document.
- Text measurement is needed by `chromavel-core` for bounds. To keep `chromavel-core` free of the text stack, the text node stores its last computed `size` in the model (written by the engine after layout through a system-origin transaction that is merged into the causing transaction), and the core uses that stored size for bounds and hit testing.

## 6. Data structures

Model: `TextData` in [SPEC-ENG-001](../engine/document-model.md#6-data-structures).

```rust
pub struct TextStyle {
    pub family: String,         // requested family name, kept even if missing
    pub weight: u16,            // 100..=900, default 400
    pub italic: bool,
    pub size: f64,              // document units, 1.0..=2000.0, default 32.0
    pub fill: Paint,            // default solid black
}

pub struct FontRegistry { /* faces by family; fallback chain; revision counter */ }

pub struct FontFaceInfo {
    pub family: String, pub weight: u16, pub italic: bool, pub stretch: f32,
    pub source: FontSource,     // Bundled | Asset(AssetHash) | Catalog(id)
}

pub struct TextLayout {
    pub size: Size,                     // content box
    pub lines: Vec<LineMetrics>,        // baseline, ascent, descent, range, direction
    pub runs: Vec<GlyphRun>,            // face, size, glyph ids, positions
    pub substitutions: Vec<Substitution>, // missing family, weight fallback, glyph fallback
}

impl TextLayout {
    pub fn caret_rect(&self, offset: usize, affinity: Affinity) -> Rect;
    pub fn offset_at(&self, point: Point) -> (usize, Affinity);
    pub fn selection_rects(&self, range: Range<usize>) -> Vec<Rect>;
}
```

### Bundled fonts (proposal; confirm sizes and coverage during implementation)

| Role | Family | License |
| --- | --- | --- |
| Default sans-serif, variable weight | Inter | SIL Open Font License |
| Serif | Source Serif 4 or equivalent | SIL Open Font License |
| Monospace | JetBrains Mono or equivalent | SIL Open Font License |
| Display option | One or two popular open display families | SIL Open Font License |
| Fallback chain, loaded on demand | Noto families for Arabic, Hebrew, Devanagari, CJK, symbols and emoji | SIL Open Font License |

Each bundled font ships with its license file, and the list is recorded in the repository's third-party notices.

**File-format impact:** none beyond version 1.

## 7. API or engine interfaces

| Interface | Kind | Description |
| --- | --- | --- |
| `FontRegistry::register(bytes, source) -> Result<Vec<FontFaceInfo>>` | Rust | One file may contain several faces |
| `layout(content, style, box_mode, align, &registry) -> TextLayout` | Rust | Pure function of its inputs |
| `RegisterFont { bytes }` | Command (editor state, not undoable) | Used by the host for bundled and on-demand fonts |
| `ListFonts` | Query | Families and faces for the font picker |
| `HostRequest::FontForScript { script }` | Bridge | Engine asks for an on-demand fallback font |
| `SetProps` with `TextPatch { content, style, box_mode, align }` | Command (existing) | Edit text programmatically |
| `DocumentInfo.missingFonts` | View model | Requested families not registered |

| Code | When |
| --- | --- |
| `font.invalid` | Bytes are not a parseable font |
| `font.too_large` | Exceeds the size limit |
| `text.invalid_offset` | Offset not on a grapheme boundary or out of range |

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
| Tab characters | Advance to the next multiple of four space widths |
| Fallback font arrives later (on demand) | Registry revision changes; affected layouts are recomputed; missing-glyph boxes are replaced |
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

- [ ] Text renders identically within tolerance in browser and CLI for the test corpus.
- [ ] Fixed-width text re-wraps on width change; auto-width text never wraps.
- [ ] Characters outside the primary font fall back or show a missing-glyph box; nothing disappears.
- [ ] Missing families are reported and the original family name is preserved in the document.
- [ ] Geometry queries return correct results for left-to-right text.
- [ ] The bundled font set, its sizes and licenses are documented; the size budget is met.
- [ ] The spike results are recorded and OQ-03 is resolved by an ADR.

## 12. Dependencies

| Kind | Item |
| --- | --- |
| Requires | SPEC-VEC-001 (rasterizer and vector producer), SPEC-ENG-001 |
| Requires (decisions) | OQ-03 (resolved within this milestone) |
| Third-party libraries | Candidates: `parley`, `skrifa`, `fontique`, `swash`; alternative `cosmic-text`. Licenses permissive; confirm at adoption |
| Enables | SPEC-TYP-002 (editing), SPEC-EDT-006 text controls, M5.5 – M5.8, PDF text export |

## 13. Implementation checklist

- [x] 1. Spike: evaluate candidates against the corpus and the geometry API needs; write the ADR.
- [ ] 2. `chromavel-text` crate with `FontRegistry` and font registration (T-1).
- [ ] 3. Select and package the bundled fonts with licenses; loading through the host.
- [ ] 4. Layout function for auto-width, single style (T-6 subset).
- [ ] 5. Fixed-width wrapping and long-word breaking (T-2).
- [ ] 6. Alignment and justification (T-3).
- [ ] 7. Face matching, fallback chain, substitutions reporting (T-4, T-8).
- [ ] 8. On-demand fallback font requests and relayout on registry change.
- [ ] 9. Geometry queries (T-5).
- [ ] 10. Glyph outline extraction and text producer through the vector path; layout cache (T-9, T-11).
- [ ] 11. Stored text size written back to the model after layout.
- [ ] 12. Script corpus goldens, cross-build comparison, fuzzing (T-7, T-10, T-12).
- [ ] 13. Update specification status, limitations and milestone.

## Open questions

| # | Question | Needed by | Resolution |
| --- | --- | --- | --- |
| 1 | Color emoji format support in the chosen glyph renderer | M2.7 spike | Resolved by the T-0050 spike: none in the MVP; emoji come from Noto Emoji, an outline font, in the text's fill ([ADR-010](../../architecture/technical-decisions.md#adr-010-text-stack), KL-23) |
| 2 | Should the stored `size` on text nodes be omitted from files and recomputed on load? | M2.8 | Leaning: store it, so files render sensibly in tools without the font |
| 3 | Hyphenation | M5.5 | Not in the MVP |
| 4 | Section 5 and open question 2 store the laid-out size in the model, and section 7 sets content through `TextPatch`. The T-0040 review proposes instead that bounds queries take a layout-size provider ([SPEC-ENG-001](../engine/document-model.md#open-questions) open question 3) and that content changes through the ranged `EditText` op ([SPEC-ENG-002](../engine/operations-and-history.md#open-questions) open question 1), both following SPEC-COL-001 | Approval of this specification (T-0051) | The maintainer chose the provider and `EditText` in T-0040 (2026-12-16); sections 5 and 7 and open question 2 change accordingly when this specification is approved |

## Change log

| Date | Change |
| --- | --- |
| 2026-12-15 | Created |
| 2026-12-16 | Open question 4: conflicts found in the T-0040 review |
| 2026-12-16 | Step 1 done (T-0050): ADR-010 accepted; open question 1 resolved |
