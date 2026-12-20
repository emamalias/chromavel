// @vitest-environment jsdom
// SPEC-IMG-001 T-25, the panel's part, with a mock engine client and made-up grouped sets
// (TR-16: nothing here names a real adjustment): the grouped section and its sets, the
// changed indicator, the resets, the slider's key runs, Escape, Home and double-click, the
// compare button, the unknown list, the `adjust.off` note, read-only, and the value text.
import {
  type Command,
  createViewModelStores,
  emptySelection,
  type EngineClient,
  type ParamSchema,
  type ParamValue,
  type SelectionState,
} from "@chromavel/engine-client";
import { STEP_BURST_MS } from "@chromavel/ui";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, test, vi } from "vitest";

import { ServicesContext } from "../../app/services";
import { testServices } from "../../test/services";
import { PropertiesPanel, valueText } from "./PropertiesPanel";

const slider = (min: number, max: number, unit: "stops" | "percent" | "degrees") =>
  ({ type: "number", min, max, step: 1, precision: 2, unit, slider: true }) as const;

const SCHEMAS: ParamSchema[] = [
  {
    id: "test.plain",
    params: [
      { id: "test.plain.size", kind: { ...slider(0, 10, "percent"), slider: false }, wide: false },
    ],
  },
  {
    id: "test.one",
    group: "testgroup",
    params: [{ id: "test.one.amount", kind: slider(-100, 100, "stops"), wide: true, default: 0 }],
  },
  {
    id: "test.two",
    group: "testgroup",
    params: [
      { id: "test.two.a", kind: slider(-100, 100, "degrees"), wide: true, default: 0 },
      { id: "test.two.b", kind: slider(0, 100, "percent"), wide: true, default: 50 },
    ],
  },
];

const DEFAULTS: Record<string, ParamValue> = {
  "test.plain.size": 3,
  "test.one.amount": 0,
  "test.two.a": 0,
  "test.two.b": 50,
};

function selection(
  values: Record<string, ParamValue> = DEFAULTS,
  extra: Partial<SelectionState> = {},
): SelectionState {
  return {
    ...emptySelection(["n1"]),
    bounds: null,
    schemas: ["test.plain", "test.one", "test.two"],
    common: values,
    ...extra,
  };
}

async function setup({ readOnly = false, state = selection() } = {}) {
  const stores = createViewModelStores();
  stores.documentInfo.setState({ revision: 1, state: { id: "doc", readOnly } as never });
  stores.selection.setState({ revision: 1, state });
  const dispatched: Command[] = [];
  const client = {
    status: "ready",
    viewModels: stores,
    dispatch: vi.fn((command: Command) => {
      dispatched.push(command);
      return Promise.resolve({ type: "CommandOutcome", created: [] });
    }),
    query: vi.fn(() => Promise.resolve({ type: "ParamSchemas", schemas: SCHEMAS })),
  } as unknown as EngineClient;
  const services = { ...testServices(), client };
  render(
    <ServicesContext value={services}>
      <PropertiesPanel client={client} />
    </ServicesContext>,
  );
  await flush();
  return { stores, dispatched, services };
}

async function flush() {
  await act(async () => {
    await Promise.resolve();
  });
}

afterEach(() => {
  vi.useRealTimers();
});

const range = (name: string) => screen.getByRole<HTMLInputElement>("slider", { name });
const spin = (name: string) => screen.getByRole<HTMLInputElement>("spinbutton", { name });

/** Whether the control's `aria-describedby` names an element with this text. */
function describedAs(element: Element, text: string): boolean {
  const ids = (element.getAttribute("aria-describedby") ?? "").split(/\s+/);
  return ids.some((id) => id !== "" && document.getElementById(id)?.textContent === text);
}

