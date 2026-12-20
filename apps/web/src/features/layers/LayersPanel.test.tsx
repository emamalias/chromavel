// @vitest-environment jsdom
// SPEC-EDT-005 T-4 – T-6 and T-8 with a mock engine client whose view-model stores the test
// fills and whose `dispatch` records commands (and, for `Select` and `SetProps`, answers with
// the patch the engine would send). T-4: rows, indentation, icons, dimming, expansion, patches,
// empty and read-only states. T-5: selection mirrors the store, the commands of clicks and
// keys, reveal, the empty area. T-6: row buttons and renaming. T-8: 5,000 rows virtualized,
// render counts, patch-to-commit time. T-7: the context menu.
import {
  type Command,
  createViewModelStores,
  type EngineClient,
  type LayerRow,
  type NodeId,
  type ViewModelStores,
} from "@chromavel/engine-client";
import { emptySelection } from "@chromavel/engine-client";
import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterAll, beforeAll, expect, test, vi } from "vitest";

import { ServicesContext } from "../../app/services";
import { registerAppCommands } from "../../commands/app-commands";
import { testContext, testServices } from "../../test/services";
import { LayersPanel, ROW_HEIGHT, RowRenderProbe } from "./LayersPanel";
import { layerRow as row } from "./test-rows";

// The tree's virtualizer measures its scroll view: give elements a size in jsdom.
const sizes: PropertyDescriptor[] = [];
beforeAll(() => {
  for (const [name, value] of [
    ["clientWidth", 240],
    ["clientHeight", 600],
    ["offsetWidth", 240],
    ["offsetHeight", 600],
  ] as const) {
    sizes.push(Object.getOwnPropertyDescriptor(HTMLElement.prototype, name) ?? {});
    Object.defineProperty(HTMLElement.prototype, name, { configurable: true, get: () => value });
  }
});
afterAll(() => {
  for (const [index, name] of [
    "clientWidth",
    "clientHeight",
    "offsetWidth",
    "offsetHeight",
  ].entries()) {
    const descriptor = sizes[index];
    if (descriptor !== undefined) Object.defineProperty(HTMLElement.prototype, name, descriptor);
  }
});

// artboard A { group G { shape S1, text T1 }, image I }, shape P on the page.
function sample(): LayerRow[] {
  return [
    row("A", 0, "artboard", undefined, { hasChildren: true, name: "Artboard 1" }),
    row("G", 1, "group", "A", { hasChildren: true, name: "Group 1" }),
    row("S1", 2, "shape", "G", { name: "Rectangle 1" }),
    row("T1", 2, "text", "G", { name: "Title" }),
    row("I", 1, "image", "A", { name: "Photo", visible: false }),
    row("P", 0, "shape", undefined, { name: "Star 1", locked: true }),
  ];
}

function setRows(stores: ViewModelStores, rows: readonly LayerRow[]) {
  const { revision } = stores.layerTree.getState();
  stores.layerTree.setState({
    revision: revision + 1,
    rows,
    byId: new Map(rows.map((r) => [r.id, r])),
  });
}

function setSelection(stores: ViewModelStores, ids: NodeId[]) {
  const { revision } = stores.selection.getState();
  stores.selection.setState({
    revision: revision + 1,
    state: { ...emptySelection(ids), bounds: null },
  });
}

/** Replaces one row, as an `upsert` patch does: the other rows keep their identity. */
function upsert(stores: ViewModelStores, changed: LayerRow) {
  const rows = stores.layerTree.getState().rows.map((r) => (r.id === changed.id ? changed : r));
  setRows(stores, rows);
}

