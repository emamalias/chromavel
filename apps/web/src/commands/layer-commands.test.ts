// @vitest-environment jsdom
// SPEC-EDT-005 T-3: the layer commands with a mock engine client whose view-model stores the
// test fills. The engine command each sends (without `ids`), the enabled rules (FR-29), the
// Show/Hide and Lock/Unlock rule (FR-27), the group base name (FR-30), Rename (FR-28), the
// menus' contents and order (FR-20, FR-31), the shortcuts and their suspension in text
// fields (FR-26), and the announcement of each (FR-33).
import {
  type Command,
  createViewModelStores,
  type EngineClient,
  type LayerRow,
} from "@chromavel/engine-client";
import { emptySelection } from "@chromavel/engine-client";
import { afterEach, expect, test, vi } from "vitest";

import { actionMessage } from "../editor/selection-announcer";
import { layerRow as row } from "../features/layers/test-rows";
import { testContext, testServices } from "../test/services";
import { appMenus, registerAppCommands } from "./app-commands";
import { layersContextMenu } from "./layer-commands";
import type { CommandId, MenuSpec } from "./registry";
import { handleShortcut } from "./shortcuts";

afterEach(() => {
  document.body.replaceChildren();
});

// artboard A { group G { shape S }, shape H (hidden, locked) }, shape P on the page.
const ROWS: LayerRow[] = [
  row("A", 0, "artboard", undefined, { hasChildren: true }),
  row("G", 1, "group", "A", { hasChildren: true }),
  row("S", 2, "shape", "G"),
  row("H", 1, "shape", "A", { visible: false, locked: true }),
  row("P", 0, "shape"),
];

function setup(options: { readOnly?: boolean; reject?: boolean } = {}) {
  const stores = createViewModelStores();
  stores.documentInfo.setState({
    revision: 1,
    state: { id: "doc", readOnly: options.readOnly ?? false } as never,
  });
  stores.layerTree.setState({ revision: 1, rows: ROWS, byId: new Map(ROWS.map((r) => [r.id, r])) });
  const dispatched: Command[] = [];
  const client = {
    status: "ready",
    viewModels: stores,
    dispatch: vi.fn((command: Command) => {
      dispatched.push(command);
      return options.reject === true
        ? Promise.reject(new Error("rejected"))
        : Promise.resolve({ type: "CommandOutcome", created: [] });
    }),
  } as unknown as EngineClient;
  const services = { ...testServices(), client };
  registerAppCommands(services.commands);
  const ctx = testContext("editor", services);
  const select = (ids: string[]) => {
    stores.selection.setState({
      revision: stores.selection.getState().revision + 1,
      state: { ...emptySelection(ids), bounds: null },
    });
  };
  const run = (id: CommandId) => services.commands.runCommand(id, ctx);
  const enabled = (id: CommandId) => services.commands.getCommand(id)?.isEnabled(ctx) ?? false;
  const flush = () => new Promise((resolve) => setTimeout(resolve, 0));
  return { stores, dispatched, services, ctx, select, run, enabled, flush };
}

const LAYER_COMMANDS: CommandId[] = [
  "edit.duplicate",
  "edit.delete",
  "edit.rename",
  "arrange.bringToFront",
  "arrange.bringForward",
  "arrange.sendBackward",
  "arrange.sendToBack",
  "arrange.group",
  "arrange.ungroup",
  "arrange.toggleVisible",
  "arrange.toggleLocked",
];

test("t3 each command sends its engine command on the selection and announces it", async () => {
  const { dispatched, services, select, run, flush } = setup();
  select(["S", "P"]);
  const expected: [CommandId, Command, string][] = [
    ["edit.duplicate", { type: "Duplicate" }, "duplicated"],
    ["edit.delete", { type: "DeleteNodes" }, "deleted"],
    ["arrange.bringToFront", { type: "Reorder", to: { type: "Front" } }, "broughtToFront"],
    ["arrange.bringForward", { type: "Reorder", to: { type: "Forward" } }, "broughtForward"],
    ["arrange.sendBackward", { type: "Reorder", to: { type: "Backward" } }, "sentBackward"],
    ["arrange.sendToBack", { type: "Reorder", to: { type: "Back" } }, "sentToBack"],
    ["arrange.group", { type: "Group", name: "Group" }, "grouped"],
    ["arrange.toggleVisible", { type: "SetProps", patch: { visible: false } }, "hidden"],
    ["arrange.toggleLocked", { type: "SetProps", patch: { locked: true } }, "locked"],
  ];
  for (const [id, command, kind] of expected) {
    dispatched.length = 0;
    expect(run(id), id).toBe(true);
    expect(dispatched, id).toEqual([command]);
    await flush();
    expect(services.ui.getState().action, id).toMatchObject({ kind, count: 2 });
  }
  select(["G"]);
  dispatched.length = 0;
  expect(run("arrange.ungroup")).toBe(true);
  expect(dispatched).toEqual([{ type: "Ungroup" }]);
  await flush();
  expect(services.ui.getState().action).toMatchObject({ kind: "ungrouped", count: 1 });
});

