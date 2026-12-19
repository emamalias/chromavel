// @vitest-environment jsdom
// SPEC-EDT-007 T-16 with a mock engine client: the alignment bar's buttons, toolbar keys,
// presses, unavailable buttons and their reasons, absence, and render counts.
import {
  type Command,
  createViewModelStores,
  emptySelection,
  type EngineClient,
  type SelectionState,
  type ViewModelStores,
} from "@chromavel/engine-client";
import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Profiler } from "react";
import { expect, test, vi } from "vitest";

import { registerAppCommands } from "../../commands/app-commands";
import { testContext, testServices } from "../../test/services";
import { AlignmentBar } from "./AlignmentBar";

const NAMES = [
  "Align left",
  "Align horizontal centers",
  "Align right",
  "Align top",
  "Align vertical centers",
  "Align bottom",
  "Distribute horizontal spacing",
  "Distribute vertical spacing",
];

function setup(state: SelectionState = emptySelection(["a", "b", "c"])) {
  const stores = createViewModelStores();
  stores.documentInfo.setState({ revision: 1, state: { id: "doc", readOnly: false } as never });
  stores.selection.setState({ revision: 1, state });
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
  let renders = 0;
  render(
    <Profiler
      id="bar"
      onRender={() => {
        renders += 1;
      }}
    >
      <AlignmentBar ctx={ctx} />
    </Profiler>,
  );
  return { stores, services, dispatched, renders: () => renders };
}

function setSelection(stores: ViewModelStores, state: SelectionState) {
  const { revision } = stores.selection.getState();
  act(() => {
    stores.selection.setState({ revision: revision + 1, state });
  });
}

function description(element: HTMLElement): string {
  const id = element.getAttribute("aria-describedby") ?? "";
  return document.getElementById(id)?.textContent ?? "";
}

test("t16 eight buttons in a named toolbar with one tab stop and arrow keys", async () => {
  const user = userEvent.setup();
  setup();
  const toolbar = screen.getByRole("toolbar", { name: "Align and distribute" });
  const buttons = screen.getAllByRole("button");
  expect(buttons.map((button) => button.getAttribute("aria-label"))).toEqual(NAMES);
  expect(toolbar.querySelector('[role="separator"]')).not.toBeNull();

  await user.tab();
  expect(document.activeElement).toBe(buttons[0]);
  expect((await screen.findByRole("tooltip")).textContent).toBe("Align left (Alt+A)");
  await user.keyboard("{ArrowRight}");
  expect(document.activeElement).toBe(buttons[1]);
  await user.keyboard("{End}");
  expect(document.activeElement).toBe(buttons[7]);
  await user.tab();
  expect(toolbar.contains(document.activeElement)).toBe(false);
});

test("t16 a press sends the command once and keeps focus on the button", async () => {
  const user = userEvent.setup();
  const { dispatched } = setup();
  const button = screen.getByRole("button", { name: "Align top" });
  await user.click(button);
  expect(dispatched).toEqual([{ type: "Align", alignment: "top" }]);
  expect(document.activeElement).toBe(button);
  await user.keyboard("{Enter}");
  expect(dispatched).toHaveLength(2);
  expect(document.activeElement).toBe(button);
});

test("t16 unavailable buttons give the engine's reason and send nothing", async () => {
  const user = userEvent.setup();
  const { stores, services, dispatched } = setup({
    ...emptySelection(["a", "b"]),
    arrange: { distribute: "selection.too_few" },
  });
  const align = screen.getByRole("button", { name: "Align left" });
  const distribute = screen.getByRole("button", { name: "Distribute horizontal spacing" });
  expect(align.getAttribute("aria-disabled")).toBeNull();
  expect(distribute.getAttribute("aria-disabled")).toBe("true");
  expect(description(distribute)).toBe("Select three or more layers to distribute them.");
  await user.click(distribute);
  expect(dispatched).toEqual([]);
  expect(services.ui.getState().action).toMatchObject({
    kind: "unavailable",
    name: "Select three or more layers to distribute them.",
  });

  setSelection(stores, {
    ...emptySelection(["a"]),
    arrange: { align: "selection.no_artboard", distribute: "selection.too_few" },
  });
  expect(description(screen.getByRole("button", { name: "Align left" }))).toBe(
    "Select two or more layers, or a layer on an artboard, to align.",
  );

  setSelection(stores, {
    ...emptySelection(["a", "b", "c"]),
    arrange: { align: "session.read_only", distribute: "session.read_only" },
  });
  for (const name of NAMES) {
    const button = screen.getByRole("button", { name });
    expect(button.getAttribute("aria-disabled")).toBe("true");
    expect(description(button)).toBe("This design is open for viewing only.");
  }
});

test("t16 the bar is absent with an empty selection and without a document", () => {
  const { stores } = setup(emptySelection());
  expect(screen.queryByRole("toolbar")).toBeNull();
  setSelection(stores, emptySelection(["a", "b"]));
  expect(screen.getByRole("toolbar")).toBeDefined();
  act(() => {
    stores.documentInfo.setState({ revision: 2, state: null });
  });
  expect(screen.queryByRole("toolbar")).toBeNull();
});

test("t16 patches that change only values do not render the bar", () => {
  const { stores, renders } = setup();
  const before = renders();
  for (let index = 0; index < 60; index += 1) {
    setSelection(stores, {
      ...emptySelection(["a", "b", "c"]),
      bounds: { x: index, y: 0, width: 10, height: 10 },
      common: { "chromavel.props.layout.x": index },
    });
  }
  expect(renders()).toBe(before);
  setSelection(stores, {
    ...emptySelection(["a", "b", "c"]),
    arrange: { align: "selection.locked", distribute: "selection.locked" },
  });
  expect(renders()).toBe(before + 1);
});
