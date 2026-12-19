// SPEC-EDT-008 T-24 in the browser, against the test-hooks build. Keyboard only: a rectangle
// selected with Tab, the canvas's "Selection" menu opened with Shift+F10 and moved through
// with the arrow keys, Home, End, a first letter and the "Align and distribute" submenu;
// "Duplicate" run with Enter, announced, and focus back on the canvas; Escape closes without
// a command; the layers panel's menu with "Copy" and "Paste". With a pointer: a secondary
// click on an unselected rectangle selects it and opens "Selection"; on the empty canvas it
// clears the selection and opens "Canvas"; "Paste here" pastes centered at the click. The
// reference dialog by keyboard. axe in light and dark with each menu and the dialog open, and
// in forced colors (Chromium; TD-28). The pseudo-locale part is in `pseudo-locale.spec.ts`.
import { expect, type Page, test } from "./fixtures";
import { expectNoAxeViolations, newDesign } from "./shell";

type Json = Record<string, unknown>;

async function open(page: Page): Promise<void> {
  await page.setViewportSize({ width: 1280, height: 800 });
  await newDesign(page);
  await page.waitForFunction(() => {
    const viewport = window.chromavelTestHooks?.viewport();
    return viewport !== undefined && viewport.canvasSize[0] > 0 && viewport.zoom !== 1;
  });
}

function rect(name: string, x: number, y: number): Json {
  return {
    name,
    kind: "shape",
    geometry: { type: "rectangle", corner_radii: [0, 0, 0, 0] },
    size: [100, 80],
    transform: [1, 0, 0, 1, x, y],
    fill: { type: "solid", color: [0.85, 0.85, 0.85, 1] },
  };
}

/** Two rectangles in the artboard, not selected; returns their IDs. */
async function scene(page: Page): Promise<string[]> {
  return page.evaluate(
    async (specs) => {
      const hooks = window.chromavelTestHooks;
      if (hooks === undefined) throw new Error("no test hooks");
      const artboard = hooks.stores().LayerTree.find((row) => row.kind === "artboard");
      if (artboard === undefined) throw new Error("no artboard");
      const ids: string[] = [];
      for (const node of specs) {
        const outcome = await hooks.dispatch({
          type: "InsertNode",
          node: node as never,
          parent: { node: artboard.id },
        });
        ids.push(outcome.created[0] ?? "");
      }
      await hooks.dispatch({ type: "Select", ids: [], mode: "Replace" });
      return ids;
    },
    [rect("A", 40, 40), rect("B", 300, 200)],
  );
}

async function selection(page: Page): Promise<string[]> {
  return page.evaluate(() => [...(window.chromavelTestHooks?.stores().Selection.ids ?? [])]);
}

async function layerCount(page: Page): Promise<number> {
  return page.evaluate(() => window.chromavelTestHooks?.stores().LayerTree.length ?? 0);
}

/** The point on the canvas element over the center of node `id`. */
async function screenCenter(page: Page, id: string): Promise<{ x: number; y: number }> {
  return page.evaluate(async (target) => {
    const hooks = window.chromavelTestHooks;
    if (hooks === undefined) throw new Error("no test hooks");
    const before = hooks.stores().Selection.ids;
    await hooks.dispatch({ type: "Select", ids: [target], mode: "Replace" });
    const bounds = hooks.stores().Selection.bounds;
    await hooks.dispatch({ type: "Select", ids: [...before], mode: "Replace" });
    if (bounds === null) throw new Error("no bounds");
    const { zoom, origin } = hooks.viewport();
    return {
      x: (bounds.x + bounds.width / 2 - origin[0]) * zoom,
      y: (bounds.y + bounds.height / 2 - origin[1]) * zoom,
    };
  }, id);
}

const canvas = (page: Page) => page.getByRole("application", { name: "Canvas" });
const region = (page: Page) =>
  page.getByRole("main", { name: "Canvas" }).locator("[aria-live=polite]");
const menu = (page: Page, name: string) => page.getByRole("menu", { name, exact: true });
const item = (page: Page, name: string) => page.getByRole("menuitem", { name, exact: true });

test("t24 keyboard only: the canvas's menu, its submenu, Duplicate and Escape", async ({
  page,
}) => {
  await open(page);
  const [a = ""] = await scene(page);
  const count = await layerCount(page);
  await canvas(page).focus();
  // With nothing selected, Tab leaves the canvas; select all, then Tab to A.
  await page.keyboard.press("ControlOrMeta+a");
  await expect.poll(async () => (await selection(page)).length).toBe(2);
  await page.keyboard.press("Tab");
  await expect.poll(() => selection(page)).toEqual([a]);
  await expect(canvas(page)).toBeFocused();

  await page.keyboard.press("Shift+F10");
  const selectionMenu = menu(page, "Selection");
  await expect(selectionMenu).toBeVisible();
  await expect(item(page, "Cut")).toBeFocused();
  await page.keyboard.press("ArrowDown");
  await expect(item(page, "Copy")).toBeFocused();
  await page.keyboard.press("End");
  await expect(page.getByRole("menuitem", { name: /^Align and distribute/ })).toBeFocused();
  await page.keyboard.press("ArrowRight");
  await expect(menu(page, "Align and distribute")).toBeVisible();
  await expect(item(page, "Align left")).toBeFocused();
  await page.keyboard.press("ArrowLeft");
  await expect(menu(page, "Align and distribute")).toBeHidden();
  await expect(page.getByRole("menuitem", { name: /^Align and distribute/ })).toBeFocused();
  await page.keyboard.press("Home");
  await expect(item(page, "Cut")).toBeFocused();
  await page.keyboard.press("d");
  await expect(item(page, "Duplicate")).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(selectionMenu).toBeHidden();
  await expect(region(page)).toHaveText("Duplicated layer");
  await expect.poll(() => layerCount(page)).toBe(count + 1);
  await expect(canvas(page)).toBeFocused();

  // Escape closes without a command.
  await page.keyboard.press("Shift+F10");
  await expect(selectionMenu).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(selectionMenu).toBeHidden();
  await expect(canvas(page)).toBeFocused();
  expect(await layerCount(page)).toBe(count + 1);
});

