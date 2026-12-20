// SPEC-EXP-001 in the browser, against the test-hooks build. T-1's browser part: the
// dialog's PNG of a golden scene equals the canvas at 100% and 200%, and the `export`
// scene its golden reference. T-8's end-to-end part: a design with shapes, a text and an
// image exported from the dialog as PNG at 1× and 2× and as JPEG, saved to a `.chromavel`
// file, and exported from that file by `chromavel export` with the same options. T-10: the
// flow by keyboard alone; progress, closing and reopening, editing and cancelling during
// an export; a dismissed picker; a scale that is too large; the settings after a reload.
// T-11's browser part: the 500-node design's export times and the editor's responsiveness
// during an export (Chromium). T-21: axe in each state of the dialog, the progress bar's
// name and value text, and the announcements (Chromium: TD-28). WebKit waits for CI (T-0215).
import { readFile, writeFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";

import type { TestInfo } from "@playwright/test";

import { cli, hooksReady, solidPng } from "./designs";
import { expect, type Locator, type Page, test } from "./fixtures";
import { decodePng, encodePng } from "./png";
import { capture, GOLDEN, type Image, replay } from "./scenes";
import { expectNoAxeViolations, newDesign, workerGraphics } from "./shell";

interface Delivered {
  name: string;
  mediaType: string;
  bytes: number[];
  serial: number;
}

/** No pickers of the File System Access API, as in Firefox and Safari: a download. */
function withoutPickers() {
  for (const name of ["showSaveFilePicker", "showOpenFilePicker"]) {
    Object.defineProperty(window, name, { value: undefined, configurable: true });
  }
}

/** A save picker that keeps what is written in `window.pickedFiles`, as Chromium's would. */
function stubSavePicker() {
  const picked: { name: string; bytes: number[] }[] = [];
  Object.assign(window, {
    pickedFiles: picked,
    showSaveFilePicker: (options: { suggestedName: string }) =>
      Promise.resolve({
        name: options.suggestedName,
        createWritable: () =>
          Promise.resolve({
            write: async (blob: Blob) => {
              picked.push({
                name: options.suggestedName,
                bytes: [...new Uint8Array(await blob.arrayBuffer())],
              });
            },
            close: () => Promise.resolve(),
          }),
      }),
  });
}

/**
 * Encode workers that fail as they start while `window.breakEncoder` holds:
 * `export.encode_failed` (section 9).
 */
function breakableEncoder() {
  const Original = window.Worker;
  window.Worker = class extends Original {
    constructor(url: string | URL, options?: WorkerOptions) {
      const broken =
        options?.name === "chromavel-encode" &&
        (window as unknown as { breakEncoder?: boolean }).breakEncoder === true;
      if (broken) {
        super(
          URL.createObjectURL(new Blob(['throw new Error("broken")'], { type: "text/javascript" })),
        );
      } else {
        super(url, options);
      }
    }
  };
}

const dialog = (page: Page) => page.getByRole("dialog", { name: "Export" });
const exportButton = (page: Page) =>
  dialog(page).getByRole("button", { name: "Export", exact: true });

async function lastSerial(page: Page): Promise<number> {
  return page.evaluate(() => window.chromavelTestHooks?.exports.last()?.serial ?? 0);
}

/** The file delivered after the `after`-th. */
async function delivered(page: Page, after: number): Promise<Delivered> {
  await expect.poll(() => lastSerial(page), { timeout: 30_000 }).toBeGreaterThan(after);
  return page.evaluate(() => {
    const last = window.chromavelTestHooks?.exports.last();
    if (last == null) throw new Error("nothing delivered");
    return last;
  });
}

interface ExportOptions {
  scale?: string;
  format?: "PNG" | "JPEG";
  /** Sets the chosen format's options in the open dialog. */
  options?: (dialog: Locator) => Promise<void>;
}

/** The design's first artboard exported through the dialog, opened by its shortcut. */
async function exportFile(page: Page, options: ExportOptions = {}): Promise<Delivered> {
  const before = await lastSerial(page);
  await page.keyboard.press("ControlOrMeta+Shift+E");
  await expect(dialog(page)).toBeVisible();
  if (options.format !== undefined) {
    await dialog(page)
      .getByRole("button", { name: /Format/ })
      .click();
    await page.getByRole("option", { name: options.format, exact: true }).click();
  }
  await dialog(page)
    .getByRole("radio", { name: options.scale ?? "1×", exact: true })
    .click();
  await options.options?.(dialog(page));
  await expect(exportButton(page)).toBeEnabled();
  await exportButton(page).click();
  const file = await delivered(page, before);
  await expect(dialog(page)).toBeHidden();
  return file;
}

/** `image` without a border of `border` pixels. */
function crop(image: { width: number; height: number; rgba: ArrayLike<number> }, border: number) {
  const width = image.width - 2 * border;
  const height = image.height - 2 * border;
  const rgba: number[] = [];
  for (let y = border; y < image.height - border; y++) {
    const start = (y * image.width + border) * 4;
    for (let index = start; index < start + width * 4; index++) rgba.push(image.rgba[index] ?? 0);
  }
  return { width, height, rgba };
}

/** `chromavel compare` of two files with the cross-backend tolerance. */
function compare(testInfo: TestInfo, reference: string, actual: string, name: string): void {
  const result = cli([
    "compare",
    reference,
    actual,
    "--tolerance",
    "cross-backend",
    "--difference",
    testInfo.outputPath(`${name}-difference.png`),
  ]);
  // Printed for the tolerance calibration in testing-strategy.md.
  console.log(`${testInfo.project.name} ${name}: ${result.stdout}${result.stderr}`);
  expect(result.status, `${name}: ${result.stdout}${result.stderr}`).toBe(0);
}

async function openEditor(page: Page, ...init: (() => void)[]): Promise<void> {
  for (const script of init.length === 0 ? [withoutPickers] : init) {
    await page.addInitScript(script);
  }
  await newDesign(page);
  await hooksReady(page);
  test.skip(!(await workerGraphics(page)), "no WebGPU or WebGL2 in a worker");
}

/** The layer count of the open design. */
async function layers(page: Page): Promise<number> {
  return page.evaluate(() => window.chromavelTestHooks?.stores().LayerTree.length ?? 0);
}

/** A rectangle inserted on the first artboard, as a drawing during an export would. */
async function drawRectangle(page: Page): Promise<void> {
  await page.evaluate(async () => {
    const hooks = window.chromavelTestHooks;
    const artboard = hooks?.stores().LayerTree.find((row) => row.kind === "artboard");
    if (hooks === undefined || artboard === undefined) throw new Error("no artboard");
    await hooks.dispatch({
      type: "InsertNode",
      node: {
        name: "Drawn meanwhile",
        kind: "shape",
        geometry: { type: "rectangle", corner_radii: [0, 0, 0, 0] },
        size: [120, 90],
        transform: [1, 0, 0, 1, 600, 400],
        fill: { type: "solid", color: [0.1, 0.7, 0.3, 1] },
      } as never,
      parent: { node: artboard.id },
    });
  });
}

/** Sets the first artboard's size. */
async function resizeArtboard(page: Page, size: [number, number]): Promise<void> {
  await page.evaluate(async (side) => {
    const hooks = window.chromavelTestHooks;
    const artboard = hooks?.stores().DocumentInfo?.artboards[0];
    if (hooks === undefined || artboard === undefined) throw new Error("no artboard");
    await hooks.dispatch({
      type: "SetProps",
      ids: [artboard.id],
      patch: { kind: "artboard", size: side },
    });
  }, size);
}

test("t1 the dialog's PNG equals the canvas at 100% and 200%, and the export scene its reference", async ({
  page,
}, testInfo) => {
  test.setTimeout(120_000);
  await openEditor(page);
  // `shapes` has an opaque white artboard of 200 × 200 at the origin.
  await replay(page, "shapes");
  for (const scale of [1, 2]) {
    const file = await exportFile(page, { scale: `${String(scale)}×` });
    const png = decodePng(Buffer.from(file.bytes));
    expect([png.width, png.height]).toEqual([200 * scale, 200 * scale]);
    // Nothing hovered under the pointer: no hover outline on the canvas.
    await page.mouse.move(0, 0);
    const screen: Image = await capture(page, {
      kind: "screen",
      size: [200 * scale, 200 * scale],
      devicePixelRatio: 1,
      origin: [0, 0],
      zoom: scale,
    });
    // The canvas draws the artboard's outline on its edge; the comparison leaves out the
    // border (T-1). Both pictures are opaque, so straight and premultiplied are the same.
    const border = 2 * scale;
    const expected = testInfo.outputPath(`shapes-${String(scale)}x-canvas.png`);
    const actual = testInfo.outputPath(`shapes-${String(scale)}x-export.png`);
    const canvas = crop(screen, border);
    const exported = crop(png, border);
    await writeFile(expected, encodePng(canvas.width, canvas.height, canvas.rgba));
    await writeFile(actual, encodePng(exported.width, exported.height, exported.rgba));
    compare(testInfo, expected, actual, `shapes-${String(scale)}x`);
  }
  // The `export` scene: a transparent artboard away from the origin, one shape past its
  // edge and a second artboard that must not appear; its reference is the export at 2×.
  await replay(page, "export");
  const file = await exportFile(page, { scale: "2×" });
  expect(file.name).toBe("Export@2x.png");
  const actual = testInfo.outputPath("export-transparent-dialog.png");
  await writeFile(actual, Buffer.from(file.bytes));
  compare(
    testInfo,
    fileURLToPath(new URL("export-transparent.png", GOLDEN)),
    actual,
    "export-transparent",
  );
});

test("t8 the dialog's exports equal chromavel export of the saved file", async ({
  page,
}, testInfo) => {
  test.setTimeout(120_000);
  await openEditor(page);
  const png = Array.from(solidPng(64, 48, [30, 160, 90]));
  await page.evaluate(async (bytes) => {
    const hooks = window.chromavelTestHooks;
    const artboard = hooks?.stores().LayerTree.find((row) => row.kind === "artboard");
    if (hooks === undefined || artboard === undefined) throw new Error("no artboard");
    for (const node of [
      {
        name: "Box",
        kind: "shape",
        geometry: { type: "rectangle", corner_radii: [24, 24, 24, 24] },
        size: [500, 300],
        transform: [1, 0, 0, 1, 120, 120],
        fill: { type: "solid", color: [0.2, 0.4, 0.8, 1] },
      },
      {
        name: "Title",
        kind: "text",
        content: "Export",
        transform: [1, 0, 0, 1, 200, 600],
        style: {
          family: "Inter",
          weight: 700,
          italic: false,
          size: 120,
          fill: { type: "solid", color: [0.1, 0.1, 0.1, 1] },
        },
        box: { mode: "auto_width" },
        align: "start",
      },
    ]) {
      await hooks.dispatch({
        type: "InsertNode",
        node: node as never,
        parent: { node: artboard.id },
      });
    }
    await hooks.dispatch({ type: "ImportImage", bytes: new Uint8Array(bytes), name: "photo.png" });
    await hooks.dispatch({ type: "SetDocumentName", name: "Round trip" });
  }, png);
  await expect
    .poll(() =>
      page.evaluate(() =>
        (window.chromavelTestHooks?.stores().LayerTree ?? []).some((row) => row.kind === "image"),
      ),
    )
    .toBe(true);
  const download = page.waitForEvent("download");
  await page.keyboard.press("ControlOrMeta+S");
  const project = testInfo.outputPath("Round trip.chromavel");
  await (await download).saveAs(project);

  const cases = [
    { name: "png-1x", scale: 1, extension: "png", args: [] as string[] },
    { name: "png-2x", scale: 2, extension: "png", args: [] as string[] },
    // Quality 100 keeps the encoder's rounding below the tolerance: at lower qualities a
    // difference of one level in a pixel can move a block's coefficients across a
    // quantization step, which the cross-backend tolerance is not made for.
    {
      name: "jpeg",
      scale: 1,
      extension: "jpg",
      args: ["--format", "jpeg", "--quality", "100"],
      format: "JPEG" as const,
    },
  ];
  for (const { name, scale, extension, args, format } of cases) {
    const file = await exportFile(page, {
      scale: `${String(scale)}×`,
      ...(format !== undefined && {
        format,
        options: async (open: Locator) => {
          const quality = open.getByRole("spinbutton", { name: "Quality" });
          await quality.fill("100");
          await quality.press("Tab");
        },
      }),
    });
    expect(file.name).toBe(`Round trip${scale === 1 ? "" : `@${String(scale)}x`}.${extension}`);
    const browser = testInfo.outputPath(`${name}-browser.${extension}`);
    await writeFile(browser, Buffer.from(file.bytes));
    const output = testInfo.outputPath(`${name}-cli.${extension}`);
    const exported = cli(["export", project, "-o", output, "--scale", String(scale), ...args]);
    expect(exported.status, exported.stderr).toBe(0);
    // Nothing but a driver's notice on the GPU used (RADV prints one).
    expect(exported.stderr.replace(/^WARNING: radv .*\n/m, "")).toBe("");
    if (extension === "png") {
      const ours = decodePng(Buffer.from(file.bytes));
      const theirs = decodePng(await readFile(output));
      expect([ours.width, ours.height]).toEqual([theirs.width, theirs.height]);
      expect([ours.width, ours.height]).toEqual([1920 * scale, 1080 * scale]);
    }
    // `compare` refuses pictures of different sizes.
    compare(testInfo, output, browser, name);
  }
});

test("t10 by keyboard alone: JPEG at 2×, delivered with its name, remembered after a reload", async ({
  page,
  browserName,
}) => {
  test.setTimeout(120_000);
  const picker = browserName === "chromium";
  await openEditor(page, picker ? stubSavePicker : withoutPickers);
  const url = page.url();
  await page.keyboard.press("ControlOrMeta+Shift+E");
  await expect(dialog(page)).toBeVisible();
  // The browser did nothing of its own: the same page, the dialog on top.
  expect(page.url()).toBe(url);
  const format = dialog(page).getByRole("button", { name: /Format/ });
  await expect(format).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("option", { name: "JPEG", exact: true })).toBeVisible();
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
  await expect(format).toContainText("JPEG");
  // The scale: one tab stop, on its first preset; arrow keys between them, Space to press.
  await page.keyboard.press("Tab");
  await expect(dialog(page).getByRole("radio", { name: "0.5×", exact: true })).toBeFocused();
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("Space");
  await expect(dialog(page).getByRole("radio", { name: "2×", exact: true })).toBeChecked();
  await page.keyboard.press("Tab");
  await expect(dialog(page).getByRole("spinbutton", { name: "Custom scale" })).toBeFocused();
  await page.keyboard.press("Tab");
  const quality = dialog(page).getByRole("spinbutton", { name: "Quality" });
  await expect(quality).toBeFocused();
  await page.keyboard.press("ControlOrMeta+a");
  await page.keyboard.type("75");
  await expect(page.getByTestId("export-summary")).toContainText("3,840 × 2,160 px · about");
  const download = picker ? null : page.waitForEvent("download");
  const before = await lastSerial(page);
  // `Enter` in a field exports, once the estimate of the settings is back.
  await expect(exportButton(page)).toBeEnabled();
  await page.keyboard.press("Enter");
  const file = await delivered(page, before);
  expect(file.name).toBe("Untitled design@2x.jpg");
  expect(file.mediaType).toBe("image/jpeg");
  await expect(page.getByText("Exported Untitled design@2x.jpg")).toBeVisible();
  if (download !== null) {
    expect((await download).suggestedFilename()).toBe("Untitled design@2x.jpg");
  } else {
    const picked = await page.evaluate(
      () => (window as unknown as { pickedFiles: { name: string; bytes: number[] }[] }).pickedFiles,
    );
    expect(picked.map((entry) => entry.name)).toEqual(["Untitled design@2x.jpg"]);
    expect(picked[0]?.bytes).toEqual(file.bytes);
  }
  // The file decodes in the browser at the summary's size.
  const size = await page.evaluate(async (bytes) => {
    const bitmap = await createImageBitmap(
      new Blob([new Uint8Array(bytes)], { type: "image/jpeg" }),
    );
    return [bitmap.width, bitmap.height];
  }, file.bytes);
  expect(size).toEqual([3840, 2160]);

  // The File menu's "Export…" and the header's "Export" open it as well.
  await page.getByRole("button", { name: "File", exact: true }).click();
  await page.getByRole("menuitem", { name: "Export…" }).click();
  await expect(dialog(page)).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(dialog(page)).toBeHidden();
  await page.getByRole("banner").getByRole("button", { name: "Export", exact: true }).click();
  await expect(dialog(page)).toBeVisible();
  await page.keyboard.press("Escape");

  // During an export held at encoding: progress, closing, drawing, reopening, cancelling.
  await page.evaluate(() => {
    window.chromavelTestHooks?.exports.pauseEncode(true);
  });
  const count = await lastSerial(page);
  await page.keyboard.press("ControlOrMeta+Shift+E");
  await expect(format).toBeFocused();
  await expect(exportButton(page)).toBeEnabled();
  await page.keyboard.press("Tab");
  await page.keyboard.press("Tab");
  await page.keyboard.press("Enter");
  const progress = dialog(page).getByRole("progressbar", { name: "Export progress" });
  await expect(progress).toContainText("Encoding…");
  await expect(dialog(page).getByRole("radio", { name: "1×", exact: true })).toBeDisabled();
  // `Escape` closes the dialog and leaves the export running.
  await page.keyboard.press("Escape");
  await expect(dialog(page)).toBeHidden();
  const status = page.getByRole("contentinfo").getByRole("button", { name: /^Exporting… / });
  await expect(status).toBeVisible();
  const layersBefore = await layers(page);
  await drawRectangle(page);
  expect(await layers(page)).toBe(layersBefore + 1);
  await status.focus();
  await page.keyboard.press("Enter");
  await expect(dialog(page)).toBeVisible();
  await dialog(page).getByRole("button", { name: "Cancel export" }).focus();
  await page.keyboard.press("Enter");
  await expect(dialog(page).getByText("Export cancelled")).toBeAttached();
  await expect(exportButton(page)).toBeVisible();
  await page.evaluate(() => {
    window.chromavelTestHooks?.exports.pauseEncode(false);
  });
  await page.waitForTimeout(500);
  expect(await lastSerial(page)).toBe(count);
  await expect(status).toBeHidden();
  await page.keyboard.press("Escape");

  if (picker) {
    // A dismissed picker starts nothing.
    await page.evaluate(() => {
      Object.assign(window, {
        showSaveFilePicker: () => Promise.reject(new DOMException("closed", "AbortError")),
      });
    });
    await page.keyboard.press("ControlOrMeta+Shift+E");
    await expect(format).toBeFocused();
    await expect(exportButton(page)).toBeEnabled();
    await page.keyboard.press("Tab");
    await page.keyboard.press("Tab");
    await page.keyboard.press("Enter");
    await page.waitForTimeout(300);
    await expect(dialog(page).getByRole("progressbar")).toHaveCount(0);
    await expect(exportButton(page)).toBeEnabled();
    expect(await lastSerial(page)).toBe(count);
    await page.keyboard.press("Escape");
  }

  // A scale that is too large disables "Export" with its message.
  await resizeArtboard(page, [8000, 8000]);
  await page.keyboard.press("ControlOrMeta+Shift+E");
  await expect(format).toBeFocused();
  await page.keyboard.press("Tab");
  for (let step = 0; step < 4; step++) await page.keyboard.press("ArrowRight");
  await page.keyboard.press("Space");
  await expect(dialog(page).getByRole("radio", { name: "4×", exact: true })).toBeChecked();
  await expect(page.getByTestId("export-invalid")).toContainText("The largest export is");
  await expect(exportButton(page)).toBeDisabled();
  await page.keyboard.press("Escape");

  // The settings of the last export are there again after a reload.
  await page.reload();
  await hooksReady(page);
  // `file.export` is enabled once the design's artboard is known.
  await expect
    .poll(() =>
      page.evaluate(() => window.chromavelTestHooks?.stores().DocumentInfo?.artboards.length ?? 0),
    )
    .toBeGreaterThan(0);
  await page.keyboard.press("ControlOrMeta+Shift+E");
  await expect(format).toBeFocused();
  await expect(format).toContainText("JPEG");
  await expect(dialog(page).getByRole("radio", { name: "2×", exact: true })).toBeChecked();
  await expect(quality).toHaveValue("75");
});