test("t3 FR-27: hide or lock when any is visible or unlocked, else show or unlock all", () => {
  const { dispatched, select, run } = setup();
  select(["H", "P"]);
  run("arrange.toggleVisible");
  run("arrange.toggleLocked");
  select(["H"]);
  run("arrange.toggleVisible");
  run("arrange.toggleLocked");
  expect(dispatched).toEqual([
    { type: "SetProps", patch: { visible: false } },
    { type: "SetProps", patch: { locked: true } },
    { type: "SetProps", patch: { visible: true } },
    { type: "SetProps", patch: { locked: false } },
  ]);
});

test("t3 FR-29: the enabled rules", () => {
  const { select, enabled, run, dispatched } = setup();
  // No selection: nothing is enabled, and nothing runs.
  select([]);
  for (const id of LAYER_COMMANDS) expect(enabled(id), id).toBe(false);
  for (const id of LAYER_COMMANDS) expect(run(id), id).toBe(false);
  expect(dispatched).toEqual([]);
  // Rename needs exactly one node; Group no artboard; Ungroup only groups.
  select(["S", "P"]);
  expect(enabled("edit.rename")).toBe(false);
  expect(enabled("arrange.group")).toBe(true);
  expect(enabled("arrange.ungroup")).toBe(false);
  select(["A"]);
  expect(enabled("edit.rename")).toBe(true);
  expect(enabled("arrange.group")).toBe(false);
  expect(enabled("arrange.ungroup")).toBe(false);
  expect(enabled("edit.duplicate")).toBe(true);
  select(["G"]);
  expect(enabled("arrange.ungroup")).toBe(true);
  select(["G", "P"]);
  expect(enabled("arrange.ungroup")).toBe(false);
});

test("t3 FR-29, FR-37: a read-only document disables every layer command", () => {
  const { select, enabled } = setup({ readOnly: true });
  select(["G"]);
  for (const id of LAYER_COMMANDS) expect(enabled(id), id).toBe(false);
});

test("t3 FR-32: a rejected command announces nothing", async () => {
  const { services, select, run, flush } = setup({ reject: true });
  select(["P"]);
  expect(run("edit.delete")).toBe(true);
  await flush();
  expect(services.ui.getState().action).toBeNull();
});

test("t3 FR-28: Rename opens the layers panel and starts renaming the selected node", () => {
  const { services, select, run, dispatched } = setup();
  if (services.preferences.getState().panels.left.open) {
    services.preferences.getState().togglePanel("left");
  }
  select(["S"]);
  expect(run("edit.rename")).toBe(true);
  expect(services.preferences.getState().panels.left.open).toBe(true);
  expect(services.ui.getState().renaming).toBe("S");
  // The name is sent by the rename field when it is committed (FR-18), not by the command.
  expect(dispatched).toEqual([]);
});