test("t25 a group's sets share one section; a subheading only for a set of several", async () => {
  await setup();
  const headings = screen.getAllByRole("heading", { level: 3 }).map((h) => h.textContent);
  expect(headings).toEqual(["test.plain", "testgroup"]);
  const one = screen.getByRole("group", { name: "test.one" });
  const two = screen.getByRole("group", { name: "test.two" });
  expect(within(one).queryByRole("heading")).toBeNull();
  expect(within(two).getByRole("heading", { level: 4 }).textContent).toBe("test.two");
  expect(within(one).getByRole("slider", { name: "test.one.amount" })).toBeDefined();
  expect(within(two).getAllByRole("slider")).toHaveLength(2);
  // The ungrouped set has no group actions.
  const plain = screen.getByRole("region", { name: "test.plain" });
  expect(within(plain).queryByRole("button", { name: "Reset all" })).toBeNull();
  // The slider reads its value in words.
  expect(range("test.one.amount").getAttribute("aria-valuetext")).toBe("0 stops");
});

// The description is on the field, which comes before the slider in the focus order (on the
// slider, whose label is hidden, axe would take it for its only label).
test("t25 the changed indicator, described as changed, only away from the default or mixed", async () => {
  const { stores } = await setup({ state: selection({ ...DEFAULTS, "test.one.amount": 12 }) });
  expect(describedAs(spin("test.one.amount"), "Changed from default")).toBe(true);
  expect(range("test.one.amount").getAttribute("aria-valuetext")).toBe("plus 12 stops");
  expect(describedAs(spin("test.two.a"), "Changed from default")).toBe(false);
  expect(describedAs(spin("test.two.b"), "Changed from default")).toBe(false);
  const values = { ...DEFAULTS };
  delete values["test.two.b"];
  act(() => {
    stores.selection.setState({
      revision: 2,
      state: selection(values, { ids: ["n1", "n2"], mixed: ["test.two.b"] }),
    });
  });
  await new Promise((resolve) => setTimeout(resolve, 150));
  expect(describedAs(spin("test.two.b"), "Changed from default")).toBe(true);
  expect(describedAs(spin("test.one.amount"), "Changed from default")).toBe(false);
});

test("t25 resets: per set and all, unavailable at the defaults but focusable", async () => {
  const user = userEvent.setup();
  const { dispatched, services } = await setup({
    state: selection({ ...DEFAULTS, "test.one.amount": 12 }),
  });
  const resetTwo = screen.getByRole("button", { name: "Reset test.two" });
  expect(resetTwo.getAttribute("aria-disabled")).toBe("true");
  expect(resetTwo.hasAttribute("disabled")).toBe(false);
  await user.click(resetTwo);
  expect(dispatched).toEqual([]);
  await user.click(screen.getByRole("button", { name: "Reset test.one" }));
  await flush();
  expect(dispatched).toEqual([{ type: "ResetAdjustments", adjustment: "test.one" }]);
  expect(services.ui.getState().action).toMatchObject({ kind: "adjustReset" });
  await user.click(screen.getByRole("button", { name: "Reset all" }));
  await flush();
  expect(dispatched.at(-1)).toEqual({ type: "ResetAdjustments" });
  expect(services.ui.getState().action).toMatchObject({ kind: "adjustResetAll" });
});

test("t25 Reset all is unavailable when nothing changed", async () => {
  const user = userEvent.setup();
  const { dispatched } = await setup();
  const all = screen.getByRole("button", { name: "Reset all" });
  expect(all.getAttribute("aria-disabled")).toBe("true");
  await user.click(all);
  expect(dispatched).toEqual([]);
});

test("t25 a run of key steps is one interaction, committed after the pause", async () => {
  const { dispatched } = await setup();
  vi.useFakeTimers();
  const amount = range("test.one.amount");
  act(() => {
    amount.focus();
  });
  fireEvent.keyDown(amount, { key: "ArrowRight" });
  fireEvent.keyUp(amount, { key: "ArrowRight" });
  fireEvent.keyDown(amount, { key: "ArrowRight" });
  fireEvent.keyUp(amount, { key: "ArrowRight" });
  act(() => {
    vi.advanceTimersByTime(STEP_BURST_MS - 10);
  });
  expect(dispatched.some((command) => command.type === "CommitInteraction")).toBe(false);
  act(() => {
    vi.advanceTimersByTime(20);
  });
  const [begin] = dispatched;
  const interaction = begin?.type === "BeginInteraction" ? begin.interaction : -1;
  expect(dispatched).toEqual([
    { type: "BeginInteraction", interaction },
    { type: "SetParam", param: "test.one.amount", value: 1, interaction },
    { type: "SetParam", param: "test.one.amount", value: 2, interaction },
    { type: "CommitInteraction", interaction },
  ]);
});

