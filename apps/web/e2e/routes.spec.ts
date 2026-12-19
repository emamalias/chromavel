// T-9 of SPEC-EDT-010: the routes of a production build. `/` shows the start screen,
// "New design" opens `/edit/<id>`, unknown paths show the not-found screen, the main
// heading takes focus after navigation, and development routes do not exist.
import { expect, test } from "./fixtures";

test("the start screen opens an editor route for a new design", async ({ page }) => {
  await page.goto("/");
  await expect(page).toHaveTitle("Chromavel");
  await expect(page.getByRole("heading", { level: 1, name: "Chromavel" })).toBeVisible();

  await page.getByRole("button", { name: "New design" }).click();
  await page
    .getByRole("dialog", { name: "New design" })
    .getByRole("button", { name: "Create" })
    .click();
  await expect(page).toHaveURL(/\/edit\/[0-9a-f-]{36}$/);
  await expect(page).toHaveTitle("Untitled design – Chromavel");
  const heading = page.getByRole("heading", { level: 1, name: "Untitled design" });
  await expect(heading).toBeFocused();

  await page.goBack();
  await expect(page).toHaveURL(/\/$/);
  await expect(page.getByRole("heading", { level: 1, name: "Chromavel" })).toBeFocused();
});

// SPEC-EDT-009 FR-22: an ID without a stored design creates nothing.
for (const path of ["/edit/new", "/edit/00000000-0000-4000-8000-000000000000"]) {
  test(`${path} shows Design not found`, async ({ page }) => {
    await page.goto(path);
    await expect(page.getByRole("heading", { level: 1, name: "Design not found" })).toBeVisible();
    await expect(page).toHaveTitle("Design not found – Chromavel");
    await page.getByRole("link", { name: "Back to your designs" }).click();
    await expect(page).toHaveURL(/\/$/);
  });
}

for (const path of ["/no-such-page", "/edit", "/edit/", "/dev/components", "/dev/engine"]) {
  test(`${path} shows the not-found screen`, async ({ page }) => {
    await page.goto(path);
    await expect(page.getByRole("heading", { level: 1, name: "Page not found" })).toBeVisible();
    await page.getByRole("link", { name: "Go to the start screen" }).click();
    await expect(page).toHaveURL(/\/$/);
    await expect(page.getByRole("heading", { level: 1, name: "Chromavel" })).toBeFocused();
  });
}
