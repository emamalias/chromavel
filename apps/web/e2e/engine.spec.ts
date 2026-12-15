// SPEC-EDT-010 T-18, which adapts SPEC-ENG-003 T-11 to the shell: the production build's
// status region shows the engine version obtained through `GetEngineInfo` from the
// worker, the About dialog its build, protocol and graphics backend, and the time from
// start to `ready` is recorded (SPEC-ENG-003 TR-7).
import { readFileSync } from "node:fs";

import { expect, test } from "@playwright/test";

/** The workspace version in the root Cargo.toml, which `chromavel-engine` inherits. */
const version = /^version = "([^"]+)"$/m.exec(
  readFileSync(new URL("../../../Cargo.toml", import.meta.url), "utf8"),
)?.[1];

test("t18 the page shows the engine information from GetEngineInfo", async ({ page }, testInfo) => {
  expect(version).toBeDefined();
  await page.goto("/");
  await expect(page.getByRole("heading", { level: 1, name: "Chromavel" })).toBeVisible();
  await expect(page.getByRole("status")).toHaveText(`Engine ${String(version)} ready`);

  await page.getByRole("button", { name: "Help" }).click();
  await page.getByRole("menuitem", { name: "About Chromavel" }).click();
  const about = page.getByRole("dialog", { name: "About Chromavel" });
  await expect(about.locator("dd")).toHaveText([String(version), /^\S+$/, "1", "None"]);

  const readyMs = await page.evaluate(
    () => performance.getEntriesByName("engine:ready", "measure")[0]?.duration ?? null,
  );
  expect(readyMs).not.toBeNull();
  testInfo.annotations.push({ type: "engine ready (ms)", description: String(readyMs) });
  // Printed so the time to `ready` (TR-7) is in the CI log for every browser.
  console.log(`${testInfo.project.name}: engine ready in ${String(readyMs)} ms`);
});

test("t18 test hooks are absent from the production build", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByRole("status")).toHaveText(/^Engine /);
  expect(await page.evaluate(() => window.chromavelTestHooks === undefined)).toBe(true);
});
