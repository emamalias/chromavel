// SPEC-EDT-006 T-22 (Chromium), against the test-hooks build, on a document of 100 shapes.
// With the panel open, a 2-second pointer drag of a node: the X and Y fields change during
// the drag and end on the values `GetNodeProps` gives; the panel changes in at most 12
// frames a second (TR-2's renders, observed as the frames in which the panel's DOM
// changed), the mean frame time stays at or under 17.5 ms and no main-thread task exceeds
// 50 ms. Then the time from a canvas click to the panel showing the clicked node, over 30
// clicks (TR-1: at most 50 ms at the 95th percentile).
import { expect, type Page, test } from "./fixtures";
import { newDesign } from "./shell";

type Point = [number, number];

interface Scene {
  ids: string[];
  /** Each node's center on the canvas, in canvas CSS px. */
  centers: Point[];
  /** Each node's X and Y in the artboard, as the panel shows them. */
  positions: Point[];
}

/** 100 rectangles in a 10 × 10 grid in the artboard; nothing selected. */
async function openScene(page: Page): Promise<Scene> {
  await page.setViewportSize({ width: 1280, height: 800 });
  await newDesign(page);
  await page.waitForFunction(() => {
    const viewport = window.chromavelTestHooks?.viewport();
    return viewport !== undefined && viewport.canvasSize[0] > 0 && viewport.zoom !== 1;
  });
  return page.evaluate(async () => {
    const hooks = window.chromavelTestHooks;
    if (hooks === undefined) throw new Error("no test hooks");
    const artboard = hooks.stores().LayerTree.find((row) => row.kind === "artboard");
    if (artboard === undefined) throw new Error("no artboard");
    await hooks.dispatch({ type: "Select", ids: [artboard.id], mode: "Replace" });
    const frame = hooks.stores().Selection.bounds;
    if (frame === null) throw new Error("no artboard bounds");
    const cell = Math.floor(Math.min(frame.width, frame.height) / 10);
    const size = Math.floor(cell * 0.6);
    const ids: string[] = [];
    const positions: [number, number][] = [];
    for (let n = 0; n < 100; n += 1) {
      const x = (n % 10) * cell + 4;
      const y = Math.floor(n / 10) * cell + 4;
      const outcome = await hooks.dispatch({
        type: "InsertNode",
        node: {
          name: `N${String(n)}`,
          kind: "shape",
          geometry: { type: "rectangle", corner_radii: [0, 0, 0, 0] },
          size: [size, size],
          transform: [1, 0, 0, 1, x, y],
          fill: { type: "solid", color: [0.2, 0.4, 0.8, 1] },
        },
        parent: { node: artboard.id },
      });
      ids.push(outcome.created[0] ?? "");
      positions.push([x, y]);
    }
    await hooks.dispatch({ type: "Select", ids: [], mode: "Replace" });
    const { zoom, origin } = hooks.viewport();
    const centers = positions.map(([x, y]): [number, number] => [
      (frame.x + x + size / 2 - origin[0]) * zoom,
      (frame.y + y + size / 2 - origin[1]) * zoom,
    ]);
    return { ids, centers, positions };
  });
}

const panel = (page: Page) => page.getByRole("complementary", { name: "Properties" });

/** The number a field shows. */
function shown(text: string): number {
  return Number(text.replace(/[^\d.-]/g, ""));
}

async function canvasOffset(page: Page): Promise<Point> {
  const box = await page.getByRole("application", { name: "Canvas" }).boundingBox();
  if (box === null) throw new Error("no canvas");
  return [box.x, box.y];
}

