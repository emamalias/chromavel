// @vitest-environment jsdom
// SPEC-EDT-006 T-13 – T-16 with a mock engine client: the test fills the view-model stores,
// `GetParamSchemas` answers with the schemas below, and `dispatch` records commands (and
// fails those the test names). T-13: sections from schemas. T-14: mixed values. T-15: the
// edit protocol. T-16: throttled values and render counts.
import {
  type Command,
  createViewModelStores,
  emptySelection,
  type EngineClient,
  type EngineError,
  EngineRequestError,
  type ParamSchema,
  type ParamValue,
  type SelectionState,
  type ViewModelStores,
} from "@chromavel/engine-client";
import { STEP_BURST_MS, toastQueue } from "@chromavel/ui";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, test, vi } from "vitest";

import { ServicesContext } from "../../app/services";
import { testServices } from "../../test/services";
import { ControlRenderProbe, PropertiesPanel } from "./PropertiesPanel";
import { VALUE_INTERVAL_MS } from "./selection";

const P = "chromavel.props.";

/** A made-up set with one control of each kind, and the layout set's position. */
const SCHEMAS: ParamSchema[] = [
  {
    id: `${P}layout`,
    params: [
      {
        id: `${P}layout.x`,
        kind: {
          type: "number",
          min: -1e9,
          max: 1e9,
          step: 1,
          precision: 2,
          unit: "length",
          slider: false,
        },
        wide: false,
      },
    ],
  },
  {
    id: "test.box",
    switch: "test.on",
    params: [
      { id: "test.on", kind: { type: "toggle" }, wide: false },
      {
        id: "test.size",
        kind: {
          type: "number",
          min: 0,
          max: 100,
          step: 1,
          precision: 0,
          unit: "length",
          slider: false,
        },
        wide: false,
      },
      {
        id: "test.alpha",
        kind: {
          type: "number",
          min: 0,
          max: 100,
          step: 1,
          precision: 0,
          unit: "percent",
          slider: true,
        },
        wide: true,
      },
      { id: "test.tint", kind: { type: "color", alpha: false }, wide: true },
      { id: "test.mode", kind: { type: "choice", choices: ["a", "b"] }, wide: false },
      { id: "test.font", kind: { type: "choice", choices: [] }, wide: false },
      { id: "test.flag", kind: { type: "toggle" }, wide: false },
      { id: "test.future", kind: { type: "gradient" } as never, wide: false },
    ],
  },
];

const BOX_VALUES: Record<string, ParamValue> = {
  [`${P}layout.x`]: 10,
  "test.on": true,
  "test.size": 40,
  "test.alpha": 50,
  "test.tint": [1, 0, 0, 1],
  "test.mode": "a",
  "test.font": "Inter",
  "test.flag": false,
};

function selection(
  ids: string[],
  values: Record<string, ParamValue> = BOX_VALUES,
  extra: Partial<SelectionState> = {},
): SelectionState {
  return {
    ...emptySelection(ids),
    bounds: null,
    schemas: [`${P}layout`, "test.unknown", "test.box"],
    common: values,
    ...extra,
  };
}

function setSelection(stores: ViewModelStores, state: SelectionState) {
  const { revision } = stores.selection.getState();
  act(() => {
    stores.selection.setState({ revision: revision + 1, state });
  });
}

interface Setup {
  readOnly?: boolean;
  state?: SelectionState;
  /** Commands for which this returns an error fail with it. */
  fail?: (command: Command) => EngineError | null;
}

async function setup({ readOnly = false, state = selection(["n1"]), fail }: Setup = {}) {
  const stores = createViewModelStores();
  stores.documentInfo.setState({ revision: 1, state: { id: "doc", readOnly } as never });
  stores.selection.setState({ revision: 1, state });
  const dispatched: Command[] = [];
  const client = {
    status: "ready",
    viewModels: stores,
    dispatch: vi.fn((command: Command) => {
      dispatched.push(command);
      const error = fail?.(command) ?? null;
      return error === null
        ? Promise.resolve({ type: "CommandOutcome", created: [] })
        : Promise.reject(new EngineRequestError(error));
    }),
    query: vi.fn(() => Promise.resolve({ type: "ParamSchemas", schemas: SCHEMAS })),
  } as unknown as EngineClient;
  const services = { ...testServices(), client };
  const renders: string[] = [];
  const view = render(
    <ServicesContext value={services}>
      <ControlRenderProbe value={(param) => renders.push(param)}>
        <PropertiesPanel client={client} />
      </ControlRenderProbe>
    </ServicesContext>,
  );
  // The schemas arrive.
  await act(async () => {
    await Promise.resolve();
  });
  return { stores, dispatched, services, renders, view, client };
}

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
  for (const toast of toastQueue.visibleToasts) toastQueue.close(toast.key);
});