test("t25 Escape cancels a run of key steps; leaving the slider commits one", async () => {
  const { dispatched } = await setup();
  vi.useFakeTimers();
  const amount = range("test.one.amount");
  act(() => {
    amount.focus();
  });
  fireEvent.keyDown(amount, { key: "ArrowRight" });
  fireEvent.keyDown(amount, { key: "Escape" });
  fireEvent.keyDown(amount, { key: "ArrowLeft" });
  fireEvent.blur(amount);
  expect(dispatched.map((command) => command.type)).toEqual([
    "BeginInteraction",
    "SetParam",
    "CancelInteraction",
    "BeginInteraction",
    "SetParam",
    "CommitInteraction",
  ]);
});

test("t25 Home and a double-click on the thumb send one SetParam of the default", async () => {
  const user = userEvent.setup();
  const { dispatched } = await setup({
    state: selection({ ...DEFAULTS, "test.one.amount": 12, "test.two.b": 80 }),
  });
  act(() => {
    range("test.one.amount").focus();
  });
  await user.keyboard("{Home}");
  expect(dispatched).toEqual([{ type: "SetParam", param: "test.one.amount", value: 0 }]);
  const thumb = range("test.two.b").closest("[class*='thumb']");
  if (thumb === null) throw new Error("no thumb");
  await user.dblClick(thumb);
  expect(dispatched.filter((command) => command.type !== "SetParam")).toEqual([]);
  expect(dispatched.at(-1)).toEqual({ type: "SetParam", param: "test.two.b", value: 50 });
  // At the default, Home sends nothing.
  act(() => {
    range("test.two.a").focus();
  });
  await user.keyboard("{Home}");
  expect(dispatched).toHaveLength(2);
});

test("t25 the compare button holds the preview while pressed, once, and on blur releases", async () => {
  const user = userEvent.setup();
  const { dispatched, services } = await setup();
  const compare = screen.getByRole("button", { name: "Hold to compare" });
  expect(compare.getAttribute("aria-pressed")).toBe("false");
  await user.pointer({ keys: "[MouseLeft>]", target: compare });
  await flush();
  expect(compare.getAttribute("aria-pressed")).toBe("true");
  expect(services.ui.getState().action).toMatchObject({ kind: "compareOn" });
  await user.pointer({ keys: "[/MouseLeft]", target: compare });
  await flush();
  expect(compare.getAttribute("aria-pressed")).toBe("false");
  expect(services.ui.getState().action).toMatchObject({ kind: "compareOff" });
  // Space held repeats key-downs: one start; the release ends it.
  act(() => {
    compare.focus();
  });
  fireEvent.keyDown(compare, { key: " " });
  fireEvent.keyDown(compare, { key: " ", repeat: true });
  await flush();
  expect(compare.getAttribute("aria-pressed")).toBe("true");
  fireEvent.keyUp(compare, { key: " " });
  await flush();
  // Enter held, then focus leaves.
  fireEvent.keyDown(compare, { key: "Enter" });
  await flush();
  expect(compare.getAttribute("aria-pressed")).toBe("true");
  await user.tab();
  await flush();
  expect(compare.getAttribute("aria-pressed")).toBe("false");
  const previews = dispatched.filter((command) => command.type === "SetComparePreview");
  expect(previews).toEqual([
    { type: "SetComparePreview", showOriginal: true },
    { type: "SetComparePreview", showOriginal: false },
    { type: "SetComparePreview", showOriginal: true },
    { type: "SetComparePreview", showOriginal: false },
    { type: "SetComparePreview", showOriginal: true },
    { type: "SetComparePreview", showOriginal: false },
  ]);
  // No context menu on it.
  const menu = new MouseEvent("contextmenu", { bubbles: true, cancelable: true });
  compare.dispatchEvent(menu);
  expect(menu.defaultPrevented).toBe(true);
});

