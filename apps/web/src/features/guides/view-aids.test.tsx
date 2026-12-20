// @vitest-environment jsdom
// SPEC-EDT-011 T-22 with a mock engine client: the rulers' marks from a given `Rulers`
// state in the locale's format, the corner's menu and the ruler presses, the view commands'
// checked states, commands and announcements, the guides dialog, the grid settings dialog,
// and the view options kept in the preferences store.
import {
  type Command,
  createViewModelStores,
  type EngineClient,
  type GuideInfo,
  type RulerScale,
  type ViewOptions,
} from "@chromavel/engine-client";
import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { ReactNode } from "react";
import { expect, test, vi } from "vitest";

import { ServicesContext } from "../../app/services";
import { registerAppCommands } from "../../commands/app-commands";
import { activeLocale, setActiveLocale } from "../../i18n/catalog";
import {
  createPreferencesStore,
  parsePreferences,
  PREFERENCES_STORAGE_KEY,
} from "../../stores/preferences";
import { testContext, testServices } from "../../test/services";
import { GridSettingsDialog } from "./GridSettingsDialog";
import { dialogOrder, GuidesDialog } from "./GuidesDialog";
import { Rulers } from "./Rulers";
import { labelFormat, rulerMarks } from "./rulers";
import { connectViewOptions } from "./view-options";

/** A client whose `dispatch` does to the stores what the engine would. */
function fakeEngine({ readOnly = false, refuse = false } = {}) {
  const stores = createViewModelStores();
  stores.documentInfo.setState({ revision: 1, state: { id: "doc", readOnly } as never });
  const dispatched: Command[] = [];
  let next = 1;
  const setGuides = (guides: GuideInfo[]) => {
    stores.guides.setState(({ revision }) => ({ revision: revision + 1, state: { guides } }));
  };
  const dispatch = vi.fn((command: Command) => {
    dispatched.push(command);
    if (refuse) return Promise.reject(new Error("view.invalid_option"));
    const guides = stores.guides.getState().state.guides;
    switch (command.type) {
      case "AddGuide":
        setGuides([
          ...guides,
          { id: `g${String(next++)}`, axis: command.axis, position: command.position ?? 100 },
        ]);
        break;
      case "SetGuide":
        setGuides(
          guides.map((g) => (g.id === command.id ? { ...g, position: command.position } : g)),
        );
        break;
      case "RemoveGuides":
        setGuides(guides.filter((g) => !command.ids.includes(g.id)));
        break;
      case "ClearGuides":
        setGuides([]);
        break;
      case "SetViewOptions":
        stores.viewOptions.setState(({ revision, state }) => ({
          revision: revision + 1,
          state: { ...state, options: { ...state.options, ...command.options } },
        }));
        break;
      default:
        break;
    }
    return Promise.resolve({ type: "CommandOutcome", created: [] });
  });
  const sendInput = vi.fn();
  const client = {
    status: "ready",
    ready: Promise.resolve(),
    viewModels: stores,
    dispatch,
    sendInput,
  } as unknown as EngineClient;
  const services = { ...testServices(), client };
  registerAppCommands(services.commands);
  const ctx = testContext("editor", services);
  const setOptions = (options: Partial<ViewOptions>, unitSize?: number) => {
    stores.viewOptions.setState(({ revision, state }) => ({
      revision: revision + 1,
      state: { options: { ...state.options, ...options }, unitSize: unitSize ?? state.unitSize },
    }));
  };
  return { stores, client, sendInput, services, ctx, dispatched, setGuides, setOptions };
}

function renderWith(services: ReturnType<typeof fakeEngine>["services"], node: ReactNode) {
  return render(<ServicesContext value={services}>{node}</ServicesContext>);
}

async function settle() {
  await act(async () => {
    await Promise.resolve();
    await Promise.resolve();
  });
}

function disabled(element: HTMLElement) {
  return element.hasAttribute("disabled") || element.getAttribute("aria-disabled") === "true";
}

