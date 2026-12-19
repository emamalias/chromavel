// SPEC-EDT-010 FR-15 – FR-20 in a production build: the menu bar's commands run from the
// keyboard, the theme choice persists, and About shows the engine's information.
import { expect, test } from "./fixtures";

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
  // About is last, after "Keyboard shortcuts" (SPEC-EDT-008 FR-34).
  await page.keyboard.press("End");
  await page.keyboard.press("Enter");
  const about = page.getByRole("dialog", { name: "About Chromavel" });
  await expect(about).toContainText("MIT License");
  await expect(about).toContainText(/Engine version\s*\d+\.\d+\.\d+/);
  await expect(about).toContainText("Graphics backend");
  await page.keyboard.press("Escape");
  await expect(about).toBeHidden();
  await expect(help).toBeFocused();

  // File → New design opens its dialog, focused in the name, where Enter creates; the editor
  // adds the Edit and Arrange menus (SPEC-EDT-002, SPEC-EDT-009 FR-63).
  await help.press("ArrowLeft");
  await page.keyboard.press("ArrowLeft");
  await page.keyboard.press("Enter");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("textbox", { name: "Name" })).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(page).toHaveURL(/\/edit\/[0-9a-f-]{36}$/);
  await expect(page.getByRole("toolbar", { name: "Menus" }).getByRole("button")).toHaveText([
    "File",
    "Edit",
    "Arrange",
    "View",
    "Help",
  ]);
});

test("a submenu opens beside its item, not over its menu", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("button", { name: "View" }).click();
  const theme = page.getByRole("menuitem", { name: "Theme" });
  await theme.hover();
  const submenu = page.getByRole("menu").filter({ has: page.getByRole("menuitemradio") });
  await expect(submenu).toBeVisible();
  const parent = await page.getByRole("menu").first().boundingBox();
  const child = await submenu.boundingBox();
  if (parent === null || child === null) throw new Error("menus not laid out");
  // Beside the parent menu: on its end side, overlapping it by at most a few pixels.
  expect(child.x).toBeGreaterThanOrEqual(parent.x + parent.width - 8);
});
