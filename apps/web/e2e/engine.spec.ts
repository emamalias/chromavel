// T-11 (SPEC-ENG-003): the production build shows the engine version obtained through
// `GetEngineInfo` from the worker, and records the time from start to `ready` (TR-7).
import { readFileSync } from "node:fs";

import { expect, test } from "@playwright/test";

/** The workspace version in the root Cargo.toml, which `chromavel-engine` inherits. */
const version = /^version = "([^"]+)"$/m.exec(
  readFileSync(new URL("../../../Cargo.toml", import.meta.url), "utf8"),
)?.[1];

test("t11 the page shows the engine information from GetEngineInfo", async ({ page }, testInfo) => {
  expect(version).toBeDefined();
  await page.goto("/");
  await expect(page.getByRole("heading", { level: 1, name: "Chromavel" })).toBeVisible();
  await expect(page.getByRole("status")).toHaveText(
    new RegExp(
      `^Engine ${String(version).replaceAll(".", "\\.")} \\(build .+\\), protocol 1, graphics backend: none$`,
    ),
  );

  const readyMs = await page.evaluate(
    () => performance.getEntriesByName("engine:ready", "measure")[0]?.duration ?? null,
  );
  expect(readyMs).not.toBeNull();
  testInfo.annotations.push({ type: "engine ready (ms)", description: String(readyMs) });
  // Printed so the time to `ready` (TR-7) is in the CI log for every browser.
  console.log(`${testInfo.project.name}: engine ready in ${String(readyMs)} ms`);
});

test("t11 test hooks are absent from the production build", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByRole("status")).toHaveText(/^Engine /);
  expect(await page.evaluate(() => window.chromavelTestHooks === undefined)).toBe(true);
});
