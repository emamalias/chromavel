// @vitest-environment jsdom
// SPEC-IMG-001 T-25, the command's part: `view.showOriginal` is enabled for a selection of
// images only; its key held is one `SetComparePreview`, its release ends it, and so does the
// release of every held command (a lost window focus, a hidden page); it runs on a focused
// slider but not in a text field.
import {
  type Command,
  createViewModelStores,
  emptySelection,
  type EngineClient,
  type LayerRow,
} from "@chromavel/engine-client";
import { afterEach, expect, test, vi } from "vitest";

import { registerAppCommands } from "../commands/app-commands";
import { handleShortcut, handleShortcutRelease, releaseHeldCommands } from "../commands/shortcuts";
import { layerRow } from "../features/layers/test-rows";
import { testContext, testServices } from "../test/services";

afterEach(() => {
  document.body.replaceChildren();
});

function setup(selected: string[], rows: LayerRow[]) {
  const stores = createViewModelStores();
  stores.documentInfo.setState({ revision: 1, state: { id: "doc", readOnly: true } as never });
  stores.layerTree.setState({ revision: 1, rows, byId: new Map(rows.map((r) => [r.id, r])) });
  stores.selection.setState({
    revision: 1,
    state: { ...emptySelection(selected), bounds: null },
  });
  const dispatched: Command[] = [];
  const client = {
    status: "ready",
    viewModels: stores,
    dispatch: vi.fn((command: Command) => {
      dispatched.push(command);
      return Promise.resolve({ type: "CommandOutcome", created: [] });
    }),
  } as unknown as EngineClient;
  const services = { ...testServices(), client };
  registerAppCommands(services.commands);
  const ctx = testContext("editor", services);
  const event = (type: "keydown" | "keyup", init: KeyboardEventInit = {}) =>
    new KeyboardEvent(type, {
      key: "\\",
      code: "Backslash",
      bubbles: true,
      cancelable: true,
      ...init,
    });
  const down = (init?: KeyboardEventInit) =>
    handleShortcut(event("keydown", init), services.commands, ctx, false, document);
  const up = () => {
    handleShortcutRelease(event("keyup"), services.commands, ctx, false);
  };
  const previews = () => dispatched.filter((command) => command.type === "SetComparePreview");
  return { services, ctx, down, up, previews };
}

const ROWS = [layerRow("I1", 0, "image"), layerRow("I2", 0, "image"), layerRow("S", 0, "shape")];

test("t25 enabled for images only, also read-only", () => {
  for (const [ids, enabled] of [
    [["I1"], true],
    [["I1", "I2"], true],
    [["I1", "S"], false],
    [["S"], false],
    [[], false],
  ] as const) {
    const { services, ctx } = setup([...ids], ROWS);
    const command = services.commands.getCommand("view.showOriginal");
    expect(command?.isEnabled(ctx), ids.join()).toBe(enabled);
  }
});

test("t25 the held key starts the preview once and its release ends it", () => {
  const { services, down, up, previews } = setup(["I1"], ROWS);
  expect(down()).toBe(true);
  expect(down({ repeat: true })).toBe(true);
  expect(services.ui.getState().comparing).toBe(true);
  up();
  expect(services.ui.getState().comparing).toBe(false);
  expect(previews()).toEqual([
    { type: "SetComparePreview", showOriginal: true },
    { type: "SetComparePreview", showOriginal: false },
  ]);
  // A release with nothing held sends nothing.
  up();
  expect(previews()).toHaveLength(2);
});

test("t25 releasing the held commands (window blur, hidden page) ends it", () => {
  const { services, ctx, down, previews } = setup(["I1"], ROWS);
  down();
  releaseHeldCommands(services.commands, ctx);
  expect(services.ui.getState().comparing).toBe(false);
  expect(previews().at(-1)).toEqual({ type: "SetComparePreview", showOriginal: false });
});

test("t25 the key runs on a focused slider, not in a text field", () => {
  const { down, previews } = setup(["I1"], ROWS);
  const field = document.createElement("input");
  document.body.append(field);
  field.focus();
  expect(down()).toBe(false);
  expect(previews()).toEqual([]);
  const slider = document.createElement("input");
  slider.type = "range";
  document.body.append(slider);
  slider.focus();
  expect(down()).toBe(true);
  expect(previews()).toEqual([{ type: "SetComparePreview", showOriginal: true }]);
});
