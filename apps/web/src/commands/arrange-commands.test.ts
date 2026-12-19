// @vitest-environment jsdom
// SPEC-EDT-007 T-14: the alignment and distribution commands, their state and reasons from
// the engine's `arrange`, their shortcuts, the Arrange submenu and the announcements.
import type { Command, EngineClient, SelectionState } from "@chromavel/engine-client";
import { emptySelection } from "@chromavel/engine-client";
import { afterEach, expect, test, vi } from "vitest";
import { createStore } from "zustand/vanilla";

import { catalog } from "../i18n/messages";
import { testContext, testServices } from "../test/services";
import { appMenus, registerAppCommands } from "./app-commands";
import { ALIGN_IDS, alignMenu, arrangeCommands, DISTRIBUTE_IDS } from "./arrange-commands";
import { handleShortcut, matchesShortcut } from "./shortcuts";

afterEach(() => {
  document.body.replaceChildren();
});

function setup(reject = false) {
  const dispatched: Command[] = [];
  const selection = createStore(() => ({ revision: 0, state: emptySelection() }));
  const documentInfo = createStore<{ revision: number; state: object | null }>(() => ({
    revision: 0,
    state: {},
  }));
  const client = {
    status: "ready",
    viewModels: { selection, documentInfo },
    dispatch: vi.fn((command: Command) => {
      dispatched.push(command);
      return reject
        ? Promise.reject(new Error("selection.too_few"))
        : Promise.resolve({ type: "CommandOutcome", created: [] });
    }),
  } as unknown as EngineClient;
  const services = { ...testServices(), client };
  registerAppCommands(services.commands);
  const ctx = testContext("editor", services);
  const select = (ids: string[], arrange: SelectionState["arrange"]) => {
    selection.setState({ revision: 1, state: { ...emptySelection(ids), arrange } });
  };
  return { services, ctx, dispatched, select, documentInfo };
}

test("t14 each command sends its engine command and announces it after the answer", async () => {
  const { services, ctx, dispatched, select } = setup();
  select(["a", "b", "c"], {});
  const ids = [...ALIGN_IDS, ...DISTRIBUTE_IDS];
  for (const id of ids) expect(services.commands.runCommand(id, ctx), id).toBe(true);
  expect(dispatched).toEqual([
    { type: "Align", alignment: "left" },
    { type: "Align", alignment: "horizontalCenter" },
    { type: "Align", alignment: "right" },
    { type: "Align", alignment: "top" },
    { type: "Align", alignment: "verticalMiddle" },
    { type: "Align", alignment: "bottom" },
    { type: "Distribute", axis: "horizontal" },
    { type: "Distribute", axis: "vertical" },
  ]);
  await Promise.resolve();
  await Promise.resolve();
  expect(services.ui.getState().action).toMatchObject({ kind: "distributedVertical" });
});

test("t14 no announcement after a rejection", async () => {
  const { services, ctx, select } = setup(true);
  select(["a", "b"], {});
  services.commands.runCommand("arrange.alignLeft", ctx);
  await Promise.resolve();
  await Promise.resolve();
  expect(services.ui.getState().action).toBeNull();
});

test("t14 the align and distribute commands share their state and reason from arrange", () => {
  const { services, ctx, select, documentInfo } = setup();
  const spec = (id: string) => {
    const found = services.commands.getCommand(id);
    if (found === undefined) throw new Error(id);
    return found;
  };
  // Empty selection: disabled.
  for (const id of [...ALIGN_IDS, ...DISTRIBUTE_IDS]) expect(spec(id).isEnabled(ctx)).toBe(false);

  select(["a", "b"], { distribute: "selection.too_few" });
  for (const id of ALIGN_IDS) {
    expect(spec(id).isEnabled(ctx)).toBe(true);
    expect(spec(id).disabledReason?.(ctx)).toBeNull();
  }
  for (const id of DISTRIBUTE_IDS) {
    expect(spec(id).isEnabled(ctx)).toBe(false);
    expect(spec(id).disabledReason?.(ctx)).toBe("Select three or more layers to distribute them.");
  }
  expect(services.commands.runCommand("arrange.distributeHorizontal", ctx)).toBe(false);

  select(["a"], { align: "selection.no_artboard", distribute: "selection.too_few" });
  expect(spec("arrange.alignTop").disabledReason?.(ctx)).toBe(
    "Select two or more layers, or a layer on an artboard, to align.",
  );
  select(["a", "b", "c"], { align: "session.read_only", distribute: "session.read_only" });
  expect(spec("arrange.alignTop").disabledReason?.(ctx)).toBe(
    "This design is open for viewing only.",
  );
  select(["a", "b", "c"], { align: "selection.locked", distribute: "selection.locked" });
  expect(spec("arrange.distributeVertical").disabledReason?.(ctx)).toBe(
    "Locked or hidden layers cannot be moved or resized.",
  );
  select(["a", "b", "c"], {
    align: "selection.mixed_pages",
    distribute: "selection.mixed_pages",
  });
  expect(spec("arrange.alignLeft").disabledReason?.(ctx)).toBe(
    "Layers on different pages cannot be aligned or distributed.",
  );

  // No document: disabled, with nothing to say.
  select(["a", "b", "c"], {});
  documentInfo.setState({ revision: 1, state: null });
  expect(spec("arrange.alignLeft").isEnabled(ctx)).toBe(false);
  expect(spec("arrange.alignLeft").disabledReason?.(ctx)).toBeNull();
});

