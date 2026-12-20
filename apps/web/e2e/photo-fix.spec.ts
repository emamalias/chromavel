// SPEC-IMG-001 T-13: journey J2, fixing a photo, on the production build in Chromium and
// Firefox (WebKit waits for CI, T-0215). By pointer: "From image…" sizes the artboard to the
// image; the Adjust section shows its six sets in canonical order; dragging the exposure,
// contrast and temperature sliders changes the canvas during each drag, shows the layer
// badge and is one undo step; holding "Hold to compare" shows the original; resetting the
// contrast alone and undoing it; after the autosave and a reload the values are as left;
// "Save to file…" and `chromavel export` of the file equal the editor's PNG export at 1× as
// SPEC-EXP-001 T-8 compares them; a JPEG at quality 90 decodes at the artboard's size;
// "Reset all", and the PNG export equals the unadjusted design's byte for byte. Then the
// same by keyboard alone. The production build has no test hooks: files are taken from the
// downloads, with the pickers removed as in Firefox.
import { readFile } from "node:fs/promises";

import type { Download, TestInfo } from "@playwright/test";

import { allSaved, cli } from "./designs";
import { expect, type Page, test } from "./fixtures";
import {
  announcements,
  field,
  fromImage,
  layerRow,
  panel,
  rangeOf,
  trackOf,
  withoutPickers,
} from "./photos";
import { decodePng, encodePng } from "./png";

const WIDTH = 320;
const HEIGHT = 200;
/** An opaque photo-like gradient: red across, green down, a constant blue. */
function photo(): Buffer {
  const rgba: number[] = [];
  for (let y = 0; y < HEIGHT; y++) {
    for (let x = 0; x < WIDTH; x++) {
      rgba.push(Math.round((x / (WIDTH - 1)) * 255), Math.round((y / (HEIGHT - 1)) * 200), 90, 255);
    }
  }
  return encodePng(WIDTH, HEIGHT, rgba);
}

const SETS = ["Exposure", "Temperature", "Tint", "Contrast", "Brightness", "Saturation", "Hue"];
const DEFAULTS = ["0", "0", "0", "0", "0", "0", "0°"];
const canvas = (page: Page) => page.getByRole("application", { name: "Canvas" });
const dialog = (page: Page) => page.getByRole("dialog", { name: "Export" });
const button = (page: Page, name: string) => panel(page).getByRole("button", { name, exact: true });

async function closeToasts(page: Page): Promise<void> {
  const close = page
    .getByRole("region", { name: "Notifications" })
    .getByRole("button", { name: "Close" });
  while ((await close.count()) > 0) await close.first().click();
}

/** The mean color of a 24-pixel square at the canvas's center, inside the image. */
async function center(page: Page): Promise<number[]> {
  const image = decodePng(await canvas(page).screenshot());
  const sum = [0, 0, 0];
  const cx = Math.floor(image.width / 2);
  const cy = Math.floor(image.height / 2);
  for (let y = cy - 12; y < cy + 12; y++) {
    for (let x = cx - 12; x < cx + 12; x++) {
      for (let channel = 0; channel < 3; channel++) {
        sum[channel] = (sum[channel] ?? 0) + (image.rgba[(y * image.width + x) * 4 + channel] ?? 0);
      }
    }
  }
  return sum.map((value) => Math.round(value / (24 * 24)));
}

const near = (a: number[], b: number[]) =>
  a.every((value, i) => Math.abs(value - (b[i] ?? 0)) <= 2);

/** The center's color once two screenshots in a row agree. */
async function settledCanvas(page: Page): Promise<number[]> {
  let last: number[] = [];
  await expect
    .poll(async () => {
      const current = await center(page);
      const same = current.join() === last.join();
      last = current;
      return same;
    })
    .toBe(true);
  return last;
}

/** The values of the seven fields. */
async function values(page: Page): Promise<string[]> {
  return Promise.all(SETS.map((name) => field(page, name).inputValue()));
}

