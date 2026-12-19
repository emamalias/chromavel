// SPEC-EDT-009 in the test-hooks build: two tabs on one project (T-25, the lock's part:
// "open in another tab", "Open here" with the holder's last change, the lost-lock dialog
// and no write afterwards), and a failed save (T-24 in part: the banner with the quota
// message, "Changes not saved", "Download a copy", and the banner gone after a save).
import { expect, type Page, standInGraphics, test } from "./fixtures";
import { newDesign } from "./shell";

async function rename(page: Page, name: string) {
  await page.waitForFunction(() => window.chromavelTestHooks !== undefined);
  await page.evaluate(
    (value) => window.chromavelTestHooks?.dispatch({ type: "SetDocumentName", name: value }),
    name,
  );
}

async function storedName(page: Page, id: string): Promise<string | undefined> {
  return page.evaluate(
    async (projectId) =>
      (await window.chromavelTestHooks?.projects.list())?.find((record) => record.id === projectId)
        ?.name,
    id,
  );
}

test("t25 a second tab opens the design here; the first stops saving", async ({ page }) => {
  const url = await newDesign(page);
  const id = new URL(url).pathname.split("/").at(-1) ?? "";
  await rename(page, "Saved by A");
  await expect(page.getByTestId("save-status")).toHaveText("All changes saved");
  // A change A has not saved yet when B asks for the design.
  await rename(page, "Last of A");

  const second = await page.context().newPage();
  await second.addInitScript(standInGraphics);
  await second.goto(url);
  await expect(
    second.getByRole("heading", { level: 1, name: "This design is open in another tab" }),
  ).toBeVisible();
  await second.getByRole("button", { name: "Open here" }).click();
  await expect(second.getByRole("heading", { level: 1, name: "Last of A" })).toBeVisible();
  await expect(second.getByTestId("save-status")).toHaveText("All changes saved");

  const dialog = page.getByRole("alertdialog", { name: "This design was opened in another tab" });
  await expect(dialog).toBeVisible();
  await expect(page.getByTestId("save-status")).toHaveText("Changes not saved");

  // A change forced into A behind the dialog writes nothing.
  await rename(page, "Forced into A");
  await page.waitForTimeout(1500);
  expect(await storedName(second, id)).toBe("Last of A");

  // A's copy still works (FR-43).
  const download = page.waitForEvent("download");
  await dialog.getByRole("button", { name: "Download a copy" }).click();
  expect((await download).suggestedFilename()).toBe("Forced into A.chromavel");
  await dialog.getByRole("button", { name: "Back to your designs" }).click();
  await expect(page).toHaveURL(/\/$/);
  await second.close();
});

test("t24 a failed save shows the banner until a save completes", async ({ page }) => {
  const url = await newDesign(page);
  const id = new URL(url).pathname.split("/").at(-1) ?? "";
  await page.evaluate(() => window.chromavelTestHooks?.projects.failWrites("quota"));
  await rename(page, "Not stored");
  const banner = page.getByRole("alert").filter({ hasText: "can't be saved" });
  await expect(banner).toContainText("The browser's storage for this site is full.");
  await expect(page.getByTestId("save-status")).toHaveText("Changes not saved");
  expect(await storedName(page, id)).toBe("Untitled design");

  const download = page.waitForEvent("download");
  await banner.getByRole("button", { name: "Download a copy" }).click();
  expect((await download).suggestedFilename()).toBe("Not stored.chromavel");

  await page.evaluate(() => window.chromavelTestHooks?.projects.failWrites(null));
  await banner.getByRole("button", { name: "Try again" }).click();
  await expect(page.getByTestId("save-status")).toHaveText("All changes saved");
  await expect(banner).toHaveCount(0);
  expect(await storedName(page, id)).toBe("Not stored");
});
