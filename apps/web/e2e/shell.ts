// Helpers for the SPEC-EDT-010 browser checks.
import AxeBuilder from "@axe-core/playwright";
import { expect, type Page } from "@playwright/test";

/** Runs axe-core on the page (WCAG 2.2 A and AA) and expects no violations; `skip` names rules not to run. */
export async function expectNoAxeViolations(page: Page, label: string, skip: string[] = []) {
  // Colors are measured once overlays have finished fading in.
  await page.evaluate(() =>
    Promise.all(document.getAnimations().map((animation) => animation.finished)),
  );
  const results = await new AxeBuilder({ page })
    .withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa", "best-practice"])
    // Experimental, and wrong for menu items: it counts a visible shortcut (`kbd`, exposed
    // as the item's description) as part of the label. WCAG 2.5.3 concerns the label alone.
    .disableRules(["label-content-name-mismatch", ...skip])
    .analyze();
  const violations = results.violations.map(
    (violation) =>
      `${violation.id}: ${violation.help} (${violation.nodes.map((node) => node.target.join(" ")).join(", ")})`,
  );
  expect(violations, label).toEqual([]);
}

/** Opens the editor and waits for the engine. */
export async function openEditor(page: Page, search = "") {
  await page.goto(`/edit/check${search}`);
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  await expect(page.getByRole("status")).not.toHaveText(/Starting/);
}

/** Sends `DebugPanic` through the test hooks of the test-hooks build. */
export async function panic(page: Page) {
  await page.waitForFunction(() => window.chromavelTestHooks !== undefined);
  await page.evaluate(() =>
    window.chromavelTestHooks?.query({ type: "DebugPanic" }).catch(() => undefined),
  );
}

/** Removes `OffscreenCanvas` before the page's scripts run, as an old browser lacks it. */
export async function withoutOffscreenCanvas(page: Page) {
  await page.addInitScript(() => {
    // @ts-expect-error -- removing a global the page expects
    delete window.OffscreenCanvas;
  });
}

/**
 * Without graphics in a worker (Firefox on CI's runners; Playwright's Linux WebKit, which
 * has WebGL2 only on the main thread) no renderer can be created (TD-29). The renderer runs
 * in the engine worker, so the probe does too. The fixture's stand-in `navigator.gpu` has
 * no `requestAdapter`.
 */
export async function workerGraphics(page: Page): Promise<boolean> {
  return page.evaluate(async () => {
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
}
