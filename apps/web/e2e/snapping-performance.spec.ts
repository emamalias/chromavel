// SPEC-EDT-011 T-29 (Chromium), against the test-hooks build, on 1,000 visible rectangles:
// the engine's time per pointer event of a move with Snapping on against the same move with
// it off (TR-1's WebAssembly figure, reported: the limit of the phase file is 1 ms), the
// longest main-thread task during a pointer drag with Snapping on (at most 50 ms), and the
// palette's opening time (TR-11: within 100 ms). The engine's time is measured as the
// worker's: the moves are sent as the canvas host sends them, and a query that answers after
// them ends the measurement.
import { expect, type Page, test } from "./fixtures";
import { newDesign } from "./shell";

/** Moves per measured drag. */
const MOVES = 120;

async function open(page: Page): Promise<void> {
  await page.setViewportSize({ width: 1280, height: 800 });
  await newDesign(page);
  await page.waitForFunction(() => {
    const viewport = window.chromavelTestHooks?.viewport();
    return viewport !== undefined && viewport.canvasSize[0] > 0 && viewport.zoom !== 1;
  });
}

/** 1,000 rectangles of 30 × 30 in a 40 × 25 grid over the artboard; returns the first one's
 * center in canvas CSS px. */
async function thousand(page: Page): Promise<[number, number]> {
  return page.evaluate(async () => {
    const hooks = window.chromavelTestHooks;
    if (hooks === undefined) throw new Error("no test hooks");
    const artboard = hooks.stores().LayerTree.find((row) => row.kind === "artboard");
    if (artboard === undefined) throw new Error("no artboard");
    for (let n = 0; n < 1000; n++) {
      await hooks.dispatch({
        type: "InsertNode",
        node: {
          name: "Cell",
          kind: "shape",
          geometry: { type: "rectangle", corner_radii: [0, 0, 0, 0] },
          size: [30, 30],
          transform: [1, 0, 0, 1, 10 + (n % 40) * 47.5, 10 + Math.floor(n / 40) * 42.5],
          fill: { type: "solid", color: [0.2, 0.4, 0.8, 1] },
        } as never,
        parent: { node: artboard.id },
      });
    }
    await hooks.dispatch({ type: "Select", ids: [], mode: "Replace" });
    const { origin, zoom } = hooks.viewport();
    return [(25 - origin[0]) * zoom, (25 - origin[1]) * zoom];
  });
}

/** The engine's mean time per pointer event of a move of the first rectangle by `MOVES`
 * moves, from the press to the answer of a query sent after the release; undone after. */
async function dragTime(page: Page, at: [number, number]): Promise<number> {
  return page.evaluate(
    async ({ start, moves }) => {
      const hooks = window.chromavelTestHooks;
      if (hooks === undefined) throw new Error("no test hooks");
      const base = performance.timeOrigin + performance.now();
      const fields = (x: number, y: number, buttons: number) => ({
        pointerId: 1,
        position: [x, y] as [number, number],
        buttons,
        modifiers: { shift: false, alt: false, mod: false },
        pointerType: "Mouse" as const,
      });
      const began = performance.now();
      hooks.input(
        { type: "PointerDown", ...fields(start[0], start[1], 1), button: "Primary", pressure: 0.5 },
        base,
      );
      for (let step = 1; step <= moves; step++) {
        // Across the grid, by 1.7 CSS px a move, so the snapped targets change.
        const x = start[0] + step * 1.7;
        const y = start[1] + step * 1.1;
        hooks.input({ type: "PointerMove", ...fields(x, y, 1), pressure: 0.5 }, base + step * 8);
      }
      const end = [start[0] + moves * 1.7, start[1] + moves * 1.1];
      hooks.input(
        { type: "PointerUp", ...fields(end[0] ?? 0, end[1] ?? 0, 0), button: "Primary" },
        base + (moves + 1) * 8,
      );
      await hooks.query({ type: "GetMemoryStats" });
      const elapsed = performance.now() - began;
      await hooks.dispatch({ type: "Undo" });
      await hooks.dispatch({ type: "Select", ids: [], mode: "Replace" });
      return elapsed / (moves + 2);
    },
    { start: at, moves: MOVES },
  );
}