function at<T>(list: readonly T[], index: number): T {
  const item = list[index];
  if (item === undefined) throw new Error(`no item ${String(index)}`);
  return item;
}

function inputs(container: HTMLElement): HTMLInputElement[] {
  return within(container)
    .getAllByRole("spinbutton")
    .filter((element): element is HTMLInputElement => element instanceof HTMLInputElement);
}

// The rulers.

const SCALE: RulerScale = { first: -20, spacing: 50, firstValue: -10, step: 25, divisions: 5 };

test("t22 the rulers draw the scale's ticks and labels and nothing of their own", () => {
  const marks = rulerMarks(SCALE, 120, labelFormat(0));
  // Majors at −20 (before the ruler), 30 and 80.
  expect(marks.majors).toEqual([
    { at: 30, label: "15" },
    { at: 80, label: "40" },
  ]);
  // Four minors per interval, every 10 px, on the ruler only, its end included.
  expect(marks.minors).toEqual([0, 10, 20, 40, 50, 60, 70, 90, 100, 110, 120]);
  expect(rulerMarks({ ...SCALE, spacing: 0 }, 120, labelFormat(0))).toEqual({
    majors: [],
    minors: [],
  });
});

test("t22 the labels use the interface's locale and the scale's decimals", () => {
  const before = activeLocale();
  setActiveLocale("de");
  try {
    const marks = rulerMarks({ ...SCALE, firstValue: 1.5, step: 0.5 }, 60, labelFormat(1));
    expect(marks.majors.map((major) => major.label)).toEqual(["2,0"]);
  } finally {
    setActiveLocale(before);
  }
});

test("t22 the corner shows the unit and opens the units menu with it checked", async () => {
  const { services, ctx, client, dispatched, setOptions } = fakeEngine();
  setOptions({ rulers: true, unit: "mm" });
  const layer = { current: document.createElement("div") };
  renderWith(services, <Rulers client={client} layer={layer} ctx={ctx} />);
  const corner = screen.getByRole("button", { name: "Ruler units" });
  expect(corner.textContent).toBe("mm");
  await userEvent.click(corner);
  const menu = screen.getByRole("menu");
  const items = within(menu).getAllByRole("menuitemradio");
  expect(items.map((item) => item.textContent)).toEqual([
    "Pixels",
    "Millimeters",
    "Centimeters",
    "Inches",
    "Points",
  ]);
  expect(items[1]?.getAttribute("aria-checked")).toBe("true");
  await userEvent.click(at(items, 3));
  expect(dispatched).toEqual([{ type: "SetViewOptions", options: { unit: "in" } }]);
  // The strips are hidden from assistive technology.
  expect(screen.getByTestId("ruler-top").getAttribute("aria-hidden")).toBe("true");
  expect(screen.getByTestId("ruler-left").getAttribute("aria-hidden")).toBe("true");
});

test("t22 a primary press on a ruler is sent with its axis, relative to the canvas", () => {
  const { services, ctx, client, setOptions, sendInput: send } = fakeEngine();
  setOptions({ rulers: true });
  const canvas = document.createElement("div");
  canvas.tabIndex = 0;
  document.body.append(canvas);
  canvas.getBoundingClientRect = () => ({ left: 24, top: 24 }) as DOMRect;
  renderWith(services, <Rulers client={client} layer={{ current: canvas }} ctx={ctx} />);
  const press = (testId: string, init: MouseEventInit) => {
    const event = new MouseEvent("pointerdown", { bubbles: true, cancelable: true, ...init });
    Object.assign(event, { pointerId: 1, pointerType: "mouse", pressure: 0.5 });
    const ruler = screen.getByTestId(testId);
    ruler.setPointerCapture = () => undefined;
    ruler.dispatchEvent(event);
  };
  press("ruler-top", { button: 0, buttons: 1, clientX: 124, clientY: 10 });
  expect(send.mock.calls[0]?.[0]).toMatchObject({
    type: "PointerDown",
    position: [100, -14],
    ruler: "horizontal",
  });
  expect(document.activeElement).toBe(canvas);
  send.mockClear();
  press("ruler-left", { button: 0, buttons: 1, clientX: 10, clientY: 124 });
  expect(send.mock.calls[0]?.[0]).toMatchObject({ ruler: "vertical" });
  canvas.remove();
});

