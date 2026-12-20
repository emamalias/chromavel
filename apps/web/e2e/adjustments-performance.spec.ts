// SPEC-IMG-001 T-12 in Chromium (test-hooks build, which registers the six basic
// adjustments as the production build does and has the frame hooks): a generated
// 6,000 × 4,000 image fitted into a 1,280 × 800 viewport with all six active, then sixty
// `SetParam` previews of one interaction, one per animation frame. From each dispatch to the
// first frame the session reports after it: at most 33 ms at the 95th percentile, held with
// a GPU (`CHROMAVEL_E2E_GPU=1`) and reported on the software WebGL2 of a headless run. The
// interaction commits as one history step.
import { crc32, deflateSync } from "node:zlib";

import { hooksReady } from "./designs";
import { expect, test } from "./fixtures";
import { newDesign } from "./shell";

const WIDTH = 6000;
const HEIGHT = 4000;

function chunk(type: string, data: Buffer): Buffer {
  const head = Buffer.alloc(8);
  head.writeUInt32BE(data.length, 0);
  head.write(type, 4, "ascii");
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(Buffer.concat([head.subarray(4), data])), 0);
  return Buffer.concat([head, data, crc]);
}

/** An opaque RGB PNG with a horizontal and vertical gradient, so that every pixel varies. */
function gradientPng(width: number, height: number): Buffer {
  const stride = width * 3 + 1;
  const rows = Buffer.alloc(stride * height);
  for (let y = 0; y < height; y += 1) {
    const g = Math.round((y / (height - 1)) * 255);
    for (let x = 0; x < width; x += 1) {
      const at = y * stride + 1 + x * 3;
      rows[at] = Math.round((x / (width - 1)) * 255);
      rows[at + 1] = g;
      rows[at + 2] = 128;
    }
  }
  const header = Buffer.alloc(13);
  header.writeUInt32BE(width, 0);
  header.writeUInt32BE(height, 4);
  header.set([8, 2, 0, 0, 0], 8);
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk("IHDR", header),
    chunk("IDAT", deflateSync(rows, { level: 1 })),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

test("t12 sixty previews on a 24 MP image with six adjustments", async ({
  page,
  browserName,
}, testInfo) => {
  test.skip(browserName !== "chromium", "T-12 runs in Chromium");
  test.skip(!testInfo.project.name.endsWith("-test-hooks"), "needs the frame hooks");
  test.setTimeout(240_000);
  await page.setViewportSize({ width: 1280, height: 800 });
  const png = gradientPng(WIDTH, HEIGHT);
  await page.route("**/t12-photo.png", (route) =>
    route.fulfill({ status: 200, contentType: "image/png", body: png }),
  );
  await newDesign(page);
  await hooksReady(page);

  const result = await page.evaluate(async () => {
    const hooks = window.chromavelTestHooks;
    if (hooks === undefined) throw new Error("no test hooks");
    const bytes = new Uint8Array(await (await fetch("/t12-photo.png")).arrayBuffer());
    const outcome = await hooks.dispatch({ type: "ImportImage", bytes, name: "photo.png" });
    const id = outcome.created[0];
    if (id === undefined) throw new Error("no image");
    await hooks.dispatch({ type: "Select", ids: [id], mode: "Replace" });
    await hooks.dispatch({ type: "ZoomToFit", target: { type: "Selection" } } as never);
    // All six active.
    const values: [string, number][] = [
      ["chromavel.adjust.exposure.stops", 0.5],
      ["chromavel.adjust.temperature.temperature", 20],
      ["chromavel.adjust.contrast.amount", 20],
      ["chromavel.adjust.brightness.amount", 10],
      ["chromavel.adjust.saturation.amount", 20],
      ["chromavel.adjust.hue.degrees", 15],
    ];
    for (const [param, value] of values) await hooks.dispatch({ type: "SetParam", param, value });

    const frame = () =>
      new Promise<number>((resolve) => {
        requestAnimationFrame(resolve);
      });
    /** Resolves at the first frame the session reports from now on. */
    const nextFrame = async (): Promise<void> => {
      const deadline = performance.now() + 5000;
      for (;;) {
        if (hooks.takeFrameStats().length > 0) return;
        if (performance.now() > deadline) throw new Error("no frame");
        await new Promise((resolve) => setTimeout(resolve, 1));
      }
    };
    // The image decoded and drawn before the drag starts: a capture waits until the
    // session has settled, and its center is the image's, not the pasteboard's.
    const { zoom, origin, canvasSize } = hooks.viewport();
    const settled = await hooks.capture({
      kind: "screen",
      size: [Math.round(canvasSize[0]), Math.round(canvasSize[1])],
      devicePixelRatio: 1,
      origin,
      zoom,
    });
    const center =
      (Math.floor(settled.height / 2) * settled.width + Math.floor(settled.width / 2)) * 4;
    const centerColor = Array.from(settled.rgba.slice(center, center + 3));
    for (let settle = 0; settle < 10; settle += 1) await frame();
    hooks.takeFrameStats();

    const interaction = 7001;
    await hooks.dispatch({ type: "BeginInteraction", interaction });
    const latencies: number[] = [];
    for (let step = 1; step <= 60; step += 1) {
      await frame();
      hooks.takeFrameStats();
      const start = performance.now();
      void hooks.dispatch({
        type: "SetParam",
        param: "chromavel.adjust.exposure.stops",
        value: 0.5 + step / 60,
        interaction,
      });
      await nextFrame();
      latencies.push(performance.now() - start);
    }
    await hooks.dispatch({ type: "CommitInteraction", interaction });
    const undoLabel = JSON.stringify(hooks.stores().History.undoLabel ?? null);
    await hooks.dispatch({ type: "Undo" });
    const props = await hooks.query({ type: "GetNodeProps", id });
    const stack =
      props.type === "NodeProps"
        ? ((props.node as { adjustments?: { id: string; params?: Record<string, number> }[] })
            .adjustments ?? [])
        : [];
    const exposure = stack.find((i) => i.id === "chromavel.adjust.exposure")?.params?.stops;
    return { latencies, undoLabel, exposure, active: stack.length, centerColor };
  });

  const sorted = [...result.latencies].sort((a, b) => a - b);
  const p95 = sorted[Math.floor(0.95 * (sorted.length - 1))] ?? NaN;
  console.log(
    `${testInfo.project.name}: 24 MP, six adjustments, SetParam preview to frame p95 ${p95.toFixed(1)} ms, median ${(sorted[30] ?? NaN).toFixed(1)} ms over ${String(sorted.length)} previews (TR-1: 33 ms)`,
  );
  await testInfo.attach("adjust-latency.json", {
    body: JSON.stringify({ browser: testInfo.project.name, p95, latencies: result.latencies }),
    contentType: "application/json",
  });
  expect(result.latencies).toHaveLength(60);
  // One step: its undo puts the value from before the drag back.
  expect(result.undoLabel).toContain("command.set_adjustment");
  expect(result.exposure).toBe(0.5);
  expect(result.active).toBe(6);
  // The gradient's middle (128, 128, 128) brightened and warmed by the six: neither the white
  // artboard nor a gray pasteboard, and blue below red.
  console.log(`center of the drawn image: ${result.centerColor.join(", ")}`);
  const [red = 0, , blue = 0] = result.centerColor;
  expect(red).toBeLessThan(250);
  expect(blue).toBeLessThan(red);
  // Held only on a GPU; headless Chromium's WebGL2 is software (SwiftShader).
  if (process.env.CHROMAVEL_E2E_GPU === "1") expect(p95).toBeLessThanOrEqual(33);
});