test("t25 the unknown list removes an entry by its ID", async () => {
  const user = userEvent.setup();
  const { dispatched } = await setup({
    state: selection(DEFAULTS, { unknownAdjustments: ["vendor.future"] }),
  });
  const list = screen.getByRole("list", { name: "Unavailable adjustments" });
  expect(within(list).getByText("vendor.future")).toBeDefined();
  await user.click(
    within(list).getByRole("button", { name: "Remove unavailable adjustment vendor.future" }),
  );
  expect(dispatched).toEqual([{ type: "RemoveAdjustment", at: { id: "vendor.future" } }]);
});

test("t25 the note of a turned-off adjustment shows under its control", async () => {
  await setup({
    state: selection(DEFAULTS, { notes: { "test.one.amount": { code: "adjust.off" } } }),
  });
  const group = screen.getByRole("group", { name: "test.one" });
  expect(
    within(group).getByText("This adjustment is turned off. Changing a value turns it on."),
  ).toBeDefined();
});

test("t25 read-only disables every control and reset; compare still works", async () => {
  const { dispatched } = await setup({
    readOnly: true,
    state: selection(
      { ...DEFAULTS, "test.one.amount": 12 },
      { unknownAdjustments: ["vendor.future"] },
    ),
  });
  expect(range("test.one.amount").disabled).toBe(true);
  expect(screen.getByRole("button", { name: "Reset test.one" }).hasAttribute("disabled")).toBe(
    true,
  );
  expect(screen.getByRole("button", { name: "Reset all" }).hasAttribute("disabled")).toBe(true);
  expect(
    screen
      .getByRole("button", { name: "Remove unavailable adjustment vendor.future" })
      .hasAttribute("disabled"),
  ).toBe(true);
  const compare = screen.getByRole("button", { name: "Hold to compare" });
  expect(compare.hasAttribute("disabled")).toBe(false);
  fireEvent.pointerDown(compare, { pointerId: 1, pointerType: "mouse", button: 0 });
  await flush();
  expect(dispatched).toEqual([{ type: "SetComparePreview", showOriginal: true }]);
});

test("t25 value text: the sign as a word where the range is signed, the unit in words", () => {
  const kind = (unit: "none" | "length" | "stops" | "degrees" | "percent", min = -100) =>
    ({ type: "number", min, max: 100, step: 1, precision: 2, unit, slider: true }) as const;
  expect(valueText(kind("stops"), 1.5, false)).toBe("plus 1.5 stops");
  expect(valueText(kind("stops"), -1, false)).toBe("minus 1 stop");
  expect(valueText(kind("stops"), 0, false)).toBe("0 stops");
  expect(valueText(kind("degrees"), -30, false)).toBe("minus 30 degrees");
  expect(valueText(kind("degrees"), 1, false)).toBe("plus 1 degree");
  expect(valueText(kind("percent"), 25, false)).toBe("plus 25 percent");
  expect(valueText(kind("percent", 0), 25, false)).toBe("25 percent");
  expect(valueText(kind("none"), -0.25, false)).toBe("minus 0.25");
  expect(valueText(kind("length", 0), 12, false)).toBe("12");
  expect(valueText(kind("stops"), null, true)).toBe("Mixed");
});

test("t25 the slider is not mounted again when its value leaves the default", async () => {
  const { stores } = await setup();
  const before = range("test.one.amount");
  act(() => {
    before.focus();
  });
  act(() => {
    stores.selection.setState({
      revision: 2,
      state: selection({ ...DEFAULTS, "test.one.amount": 3 }),
    });
  });
  await new Promise((resolve) => setTimeout(resolve, 150));
  expect(describedAs(spin("test.one.amount"), "Changed from default")).toBe(true);
  expect(range("test.one.amount")).toBe(before);
  expect(document.activeElement).toBe(before);
});
