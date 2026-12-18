// SPEC-EDT-005 in the browser, against the test-hooks build. T-12: selection both ways
// between the canvas and the layers panel.
import { expect, type Page, test } from "./fixtures";

type Point = [number, number];

interface Scene {
  artboard: string;
  /** A and B grouped in G; C, hidden; D, locked. */
  ids: { a: string; b: string; c: string; d: string; g: string };
  /** The screen point of A's center (CSS pixels of the page). */
  a: Point;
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
