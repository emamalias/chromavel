// SPEC-EDT-010 T-6, the registry: duplicate IDs, scopes, disabled commands, and the
// commands and menus of M1.5.
import type { Command, EngineClient } from "@chromavel/engine-client";
import { expect, test, vi } from "vitest";
import { createStore } from "zustand/vanilla";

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

test("SPEC-EDT-002 the Arrange commands need a selection and announce what they did", async () => {
  const dispatched: Command[] = [];
  const selection = createStore(() => ({
    revision: 0,
    state: { ids: [] as string[], bounds: null },
  }));
  const documentInfo = createStore(() => ({ revision: 0, state: {} }));
  const client = {
    status: "ready",
    viewModels: { selection, documentInfo },
    dispatch: vi.fn((command: Command) => {
      dispatched.push(command);
      return Promise.resolve({ type: "CommandOutcome", created: [] });
    }),
  } as unknown as EngineClient;
  const services = { ...testServices(), client };
  registerAppCommands(services.commands);
  const ctx = testContext("editor", services);
  const ids = [
    "arrange.flipHorizontal",
    "arrange.flipVertical",
    "arrange.rotateClockwise",
    "arrange.rotateCounterClockwise",
  ] as const;
  for (const id of ids) expect(services.commands.runCommand(id, ctx)).toBe(false);
  selection.setState({ revision: 1, state: { ids: ["a"], bounds: null } });
  for (const id of ids) expect(services.commands.runCommand(id, ctx)).toBe(true);
  expect(dispatched).toEqual([
    { type: "Flip", axis: "horizontal" },
    { type: "Flip", axis: "vertical" },
    { type: "RotateBy", angle: 90 },
    { type: "RotateBy", angle: -90 },
  ]);
  await Promise.resolve();
  expect(services.ui.getState().action).toEqual({
    kind: "rotateCounterClockwise",
    count: 1,
    serial: 4,
  });
  expect(services.commands.getCommand("arrange.flipHorizontal")?.defaultShortcut).toEqual([
    { key: "h", shift: true },
  ]);
  const arrange = appMenus.find((menu) => menu.id === "arrange");
  // The flips and rotations follow the layer commands (SPEC-EDT-005 FR-31); the alignment
  // submenu ends the menu (SPEC-EDT-007 FR-23).
  const commands = arrange?.items.filter(
    (item) => typeof item === "string" && item !== "separator",
  );
  expect(commands?.slice(-ids.length)).toEqual(ids);
  const last = arrange?.items.at(-1);
  expect(typeof last === "object" && "submenu" in last ? last.submenu.id : last).toBe(
    "arrange.align",
  );
});

test("SPEC-EDT-009 t14 the stored project's commands and the File menu's order", () => {
  const services = testServices();
  registerAppCommands(services.commands);
  const goHome = vi.fn();
  const openFile = vi.fn();
  const ctx = { ...testContext("editor", services), goHome, openFile };

  // Without an engine there is no document to rename or save.
  expect(services.commands.getCommand("file.rename")?.isEnabled(ctx)).toBe(false);
  expect(services.commands.getCommand("file.saveToFile")?.isEnabled(ctx)).toBe(false);
  services.commands.runCommand("file.rename", ctx);
  expect(services.ui.getState().renamingDesign).toBe(false);
  const documentInfo = createStore(() => ({ state: { readOnly: false } }));
  const client = { status: "ready", viewModels: { documentInfo } } as unknown as EngineClient;
  const withEngine = { ...ctx, services: { ...services, client } };
  expect(services.commands.getCommand("file.rename")?.isEnabled(withEngine)).toBe(true);
  expect(services.commands.getCommand("file.saveToFile")?.isEnabled(withEngine)).toBe(true);
  services.commands.runCommand("file.rename", withEngine);
  expect(services.ui.getState().renamingDesign).toBe(true);
  // A read-only design can be saved to a file, not renamed.
  const readOnly = createStore(() => ({ state: { readOnly: true } }));
  const viewing = {
    ...ctx,
    services: {
      ...services,
      client: {
        status: "ready",
        viewModels: { documentInfo: readOnly },
      } as unknown as EngineClient,
    },
  };
  expect(services.commands.getCommand("file.rename")?.isEnabled(viewing)).toBe(false);
  expect(services.commands.getCommand("file.saveToFile")?.isEnabled(viewing)).toBe(true);

  services.commands.runCommand("file.home", ctx);
  expect(goHome).toHaveBeenCalledOnce();
  services.commands.runCommand("file.openFile", ctx);
  expect(openFile).toHaveBeenCalledOnce();
  // "Open file…" is on both screens; the rest belongs to the editor.
  const appIds = services.commands.getCommands("app").map((spec) => spec.id);
  expect(appIds).toContain("file.openFile");
  for (const id of ["file.rename", "file.home", "file.saveToFile"])
    expect(appIds).not.toContain(id);

  const items = appMenus.find((menu) => menu.id === "file")?.items ?? [];
  expect(items).toEqual([
    "file.newDesign",
    "file.openFile",
    "separator",
    "file.saveToFile",
    "file.export",
    "file.rename",
    "separator",
    "file.placeImage",
    "separator",
    "file.home",
  ]);
  // The home screen's File menu: the commands it offers, in the menu's order.
  expect(
    items.filter((item) => typeof item === "string" && (appIds as string[]).includes(item)),
  ).toEqual(["file.newDesign", "file.openFile"]);
});
