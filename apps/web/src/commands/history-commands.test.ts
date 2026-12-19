// @vitest-environment jsdom
// Undo and Redo in the Edit menu (T-0146; SPEC-ENG-002 section 8, SPEC-EDT-008 FR-34,
// FR-36): titled with the step's label from the `History` view model, disabled without a
// step or in a read-only session, sending `Undo` and `Redo`, announced as "Undid: Move
// layer", with `Mod`+`Z` and `Mod`+`Shift`+`Z` suspended in text fields.
import {
  type Command,
  createViewModelStores,
  type EngineClient,
  type HistoryState,
} from "@chromavel/engine-client";
import { expect, test, vi } from "vitest";

import { actionMessage } from "../editor/selection-announcer";
import { testContext, testServices } from "../test/services";
import { registerAppCommands } from "./app-commands";
import { handleShortcut } from "./shortcuts";

function setup(history: Partial<HistoryState>, readOnly = false) {
  const stores = createViewModelStores();
  stores.documentInfo.setState({ revision: 1, state: { id: "doc", readOnly } as never });
  stores.history.setState({
    revision: 1,
    state: { canUndo: false, canRedo: false, lastStepUnrecorded: false, ...history },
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
  const spec = (id: string) => {
    const found = services.commands.getCommand(id);
    if (found === undefined) throw new Error(id);
    return found;
  };
  return { services, ctx, spec, dispatched };
}

const MOVE = { code: "command.move", params: { count: 1 } };
const flush = () => new Promise((resolve) => setTimeout(resolve, 0));

test("titles come from the history's labels; without a step the commands are disabled", () => {
  const { ctx, spec } = setup({ canUndo: true, undoLabel: MOVE });
  expect(spec("edit.undo").title?.(ctx)).toBe("Undo Move layer");
  expect(spec("edit.undo").isEnabled(ctx)).toBe(true);
  expect(spec("edit.redo").title?.(ctx)).toBe("Redo");
  expect(spec("edit.redo").isEnabled(ctx)).toBe(false);

  const readOnly = setup({ canUndo: true, undoLabel: MOVE }, true);
  expect(readOnly.spec("edit.undo").isEnabled(readOnly.ctx)).toBe(false);
});

test("running sends Undo or Redo and announces the step", async () => {
  const { services, ctx, dispatched } = setup({
    canUndo: true,
    canRedo: true,
    undoLabel: MOVE,
    redoLabel: { code: "command.move", params: { count: 2 } },
  });
  const selection = createViewModelStores().selection.getState().state;
  const announced = () => {
    const action = services.ui.getState().action;
    return action === null ? null : actionMessage(action, selection);
  };
  services.commands.runCommand("edit.undo", ctx);
  await flush();
  expect(dispatched).toEqual([{ type: "Undo" }]);
  expect(announced()).toBe("Undid: Move layer");

  services.commands.runCommand("edit.redo", ctx);
  await flush();
  expect(dispatched.at(-1)).toEqual({ type: "Redo" });
  expect(announced()).toBe("Redid: Move 2 layers");
  expect(actionMessage({ kind: "undid", count: 1, serial: 1 }, selection)).toBe("Undone");
});

test("Mod+Z and Mod+Shift+Z, suspended in text fields", () => {
  const { services, ctx, dispatched } = setup({ canUndo: true, canRedo: true });
  const press = (init: KeyboardEventInit) =>
    handleShortcut(
      new KeyboardEvent("keydown", { cancelable: true, ...init }),
      services.commands,
      ctx,
      false,
      document,
    );
  expect(press({ key: "z", ctrlKey: true })).toBe(true);
  expect(press({ key: "Z", ctrlKey: true, shiftKey: true })).toBe(true);
  expect(dispatched).toEqual([{ type: "Undo" }, { type: "Redo" }]);

  const input = document.createElement("input");
  document.body.append(input);
  input.focus();
  expect(press({ key: "z", ctrlKey: true })).toBe(false);
  input.remove();
});