test("t14 the shortcuts match Alt and the physical key, also on Apple keyboards", () => {
  const event = (init: KeyboardEventInit) => new KeyboardEvent("keydown", init);
  const left = arrangeCommands[0]?.defaultShortcut?.[0];
  const distribute = arrangeCommands[6]?.defaultShortcut?.[0];
  if (left === undefined || distribute === undefined) throw new Error("no shortcut");
  expect(matchesShortcut(event({ key: "a", code: "KeyA", altKey: true }), left, false)).toBe(true);
  // Alt+A types "å" on an Apple keyboard.
  expect(matchesShortcut(event({ key: "å", code: "KeyA", altKey: true }), left, true)).toBe(true);
  expect(matchesShortcut(event({ key: "a", code: "KeyA" }), left, false)).toBe(false);
  expect(
    matchesShortcut(event({ key: "a", code: "KeyA", altKey: true, ctrlKey: true }), left, false),
  ).toBe(false);
  expect(
    matchesShortcut(
      event({ key: "H", code: "KeyH", altKey: true, shiftKey: true }),
      distribute,
      false,
    ),
  ).toBe(true);
  expect(matchesShortcut(event({ key: "h", code: "KeyH", altKey: true }), distribute, false)).toBe(
    false,
  );
  expect(arrangeCommands.map((spec) => spec.defaultShortcut)).toEqual([
    [{ key: "a", code: "KeyA", alt: true }],
    [{ key: "h", code: "KeyH", alt: true }],
    [{ key: "d", code: "KeyD", alt: true }],
    [{ key: "w", code: "KeyW", alt: true }],
    [{ key: "v", code: "KeyV", alt: true }],
    [{ key: "s", code: "KeyS", alt: true }],
    [{ key: "h", code: "KeyH", alt: true, shift: true }],
    [{ key: "v", code: "KeyV", alt: true, shift: true }],
  ]);
});

test("t14 no two registry commands share a shortcut", () => {
  const { services } = setup();
  const seen = new Map<string, string>();
  for (const spec of services.commands.getCommands("editor")) {
    for (const shortcut of spec.defaultShortcut ?? []) {
      const signature = JSON.stringify([
        shortcut.code ?? shortcut.key.toLowerCase(),
        shortcut.mod ?? false,
        shortcut.shift ?? false,
        shortcut.alt ?? false,
      ]);
      expect(seen.get(signature), `${spec.id} and ${seen.get(signature) ?? ""}`).toBeUndefined();
      seen.set(signature, spec.id);
    }
  }
});

test("t14 the shortcuts run the command, and not while focus is in a text field", () => {
  const { services, ctx, dispatched, select } = setup();
  select(["a", "b"], { distribute: "selection.too_few" });
  const press = () => {
    const event = new KeyboardEvent("keydown", {
      key: "a",
      code: "KeyA",
      altKey: true,
      cancelable: true,
    });
    handleShortcut(event, services.commands, ctx, false, document);
    return event;
  };
  expect(press().defaultPrevented).toBe(true);
  expect(dispatched).toEqual([{ type: "Align", alignment: "left" }]);

  const input = document.createElement("input");
  document.body.append(input);
  input.focus();
  expect(press().defaultPrevented).toBe(false);
  expect(dispatched).toHaveLength(1);
});

test("t14 the Arrange submenu lists the align commands, a separator and the distribute commands", () => {
  const arrange = appMenus.find((menu) => menu.id === "arrange");
  expect(arrange?.items.at(-2)).toBe("separator");
  expect(arrange?.items.at(-1)).toEqual({ submenu: alignMenu });
  expect(alignMenu.items).toEqual([
    "arrange.alignLeft",
    "arrange.alignHorizontalCenter",
    "arrange.alignRight",
    "arrange.alignTop",
    "arrange.alignVerticalMiddle",
    "arrange.alignBottom",
    "separator",
    "arrange.distributeHorizontal",
    "arrange.distributeVertical",
  ]);
});

test("t14 every title, announcement and reason is in the catalog", () => {
  const keys = [
    "menu.arrange.align",
    "editor.arrange.toolbar",
    ...arrangeCommands.map((spec) => spec.titleKey),
    ...[
      "alignedLeft",
      "alignedHorizontalCenter",
      "alignedRight",
      "alignedTop",
      "alignedVerticalMiddle",
      "alignedBottom",
      "distributedHorizontal",
      "distributedVertical",
    ].map((kind) => `editor.action.${kind}`),
    ...["no_artboard", "too_few", "mixed_pages", "locked"].map((code) => `error.selection.${code}`),
    "error.session.read_only",
  ];
  for (const key of keys) expect(Object.hasOwn(catalog.source, key), key).toBe(true);
});
