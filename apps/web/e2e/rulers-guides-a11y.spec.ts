// SPEC-EDT-011 T-26 in the browser, against the test-hooks build: by keyboard only, the
// palette runs "Edit guides…", a guide is added, its position typed, the guide removed and
// the removal undone; nothing traps the keyboard; axe on the guides dialog, the grid dialog
// and the editor with the rulers shown, in both themes, and in forced colors. The palette's
// own axe runs are in `command-palette.spec.ts`.
import { expect, type Page, test } from "./fixtures";
import { expectNoAxeViolations, newDesign } from "./shell";

const canvas = (page: Page) => page.getByRole("application", { name: "Canvas" });
const guidesDialog = (page: Page) => page.getByRole("dialog", { name: "Guides" });

async function open(page: Page): Promise<void> {
  await page.setViewportSize({ width: 1280, height: 800 });
  await newDesign(page);
  await page.waitForFunction(() => {
    const viewport = window.chromavelTestHooks?.viewport();
    return viewport !== undefined && viewport.canvasSize[0] > 0 && viewport.zoom !== 1;
  });
}

async function guides(page: Page): Promise<{ axis: string; position: number }[]> {
  return page.evaluate(() =>
    (window.chromavelTestHooks?.stores().Guides.guides ?? []).map(({ axis, position }) => ({
      axis,
      position,
    })),
  );
}

/** Runs the palette's first command for `query` by keyboard, from the canvas. */
async function fromPalette(page: Page, query: string, title: string): Promise<void> {
  await canvas(page).focus();
  await page.keyboard.press("Control+K");
  const palette = page.getByRole("dialog", { name: "Command palette" });
  await expect(palette).toBeVisible();
  await page.keyboard.type(query);
  await expect(palette.getByRole("option").first()).toContainText(title);
  await page.keyboard.press("Enter");
  await expect(palette).toHaveCount(0);
}

test("t26 a guide is added, placed, removed and restored by keyboard only", async ({ page }) => {
  await open(page);
  await fromPalette(page, "edit guides", "Edit guides…");
  const dialog = guidesDialog(page);
  await expect(dialog).toBeVisible();
  await expect(dialog).toContainText("This page has no guides.");

  // Tab reaches "Add horizontal guide"; the new guide's field takes focus.
  const add = dialog.getByRole("button", { name: "Add horizontal guide" });
  for (
    let step = 0;
    step < 6 && !(await add.evaluate((node) => node === document.activeElement));
    step++
  ) {
    await page.keyboard.press("Tab");
  }
  await expect(add).toBeFocused();
  await page.keyboard.press("Enter");
  const position = dialog.getByRole("spinbutton", { name: "Position, Horizontal guide 1" });
  await expect(position).toBeFocused();
  await expect.poll(async () => (await guides(page)).length).toBe(1);

  // Its position typed and committed with Enter.
  await page.keyboard.press("Control+a");
  await page.keyboard.type("250");
  await page.keyboard.press("Enter");
  await expect.poll(() => guides(page)).toEqual([{ axis: "horizontal", position: 250 }]);
  await expect(dialog.getByRole("status")).toContainText(/moved/i);

  // Removed with the button after the field.
  await page.keyboard.press("Tab");
  await expect(dialog.getByRole("button", { name: "Remove guide" })).toBeFocused();
  await page.keyboard.press("Enter");
  await expect.poll(() => guides(page)).toEqual([]);
  // Focus is not lost with the row.
  await expect(dialog.locator(":focus")).toHaveCount(1);

  // Tab and Shift+Tab stay in the dialog, and Escape leaves it for the canvas.
  for (let step = 0; step < 8; step++) await page.keyboard.press("Tab");
  await expect(dialog.locator(":focus")).toHaveCount(1);
  for (let step = 0; step < 8; step++) await page.keyboard.press("Shift+Tab");
  await expect(dialog.locator(":focus")).toHaveCount(1);
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  await expect(canvas(page)).toBeFocused();

  // Undo of the removal, from the canvas.
  await page.keyboard.press("Control+z");
  await expect.poll(() => guides(page)).toEqual([{ axis: "horizontal", position: 250 }]);

  // No trap on the canvas either: Tab leaves it, with the rulers shown.
  await page.keyboard.press("Shift+R");
  await expect(page.getByTestId("ruler-top")).toBeVisible();
  await canvas(page).focus();
  await page.keyboard.press("Tab");
  await expect(canvas(page)).not.toBeFocused();
});

// A full axe-core run crashes the content process of Playwright's Firefox on the editor
// (TD-28); Chromium checks it.
for (const colorScheme of ["light", "dark"] as const) {
  test.describe(`${colorScheme} theme`, () => {
    test.use({ colorScheme });

    test("t26 axe on the rulers, the guides dialog and the grid dialog", async ({
      page,
      browserName,
    }) => {
      test.skip(browserName === "firefox", "axe-core crashes Firefox's content process (TD-28)");
      await open(page);
      await page.evaluate(async () => {
        const hooks = window.chromavelTestHooks;
        await hooks?.dispatch({ type: "SetViewOptions", options: { rulers: true } });
        await hooks?.dispatch({ type: "AddGuide", axis: "horizontal", position: 200 });
        await hooks?.dispatch({ type: "AddGuide", axis: "vertical", position: 300 });
      });
      await expect(page.getByTestId("ruler-top")).toBeVisible();
      await expectNoAxeViolations(page, "editor with rulers");

      await fromPalette(page, "edit guides", "Edit guides…");
      await expect(guidesDialog(page).getByRole("spinbutton")).toHaveCount(2);
      await expectNoAxeViolations(page, "guides dialog");
      await page.keyboard.press("Escape");

      await fromPalette(page, "grid settings", "Grid settings…");
      await expect(page.getByRole("dialog", { name: "Grid settings" })).toBeVisible();
      await expectNoAxeViolations(page, "grid dialog");
    });
  });
}

test("t26 the rulers and the guides dialog in forced colors", async ({ page, browserName }) => {
  test.skip(browserName === "firefox", "axe-core crashes Firefox's content process (TD-28)");
  await page.emulateMedia({ contrast: "more", forcedColors: "active" });
  await open(page);
  await page.evaluate(async () => {
    const hooks = window.chromavelTestHooks;
    await hooks?.dispatch({ type: "SetViewOptions", options: { rulers: true } });
    await hooks?.dispatch({ type: "AddGuide", axis: "horizontal", position: 200 });
  });
  await expect(page.getByRole("button", { name: "Ruler units" })).toBeVisible();
  await expectNoAxeViolations(page, "rulers in forced colors");
  await fromPalette(page, "edit guides", "Edit guides…");
  await expect(guidesDialog(page).getByRole("spinbutton")).toHaveCount(1);
  await expectNoAxeViolations(page, "guides dialog in forced colors");
});
