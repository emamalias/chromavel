// SPEC-EDT-011 T-24 in the browser, against the test-hooks build: a rectangle dragged near
// the artboard's center reads the centered X and Y in the properties panel exactly, with the
// smart guides on the frame captured during the drag; with `Mod` held, and with Snapping
// off, it reads the unsnapped values; a resize to a guide; a rectangle drawn on the grid; one
// undo each.
import { expect, type Page, test } from "./fixtures";
import { newDesign } from "./shell";

type Point = [number, number];

/** The artboard of a new design is 1920 × 1080 at the origin; the rectangle 200 × 100. */
const START: Point = [100, 100];
const SIZE: Point = [200, 100];
const CENTERED: Point = [860, 490];
/** CSS px off the snapped place, within the threshold of 6 (FR-33). */
const OFF = 3;

const canvas = (page: Page) => page.getByRole("application", { name: "Canvas" });
const xField = (page: Page) =>
  page
    .getByRole("complementary", { name: "Properties" })
    .getByRole("spinbutton", { name: "X position", exact: true });
const yField = (page: Page) =>
  page
    .getByRole("complementary", { name: "Properties" })
    .getByRole("spinbutton", { name: "Y position", exact: true });

async function open(page: Page): Promise<void> {
  await page.setViewportSize({ width: 1280, height: 800 });
  await newDesign(page);
  await page.waitForFunction(() => {
    const viewport = window.chromavelTestHooks?.viewport();
    return viewport !== undefined && viewport.canvasSize[0] > 0 && viewport.zoom !== 1;
  });
}

/** Inserts the rectangle in the artboard, selected; returns its ID. */
async function rectangle(page: Page): Promise<string> {
  return page.evaluate(
    async ({ at, size }) => {
      const hooks = window.chromavelTestHooks;
      if (hooks === undefined) throw new Error("no test hooks");
      const artboard = hooks.stores().LayerTree.find((row) => row.kind === "artboard");
      if (artboard === undefined) throw new Error("no artboard");
      const outcome = await hooks.dispatch({
        type: "InsertNode",
        node: {
          name: "Box",
          kind: "shape",
          geometry: { type: "rectangle", corner_radii: [0, 0, 0, 0] },
          size,
          transform: [1, 0, 0, 1, at[0], at[1]],
          fill: { type: "solid", color: [0.2, 0.4, 0.8, 1] },
        } as never,
        parent: { node: artboard.id },
      });
      const id = outcome.created[0] ?? "";
      await hooks.dispatch({ type: "Select", ids: [id], mode: "Replace" });
      return id;
    },
    { at: START, size: SIZE },
  );
}

/** The node's position and size. */
async function placement(page: Page, id: string): Promise<number[]> {
  return page.evaluate(async (target) => {
    const result = await window.chromavelTestHooks?.query({ type: "GetNodeProps", id: target });
    if (result?.type !== "NodeProps") throw new Error("no node");
    const node = result.node as { transform: number[]; size: number[] };
    return [node.transform[4] ?? 0, node.transform[5] ?? 0, ...node.size];
  }, id);
}

/** `placement` rounded to 6 decimals: snapped values carry the float error of `start +
 * delta`, which the panel's display hides. */
async function rounded(page: Page, id: string): Promise<number[]> {
  return (await placement(page, id)).map((value) => Math.round(value * 1e6) / 1e6);
}

async function zoom(page: Page): Promise<number> {
  return page.evaluate(() => window.chromavelTestHooks?.viewport().zoom ?? 1);
}

async function toScreen(page: Page, [x, y]: Point): Promise<Point> {
  const view = await page.evaluate(() => window.chromavelTestHooks?.viewport());
  const box = await canvas(page).boundingBox();
  if (view === undefined || box === null) throw new Error("no canvas");
  return [box.x + (x - view.origin[0]) * view.zoom, box.y + (y - view.origin[1]) * view.zoom];
}

/** Presses at `from`, moves to `to` in steps, and leaves the button down. */
async function press(page: Page, from: Point, to: Point): Promise<void> {
  await page.mouse.move(from[0], from[1]);
  await page.mouse.down();
  for (let step = 1; step <= 8; step++) {
    await page.mouse.move(
      from[0] + ((to[0] - from[0]) * step) / 8,
      from[1] + ((to[1] - from[1]) * step) / 8,
    );
  }
}

/** The canvas's frame at its own size and view. */
async function frame(page: Page): Promise<number[]> {
  return page.evaluate(async () => {
    const hooks = window.chromavelTestHooks;
    if (hooks === undefined) throw new Error("no test hooks");
    const { origin, zoom: scale, canvasSize } = hooks.viewport();
    const image = await hooks.capture({
      kind: "screen",
      size: canvasSize,
      devicePixelRatio: 1,
      origin,
      zoom: scale,
    });
    return Array.from(image.rgba);
  });
}

function differing(a: number[], b: number[]): number {
  let count = 0;
  for (let index = 0; index < a.length; index += 4) {
    if ([0, 1, 2].some((channel) => a[index + channel] !== b[index + channel])) count++;
  }
  return count;
}

