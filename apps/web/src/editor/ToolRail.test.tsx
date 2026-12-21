// @vitest-environment jsdom
// SPEC-EDT-003 T-14 (unit half) and FR-22: the tool rail is a vertical toolbar named
// "Tools" with a labeled toggle button per registered tool, the active one pressed; it is
// operated by keyboard, and `H` selects the hand tool except while typing. SPEC-EDT-004 T-11
// (rail half): the creation tools' items, shortcuts and tooltips, and the tool lock toggle.
import type { Command, EngineClient } from "@chromavel/engine-client";
import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, test, vi } from "vitest";
import { createStore } from "zustand/vanilla";

import { ServicesContext } from "../app/services";
import {
  ARTBOARD_TOOL,
  ELLIPSE_TOOL,
  HAND_TOOL,
  LINE_TOOL,
  POLYGON_TOOL,
  RECTANGLE_TOOL,
  registerAppCommands,
  SELECT_TOOL,
  STAR_TOOL,
  TEXT_TOOL,
} from "../commands/app-commands";
import { handleShortcut } from "../commands/shortcuts";
import { testContext, testServices } from "../test/services";
import { ToolRail } from "./ToolRail";

function setup(active = "test.tool.other", tools = [HAND_TOOL, "test.tool.other"]) {
  const dispatched: Command[] = [];
  const tool = createStore(() => ({
    revision: 0,
    state: {
      tools,
      active,
      current: active,
      cursor: "default",
      locked: false,
    },
  }));
  const client = {
    status: "ready",
    viewModels: {
      tool,
      documentInfo: createStore(() => ({ revision: 0, state: { readOnly: false } })),
      viewport: createStore(() => ({ revision: 0, state: { canvasSize: [0, 0] } })),
    },
    dispatch: vi.fn((command: Command) => {
      dispatched.push(command);
      if (command.type === "SetTool") {
        tool.setState({
          revision: tool.getState().revision + 1,
          state: { ...tool.getState().state, active: command.tool, current: command.tool },
        });
      }
      if (command.type === "SetToolLock") {
        tool.setState({
          revision: tool.getState().revision + 1,
          state: { ...tool.getState().state, locked: command.locked },
        });
      }
      return Promise.resolve({ type: "CommandOutcome", created: [] });
    }),
  } as unknown as EngineClient;
  const services = { ...testServices(), client };
  registerAppCommands(services.commands);
  const ctx = testContext("editor", services);
  render(
    <ServicesContext value={services}>
      <button>Before</button>
      <ToolRail ctx={ctx} client={client} />
      <input aria-label="Field" />
    </ServicesContext>,
  );
  return { dispatched, ctx, services, user: userEvent.setup() };
}

test("t14 the rail is a vertical toolbar of labeled toggle buttons, the active one pressed", async () => {
  const { user } = setup();
  const toolbar = screen.getByRole("toolbar", { name: "Tools" });
  expect(toolbar.getAttribute("aria-orientation")).toBe("vertical");
  const hand = screen.getByRole("button", { name: "Hand" });
  // A tool without a message is labeled with its ID.
  const other = screen.getByRole("button", { name: "test.tool.other" });
  expect(hand.getAttribute("aria-pressed")).toBe("false");
  expect(other.getAttribute("aria-pressed")).toBe("true");
  await user.click(screen.getByRole("button", { name: "Before" }));
  await user.tab();
  expect(document.activeElement).toBe(hand);
  expect((await screen.findByRole("tooltip")).textContent).toBe("Hand (H)");
});

test("t14 arrows move between tools and Enter or Space selects one", async () => {
  const { dispatched, user } = setup();
  await user.click(screen.getByRole("button", { name: "Before" }));
  await user.tab();
  await user.keyboard("{ArrowDown}");
  expect(document.activeElement).toBe(screen.getByRole("button", { name: "test.tool.other" }));
  await user.keyboard("{ArrowUp}{Enter}");
  expect(dispatched).toEqual([{ type: "SetTool", tool: HAND_TOOL }]);
  expect(screen.getByRole("button", { name: "Hand" }).getAttribute("aria-pressed")).toBe("true");
  await user.keyboard("{ArrowDown} ");
  expect(dispatched.at(-1)).toEqual({ type: "SetTool", tool: "test.tool.other" });
});

test("t12 H selects the hand tool, but types in a text field", () => {
  const { dispatched, ctx, services } = setup();
  const press = (target: Element) => {
    const event = new KeyboardEvent("keydown", { key: "h", code: "KeyH", bubbles: true });
    act(() => {
      target.dispatchEvent(event);
      handleShortcut(event, services.commands, ctx, false, document);
    });
  };
  const field = screen.getByRole("textbox", { name: "Field" });
  field.focus();
  press(field);
  expect(dispatched).toEqual([]);
  field.blur();
  press(document.body);
  expect(dispatched).toEqual([{ type: "SetTool", tool: HAND_TOOL }]);
  expect(services.commands.getCommand("tool.hand")?.isChecked?.(ctx)).toBe(true);
});

