// SPEC-EDT-011 T-23 in the browser, against the test-hooks build: the rulers by the View menu
// and by `Shift`+`R`, the canvas keeping its center; a guide dragged from each ruler, moved
// with the select tool and dragged back out; lock, hide and clear; undo of each; the guides
// after a reload (autosave) and after "Save to file…" and "Open file…", `chromavel validate`
// of the saved file and `chromavel export` of it without a guide; the layout grid and the
// pixel grid appearing and disappearing with the zoom on captured frames.
import { readFile } from "node:fs/promises";

import { allSaved, cli, hooksReady } from "./designs";
import { expect, type Page, standInGraphics, test } from "./fixtures";
import { openFile, withoutPickers } from "./photos";
import { decodePng } from "./png";
import { newDesign } from "./shell";

type Point = [number, number];
interface Guide {
  id: string;
  axis: "horizontal" | "vertical";
  position: number;
}
interface Frame {
  x: number;
  y: number;
  width: number;
  height: number;
}

const canvas = (page: Page) => page.getByRole("application", { name: "Canvas" });

async function open(page: Page): Promise<void> {
  await page.setViewportSize({ width: 1280, height: 800 });
  await newDesign(page);
  await page.waitForFunction(() => {
    const viewport = window.chromavelTestHooks?.viewport();
    return viewport !== undefined && viewport.canvasSize[0] > 0 && viewport.zoom !== 1;
  });
}

async function guides(page: Page): Promise<Guide[]> {
  return page.evaluate(() => window.chromavelTestHooks?.stores().Guides.guides ?? []);
}

async function option(page: Page, name: string): Promise<unknown> {
  return page.evaluate(
    (key) =>
      (window.chromavelTestHooks?.stores().ViewOptions.options as Record<string, unknown>)[key],
    name,
  );
}

/** The page point at the canvas's center. */
async function center(page: Page): Promise<Point> {
  return page.evaluate(() => {
    const viewport = window.chromavelTestHooks?.viewport();
    if (viewport === undefined) throw new Error("no viewport");
    return [
      viewport.origin[0] + viewport.canvasSize[0] / 2 / viewport.zoom,
      viewport.origin[1] + viewport.canvasSize[1] / 2 / viewport.zoom,
    ];
  });
}

/** The client point of the page point `point`. */
async function toScreen(page: Page, [x, y]: Point): Promise<Point> {
  const view = await page.evaluate(() => window.chromavelTestHooks?.viewport());
  const box = await canvas(page).boundingBox();
  if (view === undefined || box === null) throw new Error("no canvas");
  return [box.x + (x - view.origin[0]) * view.zoom, box.y + (y - view.origin[1]) * view.zoom];
}

/** The page point under the client point `point`. */
async function toPage(page: Page, [x, y]: Point): Promise<Point> {
  const view = await page.evaluate(() => window.chromavelTestHooks?.viewport());
  const box = await canvas(page).boundingBox();
  if (view === undefined || box === null) throw new Error("no canvas");
  return [view.origin[0] + (x - box.x) / view.zoom, view.origin[1] + (y - box.y) / view.zoom];
}

async function artboardFrame(page: Page): Promise<Frame> {
  return page.evaluate(async () => {
    const hooks = window.chromavelTestHooks;
    if (hooks === undefined) throw new Error("no test hooks");
    const artboard = hooks.stores().LayerTree.find((row) => row.kind === "artboard");
    if (artboard === undefined) throw new Error("no artboard");
    await hooks.dispatch({ type: "Select", ids: [artboard.id], mode: "Replace" });
    const frame = hooks.stores().Selection.bounds;
    await hooks.dispatch({ type: "Select", ids: [], mode: "Replace" });
    if (frame === null) throw new Error("no bounds");
    return { x: frame.x, y: frame.y, width: frame.width, height: frame.height };
  });
}

async function drag(page: Page, from: Point, to: Point): Promise<void> {
  await page.mouse.move(from[0], from[1]);
  await page.mouse.down();
  const steps = 8;
  for (let step = 1; step <= steps; step++) {
    await page.mouse.move(
      from[0] + ((to[0] - from[0]) * step) / steps,
      from[1] + ((to[1] - from[1]) * step) / steps,
    );
  }
  await page.mouse.up();
}

