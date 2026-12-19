// @vitest-environment jsdom
// SPEC-EDT-008 T-20: the canvas's context menu with a mock client. A secondary press sends
// `GetContextTarget` with the canvas point, then `Select` when the answer has `select`,
// then opens the menu at the anchor; from the keyboard no point is sent. The "Selection"
// and "Canvas" menus' items and order; disabled states from the registry; "Paste here"
// pastes at the context point; no menu during a pointer gesture or while a text is edited;
// an answer to an earlier request is dropped; closing returns focus to the canvas and
// clears the context point.
import {
  type Command,
  createViewModelStores,
  emptySelection,
  type EngineClient,
  type Query,
  type QueryResult,
} from "@chromavel/engine-client";
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { createRef } from "react";
import { afterEach, expect, test, vi } from "vitest";

import { ServicesContext } from "../app/services";
import { registerAppCommands } from "../commands/app-commands";
import { canvasMenu, canvasSelectionMenu } from "../commands/context-menus";
import type { MenuSpec } from "../commands/registry";
import { internalClipboard } from "../features/clipboard/system-clipboard";
import { testContext, testServices } from "../test/services";
import { CanvasContextMenu } from "./CanvasHost";

afterEach(() => {
  internalClipboard.clear();
});

type Answer = Extract<QueryResult, { type: "ContextTarget" }>;

function setup(options: { answers?: Promise<Answer>[]; selection?: string[] } = {}) {
  const stores = createViewModelStores();
  stores.documentInfo.setState({ revision: 1, state: { id: "doc", readOnly: false } as never });
  stores.selection.setState({
    revision: 1,
    state: { ...emptySelection(options.selection ?? []), bounds: null },
  });
  const queries: Query[] = [];
  const dispatched: Command[] = [];
  const answers = [...(options.answers ?? [])];
  const client = {
    status: "ready",
    viewModels: stores,
    query: vi.fn((query: Query) => {
      queries.push(query);
      return answers.shift() ?? Promise.resolve({ type: "ContextTarget", anchor: [5, 6] });
    }),
    dispatch: vi.fn((command: Command) => {
      dispatched.push(command);
      if (command.type === "Select") {
        stores.selection.setState({
          revision: stores.selection.getState().revision + 1,
          state: { ...emptySelection(command.ids), bounds: null },
        });
      }
      return Promise.resolve({ type: "CommandOutcome", created: [] });
    }),
  } as unknown as EngineClient;
  const services = { ...testServices(), client };
  registerAppCommands(services.commands);
  const ctx = testContext("editor", services);
  const layer = createRef<HTMLDivElement>();
  render(
    <ServicesContext value={services}>
      {/* eslint-disable-next-line jsx-a11y/no-noninteractive-tabindex */}
      <div ref={layer} tabIndex={0} role="application" aria-label="Canvas" />
      <CanvasContextMenu layer={layer} client={client} ctx={ctx} />
    </ServicesContext>,
  );
  const canvas = screen.getByRole("application", { name: "Canvas" });
  canvas.getBoundingClientRect = () => ({ left: 100, top: 50 }) as DOMRect;
  return { stores, services, queries, dispatched, canvas, user: userEvent.setup() };
}

function secondary(canvas: HTMLElement, x: number, y: number, buttons = 2): MouseEvent {
  const event = new MouseEvent("contextmenu", {
    bubbles: true,
    cancelable: true,
    button: 2,
    buttons,
    clientX: x,
    clientY: y,
  });
  act(() => {
    canvas.dispatchEvent(event);
  });
  return event;
}

function flat(menu: MenuSpec): string[] {
  return menu.items.map((item) => (typeof item === "object" ? item.submenu.id : item));
}

const tick = () => new Promise((resolve) => setTimeout(resolve, 0));

test("t20 a secondary press asks the engine, selects, and opens Selection at the anchor", async () => {
  const { queries, dispatched, canvas, services } = setup({
    answers: [Promise.resolve({ type: "ContextTarget", select: ["a"], anchor: [30, 40] })],
  });
  const event = secondary(canvas, 130, 90);
  expect(event.defaultPrevented).toBe(true);
  const menu = await screen.findByRole("menu", { name: "Selection" });
  expect(queries).toEqual([{ type: "GetContextTarget", canvas: [30, 40] }]);
  expect(dispatched).toEqual([{ type: "Select", ids: ["a"], mode: "Replace" }]);
  expect(services.ui.getState().contextPoint).toEqual([30, 40]);
  // Items and order; disabled states from the registry.
  const names = within(menu)
    .getAllByRole("menuitem")
    .map((item) => item.textContent);
  expect(names[0]).toMatch(/^Cut/);
  expect(names.at(-1)).toMatch(/^Align and distribute/);
  // Rename needs one selected row of the layer tree, which the mock has none of.
  const rename = within(menu).getByRole("menuitem", { name: /^Rename/ });
  expect(rename.getAttribute("aria-disabled")).toBe("true");
  expect(
    within(menu).getByRole("menuitem", { name: /^Copy/ }).getAttribute("aria-disabled"),
  ).toBeNull();
});

test("t20 nothing hit: the selection is cleared and the Canvas menu opens", async () => {
  const { dispatched, canvas } = setup({
    selection: ["a"],
    answers: [Promise.resolve({ type: "ContextTarget", select: [], anchor: [1, 2] })],
  });
  secondary(canvas, 101, 52);
  const menu = await screen.findByRole("menu", { name: "Canvas" });
  expect(dispatched).toEqual([{ type: "Select", ids: [], mode: "Replace" }]);
  expect(within(menu).getAllByRole("menuitem")[0]?.textContent).toMatch(/^Paste here/);
});

