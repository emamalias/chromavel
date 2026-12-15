// SPEC-EDT-010 T-6, the registry: duplicate IDs, scopes, disabled commands, and the
// commands and menus of M1.5.
import { expect, test, vi } from "vitest";

import { testContext, testServices } from "../test/services";
import { appMenus, registerAppCommands } from "./app-commands";
import { type CommandSpec, createCommandRegistry, type MenuItemSpec } from "./registry";

function command(overrides: Partial<CommandSpec> = {}): CommandSpec {
  return {
    id: "test.run",
    titleKey: "command.file.newDesign",
    scope: "app",
    isEnabled: () => true,
    run: vi.fn(),
    ...overrides,
  };
}

test("t6 registering an ID twice throws", () => {
  const registry = createCommandRegistry();
  registry.registerCommand(command());
  expect(() => {
    registry.registerCommand(command());
  }).toThrow("test.run");
});

test("t6 editor commands are offered only on the editor; app commands everywhere", () => {
  const registry = createCommandRegistry();
  registry.registerCommand(command({ id: "test.app" }));
  registry.registerCommand(command({ id: "test.editor", scope: "editor" }));
  expect(registry.getCommands("app").map((spec) => spec.id)).toEqual(["test.app"]);
  expect(registry.getCommands("editor").map((spec) => spec.id)).toEqual([
    "test.app",
    "test.editor",
  ]);
  expect(registry.runCommand("test.editor", testContext("app"))).toBe(false);
  expect(registry.getCommand("test.editor")?.run).not.toHaveBeenCalled();
  expect(registry.runCommand("test.editor", testContext("editor"))).toBe(true);
});

test("t6 a disabled or unknown command does not run", () => {
  const registry = createCommandRegistry();
  const spec = command({ isEnabled: () => false });
  registry.registerCommand(spec);
  expect(registry.runCommand("test.run", testContext("app"))).toBe(false);
  expect(registry.runCommand("test.unknown", testContext("app"))).toBe(false);
  expect(spec.run).not.toHaveBeenCalled();
});

test("t6 the M1.5 commands: new design, theme and About", () => {
  const services = testServices();
  registerAppCommands(services.commands);
  const openNewDesign = vi.fn();
  const ctx = { ...testContext("app", services), openNewDesign };

  services.commands.runCommand("file.newDesign", ctx);
  expect(openNewDesign).toHaveBeenCalledOnce();

  services.commands.runCommand("view.theme.dark", ctx);
  expect(services.theme.getState().theme).toBe("dark");
  const checked = services.commands
    .getCommands("app")
    .filter((spec) => spec.isChecked?.(ctx) === true)
    .map((spec) => spec.id);
  expect(checked).toEqual(["view.theme.dark"]);

  services.commands.runCommand("help.about", ctx);
  expect(services.ui.getState().aboutOpen).toBe(true);
});

test("t6 every command a menu names is registered", () => {
  const services = testServices();
  registerAppCommands(services.commands);
  const ids = (items: MenuItemSpec[]): string[] =>
    items.flatMap((item) =>
      item === "separator" ? [] : typeof item === "string" ? [item] : ids(item.submenu.items),
    );
  for (const id of appMenus.flatMap((menu) => ids(menu.items))) {
    expect(services.commands.getCommand(id), id).toBeDefined();
  }
});