function setup(rows: LayerRow[] = sample(), options: { readOnly?: boolean } = {}) {
  const stores = createViewModelStores();
  stores.documentInfo.setState({
    revision: 1,
    state: { id: "doc", readOnly: options.readOnly ?? false } as never,
  });
  setRows(stores, rows);
  const dispatched: Command[] = [];
  const client = {
    status: "ready",
    viewModels: stores,
    dispatch: vi.fn((command: Command) => {
      dispatched.push(command);
      if (command.type === "Select") setSelection(stores, command.ids);
      if (command.type === "SetProps") {
        const ids = command.ids ?? stores.selection.getState().state.ids;
        for (const id of ids) {
          const current = stores.layerTree.getState().byId.get(id);
          if (current !== undefined) upsert(stores, { ...current, ...command.patch });
        }
      }
      return Promise.resolve({ type: "CommandOutcome", created: [] });
    }),
  } as unknown as EngineClient;
  const services = { ...testServices(), client };
  registerAppCommands(services.commands);
  const ctx = testContext("editor", services);
  const renders: NodeId[] = [];
  const view = render(
    <ServicesContext value={services}>
      <RowRenderProbe value={(id) => renders.push(id)}>
        <button>Before</button>
        <div style={{ height: 600 }}>
          <LayersPanel client={client} ctx={ctx} />
        </div>
      </RowRenderProbe>
    </ServicesContext>,
  );
  return { stores, dispatched, services, ctx, renders, view, user: userEvent.setup() };
}

const treeGrid = () => screen.getByRole("treegrid", { name: "Layers" });
const rowNamed = (name: RegExp | string) => screen.getByRole("row", { name });
const shownNames = () =>
  within(treeGrid())
    .getAllByRole("row")
    .map((element) => element.getAttribute("data-key"));

test("t4 rows in panel order with levels, names, states and default expansion", () => {
  setup();
  expect(shownNames()).toEqual(["A", "G", "I", "P"]);
  const artboard = rowNamed("Artboard 1, artboard");
  expect(artboard.getAttribute("aria-level")).toBe("1");
  expect(artboard.getAttribute("aria-expanded")).toBe("true");
  expect(rowNamed("Group 1, group").getAttribute("aria-expanded")).toBe("false");
  expect(rowNamed("Group 1, group").getAttribute("aria-level")).toBe("2");
  // FR-2: buttons named for what a press does; hidden and locked rows' buttons always drawn.
  const photo = rowNamed("Photo, image, hidden");
  expect(within(photo).getByRole("button", { name: "Show Photo" })).toBeTruthy();
  const star = rowNamed("Star 1, shape, locked");
  expect(within(star).getByRole("button", { name: "Unlock Star 1" })).toBeTruthy();
  expect(within(star).getByRole("button", { name: "Hide Star 1" })).toBeTruthy();
});

test("t4 rows under a hidden ancestor are dimmed", async () => {
  const rows = sample().map((r) => (r.id === "G" ? { ...r, visible: false } : r));
  const { user } = setup(rows);
  await user.click(expander(rowNamed(/^Group 1/)));
  const child = rowNamed("Rectangle 1, shape");
  expect(child.querySelector("[class*=dimmed]")).not.toBeNull();
  expect(rowNamed("Artboard 1, artboard").querySelector("[class*=dimmed]")).toBeNull();
});

test("t4 an adjusted image has its badge, named in the row (SPEC-IMG-001 T-25)", () => {
  const { stores } = setup();
  expect(rowNamed("Photo, image, hidden").querySelector("[data-adjusted]")).toBeNull();
  const photo = stores.layerTree.getState().byId.get("I");
  if (photo === undefined) throw new Error("no photo");
  act(() => {
    upsert(stores, { ...photo, adjusted: true });
  });
  const adjusted = rowNamed("Photo, image, hidden, has adjustments");
  const badge = adjusted.querySelector("[data-adjusted]");
  expect(badge?.getAttribute("title")).toBe("Has adjustments");
});

test("t4 expanding and collapsing by the expander and the keyboard", async () => {
  const { user, dispatched } = setup();
  const group = rowNamed(/^Group 1/);
  await user.click(expander(group));
  expect(shownNames()).toEqual(["A", "G", "S1", "T1", "I", "P"]);
  // Expanding is interface state: no command.
  expect(dispatched).toEqual([]);
  act(() => {
    rowNamed(/^Group 1/).focus();
  });
  await user.keyboard("{ArrowLeft}");
  expect(shownNames()).toEqual(["A", "G", "I", "P"]);
  await user.keyboard("{ArrowRight}");
  expect(shownNames()).toEqual(["A", "G", "S1", "T1", "I", "P"]);
});