/** 499 rectangles on the first artboard: with it, 500 nodes (SPEC-EDT-009 T-30). */
async function fill(page: Page) {
  await page.evaluate(async () => {
    const hooks = window.chromavelTestHooks;
    const artboard = hooks?.stores().LayerTree.find((row) => row.kind === "artboard");
    if (hooks === undefined || artboard === undefined) throw new Error("no artboard");
    for (let index = 0; index < 499; index++) {
      await hooks.dispatch({
        type: "InsertNode",
        node: {
          name: `Shape ${String(index)}`,
          kind: "shape",
          geometry: { type: "rectangle", corner_radii: [0, 0, 0, 0] },
          size: [60, 60],
          transform: [1, 0, 0, 1, 40 + (index % 25) * 74, 40 + Math.floor(index / 25) * 50],
          fill: { type: "solid", color: [(index % 7) / 7, 0.4, 0.7, 1] },
        } as never,
        parent: { node: artboard.id },
      });
    }
  });
}

interface LongTaskStore {
  longTasks: number[];
  longTaskObserver?: PerformanceObserver;
}

/** Starts collecting main-thread tasks over 50 ms. */
async function watchLongTasks(page: Page): Promise<void> {
  await page.evaluate(() => {
    const store = window as unknown as LongTaskStore;
    store.longTasks = [];
    store.longTaskObserver = new PerformanceObserver((list) => {
      for (const entry of list.getEntries()) store.longTasks.push(entry.duration);
    });
    store.longTaskObserver.observe({ type: "longtask" });
  });
}

