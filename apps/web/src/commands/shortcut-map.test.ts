// SPEC-EDT-008 T-17: the shortcut map of FR-36 against the registry, on both platforms
// (`shortcutsFor`, FR-35); Ctrl+Y only off Apple platforms; no two commands of a screen
// share a shortcut on a platform; every shortcut that would type or edit is suspended in
// text fields (FR-38).
import { expect, test } from "vitest";

import { testServices } from "../test/services";
import { registerAppCommands } from "./app-commands";
import { type Scope, type Shortcut, shortcutsFor } from "./registry";
import { formatShortcut } from "./shortcuts";

/** The map, as menus show it: [Apple platforms, Windows and Linux]. Commands not listed
 * have no shortcut. */
const MAP: Record<string, [string[], string[]]> = {
  "file.openFile": [["⌘O"], ["Ctrl+O"]],
  "file.saveToFile": [["⌘S"], ["Ctrl+S"]],
  "file.export": [["⇧⌘E"], ["Ctrl+Shift+E"]],
  "file.placeImage": [["⇧⌘K"], ["Ctrl+Shift+K"]],
  "edit.undo": [["⌘Z"], ["Ctrl+Z"]],
  "edit.redo": [["⇧⌘Z"], ["Ctrl+Shift+Z", "Ctrl+Y"]],
  "edit.cut": [["⌘X"], ["Ctrl+X"]],
  "edit.copy": [["⌘C"], ["Ctrl+C"]],
  "edit.paste": [["⌘V"], ["Ctrl+V"]],
  "edit.pasteInPlace": [["⇧⌘V"], ["Ctrl+Shift+V"]],
  "edit.duplicate": [["⌘D"], ["Ctrl+D"]],
  "edit.delete": [
    ["Delete", "Backspace"],
    ["Delete", "Backspace"],
  ],
  "edit.selectAll": [["⌘A"], ["Ctrl+A"]],
  "edit.rename": [["F2"], ["F2"]],
  "arrange.bringToFront": [["⇧⌘]"], ["Ctrl+Shift+]"]],
  "arrange.bringForward": [["⌘]"], ["Ctrl+]"]],
  "arrange.sendBackward": [["⌘["], ["Ctrl+["]],
  "arrange.sendToBack": [["⇧⌘["], ["Ctrl+Shift+["]],
  "arrange.group": [["⌘G"], ["Ctrl+G"]],
  "arrange.ungroup": [["⇧⌘G"], ["Ctrl+Shift+G"]],
  "arrange.toggleVisible": [["⇧⌘H"], ["Ctrl+Shift+H"]],
  "arrange.toggleLocked": [["⇧⌘L"], ["Ctrl+Shift+L"]],
  "arrange.flipHorizontal": [["⇧H"], ["Shift+H"]],
  "arrange.flipVertical": [["⇧V"], ["Shift+V"]],
  "arrange.alignLeft": [["⌥A"], ["Alt+A"]],
  "arrange.alignHorizontalCenter": [["⌥H"], ["Alt+H"]],
  "arrange.alignRight": [["⌥D"], ["Alt+D"]],
  "arrange.alignTop": [["⌥W"], ["Alt+W"]],
  "arrange.alignVerticalMiddle": [["⌥V"], ["Alt+V"]],
  "arrange.alignBottom": [["⌥S"], ["Alt+S"]],
  "arrange.distributeHorizontal": [["⌥⇧H"], ["Alt+Shift+H"]],
  "arrange.distributeVertical": [["⌥⇧V"], ["Alt+Shift+V"]],
  "view.toggleLayersPanel": [["⌥L"], ["Alt+L"]],
  "view.togglePropertiesPanel": [["⌥P"], ["Alt+P"]],
  // The third is `+` where the layout needs Shift for it.
  "view.zoomIn": [
    ["⌘=", "⌘+", "⇧⌘+"],
    ["Ctrl+=", "Ctrl++", "Ctrl+Shift++"],
  ],
  // The second is `_`, `-` with Shift on some layouts.
  "view.zoomOut": [
    ["⌘-", "⇧⌘_"],
    ["Ctrl+-", "Ctrl+Shift+_"],
  ],
  "view.zoomTo100": [["⌘0"], ["Ctrl+0"]],
  "view.fitAll": [["⇧1"], ["Shift+1"]],
  "view.fitSelection": [["⇧2"], ["Shift+2"]],
  "view.fitArtboard": [["⇧3"], ["Shift+3"]],
  "view.nextRegion": [["F6"], ["F6"]],
  "view.previousRegion": [["⇧F6"], ["Shift+F6"]],
  "view.showOriginal": [["\\"], ["\\"]],
  "view.toggleRulers": [["⇧R"], ["Shift+R"]],
  "view.toggleGrid": [["⌘'"], ["Ctrl+'"]],
  "view.togglePixelGrid": [["⇧⌘'"], ["Ctrl+Shift+'"]],
  "view.toggleGuides": [["⌘;"], ["Ctrl+;"]],
  "view.toggleGuidesLocked": [["⌥⌘;"], ["Ctrl+Alt+;"]],
  "view.toggleSnapping": [["⇧⌘;"], ["Ctrl+Shift+;"]],
  "tool.select": [["V"], ["V"]],
  "tool.hand": [["H"], ["H"]],
  "tool.rectangle": [["R"], ["R"]],
  "tool.ellipse": [["O"], ["O"]],
  "tool.line": [["L"], ["L"]],
  "tool.polygon": [["Y"], ["Y"]],
  "tool.star": [["⇧Y"], ["Shift+Y"]],
  "tool.text": [["T"], ["T"]],
  "tool.artboard": [["A"], ["A"]],
  "help.commandPalette": [["⌘K"], ["Ctrl+K"]],
  "help.shortcuts": [
    ["⌘/", "⇧?"],
    ["Ctrl+/", "Shift+?"],
  ],
};