// The view commands.

test("t22 the toggles are checked from the view model, send the opposite and announce", async () => {
  const { services, ctx, dispatched } = fakeEngine();
  const spec = (id: string) => {
    const found = services.commands.getCommand(id);
    if (found === undefined) throw new Error(id);
    return found;
  };
  expect(spec("view.toggleSnapping").isChecked?.(ctx)).toBe(true);
  expect(spec("view.toggleRulers").isChecked?.(ctx)).toBe(false);
  expect(services.commands.runCommand("view.toggleSnapping", ctx)).toBe(true);
  await settle();
  expect(dispatched).toEqual([{ type: "SetViewOptions", options: { snapping: false } }]);
  expect(spec("view.toggleSnapping").isChecked?.(ctx)).toBe(false);
  expect(services.ui.getState().action).toMatchObject({ kind: "optionOff", name: "Snapping" });
  services.commands.runCommand("view.toggleRulers", ctx);
  await settle();
  expect(services.ui.getState().action).toMatchObject({ kind: "optionOn", name: "Rulers" });
  // The units are a choice; the snap-to entries are toggles.
  expect(spec("view.unit.px").isChecked?.(ctx)).toBe(true);
  expect(spec("view.unit.mm").isChecked?.(ctx)).toBe(false);
  expect(spec("view.snap.objects").isChecked?.(ctx)).toBe(true);
  services.commands.runCommand("view.snap.grid", ctx);
  await settle();
  expect(dispatched.at(-1)).toEqual({ type: "SetViewOptions", options: { snapGrid: false } });
});

test("t22 a refused toggle is not announced", async () => {
  const { services, ctx } = fakeEngine({ refuse: true });
  services.commands.runCommand("view.toggleGrid", ctx);
  await settle();
  expect(services.ui.getState().action).toBeNull();
});

test("t22 the view commands need a ready engine; Clear guides a writable page with guides", async () => {
  const { services, ctx, setGuides, stores } = fakeEngine();
  const clear = services.commands.getCommand("view.clearGuides");
  expect(clear?.isEnabled(ctx)).toBe(false);
  expect(clear?.disabledReason?.(ctx)).toBe("This page has no guides.");
  setGuides([{ id: "a", axis: "vertical", position: 3 }]);
  expect(clear?.isEnabled(ctx)).toBe(true);
  services.commands.runCommand("view.clearGuides", ctx);
  await settle();
  expect(services.ui.getState().action).toMatchObject({ kind: "guidesCleared" });
  setGuides([{ id: "a", axis: "vertical", position: 3 }]);
  stores.documentInfo.setState({ revision: 2, state: { id: "doc", readOnly: true } as never });
  expect(clear?.isEnabled(ctx)).toBe(false);
  expect(clear?.disabledReason?.(ctx)).toBe("This design is open for viewing only.");
  const starting = testContext("editor", { ...services, client: null });
  expect(services.commands.getCommand("view.toggleGrid")?.isEnabled(starting)).toBe(false);
  expect(services.commands.getCommand("view.guides")?.isEnabled(starting)).toBe(false);
  services.commands.runCommand("view.guides", ctx);
  expect(services.ui.getState().guidesOpen).toBe(true);
  services.commands.runCommand("view.gridSettings", ctx);
  expect(services.ui.getState().gridSettingsOpen).toBe(true);
});

// The guides dialog.

test("t22 the guides dialog lists horizontal guides first, each axis by position", () => {
  const guides: GuideInfo[] = [
    { id: "a", axis: "vertical", position: 30 },
    { id: "b", axis: "horizontal", position: 50 },
    { id: "c", axis: "vertical", position: 10 },
    { id: "d", axis: "horizontal", position: -5 },
  ];
  expect(dialogOrder(guides).map((g) => g.id)).toEqual(["d", "b", "c", "a"]);
});