test("t4 patches change the rows; the empty state shows without rows", () => {
  const { stores } = setup();
  act(() => {
    upsert(stores, { ...node(stores, "P"), name: "Sun" });
  });
  expect(rowNamed(/^Sun, shape/)).toBeTruthy();
  act(() => {
    setRows(
      stores,
      stores.layerTree.getState().rows.filter((r) => r.id !== "I"),
    );
  });
  expect(shownNames()).toEqual(["A", "G", "P"]);
  act(() => {
    setRows(stores, []);
  });
  expect(screen.queryByRole("treegrid")).toBeNull();
  expect(screen.getByText("This design has no layers yet.")).toBeTruthy();
});

test("t4 read-only sessions show the rows with the buttons disabled and no renaming", async () => {
  const { user, services } = setup(sample(), { readOnly: true });
  const star = rowNamed(/^Star 1/);
  expect(within(star).getByRole("button", { name: "Unlock Star 1" }).hasAttribute("disabled")).toBe(
    true,
  );
  act(() => {
    star.focus();
  });
  await user.keyboard("{F2}");
  expect(services.ui.getState().renaming).toBeNull();
});

test("t5 selected rows mirror the store and never lead it", async () => {
  const { stores, user, dispatched } = setup();
  act(() => {
    setSelection(stores, ["I"]);
  });
  expect(rowNamed(/^Photo/).getAttribute("aria-selected")).toBe("true");
  // A click sends `Select`; the row shows selected once the store says so.
  await user.click(rowNamed(/^Star 1/));
  expect(dispatched.at(-1)).toEqual({ type: "Select", ids: ["P"], mode: "Replace" });
  expect(rowNamed(/^Star 1/).getAttribute("aria-selected")).toBe("true");
});

test("t5 clicks, modifier clicks and keys send Select", async () => {
  const { user, dispatched } = setup();
  await user.click(rowNamed(/^Group 1/));
  expect(dispatched.at(-1)).toEqual({ type: "Select", ids: ["G"], mode: "Replace" });
  await user.keyboard("{Control>}");
  await user.click(rowNamed(/^Star 1/));
  await user.keyboard("{/Control}");
  expect(new Set((dispatched.at(-1) as { ids: NodeId[] }).ids)).toEqual(new Set(["G", "P"]));
  await user.keyboard("{Shift>}");
  await user.click(rowNamed(/^Artboard 1/));
  await user.keyboard("{/Shift}");
  const range = dispatched.at(-1) as { ids: NodeId[] };
  expect(new Set(range.ids)).toEqual(new Set(["A", "G", "I", "P"]));
  await user.click(rowNamed(/^Photo/));
  await user.keyboard("{ArrowDown}");
  expect(dispatched.at(-1)).toEqual({ type: "Select", ids: ["P"], mode: "Replace" });
  await user.keyboard("{Escape}");
  expect(dispatched.at(-1)).toEqual({ type: "Select", ids: [], mode: "Replace" });
});

test("t5 a click on the empty area clears the selection", async () => {
  const { stores, user, dispatched } = setup();
  act(() => {
    setSelection(stores, ["P"]);
  });
  await user.click(treeGrid());
  expect(dispatched.at(-1)).toEqual({ type: "Select", ids: [], mode: "Replace" });
});

test("t5 a selection made elsewhere opens its ancestors and keeps focus", () => {
  const { stores } = setup();
  const before = screen.getByRole("button", { name: "Before" });
  before.focus();
  act(() => {
    setSelection(stores, ["T1"]);
  });
  expect(shownNames()).toEqual(["A", "G", "S1", "T1", "I", "P"]);
  expect(rowNamed(/^Title/).getAttribute("aria-selected")).toBe("true");
  expect(document.activeElement).toBe(before);
});

