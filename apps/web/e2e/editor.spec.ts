// SPEC-EDT-010 T-10 and T-13 on a production build: the editor's keyboard journey without
// a pointer, and its layout at 1024 × 768 and at 200% zoom of that size.
import { expect, type Page, test } from "./fixtures";
import { newDesign } from "./shell";

const regions = [
  ["banner", "Menu bar"],
  ["region", "Tools"],
  ["complementary", "Layers"],
  ["main", "Canvas"],
  ["complementary", "Properties"],
  ["contentinfo", "Status bar"],
] as const;

/** Opens a stored design as the page's first screen, so that focus starts at the top. */
async function openEditor(page: Page) {
  await page.goto(await newDesign(page));
  await expect(page.getByRole("heading", { level: 1, name: "Untitled design" })).toBeVisible();
}

/** The landmark that holds focus, as [role, name], and whether focus is visible. */
async function focusedRegion(page: Page) {
  return page.evaluate(() => {
    const active = document.activeElement;
    const region = active?.closest("[role]:is(header, main, aside, footer, section)");
    return {
      region: [region?.getAttribute("role"), region?.getAttribute("aria-label")],
      visible: active?.matches(":focus-visible") ?? false,
    };
  });
}

test("t10 F6 and Shift+F6 cycle the regions in order, with focus visible", async ({ page }) => {
  await openEditor(page);
  await page.keyboard.press("F6");
  for (const region of [...regions, regions[0]]) {
    expect(await focusedRegion(page)).toEqual({ region, visible: true });
    await page.keyboard.press("F6");
  }
  await page.keyboard.press("Shift+F6");
  await page.keyboard.press("Shift+F6");
  expect((await focusedRegion(page)).region).toEqual(["contentinfo", "Status bar"]);
  await page.keyboard.press("Shift+F6");
  expect((await focusedRegion(page)).region).toEqual(["complementary", "Properties"]);
});

test("t10 panels toggle from the keyboard and F6 skips collapsed panels", async ({ page }) => {
  await openEditor(page);
  const layers = page.getByRole("button", { name: "Layers panel" });
  await expect(layers).toHaveAttribute("aria-pressed", "true");
  await page.keyboard.press("F6");
  // From the menu bar, Tab reaches the Layers item of the rail.
  while (!(await layers.evaluate((element) => element === document.activeElement))) {
    await page.keyboard.press("Tab");
  }
  await page.keyboard.press("Space");
  await expect(layers).toHaveAttribute("aria-pressed", "false");
  await expect(page.getByRole("complementary", { name: "Layers" })).toHaveCount(0);

  // Focus stays on the rail; the next region is the canvas.
  await page.keyboard.press("F6");
  expect((await focusedRegion(page)).region).toEqual(["main", "Canvas"]);

  // View → Properties panel, a checkbox item, by keyboard.
  await page.keyboard.press("Shift+F6");
  await page.keyboard.press("Shift+F6");
  await page.getByRole("button", { name: "View" }).focus();
  await page.keyboard.press("Enter");
  await page.keyboard.press("ArrowDown");
  const item = page.getByRole("menuitemcheckbox", { name: "Properties panel" });
  await expect(item).toBeFocused();
  await expect(item).toHaveAttribute("aria-checked", "true");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("complementary")).toHaveCount(0);
});

test("t10 Next region from the View menu; F6 is ignored in open menus and dialogs", async ({
  page,
}) => {
  await openEditor(page);
  const view = page.getByRole("button", { name: "View" });
  await view.focus();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("menu")).toBeVisible();
  await page.keyboard.press("F6");
  await expect(page.getByRole("menu")).toBeVisible();
  expect(await page.evaluate(() => document.activeElement?.closest('[role="menu"]') !== null)).toBe(
    true,
  );
  await page.getByRole("menuitem", { name: /^Next region/ }).focus();
  await expect(page.getByRole("menuitem", { name: /^Next region/ })).toContainText("F6");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("menu")).toBeHidden();
  await expect.poll(async () => (await focusedRegion(page)).region).toEqual(["region", "Tools"]);

  await page.keyboard.press("Shift+F6");
  await page.getByRole("button", { name: "Help" }).focus();
  await page.keyboard.press("Enter");
  await page.keyboard.press("End");
  await page.keyboard.press("Enter");
  const about = page.getByRole("dialog", { name: "About Chromavel" });
  await expect(about).toBeVisible();
  await page.keyboard.press("F6");
  await page.keyboard.press("Shift+F6");
  expect(await about.evaluate((dialog) => dialog.contains(document.activeElement))).toBe(true);
  await page.keyboard.press("Escape");
  await expect(page.getByRole("button", { name: "Help" })).toBeFocused();
});

for (const { width, height, narrow } of [
  { width: 1024, height: 768, narrow: false },
  { width: 512, height: 384, narrow: true },
]) {
  test.describe(`t13 layout at ${String(width)} × ${String(height)}`, () => {
    test.use({ viewport: { width, height }, deviceScaleFactor: 2 });

    test("fits the window", async ({ page }) => {
      await openEditor(page);
      const overflow = await page.evaluate(
        () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
      );
      expect(overflow).toBe(0);
      for (const [role, name] of regions) {
        await expect(page.getByRole(role, { name })).toBeInViewport();
      }
      const canvas = await page.getByRole("main", { name: "Canvas" }).boundingBox();
      const layers = await page.getByRole("complementary", { name: "Layers" }).boundingBox();
      const row = await page.locator("main").evaluate((main) => {
        const box = main.parentElement?.getBoundingClientRect();
        return box?.width ?? 0;
      });
      if (canvas === null || layers === null) throw new Error("no layout");
      if (narrow) {
        // Panels overlay the canvas, each at most half of the row.
        expect(layers.x + layers.width).toBeGreaterThan(canvas.x);
        expect(layers.width).toBeLessThanOrEqual(row / 2 + 0.5);
      } else {
        expect(layers.x + layers.width).toBeLessThanOrEqual(canvas.x + 0.5);
      }
    });
  });
}
