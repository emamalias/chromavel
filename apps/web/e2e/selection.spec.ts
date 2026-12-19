// SPEC-EDT-002 in the browser, against the test-hooks build. T-12: the select tool from the
// rail and by V; click, Shift-click, marquee, Escape and Mod+A in the editor, through the
// engine's select tool, and the Edit menu's commands. T-13: keyboard-only selection on the
// canvas, the live region's announcements, and axe on the editor with the select tool.
// M3.4: T-26, keyboard-only moving, flipping and rotating; T-27, their announcements and
// axe with the Arrange menu open; moving and resizing with the pointer.
import { expect, type Page, test } from "./fixtures";
import { expectNoAxeViolations, newDesign } from "./shell";

type Point = [number, number];

/** The three rectangles' IDs and screen points (CSS pixels of the page) to click. */
interface Scene {
  ids: [string, string, string];
  centers: [Point, Point, Point];
  /** On the artboard's background, below R1. */
  background: Point;
  /** On the pasteboard, left of the artboard. */
  outside: Point;
}

/**
 * Opens a new design, inserts three filled rectangles in its artboard (A and B side by
 * side, C below A; the engine names them A 1, B 1 and C 1), and maps the points to the screen through the viewport.
 */
async function openScene(page: Page): Promise<Scene> {
  await page.setViewportSize({ width: 1280, height: 800 });
  await newDesign(page);
  await page.waitForFunction(() => {
    const viewport = window.chromavelTestHooks?.viewport();
    return viewport !== undefined && viewport.canvasSize[0] > 0 && viewport.zoom !== 1;
  });
  const placed = await page.evaluate(async () => {
    const hooks = window.chromavelTestHooks;
    if (hooks === undefined) throw new Error("no test hooks");
    const artboard = hooks.stores().LayerTree.find((row) => row.kind === "artboard");
    if (artboard === undefined) throw new Error("no artboard");
    // The artboard's page-space bounds, from selecting it.
    await hooks.dispatch({ type: "Select", ids: [artboard.id], mode: "Replace" });
    const frame = hooks.stores().Selection.bounds;
    if (frame === null) throw new Error("no artboard bounds");
    const size = Math.min(frame.width, frame.height) / 5;
    const cells: [number, number][] = [
      [1, 1],
      [3, 1],
      [1, 3],
    ];
    const ids: string[] = [];
    for (const [index, [i, j]] of cells.entries()) {
      const outcome = await hooks.dispatch({
        type: "InsertNode",
        node: {
          name: ["A", "B", "C"][index] ?? "",
          kind: "shape",
          geometry: { type: "rectangle", corner_radii: [0, 0, 0, 0] },
          size: [size, size],
          transform: [1, 0, 0, 1, i * size, j * size],
          fill: { type: "solid", color: [0.2, 0.4, 0.8, 1] },
        },
        parent: { node: artboard.id },
      });
      ids.push(outcome.created[0] ?? "");
    }
    await hooks.dispatch({ type: "Select", ids: [], mode: "Replace" });
    const { zoom, origin } = hooks.viewport();
    const screen = (x: number, y: number): [number, number] => [
      (frame.x + x - origin[0]) * zoom,
      (frame.y + y - origin[1]) * zoom,
    ];
    return {
      ids,
      centers: cells.map(([i, j]) => screen((i + 0.5) * size, (j + 0.5) * size)),
      background: screen(size * 1.5, size * 2.5),
      outside: screen(-size * 0.5, size * 0.5),
    };
  });
  const box = await page.getByRole("application", { name: "Canvas" }).boundingBox();
  if (box === null) throw new Error("no canvas");
  const shift = ([x, y]: Point): Point => [box.x + x, box.y + y];
  const [a, b, c] = placed.ids;
  const [ca, cb, cc] = placed.centers;
  if (a === undefined || b === undefined || c === undefined) throw new Error("no nodes");
  if (ca === undefined || cb === undefined || cc === undefined) throw new Error("no centers");
  return {
    ids: [a, b, c],
    centers: [shift(ca), shift(cb), shift(cc)],
    background: shift(placed.background),
    outside: shift(placed.outside),
  };
}

async function selected(page: Page): Promise<string[]> {
  return page.evaluate(() => window.chromavelTestHooks?.stores().Selection.ids ?? []);
}

async function selectionBecomes(page: Page, ids: string[]): Promise<void> {
  await expect.poll(() => selected(page)).toEqual(ids);
}

async function click(page: Page, [x, y]: Point, shift = false): Promise<void> {
  if (shift) await page.keyboard.down("Shift");
  await page.mouse.click(x, y);
  if (shift) await page.keyboard.up("Shift");
}