/** A drag by `dx` from the center of the slider's track; `during` runs before the release. */
async function drag(page: Page, name: string, dx: number, during: () => Promise<void>) {
  await rangeOf(page, name).scrollIntoViewIfNeeded();
  const box = await trackOf(page, name).boundingBox();
  if (box === null) throw new Error(`no track for ${name}`);
  const from = { x: box.x + box.width / 2, y: box.y + box.height / 2 };
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  for (let step = 1; step <= 6; step += 1) await page.mouse.move(from.x + (dx * step) / 6, from.y);
  await during();
  await page.mouse.up();
}

async function saveTo(download: Promise<Download>, path: string): Promise<Buffer> {
  await (await download).saveAs(path);
  return readFile(path);
}

/** The export dialog by pointer: `format` at 1×, the download kept at `path`. */
async function exportFile(
  page: Page,
  path: string,
  format: "PNG" | "JPEG" = "PNG",
): Promise<Buffer> {
  await page.getByRole("banner").getByRole("button", { name: "Export", exact: true }).click();
  await expect(dialog(page)).toBeVisible();
  await dialog(page)
    .getByRole("button", { name: /Format/ })
    .click();
  await page.getByRole("option", { name: format, exact: true }).click();
  await dialog(page).getByRole("radio", { name: "1×", exact: true }).click();
  if (format === "JPEG") {
    const quality = dialog(page).getByRole("spinbutton", { name: "Quality" });
    await quality.fill("90");
    await quality.press("Tab");
  }
  const exportButton = dialog(page).getByRole("button", { name: "Export", exact: true });
  await expect(exportButton).toBeEnabled();
  const download = page.waitForEvent("download");
  await exportButton.click();
  const bytes = await saveTo(download, path);
  await expect(dialog(page)).toBeHidden();
  return bytes;
}

/** `chromavel compare` with the cross-backend tolerance, as SPEC-EXP-001 T-8. */
function compare(testInfo: TestInfo, reference: string, actual: string): void {
  const result = cli([
    "compare",
    reference,
    actual,
    "--tolerance",
    "cross-backend",
    "--difference",
    testInfo.outputPath("difference.png"),
  ]);
  console.log(`${testInfo.project.name} photo-fix: ${result.stdout}${result.stderr}`);
  expect(result.status, `${result.stdout}${result.stderr}`).toBe(0);
}

async function open(page: Page): Promise<void> {
  await page.addInitScript(withoutPickers);
  await page.setViewportSize({ width: 1280, height: 800 });
  await fromImage(page, "Photo", photo());
}