async function setSnapping(page: Page, on: boolean): Promise<void> {
  await page.evaluate(
    (value) =>
      window.chromavelTestHooks?.dispatch({
        type: "SetViewOptions",
        options: { snapping: value },
      }),
    on,
  );
}

const median = (values: number[]) =>
  [...values].sort((a, b) => a - b)[Math.floor(values.length / 2)] ?? NaN;

test("t29 snapping's time per pointer event among 1,000 shapes, long tasks and the palette", async ({
  page,
  browserName,
}, testInfo) => {
  test.skip(browserName !== "chromium", "measured in Chromium (T-29)");
  test.setTimeout(180_000);
  await open(page);
  const at = await thousand(page);

  // Warm up both paths, then alternate, five drags each.
  await setSnapping(page, true);
  await dragTime(page, at);
  await setSnapping(page, false);
  await dragTime(page, at);
  const on: number[] = [];
  const off: number[] = [];
  for (let run = 0; run < 5; run++) {
    await setSnapping(page, true);
    on.push(await dragTime(page, at));
    await setSnapping(page, false);
    off.push(await dragTime(page, at));
  }
  const added = median(on) - median(off);

  // A real pointer drag with Snapping on: no main-thread task over 50 ms.
  await setSnapping(page, true);
  await page.evaluate(() => {
    const tasks: number[] = [];
    (window as { longTasks?: number[] }).longTasks = tasks;
    new PerformanceObserver((list) => {
      for (const entry of list.getEntries()) tasks.push(entry.duration);
    }).observe({ type: "longtask" });
  });
  const box = await page.getByRole("application", { name: "Canvas" }).boundingBox();
  if (box === null) throw new Error("no canvas");
  await page.mouse.move(box.x + at[0], box.y + at[1]);
  await page.mouse.down();
  for (let step = 1; step <= 60; step++) {
    await page.mouse.move(box.x + at[0] + step * 3, box.y + at[1] + step * 2);
  }
  await page.mouse.up();
  await page.evaluate(() => window.chromavelTestHooks?.query({ type: "GetMemoryStats" }));
  const longest = await page.evaluate(() =>
    Math.max(0, ...((window as { longTasks?: number[] }).longTasks ?? [])),
  );

  // The palette's opening: from the key to the search field focused, painted.
  const canvas = page.getByRole("application", { name: "Canvas" });
  const openings: number[] = [];
  for (let run = 0; run < 10; run++) {
    await canvas.focus();
    await page.evaluate(() => {
      const timing = window as { pressedAt?: number; openedAt?: Promise<number> };
      timing.openedAt = new Promise((resolve) => {
        window.addEventListener(
          "keydown",
          () => {
            timing.pressedAt = performance.now();
            const seen = () => {
              if (document.activeElement?.getAttribute("type") === "search") {
                requestAnimationFrame(() => {
                  resolve(performance.now());
                });
              } else {
                requestAnimationFrame(seen);
              }
            };
            seen();
          },
          { capture: true, once: true },
        );
      });
    });
    await page.keyboard.press("Control+K");
    openings.push(
      await page.evaluate(async () => {
        const timing = window as { pressedAt?: number; openedAt?: Promise<number> };
        return (await (timing.openedAt ?? Promise.resolve(NaN))) - (timing.pressedAt ?? NaN);
      }),
    );
    await page.keyboard.press("Control+K");
    await expect(page.getByRole("dialog", { name: "Command palette" })).toHaveCount(0);
  }
  const opening = median(openings);

  const result = {
    perEventOn: median(on),
    perEventOff: median(off),
    added,
    longest,
    opening,
  };
  console.log(
    `${testInfo.project.name}: 1,000 shapes, engine time per pointer event median: snapping on ${result.perEventOn.toFixed(3)} ms, off ${result.perEventOff.toFixed(3)} ms, added ${added.toFixed(3)} ms (phase limit 1 ms, reported); longest main-thread task ${longest.toFixed(0)} ms (50 ms); palette opening median ${opening.toFixed(1)} ms (TR-11: 100 ms)`,
  );
  await testInfo.attach("snapping-timing.json", {
    body: JSON.stringify({ browser: testInfo.project.name, ...result }),
    contentType: "application/json",
  });
  expect(longest).toBeLessThanOrEqual(50);
  expect(opening).toBeLessThanOrEqual(100);
});