test("t24 keyboard only: Copy and Paste from the layers panel's menu", async ({ page }) => {
  await open(page);
  await scene(page);
  const count = await layerCount(page);
  await page.getByRole("row", { name: /^A 1, shape/ }).click();
  await page.keyboard.press("Shift+F10");
  await expect(item(page, "Cut")).toBeFocused();
  await page.keyboard.press("ArrowDown");
  await expect(item(page, "Copy")).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(region(page)).toHaveText("Copied layer");
  await page.keyboard.press("Shift+F10");
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("ArrowDown");
  await expect(item(page, "Paste")).toBeFocused();
  await page.keyboard.press("Enter");
  await expect.poll(() => layerCount(page)).toBe(count + 1);
  await expect(region(page)).toHaveText("Pasted layer");
});

test("t24 with a pointer: Selection on a rectangle, Canvas on the empty canvas, Paste here", async ({
  page,
}) => {
  await open(page);
  const [, b = ""] = await scene(page);
  const target = await screenCenter(page, b);
  await canvas(page).click({ button: "right", position: target });
  await expect(menu(page, "Selection")).toBeVisible();
  await expect.poll(() => selection(page)).toEqual([b]);
  await item(page, "Copy").click();
  await expect(region(page)).toHaveText("Copied layer");

  // The pasteboard above the artboard, which the new design's fitted view shows.
  const empty = { x: 310, y: 100 };
  await canvas(page).click({ button: "right", position: empty });
  await expect(menu(page, "Canvas")).toBeVisible();
  await expect.poll(() => selection(page)).toEqual([]);
  const count = await layerCount(page);
  await item(page, "Paste here").click();
  await expect.poll(() => layerCount(page)).toBe(count + 1);
  const [copy = ""] = await selection(page);
  const center = await screenCenter(page, copy);
  expect(Math.abs(center.x - empty.x)).toBeLessThan(1);
  expect(Math.abs(center.y - empty.y)).toBeLessThan(1);
});

test("t24 the reference dialog opened, read and closed by keyboard", async ({ page }) => {
  await open(page);
  await canvas(page).focus();
  await page.keyboard.press("ControlOrMeta+Slash");
  const dialog = page.getByRole("dialog", { name: "Keyboard shortcuts" });
  await expect(dialog).toBeVisible();
  await expect
    .poll(() => dialog.evaluate((element) => element.contains(document.activeElement)))
    .toBe(true);
  await expect(dialog.getByRole("table").first()).toBeVisible();
  await expect(dialog.getByRole("heading").first()).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(dialog).toBeHidden();
  await expect(canvas(page)).toBeFocused();
});

/** Opens each menu and the dialog in turn and runs axe on each. */
async function axeEach(page: Page, label: string): Promise<void> {
  const [, b = ""] = await scene(page);
  // React Aria's menus are overlays outside the landmarks.
  await canvas(page).click({ button: "right", position: await screenCenter(page, b) });
  await expect(menu(page, "Selection")).toBeVisible();
  await expectNoAxeViolations(page, `${label}: the Selection menu`, ["region"]);
  await page.keyboard.press("Escape");
  await canvas(page).click({ button: "right", position: { x: 310, y: 100 } });
  await expect(menu(page, "Canvas")).toBeVisible();
  await expectNoAxeViolations(page, `${label}: the Canvas menu`, ["region"]);
  await page.keyboard.press("Escape");
  await page.getByRole("treegrid").getByRole("row").nth(1).focus();
  await page.keyboard.press("Shift+F10");
  await expect(page.getByRole("menu")).toBeVisible();
  await expectNoAxeViolations(page, `${label}: the layers menu`, ["region"]);
  await page.keyboard.press("Escape");
  await canvas(page).focus();
  await page.keyboard.press("ControlOrMeta+Slash");
  await expect(page.getByRole("dialog", { name: "Keyboard shortcuts" })).toBeVisible();
  await expectNoAxeViolations(page, `${label}: the shortcuts dialog`);
}

// A full axe-core run crashes the content process of Playwright's Firefox on the editor
// (TD-28); Chromium checks it.
for (const colorScheme of ["light", "dark"] as const) {
  test.describe(`${colorScheme} theme`, () => {
    test.use({ colorScheme });

    test("t24 axe with each context menu and the dialog open", async ({ page, browserName }) => {
      test.skip(browserName === "firefox", "axe-core crashes Firefox's content process (TD-28)");
      await open(page);
      await axeEach(page, colorScheme);
    });
  });
}

test("t24 forced colors with increased contrast", async ({ page, browserName }) => {
  test.skip(browserName === "firefox", "axe-core crashes Firefox's content process (TD-28)");
  await page.emulateMedia({ contrast: "more", forcedColors: "active" });
  await open(page);
  await axeEach(page, "forced colors");
});
