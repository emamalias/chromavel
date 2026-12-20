# Feature Inventory

**This is the source of truth for which features exist, their priority and where they are scheduled.** Behavior is defined in [specifications](../specifications/README.md); delivery status is tracked per milestone in [roadmap/milestones.md](../roadmap/milestones.md).

## Reading the tables

- **Priority:** `P0` required for the MVP · `P1` core to the product promise · `P2` valuable, after core · `P3` exploratory.
- **Release:** the release in which the feature first ships in usable form. See [product-requirements.md](product-requirements.md#releases).
- **Milestone:** where the work is defined. Several milestones mean the feature is delivered in stages; the note says what ships first.
- Features marked *(added)* were not in the original request and were added because other features depend on them.

When a feature is added, removed or re-prioritized, change it here first, then adjust the affected phase file.

## A. Core editor (`ED`)

| ID | Feature | Priority | Release | Milestone | Notes |
| --- | --- | --- | --- | --- | --- |
| ED-01 | Canvas with custom dimensions on an infinite pasteboard | P0 | v0.1 | M2.4, M3.11 | MVP: one artboard per document |
| ED-02 | Multiple artboards | P1 | v0.2 | M3.14 | Data model supports it from M2.1 |
| ED-03 | Zoom and pan | P0 | v0.1 | M3.1 | Wheel, pinch, keyboard, fit and 100% |
| ED-04 | Grid and rulers | P1 | v0.2 | M3.13 | Shipped in M3.13: rulers in pixels, millimeters, centimeters, inches or points with the selection marked, a layout grid with its spacing and major lines, and a pixel grid from 800 %, each toggled from the View menu and by shortcut |
| ED-05 | Guides and snapping | P1 | v0.2 | M3.13 | Object, artboard and guide snapping. Shipped in M3.13: guides dragged from the rulers, moved, removed, locked, hidden, cleared and edited in "Edit guides…", saved in the design; moves, resizes and drawing snap to guides, the grid, artboards and other layers with smart guides and equal spacing, `Mod` held or the Snapping toggle turning it off |
| ED-06 | Selection tools | P0 | v0.1 | M3.3 | Click, marquee, deep select. Shipped in M3.3: the select tool with click, Shift, `Mod` deep select, double-click into groups, `Alt`-click select-behind, the marquee and keyboard selection; Select all and Deselect all; hover and selection outlines; announcements |
| ED-07 | Multi-selection | P0 | v0.1 | M3.3 | Shipped in M3.3: Shift toggles, the additive marquee, the bounding box of a multi-selection; transforming it in M3.4 |
| ED-08 | Move, resize, rotate | P0 | v0.1 | M3.4 | Includes flip and nudge. Shipped in M3.4: moving by drag with constraint and `Alt`-duplicate, eight resize handles with proportional and from-center modifiers, rotation in free or 15° steps, nudges, the transform commands and the readout |
| ED-09 | Alignment and distribution | P0 | v0.1 | M3.9 | Distribution is included because it shares the implementation. Shipped in M3.9: align left, horizontal center, right, top, vertical middle and bottom to the selection, to locked elements or, for one element, to its artboard; distribute horizontal and vertical spacing; rotated elements by the extent they cover; one undo step each; the alignment bar at the top of the right panel with unavailable buttons that say why, the Arrange menu's submenu and `Alt` shortcuts |
| ED-10 | Undo and redo | P0 | v0.1 | M2.2 | Engine history since M2.2 (transactions, undo, redo, memory budget, interactions); the `Undo` and `Redo` commands through the session since M2.3; the menu items are T-0146 |
| ED-11 | Clipboard operations | P0 | v0.1 | M3.10 | Internal and system clipboard for images and text. Shipped in M3.10: cut, copy, paste, paste in place and paste here; copied elements carry their images between designs of one browser; a picture of the selection on the system clipboard; images and plain text pasted from other applications, HTML never interpreted |
| ED-12 | Keyboard shortcuts | P0 | v0.1 | M3.10 | Customization is P2. Shipped in M3.10: the complete default map with Apple and other platform variants, shown in menus and tooltips, and the "Keyboard shortcuts" reference dialog (`Mod`+`/`, `?`) generated from the command registry |
| ED-13 | Context menus | P0 | v0.1 | M3.10 | Shipped in M3.10: the canvas's "Selection" and "Canvas" menus and the layers panel's menu, generated from the command registry, opened by the secondary button, `Shift`+`F10` or the context-menu key |
| ED-14 | Layer management panel | P0 | v0.1 | M3.7 || Shipped in M3.7: the virtualized layers panel, selection both ways with reveal, renaming, the context menu, drag and drop by pointer and keyboard |
| ED-15 | Grouping and ungrouping | P0 | v0.1 | M3.7 || Shipped in M3.7: Group and Ungroup in the panel, the menus and their shortcuts |
| ED-16 | Locking and hiding elements | P0 | v0.1 | M3.7 || Shipped in M3.7: the lock and visibility buttons, Show/Hide and Lock/Unlock commands with shortcuts |
| ED-17 | Pages (multi-page documents) *(added)* | P1 | v0.2 | M3.14 | Required for presentations |
| ED-18 | Command palette *(added)* | P1 | v0.2 | M3.13 | Keyboard-first access to every action. Shipped in M3.13: `Mod`+`K` on every screen, fuzzy search over every command the screen offers with its group, shortcut and state, unavailable commands with their reason |

## B. Layers and objects (`LY`)

| ID | Feature | Priority | Release | Milestone | Notes |
| --- | --- | --- | --- | --- | --- |
| LY-01 | Image layers | P0 | v0.1 | M2.5 | Image nodes import, store and render since M2.5 (engine and development routes); placed from the editor since M3.5 (picker, drop, paste) |
| LY-02 | Text layers | P0 | v0.1 | M2.7 | Text nodes lay out and render with the bundled fonts since M2.7 (engine and development routes); placed from the editor with the text tool since M3.5, edited in M3.6 |
| LY-03 | Shape layers | P0 | v0.1 | M2.6 | Rectangle, ellipse, line, polygon, star; data and bounds since M2.1, rendered since M2.6 (engine and development routes); created from the editor with the shape tools since M3.5 |
| LY-04 | Vector (path) layers | P1 | v0.3 | M5.2 | |
| LY-05 | Background layers | P0 | v0.1 | M2.4 | Modeled as the artboard background, not a node kind (in the model since M2.1) |
| LY-06 | Group layers | P0 | v0.1 | M2.1, M3.7 | M2.1: group nodes with bounds from their visible children; grouping commands and the layers panel shipped in M3.7 |
| LY-07 | Layer ordering | P0 | v0.1 | M3.7 || Shipped in M3.7: the four order commands with shortcuts, and reordering by drag and by the keyboard drag mode |
| LY-08 | Layer properties | P0 | v0.1 | M3.8 | Shipped in M3.8: the properties panel, its sections generated from the engine's parameter sets, with position, size, rotation, opacity, corner radius, polygon and star parameters, mixed values and calculations |
| LY-09 | Opacity | P0 | v0.1 | M2.4 | Node opacity in the model since M2.1; edited from the properties panel since M3.8 |
| LY-10 | Blending modes | P1 | v0.2 | M4.4 | The 16 separable and non-separable modes of the W3C compositing specification |
| LY-11 | Masks | P1 | v0.3 | M5.10, M8.5 | Vector masks first, painted raster masks in Phase 8 |
| LY-12 | Clipping | P1 | v0.3 | M5.10 | Clip groups and image-in-shape frames |
| LY-13 | Layer duplication | P0 | v0.1 | M3.7 || Shipped in M3.7: Duplicate in the panel, the menus and its shortcut |
| LY-14 | Layer effects (shadows, blur) *(added)* | P1 | v0.3 | M5.7 | Shared by text effects |

## C. Photo editing (`PH`)

| ID | Feature | Priority | Release | Milestone | Notes |
| --- | --- | --- | --- | --- | --- |
| PH-01 | Crop and resize | P1 | v0.2 | M4.3 | Non-destructive crop |
| PH-02 | Rotate and flip | P0 | v0.1 | M3.4 | Through node transforms; straighten in M4.3. Shipped in M3.4: the Arrange menu's flips and quarter turns, and free rotation on the canvas |
| PH-03 | Brightness and contrast | P0 | v0.1 | M4.2 | Shipped in M4.2: the Adjust section of the properties panel, with resets, hold to compare and the layer badge, on the pipeline of M4.1 |
| PH-04 | Saturation and exposure | P0 | v0.1 | M4.2 | Shipped in M4.2; exposure in stops, in linear light |
| PH-05 | Hue adjustments | P0 | v0.1 | M4.2 | Shipped in M4.2: a rotation of −180° … 180° |
| PH-06 | Color temperature | P0 | v0.1 | M4.2 | Temperature and tint. Shipped in M4.2 |
| PH-07 | Blur and sharpen | P1 | v0.2 | M4.5 | |
| PH-08 | Noise reduction | P2 | v0.2 | M4.5 | Basic bilateral filter; advanced denoise is AI territory |
| PH-09 | Vignette | P1 | v0.2 | M4.5 | |
| PH-10 | Filters and presets | P1 | v0.2 | M4.6 | Presets are saved adjustment stacks plus LUTs |
| PH-11 | Background removal | P1 | v1.x | M10.2 | Model-based; see AI-01 |
| PH-12 | Image masking | P1 | v0.3 | M5.10, M8.5 | |
| PH-13 | Image enhancement | P2 | v0.2 | M4.8 | Auto levels and auto white balance; AI enhancement in M10.3 |
| PH-14 | Non-destructive adjustment layers | P1 | v0.2 | M4.7 | |
| PH-15 | Curves, levels and histogram *(added)* | P1 | v0.2 | M4.8 | Expected by power users |

## D. Image manipulation (`IM`)

| ID | Feature | Priority | Release | Milestone | Notes |
| --- | --- | --- | --- | --- | --- |
| IM-01 | Pixel selection tools | P1 | v1.0 | M8.3 | Selection model and operations |
| IM-02 | Freehand selection | P1 | v1.0 | M8.3 | Lasso and polygonal lasso |
| IM-03 | Shape selection | P1 | v1.0 | M8.3 | Rectangle and ellipse |
| IM-04 | Magic wand | P1 | v1.0 | M8.4 | |
| IM-05 | Eraser | P1 | v1.0 | M8.2 | |
| IM-06 | Clone stamp | P2 | v1.0 | M8.6 | |
| IM-07 | Healing brush | P2 | v1.0 | M8.6 | |
| IM-08 | Paint brush | P1 | v1.0 | M8.2 | |
| IM-09 | Pencil | P1 | v1.0 | M8.2 | |
| IM-10 | Gradient tool | P1 | v1.0 | M8.7 | Gradient fills on shapes ship earlier in M5.1 |
| IM-11 | Color picker (eyedropper) | P1 | v1.0 | M8.7 | The color input control ships in M3.8 |
| IM-12 | Transform tools (distort, perspective, warp) | P2 | v1.0 | M8.8 | |
| IM-13 | Image compositing (merge, flatten, rasterize) | P1 | v1.0 | M8.8 | |

## E. Typography (`TY`)

| ID | Feature | Priority | Release | Milestone | Notes |
| --- | --- | --- | --- | --- | --- |
| TY-01 | Text editor | P0 | v0.1 | M3.6 | In-canvas editing, one style per text node in the MVP. Shipped in M3.6: entering by double-click, `Enter` and placement; caret and selection by pointer and keys (characters, words, lines, all); typing, deletion, line breaks and the clipboard; IME composition in place through the text-input proxy; undo in bursts; empty text removed on leaving |
| TY-02 | Font management | P1 | v0.3 | M5.6 | MVP ships a bundled font set (M2.7) |
| TY-03 | Font uploads | P1 | v0.3 | M5.6 | |
| TY-04 | Google Fonts integration | P1 | v0.3 | M5.6 | Self-hosted catalog, see [OQ-16](../architecture/open-questions.md#oq-16-font-catalog-hosting) |
| TY-05 | Text alignment | P0 | v0.1 | M2.7, M3.8 | Start, center, end and justify in the engine since M2.7; controls shipped in M3.8 |
| TY-06 | Letter spacing | P1 | v0.3 | M5.5 | |
| TY-07 | Line height | P1 | v0.3 | M5.5 | MVP uses the font default |
| TY-08 | Text effects | P1 | v0.3 | M5.7 | |
| TY-09 | Text outlines | P1 | v0.3 | M5.7 | |
| TY-10 | Curved text | P2 | v0.3 | M5.8 | |
| TY-11 | Text wrapping | P0 | v0.1 | M2.7 | Fixed-width boxes and auto-width, in the engine since M2.7 |
| TY-12 | Text on paths | P2 | v0.3 | M5.8 | |
| TY-13 | Rich text (mixed styles in one box) *(added)* | P1 | v0.3 | M5.5 | |

## F. Shapes and vector graphics (`VG`)

| ID | Feature | Priority | Release | Milestone | Notes |
| --- | --- | --- | --- | --- | --- |
| VG-01 | Basic shapes | P0 | v0.1 | M2.6, M3.5 | Rendered sharp at every zoom since M2.6; the creation tools since M3.5 |
| VG-02 | Custom paths | P1 | v0.3 | M5.2 | |
| VG-03 | Bézier curves | P1 | v0.3 | M5.2 | |
| VG-04 | Pen tool | P1 | v0.3 | M5.2 | |
| VG-05 | SVG import and export | P1 | v0.5 | M7.2, M7.3 | |
| VG-06 | Path editing | P1 | v0.3 | M5.3 | |
| VG-07 | Stroke and fill | P0 | v0.1 | M2.6, M3.8 | Solid colors in the MVP; solid fill and center-aligned stroke with caps and joins rendered since M2.6, edited from the properties panel since M3.8, with the color picker and recent colors |
| VG-08 | Gradients | P1 | v0.3 | M5.1 | |
| VG-09 | Pattern fills | P2 | v0.3 | M5.9 | |
| VG-10 | Boolean operations | P2 | v0.3 | M5.4 | |
| VG-11 | Vector transformations | P1 | v0.3 | M5.3 | |

## G. Templates (`TP`)

| ID | Feature | Priority | Release | Milestone | Notes |
| --- | --- | --- | --- | --- | --- |
| TP-01 | Template library | P1 | v0.4 | M6.6 | |
| TP-02 | Social media templates | P1 | v0.4 | M6.6 | Starter set |
| TP-03 | Marketing templates | P2 | v0.4 | M6.6 | Content work, grows over time |
| TP-04 | Presentation templates | P2 | v0.4 | M6.6 | Requires ED-17 |
| TP-05 | Business cards | P2 | v0.4 | M6.6 | Print sizes need DPI metadata |
| TP-06 | Posters | P2 | v0.4 | M6.6 | |
| TP-07 | Flyers | P2 | v0.4 | M6.6 | |
| TP-08 | Custom dimensions and size presets | P0 | v0.1 | M3.11 | Shipped in M3.11: the new-design dialog with ten presets in social, screen and print categories (data in `size-presets.json`), a custom width and height up to 16,384, and "From image…", whose artboard takes the image's size |
| TP-09 | User-created templates | P1 | v0.4 | M6.6 | |
| TP-10 | Template categories and search | P1 | v0.4 | M6.6 | |

## H. Asset management (`AS`)

| ID | Feature | Priority | Release | Milestone | Notes |
| --- | --- | --- | --- | --- | --- |
| AS-01 | Upload images | P0 | v0.1 | M2.5, M3.5 | MVP: import into the project (engine and OPFS store since M2.5; "Place image…", drop and paste in the editor since M3.5); cloud library in M6.4 |
| AS-02 | Upload SVG files | P1 | v0.5 | M7.2 | |
| AS-03 | Upload fonts | P1 | v0.3 | M5.6 | Same as TY-03 |
| AS-04 | Asset library | P1 | v0.4 | M6.4 | |
| AS-05 | Stock image integrations | P2 | v0.4 | M6.8 | Provider interface |
| AS-06 | Icons and illustrations | P1 | v0.4 | M6.8 | Openly licensed icon sets bundled |
| AS-07 | Backgrounds and textures | P2 | v0.4 | M6.8 | |
| AS-08 | Recent assets | P1 | v0.4 | M6.4 | |
| AS-09 | Favorites | P2 | v0.4 | M6.4 | |
| AS-10 | Asset tagging | P2 | v0.4 | M6.4 | |

## I. Export and import (`IO`)

| ID | Feature | Priority | Release | Milestone | Notes |
| --- | --- | --- | --- | --- | --- |
| IO-01 | PNG export | P0 | v0.1 | M3.12 | Shipped in M3.12: the export dialog (`Mod`+`Shift`+`E`, File > Export…, the header's button) exports the design's artboard as an sRGB PNG with three compression levels, delivered through the save picker or a download; `chromavel export` gives the same file from the command line |
| IO-02 | JPEG export | P0 | v0.1 | M3.12 | Shipped in M3.12: quality 1 – 100 and a background color for transparent areas, in the dialog and in `chromavel export` |
| IO-03 | WebP export | P1 | v0.5 | M7.1 | Lossy encoding has a constraint, see [KL-07](../tasks/known-limitations.md) |
| IO-04 | SVG export and import | P1 | v0.5 | M7.2, M7.3 | |
| IO-05 | PDF export | P1 | v0.5 | M7.4 | |
| IO-06 | GIF export | P2 | v0.5 | M7.5 | Animated GIF from the timeline in M11.4 |
| IO-07 | PSD compatibility | P2 | v0.5 | M7.6, M7.8 | Scoped import is P2; export is P3. See [competitive-analysis.md](competitive-analysis.md#psd-feasibility) |
| IO-08 | Import existing designs | P2 | v0.5 | M7.2, M7.6, M7.7 | Through SVG, PSD and extended raster formats |
| IO-09 | Export individual layers | P1 | v0.5 | M7.1 | |
| IO-10 | Export selected artboards | P1 | v0.5 | M7.1 | |
| IO-11 | Export at different resolutions | P0 | v0.1 | M3.12 | Scale factor in the MVP; presets and batches in M7.1. Shipped in M3.12: presets 0.5× – 4× and a custom scale from 0.5× to 4×, up to 16,384 px per side and 64 Mpx ([KL-46](../tasks/known-limitations.md#kl-46--exports-are-limited-to-64-megapixels)), with the pixel size and an estimated file size shown before export |
| IO-12 | Transparent backgrounds | P0 | v0.1 | M3.12 | PNG. Shipped in M3.12: "Transparent background" leaves out the artboard's fill, with straight alpha in the file |
| IO-13 | Native project file save and open *(added)* | P0 | v0.1 | M2.8, M3.11 | `.chromavel`: the format, `LoadDocument` and `SerializeDocument`, and `chromavel validate`, `convert` and `render` since M2.8. Shipped in M3.11: "Save to file…" (`Mod`+`S`, the save dialog and the kept file in Chromium, a download elsewhere) and "Open file…" (`Mod`+`O`, and files dropped on the home screen), with files that round-trip with the CLI |

## J. AI features (`AI`)

All AI features go through the provider interface defined in [SPEC-AI-001](../specifications/ai/provider-abstraction.md).

| ID | Feature | Priority | Release | Milestone | Notes |
| --- | --- | --- | --- | --- | --- |
| AI-01 | Background removal | P1 | v1.x | M10.2 | Can run locally in the browser |
| AI-02 | Image generation integrations | P2 | v1.x | M10.4 | |
| AI-03 | Image upscaling | P2 | v1.x | M10.3 | |
| AI-04 | Object removal | P2 | v1.x | M10.4 | |
| AI-05 | Generative fill | P2 | v1.x | M10.4 | |
| AI-06 | Text-to-design | P3 | v1.x | M10.5 | |
| AI-07 | AI image editing | P3 | v1.x | M10.4 | Instruction-based edits |
| AI-08 | Automatic layout suggestions | P3 | v1.x | M10.5 | |
| AI-09 | AI-powered content generation | P2 | v1.x | M10.5 | Copywriting in text nodes |

## K. Collaboration (`CO`)

| ID | Feature | Priority | Release | Milestone | Notes |
| --- | --- | --- | --- | --- | --- |
| CO-01 | Shared projects | P1 | v1.x | M9.2 | |
| CO-02 | Team workspaces | P1 | v0.4 | M6.7, M9.6 | Membership in M6.7, shared libraries in M9.6 |
| CO-03 | Real-time collaboration | P2 | v1.x | M9.5 | |
| CO-04 | Comments | P2 | v1.x | M9.3 | |
| CO-05 | Version history | P1 | v0.4 | M6.3, M9.4 | Snapshots stored from M6.3, browsing UI in M9.4 |
| CO-06 | Sharing links | P1 | v1.x | M9.2 | |
| CO-07 | Permissions | P1 | v0.4 | M6.7 | |
| CO-08 | Multiplayer editing | P2 | v1.x | M9.5 | Presence and live cursors |

## L. Animation and video (`AV`)

| ID | Feature | Priority | Release | Milestone | Notes |
| --- | --- | --- | --- | --- | --- |
| AV-01 | Timeline editor | P3 | v2.x | M11.2 | |
| AV-02 | Keyframes | P3 | v2.x | M11.2 | |
| AV-03 | Object animations | P2 | v2.x | M11.3 | Presets such as fade and slide |
| AV-04 | Transitions | P3 | v2.x | M11.3 | |
| AV-05 | Animated text | P3 | v2.x | M11.3 | |
| AV-06 | GIF creation | P2 | v2.x | M11.4 | |
| AV-07 | Video import | P3 | v2.x | M11.5 | |
| AV-08 | Video trimming | P3 | v2.x | M11.5 | |
| AV-09 | Video export | P3 | v2.x | M11.4 | |

## M. Platform and administration (`PL`)

| ID | Feature | Priority | Release | Milestone | Notes |
| --- | --- | --- | --- | --- | --- |
| PL-01 | User accounts | P1 | v0.4 | M6.2 | |
| PL-02 | Authentication | P1 | v0.4 | M6.2 | Password and OpenID Connect |
| PL-03 | Project management | P0 | v0.1 | M3.11, M6.3 | Local project list in the MVP; cloud in M6.3. Shipped in M3.11: the home screen with cards, thumbnails and times, and rename, duplicate, download and delete |
| PL-04 | Organizations and teams | P1 | v0.4 | M6.7 | |
| PL-05 | User permissions | P1 | v0.4 | M6.7 | |
| PL-06 | Subscription-ready architecture | P2 | v0.4 | M6.9 | Plans and entitlements; no payment processing |
| PL-07 | Storage management | P1 | v0.4 | M6.9 | |
| PL-08 | Usage limits | P2 | v0.4 | M6.9 | |
| PL-09 | Plugin management | P2 | v2.x | M12.3 | |
| PL-10 | Admin dashboard | P2 | v0.4 | M6.9 | |
| PL-11 | Self-hosted configuration | P1 | v0.4 | M6.9 | |
| PL-12 | Local-first project storage *(added)* | P0 | v0.1 | M3.11 | Browser storage with autosave. Shipped in M3.11: designs in the browser's private file system with an index, autosaved within 5 s by atomic writes, one tab at a time, the storage banner with "Download a copy", the nearly-full warning, the persistence request and the collection of unused images |
| PL-13 | Plugin runtime and API *(added)* | P2 | v2.x | M12.2 | |
| PL-14 | Desktop application *(added)* | P2 | v2.x | M12.4 | |
| PL-15 | Headless CLI and automation API *(added)* | P1 | v0.1 | M1.6, M12.5 | CLI from the MVP: M1.6 shipped `chromavel render` (then a built-in spike scene, removed in M3.2) and `chromavel compare` (golden comparison); documents from M2.4 and M2.8; public HTTP API in M12.5 |
| PL-16 | Internationalization *(added)* | P1 | v0.1 | M1.5 | Infrastructure shipped in M1.5: ICU message catalog, locale negotiation with English fallback, `lang` and `dir`, pseudo-locale check; translations follow |

## Summary

| Priority | Count | Meaning for planning |
| --- | --- | --- |
| P0 | 41 | Defines the MVP together with [mvp-definition.md](mvp-definition.md) |
| P1 | 71 | Delivered by v1.0 where dependencies allow, otherwise first in line afterwards |
| P2 | 37 | Scheduled, lower urgency |
| P3 | 10 | Exploratory; revisit before committing |
