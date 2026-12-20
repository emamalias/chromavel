// @vitest-environment jsdom
// SPEC-EDT-010 T-6, shortcuts: matching and formatting; a disabled command does not run
// from its shortcut; shortcuts are ignored inside open overlays and modal dialogs.
import { afterEach, expect, test, vi } from "vitest";

import { testContext, testServices } from "../test/services";
import { type CommandSpec, createCommandRegistry } from "./registry";
import {
  formatShortcut,
  handleShortcut,
  isApplePlatform,
  isTextField,
  matchesShortcut,
} from "./shortcuts";

afterEach(() => {
  document.body.replaceChildren();
});

const key = (init: KeyboardEventInit) =>
  new KeyboardEvent("keydown", { bubbles: true, cancelable: true, ...init });

test("t6 shortcuts match the key and exactly the modifiers given", () => {
  expect(matchesShortcut(key({ key: "F6" }), { key: "F6" }, false)).toBe(true);
  expect(matchesShortcut(key({ key: "F6", shiftKey: true }), { key: "F6" }, false)).toBe(false);
  expect(
    matchesShortcut(key({ key: "F6", shiftKey: true }), { key: "F6", shift: true }, false),
  ).toBe(true);
  expect(matchesShortcut(key({ key: "K", ctrlKey: true }), { key: "k", mod: true }, false)).toBe(
    true,
  );
  expect(matchesShortcut(key({ key: "k", metaKey: true }), { key: "k", mod: true }, false)).toBe(
    false,
  );
  expect(matchesShortcut(key({ key: "k", metaKey: true }), { key: "k", mod: true }, true)).toBe(
    true,
  );
  expect(matchesShortcut(key({ key: "k", ctrlKey: true }), { key: "k", mod: true }, true)).toBe(
    false,
  );
});

test("t6 shortcuts are formatted for the platform", () => {
  expect(formatShortcut({ key: "F6", shift: true }, false)).toBe("Shift+F6");
  expect(formatShortcut({ key: "k", mod: true, shift: true }, false)).toBe("Ctrl+Shift+K");
  expect(formatShortcut({ key: "k", mod: true, shift: true }, true)).toBe("⇧⌘K");
  expect(isApplePlatform("MacIntel")).toBe(true);
  expect(isApplePlatform("Linux x86_64")).toBe(false);
});

function setup(enabled = true) {
  const registry = createCommandRegistry();
  const spec: CommandSpec = {
    id: "test.next",
    titleKey: "command.file.newDesign",
    scope: "app",
    defaultShortcut: [{ key: "F6" }],
    isEnabled: () => enabled,
    run: vi.fn(),
  };
  registry.registerCommand(spec);
  const ctx = testContext("app", testServices(registry));
  const press = () => {
    const event = key({ key: "F6" });
    const ran = handleShortcut(event, registry, ctx, false, document);
    return { ran, prevented: event.defaultPrevented };
  };
  return { spec, press };
}

test("t6 a shortcut runs its command and prevents the browser's default", () => {
  const { spec, press } = setup();
  expect(press()).toEqual({ ran: true, prevented: true });
  expect(spec.run).toHaveBeenCalledOnce();
});

test("t6 a disabled command does not run from its shortcut", () => {
  const { spec, press } = setup(false);
  expect(press()).toEqual({ ran: false, prevented: false });
  expect(spec.run).not.toHaveBeenCalled();
});

test("t6 shortcuts are ignored while a modal dialog is open", () => {
  const { spec, press } = setup();
  document.body.innerHTML = '<div role="dialog" aria-modal="true"><button>OK</button></div>';
  expect(press().ran).toBe(false);
  expect(spec.run).not.toHaveBeenCalled();
});

for (const role of ["menu", "listbox", "dialog"]) {
  test(`t6 shortcuts are ignored while focus is in an open ${role}`, () => {
    const { spec, press } = setup();
    document.body.innerHTML = `<div role="${role}"><button>Item</button></div>`;
    document.querySelector("button")?.focus();
    expect(press().ran).toBe(false);
    expect(spec.run).not.toHaveBeenCalled();
  });
}

test("a shortcut with a code matches the physical key whatever the layout types", () => {
  const fit = { key: "1", code: "Digit1", shift: true };
  // Shift+1 types "!" on a US layout and "1" on a French one.
  expect(matchesShortcut(key({ key: "!", code: "Digit1", shiftKey: true }), fit, false)).toBe(true);
  expect(matchesShortcut(key({ key: "1", code: "Digit1", shiftKey: true }), fit, false)).toBe(true);
  expect(matchesShortcut(key({ key: "!", code: "Digit8", shiftKey: true }), fit, false)).toBe(
    false,
  );
  expect(matchesShortcut(key({ key: "1", code: "Digit1" }), fit, false)).toBe(false);
});

test("commands that suspend in text fields leave typing alone", () => {
  const registry = createCommandRegistry();
  const run = vi.fn();
  registry.registerCommand({
    id: "test.fit",
    titleKey: "command.view.fitAll",
    scope: "app",
    defaultShortcut: [{ key: "1", code: "Digit1", shift: true }],
    suspendInTextFields: true,
    isEnabled: () => true,
    run,
  });
  const ctx = testContext("app", testServices(registry));
  const input = document.createElement("input");
  document.body.append(input);
  const press = () =>
    handleShortcut(
      key({ key: "!", code: "Digit1", shiftKey: true }),
      registry,
      ctx,
      false,
      document,
    );
  input.focus();
  expect(press()).toBe(false);
  expect(isTextField(input)).toBe(true);
  input.blur();
  expect(press()).toBe(true);
  expect(run).toHaveBeenCalledTimes(1);
});

test("on a focused slider, Mod shortcuts run and plain keys stay with the slider", () => {
  const registry = createCommandRegistry();
  const undo = vi.fn();
  const tool = vi.fn();
  registry.registerCommand({
    id: "test.undo",
    titleKey: "command.edit.undo",
    scope: "app",
    defaultShortcut: [{ key: "z", mod: true }],
    suspendInTextFields: true,
    isEnabled: () => true,
    run: undo,
  });
  registry.registerCommand({
    id: "test.tool",
    titleKey: "command.tool.select",
    scope: "app",
    defaultShortcut: [{ key: "v" }],
    suspendInTextFields: true,
    isEnabled: () => true,
    run: tool,
  });
  const ctx = testContext("app", testServices(registry));
  const slider = document.createElement("input");
  slider.type = "range";
  document.body.append(slider);
  slider.focus();
  expect(handleShortcut(key({ key: "z", ctrlKey: true }), registry, ctx, false, document)).toBe(
    true,
  );
  expect(handleShortcut(key({ key: "v" }), registry, ctx, false, document)).toBe(false);
  expect(undo).toHaveBeenCalledOnce();
  expect(tool).not.toHaveBeenCalled();
  // In a text field, neither.
  const text = document.createElement("input");
  document.body.append(text);
  text.focus();
  expect(handleShortcut(key({ key: "z", ctrlKey: true }), registry, ctx, false, document)).toBe(
    false,
  );
});