/** A drag where no guide can be taken; whatever the press took instead is put back. */
async function dragPastGuides(page: Page, from: Point, to: Point): Promise<void> {
  const before = await artboardFrame(page);
  await drag(page, from, to);
  if (JSON.stringify(await artboardFrame(page)) !== JSON.stringify(before)) await undo(page);
  await page.evaluate(() =>
    window.chromavelTestHooks?.dispatch({ type: "Select", ids: [], mode: "Replace" }),
  );
}

async function viewMenu(page: Page, item: RegExp): Promise<void> {
  await page.getByRole("toolbar", { name: "Menus" }).getByRole("button", { name: "View" }).click();
  await page
    .getByRole("menuitemcheckbox", { name: item })
    .or(page.getByRole("menuitem", { name: item }))
    .click();
  // A menu of toggles stays open after a choice.
  const menu = page.getByRole("menu").first();
  if (await menu.isVisible()) await page.keyboard.press("Escape");
  await expect(page.getByRole("menu")).toHaveCount(0);
}

async function undo(page: Page): Promise<void> {
  await page.evaluate(() => window.chromavelTestHooks?.dispatch({ type: "Undo" }));
}

/**
 * Drags a horizontal guide from the top ruler and a vertical one from the left ruler, to the
 * page point at 41 % and 37 % of the artboard, away from its edges and center; returns them.
 */
async function twoGuides(page: Page): Promise<Guide[]> {
  const frame = await artboardFrame(page);
  const target: Point = [frame.x + frame.width * 0.41, frame.y + frame.height * 0.37];
  const [tx, ty] = await toScreen(page, target);
  const top = await page.getByTestId("ruler-top").boundingBox();
  const left = await page.getByTestId("ruler-left").boundingBox();
  if (top === null || left === null) throw new Error("no rulers");
  // Released over the canvas, away from every target: rounded to a whole unit (FR-28).
  // The guide being dragged is in the model already, so wait for the released position.
  const [px, py] = await toPage(page, [tx, ty]);
  const zoom = await page.evaluate(() => window.chromavelTestHooks?.viewport().zoom ?? 1);
  const near = (axis: Guide["axis"], value: number) => async () =>
    (await guides(page)).some(
      (guide) =>
        guide.axis === axis &&
        Number.isInteger(guide.position) &&
        Math.abs(guide.position - value) <= 0.5 + 1 / zoom,
    );
  await drag(page, [tx, top.y + top.height / 2], [tx, ty]);
  await expect.poll(near("horizontal", py)).toBe(true);
  await drag(page, [left.x + left.width / 2, ty], [tx, ty]);
  await expect.poll(near("vertical", px)).toBe(true);
  const [horizontal, vertical] = await guides(page);
  if (horizontal === undefined || vertical === undefined) throw new Error("no guides");
  expect(horizontal.axis).toBe("horizontal");
  expect(vertical.axis).toBe("vertical");
  return [horizontal, vertical];
}

async function showRulers(page: Page): Promise<void> {
  await canvas(page).focus();
  await page.keyboard.press("Shift+R");
  await expect(page.getByTestId("ruler-top")).toBeVisible();
}

test("t23 the rulers turn on by the menu and Shift+R and the canvas keeps its center", async ({
  page,
}) => {
  await open(page);
  const top = page.getByTestId("ruler-top");
  await expect(top).toHaveCount(0);
  const before = await center(page);
  const zoom = await page.evaluate(() => window.chromavelTestHooks?.viewport().zoom ?? 1);

  await viewMenu(page, /^Rulers/);
  await expect(top).toBeVisible();
  await expect(page.getByTestId("ruler-left")).toBeVisible();
  await expect(page.getByRole("button", { name: "Ruler units" })).toBeVisible();
  await expect.poll(() => option(page, "rulers")).toBe(true);
  // The canvas shrinks by the rulers and shows the same page point at its center.
  await expect
    .poll(async () => {
      const after = await center(page);
      return Math.max(Math.abs(after[0] - before[0]), Math.abs(after[1] - before[1])) * zoom;
    })
    .toBeLessThanOrEqual(1);

  await canvas(page).focus();
  await page.keyboard.press("Shift+R");
  await expect(top).toHaveCount(0);
  await expect.poll(() => option(page, "rulers")).toBe(false);
  await page.keyboard.press("Shift+R");
  await expect(top).toBeVisible();
});

