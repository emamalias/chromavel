// SPEC-EDT-009 in the test-hooks build: two tabs on one project (T-25: "open in another
// tab", "Open here" with the holder's last change, the lost-lock dialog and no write
// afterwards; the same without `navigator.locks`; the home screen's refusals while another
// tab has the design open), a failed save (T-24: the banner with the quota or I/O message,
// "Changes not saved", "Download a copy" whose file the CLI accepts, and the banner gone
// after a save), the nearly-full warning (T-24), and axe on these screens (T-29).
import { cli, documentOfFile } from "./designs";
import { expect, type Page, standInGraphics, test } from "./fixtures";
import { expectNoAxeViolations, newDesign } from "./shell";

const firefoxCrashes = "axe-core crashes Firefox's content process (TD-28)";

/** Removes `navigator.locks` before the page's scripts run (FR-40). */
function withoutLocks() {
  Object.defineProperty(Navigator.prototype, "locks", { value: undefined, configurable: true });
  delete (Navigator.prototype as { locks?: unknown }).locks;
}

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

test("t25 a second tab opens the design here; the first stops saving", async ({
  page,
  browserName,
}) => {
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
  if (browserName !== "firefox") await expectNoAxeViolations(second, "the open-elsewhere screen");
  await second.getByRole("button", { name: "Open here" }).click();
  await expect(second.getByRole("heading", { level: 1, name: "Last of A" })).toBeVisible();
  await expect(second.getByTestId("save-status")).toHaveText("All changes saved");

  const dialog = page.getByRole("alertdialog", { name: "This design was opened in another tab" });
  await expect(dialog).toBeVisible();
  await expect(page.getByTestId("save-status")).toHaveText("Changes not saved");
  if (browserName !== "firefox") await expectNoAxeViolations(page, "the lost-lock dialog");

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

for (const [kind, message] of [
  ["quota", "The browser's storage for this site is full."],
  ["io", "The browser could not store the design."],
] as const) {
  test(`t24 a failed save (${kind}) shows the banner until a save completes`, async ({
    page,
    browserName,
  }) => {
    const url = await newDesign(page);
    const id = new URL(url).pathname.split("/").at(-1) ?? "";
    await page.evaluate((fault) => window.chromavelTestHooks?.projects.failWrites(fault), kind);
    await rename(page, "Not stored");
    const banner = page.getByRole("alert").filter({ hasText: "can't be saved" });
    await expect(banner).toContainText(message);
    await expect(page.getByTestId("save-status")).toHaveText("Changes not saved");
    expect(await storedName(page, id)).toBe("Untitled design");
    if (browserName !== "firefox" && kind === "quota") {
      await expectNoAxeViolations(page, "the storage banner");
    }

    const download = page.waitForEvent("download");
    await banner.getByRole("button", { name: "Download a copy" }).click();
    const file = await download;
    expect(file.suggestedFilename()).toBe("Not stored.chromavel");
    // The copy is a valid project file with the unsaved change.
    const path = await file.path();
    const validated = cli(["validate", path]);
    expect(validated.status, validated.stderr).toBe(0);
    expect(validated.stdout).toContain("valid");
    const { readFile } = await import("node:fs/promises");
    expect(documentOfFile(await readFile(path)).name).toBe("Not stored");

    await page.evaluate(() => window.chromavelTestHooks?.projects.failWrites(null));
    await banner.getByRole("button", { name: "Try again" }).click();
    await expect(page.getByTestId("save-status")).toHaveText("All changes saved");
    await expect(banner).toHaveCount(0);
    expect(await storedName(page, id)).toBe("Not stored");
  });
}

test("t24 nearly full storage warns on the home screen and in the editor", async ({ page }) => {
  await newDesign(page);
  await rename(page, "Almost full");
  await expect(page.getByTestId("save-status")).toHaveText("All changes saved");
  await page.evaluate(() => window.chromavelTestHooks?.projects.setEstimate(95, 100));
  const warning = page.getByText("Browser storage is almost full.");
  await page.getByRole("button", { name: "File", exact: true }).click();
  await page.getByRole("menuitem", { name: "Back to your designs" }).click();
  await expect(page).toHaveURL(/\/$/);
  await expect(warning).toBeVisible();
  // The editor reads the estimate when it opens a design.
  await page.getByRole("link", { name: /^Almost full Edited/ }).click();
  await expect(page.getByRole("heading", { level: 1, name: "Almost full" })).toBeVisible();
  await expect(warning).toBeVisible();
});

test("t25 without navigator.locks the second tab opens and the first loses at its next save", async ({
  page,
}) => {
  await page.addInitScript(withoutLocks);
  const url = await newDesign(page);
  const id = new URL(url).pathname.split("/").at(-1) ?? "";
  expect(await page.evaluate(() => "locks" in navigator)).toBe(false);
  await rename(page, "Saved by A");
  await expect(page.getByTestId("save-status")).toHaveText("All changes saved");

  const second = await page.context().newPage();
  await second.addInitScript(standInGraphics);
  await second.addInitScript(withoutLocks);
  await second.goto(url);
  // Nothing tells B that A has it open.
  await expect(second.getByRole("heading", { level: 1, name: "Saved by A" })).toBeVisible();
  await rename(second, "Saved by B");
  await expect(second.getByTestId("save-status")).toHaveText("All changes saved");

  // A's next save fails its claim.
  await rename(page, "Late in A");
  await expect(
    page.getByRole("alertdialog", { name: "This design was opened in another tab" }),
  ).toBeVisible();
  expect(await storedName(second, id)).toBe("Saved by B");
  await second.close();
});

test("t25 the home screen refuses to delete or rename a design open in another tab", async ({
  page,
}) => {
  const url = await newDesign(page);
  await rename(page, "Held by A");
  await expect(page.getByTestId("save-status")).toHaveText("All changes saved");

  const home = await page.context().newPage();
  await home.addInitScript(standInGraphics);
  await home.goto("/");
  const actions = home.getByRole("button", { name: "Actions for Held by A", exact: true });
  await actions.click();
  await home.getByRole("menuitem", { name: "Rename" }).click();
  const dialog = home.getByRole("dialog", { name: "Rename design" });
  await dialog.getByRole("textbox", { name: "Design name" }).fill("Renamed by B");
  await dialog.getByRole("button", { name: "Rename" }).click();
  await expect(home.getByText("This design is open in another tab.").first()).toBeVisible();
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await expect(dialog).toHaveCount(0);

  await actions.click();
  await home.getByRole("menuitem", { name: "Delete" }).click();
  const confirm = home.getByRole("alertdialog", { name: "Delete “Held by A”?" });
  await confirm.getByRole("button", { name: "Delete" }).click();
  await expect(home.getByText("This design is open in another tab.").first()).toBeVisible();
  expect(
    (await home.evaluate(async () => (await window.chromavelTestHooks?.projects.list()) ?? [])).map(
      (record) => record.name,
    ),
  ).toContain("Held by A");
  expect(new URL(url).pathname).toMatch(/^\/edit\//);
  await home.close();
});

test("t29 axe on the not-found and can't-open screens", async ({ page, browserName }) => {
  test.skip(browserName === "firefox", firefoxCrashes);
  await page.goto("/edit/00000000-0000-4000-8000-000000000000");
  await expect(page.getByRole("heading", { level: 1, name: "Design not found" })).toBeVisible();
  await expectNoAxeViolations(page, "the not-found screen");

  const url = await newDesign(page);
  const id = new URL(url).pathname.split("/").at(-1) ?? "";
  await expect(page.getByTestId("save-status")).toHaveText("All changes saved");
  await page.goto("/");
  await page.waitForFunction(() => window.chromavelTestHooks !== undefined);
  await page.evaluate(
    (projectId) =>
      window.chromavelTestHooks?.projects.overwrite(
        projectId,
        Array.from(new Uint8Array([1, 2, 3])),
      ),
    id,
  );
  await page.goto(url);
  await expect(
    page.getByRole("heading", { level: 1, name: "This design can't be opened" }),
  ).toBeVisible();
  await expectNoAxeViolations(page, "the can't-open screen");
});
