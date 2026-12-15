// SPEC-EDT-010 T-16: with `OffscreenCanvas` removed before the page's scripts run, the
// unsupported-device screen lists it and the engine's worker never starts.
import { expect, test } from "@playwright/test";

test("t16 a browser without OffscreenCanvas gets the unsupported-device screen", async ({
  page,
}) => {
  const workers: string[] = [];
  page.on("worker", (worker) => workers.push(worker.url()));
  await page.addInitScript(() => {
    // @ts-expect-error -- removing a global the page expects, as an old browser lacks it
    delete window.OffscreenCanvas;
  });
  await page.goto("/");
  await expect(
    page.getByRole("heading", { level: 1, name: "This browser can't run Chromavel" }),
  ).toBeVisible();
  const items = page.getByRole("main").getByRole("listitem");
  await expect(items).toHaveText(["Drawing in the background (OffscreenCanvas) is not available."]);
  await expect(page.getByRole("main")).toContainText("Chrome, Edge, Firefox and Safari");
  await expect(page).toHaveTitle("This browser can't run Chromavel – Chromavel");
  expect(workers).toEqual([]);
});