test("t22 the panel follows a 2-second drag at a throttled rate; frame times hold", async ({
  page,
  browserName,
}) => {
  test.skip(browserName !== "chromium", "TR-2 is measured in Chromium");
  const scene = await openScene(page);
  const [ox, oy] = await canvasOffset(page);
  const [cx, cy] = scene.centers[0] ?? [0, 0];
  const start: Point = [ox + cx, oy + cy];
  // Select the node first, so that the drag changes values only.
  await page.mouse.click(start[0], start[1]);
  const x = panel(page).getByRole("spinbutton", { name: "X position", exact: true });
  const y = panel(page).getByRole("spinbutton", { name: "Y position", exact: true });
  await expect(x).toHaveValue(/\d/);
  expect(shown(await x.inputValue())).toBe(scene.positions[0]?.[0]);

  await page.evaluate(() => {
    const region = document.querySelector('[role="complementary"][aria-label="Properties"]');
    if (region === null) throw new Error("no panel");
    const probe = {
      frames: [] as number[],
      changedFrames: 0,
      xValues: new Set<string>(),
      longTasks: [] as number[],
      running: true,
      started: performance.now(),
    };
    let changed = false;
    new MutationObserver(() => {
      changed = true;
    }).observe(region, { subtree: true, childList: true, characterData: true, attributes: true });
    new PerformanceObserver((list) => {
      for (const entry of list.getEntries()) probe.longTasks.push(entry.duration);
    }).observe({ type: "longtask" });
    const field = () =>
      region.querySelector<HTMLInputElement>('[role="spinbutton"][aria-label="X position"]') ??
      [...region.querySelectorAll<HTMLInputElement>('[role="spinbutton"]')][0];
    let last = performance.now();
    const step = () => {
      if (!probe.running) return;
      const now = performance.now();
      probe.frames.push(now - last);
      last = now;
      if (changed) probe.changedFrames += 1;
      changed = false;
      const value = field()?.value;
      if (value !== undefined) probe.xValues.add(value);
      requestAnimationFrame(step);
    };
    requestAnimationFrame(step);
    (window as unknown as { probe: typeof probe }).probe = probe;
  });

  // A 2-second drag: 120 moves, one every 16 ms or so, 240 px to the right and 120 down.
  await page.mouse.move(start[0], start[1]);
  await page.mouse.down();
  const began = Date.now();
  for (let move = 1; move <= 120; move += 1) {
    await page.mouse.move(start[0] + move * 2, start[1] + move);
    const due = began + move * 16.7;
    const wait = due - Date.now();
    if (wait > 0) await page.waitForTimeout(wait);
  }
  await page.mouse.up();

  const probe = await page.evaluate(() => {
    const result = (
      window as unknown as {
        probe: {
          frames: number[];
          changedFrames: number;
          xValues: Set<string>;
          longTasks: number[];
          running: boolean;
          started: number;
        };
      }
    ).probe;
    result.running = false;
    return {
      frames: result.frames.slice(1),
      changedFrames: result.changedFrames,
      xValues: result.xValues.size,
      longTasks: result.longTasks,
      seconds: (performance.now() - result.started) / 1000,
    };
  });

  // The fields end on the node's values.
  const id = scene.ids[0] ?? "";
  const transform = await page.evaluate(async (node) => {
    const result = await window.chromavelTestHooks?.query({ type: "GetNodeProps", id: node });
    if (result?.type !== "NodeProps") throw new Error("no node");
    return (result.node as { transform?: number[] }).transform ?? [1, 0, 0, 1, 0, 0];
  }, id);
  await expect.poll(async () => shown(await x.inputValue())).toBeCloseTo(transform[4] ?? 0, 2);
  await expect.poll(async () => shown(await y.inputValue())).toBeCloseTo(transform[5] ?? 0, 2);
  expect(transform[4]).toBeGreaterThan(scene.positions[0]?.[0] ?? 0);

  const mean = probe.frames.reduce((sum, frame) => sum + frame, 0) / probe.frames.length;
  const longest = Math.max(0, ...probe.longTasks);
  const changesPerSecond = probe.changedFrames / probe.seconds;
  console.log(
    `T-22 drag: ${String(probe.frames.length)} frames, mean ${mean.toFixed(2)} ms, ` +
      `longest task ${longest.toFixed(0)} ms, panel changed in ${String(probe.changedFrames)} ` +
      `frames over ${probe.seconds.toFixed(2)} s (${changesPerSecond.toFixed(1)}/s), ` +
      `${String(probe.xValues)} X values shown`,
  );
  // The X field changed during the drag, not only at its end.
  expect(probe.xValues).toBeGreaterThanOrEqual(4);
  expect(changesPerSecond).toBeLessThanOrEqual(12);
  expect(mean).toBeLessThanOrEqual(17.5);
  expect(longest).toBeLessThanOrEqual(50);
});

test("t22 a canvas click reaches the panel within 50 ms at the 95th percentile", async ({
  page,
  browserName,
}) => {
  test.skip(browserName !== "chromium", "TR-1 is measured in Chromium");
  const scene = await openScene(page);
  const [ox, oy] = await canvasOffset(page);
  const times: number[] = [];
  for (let click = 0; click < 30; click += 1) {
    // Nodes in different rows and columns, so that each click changes both fields.
    const index = (click * 11) % 100;
    const [cx, cy] = scene.centers[index] ?? [0, 0];
    const [px, py] = scene.positions[index] ?? [0, 0];
    await page.evaluate(
      ({ expected }) => {
        const timing = window as unknown as { pressAt?: number; shownAt?: Promise<number> };
        delete timing.pressAt;
        document.addEventListener(
          "pointerdown",
          () => {
            timing.pressAt = performance.now();
          },
          { once: true, capture: true },
        );
        const started = performance.now();
        const shownValue = (name: string) => {
          const field = document.querySelector<HTMLInputElement>(
            `[role="complementary"][aria-label="Properties"] [role="spinbutton"][aria-label="${name}"]`,
          );
          return field === null ? NaN : Number(field.value.replace(/[^\d.-]/g, ""));
        };
        timing.shownAt = new Promise((resolve) => {
          const check = () => {
            if (
              timing.pressAt !== undefined &&
              shownValue("X position") === expected[0] &&
              shownValue("Y position") === expected[1]
            ) {
              resolve(performance.now());
              return;
            }
            if (performance.now() - started > 2000) {
              resolve(Infinity);
              return;
            }
            requestAnimationFrame(check);
          };
          requestAnimationFrame(check);
        });
      },
      { expected: [px, py] },
    );
    await page.mouse.click(ox + cx, oy + cy);
    const elapsed = await page.evaluate(async () => {
      const timing = window as unknown as { pressAt?: number; shownAt?: Promise<number> };
      const shownAt = await timing.shownAt;
      return (shownAt ?? Infinity) - (timing.pressAt ?? 0);
    });
    times.push(elapsed);
  }
  const sorted = [...times].sort((a, b) => a - b);
  const p95 = sorted[Math.ceil(sorted.length * 0.95) - 1] ?? Infinity;
  const median = sorted[Math.floor(sorted.length / 2)] ?? Infinity;
  console.log(
    `T-22 click to panel over 30 clicks: median ${median.toFixed(1)} ms, p95 ${p95.toFixed(1)} ms`,
  );
  expect(Number.isFinite(p95)).toBe(true);
  expect(p95).toBeLessThanOrEqual(50);
});