test("t5 a selection made elsewhere scrolls its row into view", () => {
  const rows: LayerRow[] = [row("A", 0, "artboard", undefined, { hasChildren: true })];
  for (let index = 0; index < 200; index += 1) rows.push(row(`n${String(index)}`, 1, "shape", "A"));
  const { stores } = setup(rows);
  const grid = treeGrid();
  expect(grid.scrollTop).toBe(0);
  act(() => {
    setSelection(stores, ["n150"]);
  });
  expect(grid.scrollTop).toBeGreaterThan(100 * ROW_HEIGHT);
});

test("t6 the row buttons act on the row, or on the selection when the row is selected", async () => {
  const { stores, user, dispatched } = setup();
  await user.click(within(rowNamed(/^Photo/)).getByRole("button", { name: "Show Photo" }));
  expect(dispatched.at(-1)).toEqual({ type: "SetProps", ids: ["I"], patch: { visible: true } });
  // Pressing a button does not select.
  expect(stores.selection.getState().state.ids).toEqual([]);

  act(() => {
    setSelection(stores, ["G", "P"]);
  });
  await user.click(within(rowNamed(/^Star 1/)).getByRole("button", { name: "Unlock Star 1" }));
  expect(dispatched.at(-1)).toEqual({ type: "SetProps", patch: { locked: false } });
  expect(stores.selection.getState().state.ids).toEqual(["G", "P"]);
});

test("t6 renaming by double-click: Enter sends the trimmed name and focus returns", async () => {
  const { user, dispatched } = setup();
  await user.dblClick(within(rowNamed(/^Star 1/)).getByText("Star 1"));
  const field = screen.getByRole("textbox", { name: "Layer name" });
  expect(document.activeElement).toBe(field);
  await user.keyboard("  Sun  {Enter}");
  expect(dispatched.at(-1)).toEqual({ type: "SetProps", ids: ["P"], patch: { name: "Sun" } });
  expect(screen.queryByRole("textbox")).toBeNull();
  expect(document.activeElement?.getAttribute("data-key")).toBe("P");
});

test("t6 F2 renames; empty, unchanged and Escape send nothing; keys type in the field", async () => {
  const { user, dispatched } = setup();
  act(() => {
    rowNamed(/^Photo/).focus();
  });
  await user.keyboard("{F2}");
  const field = screen.getByRole<HTMLInputElement>("textbox", { name: "Layer name" });
  expect(document.activeElement).toBe(field);
  await user.keyboard("{ArrowLeft}x");
  expect(field.value).toBe("xPhoto");
  await user.keyboard("{Escape}");
  expect(screen.queryByRole("textbox")).toBeNull();
  expect(document.activeElement?.getAttribute("data-key")).toBe("I");
  expect(field.value).toBe("xPhoto");

  await user.keyboard("{F2}");
  await user.keyboard("   {Enter}");
  await user.keyboard("{F2}{Enter}");
  expect(dispatched.filter((command) => command.type === "SetProps")).toEqual([]);
});

test("t6 blur commits; a node removed while renaming closes the field", async () => {
  const { stores, user, dispatched, services } = setup();
  act(() => {
    rowNamed(/^Photo/).focus();
  });
  await user.keyboard("{F2}Picture");
  await user.click(screen.getByRole("button", { name: "Before" }));
  expect(dispatched.at(-1)).toEqual({ type: "SetProps", ids: ["I"], patch: { name: "Picture" } });

  act(() => {
    services.ui.getState().setRenaming("P");
  });
  expect(screen.getByRole("textbox", { name: "Layer name" })).toBeTruthy();
  act(() => {
    setRows(
      stores,
      stores.layerTree.getState().rows.filter((r) => r.id !== "P"),
    );
  });
  expect(screen.queryByRole("textbox")).toBeNull();
  expect(services.ui.getState().renaming).toBeNull();
});