const spin = (name: string) => screen.getByRole<HTMLInputElement>("spinbutton", { name });

async function flush() {
  await act(async () => {
    await Promise.resolve();
  });
}

test("t13 sections and controls come from the schemas, in the order of `schemas`", async () => {
  await setup();
  const headings = screen.getAllByRole("heading", { level: 3 }).map((h) => h.textContent);
  // The built-in set by its catalog message, the made-up one by its ID; the unknown is skipped.
  expect(headings).toEqual(["Layout", "test.box"]);
  expect(spin("X position").value).toBe("10");
  expect(spin("test.size").value).toBe("40");
  expect(spin("test.alpha").value).toBe("50%");
  expect(screen.getByRole("slider", { name: "test.alpha" })).toBeDefined();
  expect(screen.getByRole("button", { name: "test.tint, #FF0000" })).toBeDefined();
  expect(screen.getByRole("checkbox", { name: "test.flag" })).toBeDefined();
  // The switch sits in its section's heading.
  const heading = screen.getByRole("heading", { name: "test.box" }).parentElement;
  expect(heading).not.toBeNull();
  if (heading !== null) {
    expect(within(heading).getByRole("checkbox", { name: "test.on" })).toBeDefined();
  }
  // The unknown kind is skipped.
  expect(screen.queryByText("test.future")).toBeNull();
});

test("t13 no value disables a control; choices from the schema and from `choices`; a note", async () => {
  const user = userEvent.setup();
  const values = { ...BOX_VALUES };
  delete values["test.size"];
  await setup({
    state: selection(["n1"], values, {
      choices: { "test.font": ["Inter", "Roboto"] },
      notes: { "test.font": { code: "font.substituted", params: { family: "Inter" } } },
    }),
  });
  expect(spin("test.size").disabled).toBe(true);
  expect(spin("test.size").value).toBe("");
  const note = screen.getByText("Missing font. Shown in Inter.");
  const font = screen.getByRole("button", { name: /test\.font/ });
  const described = document.querySelector(`[aria-describedby~="${note.id}"]`);
  expect(described).not.toBeNull();
  await user.click(screen.getByRole("button", { name: /test\.mode/ }));
  expect(screen.getAllByRole("option").map((o) => o.textContent)).toEqual(["a", "b"]);
  await user.keyboard("{Escape}");
  await user.click(font);
  expect(screen.getAllByRole("option").map((o) => o.textContent)).toEqual(["Inter", "Roboto"]);
});

test("t13 the empty state, with no document or no selection, and read-only", async () => {
  const { stores } = await setup({ state: selection([]) });
  expect(screen.getByText("Select a layer to see its properties.")).toBeDefined();
  setSelection(stores, selection(["n1"]));
  expect(screen.queryByText("Select a layer to see its properties.")).toBeNull();
  act(() => {
    stores.documentInfo.setState({ revision: 2, state: null });
  });
  expect(screen.getByText("Select a layer to see its properties.")).toBeDefined();
  act(() => {
    stores.documentInfo.setState({ revision: 3, state: { id: "doc", readOnly: true } as never });
  });
  expect(spin("X position").disabled).toBe(true);
  expect(screen.getByRole<HTMLInputElement>("checkbox", { name: "test.flag" }).disabled).toBe(true);
  expect(screen.getByRole("button", { name: "test.tint, #FF0000" }).hasAttribute("disabled")).toBe(
    true,
  );
});