function registry() {
  const services = testServices();
  registerAppCommands(services.commands);
  return services.commands;
}

test("t17 every command's shortcuts are the map's, on both platforms", () => {
  const specs = registry().getCommands("editor");
  for (const spec of specs) {
    const actual = [true, false].map((apple) =>
      shortcutsFor(spec, apple).map((shortcut) => formatShortcut(shortcut, apple)),
    );
    expect(actual, spec.id).toEqual(MAP[spec.id] ?? [[], []]);
  }
  const ids = new Set<string>(specs.map((spec) => spec.id));
  expect(Object.keys(MAP).filter((id) => !ids.has(id))).toEqual([]);
});

test("t17 Ctrl+Y redoes only off Apple platforms; Paste's shortcut is the browser's", () => {
  const commands = registry();
  const redo = commands.getCommand("edit.redo");
  const paste = commands.getCommand("edit.paste");
  if (redo === undefined || paste === undefined) throw new Error("missing");
  expect(shortcutsFor(redo, true).some((shortcut) => shortcut.key === "y")).toBe(false);
  expect(shortcutsFor(redo, false).some((shortcut) => shortcut.key === "y")).toBe(true);
  expect(paste.defaultShortcut).toEqual([{ key: "v", mod: true, native: true }]);
});

/** What a shortcut matches: the physical key or the character, and the modifiers. */
function identity(shortcut: Shortcut): string {
  const key = shortcut.code ?? shortcut.key.toLowerCase();
  return [key, shortcut.mod, shortcut.shift, shortcut.alt].map(String).join(" ");
}

test("t17 no two commands of a screen share a shortcut on a platform", () => {
  const commands = registry();
  for (const scope of ["app", "editor"] as Scope[]) {
    for (const apple of [true, false]) {
      const seen = new Map<string, string>();
      for (const spec of commands.getCommands(scope)) {
        for (const shortcut of shortcutsFor(spec, apple)) {
          const id = identity(shortcut);
          expect(seen.get(id), `${spec.id}: ${id}`).toBeUndefined();
          seen.set(id, spec.id);
        }
      }
    }
  }
});

/** Whether a shortcut types or edits in a text field: no modifier but Shift (except
 * function keys), `Alt`, or the text keys of `Mod`. */
function types(shortcut: Shortcut): boolean {
  if (shortcut.alt === true) return true;
  if (shortcut.mod !== true) return !/^F\d+$/.test(shortcut.key);
  return ["a", "c", "x", "v", "z", "y"].includes(shortcut.key.toLowerCase());
}

test("t17 every shortcut that would type or edit is suspended in text fields", () => {
  for (const spec of registry().getCommands("editor")) {
    for (const apple of [true, false]) {
      if (shortcutsFor(spec, apple).some(types)) {
        expect(spec.suspendInTextFields, spec.id).toBe(true);
      }
    }
  }
});
