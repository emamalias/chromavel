// Keyboard shortcuts (SPEC-EDT-010 FR-18, FR-19): one `keydown` listener on the document
// matches the registry's shortcuts. Shortcuts do not apply inside a modal dialog or an
// open menu, popover or list box, which keep their own keyboard behavior.

import { messageOr, t } from "../i18n/messages";
import type { CommandContext } from "./context";
import { isOwnEvent } from "./regions";
import { type CommandRegistry, type Shortcut, shortcutsFor } from "./registry";

/** Whether the platform's command modifier is Cmd (macOS, iOS) rather than Ctrl. */
export function isApplePlatform(platform: string): boolean {
  return /mac|iphone|ipad/i.test(platform);
}

type KeyEvent = Pick<KeyboardEvent, "key" | "ctrlKey" | "metaKey" | "shiftKey" | "altKey"> & {
  code?: string;
};

/** Whether `element` takes typed text: a text input, a text area, an editable element. */
export function isTextField(element: EventTarget | null): boolean {
  if (!(element instanceof Element)) return false;
  return (
    element.closest(
      "input, textarea, select, [contenteditable]:not([contenteditable='false']), [role='textbox']",
    ) !== null
  );
}

export function matchesShortcut(event: KeyEvent, shortcut: Shortcut, apple: boolean): boolean {
  const key = event.key.length === 1 ? event.key.toLowerCase() : event.key;
  const expected = shortcut.key.length === 1 ? shortcut.key.toLowerCase() : shortcut.key;
  const keyMatches = shortcut.code === undefined ? key === expected : event.code === shortcut.code;
  const mod = apple ? event.metaKey : event.ctrlKey;
  const otherMod = apple ? event.ctrlKey : event.metaKey;
  return (
    keyMatches &&
    mod === (shortcut.mod ?? false) &&
    !otherMod &&
    event.shiftKey === (shortcut.shift ?? false) &&
    event.altKey === (shortcut.alt ?? false)
  );
}

/** The shortcut as shown in menus: symbols on Apple platforms, "Ctrl+Shift+K" elsewhere. */
export function formatShortcut(shortcut: Shortcut, apple: boolean): string {
  if (apple) {
    return [
      shortcut.alt === true ? "⌥" : "",
      shortcut.shift === true ? "⇧" : "",
      shortcut.mod === true ? "⌘" : "",
      displayKey(shortcut.key),
    ].join("");
  }
  return [...modifierWords(shortcut), displayKey(shortcut.key)].join("+");
}

/**
 * The shortcut read as words, for assistive technology: "Control plus Shift plus V",
 * "Command plus V" (SPEC-EDT-008 FR-41).
 */
export function spokenShortcut(shortcut: Shortcut, apple: boolean): string {
  const words = [
    ...(shortcut.mod === true
      ? [t(apple ? "shortcut.spoken.command" : "shortcut.spoken.control")]
      : []),
    ...(shortcut.alt === true ? [t(apple ? "shortcut.spoken.option" : "shortcut.alt")] : []),
    ...(shortcut.shift === true ? [t("shortcut.shift")] : []),
    displayKey(shortcut.key),
  ];
  return words.reduce((spoken, word) => t("shortcut.spoken.plus", { spoken, word }));
}

function modifierWords(shortcut: Shortcut): string[] {
  return [
    ...(shortcut.mod === true ? [t("shortcut.ctrl")] : []),
    ...(shortcut.alt === true ? [t("shortcut.alt")] : []),
    ...(shortcut.shift === true ? [t("shortcut.shift")] : []),
  ];
}

/** A key as shown: letters upper case; named keys from the catalog (`key.<name>`), so that
 * they are translated; anything else as it is. */
function displayKey(key: string): string {
  return key.length === 1 ? key.toUpperCase() : messageOr(`key.${key}`, key);
}

// Elements that handle their own keys: modal and non-modal dialogs (popovers render as
// dialogs), menus and list boxes (the open list of a select).
const OWN_KEYS = '[role="dialog"], [role="alertdialog"], [role="menu"], [role="listbox"]';

/** Whether shortcuts are suspended: a modal dialog is open, or focus is in an overlay. */
export function shortcutsSuspended(document: Document): boolean {
  if (document.querySelector('[aria-modal="true"]') !== null) return true;
  return document.activeElement?.closest(OWN_KEYS) != null;
}

/**
 * Runs the command whose shortcut `event` matches, if the screen offers it and it is
 * enabled, and prevents the browser's default; returns whether a command ran.
 */
export function handleShortcut(
  event: KeyboardEvent,
  registry: CommandRegistry,
  ctx: CommandContext,
  apple: boolean,
  document: Document,
): boolean {
  if (isOwnEvent(event) || event.defaultPrevented || shortcutsSuspended(document)) return false;
  const typing = isTextField(document.activeElement);
  // A slider takes no typed text: a held command's key and the `Mod` shortcuts, such as
  // undo, work on one (SPEC-IMG-001 section 8); plain keys stay with the slider.
  const onSlider =
    document.activeElement instanceof HTMLInputElement && document.activeElement.type === "range";
  for (const spec of registry.getCommands(ctx.scope)) {
    const suspended = spec.suspendInTextFields === true && typing;
    const matches = shortcutsFor(spec, apple).some(
      (shortcut) =>
        shortcut.native !== true &&
        matchesShortcut(event, shortcut, apple) &&
        (!suspended || (onSlider && (spec.release !== undefined || shortcut.mod === true))),
    );
    if (!matches) continue;
    if (!registry.runCommand(spec.id, ctx)) return false;
    event.preventDefault();
    return true;
  }
  return false;
}

/**
 * Releases the held commands (those with `release`) whose shortcut's key `event` releases,
 * whatever the modifiers are by then (SPEC-IMG-001 section 8).
 */
export function handleShortcutRelease(
  event: KeyboardEvent,
  registry: CommandRegistry,
  ctx: CommandContext,
  apple: boolean,
): void {
  for (const spec of registry.getCommands(ctx.scope)) {
    if (spec.release === undefined) continue;
    const released = shortcutsFor(spec, apple).some((shortcut) =>
      shortcut.code === undefined
        ? event.key.toLowerCase() === shortcut.key.toLowerCase()
        : event.code === shortcut.code,
    );
    if (released) spec.release(ctx);
  }
}

/** Releases every held command: the window lost focus or the page was hidden. */
export function releaseHeldCommands(registry: CommandRegistry, ctx: CommandContext): void {
  for (const spec of registry.getCommands(ctx.scope)) spec.release?.(ctx);
}

// Opening context menus from the keyboard (SPEC-EDT-005 FR-19, SPEC-EDT-008 FR-45).

/** Whether a `contextmenu` event comes from the keyboard rather than a pointer: browsers
 * report the secondary button for a pointer's, and no pointer type for the keyboard's. */
export function fromKeyboard(event: MouseEvent): boolean {
  if (event.button === 2) return false;
  const pointerType = (event as Partial<PointerEvent>).pointerType;
  return pointerType !== "touch" && pointerType !== "pen";
}

/** How long after a key opened a context menu a keyboard `contextmenu` event is taken to
 * be that key's, ms: browsers that send one for `Shift`+`F10` (Chromium, even when the key's
 * default is prevented) send it at once. */
export const KEY_ECHO_MS = 500;

/** Whether `event` is `Shift`+`F10` or the context-menu key, without other modifiers. */
export function isMenuKey(event: KeyboardEvent): boolean {
  if (event.ctrlKey || event.altKey || event.metaKey) return false;
  return event.key === "ContextMenu" || (event.key === "F10" && event.shiftKey);
}