test("t22 the guides dialog commits positions in the unit, adds, removes and announces", async () => {
  const { services, dispatched, setGuides, setOptions } = fakeEngine();
  setOptions({ unit: "in" }, 96);
  setGuides([
    { id: "v", axis: "vertical", position: 48 },
    { id: "h", axis: "horizontal", position: 192 },
  ]);
  services.ui.getState().setGuidesOpen(true);
  renderWith(services, <GuidesDialog />);
  const dialog = screen.getByRole("dialog");
  const status = () => within(dialog).getByRole("status").textContent;
  const fields = () => inputs(dialog);
  // Horizontal first; positions in inches.
  expect(fields().map((field) => field.value)).toEqual(["2in", "0.5in"]);
  await userEvent.clear(fields()[0] as HTMLElement);
  await userEvent.type(fields()[0] as HTMLElement, "3{Enter}");
  expect(dispatched.at(-1)).toEqual({ type: "SetGuide", id: "h", position: 288 });
  expect(status()).toBe("Guide moved");
  // Adding moves focus to the new guide's field.
  await userEvent.click(within(dialog).getByRole("button", { name: "Add vertical guide" }));
  expect(dispatched.at(-1)).toEqual({ type: "AddGuide", axis: "vertical" });
  expect(fields()).toHaveLength(3);
  expect(document.activeElement).toBe(fields()[2]);
  expect(status()).toBe("Guide added");
  // Removing moves focus to the field now at the same row.
  const removes = within(dialog).getAllByRole("button", { name: "Remove guide" });
  await userEvent.click(at(removes, 0));
  expect(dispatched.at(-1)).toEqual({ type: "RemoveGuides", ids: ["h"] });
  expect(document.activeElement).toBe(fields()[0]);
  expect(status()).toBe("Guide removed");
  // Remove all: the empty state, and focus on "Add horizontal guide".
  await userEvent.click(within(dialog).getByRole("button", { name: "Remove all" }));
  expect(dispatched.at(-1)).toEqual({ type: "ClearGuides" });
  expect(within(dialog).getByText("This page has no guides.")).toBeTruthy();
  expect(document.activeElement).toBe(
    within(dialog).getByRole("button", { name: "Add horizontal guide" }),
  );
  expect(status()).toBe("All guides removed");
});

test("t22 the guides dialog is disabled when read-only and says when guides are hidden", () => {
  const { services, setGuides, setOptions } = fakeEngine({ readOnly: true });
  setOptions({ guides: false });
  setGuides([{ id: "v", axis: "vertical", position: 4 }]);
  services.ui.getState().setGuidesOpen(true);
  renderWith(services, <GuidesDialog />);
  const dialog = screen.getByRole("dialog");
  expect(within(dialog).getByText("Guides are hidden.")).toBeTruthy();
  expect(disabled(within(dialog).getByRole("spinbutton"))).toBe(true);
  for (const name of ["Remove guide", "Add horizontal guide", "Add vertical guide", "Remove all"]) {
    expect(disabled(within(dialog).getByRole("button", { name }))).toBe(true);
  }
  expect(disabled(within(dialog).getByRole("button", { name: "Close" }))).toBe(false);
});

// The grid settings dialog.

test("t22 the grid dialog applies the spacing in the unit and the major count", async () => {
  const { services, dispatched, setOptions } = fakeEngine();
  setOptions({ unit: "pt", gridSpacing: 96 }, 96 / 72);
  services.ui.getState().setGridSettingsOpen(true);
  renderWith(services, <GridSettingsDialog />);
  const dialog = screen.getByRole("dialog");
  const fields = inputs(dialog);
  const spacing = at(fields, 0);
  const major = at(fields, 1);
  expect(spacing.value).toBe("72pt");
  expect(major.value).toBe("10 lines");
  await userEvent.clear(spacing);
  await userEvent.type(spacing, "36{Enter}");
  expect(dispatched.at(-1)).toEqual({ type: "SetViewOptions", options: { gridSpacing: 48 } });
  await userEvent.clear(major);
  await userEvent.type(major, "4{Enter}");
  expect(dispatched.at(-1)).toEqual({ type: "SetViewOptions", options: { gridMajor: 4 } });
});