test("t23 guides are dragged from the rulers, moved, removed, locked, hidden and cleared", async ({
  page,
}) => {
  await open(page);
  await showRulers(page);

  const [horizontal, vertical] = await twoGuides(page);
  if (horizontal === undefined || vertical === undefined) throw new Error("no guides");
  await expect.poll(() => option(page, "guides")).toBe(true);

  // A press on a ruler without a drag adds nothing (FR-26).
  const ruler = await page.getByTestId("ruler-top").boundingBox();
  if (ruler === null) throw new Error("no ruler");
  await page.mouse.click(ruler.x + 40, ruler.y + ruler.height / 2);
  expect(await guides(page)).toHaveLength(2);

  // Moved by 30 units with the select tool, then undone.
  const frame = await artboardFrame(page);
  const along = frame.x + frame.width * 0.2;
  const from = await toScreen(page, [along, horizontal.position]);
  const to = await toScreen(page, [along, horizontal.position + 30]);
  await drag(page, from, to);
  // Within the unit a CSS pixel spans at this zoom, rounded (FR-28).
  const zoom = await page.evaluate(() => window.chromavelTestHooks?.viewport().zoom ?? 1);
  await expect
    .poll(async () => Math.abs(((await guides(page))[0]?.position ?? 0) - horizontal.position - 30))
    .toBeLessThanOrEqual(0.5 + 1 / zoom);
  expect((await guides(page))[0]?.position).not.toBe(horizontal.position);
  // The press took the guide, not the artboard under it.
  expect(await page.evaluate(() => window.chromavelTestHooks?.stores().Selection.ids)).toEqual([]);
  await undo(page);
  await expect.poll(async () => (await guides(page))[0]?.position).toBe(horizontal.position);

  // Dragged back out over the top ruler: removed; undo brings it back in its place.
  await drag(page, from, [from[0], ruler.y + ruler.height / 2]);
  await expect.poll(() => guides(page)).toEqual([vertical]);
  await undo(page);
  await expect.poll(() => guides(page)).toEqual([horizontal, vertical]);

  // Locked: a drag on the guide no longer takes it.
  await viewMenu(page, /^Lock guides/);
  await expect.poll(() => option(page, "guidesLocked")).toBe(true);
  await dragPastGuides(page, from, to);
  expect(await guides(page)).toEqual([horizontal, vertical]);
  await viewMenu(page, /^Lock guides/);
  await expect.poll(() => option(page, "guidesLocked")).toBe(false);

  // Hidden: kept, but not taken; shown again.
  await viewMenu(page, /^Guides/);
  await expect.poll(() => option(page, "guides")).toBe(false);
  await dragPastGuides(page, from, to);
  expect(await guides(page)).toEqual([horizontal, vertical]);
  await viewMenu(page, /^Guides/);
  await expect.poll(() => option(page, "guides")).toBe(true);

  // Cleared, and undone.
  await viewMenu(page, /^Clear guides/);
  await expect.poll(() => guides(page)).toEqual([]);
  await undo(page);
  await expect.poll(() => guides(page)).toEqual([horizontal, vertical]);
  // Undo of each creation, and redo.
  await undo(page);
  await expect.poll(() => guides(page)).toEqual([horizontal]);
  await undo(page);
  await expect.poll(() => guides(page)).toEqual([]);
  await page.evaluate(() => window.chromavelTestHooks?.dispatch({ type: "Redo" }));
  await expect.poll(() => guides(page)).toEqual([horizontal]);
});

