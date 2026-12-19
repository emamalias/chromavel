// SPEC-EDT-009 in the test-hooks build: a tab killed during a save and closed at any
// moment (T-23), the engine failure dialog's last save time and a damaged stored document
// (T-28), and the times of a stored 500-node design (T-30, Chromium).
import { readFile } from "node:fs/promises";

import {
  allSaved,
  hooksReady,
  projectId,
  records,
  renameDesign,
  storedDocument,
  storedDocumentName,
} from "./designs";
import { expect, type Page, standInGraphics, test } from "./fixtures";
import { newDesign, panic, workerGraphics } from "./shell";

/** Closes `page` and opens `url` in a new page of the same context. */
async function reopen(page: Page, url: string): Promise<Page> {
  const context = page.context();
  await page.close();
  const next = await context.newPage();
  await next.addInitScript(standInGraphics);
  await next.goto(url);
  return next;
}

function heading(page: Page, name: string) {
  return page.getByRole("heading", { level: 1, name });
}

test("t23 a tab killed during a save keeps the version before it", async ({ page }) => {
  const url = await newDesign(page);
  const id = projectId(url);
  await renameDesign(page, "Before");
  await expect.poll(() => storedDocumentName(page, id)).toBe("Before");
  const before = await storedDocument(page, id);

  // The write stops after its partial file is flushed; the tab goes away there.
  await page.evaluate(() => window.chromavelTestHooks?.projects.pauseBeforeMove(true));
  await renameDesign(page, "During");
  await page.evaluate(() => window.chromavelTestHooks?.projects.paused());
  const next = await reopen(page, url);

  await expect(heading(next, "Before")).toBeVisible();
  expect(await storedDocument(next, id)).toEqual(before);
  expect((await records(next)).find((record) => record.id === id)?.name).toBe("Before");
  // The next change saves normally.
  await renameDesign(next, "After");
  await expect.poll(() => storedDocumentName(next, id)).toBe("After");
  await allSaved(next);
});

test("t23 closing at an arbitrary moment loses at most the last change", async ({ page }) => {
  const url = await newDesign(page);
  const id = projectId(url);
  // Six seconds after a change, the save has happened whatever the status shows.
  await renameDesign(page, "Six seconds");
  await page.waitForTimeout(6000);
  let current = await reopen(page, url);
  await expect(heading(current, "Six seconds")).toBeVisible();

  // 200 ms after a change, that change may be lost and nothing else is.
  await renameDesign(current, "Late");
  await current.waitForTimeout(200);
  current = await reopen(current, url);
  await hooksReady(current);
  const name = await storedDocumentName(current, id);
  expect(["Six seconds", "Late"]).toContain(name);
  await expect(heading(current, name ?? "")).toBeVisible();
});

test("t28 after a panic the dialog names the last save, and Reload opens it", async ({ page }) => {
  const url = await newDesign(page);
  const id = projectId(url);
  await renameDesign(page, "Kept");
  await expect.poll(() => storedDocumentName(page, id)).toBe("Kept");
  await allSaved(page);

  await panic(page);
  const dialog = page.getByRole("alertdialog", { name: "The engine stopped" });
  await expect(dialog).toContainText(
    /Your design was last saved at .+\. Reloading opens that version\./,
  );
  await dialog.getByRole("button", { name: "Reload" }).click();
  await expect(heading(page, "Kept")).toBeVisible();
  expect(new URL(page.url()).pathname).toBe(new URL(url).pathname);
});

