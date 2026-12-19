// Keyboard shortcuts (SPEC-EDT-010 FR-18, FR-19): one `keydown` listener on the document
// matches the registry's shortcuts. Shortcuts do not apply inside a modal dialog or an
// open menu, popover or list box, which keep their own keyboard behavior.

import { t } from "../i18n/messages";
import type { CommandContext } from "./context";
import { isOwnEvent } from "./regions";
import type { CommandRegistry, Shortcut } from "./registry";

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
  return [
    ...(shortcut.mod === true ? [t("shortcut.ctrl")] : []),
    ...(shortcut.alt === true ? [t("shortcut.alt")] : []),
    ...(shortcut.shift === true ? [t("shortcut.shift")] : []),
    displayKey(shortcut.key),
  ].join("+");
}

function displayKey(key: string): string {
  return key.length === 1 ? key.toUpperCase() : key;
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
  for (const spec of registry.getCommands(ctx.scope)) {
    if (spec.suspendInTextFields === true && typing) continue;
    const matches = (spec.defaultShortcut ?? []).some(
      (shortcut) => shortcut.native !== true && matchesShortcut(event, shortcut, apple),
    );
    if (!matches) continue;
    if (!registry.runCommand(spec.id, ctx)) return false;
    event.preventDefault();
    return true;
  }
  return false;
}
