// SPEC-EDT-005 in the browser, against the test-hooks build. T-12: selection both ways
// between the canvas and the layers panel. T-13: renaming, the row buttons on the canvas,
// and the layer commands from the menu bar, by shortcut and from the context menu.
import { expect, type Page, test } from "./fixtures";

type Point = [number, number];

interface Scene {
  artboard: string;
  /** A and B grouped in G; C, hidden; D, locked. */
  ids: { a: string; b: string; c: string; d: string; g: string };
  /** The screen point of A's center (CSS pixels of the page). */
  a: Point;
  /** A's center in the canvas (CSS pixels of the canvas). */
  aInCanvas: Point;
}

/**
 * Opens a new design with four rectangles in its artboard: A and B grouped (the group
 * starts collapsed), C hidden and D locked.
 */
async function openScene(page: Page): Promise<Scene> {
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.goto("/edit/new");
  await page.waitForFunction(() => {
    const viewport = window.chromavelTestHooks?.viewport();
    return viewport !== undefined && viewport.canvasSize[0] > 0 && viewport.zoom !== 1;
  });
  const placed = await page.evaluate(async () => {
    const hooks = window.chromavelTestHooks;
    if (hooks === undefined) throw new Error("no test hooks");
    const artboard = hooks.stores().LayerTree.find((row) => row.kind === "artboard");
    if (artboard === undefined) throw new Error("no artboard");
    await hooks.dispatch({ type: "Select", ids: [artboard.id], mode: "Replace" });
    const frame = hooks.stores().Selection.bounds;
    if (frame === null) throw new Error("no artboard bounds");
    const size = Math.min(frame.width, frame.height) / 5;
    const cells: [number, number][] = [
      [1, 1],
      [3, 1],
      [1, 3],
      [3, 3],
    ];
    const ids: string[] = [];
    for (const [index, [i, j]] of cells.entries()) {
      const outcome = await hooks.dispatch({
        type: "InsertNode",
        node: {
          name: ["A", "B", "C", "D"][index] ?? "",
          kind: "shape",
          geometry: { type: "rectangle", corner_radii: [0, 0, 0, 0] },
          size: [size, size],
          transform: [1, 0, 0, 1, i * size, j * size],
          fill: { type: "solid", color: [0.2, 0.4, 0.8, 1] },
          visible: index !== 2,
          locked: index === 3,
        },
        parent: { node: artboard.id },
      });
      ids.push(outcome.created[0] ?? "");
    }
    const grouped = await hooks.dispatch({ type: "Group", ids: ids.slice(0, 2), name: "G" });
    await hooks.dispatch({ type: "Select", ids: [], mode: "Replace" });
    const { zoom, origin } = hooks.viewport();
    const center: [number, number] = [
      (frame.x + 1.5 * size - origin[0]) * zoom,
      (frame.y + 1.5 * size - origin[1]) * zoom,
    ];
    return { artboard: artboard.id, ids, group: grouped.created[0] ?? "", center };
  });
  const box = await page.getByRole("application", { name: "Canvas" }).boundingBox();
  if (box === null) throw new Error("no canvas");
  const [a, b, c, d] = placed.ids;
  if (a === undefined || b === undefined || c === undefined || d === undefined) {
    throw new Error("no nodes");
  }
  return {
    artboard: placed.artboard,
    ids: { a, b, c, d, g: placed.group },
    a: [box.x + placed.center[0], box.y + placed.center[1]],
    aInCanvas: placed.center,
  };
}

async function selected(page: Page): Promise<string[]> {
  return page.evaluate(() => window.chromavelTestHooks?.stores().Selection.ids ?? []);
}

async function selectionBecomes(page: Page, ids: string[]): Promise<void> {
  await expect.poll(async () => [...(await selected(page))].sort()).toEqual([...ids].sort());
}