test("t23 guides survive a reload and a file round trip, and the CLI exports none", async ({
  page,
  browser,
}, testInfo) => {
  await page.addInitScript(withoutPickers);
  await open(page);
  await showRulers(page);
  const saved = await twoGuides(page);

  // Autosaved, and there after a reload.
  await allSaved(page);
  await page.reload();
  await hooksReady(page);
  await expect.poll(() => guides(page)).toEqual(saved);

  // Saved to a file, which the CLI accepts and exports without the guides.
  const download = page.waitForEvent("download");
  await canvas(page).focus();
  await page.keyboard.press("Control+S");
  const path = testInfo.outputPath("Guides.chromavel");
  await (await download).saveAs(path);
  const validated = cli(["validate", path]);
  expect(validated.status, validated.stderr).toBe(0);
  const png = testInfo.outputPath("guides-export.png");
  const exported = cli(["export", path, "--scale", "0.5", "--output", png]);
  expect(exported.status, exported.stderr).toBe(0);
  const image = decodePng(await readFile(png));
  // A blank artboard: every pixel its white background, no guide line.
  const notWhite = Array.from(image.rgba).filter(
    (value, index) => index % 4 !== 3 && value !== 255,
  ).length;
  expect(notWhite).toBe(0);

  // Opened in a fresh context, with the same guides.
  const other = await browser.newContext();
  const fresh = await other.newPage();
  await fresh.addInitScript(standInGraphics);
  await fresh.addInitScript(withoutPickers);
  await openFile(fresh, { name: "Guides.chromavel", buffer: await readFile(path) });
  await hooksReady(fresh);
  await expect
    .poll(async () => (await guides(fresh)).map(({ axis, position }) => [axis, position]))
    .toEqual(saved.map(({ axis, position }) => [axis, position]));
  await other.close();
});

/** Pixels that differ between two captures of the same size. */
function differing(a: number[], b: number[]): number {
  let count = 0;
  for (let index = 0; index < a.length; index += 4) {
    if ([0, 1, 2].some((channel) => a[index + channel] !== b[index + channel])) count++;
  }
  return count;
}

test("t23 the layout grid and the pixel grid appear and disappear with the zoom", async ({
  page,
}) => {
  await open(page);
  const frame = await artboardFrame(page);
  /** The canvas's frame, 128 CSS px square near the artboard's top left corner at `zoom`. */
  const frameAt = (zoom: number) =>
    page.evaluate(
      async ({ origin, scale }) => {
        const hooks = window.chromavelTestHooks;
        if (hooks === undefined) throw new Error("no test hooks");
        const image = await hooks.capture({
          kind: "screen",
          size: [128, 128],
          devicePixelRatio: 1,
          origin,
          zoom: scale,
        });
        return Array.from(image.rgba);
      },
      { origin: [frame.x + 3.3, frame.y + 3.3] as Point, scale: zoom },
    );
  const set = (options: Record<string, unknown>) =>
    page.evaluate(
      (values) => window.chromavelTestHooks?.dispatch({ type: "SetViewOptions", options: values }),
      options,
    );
  // The pixel grid is on by default: off for the layout grid's part.
  await set({ pixelGrid: false, grid: false });
  const plain = new Map<number, number[]>();
  for (const zoom of [1, 0.05, 4, 8]) plain.set(zoom, await frameAt(zoom));
  const without = (zoom: number) => plain.get(zoom) ?? [];

  await set({ grid: true });
  // Every 10 units at 100 % (10 CSS px apart), and none at 5 %, where even the major lines
  // every 100 units are 5 CSS px apart (FR-12).
  expect(differing(await frameAt(1), without(1))).toBeGreaterThan(128 * 10);
  expect(differing(await frameAt(0.05), without(0.05))).toBe(0);
  await set({ grid: false });
  expect(differing(await frameAt(1), without(1))).toBe(0);

  // The pixel grid from 800 % (FR-13), not at 400 %.
  await set({ pixelGrid: true });
  expect(differing(await frameAt(4), without(4))).toBe(0);
  expect(differing(await frameAt(8), without(8))).toBeGreaterThan(128 * 10);
  await set({ pixelGrid: false });
  expect(differing(await frameAt(8), without(8))).toBe(0);
});
