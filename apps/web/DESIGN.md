# Chromavel visual design

The visual system of the application, recorded from the shipped interface (T-0190, 2026-12-17). Product context is in [PRODUCT.md](PRODUCT.md); the tokens themselves live in [`packages/ui/src/styles/tokens.css`](../../packages/ui/src/styles/tokens.css), and the behavior of the shell in [SPEC-EDT-010](../../docs/specifications/editor/application-shell.md). This file says how they are meant to be used.

## Direction

A design editor whose chrome is a quiet frame around the canvas, in the arrangement people already know from editors such as Canva: a coloured header, a category rail with a flyout panel, the work on a calm ground, and a slim bottom bar with the zoom. The arrangement is familiar on purpose; the identity is our own: plum-tinted neutrals, a deep plum header, one accent (chroma magenta), and the four-colour chroma ring mark. Nothing of Canva's branding, colors or iconography is used.

## Layout

| Region | Look |
| --- | --- |
| Header (menu bar, banner) | 48 px, `--color-chrome` (deep plum) in both themes, drawn with the dark theme's tokens (`data-scheme="dark"`). Mark and name, File · View · Help, a divider, the document title, panel toggles at the end. |
| Tool rail | 72 px, white surface, items with a 20 px icon above an 11 px caption. A pressed item puts its icon on the accent's tint (`--color-selected`) in the accent's color. Tools (M3.2) join the rail as the same kind of item. |
| Left panel | A flyout flush with the rail, 256–320 px depending on the width of the middle row. |
| Canvas host | `--color-surface-sunken`: the ground the engine's pasteboard takes its color from. The artboard sits on it. |
| Rulers (M3.13) | Two 24 px strips inside the canvas host, along its top and left edges, on `--color-surface` with a `--color-border` hairline toward the canvas; tick labels in `--font-size-xs` and `--color-text-muted`, the vertical ruler's reading upward; the selection's extent as a band of `--color-selected`. The 24 × 24 px corner is a quiet button with the unit's abbreviation. The canvas shrinks to make room and keeps its center. |
| Right panel | A card on the ground: inset 12 px, `--radius-l`, a 1 px border and `--shadow-raised`, 240–280 px. |
| Floating controls | Selection controls (from M3.3) float above the canvas as a toolbar card with `--shadow-floating`, never in the header. |
| Bottom bar (status bar) | 40 px, white, the engine status at the start, the zoom control at the end as a pill. |

Below 800 px of middle row the panels overlay the canvas (SPEC-EDT-010 FR-11) with `--shadow-floating`.

## Color

Restrained: tinted neutrals plus one accent with real jobs.

| Token | Light | Dark | Use |
| --- | --- | --- | --- |
| `--color-bg` | `#f3f1f5` | `#141217` | Page ground of full-page screens |
| `--color-surface` | `#ffffff` | `#1e1b22` | Rail, panels, bottom bar |
| `--color-surface-sunken` | `#e9e7ee` | `#0f0d11` | Canvas ground and pasteboard |
| `--color-chrome` | `#231b2c` | `#231b2c` | Header |
| `--color-accent` | `#b5179e` | `#f07ad8` | Primary actions, the pressed rail item, focus |
| `--color-selected` | `#f8e1f3` | `#43203d` | Tint behind pressed and selected items |
| `--color-mark-1` … `4` | `#e0369f` `#ffb020` `#1fb89a` `#4c6ef5` | same | The mark only |

Colors drawn by the engine on the design (SPEC-EDT-011), the same in both themes, since they lie on the work and not on the chrome:

| Aid | Color |
| --- | --- |
| Guide | `#00a3e0` |
| Hovered or dragged guide | the light theme's accent, `#b5179e` |
| Smart guides and spacing markers | `#ff5c00` |
| Layout grid | `#4c6ef5` at 20 % alpha, major lines at 45 % |
| Pixel grid | `#808080` at 25 % alpha |

The accent is never decorative. On the header a pressed toggle takes the quiet pressed fill, so that the magenta stays with the rail and primary actions. Contrast pairs are checked by `tokens.test.ts` (text 4.5:1, boundaries and focus 3:1) and by axe in the browser tests, in both themes, with increased contrast and under forced colors.

## Type

The system UI stack (`--font-family`), one family for everything, a tight fixed scale: 11 px rail captions (`--font-size-xs`), 12 px secondary text, 13 px body and controls, 16 px panel headings and the name, 22 px screen headings. Weights 400, 500 (title, captions) and 600 (headings, buttons, pressed captions). Headings take -0.01 to -0.015 em of tracking. Numbers in the zoom control use tabular figures.

## Shape, depth and motion

Radii: 4 px small, 8 px controls (`--radius-m`), 12 px cards (`--radius-l`), full for pills. Depth comes from soft offset shadows (`--shadow-raised` for cards, `--shadow-floating` for things over the canvas, `--shadow-overlay` for menus and dialogs), never glows. Motion is state only: 100–150 ms with `--motion-easing`, none under reduced motion.

## Components

The base components of `packages/ui` on React Aria Components. The rail item is `ToggleButton` with `icon` and `caption`; its caption starts its accessible name. Regions that are drawn dark in either theme pass `scheme="dark"` to `Region`. Empty states are a muted sentence under the panel heading, not boxes. Dialogs that edit a list (the guides dialog) put one row per item, a label, a `NumberField` with the unit as its suffix and an `IconButton` to remove it, with the add and remove-all buttons below the list and the closing button in `DialogActions`. The command palette is a `Modal` with `placement="top"`, in the upper third, holding a `SearchList`: the search field over at most ten rows, each the title over its group (or its reason, when disabled) in the muted text color, an "On" mark and the shortcut as `Kbd` at the trailing edge; the highlighted row takes `--color-selected`, an unavailable one `--color-text-disabled`.

## Mark, wordmark and the artboard

The wordmark is the name outlined from the bundled Inter at weight 600, 16 px, with -0.01 em tracking, in the header's text color (`BrandMark.tsx`); the outlines keep it the same on systems without the face. The engine draws the artboard on the ground with a one-pixel outline and a soft shadow 12 CSS pixels wide that fades outward (`RendererConfig::artboard_shadow`), in screen mode only.