test("t22 a value the engine refuses is shown as invalid and announced", async () => {
  const { services } = fakeEngine({ refuse: true });
  services.ui.getState().setGridSettingsOpen(true);
  renderWith(services, <GridSettingsDialog />);
  const dialog = screen.getByRole("dialog");
  const spacing = at(within(dialog).getAllByRole("spinbutton"), 0);
  await userEvent.clear(spacing);
  await userEvent.type(spacing, "20{Enter}");
  await settle();
  expect(spacing.getAttribute("aria-invalid")).toBe("true");
  expect(within(dialog).getByRole("status").textContent).toBe("Spacing: not accepted");
});

// The preferences.

const STORED: ViewOptions = {
  rulers: true,
  unit: "cm",
  grid: true,
  gridSpacing: 12.5,
  gridMajor: 4,
  pixelGrid: false,
  guides: true,
  guidesLocked: true,
  snapping: false,
  snapGuides: true,
  snapGrid: false,
  snapObjects: true,
};

test("t22 the preferences keep the view options and drop damaged ones", () => {
  const stored: Record<string, string> = {};
  const storage = {
    getItem: (key: string) => stored[key] ?? null,
    setItem: (key: string, value: string) => {
      stored[key] = value;
    },
  } as Storage;
  const preferences = createPreferencesStore(storage);
  expect(preferences.getState().viewOptions).toBeUndefined();
  preferences.getState().setViewOptions(STORED);
  expect(createPreferencesStore(storage).getState().viewOptions).toEqual(STORED);
  expect(Object.keys(stored)).toEqual([PREFERENCES_STORAGE_KEY]);
  const damaged = (patch: object) =>
    parsePreferences(JSON.stringify({ version: 1, viewOptions: { ...STORED, ...patch } }))
      .viewOptions;
  expect(damaged({ unit: "furlong" })).toBeUndefined();
  expect(damaged({ rulers: "yes" })).toBeUndefined();
  expect(damaged({ gridMajor: 2.5 })).toBeUndefined();
  expect(damaged({ snapGrid: undefined })).toBeUndefined();
  // The rest of the preferences survive damaged view options.
  const kept = parsePreferences(
    JSON.stringify({ version: 1, recentColors: ["#ff0000ff"], viewOptions: "x" }),
  );
  expect(kept.recentColors).toEqual(["#ff0000ff"]);
  expect(kept.viewOptions).toBeUndefined();
});

test("t22 the stored options are sent once the engine is ready, and changes are stored", async () => {
  const { client, dispatched, setOptions } = fakeEngine();
  const preferences = createPreferencesStore(null);
  preferences.getState().setViewOptions(STORED);
  const stop = connectViewOptions(client, preferences);
  await settle();
  expect(dispatched).toEqual([{ type: "SetViewOptions", options: STORED }]);
  setOptions({ unit: "pt" });
  expect(preferences.getState().viewOptions?.unit).toBe("pt");
  stop();
  setOptions({ unit: "mm" });
  expect(preferences.getState().viewOptions?.unit).toBe("pt");
});

test("t22 options the engine refuses leave its defaults", async () => {
  const { client, stores, dispatched } = fakeEngine({ refuse: true });
  const preferences = createPreferencesStore(null);
  preferences.getState().setViewOptions({ ...STORED, gridSpacing: -1 });
  connectViewOptions(client, preferences);
  await settle();
  expect(dispatched).toHaveLength(1);
  expect(stores.viewOptions.getState().state.options.rulers).toBe(false);
});