test("t13 journey J2 by pointer, with save, reload and export", async ({ page }, testInfo) => {
  test.setTimeout(180_000);
  await open(page);
  // The artboard has the image's size: the summary of the export dialog says so below.
  const headings = await panel(page).getByRole("heading", { level: 3 }).allTextContents();
  expect(headings).toContain("Adjust");
  // Canonical order (FR-20): the six sets as the panel lists them, after "Opacity".
  const order = await Promise.all(
    SETS.map(async (name) => (await rangeOf(page, name).boundingBox())?.y ?? -1),
  );
  expect([...order].sort((a, b) => a - b)).toEqual(order);
  expect(order.every((y) => y > 0)).toBe(true);
  expect(await values(page)).toEqual(DEFAULTS);

  await closeToasts(page);
  const original = await settledCanvas(page);
  const unadjusted = await exportFile(page, testInfo.outputPath("unadjusted.png"));
  expect([decodePng(unadjusted).width, decodePng(unadjusted).height]).toEqual([WIDTH, HEIGHT]);
  await layerRow(page, /^Photo, image/).click();

  // Each drag changes the canvas while it lasts, and is one undo step.
  let before = original;
  for (const [name, dx] of [
    ["Exposure", 8],
    ["Contrast", 15],
    ["Temperature", -30],
  ] as const) {
    const prior = await values(page);
    await drag(page, name, dx, async () => {
      await expect
        .poll(async () => near(await center(page), before), {
          message: `${name}: ${String(await values(page))} ${String(before)} ${String(await center(page))}`,
        })
        .toBe(false);
    });
    await expect(field(page, name)).not.toHaveValue("0");
    await expect(layerRow(page, /^Photo, image, has adjustments/)).toBeVisible();
    const after = await values(page);
    // Undo, from the slider that keeps the focus, restores the values before the drag; redo
    // brings the drag back.
    await page.keyboard.press("ControlOrMeta+z");
    await expect.poll(() => values(page)).toEqual(prior);
    await page.keyboard.press("ControlOrMeta+Shift+z");
    await expect.poll(() => values(page)).toEqual(after);
    before = await settledCanvas(page);
  }
  const adjusted = before;
  expect(near(adjusted, original)).toBe(false);

  // Holding the compare button shows the original; releasing it, the adjusted image.
  const compareButton = button(page, "Hold to compare");
  await compareButton.scrollIntoViewIfNeeded();
  const box = await compareButton.boundingBox();
  if (box === null) throw new Error("no compare button");
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down();
  await expect(compareButton).toHaveAttribute("aria-pressed", "true");
  expect(near(await settledCanvas(page), original)).toBe(true);
  await page.mouse.up();
  await expect(compareButton).toHaveAttribute("aria-pressed", "false");
  expect(near(await settledCanvas(page), adjusted)).toBe(true);

  // The contrast alone, reset and the reset undone.
  const left = await values(page);
  await button(page, "Reset Contrast").click();
  await expect(field(page, "Contrast")).toHaveValue("0");
  await expect(field(page, "Exposure")).toHaveValue(left[0] ?? "");
  await page.keyboard.press("ControlOrMeta+z");
  await expect.poll(() => values(page)).toEqual(left);

  // Autosaved; after a reload the values are as left.
  await allSaved(page);
  await page.reload();
  await expect(page.getByTestId("save-status")).not.toBeEmpty();
  await layerRow(page, /^Photo, image, has adjustments/).click();
  await expect.poll(() => values(page)).toEqual(left);
  await closeToasts(page);
  expect(near(await settledCanvas(page), adjusted)).toBe(true);

  // The saved file through `chromavel export`, against the editor's export at 1×.
  const project = testInfo.outputPath("Photo.chromavel");
  const saved = page.waitForEvent("download");
  await page.keyboard.press("ControlOrMeta+s");
  await saveTo(saved, project);
  const browser = testInfo.outputPath("browser.png");
  const ours = decodePng(await exportFile(page, browser));
  const output = testInfo.outputPath("cli.png");
  const exported = cli(["export", project, "-o", output, "--scale", "1"]);
  expect(exported.status, exported.stderr).toBe(0);
  const theirs = decodePng(await readFile(output));
  expect([ours.width, ours.height]).toEqual([WIDTH, HEIGHT]);
  expect([theirs.width, theirs.height]).toEqual([WIDTH, HEIGHT]);
  compare(testInfo, output, browser);

  // A JPEG at quality 90 decodes at the artboard's size.
  const jpeg = await exportFile(page, testInfo.outputPath("photo.jpg"), "JPEG");
  const size = await page.evaluate(async (bytes) => {
    const bitmap = await createImageBitmap(
      new Blob([new Uint8Array(bytes)], { type: "image/jpeg" }),
    );
    return [bitmap.width, bitmap.height];
  }, Array.from(jpeg));
  expect(size).toEqual([WIDTH, HEIGHT]);

  // "Reset all": the export equals the unadjusted design's, byte for byte.
  await layerRow(page, /^Photo, image/).click();
  await button(page, "Reset all").click();
  await expect.poll(() => values(page)).toEqual(DEFAULTS);
  await expect(announcements(page)).toHaveText("All adjustments reset");
  const reset = await exportFile(page, testInfo.outputPath("reset.png"), "PNG");
  expect(reset.equals(unadjusted)).toBe(true);
});

