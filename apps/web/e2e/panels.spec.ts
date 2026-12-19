// SPEC-EDT-006 T-25, its layout part: a panel resized by its handle and the other closed are
// as they were after a reload, with no layout shift (the measure of SPEC-EDT-010 T-14, in
// Chromium). T-17 in the browser: the handle by keyboard, its reset, "Reset panel sizes",
// and no handles while the panels overlay. Production build.
import { expect, type Page, test } from "./fixtures";
import { newDesign } from "./shell";

async function openEditor(page: Page) {
  await page.addInitScript(() => {
    const shifts: number[] = [];
    (window as unknown as { shifts: number[] }).shifts = shifts;
    if (!PerformanceObserver.supportedEntryTypes.includes("layout-shift")) return;
    new PerformanceObserver((list) => {
      for (const entry of list.getEntries()) {
        shifts.push((entry as unknown as { value: number }).value);
      }
    }).observe({ type: "layout-shift", buffered: true });
  });
  await page.setViewportSize({ width: 1280, height: 800 });
  await newDesign(page);
  await expect(page.getByRole("status")).toHaveText(/ready$/);
}

type PanelName = "Layers" | "Properties";

const panel = (page: Page, name: PanelName) => page.getByRole("complementary", { name });

async function width(page: Page, name: PanelName): Promise<number> {
  const box = await panel(page, name).boundingBox();
  return Math.round(box?.width ?? 0);
}

async function expectWidth(page: Page, name: PanelName, expected: number) {
  await expect.poll(() => width(page, name)).toBe(expected);
}

test("t25 a resized panel and a closed one are as they were after a reload, without a shift", async ({
  page,
  browserName,
}) => {
  await openEditor(page);
  const handle = page.getByRole("separator", { name: "Resize Layers panel" });
  const before = await width(page, "Layers");
  await expect(handle).toHaveAttribute("aria-valuenow", String(before));
  // Drag the handle 100 px toward the canvas.
  const box = await handle.boundingBox();
  if (box === null) throw new Error("no handle");
  const x = box.x + box.width / 2;
  const y = box.y + box.height / 2;
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + 40, y, { steps: 4 });
  await page.mouse.move(x + 100, y, { steps: 4 });
  await page.mouse.up();
  await expectWidth(page, "Layers", before + 100);
  await expect(handle).toHaveAttribute("aria-valuenow", String(before + 100));
  // Close the Properties panel from the header's toggle.
  await page.getByRole("button", { name: "Properties panel" }).click();
  await expect(panel(page, "Properties")).toHaveCount(0);

  await page.reload();
  await expect(page.getByRole("status")).toHaveText(/ready$/);
  await expect(panel(page, "Layers")).toBeVisible();
  expect(await width(page, "Layers")).toBe(before + 100);
  await expect(panel(page, "Properties")).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Properties panel" })).toHaveAttribute(
    "aria-pressed",
    "false",
  );
  if (browserName === "chromium") {
    await page.evaluate(() => new Promise((resolve) => requestAnimationFrame(resolve)));
    const shifts = await page.evaluate(() => (window as unknown as { shifts: number[] }).shifts);
    expect(shifts).toEqual([]);
  }
});

test("t17 the handle by keyboard, its reset and 'Reset panel sizes'", async ({ page }) => {
  await openEditor(page);
  const initial = await width(page, "Properties");
  const right = page.getByRole("separator", { name: "Resize Properties panel" });
  await right.focus();
  // The Properties panel's canvas is on its left: ArrowLeft widens it.
  await page.keyboard.press("ArrowLeft");
  await expect(right).toHaveAttribute("aria-valuenow", String(initial + 16));
  await expectWidth(page, "Properties", initial + 16);
  await page.keyboard.press("End");
  await expect(right).toHaveAttribute("aria-valuenow", "480");
  await page.keyboard.press("Home");
  await expect(right).toHaveAttribute("aria-valuenow", "240");
  await page.keyboard.press("Enter");
  await expect(right).toHaveAttribute("aria-valuenow", String(initial));
  // Both resized, then View → Reset panel sizes.
  await page.keyboard.press("End");
  const left = page.getByRole("separator", { name: "Resize Layers panel" });
  const leftInitial = await width(page, "Layers");
  await left.focus();
  await page.keyboard.press("End");
  // With the Properties panel at 480 px, the widest that leaves the canvas 320 px.
  const widest = Number(await left.getAttribute("aria-valuemax"));
  expect(widest).toBeLessThan(480);
  expect(widest).toBeGreaterThan(leftInitial);
  await expectWidth(page, "Layers", widest);
  await page.getByRole("button", { name: "View" }).click();
  await page.getByRole("menuitem", { name: "Reset panel sizes" }).click();
  await expectWidth(page, "Layers", leftInitial);
  await expectWidth(page, "Properties", initial);
  // A double-click on a handle resets too.
  await left.focus();
  await page.keyboard.press("Home");
  await expectWidth(page, "Layers", 224);
  await left.dblclick();
  await expectWidth(page, "Layers", leftInitial);
});

test("t17 the panels have no handles while they overlay the canvas, and keep their widths", async ({
  page,
}) => {
  await openEditor(page);
  const handle = page.getByRole("separator", { name: "Resize Layers panel" });
  await handle.focus();
  await page.keyboard.press("End");
  await expectWidth(page, "Layers", 480);
  await page.setViewportSize({ width: 760, height: 800 });
  await expect(page.getByRole("separator", { name: /^Resize/ })).toHaveCount(0);
  await expect.poll(() => width(page, "Layers")).toBeLessThan(480);
  await page.setViewportSize({ width: 1280, height: 800 });
  await expect(handle).toBeVisible();
  await expectWidth(page, "Layers", 480);
});
