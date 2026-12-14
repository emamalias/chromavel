# Phase 5 — Graphics and Typography

**Goal:** vector drawing, rich typography, effects and masks, so that complete designs can be built from scratch.

**Release:** v0.3 · **Status:** see [milestones.md](milestones.md#phase-5--graphics-and-typography)

**Architecture to read first:** [rendering-engine.md](../architecture/rendering-engine.md#vector-content), [data-model.md](../architecture/data-model.md#paints-strokes-effects).

**Phase exit:** a poster with gradient shapes, a custom vector logo, a headline with mixed weights and a shadow, body text in an uploaded font, and a photo masked into a shape renders identically in browser and CLI and survives a save and reload.

```mermaid
flowchart LR
    M51["M5.1 Gradients + strokes"] --> M59["M5.9 Pattern fills"]
    M52["M5.2 Paths + pen"] --> M53["M5.3 Path editing"] --> M54["M5.4 Booleans"]
    M55["M5.5 Rich text"] --> M56["M5.6 Fonts"]
    M52 --> M58["M5.8 Text on path"]
    M55 --> M58
    M57["M5.7 Effects"]
    M52 --> M510["M5.10 Masks + frames"]
```

---

## M5.1 — Gradients and stroke options

- **Objective:** fills and strokes go beyond solid colors.
- **Scope:** linear and radial gradient paints with editable stops, on-canvas gradient handles; multiple fills and strokes per node (ordered); stroke alignment (center, inside, outside), dash patterns, caps, joins, miter limit; gradient editor in the properties panel; application to shapes and text.
- **Features:** VG-08, VG-07 (complete).
- **Technical considerations:** write SPEC-VEC-002 first; gradients are evaluated by the rasterizer; interpolation in gamma-encoded sRGB to match other tools and formats; inside and outside strokes through clipping or path offsetting, chosen by measured quality; gradient coordinates relative to the node's box so they survive resize.
- **Dependencies:** M2.6, M3.8.
- **Deliverables:** paint model extension with migration; rasterizer support; gradient editor component; gradient handle tool.
- **Testing:** golden images for gradient types, stop edge cases, transforms and stroke alignments; round trip; accessibility of the gradient editor.
- **Performance:** editing a gradient stop re-rasterizes one node within a frame for typical sizes.
- **Acceptance criteria:**
  - [ ] Gradients follow the node under resize and rotation.
  - [ ] Stroke alignment matches reference renders.
  - [ ] Files from v0.1 and v0.2 migrate without visual change.
- **Complexity:** Medium

## M5.2 — Path model and pen tool

- **Objective:** users can draw arbitrary vector shapes.
- **Scope:** `Path` node kind (subpaths of line, quadratic and cubic segments; open and closed; fill rule); pen tool (click for corners, drag for smooth points, close path, continue an open path, modifiers for handle constraints); pencil-style freehand drawing with curve fitting; convert shape to path.
- **Features:** LY-04, VG-02, VG-03, VG-04.
- **Technical considerations:** write SPEC-VEC-003 first; path geometry stored in local coordinates with a derived bounding box; path ops must be granular enough for undo and later collaboration (point-level edits as property patches on the path); rubber-band preview in the overlay.
- **Dependencies:** M2.6, M3.2.
- **Deliverables:** node kind with migration-free addition (new kinds are additive); pen and freehand tools; conversion command.
- **Testing:** input scripts for pen gestures; golden images of fill rules and self-intersecting paths; hit testing on paths; round trip.
- **Performance:** pen preview at 60 fps; paths with 10,000 segments rasterize within the per-frame budget across frames.
- **Acceptance criteria:**
  - [ ] Each pen click or drag is one undo step, and Escape ends the path cleanly.
  - [ ] Closed and open paths fill and stroke as specified.
  - [ ] Converting a shape to a path does not change its appearance.
- **Complexity:** Large

## M5.3 — Path editing and vector transforms

- **Objective:** existing paths can be reshaped precisely.
- **Scope:** node-editing tool: select points and segments, move, add and delete points, convert corner and smooth, adjust handles (mirrored, asymmetric, independent), drag segments, join and break paths, marquee-select points, nudge with keys; numeric point coordinates; flatten transform into geometry; reverse path direction; outline stroke (stroke to fill).
- **Features:** VG-06, VG-11.
- **Technical considerations:** write SPEC-VEC-004 first; outline stroke uses the stroking facilities of the geometry library; editing happens in local coordinates under arbitrary node transforms.
- **Dependencies:** M5.2.
- **Deliverables:** node-edit tool; path commands.
- **Testing:** input scripts; geometric property tests (adding a point on a segment does not change its shape); golden images.
- **Performance:** dragging 500 selected points at 60 fps.
- **Acceptance criteria:**
  - [ ] Inserting a point leaves the curve visually unchanged.
  - [ ] Handle modes behave as specified and are switchable by keyboard.
  - [ ] Outline stroke matches the rendered stroke within tolerance.
- **Complexity:** Large

## M5.4 — Boolean operations

- **Objective:** shapes can be combined by union, subtract, intersect and exclude.
- **Scope:** destructive boolean commands producing a new path; operands may be shapes or paths; results keep curves where the chosen library allows. Out of scope: live (non-destructive) boolean groups, which are a later candidate.
- **Features:** VG-10.
- **Technical considerations:** write SPEC-VEC-005 first; resolve [OQ-12](../architecture/open-questions.md#oq-12-boolean-path-operations); robustness on coincident edges and tiny slivers matters more than speed; apply node transforms before the operation.
- **Dependencies:** M5.3.
- **Deliverables:** boolean module behind an internal trait; commands and UI; ADR for the library choice.
- **Testing:** golden images for a corpus of difficult cases (touching edges, nested shapes, self-intersections); area-based property tests (area of union plus intersection equals sum of areas).
- **Performance:** two paths of 1,000 segments each combine within 100 ms.
- **Acceptance criteria:**
  - [ ] All four operations give correct results on the test corpus.
  - [ ] Results contain no degenerate segments.
  - [ ] The operation is one undo step and preserves the frontmost operand's style.
- **Complexity:** Large

## M5.5 — Rich text and paragraph controls

- **Objective:** professional-level control over text.
- **Scope:** style runs within a text node (family, size, weight, italic, color, underline, strikethrough); letter spacing, line height, paragraph spacing, text transform (case); vertical alignment in fixed-size boxes; box modes including fixed size with overflow indication; lists (bulleted, numbered) at a basic level; OpenType features toggle for common features; verified editing for right-to-left and complex scripts.
- **Features:** TY-06, TY-07, TY-13.
- **Technical considerations:** write SPEC-TYP-003 first; text content and runs must be patchable granularly for undo and collaboration (range-based text ops); caret and selection with mixed direction text; style applied at a collapsed caret affects the next typed characters.
- **Dependencies:** M3.6.
- **Deliverables:** text model extension with migration; editing support for runs; panel controls; extended IME and script test matrix.
- **Testing:** golden images for spacing and mixed runs; editing tests across run boundaries; bidirectional caret tests; round trip.
- **Performance:** typing in a 10,000-character rich text node stays within two frames per keystroke.
- **Acceptance criteria:**
  - [ ] Styles can be applied to any range and persist across save and reload.
  - [ ] Line height and letter spacing match reference renders.
  - [ ] Caret movement is correct in bidirectional text according to the specification.
- **Complexity:** Large

## M5.6 — Font management, uploads and catalog

- **Objective:** users can use many fonts, including their own, and documents stay portable.
- **Scope:** font picker with search, preview, recent and favorites; lazy loading of font files; catalog of openly licensed fonts served from the application's own origin; upload of TTF, OTF and WOFF2 into a project (later into workspace libraries, M6.4); variable font axes for weight and width; missing-font detection with substitution and a notice; embedding policy for project files.
- **Features:** TY-02, TY-03, TY-04, AS-03.
- **Technical considerations:** write SPEC-TYP-004 first; resolve [OQ-15](../architecture/open-questions.md#oq-15-font-embedding-in-project-files) and [OQ-16](../architecture/open-questions.md#oq-16-font-catalog-hosting); fonts are untrusted input ([security.md](../architecture/security.md#untrusted-content)); the catalog is a static manifest plus files so it works without the Phase 6 server; picker previews are rendered by the engine, not by the browser's font engine.
- **Dependencies:** M5.5.
- **Deliverables:** font registry extensions; catalog build tool and manifest format; picker UI; font fuzz target; ADRs for both open questions.
- **Testing:** malformed font corpus; missing-font flow; variable font golden images; file round trip with embedded and referenced fonts.
- **Performance:** picker opens within 200 ms with thousands of families (virtualized, previews lazy); a font file loads and applies within 500 ms on a typical connection.
- **Acceptance criteria:**
  - [ ] An uploaded font renders identically in browser and CLI.
  - [ ] Opening a file with an unavailable font shows which font is missing and what replaced it, and keeps the original font name in the document.
  - [ ] No request is made to third-party font servers.
  - [ ] Embedding respects font permissions as decided in the ADR.
- **Complexity:** Large

## M5.7 — Layer and text effects

- **Objective:** shadows, blur and outlines on any node.
- **Scope:** effect stack per node: drop shadow, inner shadow, layer blur, background blur; text outline (stroke on text, reusing M5.1) and common text-effect presets built from these; effect controls in the properties panel.
- **Features:** LY-14, TY-08, TY-09.
- **Technical considerations:** write SPEC-RND-003 first; effects registered through `EffectDef`; effects expand visual bounds (affects culling, isolation target size and export bounds); shadows use the blur passes from M4.5; background blur samples the backdrop like an adjustment layer.
- **Dependencies:** M4.4, M4.5.
- **Deliverables:** effect model with migration; compositor support; panel UI.
- **Testing:** golden images per effect, combined effects, effects on groups and rotated nodes; export bounds include effects.
- **Performance:** ten nodes with drop shadows composite within the frame budget through cached effect textures.
- **Acceptance criteria:**
  - [ ] Effects render identically within tolerance on all backends and in export.
  - [ ] Moving a node with a shadow does not recompute the shadow.
  - [ ] Unknown effects round-trip and are skipped.
- **Complexity:** Medium

## M5.8 — Text on a path and curved text

- **Objective:** text can follow curves.
- **Scope:** attach a text node to a path with start offset, side and alignment; "curve" control for simple arc text without drawing a path; editing text while on a path.
- **Features:** TY-10, TY-12.
- **Technical considerations:** write SPEC-TYP-005 first; glyphs are positioned and rotated along the path by arc length after normal shaping; caret and selection geometry must follow; overflow behavior when text is longer than the path.
- **Dependencies:** M5.2, M5.5.
- **Deliverables:** path-text layout mode; curve control; editing support.
- **Testing:** golden images; editing tests; round trip.
- **Performance:** re-layout on curve change at 60 fps for 200 glyphs.
- **Acceptance criteria:**
  - [ ] Text remains editable on the path with a correct caret.
  - [ ] Changing the path updates the text live.
- **Complexity:** Large

## M5.9 — Pattern and image fills

- **Objective:** shapes and text can be filled with images and repeating patterns.
- **Scope:** image paint (fill, fit, crop, tile modes; scale, offset, rotation); pattern paint from a tile image; a small built-in pattern set.
- **Features:** VG-09, AS-07 (partly).
- **Technical considerations:** write SPEC-VEC-006 first; image paints reference assets and participate in asset reference counting; implemented by compositing the image through the shape's coverage as a mask rather than inside the CPU rasterizer, to keep large images on the GPU.
- **Dependencies:** M5.1.
- **Deliverables:** paint variants with migration; panel UI.
- **Testing:** golden images for modes and transforms; round trip.
- **Performance:** image-filled shapes composite at the same cost as an image plus a mask.
- **Acceptance criteria:**
  - [ ] All fill modes behave as specified under resize.
  - [ ] Removing the last use of an image paint allows its asset to be collected.
- **Complexity:** Medium

## M5.10 — Masks, clipping and image frames

- **Objective:** content can be shown through shapes, which templates depend on.
- **Scope:** vector mask on any node; clip group (children clipped to the bottom node's shape); "clip to layer below"; **image frames**: a shape that holds an image, where dropping a new image replaces the content and keeps the crop behavior; enter-frame interaction to reposition the image; mask enable, invert and feather.
- **Features:** LY-11 (vector), LY-12, PH-12 (vector).
- **Technical considerations:** write SPEC-RND-004 first; masks are node properties ([image-processing.md](../architecture/image-processing.md#masks)); masks require isolation; frames are the placeholder mechanism for templates in M6.6, so their replace behavior must be specified with that use in mind.
- **Dependencies:** M4.4, M5.2.
- **Deliverables:** mask model with migration; compositor mask path; frame interactions; drop-to-replace.
- **Testing:** golden images of masks with feather and inversion, nested masks, masks on adjustment layers; input scripts for drop-to-replace; round trip.
- **Performance:** a masked node costs one isolation and one mask multiply.
- **Acceptance criteria:**
  - [ ] Dropping an image on a frame replaces its content and preserves frame geometry.
  - [ ] Masks apply to adjustment layers.
  - [ ] Mask edges are anti-aliased at all zoom levels.
- **Complexity:** Large