test("t14 each kind shows the mixed state; an edit gives every target the value", async () => {
  const user = userEvent.setup();
  const mixed = ["test.size", "test.tint", "test.mode", "test.flag"];
  const values = Object.fromEntries(
    Object.entries(BOX_VALUES).filter(([id]) => !mixed.includes(id)),
  );
  const { dispatched } = await setup({
    state: selection(["n1", "n2"], values, {
      mixed,
    }),
  });
  const size = spin("test.size");
  expect(size.placeholder).toBe("Mixed");
  expect(screen.getByRole("button", { name: "test.tint, Mixed" })).toBeDefined();
  const flag = screen.getByRole<HTMLInputElement>("checkbox", { name: "test.flag" });
  expect(flag.indeterminate).toBe(true);
  expect(screen.getByRole("button", { name: /test\.mode/ }).textContent).toContain("Mixed");

  await user.click(size);
  await user.keyboard("12{Enter}");
  await user.click(flag);
  const [hex] = screen.getAllByRole("textbox", { name: "test.tint hex code" });
  if (hex === undefined) throw new Error("no hex field");
  await user.click(hex);
  await user.keyboard("#00ff00{Enter}");
  await user.click(screen.getByRole("button", { name: /test\.mode/ }));
  await user.click(screen.getByRole("option", { name: "b" }));
  expect(dispatched).toEqual([
    { type: "SetParam", param: "test.size", value: 12 },
    { type: "SetParam", param: "test.flag", value: true },
    { type: "SetParam", param: "test.tint", value: [0, 1, 0, 1] },
    { type: "SetParam", param: "test.mode", value: "b" },
  ]);
});

test("t15 a typed value is one SetParam; the field then shows the store's value", async () => {
  const user = userEvent.setup();
  const { dispatched, stores } = await setup();
  const x = spin("X position");
  await user.click(x);
  await user.keyboard("120+16{Enter}");
  expect(dispatched).toEqual([{ type: "SetParam", param: `${P}layout.x`, value: 136 }]);
  // The engine reports another value: the field shows it.
  setSelection(stores, selection(["n1"], { ...BOX_VALUES, [`${P}layout.x`]: 130 }));
  await user.tab();
  await new Promise((resolve) => setTimeout(resolve, VALUE_INTERVAL_MS + 20));
  expect(x.value).toBe("130");
});

test("t15 a stepping burst is one interaction that patches do not move", async () => {
  const { dispatched, stores } = await setup();
  vi.useFakeTimers();
  const x = spin("X position");
  fireEvent.keyDown(x, { key: "ArrowUp" });
  fireEvent.keyDown(x, { key: "ArrowUp" });
  // A patch during the interaction does not move the draft.
  setSelection(stores, selection(["n1"], { ...BOX_VALUES, [`${P}layout.x`]: 11 }));
  act(() => {
    vi.advanceTimersByTime(VALUE_INTERVAL_MS);
  });
  expect(x.value).toBe("12");
  act(() => {
    vi.advanceTimersByTime(STEP_BURST_MS);
  });
  const [begin] = dispatched;
  const interaction = begin?.type === "BeginInteraction" ? begin.interaction : -1;
  expect(dispatched).toEqual([
    { type: "BeginInteraction", interaction },
    { type: "SetParam", param: `${P}layout.x`, value: 11, interaction },
    { type: "SetParam", param: `${P}layout.x`, value: 12, interaction },
    { type: "CommitInteraction", interaction },
  ]);
  expect(x.value).toBe("11");
});

test("t15 a scrub, and Escape that cancels it", async () => {
  const { dispatched } = await setup();
  const label = screen.getByText("X");
  vi.stubGlobal("requestAnimationFrame", (callback: FrameRequestCallback) => {
    callback(0);
    return 1;
  });
  fireEvent.pointerDown(label, { button: 0, pointerId: 1, clientX: 0 });
  fireEvent.pointerMove(label, { pointerId: 1, clientX: 20 });
  fireEvent.pointerUp(label, { pointerId: 1, clientX: 20 });
  fireEvent.pointerDown(label, { button: 0, pointerId: 2, clientX: 0 });
  fireEvent.pointerMove(label, { pointerId: 2, clientX: 30 });
  fireEvent.keyDown(window, { key: "Escape" });
  expect(dispatched.map((command) => command.type)).toEqual([
    "BeginInteraction",
    "SetParam",
    "CommitInteraction",
    "BeginInteraction",
    "SetParam",
    "CancelInteraction",
  ]);
  expect(dispatched[1]).toMatchObject({ value: 30 });
  expect(dispatched[4]).toMatchObject({ value: 40 });
});