test("t20 the two menus' items and order (FR-48)", () => {
  expect(flat(canvasSelectionMenu)).toEqual([
    "edit.cut",
    "edit.copy",
    "edit.pasteHere",
    "edit.pasteInPlace",
    "edit.duplicate",
    "edit.delete",
    "separator",
    "edit.rename",
    "separator",
    "arrange.group",
    "arrange.ungroup",
    "separator",
    "arrange.bringToFront",
    "arrange.bringForward",
    "arrange.sendBackward",
    "arrange.sendToBack",
    "separator",
    "arrange.toggleVisible",
    "arrange.toggleLocked",
    "separator",
    "arrange.align",
  ]);
  expect(flat(canvasMenu)).toEqual([
    "edit.pasteHere",
    "edit.pasteInPlace",
    "separator",
    "edit.selectAll",
    "separator",
    "view.fitAll",
    "view.zoomTo100",
    "separator",
    "file.placeImage",
  ]);
});

test("t20 from the keyboard no point is sent, and the selection stays", async () => {
  const { queries, dispatched, canvas } = setup({ selection: ["a"] });
  act(() => {
    canvas.dispatchEvent(
      new MouseEvent("contextmenu", { bubbles: true, cancelable: true, button: 0 }),
    );
  });
  await screen.findByRole("menu", { name: "Selection" });
  expect(queries).toEqual([{ type: "GetContextTarget" }]);
  expect(dispatched).toEqual([]);
});

test("t20 Shift+F10 and the context-menu key open it; the browser's echo is ignored", async () => {
  const { queries, canvas } = setup({ selection: ["a"] });
  const key = new KeyboardEvent("keydown", {
    key: "F10",
    shiftKey: true,
    bubbles: true,
    cancelable: true,
  });
  act(() => {
    canvas.dispatchEvent(key);
    // The `contextmenu` event a browser may send for the same key.
    canvas.dispatchEvent(
      new MouseEvent("contextmenu", { bubbles: true, cancelable: true, button: 0 }),
    );
  });
  expect(key.defaultPrevented).toBe(true);
  await screen.findByRole("menu", { name: "Selection" });
  expect(queries).toEqual([{ type: "GetContextTarget" }]);
  for (const init of [
    { key: "ContextMenu" },
    { key: "F10", shiftKey: true, ctrlKey: true },
    { key: "F10" },
  ]) {
    const event = new KeyboardEvent("keydown", { ...init, bubbles: true, cancelable: true });
    act(() => {
      canvas.dispatchEvent(event);
    });
    expect(event.defaultPrevented, init.key).toBe(init.key === "ContextMenu");
  }
});

test("t20 Paste here pastes at the context point; closing returns focus and clears it", async () => {
  const { canvas, services, user, dispatched } = setup({
    answers: [Promise.resolve({ type: "ContextTarget", anchor: [7, 8] })],
  });
  Object.defineProperty(navigator, "clipboard", {
    configurable: true,
    value: { read: () => Promise.reject(new Error("refused")) },
  });
  internalClipboard.set({ bytes: new Uint8Array([1]), text: "x" });
  secondary(canvas, 107, 58);
  const menu = await screen.findByRole("menu", { name: "Canvas" });
  await user.click(within(menu).getByRole("menuitem", { name: /^Paste here/ }));
  await waitFor(() => {
    expect(dispatched).toContainEqual({
      type: "Paste",
      content: { type: "Fragment", bytes: new Uint8Array([1]) },
      placement: { type: "At", canvas: [7, 8] },
    });
  });
  expect(screen.queryByRole("menu")).toBeNull();
  expect(services.ui.getState().contextPoint).toBeNull();
  expect(document.activeElement).toBe(canvas);
  Object.defineProperty(navigator, "clipboard", { configurable: true, value: undefined });
});

test("t20 Escape closes without a command; focus returns to the canvas", async () => {
  const { canvas, services, user, dispatched } = setup();
  secondary(canvas, 100, 50);
  await screen.findByRole("menu", { name: "Canvas" });
  await user.keyboard("{Escape}");
  expect(screen.queryByRole("menu")).toBeNull();
  expect(services.ui.getState().contextPoint).toBeNull();
  expect(document.activeElement).toBe(canvas);
  expect(dispatched).toEqual([]);
});

test("t20 no menu during a pointer gesture or while a text is edited", async () => {
  const { stores, canvas, queries } = setup();
  secondary(canvas, 100, 50, 3);
  stores.tool.setState({
    revision: 2,
    state: {
      ...stores.tool.getState().state,
      textInput: {
        node: "t",
        name: "Text",
        content: "",
        anchor: 0,
        focus: 0,
        caret: [0, 0, 1, 10],
      },
    },
  });
  secondary(canvas, 100, 50);
  await tick();
  expect(queries).toEqual([]);
  expect(screen.queryByRole("menu")).toBeNull();
});

test("t20 an answer to an earlier request is dropped", async () => {
  let first!: (answer: Answer) => void;
  const { canvas } = setup({
    answers: [
      new Promise<Answer>((resolve) => {
        first = resolve;
      }),
      Promise.resolve({ type: "ContextTarget", select: [], anchor: [1, 1] }),
    ],
    selection: ["a"],
  });
  secondary(canvas, 100, 50);
  secondary(canvas, 101, 51);
  await screen.findByRole("menu", { name: "Canvas" });
  first({ type: "ContextTarget", anchor: [9, 9] });
  await tick();
  expect(screen.getAllByRole("menu")).toHaveLength(1);
  expect(screen.getByRole("menu").getAttribute("aria-label")).toBe("Canvas");
});
