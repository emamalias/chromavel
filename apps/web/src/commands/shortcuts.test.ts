// @vitest-environment jsdom
// SPEC-EDT-010 T-6, shortcuts: matching and formatting; a disabled command does not run
// from its shortcut; shortcuts are ignored inside open overlays and modal dialogs.
import { afterEach, expect, test, vi } from "vitest";

import { testContext, testServices } from "../test/services";
import { type CommandSpec, createCommandRegistry } from "./registry";
import { formatShortcut, handleShortcut, isApplePlatform, matchesShortcut } from "./shortcuts";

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
