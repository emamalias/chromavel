// @vitest-environment jsdom
// SPEC-EDT-001 T-7 and T-11, the status bar's zoom control: the field shows the engine's
// zoom, zooms to what is typed on Enter or blur, restores the shown value on invalid input,
// is disabled without a document, and its menu runs the zoom commands; all by keyboard.
import type { Command, EngineClient } from "@chromavel/engine-client";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { act } from "react";
import { expect, test, vi } from "vitest";
import { createStore } from "zustand/vanilla";

import { ServicesContext } from "../app/services";
import { registerAppCommands } from "../commands/app-commands";
import { testContext, testServices } from "../test/services";
import { formatZoom, parseZoom, ZoomControl } from "./ZoomControl";

test("zooms are shown as whole percents, with one decimal below 10%", () => {
  expect(formatZoom(1.5, "en")).toBe("150%");
  expect(formatZoom(0.3333, "en")).toBe("33%");
  expect(formatZoom(0.0234, "en")).toBe("2.3%");
  expect(formatZoom(256, "en")).toBe("25,600%");
});

test("typed percentages are read with or without the sign", () => {
  expect(parseZoom("150")).toBe(1.5);
  expect(parseZoom(" 150 % ")).toBe(1.5);
  expect(parseZoom("12.5%")).toBe(0.125);
  expect(parseZoom("12,5")).toBe(0.125);
  expect(parseZoom("0")).toBeNull();
  expect(parseZoom("abc")).toBeNull();
  expect(parseZoom("-50")).toBeNull();
  expect(parseZoom("")).toBeNull();
});

function setup(open = true) {
  const dispatched: Command[] = [];
  const viewport = createStore(() => ({
    revision: 1,
    state: {
      zoom: 0.5,
      origin: [0, 0] as [number, number],
      visible: { x: 0, y: 0, width: 100, height: 100 },
      canvasSize: [100, 100] as [number, number],
    },
  }));
  const client = {
    status: "ready",
    viewModels: {
      viewport,
      documentInfo: createStore(() => ({ revision: 1, state: open ? {} : null })),
    },
    dispatch: vi.fn((command: Command) => {
      dispatched.push(command);
      return Promise.resolve({ type: "CommandOutcome", created: [] });
    }),
  } as unknown as EngineClient;
  const services = { ...testServices(), client };
  registerAppCommands(services.commands);
  const ctx = testContext("editor", services);
  render(
    <ServicesContext value={services}>
      <button>Before</button>
      <ZoomControl ctx={ctx} client={client} />
    </ServicesContext>,
  );
  return { dispatched, viewport, user: userEvent.setup() };
}

test("t7 the field shows the zoom and zooms to what is typed on Enter or blur", async () => {
  const { dispatched, viewport, user } = setup();
  const field = screen.getByRole<HTMLInputElement>("textbox", { name: "Zoom" });
  expect(field.value).toBe("50%");

  await user.click(screen.getByRole("button", { name: "Before" }));
  await user.tab();
  expect(document.activeElement).toBe(field);
  await user.clear(field);
  await user.type(field, "150{Enter}");
  expect(dispatched).toEqual([{ type: "ZoomTo", zoom: 1.5 }]);

  await user.clear(field);
  await user.type(field, "25%");
  await user.tab();
  expect(dispatched.at(-1)).toEqual({ type: "ZoomTo", zoom: 0.25 });

  // The field follows the engine's zoom.
  act(() => {
    viewport.setState({ revision: 2, state: { ...viewport.getState().state, zoom: 0.25 } });
  });
  expect(field.value).toBe("25%");
});

test("t7 invalid input and Escape put the shown value back", async () => {
  const { dispatched, user } = setup();
  const field = screen.getByRole<HTMLInputElement>("textbox", { name: "Zoom" });
  await user.clear(field);
  await user.type(field, "big{Enter}");
  expect(field.value).toBe("50%");
  await user.clear(field);
  await user.type(field, "200{Escape}");
  expect(field.value).toBe("50%");
  expect(dispatched).toEqual([]);
});

test("t7 the zoom menu lists the zoom commands and runs them from the keyboard", async () => {
  const { dispatched, user } = setup();
  const trigger = screen.getByRole("button", { name: "Zoom options" });
  trigger.focus();
  await user.keyboard("{Enter}");
  const items = within(screen.getByRole("menu")).getAllByRole("menuitem");
  expect(items.map((item) => item.firstChild?.textContent)).toEqual([
    "Zoom in",
    "Zoom out",
    "Zoom to 100%",
    "Fit all",
    "Fit selection",
    "Fit artboard",
  ]);
  await user.keyboard("{ArrowDown}{ArrowDown}{Enter}");
  expect(dispatched).toEqual([{ type: "ZoomTo", zoom: 1 }]);
});

test("t11 without a document the field and its menu are disabled", () => {
  setup(false);
  expect(screen.getByRole<HTMLInputElement>("textbox", { name: "Zoom" }).disabled).toBe(true);
  expect(screen.getByRole<HTMLButtonElement>("button", { name: "Zoom options" }).disabled).toBe(
    true,
  );
});