test("t12 selection follows between the canvas and the layers panel", async ({ page }) => {
  const { artboard, ids, a } = await openScene(page);
  const tree = page.getByRole("treegrid", { name: "Layers" });
  const row = (name: RegExp) => tree.getByRole("row", { name });

  // The group starts collapsed: A's row is not shown.
  await expect(row(/^G 1, group/)).toBeVisible();
  await expect(row(/^A 1, shape/)).toHaveCount(0);

  // A click on the canvas selects the group and marks its row.
  await page.mouse.click(a[0], a[1]);
  await selectionBecomes(page, [ids.g]);
  await expect(row(/^G 1, group/)).toHaveAttribute("aria-selected", "true");

  // A double-click into the group selects A and reveals its row in the collapsed group.
  await page.mouse.dblclick(a[0], a[1]);
  await selectionBecomes(page, [ids.a]);
  await expect(row(/^A 1, shape/)).toHaveAttribute("aria-selected", "true");
  await expect(row(/^G 1, group/)).toHaveAttribute("aria-expanded", "true");

  // A row click selects on the canvas.
  await row(/^B 1, shape/).click();
  await selectionBecomes(page, [ids.b]);

  // A hidden node, a locked node and the artboard are selected from the panel.
  await row(/^C 1, shape, hidden/).click();
  await selectionBecomes(page, [ids.c]);
  await row(/^D 1, shape, locked/).click();
  await selectionBecomes(page, [ids.d]);
  await row(/^Artboard/).click();
  await selectionBecomes(page, [artboard]);

  // Range: from the last row clicked without Shift to the Shift-clicked row, as shown
  // (front to back: D, C, then G with B and A).
  await row(/^D 1, shape/).click();
  await row(/^C 1, shape/).click({ modifiers: ["Shift"] });
  await selectionBecomes(page, [ids.c, ids.d]);
  await row(/^B 1, shape/).click();
  await row(/^A 1, shape/).click({ modifiers: ["Shift"] });
  await selectionBecomes(page, [ids.a, ids.b]);
  // Toggle: Mod-click adds and removes one row.
  await row(/^D 1, shape/).click({ modifiers: ["ControlOrMeta"] });
  await selectionBecomes(page, [ids.a, ids.b, ids.d]);
  await row(/^B 1, shape/).click({ modifiers: ["ControlOrMeta"] });
  await selectionBecomes(page, [ids.a, ids.d]);
});

/** The canvas's pixel at `point` (CSS pixels of the canvas), as drawn now, RGBA. */
async function pixel(page: Page, point: Point): Promise<number[]> {
  return page.evaluate(async ([x, y]) => {
    const hooks = window.chromavelTestHooks;
    if (hooks === undefined) throw new Error("no test hooks");
    const { zoom, origin } = hooks.viewport();
    const canvas = document.querySelector("canvas");
    if (canvas === null) throw new Error("no canvas");
    const { width, height } = canvas.getBoundingClientRect();
    const image = await hooks.capture({
      kind: "screen",
      size: [Math.round(width), Math.round(height)],
      devicePixelRatio: 1,
      origin,
      zoom,
    });
    const at = (Math.round(y) * image.width + Math.round(x)) * 4;
    return Array.from(image.rgba.slice(at, at + 4));
  }, point);
}

/** The document's tree as the panel shows it: ID, parent, name, flags, in order. */
async function tree(page: Page): Promise<string> {
  return page.evaluate(() =>
    JSON.stringify(
      window.chromavelTestHooks
        ?.stores()
        .LayerTree.map((row) => [row.id, row.parent, row.name, row.visible, row.locked]),
    ),
  );
}

/** Undoes once, and expects the tree as it was. */
async function undoesInOneStep(page: Page, before: string, what: string): Promise<void> {
  await expect.poll(() => tree(page), `${what} changes the document`).not.toBe(before);
  await page.evaluate(() => window.chromavelTestHooks?.dispatch({ type: "Undo" }));
  await expect.poll(() => tree(page), `${what} is undone in one step`).toBe(before);
}