test("t3 FR-26: the shortcuts, with the bracket keys by physical key", () => {
  const { services, ctx, select, dispatched } = setup();
  select(["P"]);
  const press = (init: KeyboardEventInit) =>
    handleShortcut(
      new KeyboardEvent("keydown", { bubbles: true, cancelable: true, ...init }),
      services.commands,
      ctx,
      false,
      document,
    );
  expect(press({ key: "d", ctrlKey: true })).toBe(true);
  expect(press({ key: "Delete" })).toBe(true);
  expect(press({ key: "Backspace" })).toBe(true);
  expect(press({ key: "}", code: "BracketRight", ctrlKey: true, shiftKey: true })).toBe(true);
  expect(press({ key: "]", code: "BracketRight", ctrlKey: true })).toBe(true);
  // A layout where the bracket key types another character still matches.
  expect(press({ key: "+", code: "BracketLeft", ctrlKey: true })).toBe(true);
  expect(press({ key: "{", code: "BracketLeft", ctrlKey: true, shiftKey: true })).toBe(true);
  expect(press({ key: "g", ctrlKey: true })).toBe(true);
  expect(press({ key: "H", ctrlKey: true, shiftKey: true })).toBe(true);
  expect(press({ key: "L", ctrlKey: true, shiftKey: true })).toBe(true);
  expect(dispatched.map((command) => command.type)).toEqual([
    "Duplicate",
    "DeleteNodes",
    "DeleteNodes",
    "Reorder",
    "Reorder",
    "Reorder",
    "Reorder",
    "Group",
    "SetProps",
    "SetProps",
  ]);
  expect(dispatched.slice(3, 7)).toEqual([
    { type: "Reorder", to: { type: "Front" } },
    { type: "Reorder", to: { type: "Forward" } },
    { type: "Reorder", to: { type: "Backward" } },
    { type: "Reorder", to: { type: "Back" } },
  ]);
  expect(press({ key: "F2" })).toBe(true);
  expect(services.ui.getState().renaming).toBe("P");
  services.ui.getState().setRenaming(null);

  // Suspended in text fields.
  dispatched.length = 0;
  const input = document.createElement("input");
  document.body.append(input);
  input.focus();
  for (const init of [
    { key: "Delete" },
    { key: "Backspace" },
    { key: "d", ctrlKey: true },
    { key: "F2" },
    { key: "g", ctrlKey: true },
  ]) {
    expect(press(init), init.key).toBe(false);
  }
  expect(dispatched).toEqual([]);
});

const flat = (menu: MenuSpec | undefined) =>
  menu?.items.map((item) => (typeof item === "string" ? item : item.submenu.id));

test("t3 FR-20, FR-31: the context menu, Edit and Arrange menus in order", () => {
  expect(flat(layersContextMenu)).toEqual([
    "edit.cut",
    "edit.copy",
    "edit.paste",
    "edit.pasteInPlace",
    "separator",
    "edit.rename",
    "edit.duplicate",
    "edit.delete",
    "separator",
    "arrange.group",
    "arrange.ungroup",
    "separator",
    "arrange.toggleVisible",
    "arrange.toggleLocked",
    "separator",
    "arrange.bringToFront",
    "arrange.bringForward",
    "arrange.sendBackward",
    "arrange.sendToBack",
  ]);
  // The Edit menu's order is SPEC-EDT-008 FR-34's (clipboard-commands.test.ts).
  expect(flat(appMenus.find((menu) => menu.id === "edit"))).toEqual(
    expect.arrayContaining(["edit.duplicate", "edit.delete", "edit.rename"]),
  );
  expect(flat(appMenus.find((menu) => menu.id === "arrange"))?.slice(0, 11)).toEqual([
    "arrange.bringToFront",
    "arrange.bringForward",
    "arrange.sendBackward",
    "arrange.sendToBack",
    "separator",
    "arrange.group",
    "arrange.ungroup",
    "separator",
    "arrange.toggleVisible",
    "arrange.toggleLocked",
    "separator",
  ]);
});

test("t3 FR-33: the announcement of each action", () => {
  const selection = { ...emptySelection(["a"]), bounds: null };
  const say = (kind: Parameters<typeof actionMessage>[0]["kind"], count = 1, name?: string) =>
    actionMessage({ kind, count, serial: 1, ...(name === undefined ? {} : { name }) }, selection);
  expect(say("duplicated", 2)).toBe("Duplicated 2 layers");
  expect(say("deleted")).toBe("Deleted layer");
  expect(say("grouped", 3)).toBe("Grouped 3 layers");
  expect(say("ungrouped")).toBe("Ungrouped");
  expect(say("hidden")).toBe("Hidden");
  expect(say("shown")).toBe("Shown");
  expect(say("locked")).toBe("Locked");
  expect(say("unlocked")).toBe("Unlocked");
  expect(say("broughtToFront")).toBe("Brought to front");
  expect(say("broughtForward")).toBe("Brought forward");
  expect(say("sentBackward")).toBe("Sent backward");
  expect(say("sentToBack")).toBe("Sent to back");
  expect(say("renamed", 1, "Title")).toBe("Renamed to Title");
});