async function undo(page: Page): Promise<void> {
  await page.evaluate(() => window.chromavelTestHooks?.dispatch({ type: "Undo" }));
}

/** The rectangle's center now, and the screen point 3 CSS px right and below the place where
 * its center is centered on the artboard. */
async function towardsCenter(page: Page): Promise<[Point, Point]> {
  const from = await toScreen(page, [START[0] + SIZE[0] / 2, START[1] + SIZE[1] / 2]);
  const [cx, cy] = await toScreen(page, [960, 540]);
  return [from, [cx + OFF, cy + OFF]];
}

test("t24 a move snaps to the artboard's center with smart guides, not with Mod or Snapping off", async ({
  page,
}) => {
  await open(page);
  const id = await rectangle(page);
  const scale = await zoom(page);
  // Where the pointer put it, within the unit a CSS pixel spans (Firefox moves the mouse by
  // whole pixels).
  const unsnapped = (value: number, actual: number | undefined) => {
    expect(Math.abs((actual ?? 0) - value - OFF / scale)).toBeLessThanOrEqual(1.5 / scale);
  };

  // Snapped: centered exactly, with the smart guides on the frame while the button is down.
  let [from, to] = await towardsCenter(page);
  await press(page, from, to);
  await expect.poll(() => rounded(page, id)).toEqual([...CENTERED, ...SIZE]);
  const during = await frame(page);
  await page.mouse.up();
  await expect(xField(page)).toHaveValue(String(CENTERED[0]));
  await expect(yField(page)).toHaveValue(String(CENTERED[1]));
  // The same place without the gesture: no smart guides.
  expect(differing(during, await frame(page))).toBeGreaterThan(50);
  await undo(page);
  await expect.poll(() => rounded(page, id)).toEqual([...START, ...SIZE]);

  // With Mod held: where the pointer put it (FR-37).
  [from, to] = await towardsCenter(page);
  await page.keyboard.down("Control");
  await press(page, from, to);
  await page.mouse.up();
  await page.keyboard.up("Control");
  const held = await placement(page, id);
  unsnapped(CENTERED[0], held[0]);
  unsnapped(CENTERED[1], held[1]);
  expect(held.slice(0, 2)).not.toEqual(CENTERED);
  await undo(page);
  await expect.poll(() => rounded(page, id)).toEqual([...START, ...SIZE]);

  // With Snapping turned off by its shortcut (FR-30).
  await canvas(page).focus();
  await page.keyboard.press("Control+Shift+Semicolon");
  await expect
    .poll(() =>
      page.evaluate(() => window.chromavelTestHooks?.stores().ViewOptions.options.snapping),
    )
    .toBe(false);
  [from, to] = await towardsCenter(page);
  await press(page, from, to);
  await page.mouse.up();
  const off = await placement(page, id);
  unsnapped(CENTERED[0], off[0]);
  unsnapped(CENTERED[1], off[1]);
  expect(off.slice(0, 2)).not.toEqual(CENTERED);
  await expect(xField(page)).not.toHaveValue(String(CENTERED[0]));
  await undo(page);
  await expect.poll(() => rounded(page, id)).toEqual([...START, ...SIZE]);
});

test("t24 a resize snaps its edge to a guide", async ({ page }) => {
  await open(page);
  const id = await rectangle(page);
  await page.evaluate(() =>
    window.chromavelTestHooks?.dispatch({ type: "AddGuide", axis: "vertical", position: 700 }),
  );
  // The right edge's handle, dragged to 3 CSS px left of the guide.
  const from = await toScreen(page, [START[0] + SIZE[0], START[1] + SIZE[1] / 2]);
  const [gx] = await toScreen(page, [700, 0]);
  await press(page, from, [gx - OFF, from[1]]);
  await page.mouse.up();
  await expect.poll(() => rounded(page, id)).toEqual([...START, 600, SIZE[1]]);
  await undo(page);
  await expect.poll(() => rounded(page, id)).toEqual([...START, ...SIZE]);
});

test("t24 a rectangle drawn with the layout grid on lands on its lines", async ({ page }) => {
  await open(page);
  // At 100 %, where every line of the default grid (10 units) is drawn (FR-12).
  await page.evaluate(async () => {
    const hooks = window.chromavelTestHooks;
    await hooks?.dispatch({ type: "ZoomTo", zoom: 1 });
    await hooks?.dispatch({ type: "SetViewOptions", options: { grid: true } });
  });
  await expect.poll(() => zoom(page)).toBe(1);
  const ids = () =>
    page.evaluate(() => (window.chromavelTestHooks?.stores().LayerTree ?? []).map((row) => row.id));
  const before = await ids();
  await canvas(page).focus();
  await page.keyboard.press("r");
  const from = await toScreen(page, [803, 407]);
  const to = await toScreen(page, [1047, 613]);
  await press(page, from, to);
  await page.mouse.up();
  await expect.poll(async () => (await ids()).length).toBe(before.length + 1);
  const id = (await ids()).find((row) => !before.includes(row)) ?? "";
  expect(await rounded(page, id)).toEqual([800, 410, 250, 200]);
  await undo(page);
  await expect.poll(ids).toEqual(before);
});