test("t6 the Rename command reveals the row and starts renaming; commits are announced", async () => {
  const { stores, user, dispatched, services, ctx } = setup();
  act(() => {
    setSelection(stores, ["S1"]);
  });
  act(() => {
    services.commands.runCommand("edit.rename", ctx);
  });
  // FR-28: the collapsed group above the node opens, and its row takes the field.
  expect(rowNamed("Group 1, group").getAttribute("aria-expanded")).toBe("true");
  const field = screen.getByRole<HTMLInputElement>("textbox", { name: "Layer name" });
  expect(field.value).toBe("Rectangle 1");
  await user.keyboard("{Control>}a{/Control}Box{Enter}");
  expect(dispatched.at(-1)).toEqual({ type: "SetProps", ids: ["S1"], patch: { name: "Box" } });
  // FR-33: the rename and the row buttons are announced.
  expect(services.ui.getState().action).toMatchObject({ kind: "renamed", name: "Box" });
  await user.click(within(rowNamed(/^Photo/)).getByRole("button", { name: "Show Photo" }));
  expect(services.ui.getState().action).toMatchObject({ kind: "shown", count: 1 });
  act(() => {
    setSelection(stores, ["G", "P"]);
  });
  await user.click(within(rowNamed(/^Star 1/)).getByRole("button", { name: "Unlock Star 1" }));
  expect(services.ui.getState().action).toMatchObject({ kind: "unlocked", count: 2 });
});

const menuItems = () =>
  within(screen.getByRole("menu", { name: "Layer actions" }))
    .getAllByRole("menuitem")
    .map((item) => item.textContent);

test("t7 a secondary click selects the row first and opens the menu from the registry", async () => {
  const { stores, user, dispatched } = setup();
  await user.pointer({
    keys: "[MouseRight]",
    target: within(rowNamed(/^Star 1/)).getByText("Star 1"),
  });
  // FR-19: the unselected row is selected first, so the menu acts on the selection.
  expect(dispatched).toEqual([{ type: "Select", ids: ["P"], mode: "Replace" }]);
  expect(stores.selection.getState().state.ids).toEqual(["P"]);
  // FR-20: items in order, with their shortcuts, disabled as their commands are; the
  // clipboard's first (SPEC-EDT-008 FR-44).
  expect(menuItems()).toEqual([
    "CutCtrl+X",
    "CopyCtrl+C",
    "PasteCtrl+V",
    "Paste in placeCtrl+Shift+V",
    "RenameF2",
    "DuplicateCtrl+D",
    "DeleteDelete",
    "GroupCtrl+G",
    "UngroupCtrl+Shift+G",
    "Show/HideCtrl+Shift+H",
    "Lock/UnlockCtrl+Shift+L",
    "Bring to frontCtrl+Shift+]",
    "Bring forwardCtrl+]",
    "Send backwardCtrl+[",
    "Send to backCtrl+Shift+[",
  ]);
  const item = (name: string) => screen.getByRole("menuitem", { name: new RegExp(`^${name}`) });
  expect(item("Ungroup").getAttribute("aria-disabled")).toBe("true");
  expect(item("Group").getAttribute("aria-disabled")).toBeNull();
  expect(document.activeElement).toBe(item("Cut"));

  // Running an item sends its command; the menu closes and focus returns to the row.
  await user.click(item("Duplicate"));
  expect(dispatched.at(-1)).toEqual({ type: "Duplicate" });
  expect(screen.queryByRole("menu")).toBeNull();
  expect(document.activeElement?.getAttribute("data-key")).toBe("P");
});

test("t7 a secondary click on a selected row keeps the selection", async () => {
  const { stores, user, dispatched } = setup();
  act(() => {
    setSelection(stores, ["G", "P"]);
  });
  await user.pointer({
    keys: "[MouseRight]",
    target: within(rowNamed(/^Star 1/)).getByText("Star 1"),
  });
  expect(dispatched).toEqual([]);
  expect(screen.getByRole("menuitem", { name: /^Rename/ }).getAttribute("aria-disabled")).toBe(
    "true",
  );
  await user.keyboard("{Escape}");
  expect(screen.queryByRole("menu")).toBeNull();
  expect(document.activeElement?.getAttribute("data-key")).toBe("P");
});

