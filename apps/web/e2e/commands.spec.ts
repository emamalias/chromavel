// SPEC-EDT-010 FR-15 – FR-20 in a production build: the menu bar's commands run from the
// keyboard, the theme choice persists, and About shows the engine's information.
import { expect, test } from "@playwright/test";

test("menus run commands from the keyboard; About shows the engine", async ({ page }) => {
  await page.goto("/");
  const bar = page.getByRole("toolbar", { name: "Menus" });
  await expect(bar.getByRole("button")).toHaveText(["File", "View", "Help"]);

  // View → Theme → Dark, by keyboard only.
  await bar.getByRole("button", { name: "View" }).focus();
  await page.keyboard.press("Enter");
  await page.keyboard.press("ArrowRight");
  await page.getByRole("menuitemradio", { name: "Dark" }).focus();
  await page.keyboard.press("Enter");
  await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");
  await page.reload();
  await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");

  // Help → About Chromavel; Escape closes it and focus returns to the menu button.
  const help = page.getByRole("toolbar", { name: "Menus" }).getByRole("button", { name: "Help" });
  await expect(page.getByRole("status")).toContainText("Engine");
  await help.focus();
  await page.keyboard.press("Enter");
  await page.keyboard.press("Enter");
  const about = page.getByRole("dialog", { name: "About Chromavel" });
  await expect(about).toContainText("MIT License");
  await expect(about).toContainText(/Engine version\s*\d+\.\d+\.\d+/);
  await expect(about).toContainText("Graphics backend");
  await page.keyboard.press("Escape");
  await expect(about).toBeHidden();
  await expect(help).toBeFocused();

  // File → New design opens the editor, which has the same menus.
  await help.press("ArrowLeft");
  await page.keyboard.press("ArrowLeft");
  await page.keyboard.press("Enter");
  await page.keyboard.press("Enter");
  await expect(page).toHaveURL(/\/edit\/[0-9a-f-]{36}$/);
  await expect(page.getByRole("toolbar", { name: "Menus" }).getByRole("button")).toHaveText([
    "File",
    "View",
    "Help",
  ]);
});