test("t13 journey J2 by keyboard alone", async ({ page }, testInfo) => {
  test.setTimeout(120_000);
  // The design "From image…" is made as above: the home screen and its dialog by keyboard
  // alone are SPEC-EDT-009 T-29.
  await open(page);
  await closeToasts(page);
  const original = await settledCanvas(page);
  const exposure = rangeOf(page, "Exposure");
  // The panel's first stop, then `Tab` to the exposure slider (the order of section 8).
  await button(page, "Hold to compare").focus();
  await page.keyboard.press("Tab");
  await page.keyboard.press("Tab");
  await page.keyboard.press("Tab");
  await expect(exposure).toBeFocused();
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("Shift+ArrowRight");
  await expect(field(page, "Exposure")).toHaveValue("1.01");
  await expect(layerRow(page, /^Photo, image, has adjustments/)).toBeVisible();
  // The contrast's slider, eight stops on: past the exposure's reset and the temperature's set.
  for (let stop = 0; stop < 8; stop += 1) await page.keyboard.press("Tab");
  await expect(rangeOf(page, "Contrast")).toBeFocused();
  await page.keyboard.press("Shift+ArrowRight");
  await page.keyboard.press("Shift+ArrowRight");
  await expect(field(page, "Contrast")).toHaveValue("40");
  // The key run ends after a pause: one step each.
  await page.waitForTimeout(700);
  const adjusted = await settledCanvas(page);
  expect(near(adjusted, original)).toBe(false);

  // `\` held compares.
  const compareButton = button(page, "Hold to compare");
  await page.keyboard.down("Backslash");
  await expect(compareButton).toHaveAttribute("aria-pressed", "true");
  expect(near(await settledCanvas(page), original)).toBe(true);
  await page.keyboard.up("Backslash");
  await expect(compareButton).toHaveAttribute("aria-pressed", "false");
  expect(near(await settledCanvas(page), adjusted)).toBe(true);

  // `Enter` on the contrast's reset; `Mod`+`Z` undoes it; the contrast's run is one step.
  await page.keyboard.press("Tab");
  await expect(button(page, "Reset Contrast")).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(field(page, "Contrast")).toHaveValue("0");
  await expect(announcements(page)).toHaveText("Contrast reset");
  await page.keyboard.press("ControlOrMeta+z");
  await expect(field(page, "Contrast")).toHaveValue("40");
  await page.keyboard.press("ControlOrMeta+z");
  await expect(field(page, "Contrast")).toHaveValue("0");
  await expect(field(page, "Exposure")).toHaveValue("1.01");
  await page.keyboard.press("ControlOrMeta+Shift+z");
  await expect(field(page, "Contrast")).toHaveValue("40");

  // The export dialog by keys: PNG, the 1× preset, the Export button.
  await page.keyboard.press("ControlOrMeta+Shift+E");
  await expect(dialog(page)).toBeVisible();
  const format = dialog(page).getByRole("button", { name: /Format/ });
  await expect(format).toBeFocused();
  await expect(format).toContainText("PNG");
  await page.keyboard.press("Tab");
  await expect(dialog(page).getByRole("radio", { name: "0.5×", exact: true })).toBeFocused();
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("Space");
  await expect(dialog(page).getByRole("radio", { name: "1×", exact: true })).toBeChecked();
  const exportButton = dialog(page).getByRole("button", { name: "Export", exact: true });
  for (let stop = 0; stop < 10; stop += 1) {
    if (await exportButton.evaluate((node) => node === document.activeElement)) break;
    await page.keyboard.press("Tab");
  }
  await expect(exportButton).toBeFocused();
  await expect(exportButton).toBeEnabled();
  const download = page.waitForEvent("download");
  await page.keyboard.press("Enter");
  const png = decodePng(await saveTo(download, testInfo.outputPath("keyboard.png")));
  expect([png.width, png.height]).toEqual([WIDTH, HEIGHT]);
  await expect(dialog(page)).toBeHidden();
});
