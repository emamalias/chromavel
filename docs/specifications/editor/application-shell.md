# SPEC-EDT-010 — Application Shell and Design System

| | |
| --- | --- |
| **Status** | Implemented |
| **Milestone** | [M1.5](../../roadmap/phase-01-foundation.md#m15--application-shell-and-design-system-base) |
| **Features** | PL-16; groundwork for ED-12, ED-13 |
| **Priority** | P1 (PL-16) |
| **Owner crates and packages** | `packages/ui` (tokens, themes, base components, icons); `apps/web/src/app` (bootstrap, routes, error boundaries), `apps/web/src/editor` (layout, canvas host), `apps/web/src/commands`, `apps/web/src/i18n`, `apps/web/src/stores`, `apps/web/src/styles` |
| **Last updated** | 2026-12-20 |

## 1. Feature overview

The frame of the application, with no editing features: the routes, the start screen, the editor layout with its six regions, the command registry that generates menus and handles shortcuts, the message catalog, themes, error boundaries, the engine recovery dialog and the unsupported-device screen. It also delivers the base of the design system in `packages/ui`: design tokens with light and dark themes, and the base components the MVP needs, wrapped around React Aria Components and shown in a gallery page in development builds. Everything is keyboard operable, accessible and localized from the start, so that every later editor milestone adds content to a frame that already meets [NFR-50 – NFR-56](../../product/non-functional-requirements.md#accessibility) and [NFR-94](../../product/non-functional-requirements.md#maintainability).

Out of scope, and where it is handled:

- Panel content (layers, properties): M3.7, M3.8. Panel resizing and remembered panel layout: M3.8, specified in [SPEC-EDT-006](properties-panel.md) FR-36 – FR-40 ([T-0105](../../tasks/backlog.md)), which also moves the open state of the panels (FR-9) into the remembered preferences.
- Drawing on the canvas, transferring it to the engine, and canvas input: M2.4 and M3.1 ([SPEC-EDT-001](viewport-navigation.md)).
- Stored projects, the project list and the new-design dialog with size presets: M3.11.
- Shortcut customization, context menus and the command palette: M3.10 (SPEC-EDT-008, planned), v0.3 for customization.
- Translations into other languages: PL-16 ships the mechanism; languages follow.
- Comfortable density, and the combobox, color field, tree and number-field scrubbing components: added by the milestones that first need them.

## 2. User stories

- **US-1:** As a keyboard-only user, I can reach every region of the editor and every menu command without a pointer, and always see where focus is.
- **US-2:** As a screen-reader user, I hear the name of each region and control, and I am told when the engine is ready or has stopped.
- **US-3:** As a user who prefers a dark interface, the application follows my system setting, and I can override it so that it stays dark or light.
- **US-4:** As a user with low vision, the application works with increased contrast, forced colors and 200% zoom on a 1024 × 768 screen.
- **US-5:** As a user, I can start a new design from the start screen and land in the editor.
- **US-6:** As a user whose browser cannot run Chromavel, I am told why and what to use instead, rather than seeing a broken page.
- **US-7:** As a user, when something fails, I see what happened, can copy the details for a bug report, and can recover with one action.
- **US-8:** As a contributor, I find every base component with its states in one gallery page, and I cannot merge a hard-coded user-visible string.
- **US-9:** As a translator (later), every string I need is in one catalog in ICU message syntax.

## 3. Functional requirements

### Routes and screens

| ID | Requirement |
| --- | --- |
| FR-1 | `/` must show the start screen: a heading with the product name, the empty state "No designs yet" with a short explanation, and a "New design" button. Since M3.11 the start screen is the home screen of [SPEC-EDT-009](project-lifecycle.md) (FR-55 – FR-62), which lists the stored designs and keeps this empty state when there are none. |
| FR-2 | "New design" must navigate to `/edit/<id>`, where `<id>` is a new random identifier (`crypto.randomUUID()`). Nothing is stored; the editor shows the title "Untitled design". Replaced in M3.11 by [SPEC-EDT-009](project-lifecycle.md) FR-63 – FR-68: "New design" opens the new-design dialog, which stores a project and opens it. |
| FR-3 | `/edit/:projectId` must show the editor shell for any `projectId`. Replaced in M3.11 by [SPEC-EDT-009](project-lifecycle.md) FR-20 – FR-23: the route opens the stored project of that ID, or shows "Design not found" or "This design can't be opened". |
| FR-4 | Any other path must show a not-found screen with a link to the start screen. `/edit/` without an identifier is not found. A trailing slash is ignored. |
| FR-5 | In development and test-hooks builds only, `/dev/components` must show the component gallery, `/dev/engine` the engine development panel of [SPEC-ENG-003](../engine/engine-bridge.md#8-ui-requirements) and `/dev/recovery` a deliberate render error, so that browser tests reach the recovery screen. In production builds these paths are not found, and their code is not in the build. |
| FR-6 | On every navigation, the document title must name the screen (for example "Untitled design – Chromavel") and focus must move to the new screen's main heading. |

### Editor layout

| ID | Requirement |
| --- | --- |
| FR-7 | The editor must have six regions, each a landmark with a localized accessible name: menu bar (banner), tool rail, left panel "Layers" and right panel "Properties" (complementary), canvas host (main) and status bar (content information). |
| FR-8 | The menu bar must contain the Chromavel mark and name, the menus generated from the command registry (FR-15), the document title as the page's level-1 heading, and at its end the toggle button for the right panel. The toggle for the left panel is an item of the tool rail: its icon above the caption "Layers", named "Layers panel". |
| FR-9 | The left and right panels must be collapsible through the commands "Layers panel" and "Properties panel"; both start open. A collapsed panel is removed from the layout and from the accessibility tree. |
| FR-10 | Each panel must show a localized empty state until its milestone gives it content. The tool rail holds only the Layers item until M3.2 adds the tools. |
| FR-11 | When the editor's middle row is narrower than 800 CSS px, open panels must overlay the canvas from their edge instead of narrowing it, each at most half of the row's width. They are not modal and do not trap focus. |
| FR-12 | F6 must move focus to the next region and Shift+F6 to the previous, in the order menu bar, tool rail, left panel, canvas host, right panel, status bar, wrapping around and skipping collapsed panels. Focus returns to where it last was in that region; otherwise it lands on the region's first focusable element, or on the region itself when it has none. Toasts are not in the cycle ([KL-19](../../tasks/known-limitations.md)). On the start and not-found screens, F6 cycles that screen's landmarks the same way. |
| FR-13 | The canvas host must be a single focusable element with the accessible name "Canvas", containing a `<canvas>` element (hidden from assistive technology) and a polite live region. It draws nothing in M1.5. While the engine is starting, it shows a loading state. |
| FR-14 | The status bar must show the engine status in a polite status region: "Starting the engine…", then "Engine {version} ready", or "The engine was shut down." |

### Commands and menus

| ID | Requirement |
| --- | --- |
| FR-15 | Every user-invocable action must be a command in one registry (section 7). The menu bar, the panel toggle buttons and the shortcut handler are generated from the registry; no menu item or shortcut exists outside it. |
| FR-16 | M1.5 registers only these commands: new design; Layers panel and Properties panel (toggles, editor only); theme: system, light, dark; next region and previous region; About Chromavel. |
| FR-17 | The menus are File (New design), View (Layers panel, Properties panel, Theme submenu with System, Light and Dark as a single-selection group, Next region, Previous region) and Help (About Chromavel). Commands scoped to the editor do not appear on other screens. A menu item shows its command's shortcut. |
| FR-18 | A disabled command must appear disabled in menus and must not run from its shortcut. |
| FR-19 | Shortcuts must apply when focus is anywhere in the application except inside a modal dialog or an open menu, popover or select list, which keep their own keyboard behavior. In M1.5 only F6 and Shift+F6 have default shortcuts. |
| FR-20 | "About Chromavel" must open a dialog with the product name, the license, and the engine's version, build, protocol and graphics backend from `GetEngineInfo`, or "Starting the engine…" or "Not available" when the engine is not ready. |

### Theme

| ID | Requirement |
| --- | --- |
| FR-21 | With the theme "System" (the default), the interface must follow `prefers-color-scheme` and update when it changes. |
| FR-22 | "Light" and "Dark" must override the system preference, persist across reloads, and apply before the first paint so that the page never shows the other theme first. "System" removes the override. A change in one tab applies to the application's other open tabs. |
| FR-23 | The interface must honor `prefers-contrast: more` (stronger borders and text), `forced-colors: active` (system colors, focus still visible) and `prefers-reduced-motion: reduce` (no transitions or animations). |

### Localization

| ID | Requirement |
| --- | --- |
| FR-24 | Every user-visible string, including accessible names, descriptions, titles and the document title, must come from the message catalog in ICU message syntax. Engine errors are formatted from their code and parameters (`error.<code>`). |
| FR-25 | The locale must be negotiated from `navigator.languages` against the available catalogs, falling back to English. The negotiated locale sets `lang` and `dir` on the document, the locale of React Aria Components, `Intl` formatting and the engine's `SessionConfig.locale`. |
| FR-26 | A message missing from a non-English catalog must fall back to English. |

### Errors and unsupported devices

| ID | Requirement |
| --- | --- |
| FR-27 | A render error outside the regions must replace the screen with a recovery screen: an explanation, a "Reload" button and the error details, copyable with "Copy details". |
| FR-28 | A render error inside a region must replace only that region with a localized message and a "Try again" button that renders the region again; the other regions keep working. |
| FR-29 | When the engine client's status becomes `failed`, a modal alert dialog "The engine stopped" must open over any screen, closing other dialogs, with the localized error message, a "Details" disclosure holding the error code and debug text, "Copy details" and "Reload". It cannot be dismissed with Escape or by clicking outside. |
| FR-30 | Before starting the engine, the application must check for `Worker`, `WebAssembly`, `OffscreenCanvas` with `HTMLCanvasElement.transferControlToOffscreen`, and a graphics API: `navigator.gpu`, or a WebGL2 context obtained from a throw-away canvas. If any is missing, it must show the unsupported-device screen, listing what is missing and naming the supported browsers, and must not start the engine. Later, the engine error `gpu.unavailable` shows the same screen (M2.4). |
| FR-31 | "Copy details" must write the details to the clipboard and confirm with a toast "Details copied"; if the clipboard is unavailable, the toast says so and the details stay selectable as text. |

### Design system

| ID | Requirement |
| --- | --- |
| FR-32 | `packages/ui` must provide these base components, each wrapping React Aria Components: button (with an icon-only variant that requires a label and shows it as a tooltip), toggle button, menu (with submenus, sections, selection and shortcut display), tooltip, dialog (modal and alert), popover, tabs, slider, number field, select and toast (a region and a queue). The number field is the exception since SPEC-EDT-006: React Aria's number field refuses the characters of an expression ([SPEC-EDT-006](properties-panel.md) FR-20), so it is a spin button of its own on React Aria's locale, with the stepper buttons named from the catalog. |
| FR-33 | Components must take every visible text and accessible name from their caller; `packages/ui` contains no user-visible strings. Strings that React Aria Components supply internally follow the negotiated locale. |
| FR-34 | Design tokens must be CSS custom properties for semantic color, spacing, radius, typography, elevation, motion, focus ring and target size, in light and dark themes and with increased-contrast adjustments. Components use tokens only, never raw values. |
| FR-35 | `/dev/components` must show every component in each of its static states (default, disabled, selected, invalid where applicable) in the current theme, so that hovering, pressing and focusing them shows their interactive states, with a theme switch. |

## 4. Technical requirements

| ID | Requirement |
| --- | --- |
| TR-1 | The JavaScript and CSS of the editor route, Brotli-compressed, stay within [NFR-11](../../product/non-functional-requirements.md#loading-and-size) (350 kB), checked by `just size-check` on every pull request. Development routes are separate chunks absent from production builds. |
| TR-2 | No layout shift after first paint: the cumulative layout shift of loading `/` and `/edit/<id>` until the engine is ready is 0 in Chromium. Text uses the system font stack (no web fonts); the status text and loading states reserve their space. |
| TR-3 | Chrome meets WCAG 2.2 level AA ([NFR-50](../../product/non-functional-requirements.md#accessibility)): axe-core reports no violations on every screen and dialog state in both themes; text contrast is at least 4.5:1, and focus indicators and control boundaries at least 3:1. |
| TR-4 | Every pointer target is at least 24 × 24 CSS px ([NFR-54](../../product/non-functional-requirements.md#accessibility)). |
| TR-5 | Focus is always visible (`:focus-visible` ring from tokens, also in forced-colors mode) and never lost: when the focused element is removed, focus moves to the canvas host in the editor, or to the main heading elsewhere. No keyboard trap outside modal dialogs ([NFR-51](../../product/non-functional-requirements.md#accessibility)). |
| TR-6 | The layout works at 1024 × 768 and at 200% zoom of that size (512 × 384 CSS px), with no horizontal page scroll and every region reachable ([NFR-53](../../product/non-functional-requirements.md#accessibility)). |
| TR-7 | Styles use CSS Modules inside cascade layers declared once, in order: `reset`, `tokens`, `components`, `features`, `overrides`. Layout uses logical properties only, so that right-to-left languages need no second stylesheet. |
| TR-8 | No inline script or style attribute that a strict content security policy would block ([security.md](../../architecture/security.md)): the theme is applied before first paint by a small external classic script in `index.html`. |
| TR-9 | A lint rule rejects JSX text and string literals in the attributes `aria-label`, `aria-description`, `title`, `placeholder`, `alt` and `label` outside tests ([NFR-94](../../product/non-functional-requirements.md#maintainability)); `just lint` fails on a violation. |
| TR-10 | Catalog messages are parsed once per locale and cached; formatting a message does not reparse it. |
| TR-11 | Components never write engine view-model stores; the engine status store is written only by the code that subscribes to `EngineClient` ([frontend-architecture.md, "State"](../../architecture/frontend-architecture.md#state)). |
| TR-12 | Icons are individual imports from one openly licensed set, so that unused icons are not bundled. |

## 5. Architecture considerations

The layout, state rules, command registry, design system, accessibility and error handling follow [frontend-architecture.md](../../architecture/frontend-architecture.md); the stack is [ADR-011](../../architecture/technical-decisions.md#adr-011-frontend-stack). This specification adds detail and makes these choices:

- **Package boundaries.** `packages/ui` holds tokens, theme CSS, base components and icon re-exports, and depends on React, React Aria Components and the icon set only. `apps/web` holds routes, screens, the editor layout, the command registry, the catalog and stores. `packages/ui` does not import from `apps/web` or `packages/engine-client`.
- **Routing.** TanStack Router with a code-defined route tree (no file-based route generation, so no extra build plugin). Development routes are added to the tree only when `import.meta.env.DEV` or the `test-hooks` mode is set, and are lazily imported so that production builds omit them.
- **Command registry.** The `CommandSpec` sketched in frontend-architecture.md, extended with what menus need (section 7). Menus are declared as ordered lists of command IDs, so the registry stays the only place a command is defined. The shortcut handler is one `keydown` listener on the document that matches the registry's shortcuts.
- **Menu bar pattern.** React Aria Components has no menu bar component. The menu bar is a React Aria `Toolbar` (arrow keys move between its buttons) whose buttons open React Aria `Menu`s, rather than an ARIA `menubar` (open question 3).
- **Message catalog.** Catalogs are TypeScript modules in `apps/web/src/i18n/` mapping dotted keys to ICU messages; English is the source and its keys type the message IDs. Messages are compiled with `intl-messageformat`; the pseudo-locale transforms messages parsed with `@formatjs/icu-messageformat-parser`. Each catalog has a translator `t(id, params)` that formats in the active locale, which is chosen once at start-up (changing the language reloads the page), so no React provider is needed. This replaces the placeholder-only catalog of [TD-23](../../tasks/technical-debt.md). Development routes keep their strings in a catalog module of their own, loaded with them, so that production catalogs do not carry them.
- **Pseudo-locale for verification.** Tests (component and end-to-end) can select a pseudo-locale derived from English at run time (accented letters, wrapped in brackets, placeholders untouched). Text in the running application that is not transformed is hard-coded; T-17 uses this to verify NFR-94. The pseudo-locale is available in development and test-hooks builds only.
- **Theme persistence.** The architecture keeps persistent preferences in IndexedDB, which is asynchronous and cannot be read before first paint. The theme override alone is kept in `localStorage` (key `chromavel.theme`, values `light` or `dark`), read synchronously by the pre-paint script; frontend-architecture.md records this exception in the same change (open question 2).
- **Unsupported-device check.** Runs on the main thread before `startEngine`. `navigator.gpu` being present does not prove an adapter exists (M1.4 [spike report](../../architecture/technical-decisions.md#spike-report-m14-2026-12-15), finding 5); an adapter is the engine's to request, and its failure is `gpu.unavailable` once the renderer exists (M2.4).
- **Engine state in the UI.** A small store mirrors the client's status, failure and `GetEngineInfo` result, written by one subscription made at bootstrap. The recovery dialog, status bar, About dialog and canvas host's loading state read it.
- **Existing tests.** T-11 and T-12 of [SPEC-ENG-003](../engine/engine-bridge.md) move to the shell: the engine version is read from the status region and the About dialog, and the panic report is the recovery alert dialog. SPEC-ENG-003's change log records this when step 8 changes them.

No ADR is needed: nothing here changes a crate boundary, the document model, the op set, the file format, the bridge protocol, the rendering approach or a technology choice. The new libraries implement choices ADR-011 already made, except the catalog formatter and the icon set, which frontend-architecture.md leaves open ("ICU message syntax", "one openly licensed icon set").

## 6. Data structures

No document-model types. UI state only:

```ts
// apps/web/src/stores (illustrative)
type ThemeChoice = "system" | "light" | "dark";        // persisted override: "light" | "dark"
type UiState = {
  theme: ThemeChoice;
  panels: { left: boolean; right: boolean };          // open; not persisted in M1.5
};
type EngineState = {
  status: "starting" | "ready" | "failed" | "disposed";
  info: EngineInfo | null;                             // from GetEngineInfo
  failure: EngineError | null;
};
```

```ts
// apps/web/src/i18n (illustrative)
const en = {
  "start.empty.title": "No designs yet",
  "editor.region.canvas": "Canvas",
  "status.engine.ready": "Engine {version} ready",
  // …
} as const;
type MessageId = keyof typeof en;
type Catalog = Partial<Record<MessageId, string>>;     // other locales; missing keys fall back
```

*File-format impact:* none. The theme override in `localStorage` is a UI preference, not project data.

## 7. API or engine interfaces

No engine command, query or event is added. The shell uses `GetEngineInfo` and the client status of [SPEC-ENG-003](../engine/engine-bridge.md).

| Interface | Kind | Description |
| --- | --- | --- |
| `CommandSpec` | Type (`apps/web/src/commands`) | `{ id; titleKey; scope: "app" \| "editor"; defaultShortcut?: Shortcut[]; isEnabled(ctx); isChecked?(ctx); run(ctx) }`. `isChecked` marks toggles and the selected theme in menus. |
| `Shortcut` | Type | `{ key: string; mod?: boolean; shift?: boolean; alt?: boolean }`, where `key` is a `KeyboardEvent.key` value and `mod` is Cmd on macOS and Ctrl elsewhere; formatted per platform for display. |
| `MenuSpec` | Type | `{ id; titleKey; selection?: "single" \| "multiple"; items: (CommandId \| { submenu: MenuSpec } \| "separator")[] }`. A run of checkable commands between separators is shown as one choice (`single`, as in the Theme submenu) or as independent toggles (`multiple`, the default). `CommandId` is a dotted string such as `file.newDesign`. |
| `registerCommand`, `getCommands`, `runCommand` | Functions | The registry. Registering an existing ID throws in development. |
| `createTranslator(catalog)`, `t(id, params)` | Functions (`apps/web/src/i18n`) | A catalog's translator; `t` formats a message in the active locale. |
| `applyLocale(options)` | Function | Negotiates the locale (or takes the pseudo-locale), makes it active and sets `lang` and `dir`. |
| `negotiateLocale(requested, available)` | Function | Returns the best available locale, falling back to `en`. |
| `checkSupport()` | Function (`apps/web/src/app`) | Returns the list of missing capabilities (FR-30). |
| `@chromavel/ui` exports | Components | `Button`, `IconButton`, `ToggleButton`, `Menu`, `MenuItem`, `MenuSection`, `MenuSeparator`, `SubmenuTrigger`, `MenuTrigger`, `Tooltip`, `TooltipTrigger`, `Dialog`, `DialogTrigger`, `DialogActions`, `Modal`, `AlertDialog` (its primary action has initial focus), `Popover`, `Tabs`, `Slider`, `NumberField`, `Select`, `ToastRegion`, `toastQueue`, `Toolbar`, `Region`; `tokens.css`; icon re-exports. |

| Command ID | Scope | Shortcut | Run |
| --- | --- | --- | --- |
| `file.newDesign` | app | — | Navigate to `/edit/<new id>` |
| `view.toggleLayersPanel` | editor | — | Toggle the left panel |
| `view.togglePropertiesPanel` | editor | — | Toggle the right panel |
| `view.theme.system`, `view.theme.light`, `view.theme.dark` | app | — | Set the theme (FR-21, FR-22) |
| `view.nextRegion`, `view.previousRegion` | app | F6, Shift+F6 | Move focus between regions (FR-12) |
| `help.about` | app | — | Open the About dialog |

*Error codes introduced:* none. The shell formats existing codes (`bridge.*`, `engine.panic`) from the catalog.

## 8. UI requirements

**Start screen (`/`).** A header landmark with the product name as level-1 heading and the menu bar (File, View, Help, with app-scoped commands only); a main landmark with the empty state ("No designs yet", one explanatory sentence, the "New design" button); a footer landmark with the engine status (FR-14).

**Editor (`/edit/:projectId`).** The layout in [frontend-architecture.md](../../architecture/frontend-architecture.md#editor-screen-layout), in the visual design of [apps/web/DESIGN.md](../../../apps/web/DESIGN.md). The menu bar is the plum header: the mark and name, the menus, a divider, the document title (level-1 heading, "Untitled design"), and the Properties panel toggle at the end (an icon button with a tooltip, pressed while the panel is open). The tool rail is a 72 px column at the start edge whose items show an icon above a caption; the Layers item opens and closes the left panel, which is a flyout beside the rail. The right panel is a card on the canvas ground. Panels have a heading with the panel name and the empty state ("Layers will appear here." and "Properties will appear here."). The canvas host fills the remaining space; while the engine starts it shows "Starting the engine…" visually, without announcing it (the status bar announces). The status bar is a slim bottom bar with the zoom control at its end. Controls for a selection (M3.3 onward) appear in a floating contextual toolbar above the canvas, not in the header.

**Not-found screen.** Level-1 heading "Page not found", one sentence, a link "Go to the start screen".

**Unsupported-device screen.** Level-1 heading "This browser can't run Chromavel", the list of missing capabilities in plain language (for example "Graphics acceleration (WebGPU or WebGL 2) is turned off or not available."), and which browsers are supported (current Chrome, Edge, Firefox and Safari on a desktop or laptop).

**Recovery screen and dialog.** See FR-27 and FR-29. "Reload" is the primary action and has initial focus.

**About dialog.** Modal, titled "About Chromavel", with a "Close" button; Escape closes it; focus returns to the menu trigger.

**Gallery (`/dev/components`).** One section per component with a heading; a theme switch at the top; not linked from production screens.

**Keyboard.** Tab order follows the visual order within each region. F6 and Shift+F6 move between regions (FR-12). In the menu bar, Left and Right arrows move between menu buttons, Enter, Space or Down opens a menu; menus follow React Aria's keyboard behavior (arrows, Home, End, type-ahead, Escape closes and returns focus). Dialogs trap focus, restore it on close, and close with Escape unless they are the recovery dialog. Tooltips appear on keyboard focus as well as hover, and close with Escape.

**Announcements.** The engine status region is polite. The recovery dialog is an alert dialog, announced on open. Toasts are announced politely by the toast region. The canvas host's live region is present and empty in M1.5.

**Motion.** Transitions of at most 150 ms on overlays and toasts; none under reduced motion.

**Localization.** All strings in the catalog (FR-24). The title, menus, regions, empty states, errors and the gallery's own labels are messages. Numbers in the About dialog use `Intl.NumberFormat` where they are numbers.

## 9. Edge cases

| Case | Expected behavior |
| --- | --- |
| `localStorage` unavailable or throws (privacy settings) | Theme follows the system; an override applies for the session only; no error shown |
| Stored theme value invalid | Ignored and removed; theme is "System" |
| System color scheme changes while running | Applied immediately when the theme is "System"; ignored otherwise |
| Theme changed in another tab | Applied through the `storage` event |
| Window resized across 800 px of middle row | Panels switch between docked and overlay without losing their open state or focus |
| Both panels open at 200% zoom | Each overlays at most half the row; the canvas host stays reachable with F6 |
| Panel collapsed while focus is inside it | Focus moves to the canvas host (TR-5) |
| F6 while a menu, popover or select list is open | Ignored; the overlay keeps its keyboard behavior |
| F6 while a modal dialog is open | Ignored; focus stays in the dialog |
| The browser reserves F6 (focus in the address bar) | Not the application's to handle; the View menu reaches the same commands; F6 behavior in each browser is verified by T-10 |
| `/edit/<anything>` | The stored project of that ID, or "Design not found" (SPEC-EDT-009 FR-20 – FR-22, since M3.11) |
| Reload on `/edit/<id>` | The same empty editor; nothing was stored |
| Static hosting without fallback to `index.html` | Deep links return the host's 404. The deployed site must rewrite unknown paths to `index.html`; `vite preview` and the development server already do |
| Engine still starting when About opens | The dialog shows "Starting the engine…" and updates when ready |
| Engine fails while a dialog or menu is open | That overlay closes and the recovery dialog opens |
| Engine fails while the unsupported-device screen is shown | Impossible: the engine is not started |
| Engine fails during start-up (`bridge.load_failed`, `bridge.protocol_mismatch`, timeout) | The recovery dialog with that error's message |
| Clipboard write rejected or unavailable | Toast "Couldn't copy the details. Select the text to copy it."; details remain selectable |
| Render error in a region's error fallback | The app-level boundary catches it (FR-27) |
| "Try again" in a region that fails again | The region shows its error message again; no loop |
| WebGL2 probe context | Released immediately with `WEBGL_lose_context` so that it does not count against the browser's context limit |
| `navigator.gpu` present but no adapter, and no WebGL2 | Passes the check (FR-30); the engine reports `gpu.unavailable` once it renders (M2.4) |
| Locale with no catalog (for example `de-CH`) | English; `lang="en"` |
| Right-to-left locale (none shipped yet) | `dir="rtl"`; logical properties mirror the layout |
| JavaScript disabled | A blank page: a `noscript` message cannot come from the catalog; not handled in v0.1 |
| Forced-colors mode | System colors; focus ring and pressed toggles remain distinguishable |
| Viewport narrower than 512 CSS px | Not supported ([KL-15](../../tasks/known-limitations.md)); the page may scroll but must not lose content |

## 10. Testing scenarios

Component tests run in Vitest with jsdom and Testing Library; axe-core runs on their rendered output with the `color-contrast` rule off (jsdom does not lay out), which the browser tests cover. Browser tests run in Playwright on the production build in Chromium, Firefox and WebKit unless stated.

| ID | Level | Scenario | Covers |
| --- | --- | --- | --- |
| T-1 | Unit | Catalog: every English message parses as ICU; every other catalog's keys exist in English and parse; plural and select format; parameters substitute; missing key falls back to English; messages are compiled once (TR-10) | FR-24, FR-26, TR-10 |
| T-2 | Unit | `negotiateLocale`: exact, language-only and no match; `lang` and `dir` set | FR-25 |
| T-3 | Unit | Lint rule: fixtures with JSX text and with each listed attribute fail; message calls and tests pass | TR-9 |
| T-4 | Unit | Theme: the pre-paint script and the store agree on the stored value; invalid and throwing storage handled; `storage` event applied | FR-21, FR-22, edge cases |
| T-5 | Component | Each base component: keyboard behavior (activation, arrow navigation, Escape, Home and End, type-ahead where applicable, focus return), disabled state, accessible name required, and no axe violations | FR-32, FR-33, TR-3 |
| T-6 | Unit | Command registry: duplicate ID throws; menus are generated from the registry; scoped commands hidden on other screens; disabled command does not run from its shortcut; shortcuts ignored inside open overlays and modal dialogs | FR-15 – FR-19 |
| T-7 | Component | Error boundaries: a throwing region shows "Try again" and recovers; the other regions stay; a throwing screen shows the recovery screen; "Copy details" success and failure toasts | FR-27, FR-28, FR-31 |
| T-8 | Unit | `checkSupport` with each capability removed, and with neither WebGPU nor WebGL2 | FR-30 |
| T-9 | Browser | Routes: `/` start screen; "New design" opens `/edit/<uuid>` titled "Untitled design"; unknown path and `/edit/` show not found; titles and focus on navigation; development routes absent from the production build | FR-1 – FR-6 |
| T-10 | Browser | Keyboard journey without pointer events: F6 and Shift+F6 cycle the regions in order and skip collapsed panels; every menu command reachable and run from the keyboard; panels toggled; About opened and closed with focus restored; focus visible on every stop | FR-7 – FR-20, TR-5, NFR-51 |
| T-11 | Browser | axe-core with no violations on the start, editor (panels open and collapsed), not-found, unsupported-device and recovery screens, About and recovery dialogs, open menus, and the gallery, in light and dark themes | TR-3 |
| T-12 | Browser | Theme: follows emulated `prefers-color-scheme`; override persists across reload with no frame in the other theme (the `data-theme` attribute is set before first paint); `forced-colors` and `prefers-contrast: more` emulated without axe violations; reduced motion removes transitions | FR-21 – FR-23 |
| T-13 | Browser | Layout at 1024 × 768 and at 512 × 384 CSS px with device-scale factor 2: no horizontal scroll, every region reachable, panels overlay in the narrow case | FR-11, TR-6 |
| T-14 | Browser (Chromium) | Cumulative layout shift is 0 loading `/` and `/edit/<id>` until the engine is ready | TR-2 |
| T-15 | Browser (Chromium) | Visual snapshots of the gallery and the editor in light and dark themes | FR-34, FR-35 |
| T-16 | Browser | Unsupported device: with `OffscreenCanvas` removed by an init script, the screen lists it and no worker starts | FR-30, US-6 |
| T-17 | Browser | Pseudo-locale: every text node and accessible name on each screen and dialog of T-11 is transformed, except parameter values | FR-24, NFR-94 |
| T-18 | Browser | SPEC-ENG-003 T-11, adapted: the status region shows "Engine {version} ready" and the About dialog the build, protocol and backend; time to `ready` still recorded | FR-14, FR-20 |
| T-19 | Browser | SPEC-ENG-003 T-12, adapted (test-hooks build): `DebugPanic` opens the recovery alert dialog with the panic message in Details; Escape does not close it; the next request rejects with `bridge.session_poisoned` | FR-29 |
| T-20 | Performance | `just size-check`: editor route JavaScript and CSS within NFR-11 | TR-1 |

## 11. Acceptance criteria

The first five are the milestone's criteria.

- [x] All shell regions are reachable and operable by keyboard with visible focus (T-10). Verified 2026-12-15: T-10 passes in Chromium, Firefox and WebKit.
- [x] Automated accessibility checks report no violations (T-5, T-11, T-12). Verified 2026-12-15: T-5 in jsdom; T-11 and T-12 in Chromium and WebKit on every screen and dialog in both themes, and in Firefox except the editor and the recovery dialog, where axe crashes the browser ([TD-28](../../tasks/technical-debt.md)). Two rules are off with reasons in `apps/web/e2e/shell.ts` and `theme.spec.ts`: `label-content-name-mismatch` (menu shortcuts), and `color-contrast` under forced colors only.
- [x] The theme follows the system preference and can be overridden, without a flash of the other theme on reload (T-12). Verified 2026-12-15: T-12 in Chromium, Firefox and WebKit; the override is in place in the first animation frame after reload.
- [x] No user-visible string is hard-coded outside the catalog: the lint rule passes and the pseudo-locale check finds nothing untransformed (T-3, T-17). Verified 2026-12-15: `just lint` passes; T-17 passes in Chromium, Firefox and WebKit.
- [x] The layout remains usable at 1024 × 768 and at 200% zoom (T-13). Verified 2026-12-15: T-13 in Chromium, Firefox and WebKit.
- [x] "New design" on the start screen opens the editor; unknown paths show the not-found screen (T-9). Verified 2026-12-15: T-9 in Chromium, Firefox and WebKit.
- [x] Every base component of FR-32 is in the gallery with its states, in both themes (T-15, by inspection of the development build). Verified 2026-12-15 by inspecting screenshots of `/dev/components` in light and dark (Chromium); the inspection found the submenu opening over its menu, fixed in step 10. CI compares T-15 once its baselines are committed (T-0106).
- [x] A deliberate engine panic opens the recovery dialog, and a browser without `OffscreenCanvas` gets the unsupported-device screen (T-16, T-19). This also verifies SPEC-ENG-003's criterion "A deliberate engine panic leads to the recovery screen, not a frozen UI". Verified 2026-12-15: T-16 and T-19 in Chromium, Firefox and WebKit.
- [x] The editor route is within NFR-11 and loads with no layout shift (T-14, T-20). Verified 2026-12-15: `just size-check` 166.0 kB of 350 kB (Brotli); T-14 records no layout shift in Chromium on `/` and `/edit/<id>`.

## 12. Dependencies

| Kind | Item |
| --- | --- |
| Requires (milestones or specifications) | M1.1 (Done); the engine client of M1.3 (Done, [SPEC-ENG-003](../engine/engine-bridge.md)). The `/dev/render-spike` route of M1.4 (pull request #12) moves into the router in step 5, after that pull request merges |
| Requires (decisions or open questions) | [ADR-011](../../architecture/technical-decisions.md#adr-011-frontend-stack); open questions below |
| Third-party libraries (runtime) | `react-aria-components` 1.23.0, accessible primitives, Apache-2.0; `@tanstack/react-router` 1.171.0, routing, MIT; `zustand` 5.1.0, UI and view-model stores, MIT; `intl-messageformat` 12.2.1, ICU formatting, BSD-3-Clause; `@formatjs/icu-messageformat-parser` 3.5.23, ICU parsing for the pseudo-locale (already a dependency of `intl-messageformat`), MIT; `lucide-react` 1.92.0, icons, ISC. None is used in WebAssembly |
| Third-party libraries (development) | `axe-core` and `@axe-core/playwright` 4.14.1, accessibility checks, MPL-2.0 (used unmodified, allowed by the license policy); `@testing-library/react` 16.3.3, `@testing-library/dom` (its peer) and `@testing-library/user-event` 14.6.15, component tests, MIT; `jsdom` 31.3.0, Vitest environment, MIT. Each passes `just deny` in the step that adds it |
| Enables | M3.1 – M3.13 (editor features fill the regions and register commands); M3.10 (shortcuts, context menus, command palette build on the registry); M3.11 (start screen gets the project list); translations of PL-16 |

## 13. Implementation checklist

Each step is one pull request that leaves `just check` green; steps 5 – 9 also run `just test-e2e`.

- [x] 1. (T-0098) The message catalog mechanism with ICU formatting, locale negotiation, English fallback and the pseudo-locale; existing messages migrated; the lint rule against hard-coded strings; TD-23 closed (T-1 – T-3).
- [x] 2. (T-0031) Design tokens and themes in `packages/ui`: cascade layers, light and dark, increased contrast, forced colors, reduced motion; theme store and the pre-paint script with `localStorage`; frontend-architecture.md's preferences row updated (T-4).
- [x] 3. (T-0099) Component-test setup (jsdom, Testing Library, axe in Vitest); base components, part 1: button, icon button, toggle button, tooltip, menu, dialog and alert dialog, popover (T-5 for these).
- [x] 4. (T-0100) Base components, part 2: tabs, slider, number field, select, toast region and queue (T-5 for these).
- [x] 5. (T-0101) Router and screens: TanStack Router, `/`, `/edit/:projectId`, not found, titles and focus on navigation, development routes including `/dev/components` (the gallery) and `/dev/render-spike` (T-9).
- [x] 6. (T-0102) Command registry, menu bar generation and the shortcut handler; theme and About commands; the About dialog; the engine state store (T-6).
- [x] 7. (T-0032) Editor layout: regions and landmarks, region cycling, panel toggles and empty states, the narrow overlay layout, the canvas host and the status bar (T-10, T-13).
- [x] 8. (T-0103) Errors: the app and region error boundaries, the recovery screen and dialog, "Copy details", the unsupported-device check and screen; SPEC-ENG-003 T-11 and T-12 adapted and its change log updated (T-7, T-8, T-16, T-18, T-19).
- [x] 9. (T-0033) Browser checks across screens: axe in both themes, theme emulation, layout shift, visual snapshots, pseudo-locale (T-11, T-12, T-14, T-15, T-17, T-20).
- [x] 10. (T-0104) Verify the acceptance criteria against the running build; update this specification's status, the milestone, the feature inventory (PL-16), and the debt and limitation registers.

## Open questions

Questions 1 – 7 had proposals, all accepted when the maintainer approved the specification on 2026-12-15. Question 8 arose during implementation and was resolved in step 7.

| # | Question | Needed by | Resolution |
| --- | --- | --- | --- |
| 1 | Visual snapshots depend on the fonts and rendering of the machine that takes them; the maintainer's Linux machine and the CI runner differ. Where are baselines produced? | Step 9 | Accepted (2026-12-15): snapshots are compared only in CI (Chromium on the CI image); baselines are produced by a manually triggered CI job and committed; local runs skip them unless `CHROMAVEL_E2E_SNAPSHOTS=1` |
| 2 | Keep the theme override in `localStorage`, an exception to "persistent preferences in IndexedDB", so that it applies before first paint? | Step 2 | Accepted (2026-12-15): yes, theme only; recorded in frontend-architecture.md in step 2. Every other preference stays in IndexedDB |
| 3 | Menu bar as a toolbar of menu buttons (React Aria has no menu bar) rather than an ARIA `menubar`. Acceptable? | Step 6 | Accepted (2026-12-15): yes. Both are keyboard operable; the toolbar pattern is what React Aria supports and tests. Revisit if screen-reader testing finds it confusing |
| 4 | No default shortcuts for new design, panel toggles and theme in M1.5, because the obvious ones (Ctrl+N, Ctrl+Shift+…) are reserved by browsers ([KL-08](../../tasks/known-limitations.md)) | Step 6 | Accepted (2026-12-15): only F6 and Shift+F6 now; SPEC-EDT-008 (M3.10) assigns the rest with the full shortcut map |
| 5 | Visual direction of the tokens: palette and accent color | Step 2 | Accepted (2026-12-15): neutral grays with one blue accent, chosen to meet the contrast targets in both themes; revisited with the product name and branding ([OQ-22](../../architecture/open-questions.md#oq-22-product-name-clearance)) |
| 6 | Strings React Aria Components supplies internally (for example the increment and decrement labels of a number field) come from its own translations, not from our catalog | Step 3 | Accepted (2026-12-15): accepted where React Aria offers no prop to pass our own label, because they follow the negotiated locale; where a prop exists, the label comes from the catalog |
| 7 | Show the unsupported-device screen for a missing graphics API now, although the main engine draws nothing until M2.4? | Step 8 | Accepted (2026-12-15): yes; [KL-12](../../tasks/known-limitations.md) already makes WebGL2 or WebGPU a requirement, and users should not start work they cannot finish |
| 8 | React Aria's toast region is a landmark that React Aria's own landmark navigation reaches with F6 ([`useLandmark`](https://react-spectrum.adobe.com/react-aria/useLandmark.html)). How do the shell's region cycling (FR-12) and React Aria's landmark navigation work together, so that F6 neither skips the toasts nor moves twice? | Step 7 | Resolved (2026-12-15): the shell's regions are React Aria landmarks (`Region` in `packages/ui`, built on `useLandmark`), so that one handler, React Aria's, owns F6 and Shift+F6. A separate handler could not work: React Aria's runs first, in the capture phase, and stops the key whenever a landmark is registered. The premise of the question did not hold: React Aria Components 1.23's toast region does not take part in landmark navigation in practice (Chromium and jsdom), so F6 neither moves twice nor reaches toasts ([KL-19](../../tasks/known-limitations.md)). Consequences: arriving in a region returns focus to where it last was (FR-12 amended), and the View menu's region commands send React Aria the same key ([TD-27](../../tasks/technical-debt.md)) |

## Change log

| Date | Change |
| --- | --- |
| 2026-12-20 | [SPEC-EDT-011](rulers-guides-snapping.md) (T-0262) extends the shell additively: `CommandSpec` gains `palette?: boolean` (FR-43); the Help menu begins with "Command palette…" (`help.commandPalette`, `Mod`+`K`) and a separator; `packages/ui` gains `SearchList` (a search field controlling a list, on React Aria's `Autocomplete`) and `Modal` gains `placement` (`"center"`, the default, or `"top"`) |
| 2026-12-20 | [SPEC-EDT-011](rulers-guides-snapping.md) (T-0261) extends the shell additively: the View menu gains, after the zoom items, a group of six independent toggles and a group with the submenus "Units" (`single`) and "Snap to", "Grid settings…", "Edit guides…" and "Clear guides"; the canvas host holds the rulers and their corner while the option `rulers` is on and the canvas shrinks to make room; the preferences store keeps the view options; the `ui` store gains `guidesOpen` and `gridSettingsOpen` for the two dialogs |
| 2026-12-20 | [SPEC-IMG-001](../image-processing/adjustment-pipeline.md) section 8 (T-0253) extends two parts, additively. `Slider` gains `resetValue` with `onReset` (`Home` and a double-click on the thumb), `onCancel` (`Escape` and a cancelled pointer during a drag, `Escape` after key steps), the source of `onChangeEnd` (`pointer` or `keyboard`), `valueText` and `describedBy`; `NumberField` gains `describedBy`. A `CommandSpec` may have `release`, run when its shortcut's key is released, the window loses focus or the page is hidden (a held command, `view.showOriginal`); a held command's shortcut also runs on a focused slider. `RotateCcw` and `X` join the icon re-exports |
| 2026-12-20 | FR-1 – FR-3 and the route table point to SPEC-EDT-009, which replaced FR-2 and FR-3 and made the start screen the home screen in M3.11 (T-0238) |
| 2026-12-19 | FR-32: the number field no longer wraps React Aria's number field, which refuses expressions; it is extended for SPEC-EDT-006 (T-0218) under the maintainer's standing instruction of 2026-12-16, and its stepper buttons, where shown, are named from the catalog (open question 6) |
| 2026-12-15 | Created (T-0030) |
| 2026-12-15 | Approved by the maintainer with every open-question proposal accepted; checklist steps mapped to backlog tasks T-0098 – T-0104 and T-0031 – T-0033; panel resizing as T-0105 |
| 2026-12-15 | Step 1 done: no `useMessages()` hook, since the locale is fixed at start-up; `@formatjs/icu-messageformat-parser` added for the pseudo-locale; the component-test setup moves to step 3, where the first components need it |
| 2026-12-15 | Step 2 done: tokens use `light-dark()` resolved by `color-scheme`, so the system preference needs no script; a unit test checks the TR-3 contrast pairs of the tokens in both themes |
| 2026-12-15 | Step 3 done: button, icon button, toggle button (text or icon with tooltip), tooltip, menu (sections, separators, shortcuts, selection, submenus), modal dialog, alert dialog and popover, with keyboard and axe tests in jsdom |
| 2026-12-15 | Step 4 done: tabs, slider, number field, select and toast region and queue. The toast uses React Aria's `UNSTABLE_` toast ([TD-26](../../tasks/technical-debt.md)); open question 8 added on how F6 region cycling meets React Aria's landmark navigation |
| 2026-12-15 | Step 5 done: code-defined TanStack Router tree, start, editor (heading only until step 7) and not-found screens, document titles and heading focus after navigation, component gallery. FR-35 now asks for static states only, since hovered, pressed and focused states cannot be shown without interaction. The development-route condition is written in the route module, because importing it from another module left the development chunks in production builds (FR-5) |
| 2026-12-15 | Step 6 done: command registry, menu bar (a toolbar of menu buttons, `Toolbar` added to `packages/ui`), shortcut handler, new-design, theme and About commands, About dialog, engine state store. `MenuSpec` gains `selection` so that the theme reads as one choice; command IDs are typed as dotted strings. The panel toggles and region navigation commands are registered with the editor layout in step 7, where they have something to act on. The status text keeps its M1.3 wording until step 8 adapts T-11 |
| 2026-12-15 | Step 7 done: editor layout with six landmarks (tool rail as a named `region`), panel toggles in the menu bar and the View menu, empty states, overlay panels below 800 px of middle row (container query), canvas host with its live region and loading state, status bar. Open question 8 resolved: regions are React Aria landmarks; FR-12 amended so that F6 returns to the last focused element of a region; toasts are not in the cycle (KL-19). `Region` and `cx` added to the `packages/ui` exports; the not-found screen has no empty header. Debt TD-27 |
| 2026-12-15 | Step 8 done: router error component and an outer boundary show the recovery screen; each editor region has its own boundary with "Try again"; the recovery alert dialog opens on engine failure, closing About and open menus; "Copy details" with success and failure toasts; `checkSupport` before the engine starts, skipped on development routes, which check the device themselves; status text per FR-14; SPEC-ENG-003 T-11 and T-12 adapted as T-18 and T-19 |
| 2026-12-15 | Step 9 done: axe in Playwright on every screen and dialog of T-11 in both themes, theme emulation, layout shift, snapshots and the pseudo-locale. Findings fixed: a selected toggle button now uses the text color on the selected background (the accent was 4.17:1 in the dark theme). Checks adjusted: axe's experimental `label-content-name-mismatch` is off, since it counts a menu item's shortcut as part of its label; under forced colors `color-contrast` is off, since the colors are the user's system colors; in Firefox, T-11 skips the editor and the recovery dialog ([TD-28](../../tasks/technical-debt.md)). FR-5 gains `/dev/recovery`. T-15 compares snapshots only once baselines are committed: they are taken by the manual "Visual snapshot baselines" workflow (T-0106) |
| 2026-12-15 | Step 10 done: every acceptance criterion verified against the running build and ticked; inspecting the gallery found submenus opening over their menu, fixed (`Menu` takes `isSubmenu`, with a browser check). Status Implemented |
| 2026-12-16 | FR-5 gains `/dev/engine`, the engine development panel of SPEC-ENG-003 (M2.3, T-0144) |
| 2026-12-17 | Visual redesign in the arrangement of common design editors (maintainer, 2026-12-17; T-0190): plum header with the mark, category rail with icon-over-caption items, the Layers toggle moved from the menu bar to the rail (FR-8, FR-10), Properties as a card on the canvas ground, slim bottom bar; new palette and tokens (`--color-chrome`, the mark colors, `--font-size-xs`, `--font-weight-medium`, `--shadow-floating`, `[data-scheme="dark"]` for regions drawn dark in either theme). The visual system is recorded in `apps/web/DESIGN.md` |
| 2026-12-17 | FR-5 loses `/dev/render-spike`: the M1.4 rendering spike is removed (T-0177, TD-35), as is `/dev/compositor`, whose golden scenes now run through the editor's session. |
| 2026-12-19 | Section 1: panel resizing and the remembered panel layout (T-0105) move from M3.7 and M3.8 to M3.8 alone ([SPEC-EDT-005](layers-panel.md) open question 6) |
| 2026-12-19 | Section 1: panel resizing and the remembered layout are specified in SPEC-EDT-006 FR-36 – FR-40 (T-0211): resize handles on the docked panels, widths and open panels kept in a `localStorage` preferences store beside the theme (open question 2's exception extended), a "Reset panel sizes" command in the View menu. Built by T-0105 |
| 2026-12-19 | [SPEC-EDT-007](alignment-and-distribution.md) (T-0221) plans two additive extensions, built by T-0223: `CommandSpec.disabledReason`, the localized reason a command is disabled, and an unavailable state of `IconButton` that stays focusable and gives that reason as its description and tooltip |
| 2026-12-19 | [SPEC-EDT-008](clipboard-shortcuts-and-context-menus.md) (T-0064) completes what section 1 and open question 4 left to it, built by T-0226 – T-0228: two additive members of `Shortcut`, `platform` (a shortcut of Apple platforms or of the others only) and `native` (delivered by the browser as a clipboard event, so the shortcut handler leaves the key alone), with `shortcutsFor`; the complete default shortcut map, with `Alt`+`L` and `Alt`+`P` for the panel toggles and none for "New design" and the themes; the Edit menu's order; "Keyboard shortcuts" in the Help menu, a dialog generated from the registry; the canvas's context menus as `MenuSpec`s |
