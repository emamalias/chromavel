// Rendering spike (M1.4) in the test-hooks build, which serves `/dev/render-spike`:
// the canvas is not blank, forced WebGL2 matches WebGPU, a lost device recovers without
// a reload, size and device-pixel ratio follow the canvas, and a browser without GPU
// access gets the unsupported-device message. Measurements are printed for the report.
// M1.6: the browser's frame matches the golden reference that `chromavel render` draws,
// compared by `chromavel compare` (built by `just test-e2e`).
import { spawnSync } from "node:child_process";
import { writeFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";

import { chromium, expect, type Page, test } from "@playwright/test";

const ROUTE = "/dev/render-spike";
/** Readback size for comparisons. */
const READBACK_SIZE_PX = 256;
/** Scene time of the compared frame. */
const READBACK_TIME_SECONDS = 1.5;
/** The scene has six tinted, textured quads on a vignetted backdrop: many colours. */
const MIN_DISTINCT_COLOURS = 100;
/** Per-channel tolerance between backends, in 8-bit code values (dithering and rounding). */
const CHANNEL_TOLERANCE = 2;
/**
 * Share of channels that may exceed the tolerance: quad edges are not anti-aliased, so
 * rasterization rules may differ on edge pixels (M1.4 report: 0.09 % on SwiftShader).
 */
const MAX_DIFFERING_CHANNEL_SHARE = 0.005;
/** The CLI and the spike scene's golden reference (M1.6), rendered at the readback time and size. */
const CLI = fileURLToPath(new URL("../../../target/debug/chromavel", import.meta.url));
const SPIKE_REFERENCE = fileURLToPath(
  new URL("../../../tests/golden/spike-scene.png", import.meta.url),
);

async function open(page: Page, query = ""): Promise<void> {
  await page.goto(`${ROUTE}${query}`);
  const status = page.getByTestId("spike-status");
  await expect(status).toHaveText(/^(Rendering|The renderer stopped)\.$/, { timeout: 20_000 });
  if ((await status.textContent()) === "Rendering.") return;

  const detail = (await page.getByTestId("spike-failure-detail").textContent()) ?? "no detail";
  const unsupported =
    (await page.getByRole("alert").getByRole("heading").textContent()) ===
    "This device cannot run Chromavel";
  // Without a GPU, Firefox offers no WebGL2 and Playwright's Linux WebKit none in workers, so
  // they correctly get the unsupported-device message (M1.4 report, finding 9). Chromium
  // always has SwiftShader, so it never skips.
  test.skip(
    unsupported && page.context().browser()?.browserType().name() !== "chromium",
    `No WebGPU or WebGL2 in a worker in this environment: ${detail}`,
  );
  // Name the renderer's error in the failure, so a CI log is enough to diagnose it.
  throw new Error(`The renderer stopped: ${detail}`);
}

async function readFrame(page: Page): Promise<number[]> {
  return page.evaluate(
    ([time, size]) => {
      const hooks = window.chromavelRenderSpike;
      if (hooks === undefined) throw new Error("no render spike hooks");
      return hooks.readFrame(time, size, size);
    },
    [READBACK_TIME_SECONDS, READBACK_SIZE_PX] as const,
  );
}

function distinctColours(rgba: readonly number[]): number {
  const colours = new Set<string>();
  for (let index = 0; index < rgba.length; index += 4) {
    colours.add(rgba.slice(index, index + 3).join());
  }
  return colours.size;
}

/** Distinct colours of the canvas as presented on screen, from a screenshot. */
async function presentedColours(page: Page): Promise<number> {
  const png = await page.getByRole("img").screenshot();
  return page.evaluate(async (base64) => {
    const bytes = Uint8Array.from(atob(base64), (char) => char.charCodeAt(0));
    const bitmap = await createImageBitmap(new Blob([bytes], { type: "image/png" }));
    const canvas = new OffscreenCanvas(bitmap.width, bitmap.height);
    const context = canvas.getContext("2d");
    if (context === null) throw new Error("no 2D context");
    context.drawImage(bitmap, 0, 0);
    const { data } = context.getImageData(0, 0, bitmap.width, bitmap.height);
    const colours = new Set<string>();
    for (let index = 0; index < data.length; index += 4) {
      colours.add(data.slice(index, index + 3).join());
    }
    return colours.size;
  }, png.toString("base64"));
}

async function fact(page: Page, id: string): Promise<string> {
  return (await page.getByTestId(id).textContent()) ?? "";
}

test("the test scene is presented and read back, not blank", async ({ page }, testInfo) => {
  await open(page);
  expect(await presentedColours(page)).toBeGreaterThan(MIN_DISTINCT_COLOURS);
  expect(distinctColours(await readFrame(page))).toBeGreaterThan(MIN_DISTINCT_COLOURS);

  const firstFrameMs = await page.evaluate(
    () => performance.getEntriesByName("spike:first-frame", "measure")[0]?.duration ?? null,
  );
  expect(firstFrameMs).not.toBeNull();
  // Printed for the M1.4 report: backend, intermediate format and first-frame time per browser.
  console.log(
    `${testInfo.project.name}: backend ${await fact(page, "spike.fact.backend")}, ` +
      `intermediate ${await fact(page, "spike.fact.intermediateFormat")}, ` +
      `first frame ${String(firstFrameMs)} ms after page start`,
  );
});

test("forcing WebGL2 gives the same frame as WebGPU", async ({ browser }) => {
  const webGpuPage = await browser.newPage();
  await webGpuPage.goto(`${ROUTE}?backend=webgpu`);
  const status = webGpuPage.getByTestId("spike-status");
  await expect(status).not.toHaveText("Starting the renderer…", { timeout: 20_000 });
  test.skip(
    (await status.textContent()) !== "Rendering.",
    "WebGPU is unavailable in this browser (headless Chromium needs a GPU and CHROMAVEL_E2E_GPU=1)",
  );
  const webGpu = await readFrame(webGpuPage);

  const webGl2Page = await browser.newPage();
  await open(webGl2Page, "?backend=webgl2");
  expect(await fact(webGl2Page, "spike.fact.backend")).toBe("webgl2");
  const webGl2 = await readFrame(webGl2Page);

  expect(webGl2).toHaveLength(webGpu.length);
  let differing = 0;
  for (let index = 0; index < webGpu.length; index++) {
    if (Math.abs((webGpu[index] ?? 0) - (webGl2[index] ?? 0)) > CHANNEL_TOLERANCE) differing++;
  }
  console.log(`webgpu vs webgl2: ${String(differing)} of ${String(webGpu.length)} channels differ`);
  expect(differing / webGpu.length).toBeLessThanOrEqual(MAX_DIFFERING_CHANNEL_SHARE);
});

test("the frame matches the golden reference drawn by chromavel render", async ({
  page,
}, testInfo) => {
  await open(page);
  const backend = await fact(page, "spike.fact.backend");
  const rgba = await readFrame(page);
  // Opaque everywhere, so the straight-alpha canvas below stores the pixels unchanged.
  expect(rgba.filter((value, index) => index % 4 === 3 && value !== 255)).toHaveLength(0);
  const png = await page.evaluate(
    async ([pixels, size]) => {
      const canvas = new OffscreenCanvas(size, size);
      const context = canvas.getContext("2d");
      if (context === null) throw new Error("no 2D context");
      context.putImageData(new ImageData(new Uint8ClampedArray(pixels), size, size), 0, 0);
      const bytes = new Uint8Array(await (await canvas.convertToBlob()).arrayBuffer());
      return btoa(Array.from(bytes, (byte) => String.fromCharCode(byte)).join(""));
    },
    [rgba, READBACK_SIZE_PX] as const,
  );
  const actual = testInfo.outputPath("spike-scene-actual.png");
  await writeFile(actual, Buffer.from(png, "base64"));

  const result = spawnSync(
    CLI,
    [
      "compare",
      SPIKE_REFERENCE,
      actual,
      "--tolerance",
      // The spike's quads are not anti-aliased (TD-35).
      "unaliased-edges",
      "--difference",
      testInfo.outputPath("spike-scene-difference.png"),
    ],
    { encoding: "utf8" },
  );
  expect(result.error, `run ${CLI}: build it with cargo build -p chromavel-cli`).toBeUndefined();
  // Printed for the tolerance calibration in testing-strategy.md.
  console.log(`${testInfo.project.name} (${backend}) vs golden: ${result.stdout}${result.stderr}`);
  expect(result.status, result.stderr).toBe(0);
});

test("a lost device recovers without reloading the page", async ({ page }) => {
  await open(page);
  const backend = await fact(page, "spike.fact.backend");
  for (const count of [1, 2]) {
    await page.getByRole("button", { name: "Simulate device loss" }).click();
    await expect(page.getByTestId("spike.fact.recoveries")).toHaveText(
      `${String(count)} lost, ${String(count)} recovered`,
      { timeout: 10_000 },
    );
    await expect(page.getByTestId("spike-status")).toHaveText("Rendering.");
  }
  expect(await fact(page, "spike.fact.backend")).toBe(backend);
  expect(distinctColours(await readFrame(page))).toBeGreaterThan(MIN_DISTINCT_COLOURS);
});

test("the canvas follows its size and the device-pixel ratio", async ({ browser }) => {
  const context = await browser.newContext({
    viewport: { width: 800, height: 600 },
    deviceScaleFactor: 2,
  });
  const page = await context.newPage();
  await open(page);
  const expected = async () => {
    const width = await page
      .getByRole("img")
      .evaluate((canvas) => canvas.getBoundingClientRect().width);
    return new RegExp(
      `^${String(Math.round(width * 2))} × \\d+ device pixels, device-pixel ratio 2$`,
    );
  };
  await expect(page.getByTestId("spike.fact.canvasSize")).toHaveText(await expected());

  await page.setViewportSize({ width: 500, height: 600 });
  await expect(page.getByTestId("spike.fact.canvasSize")).toHaveText(await expected());
  expect(await presentedColours(page)).toBeGreaterThan(MIN_DISTINCT_COLOURS);
  await context.close();
});

test("without GPU access the unsupported-device message is shown", async ({
  browserName,
  baseURL,
}) => {
  test.skip(browserName !== "chromium", "GPU access is disabled through Chromium flags");
  const browser = await chromium.launch({
    args: ["--disable-gpu", "--disable-software-rasterizer", "--disable-webgl", "--disable-webgl2"],
  });
  const page = await browser.newPage(baseURL === undefined ? {} : { baseURL });
  await page.goto(ROUTE);
  await expect(page.getByRole("alert").getByRole("heading")).toHaveText(
    "This device cannot run Chromavel",
    { timeout: 20_000 },
  );
  await expect(page.getByTestId("spike-status")).toHaveText("The renderer stopped.");
  await browser.close();
});
