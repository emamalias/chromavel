// SPEC-EDT-010 T-19, which adapts SPEC-ENG-003 T-12 to the shell: in the test-hooks build,
// `DebugPanic` makes the client status `failed` and opens the recovery alert dialog with
// the panic message under Details; Escape does not close it; the next request rejects
// with `bridge.session_poisoned`.
import { expect, type Page, test } from "./fixtures";
import { newDesign } from "./shell";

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

test("t19 a deliberate panic opens the recovery dialog over an open menu", async ({ page }) => {
  await newDesign(page);
  await expect(page.getByRole("status")).toHaveText(/^Engine .* ready$/);
  await page.waitForFunction(() => window.chromavelTestHooks !== undefined);

  // An open menu closes for the recovery dialog.
  await page.getByRole("button", { name: "View" }).click();
  await expect(page.getByRole("menu")).toBeVisible();

  expect(await outcome(page, "DebugPanic")).toMatch(/^engine\.panic: .*DebugPanic requested/s);

  const dialog = page.getByRole("alertdialog", { name: "The engine stopped" });
  await expect(dialog).toBeVisible();
  await expect(page.getByRole("menu")).toHaveCount(0);
  await expect(dialog).toContainText("The engine hit an internal error.");
  await expect(dialog.getByRole("button", { name: "Reload" })).toBeFocused();
  await expect(page.getByRole("status")).toHaveText("The engine stopped.");

  await page.keyboard.press("Escape");
  await expect(dialog).toBeVisible();

  await dialog.getByText("Details", { exact: true }).click();
  await expect(page.getByTestId("engine-failure-detail")).toContainText("engine.panic");
  await expect(page.getByTestId("engine-failure-detail")).toContainText("DebugPanic requested");

  expect(await outcome(page, "GetEngineInfo")).toBe("bridge.session_poisoned");

  await dialog.getByRole("button", { name: "Reload" }).click();
  await expect(page.getByRole("status")).toHaveText(/^Engine .* ready$/);
  await expect(dialog).toBeHidden();
});
