// SPEC-EDT-003 in the browser, against the test-hooks build (with SPEC-EDT-002 FR-17: the select
// tool is the default and `V` selects it). T-12: the hand tool, selected
// from the tool rail and by H, pans with a primary drag, with Space held and with the middle
// button, through the engine's gesture recognizer; the canvas shows its open and closed
// hand. T-13: with focus in the zoom field, h and Space type into it and act on neither the
// tools nor the canvas. T-14: the rail's toolbar semantics and keyboard operation (axe on
// the editor, rail included, is SPEC-EDT-010 T-11 in `a11y.spec.ts`).
import { expect, type Page, test } from "./fixtures";
import { newDesign } from "./shell";

interface View {
  zoom: number;
  origin: [number, number];
}

async function view(page: Page): Promise<View> {
  return page.evaluate(() => {
    const hooks = window.chromavelTestHooks;
    if (hooks === undefined) throw new Error("no test hooks");
    const { zoom, origin } = hooks.viewport();
    return { zoom, origin };
  });
}

/** Opens a new design and returns the canvas host's center and the fitted view. */
async function openEditor(page: Page): Promise<{ x: number; y: number; fitted: View }> {
  await page.setViewportSize({ width: 1280, height: 800 });
  await newDesign(page);
  await page.waitForFunction(() => {
    const viewport = window.chromavelTestHooks?.viewport();
    return viewport !== undefined && viewport.canvasSize[0] > 0 && viewport.zoom !== 1;
  });
  const box = await page.getByRole("main", { name: "Canvas" }).boundingBox();
  if (box === null) throw new Error("no canvas host");
  return { x: box.x + box.width / 2, y: box.y + box.height / 2, fitted: await view(page) };
}

/** Waits until the view's origin is `origin`; each move is a message of its own. */
async function originBecomes(page: Page, origin: [number, number]): Promise<void> {
  await expect
    .poll(async () => {
      const current = (await view(page)).origin;
      return Math.hypot(current[0] - origin[0], current[1] - origin[1]);
    })
    .toBeLessThan(1e-6);
}

test("t12 the hand tool from the rail and H pans with a drag, Space and the middle button", async ({
  page,
}) => {
  const { x, y, fitted } = await openEditor(page);
  const rail = page.getByRole("toolbar", { name: "Tools" });
  const hand = rail.getByRole("button", { name: "Hand" });
  const select = rail.getByRole("button", { name: "Select" });
  const canvas = page.getByRole("application", { name: "Canvas" });
  // The select tool is registered first, so it is active from the start (SPEC-EDT-002 FR-17).
  await expect(select).toHaveAttribute("aria-pressed", "true");
  await expect(hand).toHaveAttribute("aria-pressed", "false");
  await hand.click();
  await expect(hand).toHaveAttribute("aria-pressed", "true");
  await canvas.focus();
  await page.keyboard.press("v");
  await expect(select).toHaveAttribute("aria-pressed", "true");
  await page.keyboard.press("h");
  await expect(hand).toHaveAttribute("aria-pressed", "true");

  // A primary drag pans by the pointer's movement from the press, with the closed hand.
  await page.mouse.move(x, y);
  await expect(canvas).toHaveCSS("cursor", "grab");
  await page.mouse.down();
  await page.mouse.move(x + 40, y + 30, { steps: 4 });
  await expect(canvas).toHaveCSS("cursor", "grabbing");
  await page.mouse.up();
  await expect(canvas).toHaveCSS("cursor", "grab");
  const { zoom } = fitted;
  const dragged: [number, number] = [fitted.origin[0] - 40 / zoom, fitted.origin[1] - 30 / zoom];
  await originBecomes(page, dragged);
  // Pressing on the canvas focused it, so its keys reach the engine.
  await expect(canvas).toBeFocused();

  // Space held: the temporary hand.
  await page.keyboard.down("Space");
  await page.mouse.down();
  await page.mouse.move(x, y, { steps: 4 });
  await page.mouse.up();
  await page.keyboard.up("Space");
  await originBecomes(page, fitted.origin);

  // The middle button.
  await page.mouse.down({ button: "middle" });
  await page.mouse.move(x + 40, y + 30, { steps: 4 });
  await page.mouse.up({ button: "middle" });
  await originBecomes(page, dragged);
  expect((await view(page)).zoom).toBe(zoom);
});

test("t13 with focus in the zoom field, h and Space type and leave the canvas alone", async ({
  page,
}) => {
  const { x, y, fitted } = await openEditor(page);
  const field = page.getByRole("textbox", { name: "Zoom" });
  await field.click();
  await field.fill("");
  await page.keyboard.type("h h");
  await expect(field).toHaveValue("h h");
  // The keys moved nothing and switched nothing.
  expect(await view(page)).toEqual(fitted);
  await expect(
    page.getByRole("toolbar", { name: "Tools" }).getByRole("button", { name: "Select" }),
  ).toHaveAttribute("aria-pressed", "true");
  await page.keyboard.press("Escape");
  await page.mouse.move(x, y);
  expect(await view(page)).toEqual(fitted);
});

test("t14 the tool rail is a vertical toolbar operated by keyboard", async ({ page }) => {
  await openEditor(page);
  const rail = page.getByRole("toolbar", { name: "Tools" });
  await expect(rail).toHaveAttribute("aria-orientation", "vertical");
  const select = rail.getByRole("button", { name: "Select" });
  const hand = rail.getByRole("button", { name: "Hand" });
  await select.focus();
  await expect(page.getByRole("tooltip")).toHaveText("Select (V)");
  await page.keyboard.press("ArrowDown");
  await expect(hand).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(hand).toHaveAttribute("aria-pressed", "true");
  await page.keyboard.press("ArrowUp");
  await expect(select).toBeFocused();
  await page.keyboard.press("Space");
  await expect(select).toHaveAttribute("aria-pressed", "true");
});
