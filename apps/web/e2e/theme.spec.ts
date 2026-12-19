// SPEC-EDT-010 T-12: the theme follows the emulated `prefers-color-scheme`; an override
// persists across reloads and is in place before the first frame; forced colors and
// increased contrast pass axe; reduced motion removes transitions. Production build.
import { expect, type Page, test } from "./fixtures";
import { expectNoAxeViolations, openEditor } from "./shell";

const background = (page: Page) =>
  page.evaluate(() => getComputedStyle(document.body).backgroundColor);

test("t12 the system theme follows prefers-color-scheme while running", async ({ page }) => {
  await page.emulateMedia({ colorScheme: "light" });
  await page.goto("/");
  const light = await background(page);
  await page.emulateMedia({ colorScheme: "dark" });
  await expect.poll(() => background(page)).not.toBe(light);
  await page.emulateMedia({ colorScheme: "light" });
  await expect.poll(() => background(page)).toBe(light);
});

test("t12 an override persists and applies before the first frame", async ({ page }) => {
  await page.emulateMedia({ colorScheme: "light" });
  await page.goto("/");
  const light = await background(page);
  await page.getByRole("button", { name: "View" }).click();
  await page.getByRole("menuitem", { name: "Theme" }).hover();
  await page.getByRole("menuitemradio", { name: "Dark" }).click();
  const dark = await background(page);
  expect(dark).not.toBe(light);

  // Read the theme in the first animation frame, which runs before the first paint.
  await page.addInitScript(() => {
    requestAnimationFrame(() => {
      const html = document.documentElement;
      (window as unknown as { firstFrame: unknown }).firstFrame = {
        theme: html.dataset.theme,
        background: document.body.isConnected
          ? getComputedStyle(document.body).backgroundColor
          : null,
      };
    });
  });
  await page.reload();
  const firstFrame = await page.evaluate(
    () => (window as unknown as { firstFrame: unknown }).firstFrame,
  );
  expect(firstFrame).toEqual({ theme: "dark", background: dark });

  // "System" removes the override.
  await page.getByRole("button", { name: "View" }).click();
  await page.getByRole("menuitem", { name: "Theme" }).hover();
  await page.getByRole("menuitemradio", { name: "System" }).click();
  await page.reload();
  expect(await page.evaluate(() => localStorage.getItem("chromavel.theme"))).toBeNull();
  await expect.poll(() => background(page)).toBe(light);
});

for (const media of [{ forcedColors: "active" }, { contrast: "more" }] as const) {
  test(`t12 ${JSON.stringify(media)} passes axe`, async ({ page }) => {
    test.skip(
      "forcedColors" in media && test.info().project.name.startsWith("webkit"),
      "WebKit does not emulate forced colors",
    );
    await page.emulateMedia(media);
    // In forced colors every color is a system color the user chose, so contrast is the
    // user's theme's (Firefox's emulated defaults pair Highlight and HighlightText at
    // 2.94:1); the other rules still apply.
    const skip = "forcedColors" in media ? ["color-contrast"] : [];
    await page.goto("/");
    await expectNoAxeViolations(page, "start", skip);
    await openEditor(page);
    await expectNoAxeViolations(page, "editor", skip);
  });
}

test("t12 reduced motion removes transitions", async ({ page }) => {
  await page.goto("/");
  const duration = () =>
    page
      .getByRole("button", { name: "File", exact: true })
      .evaluate((button) => getComputedStyle(button).transitionDuration);
  expect(await duration()).not.toMatch(/^0s(, 0s)*$/);
  await page.emulateMedia({ reducedMotion: "reduce" });
  // The reduced-motion rule sets 0.01 ms, which browsers print in different ways.
  await expect
    .poll(async () => (await duration()).split(", ").every((value) => parseFloat(value) <= 0.00001))
    .toBe(true);
});
