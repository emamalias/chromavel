# Known Limitations

Things Chromavel does not do, or does imperfectly, **that a user or operator can run into**, stated plainly so that nobody has to discover them by losing work. Internal shortcuts are in [technical-debt.md](technical-debt.md); features that are simply scheduled for later are in the [feature inventory](../product/feature-inventory.md).

## Rules

- A limitation is added here when it is designed in, discovered, or accepted, in the same change.
- Each entry says what the user experiences, why, what to do instead, and whether and when it is expected to change.
- Limitations that affect data safety are also surfaced in the product itself, not only here.
- Release notes link to this file; entries removed by a release are moved to [Lifted](#lifted).

No release exists yet. The entries below are limitations **designed into the MVP (v0.1)** and are to be confirmed, corrected or extended as the MVP is built.

## Summary

| ID | Limitation | Applies from | Planned change |
| --- | --- | --- | --- |
| KL-01 | No accounts, cloud storage or sync | v0.1 | v0.4 |
| KL-02 | Projects are stored per browser and per device | v0.1 | v0.4 |
| KL-03 | Browser storage can be cleared by the browser or the user; it is not a backup | v0.1 | Mitigated in v0.1; cloud in v0.4 |
| KL-04 | Maximum image size 8,192 px on the longest side | v0.1 | v1.0 |
| KL-05 | Embedded color profiles are ignored; everything is treated as sRGB | v0.1 | Undecided ([OQ-09](../architecture/open-questions.md#oq-09-color-management-beyond-srgb)) |
| KL-06 | Export formats limited to PNG and JPEG; no import of SVG, PDF or PSD | v0.1 | v0.5 |
| KL-07 | Lossy WebP export may be unavailable or differ between browser and native builds | v0.5 | Depends on [OQ-14](../architecture/open-questions.md#oq-14-lossy-webp-encoding) |
| KL-08 | Some keyboard shortcuts are reserved by browsers | v0.1 | Desktop app (v2.x) |
| KL-09 | The canvas has limited screen-reader support | v0.1 | Improved incrementally |
| KL-10 | Limited fonts; color emoji and some scripts may not render | v0.1 | v0.3 |
| KL-11 | Reduced precision on devices without float render targets | v0.1 | None planned |
| KL-12 | Requires WebGL2 or WebGPU; no software fallback in the browser | v0.1 | None planned |
| KL-13 | One artboard per document | v0.1 | v0.2 |
| KL-14 | Undo history is lost when the project is closed | v0.1 | v1.x |
| KL-15 | Tablets and phones are not supported | v0.1 | Tablets v0.3; phones view and export only from v0.4 |
| KL-16 | Very large documents are slower | v0.1 | v0.2 onward |
| KL-17 | Raw camera files, HEIC and CMYK images are not supported | v0.1 | Undecided |
| KL-18 | Opening a project in two tabs at once is restricted | v0.1 | v1.x |
| KL-19 | Notifications (toasts) cannot be reached with F6 | v0.1 | When React Aria's toast region joins landmark navigation |
| KL-20 | Ungrouping drops the group's own opacity, blend mode and visibility | v0.1 | Undecided |
| KL-22 | Images cannot be imported in Safari's private windows | v0.1 | Undecided |
| KL-23 | Emoji are drawn in one color, the text's fill, not in their own colors | v0.1 | Undecided |
| KL-24 | A tab in text is as wide as a space | v0.1 | M5.5 |
| KL-25 | Thai, Khmer, Lao and Myanmar text wraps between any two characters, not between words | v0.1 | Undecided |
| KL-26 | Files added to a project archive by other tools are dropped when Chromavel saves it | v0.1 | Undecided |
| KL-28 | Artboards cannot be selected by clicking the canvas | v0.1 | v0.2 (artboard labels, M3.14) |
| KL-30 | Caret movement and selection in right-to-left and complex scripts are not verified | v0.1 | v0.3 (M5.5) |
| KL-31 | While you edit a text, the caret does not follow edits other people make to it | v0.1 | M9.1 |
| KL-32 | The layers panel does not remember which groups and artboards were expanded when a project is reopened | v0.1 | Not scheduled |
| KL-33 | The properties panel sets all four corner radii of a rectangle together | v0.1 | Not scheduled; considered with M5.1 |
| KL-34 | Turning a fill or stroke off forgets its color and width | v0.1 | Considered with M5.1 |
| KL-35 | Fields that show "Mixed" cannot be stepped or scrubbed, only typed into | v0.1 | Not scheduled |
| KL-36 | The style last used for a creation tool is forgotten when the page reloads | v0.1 | Not scheduled |
| KL-37 | Elements cannot be aligned to one chosen element of the selection, except by locking it | v0.1 | Not scheduled |
| KL-38 | Alignment and distribution go by an element's box and ignore its stroke | v0.1 | Not scheduled; considered with M5.1 |
| KL-39 | No tidy-up into a grid, and no distribution by a typed spacing, by centers or by edges | v0.1 | Not scheduled |
| KL-40 | Copied images are pasted only within the same browser | v0.1 | Phase 6 (cloud assets) |
| KL-41 | Paste from a menu may need the browser's permission; the keyboard shortcut always works | v0.1 | Desktop app (v2.x) |
| KL-42 | From other applications only images and plain text are pasted | v0.1 | SVG with M7.2; styled text undecided |
| KL-43 | No context menu while a text is edited | v0.1 | Not scheduled |
| KL-44 | Project files larger than 1 GiB cannot be saved or opened in the browser | v0.1 | Not scheduled |
| KL-45 | Designs cannot be created where the browser offers no storage, such as some private windows | v0.1 | Undecided |
| KL-46 | An exported image is limited to 64 megapixels, as well as 16,384 px per side | v0.1 | With the export framework (M7.1) at the earliest |
| KL-47 | An export interrupted by a reset of the graphics device fails and must be started again | v0.1 | Not scheduled |
| KL-48 | The file size shown before an export is a rough estimate | v0.1 | M7.1 |
| KL-50 | The grid settings, the rulers' unit and the view toggles belong to the browser, not to the design | v0.2 | Not scheduled |
| KL-51 | Guides are locked all together, not one by one | v0.2 | Not scheduled |
| KL-52 | The properties panel shows positions and sizes in pixels whatever unit the rulers use | v0.2 | Not scheduled |
| KL-53 | Layers in a rotated artboard are cut at a box around the artboard, not at its turned edges | v0.2 | T-0272 |

## Details

### KL-01, KL-02 — Local only

**What you experience.** There is no sign-in. A project made in one browser does not appear in another browser, another profile, or another device. Private or incognito windows may keep nothing.

**Why.** The MVP is local-first by decision ([ADR-012](../architecture/technical-decisions.md#adr-012-the-mvp-is-local-first-with-no-backend)): it works offline and can be hosted anywhere as static files.

**What to do.** Use "Save to file…" in the editor, or "Download" on the home screen, to get the `.chromavel` file, and open it elsewhere with "Open file…".

**Planned.** Accounts and cloud projects in v0.4 (Phase 6).

### KL-03 — Browser storage is not a backup

**What you experience.** Projects kept only in the browser can disappear if you clear site data, if the browser evicts storage under disk pressure, or after a period without visiting the site in browsers that expire script-writable storage (Safari does this for sites that are not installed or regularly used).

**Why.** Browsers treat site storage as a cache unless persistence is granted, and the rules differ by browser.

**What the product does.** Requests persistent storage; shows remaining quota; warns when storage is not persistent; reminds you to download a copy of projects that have never been exported; where the browser allows it (Chromium-based browsers, through the File System Access API), lets you save directly to a file on disk so the real copy is yours.

**What to do.** Download a copy of anything you care about.

**Per browser.** Measured for [OQ-17](../architecture/open-questions.md#oq-17-browser-storage-limits) on 2026-12-19 in Chromium 159 and Firefox 159 on Linux, each with a new profile; Safari's column is taken from its documentation and is unverified.

| | Chromium (measured) | Firefox (measured) | Safari (documentation, unverified) |
| --- | --- | --- | --- |
| Space a new profile is offered | 10 GiB, growing with the disk | About 1.6 GB per site | Up to about 60% of the disk in recent versions |
| Persistent storage | Granted or refused by the browser without asking (use of the site, an installed application, a bookmark); refused on a new profile | The browser asks you; until you allow it, storage is not persistent | Decided by the browser |
| When designs can disappear | Under disk pressure while storage is not persistent; when site data is cleared | The same | The same, and after seven days without visiting the site unless it is installed |
| Saving to a file | A save dialog, and "Save to file…" writes the same file again during the session | A download | A download |

Private windows were not measured in any browser; see [KL-45](#kl-45--no-designs-without-browser-storage).

**Planned.** Cloud storage in v0.4. The behavior above is built by M3.11 ([SPEC-EDT-009](../specifications/editor/project-lifecycle.md)); its browser tests confirmed the two measured columns where they can be observed (the save dialog and the kept file in Chromium, the download in Firefox, the nearly-full warning and the banner in both; SPEC-EDT-009 T-24, T-26). Safari's column is verified when WebKit runs in CI again (T-0215).

### KL-04 — Image size limit

**What you experience.** Images larger than 8,192 px on the longest side are downscaled when imported, with a notice. Export is limited to 16,384 px per side and to 64 megapixels in all ([KL-46](#kl-46--exports-are-limited-to-64-megapixels)).

**Why.** GPU texture limits on common devices and browser memory limits ([NFR-32](../product/non-functional-requirements.md#memory-and-limits)).

**Planned.** Tiled images up to 30,000 px in v1.0 (M8.1).

### KL-05 — Color profiles ignored

**What you experience.** A photo with an embedded wide-gamut profile (Display P3, Adobe RGB, ProPhoto) will look less saturated or shifted compared with a color-managed viewer, because its numbers are interpreted as sRGB. Exports are sRGB. There is no CMYK and no soft proofing, so Chromavel is not suitable for color-critical or print-production work.

**Why.** The MVP color pipeline is sRGB only ([ADR-009](../architecture/technical-decisions.md#adr-009-color-pipeline)); correct color management affects decoding, compositing, text, export and every shader, and is a decision not yet made.

**What the product does.** Notes at import that a profile was found and ignored.

**What to do.** Convert images to sRGB before importing.

**Planned.** Undecided; converting to sRGB on import is the likely first step.

### KL-06 — Formats

**What you experience.** v0.1 imports PNG, JPEG, WebP and GIF (first frame) as images and exports PNG and JPEG. It cannot open SVG, PDF, PSD, AI, Figma, Canva or XCF files, and cannot export SVG or PDF.

**Planned.** SVG, PDF and WebP export and SVG import in v0.5; PSD import as a best-effort conversion later in Phase 7, with the losses listed in [competitive-analysis.md](../product/competitive-analysis.md#psd-feasibility). Formats of other proprietary tools are not planned.

**Will remain true.** PSD support will never be complete: smart objects, many adjustment layers and layer styles, and text fidelity cannot be reproduced exactly.

### KL-07 — Lossy WebP

**What you experience.** When WebP export arrives, lossless WebP will work everywhere, but lossy WebP may be missing in some builds, or produce slightly different files in the browser and in the command-line tool.

**Why.** A permissively licensed pure-Rust lossy WebP encoder of adequate quality is not established; alternatives are a C library compiled to WebAssembly (size, build complexity) or the browser's own encoder (not available natively, results vary by browser). See [OQ-14](../architecture/open-questions.md#oq-14-lossy-webp-encoding).

### KL-08 — Shortcuts reserved by the browser

**What you experience.** Some familiar shortcuts cannot be used in a browser tab because the browser handles them first, for example `Ctrl/Cmd+N`, `Ctrl/Cmd+T`, `Ctrl/Cmd+W`, and in some browsers `Ctrl/Cmd+Shift+N`. `Ctrl/Cmd+S` and `Ctrl/Cmd+O` are intercepted by Chromavel where the browser permits it. Some browser or operating-system gestures (pinch, swipe back) may compete with canvas gestures.

**What the product does.** Uses alternative default shortcuts where needed, shows the actual shortcut in menus, and lets you change shortcuts. The alignment shortcuts use `Alt` with a letter (`Alt`+`A`, `D`, `W`, `S`, `H`, `V`, and `Alt`+`Shift`+`H`, `V`), which some browsers also use for their own menus or address bar; while the editor has focus Chromavel takes them first, as Chromium and Firefox are tested to allow. Where a browser or the operating system takes one anyway, the Arrange menu and the alignment bar run the same commands. Every shortcut of the default map (Help › Keyboard shortcuts) is taken by Chromavel with the canvas focused in Chromium and Firefox on Linux, as their tests verify; `Ctrl/Cmd+V` is left to the browser, which hands the clipboard to Chromavel as a paste. So are the view shortcuts of v0.2 (`Shift`+`R`, `Ctrl/Cmd+'`, `Ctrl/Cmd+Shift+'`, `Ctrl/Cmd+;`, `Ctrl/Cmd+Alt+;`, `Ctrl/Cmd+Shift+;`) and `Ctrl/Cmd+K` for the command palette, which Chromium and Firefox use for their search or address bar ([SPEC-EDT-011](../specifications/editor/rulers-guides-snapping.md) T-28); the View and Help menus and the palette run the same commands. macOS and Windows are not yet verified.

**Planned.** The desktop application (Phase 12) does not have this restriction. Installing the web app as a standalone window reduces it in some browsers.

### KL-09 — Screen-reader support on the canvas

**What you experience.** The panels, menus and dialogs are fully accessible. The canvas is a drawing surface, not a document: a screen reader hears announcements for selection, movement and results, and can navigate objects through the layers panel and keyboard commands, but cannot explore the visual composition spatially, and visual judgments (does this look balanced?) are not conveyed.

**Why.** Canvas content is pixels drawn by the engine; there is no DOM element per object.

**What the product does.** Every operation is available by keyboard and command; objects have names and can have alternative text; selection and results are announced. Targets are in [non-functional-requirements.md](../product/non-functional-requirements.md#accessibility).

**Planned.** An accessible object outline mirrored from the layer tree is considered after the MVP.

### KL-10 — Fonts and scripts

**What you experience.** v0.1 ships a small set of bundled fonts and lets you add your own font files. There is no font catalog. Color emoji may appear monochrome or as missing-glyph boxes depending on the font format. Complex scripts are shaped correctly when a font that covers them is loaded, but the bundled set covers mainly Latin, Greek and Cyrillic. Vertical text is not supported. Fonts you add are stored in the browser and are **not** embedded in the project file, so a project opened elsewhere may show a substitute font, with a warning.

**Why.** Font files are large; licensing varies per font ([OQ-15](../architecture/open-questions.md#oq-15-font-embedding-in-project-files)); color font formats need rasterizer support that depends on the text stack decision ([OQ-03](../architecture/open-questions.md#oq-03-text-stack)).

**Planned.** Font catalog and management in v0.3 (M5.5); embedding subject to OQ-15.

### KL-11 — Reduced precision on some devices

**What you experience.** On devices whose graphics driver cannot render to 16-bit float textures (some older mobile and integrated GPUs under WebGL2), strong combinations of adjustments, large blurs and smooth gradients may show slight banding that does not appear on other devices. Exports made on such a device have the same limitation.

**Why.** The fallback uses 8-bit intermediates ([OQ-06](../architecture/open-questions.md#oq-06-float-render-targets-on-webgl2)).

**What to do.** Export on a device with WebGPU, or with the command-line tool.

### KL-12 — GPU required

**What you experience.** Chromavel needs WebGPU or WebGL2 with hardware acceleration. With acceleration disabled, on blocklisted drivers, or in some remote-desktop and virtual-machine setups, the editor shows an explanation instead of starting, or runs slowly on the browser's software renderer. Only Chromium-based browsers have such a software renderer; Firefox without hardware acceleration shows the explanation.

**Why.** All rendering and image processing is GPU-based, with one implementation ([ADR-003](../architecture/technical-decisions.md#adr-003-wgpu-as-the-rendering-backend), [ADR-014](../architecture/technical-decisions.md#adr-014-one-gpu-implementation-of-image-adjustments)).

**Supported browsers** are listed in [non-functional-requirements.md](../product/non-functional-requirements.md#compatibility).

### KL-13 — One artboard

**What you experience.** A v0.1 document has a single artboard (page). Multi-page designs need one project per page.

**Planned.** Multiple artboards and pages in v0.2 (M3.14). The file format already allows them.

### KL-14 — Undo history is per session

**What you experience.** After closing and reopening a project, you cannot undo changes made before closing. Within a session, at least 200 steps are kept, fewer if memory is tight.

**Planned.** Version history in v1.x (M9.4) gives named restore points; persistent undo is not currently planned.

### KL-15 — Tablets and phones

**What you experience.** v0.1 targets desktop browsers with a pointer and keyboard ([NFR-40](../product/non-functional-requirements.md#compatibility)). On tablets, basic touch and pen gestures may work but nothing is guaranteed. On phones the interface does not fit.

**Planned.** Tablet use with touch and pen in v0.3 (NFR-43). On phones, opening, viewing and exporting from v0.4 (NFR-44); editing on phones is not promised.

### KL-16 — Large documents

**What you experience.** The MVP is tuned for documents of around a hundred objects. Documents with thousands of objects, or many large photos, will pan and edit less smoothly and use more memory.

**Why.** Simple internal structures are used first ([TD-05](technical-debt.md), [TD-06](technical-debt.md)).

**Planned.** Large-document targets apply from v0.2 ([NFR-07](../product/non-functional-requirements.md#interaction)).

### KL-17 — Unsupported image types

**What you experience.** Raw camera files, HEIC and HEIF, AVIF, TIFF, 16-bit-per-channel data (reduced to 8-bit) and CMYK JPEGs are not supported or are converted with loss in v0.1. Animated GIF and WebP import only the first frame.

**Why.** Codec size, licensing and patents (HEIC in particular), and the sRGB 8-bit document model.

**Planned.** AVIF and TIFF are considered in Phase 7; HEIC and raw are undecided.

### KL-18 — Two tabs, one project

**What you experience.** If a project is already open in another tab, a second tab does not open it: it asks whether to open it here instead. If you do, the first tab stops saving and offers a download of what it holds ([SPEC-EDT-009](../specifications/editor/project-lifecycle.md) FR-36 – FR-40).

**Why.** Without a server there is no merging of concurrent edits; a single-writer lock prevents one tab from overwriting the other ([TD-16](technical-debt.md)).

Where the browser has no Web Locks, the second tab opens the project, and the first learns of it at its next save, which it refuses to write (FR-40; verified by SPEC-EDT-009 T-25 in Chromium and Firefox).

**Planned.** Real-time collaboration (M9.5) removes the restriction for cloud projects.

### KL-19 — Notifications are not in the F6 cycle

**What you experience.** F6 and Shift+F6 move between the editor's regions but never into a notification (toast), so a keyboard user cannot reach a toast's close button. Notifications are announced by screen readers, carry no actions, and close by themselves after five seconds.

**Why.** The shell's regions use React Aria's landmark navigation ([SPEC-EDT-010](../specifications/editor/application-shell.md), open question 8). React Aria Components 1.23's toast region, which it still marks unstable ([TD-26](technical-debt.md)), does not take part in that navigation in practice (checked in Chromium and jsdom).

**What to do.** Nothing is lost: a notification only confirms or reports what the page already shows.

**Planned.** Revisited when React Aria marks its toast stable, or when a toast first needs an action.

### KL-20 — Ungrouping drops the group's own appearance

**What you experience.** When a group has its own opacity, blend mode or is hidden, ungrouping it places its children in its parent with their own settings only: they show at full group opacity and visible, even if the group was faded or hidden. Their positions are kept.

**Why.** Each child keeps its own opacity, and a group's opacity applies to the group as a whole, which cannot be reproduced exactly on separate children ([SPEC-ENG-003](../specifications/engine/engine-bridge.md#7-api-or-engine-interfaces), `Ungroup`).

**What to do.** Adjust the children's opacity or visibility after ungrouping, or undo.

**Planned.** Undecided; revisited when blend modes beyond normal arrive (M4.4).

### KL-22 — No image imports in Safari's private windows

**What you experience.** In a private Safari window, importing an image fails with a storage error and nothing is added.

**Why.** Imported images are kept in the browser's Origin Private File System ([SPEC-AST-001](../specifications/assets/local-asset-store.md)), which WebKit does not offer in private (ephemeral) sessions. Playwright's WebKit runs the same way, so the browser tests of the asset store run in Chromium and Firefox only.

**What to do.** Use a regular Safari window, or another browser.

**Planned.** Undecided; an in-memory store for the session is the likely answer if private windows matter.

### KL-23 — Emoji are drawn in one color

**What you experience.** Emoji in text appear as outlines in the text's color, like other characters, rather than in their usual colors.

**Why.** Color emoji fonts describe glyphs with gradients, layers or embedded bitmaps, which the vector rasterizer does not draw yet. The bundled emoji fallback is Noto Emoji, an outline font ([ADR-010](../architecture/technical-decisions.md#adr-010-text-stack)).

**What to do.** Nothing; emoji are readable and export the same way.

**Planned.** Undecided; with gradient paints in the rasterizer (M5.2) at the earliest.

### KL-24 — A tab is as wide as a space

**What you experience.** A tab character in a text box moves the following text by one space, not to the next tab stop.

**Why.** The layout library, Parley ([ADR-010](../architecture/technical-decisions.md#adr-010-text-stack)), has no tab stops, so a tab is laid out as a space.

**What to do.** Use several spaces, or separate text boxes for columns.

**Planned.** With text spacing controls (M5.5).

### KL-25 — Some Southeast Asian scripts wrap between any characters

**What you experience.** In a fixed-width text box, Thai, Khmer, Lao and Myanmar text can wrap in the middle of a word.

**Why.** These scripts write words without spaces; finding word boundaries needs dictionaries, which would add to the download, and the MVP's layout does not include them ([ADR-010](../architecture/technical-decisions.md#adr-010-text-stack)). No font for these scripts is bundled either, so they also show as missing-glyph boxes unless such a font is registered.

**What to do.** Insert line breaks by hand, or use an auto-width text box.

**Planned.** Undecided; with font upload (M5.6) at the earliest.

### KL-26 — Extra files in a project archive are not kept

**What you experience.** If you add your own files to a `.chromavel` archive with a ZIP tool (notes, a second thumbnail), Chromavel opens the project normally but does not write those files back when it saves.

**Why.** A project file holds the manifest, the document, its assets and a thumbnail ([SPEC-ENG-004](../specifications/engine/project-file-format.md)). Assets live in the asset store between opening and saving, so entries the format does not know have nowhere to stay.

**What to do.** Keep other files next to the project, not inside it. Unknown data inside `document.json` (members and node kinds from newer versions) is kept.

**Planned.** Undecided.

### KL-28 — Artboards cannot be selected by clicking the canvas

**What you experience.** Clicking an artboard's background on the canvas clears the selection instead of selecting the artboard, and a marquee never selects artboards.

**Why.** Clicking the background is how you deselect, and it starts a marquee; artboards are meant to be picked by their name label above the canvas ([SPEC-EDT-002](../specifications/editor/selection-and-transform.md) FR-6, FR-10), and the canvas does not draw labels yet.

**What to do.** Select an element inside the artboard and press `Shift`+`Enter` to select its parent artboard, or use the layers panel (M3.7).

**Planned.** Artboard labels arrive with multiple artboards in M3.14.

### KL-30 — Caret movement in right-to-left text is not verified

**What you experience.** In Arabic, Hebrew or mixed-direction text, and in scripts such as Devanagari or Thai, the caret may move or select in an unexpected order with the arrow keys, though typing and deleting work.

**Why.** Text editing ([SPEC-TYP-002](../specifications/typography/text-editing.md)) moves the caret through the text's logical order and its geometry comes from the layout library; behavior that matches each platform's conventions is verified for left-to-right text only.

**What to do.** Select with the mouse, or select all and retype.

**Planned.** Verified with rich text in M5.5 (SPEC-TYP-003).

### KL-31 — The caret does not follow remote edits

**What you experience.** Nothing yet: documents are edited by one person. Once collaboration arrives, if someone else changes a text you are editing, your caret keeps its position counted from the start of the text rather than staying next to the same letter.

**Why.** The editor clamps its selection after any change ([SPEC-TYP-002](../specifications/typography/text-editing.md) FR-18) instead of transforming it through the other person's edit.

**What to do.** Nothing.

**Planned.** With the collaboration model (M9.1).

### KL-32 — The layers panel forgets which groups were open

**What you experience.** When you reopen a project or reload the page, the layers panel starts with every artboard expanded and every group collapsed, whatever you had opened or closed before. Within one editing session your choices are kept, also when you close and reopen the panel.

**Why.** Which rows are expanded is interface state, not part of the document ([SPEC-EDT-005](../specifications/editor/layers-panel.md) FR-4): the project file holds the design only, and projects are not stored between sessions until M3.11.

**What to do.** Nothing; selecting an element on the canvas opens the groups around it in the panel.

**Planned.** Not scheduled. Project storage (M3.11) keeps project data only ([SPEC-EDT-009](../specifications/editor/project-lifecycle.md) open question 14); per-project interface state is decided when it is asked for.

### KL-33 — The properties panel sets all four corner radii together

**What you experience.** A rectangle has one "Corner radius" field. A rectangle whose corners differ (from a file made elsewhere) shows "Mixed", and typing a value rounds all four corners alike.

**Why.** The model stores four radii, but the panel of the MVP offers one control per parameter ([SPEC-EDT-006](../specifications/editor/properties-panel.md) open question 5).

**What to do.** Nothing in the editor; differing corners in a loaded file are kept until you type a radius.

**Planned.** Not scheduled; considered with the stroke options of M5.1, which revisits the shape sections of the panel.

### KL-34 — Turning a fill or stroke off forgets its color

**What you experience.** When you switch a shape's fill or stroke off in the properties panel and on again, it comes back with the default color (and, for a stroke, the default width), not the one it had.

**Why.** The document stores a fill or stroke only while it is on ([SPEC-EDT-006](../specifications/editor/properties-panel.md) FR-14); keeping a paint that is not drawn needs a change to the model, which M5.1 makes for several fills and strokes.

**What to do.** Use undo right after switching off, or pick the color again from the recent colors in the picker.

**Planned.** Considered with M5.1, which gives a node several fills and strokes and can keep one that is switched off.

### KL-35 — Mixed values cannot be stepped or scrubbed

**What you experience.** With several elements selected whose values differ, a number field shows "Mixed". You can type a value, which all of them take, but the arrow keys and dragging on the label do nothing, and you cannot make every element "10 wider".

**Why.** Stepping needs a value to start from, and changing each element relative to its own value needs a command the engine does not have ([SPEC-EDT-006](../specifications/editor/properties-panel.md) FR-22, open question 10).

**What to do.** Type the value, or change the elements one at a time. To move or scale several elements together, use the handles, the arrow keys on the canvas or the Arrange commands.

**Planned.** Not scheduled.

### KL-36 — The last-used style is forgotten when the page reloads

**What you experience.** After you style a shape or a text in the properties panel, the next one you draw with the same tool looks the same. After a reload, or in another tab, the tools draw with their original defaults again.

**Why.** The last-used style of each tool is state of the editing session ([SPEC-EDT-006](../specifications/editor/properties-panel.md) FR-35); it is not part of the project file, and projects are not stored between sessions until M3.11.

**What to do.** Style the first element again; later ones follow it.

**Planned.** Not scheduled. Project storage (M3.11) keeps project data only ([SPEC-EDT-009](../specifications/editor/project-lifecycle.md) open question 14); per-project interface state is decided when it is asked for.

### KL-37 — No alignment to a chosen element

**What you experience.** With several elements selected, the align commands bring them to the edge or center of the whole selection. You cannot click one of them to make it the element the others are aligned to, as some design tools allow.

**Why.** The MVP's alignment has one rule for its reference ([SPEC-EDT-007](../specifications/editor/alignment-and-distribution.md) FR-8); a key object needs a second kind of selection state and its own feedback on the canvas, which the milestone leaves out.

**What to do.** Lock the element the others should follow (Arrange › Lock/Unlock, or the lock button in the layers panel), select it together with the others, and align: a locked element stays where it is and the others are aligned to it. Unlock it afterwards.

**Planned.** Not scheduled.

### KL-38 — Alignment ignores strokes

**What you experience.** Elements are aligned and distributed by their box: the shape itself, without its stroke. Two shapes with strokes of different widths, aligned left, have their outlines at the same place and their painted edges half a stroke width apart; gaps made equal by distribution are measured between boxes, not between painted edges.

**Why.** The box is what the selection outline shows and what the properties panel's X, Y, W and H describe, so aligned elements show equal numbers there ([SPEC-EDT-007](../specifications/editor/alignment-and-distribution.md) FR-1, open question 1). An option to align by the painted bounds does not exist.

**What to do.** For thick strokes, adjust the position by half the difference of the stroke widths in the properties panel.

**Planned.** Not scheduled; considered with the stroke options of M5.1, which add strokes drawn inside or outside the outline.

### KL-39 — No tidy-up or spacing by a typed value

**What you experience.** "Distribute" keeps the two outer elements where they are and makes the gaps between the others equal. You cannot enter the gap you want, distribute by the elements' centers or edges, or arrange elements into rows and columns in one step. When the elements are together longer than the space between the outer two, their centers are spaced equally instead.

**Why.** The milestone delivers the two distribution commands every tool has ([SPEC-EDT-007](../specifications/editor/alignment-and-distribution.md) FR-11 – FR-13); the others need a field for the spacing and rules for rows, which are out of its scope.

**What to do.** Move the outer elements to where the row should begin and end, then distribute. For an exact gap, set the positions in the properties panel; a calculation such as `120+16` is accepted there.

**Planned.** Not scheduled.

### KL-40 — Copied images do not travel between browsers

**What you experience.** Elements copied in Chromavel can be pasted into any design open in the same browser, with their images. Pasted into Chromavel in another browser, another browser profile, a private window or another device, shapes and text arrive, but images are left out and a message says how many. If you copied only images, a flat picture of them is pasted instead.

**Why.** The clipboard carries the description of the elements, not the image files, which can be many megabytes each; the files are in the browser's local storage, which browsers and profiles do not share ([SPEC-EDT-008](../specifications/editor/clipboard-shortcuts-and-context-menus.md) FR-4, FR-11, open question 3).

**What to do.** Place the image files again in the other browser ("Place image…", or drag them onto the canvas), or work in one browser. From M3.11, save the project as a file and open it in the other browser: the file contains its images.

**Planned.** Phase 6, when images can be kept in the cloud asset library.

### KL-41 — Paste from a menu may need the browser's permission

**What you experience.** Pasting with `Ctrl/Cmd+V` always works. "Paste", "Paste in place" and "Paste here" chosen from a menu make the browser ask for permission to read the clipboard, or show its own small "Paste" button to confirm. If you refuse, or the browser does not offer this, the menu pastes what you last copied in the same tab, which may be older than what the clipboard holds now; if there is nothing, a message asks you to press the shortcut. In a browser that does not let a page write to the clipboard, what you copy can be pasted in the same tab only, and a message says so.

**Why.** Browsers hand clipboard content to a page freely only in answer to the paste key; every other read is behind a permission, to protect what you copied elsewhere ([SPEC-EDT-008](../specifications/editor/clipboard-shortcuts-and-context-menus.md) FR-26, FR-28).

**What to do.** Use `Ctrl/Cmd+V`, or allow clipboard access for Chromavel in the browser's site settings.

**Planned.** The desktop application (Phase 12) does not have this restriction.

### KL-42 — Only images and plain text are pasted from other applications

**What you experience.** A picture copied in another application becomes an image; text becomes one text element in the current text style, without the fonts, colors, lists or tables it had. Vector artwork copied from another design tool arrives as that tool's picture or text, not as editable shapes; SVG code is pasted as text. Content that carries both a picture and text, such as cells copied from some spreadsheets, is pasted as the picture.

**Why.** Web pages and other tools put HTML and their own private formats on the clipboard. Chromavel treats pasted HTML and SVG as untrusted and does not interpret them ([SPEC-EDT-008](../specifications/editor/clipboard-shortcuts-and-context-menus.md) FR-21, FR-27; [security.md](../architecture/security.md#client-side-controls)).

**What to do.** For text with a style, paste and set the style in the properties panel. For a table or a chart, paste its picture or a screenshot.

**Planned.** SVG import with M7.2; styled text is undecided.

### KL-43 — No context menu while a text is edited

**What you experience.** While you type in a text on the canvas, the secondary mouse button opens no menu; the context-menu key and `Shift`+`F10` open the browser's own menu for the text being typed. Cut, copy and paste work with their shortcuts and from the Edit menu, and act on the text.

**Why.** The canvas's context menu acts on elements; a menu for the text being edited (with spelling, for example) needs the browser's own text menu, which the canvas does not have ([SPEC-EDT-008](../specifications/editor/clipboard-shortcuts-and-context-menus.md) FR-30, FR-45).

**What to do.** Use the shortcuts or the Edit menu; press `Escape` to finish editing and reach the element's menu.

**Planned.** Not scheduled.

### KL-44 — Large project files in the browser

**What you experience.** "Save to file…", "Download" and "Open file…" refuse a project whose `.chromavel` file would be, or is, larger than 1 GiB, with a message. The design itself keeps working and stays stored in the browser.

**Why.** In the browser a project file is built and read in memory by the engine ([SPEC-EDT-009](../specifications/editor/project-lifecycle.md) FR-18, FR-19), and a browser tab's engine has a few gigabytes at most. The command-line tool has only the limits of the file format.

**What to do.** Use fewer or smaller images in one design, or split it into several.

**Planned.** Not scheduled; writing the file in pieces onto the disk is the likely answer.

### KL-45 — No designs without browser storage

**What you experience.** In a browser window that offers the site no storage (private windows of some browsers, or storage turned off in the settings), the home screen says that designs can't be stored, and "New design" and "Open file…" are unavailable.

**Why.** Every design is stored in the browser from the moment it is created ([SPEC-EDT-009](../specifications/editor/project-lifecycle.md) FR-11); an editor that could not save would lose work without warning. [KL-22](#kl-22--no-image-imports-in-safaris-private-windows) is the same cause for images. Which browsers refuse storage in private windows was not measured.

**What to do.** Use a regular window, or allow storage for the site.

**Planned.** Undecided; a design kept in memory for the session, with a standing warning, is the likely answer if private windows matter.

### KL-46 — Exports are limited to 64 megapixels

**What you experience.** An exported PNG or JPEG can be at most 16,384 px on a side and at most 64 megapixels in all (for example 8,192 × 8,192 px). A large design therefore cannot be exported at every scale: a 5,400 × 7,200 px poster exports at up to 1.31×, not at 2×. The export dialog says so before anything starts and names the largest scale that works. The command-line tool has the same limit.

**Why.** The exported picture is put together in memory before it is encoded, and it is held twice for a moment ([SPEC-EXP-001](../specifications/export/raster-export.md) FR-15, TR-5). The engine's memory in a browser tab cannot hold two pictures of 16,384 × 16,384 px.

**What to do.** Export at a smaller scale, or split a very large design into several.

**Planned.** Passing the picture to the encoder piece by piece ([TD-49](technical-debt.md)) lifts the 64-megapixel limit; considered with the export framework (M7.1). The limit per side is [KL-04](#kl-04--image-size-limit).

### KL-47 — An export interrupted by a graphics reset is not resumed

**What you experience.** If the browser resets the graphics device while an export is running (a driver update, the computer waking from sleep, another application exhausting graphics memory), the export stops with the message "The graphics device was reset during the export. Export again." No file is written. The canvas recovers by itself, as always.

**Why.** An export draws its picture in pieces on the graphics device; after a reset the pieces already drawn are still valid but the device's state is not, and starting over is simpler and safer than continuing ([SPEC-EXP-001](../specifications/export/raster-export.md) FR-24). Resets are rare.

**What to do.** Export again once the canvas shows the design.

**Planned.** Not scheduled.

### KL-48 — The estimated file size of an export is rough

**What you experience.** The export dialog shows the image's exact size in pixels and "about" a file size. The file size is a guess from the pixel count, the format and its settings; it does not look at the design. A design of flat colors gives a much smaller PNG than estimated, and a full-page photo a larger one. For a design of 500 flat rectangles on a 1,920 × 1,080 px page, the PNG at 1× was 9 KB against an estimate of about 1 MB.

**Why.** Knowing the size means encoding the image, which is the export itself ([SPEC-EXP-001](../specifications/export/raster-export.md) FR-18).

**What to do.** Export and look at the file; JPEG with a lower quality, or PNG with "Smallest file", gives smaller files.

**Planned.** An estimate from the design's content with the export framework (M7.1).

### KL-50 — View settings belong to the browser, not to the design

**What you experience.** The rulers, the layout grid and its spacing, the pixel grid, whether guides are shown or locked, the rulers' unit and the snapping options are remembered by this browser on this device for every design. They do not travel with a design: a file opened elsewhere, or by someone else, shows that browser's own settings. The guides themselves are part of the design and travel with it.

**Why.** They describe how you like to work rather than the design ([SPEC-EDT-011](../specifications/editor/rulers-guides-snapping.md) FR-1 – FR-3).

**What to do.** Set the grid again where you open the design; "Grid settings…" in the View menu or the command palette.

**Planned.** Not scheduled; saving a grid with a design may come with layout grids with columns.

### KL-51 — Guides are locked all together

**What you experience.** "Lock guides" locks every guide of the page at once; one guide cannot be locked while another stays movable.

**Why.** The lock is a view option, for the pointer only (SPEC-EDT-011 FR-27); guides carry no lock of their own.

**What to do.** Lock the guides while you work near them, or place a guide exactly in "Edit guides…", which works whether they are locked or not.

**Planned.** Not scheduled.

### KL-52 — The properties panel does not use the rulers' unit

**What you experience.** With the rulers in millimeters, inches, centimeters or points, the rulers, the guides dialog, the grid settings and a guide's readout use that unit, but the properties panel still shows positions and sizes in pixels.

**Why.** The unit is a view option of the rulers in v0.2 (SPEC-EDT-011 FR-9); the panel's fields are specified in pixels ([SPEC-EDT-006](../specifications/editor/properties-panel.md)).

**What to do.** Read the position on the rulers, or convert: 1 inch is 96 pixels, 1 point 4/3 of a pixel.

**Planned.** Not scheduled.

### KL-53 — A rotated artboard does not cut its content at its own edges

**What you experience.** Layers that reach past the edge of a rotated artboard stay visible between that edge and the upright box around the artboard, on the canvas and in exports. Artboards that are not rotated cut their content exactly.

**Why.** The renderer clips with upright rectangles only ([SPEC-RND-001](../specifications/rendering/compositor.md) section 5).

**What to do.** Keep artboards upright, or keep layers inside a rotated one.

**Planned.** T-0272 in the [backlog](backlog.md).

## Limitations for self-hosters and integrators

| Limitation | Detail |
| --- | --- |
| No server in v0.1 – v0.3 | The product is a static site; there is nothing to administer and nothing to back up centrally |
| The command-line tool renders through Vulkan only (from v0.1) | `chromavel render` uses `wgpu`'s Vulkan backend, which covers hardware GPUs and the Lavapipe software adapter on Linux and Windows. Metal and DirectX 12 are not built in, so macOS needs a Vulkan implementation such as MoltenVK; this was only run on Linux. Adding those backends is a build change, made when a macOS or Windows user of the tool appears |
| Server-side rendering needs a GPU or a software adapter (from v0.4) | Export jobs use the same GPU pipeline; without a GPU a software adapter is used, which is slow for large exports |
| AI features need a provider | A server without a GPU cannot run heavy models at useful speed; see [SPEC-AI-001](../specifications/ai/provider-abstraction.md) |
| No stable public API before 1.0 | The REST API, the Rust crates and the bridge protocol may change in any minor release |
| No embedding API | Embedding the editor in another site is not a supported use before the plugin and embedding work in Phase 12 |

## Things Chromavel intentionally will not do

Recorded to save discussion; reasons are in [vision.md](../product/vision.md) and [competitive-analysis.md](../product/competitive-analysis.md).

- Open or save the native formats of Canva, Figma, Affinity or other proprietary tools.
- Be pixel-compatible with Photoshop documents.
- Raw photo development, digital asset management, or print prepress.
- Bundle fonts, stock assets or models whose licenses do not allow redistribution.

## Lifted

| ID | Limitation | Lifted by |
| --- | --- | --- |
| KL-49 | `Escape` did not cancel a slider drag in the properties panel | M4.2 (T-0253): `Escape` and a cancelled pointer cancel a slider's drag and a run of its key steps ([SPEC-IMG-001](../specifications/image-processing/adjustment-pipeline.md) section 8) |
| KL-21 | Images still loading and images whose file was missing looked the same on the canvas: a plain gray box | M3.11 (T-0206): a missing image's placeholder carries an icon, on screen and in export ([SPEC-EDT-009](../specifications/editor/project-lifecycle.md) FR-74) |
| KL-27 | When the canvas could not draw, the editor showed an empty canvas without saying why | M3.11 (T-0176): the canvas shows what happened with "Reload", and the engine's notices are toasts ([SPEC-EDT-009](../specifications/editor/project-lifecycle.md) FR-71 – FR-73) |
| KL-29 | A text box placed with the text tool held the word "Text", in English, until it could be edited | M3.6 (T-0208): a placed text box starts empty and is edited at once ([SPEC-TYP-002](../specifications/typography/text-editing.md) FR-6) |
