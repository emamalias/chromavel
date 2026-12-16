// SPEC-ENG-003 T-4 and T-9 in browsers, through `EngineClient` and the engine worker of the
// test-hooks build: incremental layer-tree patches on a 1,000-node document (TR-2), the
// round trip of a trivial command (TR-1) and a full 5,000-row `LayerTree` snapshot produced
// and applied (TR-3). The measures are printed for every browser, so that they are in the CI
// log; the budgets hold on the reference laptop (performance-guidelines.md).
import type { NodeId, ViewModelPatch } from "@chromavel/engine-client";

import { expect, type Page, test } from "./fixtures";

type LayerTreePatch = Extract<ViewModelPatch, { model: "LayerTree" }>;

async function open(page: Page): Promise<NodeId> {
  await page.goto("/");
  await expect(page.getByRole("status")).toHaveText(/^Engine .* ready$/);
  await page.waitForFunction(() => window.chromavelTestHooks !== undefined);
  return page.evaluate(async () => {
    const hooks = window.chromavelTestHooks;
    if (hooks === undefined) throw new Error("no test hooks");
    const outcome = await hooks.dispatch({
      type: "NewDocument",
      name: "Performance",
      pageName: "Page 1",
      artboardName: "Artboard",
      artboardSize: [2000, 2000],
    });
    return outcome.created[0] ?? "";
  });
}

/** Fills the artboard with `count` ellipses: one insert, then duplicates of the selection. */
async function fill(page: Page, artboard: NodeId, count: number): Promise<void> {
  await page.evaluate(
    async ({ artboard, count }) => {
      const hooks = window.chromavelTestHooks;
      if (hooks === undefined) throw new Error("no test hooks");
      await hooks.dispatch({
        type: "InsertNode",
        node: { name: "Ellipse", kind: "shape", geometry: { type: "ellipse" }, size: [10, 10] },
        parent: { node: artboard },
      });
      for (;;) {
        const shapes = hooks.stores().LayerTree.filter((row) => row.kind === "shape");
        if (shapes.length >= count) break;
        const ids = shapes.slice(0, count - shapes.length).map((row) => row.id);
        await hooks.dispatch({ type: "Duplicate", ids });
      }
      hooks.takePatches();
    },
    { artboard, count },
  );
  expect(await page.evaluate(() => window.chromavelTestHooks?.stores().LayerTree.length)).toBe(
    count + 1,
  );
}

type Command = Parameters<NonNullable<Window["chromavelTestHooks"]>["dispatch"]>[0];

/** Runs a command and returns the `LayerTree` patch it caused; both cross as JSON text. */
async function layerPatch(page: Page, command: Command): Promise<LayerTreePatch> {
  const text = await page.evaluate(async (command) => {
    const hooks = window.chromavelTestHooks;
    if (hooks === undefined) throw new Error("no test hooks");
    hooks.takePatches();
    await hooks.dispatch(JSON.parse(command) as Parameters<typeof hooks.dispatch>[0]);
    return JSON.stringify(hooks.takePatches());
  }, JSON.stringify(command));
  const patches = JSON.parse(text) as ViewModelPatch[];
  const layers = patches.filter((patch): patch is LayerTreePatch => patch.model === "LayerTree");
  expect(layers).toHaveLength(1);
  const [layer] = layers;
  if (layer === undefined) throw new Error("no LayerTree patch");
  return layer;
}

test("t4 patches of a 1,000-node layer tree carry only what changed", async ({ page }) => {
  const artboard = await open(page);
  await fill(page, artboard, 999);
  const rows = JSON.parse(
    await page.evaluate(() => JSON.stringify(window.chromavelTestHooks?.stores().LayerTree ?? [])),
  ) as { id: NodeId }[];
  const middle = rows[500]?.id ?? "";
  const front = rows[1]?.id ?? "";

  const renamed = await layerPatch(page, {
    type: "SetProps",
    ids: [middle],
    patch: { name: "Renamed" },
  });
  expect(renamed.upsert?.map((row) => row.name)).toEqual(["Renamed"]);
  expect(renamed.order).toBeUndefined();
  expect(renamed.remove).toBeUndefined();
  const size = JSON.stringify(renamed).length;
  expect(size).toBeLessThan(1024);
  console.log(`rename patch: ${String(size)} bytes`);

  const moved = await layerPatch(page, {
    type: "Reorder",
    ids: [front],
    to: { type: "Backward" },
  });
  expect(moved.upsert).toHaveLength(2);
  expect(moved.order?.[2]).toBe(front);

  const removed = await layerPatch(page, { type: "DeleteNodes", ids: [front] });
  expect(removed.remove).toEqual([front]);
  expect(removed.order).toHaveLength(999);
});

test("t9 round trip of a trivial command and a 5,000-row snapshot", async ({ page }, testInfo) => {
  const artboard = await open(page);
  // Browsers coarsen `performance.now()` (to 1 ms in Firefox), so 200 round trips are timed
  // together, after 20 to warm up, and the mean is reported.
  const roundTripMs = await page.evaluate(async () => {
    const hooks = window.chromavelTestHooks;
    if (hooks === undefined) throw new Error("no test hooks");
    const trivial = { type: "Select" as const, ids: [], mode: "Replace" as const };
    for (let i = 0; i < 20; i += 1) await hooks.dispatch(trivial);
    const start = performance.now();
    for (let i = 0; i < 200; i += 1) await hooks.dispatch(trivial);
    return (performance.now() - start) / 200;
  });

  await fill(page, artboard, 4999);
  const snapshot = await page.evaluate(async () => {
    const hooks = window.chromavelTestHooks;
    if (hooks === undefined) throw new Error("no test hooks");
    await hooks.timeLayerSnapshot();
    return hooks.timeLayerSnapshot();
  });
  expect(snapshot.rows).toBe(5000);

  const project = testInfo.project.name;
  console.log(
    `${project}: trivial command round trip ${roundTripMs.toFixed(3)} ms on average (TR-1: 2 ms)`,
  );
  console.log(
    `${project}: 5,000-row snapshot produced in ${snapshot.produceMs.toFixed(1)} ms, ` +
      `applied in ${snapshot.applyMs.toFixed(1)} ms (TR-3: 50 ms)`,
  );
  testInfo.annotations.push(
    { type: "round trip mean (ms)", description: String(roundTripMs) },
    {
      type: "snapshot produce + apply (ms)",
      description: String(snapshot.produceMs + snapshot.applyMs),
    },
  );
  expect(roundTripMs).toBeLessThan(2);
  expect(snapshot.produceMs + snapshot.applyMs).toBeLessThan(50);
});