test("t15 a rejected edit raises its toast; an interaction the engine ended ends silently", async () => {
  const user = userEvent.setup();
  const { dispatched } = await setup({
    fail: (command) => {
      if (command.type === "SetParam" && command.interaction === undefined) {
        return { code: "selection.locked" } as EngineError;
      }
      if (command.type === "SetParam") return { code: "session.no_interaction" } as EngineError;
      return null;
    },
  });
  const x = spin("X position");
  await user.click(x);
  await user.keyboard("50{Enter}");
  await flush();
  expect(toastQueue.visibleToasts).toHaveLength(1);
  expect(x.value).toBe("10");
  // The stepping burst's interaction is gone in the engine: no toast, no more previews.
  fireEvent.keyDown(x, { key: "ArrowUp" });
  await flush();
  fireEvent.keyDown(x, { key: "ArrowUp" });
  fireEvent.blur(x);
  expect(toastQueue.visibleToasts).toHaveLength(1);
  const previews = dispatched.filter(
    (command) => command.type === "SetParam" && command.interaction !== undefined,
  );
  expect(previews).toHaveLength(1);
  expect(dispatched.filter((command) => command.type === "CommitInteraction")).toHaveLength(0);
});

test("t15 invalid input sends nothing and is announced", async () => {
  const user = userEvent.setup();
  const { dispatched, services } = await setup();
  await user.click(spin("X position"));
  await user.keyboard("abc{Enter}");
  expect(dispatched).toEqual([]);
  expect(services.ui.getState().action).toMatchObject({
    kind: "invalidValue",
    name: "X position",
  });
  expect(screen.getByText("Enter a number or a calculation such as 120+16.")).toBeDefined();
});

test("t15 closing the panel commits an open interaction", async () => {
  const { dispatched, view } = await setup();
  vi.useFakeTimers();
  fireEvent.keyDown(spin("X position"), { key: "ArrowUp" });
  view.unmount();
  expect(dispatched.map((command) => command.type)).toEqual([
    "BeginInteraction",
    "SetParam",
    "CommitInteraction",
  ]);
});

test("t15 committed colors join the recent colors", async () => {
  const user = userEvent.setup();
  const { services } = await setup();
  const [hex] = screen.getAllByRole("textbox", { name: "test.tint hex code" });
  if (hex === undefined) throw new Error("no hex field");
  await user.click(hex);
  await user.keyboard("#00ff00{Enter}");
  expect(services.preferences.getState().recentColors).toEqual(["#00ff00ff"]);
  await user.click(screen.getByRole("button", { name: "test.tint, #FF0000" }));
  expect(screen.getByRole("list", { name: "Recent colors" })).toBeDefined();
});

test("t16 values alone render at most every 100 ms and end on the last; other nodes at once", async () => {
  const { stores, renders } = await setup();
  vi.useFakeTimers();
  renders.length = 0;
  for (let frame = 1; frame <= 60; frame += 1) {
    setSelection(stores, selection(["n1"], { ...BOX_VALUES, [`${P}layout.x`]: 10 + frame }));
    act(() => {
      vi.advanceTimersByTime(1000 / 60);
    });
  }
  act(() => {
    vi.advanceTimersByTime(VALUE_INTERVAL_MS);
  });
  // Only the changed control renders, at most 12 times in the second.
  expect(new Set(renders)).toEqual(new Set([`${P}layout.x`]));
  expect(renders.length).toBeLessThanOrEqual(12);
  expect(spin("X position").value).toBe("70");

  // Other nodes: at once.
  renders.length = 0;
  setSelection(stores, selection(["n2"], { ...BOX_VALUES, [`${P}layout.x`]: 70, "test.size": 41 }));
  expect(spin("test.size").value).toBe("41");
  expect(renders).toEqual(["test.size"]);
});