async function takeLongTasks(page: Page): Promise<number[]> {
  return page.evaluate(() => {
    const store = window as unknown as LongTaskStore;
    store.longTaskObserver?.disconnect();
    return store.longTasks;
  });
}

test("t11 the 500-node design: export times and the editor during an export", async ({
  page,
  browserName,
}, testInfo) => {
  test.skip(browserName !== "chromium", "performance is measured in Chromium");
  test.setTimeout(180_000);
  await page.setViewportSize({ width: 1280, height: 800 });
  await openEditor(page);
  await fill(page);
  await expect.poll(() => layers(page)).toBeGreaterThanOrEqual(500);
  // A first export builds the pipelines and loads the encoder's module.
  await exportFile(page, { scale: "0.5×" });

  // From "Export" to the delivered file, at 1× and 2×; the longest main-thread task of
  // the 2× export.
  const times: Record<string, number> = {};
  let longest = 0;
  for (const scale of [1, 2]) {
    await page.keyboard.press("ControlOrMeta+Shift+E");
    await dialog(page)
      .getByRole("radio", { name: `${String(scale)}×`, exact: true })
      .click();
    await expect(exportButton(page)).toBeEnabled();
    const before = await lastSerial(page);
    if (scale === 2) await watchLongTasks(page);
    const start = Date.now();
    await exportButton(page).click();
    await delivered(page, before);
    times[`${String(scale)}x`] = Date.now() - start;
    if (scale === 2) longest = Math.max(0, ...(await takeLongTasks(page)));
    await expect(dialog(page)).toBeHidden();
  }

  // A pan with the hand tool that spans an export: the export starts, the dialog is
  // closed and the pan runs until the file is delivered, and for a second after. 4×, the
  // longest export of this design, so that the pan spans most of it.
  await page.evaluate(() =>
    window.chromavelTestHooks?.dispatch({ type: "SetTool", tool: "chromavel.tool.hand" }),
  );
  const box = await page.getByRole("main", { name: "Canvas" }).boundingBox();
  if (box === null) throw new Error("no canvas host");
  const take = () => page.evaluate(() => window.chromavelTestHooks?.takeFrameStats() ?? []);
  await page.keyboard.press("ControlOrMeta+Shift+E");
  await dialog(page).getByRole("radio", { name: "4×", exact: true }).click();
  await expect(exportButton(page)).toBeEnabled();
  const before = await lastSerial(page);
  await watchLongTasks(page);
  const panStart = Date.now();
  await exportButton(page).click();
  await dialog(page).getByRole("button", { name: "Close" }).click();
  await take();
  const [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
  await page.mouse.move(x, y);
  await page.mouse.down();
  let deliveredAt: number | null = null;
  let stepsDuringExport = 0;
  for (let step = 0; deliveredAt === null || Date.now() - deliveredAt < 1000; step++) {
    const phase = (step % 120) / 120;
    await page.mouse.move(x + Math.sin(phase * Math.PI * 2) * 200, y);
    await page.waitForTimeout(16);
    if (deliveredAt === null) {
      stepsDuringExport += 1;
      if ((await lastSerial(page)) > before) deliveredAt = Date.now();
    }
    if (Date.now() - panStart > 60_000) throw new Error("the export did not end");
  }
  await page.mouse.up();
  const panLongest = Math.max(0, ...(await takeLongTasks(page)));
  const stats = await take();
  const latencies = stats
    .flatMap((frame) => (frame.latencyMs === undefined ? [] : [frame.latencyMs]))
    .sort((a, b) => a - b);
  const p95 = latencies[Math.min(latencies.length - 1, Math.floor(0.95 * latencies.length))] ?? NaN;

  const report = {
    exportMs1x: times["1x"],
    exportMs2x: times["2x"],
    longestTaskMs2x: longest,
    exportMs4xDuringPan: deliveredAt - panStart,
    panStepsDuringExport: stepsDuringExport,
    panLongestTaskMs: panLongest,
    panLatencyP95Ms: p95,
    panTimedFrames: latencies.length,
  };
  console.log(`export, 500 nodes: ${JSON.stringify(report)}`);
  await testInfo.attach("export-performance.json", {
    body: JSON.stringify(report),
    contentType: "application/json",
  });
  // TR-1 at 1× on the development machine; TR-4: no task over 50 ms, the pan within NFR-02.
  expect(times["1x"]).toBeLessThanOrEqual(3000);
  expect(longest).toBeLessThanOrEqual(50);
  expect(panLongest).toBeLessThanOrEqual(50);
  expect(p95).toBeLessThanOrEqual(50);
});

test("t21 the dialog in each state, the header button and the status bar have no axe violations", async ({
  page,
  browserName,
}) => {
  // Its first run, on the editor, crashes Firefox's content process (TD-28); Chromium checks it.
  test.skip(browserName === "firefox", "axe-core crashes Firefox's content process (TD-28)");
  test.setTimeout(120_000);
  // Axe waits for animations to end; the indeterminate bar's sweep and the status bar's
  // spinner end only under reduced motion.
  await page.emulateMedia({ reducedMotion: "reduce" });
  await openEditor(page, withoutPickers, breakableEncoder);
  await expectNoAxeViolations(page, "the editor with the header's Export button");

  // Settings.
  await page.keyboard.press("ControlOrMeta+Shift+E");
  await expect(page.getByTestId("export-summary")).toContainText("1,920 × 1,080 px");
  await expectNoAxeViolations(page, "settings");

  // Invalid: the message is the Export button's description.
  await page.keyboard.press("Escape");
  await resizeArtboard(page, [8000, 8000]);
  await page.keyboard.press("ControlOrMeta+Shift+E");
  await dialog(page).getByRole("radio", { name: "4×", exact: true }).click();
  const invalid = page.getByTestId("export-invalid");
  await expect(invalid).toContainText("The largest export is");
  await expect(exportButton(page)).toHaveAttribute(
    "aria-describedby",
    (await invalid.getAttribute("id")) ?? "",
  );
  await expectNoAxeViolations(page, "invalid");
  await dialog(page).getByRole("radio", { name: "1×", exact: true }).click();
  await resizeArtboard(page, [1920, 1080]);
  await expect(exportButton(page)).toBeEnabled();

  // Running, held at encoding: its announcement and the progress bar's name and value.
  await page.evaluate(() => {
    window.chromavelTestHooks?.exports.pauseEncode(true);
  });
  await exportButton(page).click();
  const progress = dialog(page).getByRole("progressbar", { name: "Export progress" });
  await expect(progress).toContainText("Encoding…");
  await expect(progress).toHaveAttribute("aria-valuetext", /^Encoding… /);
  await expect(
    dialog(page).getByRole("status").filter({ hasText: "Export started" }),
  ).toBeAttached();
  await expectNoAxeViolations(page, "running");
  await dialog(page).getByRole("button", { name: "Close" }).click();
  await expect(
    page.getByRole("contentinfo").getByRole("button", { name: /^Exporting… / }),
  ).toBeVisible();
  await expectNoAxeViolations(page, "the status bar's export");
  await page
    .getByRole("contentinfo")
    .getByRole("button", { name: /^Exporting… / })
    .click();
  await dialog(page).getByRole("button", { name: "Cancel export" }).click();
  await expect(
    dialog(page).getByRole("status").filter({ hasText: "Export cancelled" }),
  ).toBeAttached();
  await page.evaluate(() => {
    window.chromavelTestHooks?.exports.pauseEncode(false);
  });

  // Failed: the encode worker cannot start; the alert says so and the settings are back.
  await page.evaluate(() => {
    (window as unknown as { breakEncoder: boolean }).breakEncoder = true;
  });
  await exportButton(page).click();
  await expect(dialog(page).getByRole("alert")).toHaveText("The image could not be encoded.");
  await expect(exportButton(page)).toBeEnabled();
  await expectNoAxeViolations(page, "failed");
});