test("before the engine reports its tools, the rail holds an invisible stand-in", () => {
  const client = {
    status: "starting",
    viewModels: {
      tool: createStore(() => ({
        revision: 0,
        state: {
          tools: [] as string[],
          active: "",
          current: "",
          cursor: "default" as const,
          locked: false,
        },
      })),
    },
  } as unknown as EngineClient;
  const services = { ...testServices(), client };
  registerAppCommands(services.commands);
  render(
    <ServicesContext value={services}>
      <ToolRail ctx={testContext("editor", services)} client={client} />
    </ServicesContext>,
  );
  expect(screen.queryByRole("toolbar")).toBeNull();
  expect(screen.queryByRole("button")).toBeNull();
});

test("V selects the select tool (SPEC-EDT-002 section 8)", () => {
  const { dispatched, ctx, services } = setup();
  expect(services.commands.getCommand("tool.select")?.defaultShortcut).toEqual([{ key: "v" }]);
  const event = new KeyboardEvent("keydown", { key: "v", code: "KeyV", bubbles: true });
  act(() => {
    document.body.dispatchEvent(event);
    handleShortcut(event, services.commands, ctx, false, document);
  });
  expect(dispatched).toEqual([{ type: "SetTool", tool: SELECT_TOOL }]);
});

const CREATION_TOOLS: [string, string, string, string][] = [
  [RECTANGLE_TOOL, "Rectangle", "Rectangle (R)", "r"],
  [ELLIPSE_TOOL, "Ellipse", "Ellipse (O)", "o"],
  [LINE_TOOL, "Line", "Line (L)", "l"],
  [POLYGON_TOOL, "Polygon", "Polygon (Y)", "y"],
  [STAR_TOOL, "Star", "Star (Shift+Y)", "Y"],
  [TEXT_TOOL, "Text", "Text (T)", "t"],
  [ARTBOARD_TOOL, "Artboard", "Artboard (A)", "a"],
];

test("spec-edt-004 t11 the creation tools have rail items and shortcuts", async () => {
  const { dispatched, ctx, services, user } = setup(
    SELECT_TOOL,
    CREATION_TOOLS.map(([id]) => id),
  );
  await user.click(screen.getByRole("button", { name: "Before" }));
  await user.tab();
  for (const [index, [, name, tooltip]] of CREATION_TOOLS.entries()) {
    if (index > 0) await user.keyboard("{ArrowDown}");
    expect(document.activeElement).toBe(screen.getByRole("button", { name }));
    expect((await screen.findByRole("tooltip")).textContent).toBe(tooltip);
  }
  for (const [id, name, , key] of CREATION_TOOLS) {
    const button = screen.getByRole("button", { name });
    const event = new KeyboardEvent("keydown", {
      key,
      shiftKey: key === "Y",
      bubbles: true,
    });
    act(() => {
      document.body.dispatchEvent(event);
      handleShortcut(event, services.commands, ctx, false, document);
    });
    expect(dispatched.at(-1)).toEqual({ type: "SetTool", tool: id });
    expect(button.getAttribute("aria-pressed")).toBe("true");
  }
});

test("spec-edt-004 t11 the keep-tool-active toggle sets the tool lock", async () => {
  const { dispatched, user } = setup();
  const lock = screen.getByRole("button", { name: "Keep tool active" });
  expect(lock.getAttribute("aria-pressed")).toBe("false");
  await user.click(lock);
  expect(dispatched).toEqual([{ type: "SetToolLock", locked: true }]);
  expect(lock.getAttribute("aria-pressed")).toBe("true");
  await user.click(lock);
  expect(dispatched.at(-1)).toEqual({ type: "SetToolLock", locked: false });
});

test("spec-edt-004 t11 the image item runs Place image…, with its shortcut in the tooltip", async () => {
  const { user } = setup();
  const click = vi.spyOn(HTMLInputElement.prototype, "click").mockImplementation(() => undefined);
  const image = screen.getByRole("button", { name: "Place image…" });
  await user.click(screen.getByRole("button", { name: "Hand" }));
  await user.keyboard("{ArrowDown}{ArrowDown}");
  expect(document.activeElement).toBe(image);
  expect((await screen.findByRole("tooltip")).textContent).toBe("Place image… (Ctrl+Shift+K)");
  await user.click(image);
  // The picker: a file input for the image types, several files allowed (FR-20).
  const input = click.mock.contexts.at(-1) as HTMLInputElement;
  expect([input.type, input.accept, input.multiple]).toEqual([
    "file",
    "image/png,image/jpeg,image/webp,image/gif",
    true,
  ]);
  expect(image.getAttribute("aria-pressed")).toBe("false");
  click.mockRestore();
});