test("t12 the select tool selects with clicks, Shift, a marquee, Escape and Mod+A", async ({
  page,
}) => {
  const { ids, centers, background, outside } = await openScene(page);
  const [r1, r2, r3] = ids;
  const [c1, c2, c3] = centers;
  const rail = page.getByRole("toolbar", { name: "Tools" });
  const select = rail.getByRole("button", { name: "Select" });
  const canvas = page.getByRole("application", { name: "Canvas" });

  // The select tool is the default, and is chosen again from the rail and by V.
  await expect(select).toHaveAttribute("aria-pressed", "true");
  await rail.getByRole("button", { name: "Hand" }).click();
  await select.click();
  await expect(select).toHaveAttribute("aria-pressed", "true");
  await canvas.focus();
  await page.keyboard.press("h");
  await expect(select).toHaveAttribute("aria-pressed", "false");
  await page.keyboard.press("v");
  await expect(select).toHaveAttribute("aria-pressed", "true");

  // A click selects; Shift-click adds and removes; a click on the background clears.
  await click(page, c1);
  await selectionBecomes(page, [r1]);
  await click(page, c3, true);
  await selectionBecomes(page, [r1, r3]);
  await click(page, c1, true);
  await selectionBecomes(page, [r3]);
  await click(page, background);
  await selectionBecomes(page, []);

  // A marquee from the pasteboard to R2's center selects what it touches: R1 and R2.
  await page.mouse.move(outside[0], outside[1]);
  await page.mouse.down();
  await page.mouse.move(c2[0], c2[1], { steps: 6 });
  await page.mouse.up();
  await selectionBecomes(page, [r1, r2]);

  // Escape clears; Mod+A selects all three.
  await page.keyboard.press("Escape");
  await selectionBecomes(page, []);
  await page.keyboard.press("ControlOrMeta+a");
  await selectionBecomes(page, [r1, r2, r3]);

  // The Edit menu's Deselect all and Select all.
  const edit = page.getByRole("toolbar", { name: "Menus" }).getByRole("button", { name: "Edit" });
  await edit.click();
  await page.getByRole("menuitem", { name: "Deselect all", exact: true }).click();
  await selectionBecomes(page, []);
  await edit.click();
  await page.getByRole("menuitem", { name: "Select all", exact: true }).click();
  await selectionBecomes(page, [r1, r2, r3]);
});

test("t13 keyboard-only selection is announced and the editor passes axe", async ({ page }) => {
  const { ids } = await openScene(page);
  const [r1, r2, r3] = ids;
  const canvas = page.getByRole("application", { name: "Canvas" });
  const region = page.getByRole("main", { name: "Canvas" }).locator("[aria-live=polite]");

  await canvas.focus();
  await page.keyboard.press("ControlOrMeta+a");
  await selectionBecomes(page, [r1, r2, r3]);
  await expect(region).toHaveText("3 selected: A 1, B 1, C 1");

  // Shift+Tab from R1, the backmost, wraps round to R3; Tab from R3 wraps to R1, then R2.
  await page.keyboard.press("Shift+Tab");
  await selectionBecomes(page, [r3]);
  await expect(canvas).toBeFocused();
  await page.keyboard.press("Tab");
  await selectionBecomes(page, [r1]);
  await expect(region).toHaveText("1 selected: A 1");
  await page.keyboard.press("Tab");
  await selectionBecomes(page, [r2]);
  await expect(canvas).toBeFocused();

  // Escape clears; with nothing selected, Tab leaves the canvas.
  await page.keyboard.press("Escape");
  await selectionBecomes(page, []);
  await expect(region).toHaveText("Selection cleared");
  await page.keyboard.press("Tab");
  await expect(canvas).not.toBeFocused();

  await canvas.focus();
  await page.keyboard.press("ControlOrMeta+a");
  await selectionBecomes(page, [r1, r2, r3]);
  await expectNoAxeViolations(page, "editor with a selection and the select tool");
});

/** The node's transform `[a, b, c, d, e, f]`, from the engine. */
async function transformOf(page: Page, id: string): Promise<number[]> {
  return page.evaluate(async (node) => {
    const hooks = window.chromavelTestHooks;
    if (hooks === undefined) throw new Error("no test hooks");
    const result = await hooks.query({ type: "GetNodeProps", id: node });
    if (result.type !== "NodeProps") throw new Error("no node");
    return result.node.transform ?? [1, 0, 0, 1, 0, 0];
  }, id);
}

