// The component gallery of the test-hooks build (SPEC-EDT-010 FR-35): it shows every
// base component and its theme switch changes the theme.
import { expect, test } from "./fixtures";

test("the gallery shows the components and switches the theme", async ({ page }) => {
  await page.goto("/dev/components");
  await expect(page).toHaveTitle("Components – Chromavel");
  for (const name of [
    "Buttons",
    "Toggle buttons",
    "Menu",
    "Dialogs and popover",
    "Tabs",
    "Fields",
    "Property fields",
    "Toast",
  ]) {
    await expect(page.getByRole("heading", { level: 2, name, exact: true })).toBeVisible();
  }

  await page.getByRole("button", { name: /Theme$/ }).click();
  await page.getByRole("option", { name: "Dark" }).click();
  await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");
  await page.reload();
  await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");

  await page.getByRole("button", { name: "Show a toast" }).click();
  await expect(page.getByRole("alertdialog", { name: "Details copied" })).toBeVisible();
});