test("t13 renaming, the row buttons on the canvas, and the layer commands", async ({ page }) => {
  const { ids, a, aInCanvas } = await openScene(page);
  const tree_ = page.getByRole("treegrid", { name: "Layers" });
  const row = (name: RegExp) => tree_.getByRole("row", { name });
  const field = page.getByRole("textbox", { name: "Layer name" });

  // Rename by double-click on the name, and by F2.
  await row(/^C 1, shape/)
    .getByText("C 1", { exact: true })
    .dblclick();
  await field.fill("Circle");
  await page.keyboard.press("Enter");
  await expect(row(/^Circle, shape/)).toBeFocused();
  await page.keyboard.press("F2");
  await field.fill("C 1");
  await page.keyboard.press("Enter");
  await expect(row(/^C 1, shape/)).toBeFocused();

  // The eye takes the group off the canvas and puts it back exactly.
  const shown = await pixel(page, aInCanvas);
  // A visible, unlocked row draws its buttons while hovered or focused.
  await row(/^G 1, group/).hover();
  await row(/^G 1, group/)
    .getByRole("button", { name: "Hide G 1" })
    .click();
  await expect.poll(() => pixel(page, aInCanvas)).not.toEqual(shown);
  await row(/^G 1, group, hidden/)
    .getByRole("button", { name: "Show G 1" })
    .click();
  await expect.poll(() => pixel(page, aInCanvas)).toEqual(shown);

  // The lock makes a click on it on the canvas select nothing.
  await row(/^G 1, group/).hover();
  await row(/^G 1, group/)
    .getByRole("button", { name: "Lock G 1" })
    .click();
  await page.mouse.click(a[0], a[1]);
  await selectionBecomes(page, []);
  await row(/^G 1, group, locked/)
    .getByRole("button", { name: "Unlock G 1" })
    .click();
  await page.mouse.click(a[0], a[1]);
  await selectionBecomes(page, [ids.g]);

  // The commands on C, the middle of the artboard's children (front to back: D, C, G),
  // and Ungroup on G: from the menu bar, by shortcut and from the context menu.
  const menus = page.getByRole("toolbar", { name: "Menus" });
  const commands: { name: string; menu: string; keys: string; on: RegExp }[] = [
    { name: "Duplicate", menu: "Edit", keys: "ControlOrMeta+d", on: /^C 1, shape/ },
    { name: "Delete", menu: "Edit", keys: "Delete", on: /^C 1, shape/ },
    { name: "Group", menu: "Arrange", keys: "ControlOrMeta+g", on: /^C 1, shape/ },
    { name: "Ungroup", menu: "Arrange", keys: "ControlOrMeta+Shift+g", on: /^G 1, group/ },
    {
      name: "Bring to front",
      menu: "Arrange",
      keys: "ControlOrMeta+Shift+BracketRight",
      on: /^C 1, shape/,
    },
    {
      name: "Bring forward",
      menu: "Arrange",
      keys: "ControlOrMeta+BracketRight",
      on: /^C 1, shape/,
    },
    {
      name: "Send backward",
      menu: "Arrange",
      keys: "ControlOrMeta+BracketLeft",
      on: /^C 1, shape/,
    },
    {
      name: "Send to back",
      menu: "Arrange",
      keys: "ControlOrMeta+Shift+BracketLeft",
      on: /^C 1, shape/,
    },
  ];
  for (const command of commands) {
    const item = page.getByRole("menuitem", { name: new RegExp(`^${command.name}`) });

    await row(command.on).click();
    let before = await tree(page);
    await menus.getByRole("button", { name: command.menu }).click();
    await item.click();
    await undoesInOneStep(page, before, `${command.name} from the menu bar`);

    await row(command.on).click();
    before = await tree(page);
    await page.keyboard.press(command.keys);
    await undoesInOneStep(page, before, `${command.name} by shortcut`);

    before = await tree(page);
    await row(command.on).click({ button: "right" });
    await expect(page.getByRole("menu", { name: "Layer actions" })).toBeVisible();
    await item.click();
    await undoesInOneStep(page, before, `${command.name} from the context menu`);
  }
});