test("t28 a damaged stored document can't be opened and its data downloads", async ({ page }) => {
  const url = await newDesign(page);
  const id = projectId(url);
  await renameDesign(page, "Damaged");
  await expect.poll(() => storedDocumentName(page, id)).toBe("Damaged");
  await allSaved(page);
  await page.goto("/");
  const garbage = Array.from(Buffer.from("{ this is not a document"));
  await hooksReady(page);
  await page.evaluate(
    ([projectId, bytes]) => window.chromavelTestHooks?.projects.overwrite(projectId, bytes),
    [id, garbage] as const,
  );

  await page.goto(url);
  await expect(heading(page, "This design can't be opened")).toBeVisible();
  await expect(page.getByText("Its stored data is damaged.")).toBeVisible();
  await expect(page.getByText("The stored design has not been changed.")).toBeVisible();
  const download = page.waitForEvent("download");
  await page.getByRole("button", { name: "Download the stored data" }).click();
  const path = await (await download).path();
  expect(Array.from(await readFile(path))).toEqual(garbage);
  // Opening it changed nothing.
  expect(await storedDocument(page, id)).toEqual(garbage);
});

/** 499 rectangles on the first artboard: with it, 500 nodes. */
async function fill(page: Page) {
  await hooksReady(page);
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

/** The stored save count of project `id`. */
async function saveSeq(page: Page, id: string): Promise<number> {
  return (await records(page)).find((record) => record.id === id)?.saveSeq ?? -1;
}

test("t30 a stored 500-node design: first frame, saves, a drag across a save, 200 designs", async ({
  page,
  browserName,
}, testInfo) => {
  test.skip(browserName !== "chromium", "performance is measured in Chromium");
  test.setTimeout(180_000);
  await page.setViewportSize({ width: 1280, height: 800 });
  test.skip(!(await workerGraphics(page)), "no WebGPU or WebGL2 in a worker");
  const url = await newDesign(page);
  const id = projectId(url);
  await fill(page);
  await renameDesign(page, "Five hundred");
  await expect
    .poll(async () => Buffer.from((await storedDocument(page, id)) ?? []).toString("utf8"), {
      timeout: 20_000,
    })
    .toContain("Shape 498");
  await allSaved(page);

  // From navigation to the first complete frame of the loaded design (NFR-14).
  await page.addInitScript(() => {
    const timing = window as unknown as { firstComplete?: number };
    let loaded = false;
    const poll = () => {
      const hooks = window.chromavelTestHooks;
      if (hooks !== undefined) {
        const complete = hooks.takeFrameStats().some((frame) => frame.outcome === "Complete");
        if (loaded && complete) {
          timing.firstComplete = performance.now();
          return;
        }
        loaded = hooks.stores().LayerTree.length >= 500;
      }
      requestAnimationFrame(poll);
    };
    requestAnimationFrame(poll);
  });
  await page.reload();
  const firstFrame = await page
    .waitForFunction(() => (window as unknown as { firstComplete?: number }).firstComplete, null, {
      timeout: 20_000,
    })
    .then((handle) => handle.jsonValue() as Promise<number>);

  // Ten saves triggered by changes: the longest main-thread task and the frame gaps.
  await allSaved(page);
  const saves = await page.evaluate(async (projectId) => {
    const hooks = window.chromavelTestHooks;
    if (hooks === undefined) throw new Error("no test hooks");
    const longTasks: number[] = [];
    const observer = new PerformanceObserver((list) => {
      for (const entry of list.getEntries()) longTasks.push(entry.duration);
    });
    observer.observe({ type: "longtask" });
    const gaps: number[] = [];
    let running = true;
    let last = performance.now();
    const tick = (time: number) => {
      gaps.push(time - last);
      last = time;
      if (running) requestAnimationFrame(tick);
    };
    requestAnimationFrame(tick);
    const seq = async () =>
      (await hooks.projects.list()).find((record) => record.id === projectId)?.saveSeq ?? -1;
    for (let save = 0; save < 10; save++) {
      const before = await seq();
      await hooks.dispatch({ type: "SetDocumentName", name: `Save ${String(save)}` });
      while ((await seq()) <= before) await new Promise((resolve) => setTimeout(resolve, 50));
    }
    running = false;
    observer.disconnect();
    return { longTasks, gaps: gaps.slice(2) };
  }, id);
  const refreshMs = saves.gaps.toSorted((a, b) => a - b)[Math.floor(saves.gaps.length / 2)] ?? 0;
  const missed = saves.gaps.filter((gap) => gap > refreshMs * 1.5).length;
  const longestTask = Math.max(0, ...saves.longTasks);

  // An 8 s pan with the hand tool across a save: input to frame (NFR-02).
  await page.evaluate(() =>
    window.chromavelTestHooks?.dispatch({ type: "SetTool", tool: "chromavel.tool.hand" }),
  );
  const box = await page.getByRole("main", { name: "Canvas" }).boundingBox();
  if (box === null) throw new Error("no canvas host");
  const take = () => page.evaluate(() => window.chromavelTestHooks?.takeFrameStats() ?? []);
  await take();
  const seqBeforeDrag = await saveSeq(page, id);
  await renameDesign(page, "Dragged");
  const [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
  await page.mouse.move(x, y);
  await page.mouse.down();
  const dragStart = Date.now();
  for (let step = 0; Date.now() - dragStart < 8000; step++) {
    const phase = (step % 120) / 120;
    await page.mouse.move(x + Math.sin(phase * Math.PI * 2) * 200, y);
    await page.waitForTimeout(16);
  }
  await page.mouse.up();
  await page.waitForTimeout(250);
  const stats = await take();
  const savedDuringDrag = (await saveSeq(page, id)) > seqBeforeDrag;
  const latencies = stats
    .flatMap((frame) => (frame.latencyMs === undefined ? [] : [frame.latencyMs]))
    .sort((a, b) => a - b);
  const p95 = latencies[Math.min(latencies.length - 1, Math.floor(0.95 * latencies.length))] ?? NaN;

  // The home screen with 200 designs, from navigation to the last card.
  await page.goto("/");
  await hooksReady(page);
  await page.evaluate(async () => {
    const hooks = window.chromavelTestHooks;
    if (hooks === undefined) throw new Error("no test hooks");
    const existing = (await hooks.projects.list()).length;
    for (let index = existing; index < 200; index++) {
      await hooks.projects.create(`Design ${String(index)}`);
    }
  });
  await page.addInitScript(() => {
    const timing = window as unknown as { listed?: number };
    const poll = () => {
      if (document.querySelectorAll("main ul > li").length >= 200) {
        timing.listed = performance.now();
        return;
      }
      requestAnimationFrame(poll);
    };
    requestAnimationFrame(poll);
  });
  await page.reload();
  const listed = await page
    .waitForFunction(() => (window as unknown as { listed?: number }).listed, null, {
      timeout: 20_000,
    })
    .then((handle) => handle.jsonValue() as Promise<number>);

  const report = {
    firstFrameMs: firstFrame,
    longestTaskMs: longestTask,
    longTasks: saves.longTasks.length,
    frames: saves.gaps.length,
    missedFrames: missed,
    refreshMs,
    dragLatencyP95Ms: p95,
    dragTimedFrames: latencies.length,
    savedDuringDrag,
    homeListedMs: listed,
  };
  console.log(
    `500 nodes: first complete frame ${firstFrame.toFixed(0)} ms (2000); during ten saves the longest task ${longestTask.toFixed(0)} ms (50), ${String(missed)} of ${String(saves.gaps.length)} frames missed at ${refreshMs.toFixed(1)} ms; drag across a save p95 ${p95.toFixed(1)} ms + one refresh (50); 200 designs listed in ${listed.toFixed(0)} ms (500)`,
  );
  await testInfo.attach("autosave-performance.json", {
    body: JSON.stringify(report),
    contentType: "application/json",
  });
  expect(firstFrame).toBeLessThanOrEqual(2000);
  expect(saves.longTasks).toEqual([]);
  expect(missed).toBe(0);
  expect(savedDuringDrag).toBe(true);
  expect(latencies.length).toBeGreaterThan(20);
  expect(p95 + refreshMs).toBeLessThanOrEqual(50);
  expect(listed).toBeLessThanOrEqual(500);
});
