// SPEC-EDT-001 in the browser, against the test-hooks build. T-8: the editor opens a new
// design fitted to the canvas (FR-9); resizing the canvas and changing the pixel ratio keep
// the page point at its center (FR-10), and the backing size follows (TR-4). Where the
// browser has graphics, the engine draws the artboard on the pasteboard.
import { expect, type Page, test } from "./fixtures";
import { decodePng } from "./png";

interface View {
  zoom: number;
  origin: [number, number];
  canvasSize: [number, number];
  backing: [number, number] | null;
}

async function view(page: Page): Promise<View> {
  return page.evaluate(() => {
    const hooks = window.chromavelTestHooks;
    if (hooks === undefined) throw new Error("no test hooks");
    const { zoom, origin, canvasSize } = hooks.viewport();
    return { zoom, origin, canvasSize, backing: hooks.canvasBackingSize() };
  });
}

/** The page point at the canvas center. */
function center({ zoom, origin, canvasSize }: View): [number, number] {
  return [origin[0] + canvasSize[0] / 2 / zoom, origin[1] + canvasSize[1] / 2 / zoom];
}

async function openEditor(page: Page): Promise<View> {
  await page.goto("/edit/new");
  await page.waitForFunction(() => window.chromavelTestHooks !== undefined);
  // The new design is fitted once the canvas has a size.
  await page.waitForFunction(() => {
    const viewport = window.chromavelTestHooks?.viewport();
    return viewport !== undefined && viewport.canvasSize[0] > 0 && viewport.zoom !== 1;
  });
  return view(page);
}

function expectClose(actual: [number, number], expected: [number, number]): void {
  expect(actual[0]).toBeCloseTo(expected[0], 6);
  expect(actual[1]).toBeCloseTo(expected[1], 6);
}

test("t8 the new design is fitted and resizing keeps the center", async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 800 });
  const fitted = await openEditor(page);
  // The 1,920 × 1,080 artboard, centered with 48 px padding along its tighter axis.
  const [width, height] = fitted.canvasSize;
  expect(fitted.zoom).toBeCloseTo(Math.min((width - 96) / 1920, (height - 96) / 1080), 9);
  expectClose(center(fitted), [960, 540]);
  const ratio = await page.evaluate(() => window.devicePixelRatio);
  expect(fitted.backing).toEqual([Math.round(width * ratio), Math.round(height * ratio)]);

  await page.setViewportSize({ width: 1000, height: 700 });
  await page.waitForFunction((before) => {
    const hooks = window.chromavelTestHooks;
    const size = hooks?.viewport().canvasSize[0];
    return (
      size !== before &&
      hooks?.canvasBackingSize()?.[0] === Math.round((size ?? 0) * window.devicePixelRatio)
    );
  }, width);
  const resized = await view(page);
  expect(resized.zoom).toBe(fitted.zoom);
  expectClose(center(resized), center(fitted));
  expect(resized.backing).toEqual([
    Math.round(resized.canvasSize[0] * ratio),
    Math.round(resized.canvasSize[1] * ratio),
  ]);
});

test("t8 a pixel-ratio change keeps the center and doubles the backing size", async ({
  page,
  browserName,
}) => {
  test.skip(browserName !== "chromium", "the pixel ratio changes at run time through CDP");
  await page.setViewportSize({ width: 1280, height: 800 });
  const before = await openEditor(page);
  // Chromium's emulated ratio fires neither the resolution media query nor a resize, as a
  // move to another display does; one pixel more width lets the resize observer see it.
  const session = await page.context().newCDPSession(page);
  await session.send("Emulation.setDeviceMetricsOverride", {
    width: 1281,
    height: 800,
    deviceScaleFactor: 2,
    mobile: false,
  });
  // The backing size changes at once; the viewport after the engine's answer.
  await page.waitForFunction((width) => {
    const hooks = window.chromavelTestHooks;
    const backing = hooks?.canvasBackingSize()?.[0];
    return (
      backing !== width &&
      backing === Math.round((hooks?.viewport().canvasSize[0] ?? 0) * window.devicePixelRatio)
    );
  }, before.backing?.[0]);
  const after = await view(page);
  expect(after.canvasSize[1]).toBe(before.canvasSize[1]);
  expect(after.backing).toEqual([
    Math.round(after.canvasSize[0] * 2),
    Math.round(after.canvasSize[1] * 2),
  ]);
  expectClose(center(after), center(before));
});

test("the engine draws the artboard on the theme's pasteboard", async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 800 });
  // Without graphics in a worker (Firefox on CI's runners; Playwright's Linux WebKit, which
  // has WebGL2 only on the main thread) no renderer can be created (TD-29). The renderer runs
  // in the engine worker, so the probe does too. The fixture's stand-in `navigator.gpu` has
  // no `requestAdapter`.
  const graphics = await page.evaluate(async () => {
    const probe = `postMessage(typeof navigator.gpu?.requestAdapter === "function" ||
      new OffscreenCanvas(1, 1).getContext("webgl2") !== null)`;
    const url = URL.createObjectURL(new Blob([probe], { type: "text/javascript" }));
    const worker = new Worker(url);
    try {
      return await new Promise<boolean>((resolve) => {
        worker.onmessage = (event: MessageEvent<boolean>) => {
          resolve(event.data);
        };
        worker.onerror = () => {
          resolve(false);
        };
      });
    } finally {
      worker.terminate();
      URL.revokeObjectURL(url);
    }
  });
  test.skip(!graphics, "no WebGPU or WebGL2");
  await openEditor(page);
  const host = page.getByRole("main", { name: "Canvas" });
  const canvas = host.locator("canvas");
  const pasteboard = await host.evaluate(
    (element) => getComputedStyle(element.querySelector("div") ?? element).backgroundColor,
  );
  const expected = pasteboard.match(/\d+/g)?.slice(0, 3).map(Number) ?? [];

  // Frames arrive asynchronously: poll until the center is the white artboard.
  await expect
    .poll(async () => {
      const image = decodePng(await canvas.screenshot());
      const at = (x: number, y: number) => {
        const index = (Math.floor(y) * image.width + Math.floor(x)) * 4;
        return Array.from(image.rgba.subarray(index, index + 3));
      };
      return { center: at(image.width / 2, image.height / 2), corner: at(4, 4) };
    })
    .toEqual({ center: [255, 255, 255], corner: expected });
});