test("t7 Shift+F10 and the context-menu key open the menu at the focused row", async () => {
  const { user, dispatched } = setup();
  const photo = rowNamed(/^Photo/);
  act(() => {
    photo.focus();
  });
  await user.keyboard("{Shift>}{F10}{/Shift}");
  expect(dispatched).toEqual([{ type: "Select", ids: ["I"], mode: "Replace" }]);
  expect(screen.getByRole("menu", { name: "Layer actions" })).toBeTruthy();
  const first = document.activeElement;
  expect(first?.getAttribute("role")).toBe("menuitem");
  // The `contextmenu` event Chromium sends for the same key leaves the open menu as it is.
  const echo = new MouseEvent("contextmenu", { bubbles: true, cancelable: true, button: 0 });
  act(() => {
    photo.dispatchEvent(echo);
  });
  expect(echo.defaultPrevented).toBe(true);
  expect(document.activeElement).toBe(first);
  await user.keyboard("{Escape}");
  expect(document.activeElement?.getAttribute("data-key")).toBe("I");

  await user.keyboard("{ContextMenu}");
  expect(screen.getByRole("menu", { name: "Layer actions" })).toBeTruthy();
  // Rename, reached by its first letter, moves focus on to the field instead of back to
  // the row.
  await user.keyboard("r");
  await user.keyboard("{Enter}");
  expect(screen.queryByRole("menu")).toBeNull();
  expect(document.activeElement).toBe(screen.getByRole("textbox", { name: "Layer name" }));
});

test("t7 a secondary click on the empty area opens nothing", async () => {
  const { user, dispatched } = setup();
  await user.pointer({ keys: "[MouseRight]", target: treeGrid() });
  expect(screen.queryByRole("menu")).toBeNull();
  expect(dispatched).toEqual([]);
});

/** A row's expander, the first of its buttons. */
function expander(element: HTMLElement): HTMLElement {
  const [button] = within(element).getAllByRole("button");
  if (button === undefined) throw new Error("a row without an expander");
  return button;
}

/** The row of `id` in the stores. */
function node(stores: ViewModelStores, id: string): LayerRow {
  const found = stores.layerTree.getState().byId.get(id);
  if (found === undefined) throw new Error(`no row ${id}`);
  return found;
}

function many(count: number): LayerRow[] {
  const rows: LayerRow[] = [row("A", 0, "artboard", undefined, { hasChildren: true })];
  for (let index = 1; index < count; index += 1) {
    rows.push(row(`n${String(index)}`, 1, "shape", "A", { name: `Shape ${String(index)}` }));
  }
  return rows;
}

test("t8 5,000 rows: at most 100 row elements, also after scrolling", () => {
  setup(many(5000));
  const grid = treeGrid();
  expect(grid.getAttribute("aria-rowcount")).toBe("5000");
  expect(within(grid).getAllByRole("row").length).toBeLessThanOrEqual(100);
  act(() => {
    grid.scrollTop = 2500 * ROW_HEIGHT;
    grid.dispatchEvent(new Event("scroll"));
  });
  const shown = within(grid).getAllByRole("row");
  expect(shown.length).toBeLessThanOrEqual(100);
  expect(shown.some((element) => element.getAttribute("data-key") === "n2500")).toBe(true);
});

test("t8 a one-row patch renders that row alone", () => {
  const { stores, renders } = setup(many(5000));
  renders.length = 0;
  const changed = { ...node(stores, "n3"), name: "Renamed" };
  const start = performance.now();
  act(() => {
    upsert(stores, changed);
  });
  const elapsed = performance.now() - start;
  expect(renders).toEqual(["n3"]);
  expect(rowNamed(/^Renamed/)).toBeTruthy();
  // TR-3's time is reported, not held: jsdom's wall time is not a browser's, and T-17 times
  // a rename in Chromium (TD-47).
  console.info(`T-8 one-row patch to commit with 5,000 rows: ${elapsed.toFixed(1)} ms`);
});

test("t8 a selection change renders only the rows whose selected state changed", () => {
  const { stores, renders } = setup(many(5000));
  act(() => {
    setSelection(stores, ["n2"]);
  });
  renders.length = 0;
  act(() => {
    setSelection(stores, ["n4"]);
  });
  expect(renders.sort()).toEqual(["n2", "n4"]);
});
