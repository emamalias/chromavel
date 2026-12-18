// SPEC-EDT-010 T-11: axe-core finds no violations on the start, editor (panels open and
// collapsed), not-found, unsupported-device and recovery screens, the About and recovery
// dialogs, open menus and the gallery, in light and dark themes. Test-hooks build.
import { expect, test } from "./fixtures";
import { expectNoAxeViolations, openEditor, panic, withoutOffscreenCanvas } from "./shell";

// A full axe-core run crashes the content process of Playwright's Firefox on the editor
// and on the recovery dialog, though no single rule does (TD-28); Chromium and WebKit
// check those, Firefox every other screen.
const firefoxCrashes = "axe-core crashes Firefox's content process here (TD-28)";

for (const colorScheme of ["light", "dark"] as const) {
  test.describe(`${colorScheme} theme`, () => {
    test.use({ colorScheme });

    test("t11 start, not-found, unsupported-device and recovery screens", async ({ page }) => {
      await page.goto("/");
      await expect(page.getByRole("status")).toHaveText(/ready$/);
      await expectNoAxeViolations(page, "start");

      await page.goto("/no-such-page");
      await expect(page.getByRole("heading", { name: "Page not found" })).toBeVisible();
      await expectNoAxeViolations(page, "not found");

      await page.goto("/dev/recovery");
      await expect(page.getByRole("heading", { name: "Something went wrong" })).toBeVisible();
      await expectNoAxeViolations(page, "recovery screen");
    });

    test("t11 unsupported-device screen", async ({ page }) => {
      await withoutOffscreenCanvas(page);
      await page.goto("/");
      await expect(page.getByRole("heading", { level: 1 })).toHaveText(
        "This browser can't run Chromavel",
      );
      await expectNoAxeViolations(page, "unsupported device");
    });

    test("t11 editor with panels open and collapsed, menus and About", async ({
      page,
      browserName,
    }) => {
      test.skip(browserName === "firefox", firefoxCrashes);
      await openEditor(page);
      await expectNoAxeViolations(page, "editor, panels open");

      await page.getByRole("button", { name: "View" }).click();
      await expectNoAxeViolations(page, "View menu");
      await page.getByRole("menuitem", { name: "Theme" }).hover();
      await expect(page.getByRole("menuitemradio", { name: "System" })).toBeVisible();
      await expectNoAxeViolations(page, "View menu with Theme submenu");
      await page.keyboard.press("Escape");
      await page.keyboard.press("Escape");
      await expect(page.getByRole("menu")).toHaveCount(0);

      await page.getByRole("button", { name: "Layers panel" }).click();
      await page.getByRole("button", { name: "Properties panel" }).click();
      await expect(page.getByRole("complementary")).toHaveCount(0);
      await expectNoAxeViolations(page, "editor, panels collapsed");

      await page.getByRole("button", { name: "Help" }).click();
      await expectNoAxeViolations(page, "Help menu");
      await page.getByRole("menuitem", { name: "About Chromavel" }).click();
      await expect(page.getByRole("dialog", { name: "About Chromavel" })).toBeVisible();
      await expectNoAxeViolations(page, "About dialog");
    });

    test("t11 recovery dialog", async ({ page, browserName }) => {
      test.skip(browserName === "firefox", firefoxCrashes);
      await openEditor(page);
      await panic(page);
      const dialog = page.getByRole("alertdialog", { name: "The engine stopped" });
      await expect(dialog).toBeVisible();
      await dialog.getByText("Details", { exact: true }).click();
      await expectNoAxeViolations(page, "recovery dialog");
    });

    test("t11 engine development panel", async ({ page, browserName }) => {
      test.skip(browserName === "firefox" && colorScheme === "dark", firefoxCrashes);
      await page.goto("/dev/engine");
      await expect(page.getByRole("heading", { level: 1, name: "Engine" })).toBeVisible();
      await page.getByRole("button", { name: "New document" }).click();
      // The command needs the new document's page: wait for its view model first.
      await expect(
        page
          .getByRole("list", { name: "Layers" })
          .getByRole("button", { name: "Artboard 1 (artboard)" }),
      ).toBeVisible();
      await page.getByRole("button", { name: "Insert ellipse" }).click();
      await expect(page.getByText("1 layer selected")).toBeVisible();
      await expectNoAxeViolations(page, "engine panel");
    });

    test("t11 component gallery", async ({ page }) => {
      await page.goto("/dev/components");
      await expect(page.getByRole("heading", { level: 1, name: "Components" })).toBeVisible();
      await expectNoAxeViolations(page, "gallery");
    });
  });
}
