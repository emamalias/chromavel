// T-12 (SPEC-ENG-003): in the test-hooks build, `DebugPanic` makes the client status
// `failed`, the UI shows the panic message, and the next request rejects with
// `bridge.session_poisoned`.
import { expect, type Page, test } from "@playwright/test";

/**
 * Sends a query through the test hooks; returns "resolved", or the message of the
 * `EngineRequestError` it rejects with, which starts with the error code.
 */
async function outcome(page: Page, type: "DebugPanic" | "GetEngineInfo"): Promise<string> {
  return page.evaluate(async (queryType) => {
    const hooks = window.chromavelTestHooks;
    if (hooks === undefined) return "no test hooks";
    try {
      await hooks.query({ type: queryType });
      return "resolved";
    } catch (reason) {
      return reason instanceof Error ? reason.message : String(reason);
    }
  }, type);
}

test("t12 a deliberate panic fails the client and is shown with its message", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByRole("status")).toHaveText(/^Engine /);
  await page.waitForFunction(() => window.chromavelTestHooks !== undefined);

  expect(await outcome(page, "DebugPanic")).toMatch(/^engine\.panic: .*DebugPanic requested/s);

  const alert = page.getByRole("alert");
  await expect(alert.getByRole("heading", { name: "The engine stopped" })).toBeVisible();
  await expect(alert).toContainText("The engine hit an internal error.");
  await alert.getByText("Details").click();
  await expect(page.getByTestId("engine-failure-detail")).toContainText("DebugPanic requested");

  expect(await outcome(page, "GetEngineInfo")).toBe("bridge.session_poisoned");
});