/** Polls until the node's transform is within 1e-6 of `expected`. */
async function transformBecomes(page: Page, id: string, expected: number[]): Promise<void> {
  await expect
    .poll(async () => {
      const actual = await transformOf(page, id);
      return actual.every((value, index) => Math.abs(value - (expected[index] ?? NaN)) < 1e-6);
    })
    .toBe(true);
}

test("t26 t27 keyboard-only moving, flipping and rotating, announced", async ({
  page,
  browserName,
}) => {
  const { ids } = await openScene(page);
  const [r1] = ids;
  const canvas = page.getByRole("application", { name: "Canvas" });
  const region = page.getByRole("main", { name: "Canvas" }).locator("[aria-live=polite]");

  // Select R1 by keyboard: all, then Shift+Tab to R3 and Tab round to R1.
  await canvas.focus();
  await page.keyboard.press("ControlOrMeta+a");
  await page.keyboard.press("Shift+Tab");
  await page.keyboard.press("Tab");
  await selectionBecomes(page, [r1]);
  const [, , , , e, f] = await transformOf(page, r1);
  if (e === undefined || f === undefined) throw new Error("no transform");
  const bounds = await page.evaluate(() => window.chromavelTestHooks?.stores().Selection.bounds);
  if (bounds === null || bounds === undefined) throw new Error("no bounds");
  const size = bounds.width;

  // Nudges: 1 unit, 10 with Shift; the page does not scroll and the new position is announced.
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("Shift+ArrowDown");
  await transformBecomes(page, r1, [1, 0, 0, 1, e + 2, f + 10]);
  await expect(region).toHaveText(/^Moved to /);
  await expect(canvas).toBeFocused();

  // Shift+H flips horizontally about the selection box's center.
  await page.keyboard.press("Shift+H");
  await transformBecomes(page, r1, [-1, 0, 0, 1, e + 2 + size, f + 10]);
  await expect(region).toHaveText("Flipped horizontally");

  // The Arrange menu by keyboard: Rotate 90° clockwise, about the center.
  const arrange = page
    .getByRole("toolbar", { name: "Menus" })
    .getByRole("button", { name: "Arrange" });
  await arrange.focus();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("menu", { name: "Arrange" })).toBeVisible();
  // A full axe run on the editor crashes Firefox's content process (TD-28).
  if (browserName !== "firefox") {
    await expectNoAxeViolations(page, "editor with the Arrange menu open");
  }
  const rotate = page.getByRole("menuitem", { name: "Rotate 90° clockwise" });
  while (!(await rotate.evaluate((item) => item === document.activeElement))) {
    await page.keyboard.press("ArrowDown");
  }
  await page.keyboard.press("Enter");
  const cx = e + 2 + size / 2;
  const cy = f + 10 + size / 2;
  // R(90°) · flip: [0, -1, -1, 0], the center fixed.
  await transformBecomes(page, r1, [0, -1, -1, 0, cx + size / 2, cy + size / 2]);
  await expect(region).toHaveText("Rotated 90° clockwise");
});

test("the pointer moves a node and resizes it by a handle", async ({ page }) => {
  const { ids, centers } = await openScene(page);
  const [, r2] = ids;
  const [, c2] = centers;
  const zoom = await page.evaluate(() => window.chromavelTestHooks?.viewport().zoom ?? 1);
  const [, , , , e, f] = await transformOf(page, r2);
  if (e === undefined || f === undefined) throw new Error("no transform");

  // A drag on R2 selects and moves it, in page units.
  await page.mouse.move(c2[0], c2[1]);
  await page.mouse.down();
  await page.mouse.move(c2[0] + 20, c2[1] + 10, { steps: 4 });
  await page.mouse.move(c2[0] + 40, c2[1], { steps: 4 });
  await page.mouse.up();
  await selectionBecomes(page, [r2]);
  await transformBecomes(page, r2, [1, 0, 0, 1, e + 40 / zoom, f]);

  // The bottom right handle doubles the width from the top left corner.
  const bounds = await page.evaluate(() => window.chromavelTestHooks?.stores().Selection.bounds);
  if (bounds === null || bounds === undefined) throw new Error("no bounds");
  const handle: Point = [
    c2[0] + 40 + (bounds.width / 2) * zoom,
    c2[1] + (bounds.height / 2) * zoom,
  ];
  await page.mouse.move(handle[0], handle[1]);
  await page.mouse.down();
  await page.mouse.move(handle[0] + bounds.width * zoom, handle[1], { steps: 6 });
  await page.mouse.up();
  await expect
    .poll(() => page.evaluate(() => window.chromavelTestHooks?.stores().Selection.bounds?.width))
    .toBeCloseTo(bounds.width * 2, 0);
  await transformBecomes(page, r2, [1, 0, 0, 1, e + 40 / zoom, f]);
});
