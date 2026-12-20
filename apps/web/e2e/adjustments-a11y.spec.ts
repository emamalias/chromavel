// SPEC-IMG-001 T-14 on the production build: axe finds nothing in the Adjust section, with
// and without an unknown adjustment, in both themes (Chromium; axe crashes Firefox's content
// process on the editor, TD-28); the sliders' roles, names and value text; the keys of
// section 8, one undo step per run, `Home` to the default; `Escape` during a pointer drag
// and during a run of key steps; the resets keep the focus and announce; the compare
// button's `aria-pressed` by pointer, `Space` and `\`, with both announcements; the focus
// order; the layer row's "has adjustments". The pseudo-locale part is in
// `pseudo-locale.spec.ts`.
import { solidPng } from "./designs";
import { expect, type Locator, type Page, test } from "./fixtures";
import {
  announcements,
  field,
  fixtureWith,
  fromImage,
  layerRow,
  openFile,
  panel,
  rangeOf,
  trackOf,
  withoutPickers,
} from "./photos";
import { expectNoAxeViolations } from "./shell";

const PHOTO = () => solidPng(320, 200, [200, 120, 60]);

async function open(page: Page): Promise<void> {
  await page.setViewportSize({ width: 1280, height: 800 });
  await fromImage(page, "Photo", PHOTO());
}

async function typeInto(target: Locator, text: string): Promise<void> {
  await target.click();
  await target.press("ControlOrMeta+a");
  await target.pressSequentially(text);
  await target.press("Enter");
}

const valueText = (page: Page, name: string) => rangeOf(page, name).getAttribute("aria-valuetext");

for (const colorScheme of ["light", "dark"] as const) {
  test.describe(`${colorScheme} theme`, () => {
    test.use({ colorScheme });

    test("t14 axe in the Adjust section, with and without an unknown adjustment", async ({
      page,
      browserName,
    }) => {
      test.skip(browserName === "firefox", "axe-core crashes Firefox's content process (TD-28)");
      await open(page);
      await expectNoAxeViolations(page, "the Adjust section at the defaults");
      await typeInto(field(page, "Exposure"), "0.4");
      await expect(rangeOf(page, "Exposure")).toHaveAttribute("aria-valuetext", "plus 0.4 stops");
      await expectNoAxeViolations(page, "the Adjust section");

      await page.addInitScript(withoutPickers);
      await openFile(page, {
        name: "glow.chromavel",
        buffer: await fixtureWith([
          { id: "chromavel.adjust.exposure", params: { stops: 1 } },
          { id: "vendor.filter.glow", params: { radius: 3 } },
        ]),
      });
      const close = page.getByRole("region", { name: "Notifications" }).getByRole("button", {
        name: "Close",
      });
      while ((await close.count()) > 0) await close.first().click();
      await layerRow(page, /^Gradient/).click();
      await expect(
        panel(page).getByRole("list", { name: "Unavailable adjustments" }),
      ).toBeVisible();
      await expectNoAxeViolations(page, "the Adjust section with an unknown adjustment");
    });
  });
}

test("t14 sliders: role, name and value text; the keys, one step per run, Home", async ({
  page,
}) => {
  await open(page);
  await expect(layerRow(page, /^Photo, image$/)).toBeVisible();
  for (const name of ["Exposure", "Temperature", "Tint", "Contrast", "Brightness", "Saturation"]) {
    await expect(rangeOf(page, name)).toHaveCount(1);
  }
  await expect(rangeOf(page, "Hue")).toHaveCount(1);
  expect(await valueText(page, "Contrast")).toBe("0");
  await typeInto(field(page, "Hue"), "-15");
  await expect(rangeOf(page, "Hue")).toHaveAttribute("aria-valuetext", "minus 15 degrees");
  await typeInto(field(page, "Exposure"), "0.4");
  const exposure = rangeOf(page, "Exposure");
  await expect(exposure).toHaveAttribute("aria-valuetext", "plus 0.4 stops");
  // The layer row says so.
  await expect(layerRow(page, /^Photo, image, has adjustments$/)).toBeVisible();

  // The keys of section 8 on a −5 … +5 by 0.01 slider: a run of them is one step.
  await exposure.focus();
  const steps: [string, string][] = [
    ["ArrowRight", "plus 0.41 stops"],
    ["Shift+ArrowRight", "plus 1.41 stops"],
    ["PageUp", "plus 2.41 stops"],
    ["PageDown", "plus 1.41 stops"],
    ["ArrowLeft", "plus 1.4 stops"],
    ["ArrowDown", "plus 1.39 stops"],
    ["End", "plus 5 stops"],
  ];
  for (const [key, text] of steps) {
    await page.keyboard.press(key);
    await expect(exposure).toHaveAttribute("aria-valuetext", text);
  }
  await expect(field(page, "Exposure")).toHaveValue("5");
  // The run ends 500 ms after its last key: one undo goes back to 0.4.
  await page.waitForTimeout(700);
  await page.keyboard.press("ControlOrMeta+z");
  await expect(exposure).toHaveAttribute("aria-valuetext", "plus 0.4 stops");
  // `Home` sets the default, as one step.
  await exposure.focus();
  await page.keyboard.press("Home");
  await expect(exposure).toHaveAttribute("aria-valuetext", "0 stops");
  await page.keyboard.press("ControlOrMeta+z");
  await expect(exposure).toHaveAttribute("aria-valuetext", "plus 0.4 stops");
});

test("t14 Escape during a pointer drag and during a run of key steps adds no step", async ({
  page,
}) => {
  await open(page);
  await typeInto(field(page, "Hue"), "-15");
  await typeInto(field(page, "Exposure"), "0.4");
  const exposure = rangeOf(page, "Exposure");
  await expect(exposure).toHaveAttribute("aria-valuetext", "plus 0.4 stops");
  await exposure.focus();
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("ArrowRight");
  await expect(exposure).toHaveAttribute("aria-valuetext", "plus 0.42 stops");
  await page.keyboard.press("Escape");
  await expect(exposure).toHaveAttribute("aria-valuetext", "plus 0.4 stops");

  const box = await trackOf(page, "Exposure").boundingBox();
  if (box === null) throw new Error("no slider");
  await page.mouse.move(box.x + box.width * 0.2, box.y + box.height / 2);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width * 0.1, box.y + box.height / 2, { steps: 4 });
  await expect(exposure).not.toHaveAttribute("aria-valuetext", "plus 0.4 stops");
  await page.keyboard.press("Escape");
  await page.mouse.move(box.x + box.width * 0.9, box.y + box.height / 2, { steps: 4 });
  await page.mouse.up();
  await expect(exposure).toHaveAttribute("aria-valuetext", "plus 0.4 stops");
  await expect(field(page, "Exposure")).toHaveValue("0.4");

  // Neither added a step: the next undo is the typed exposure's, then the hue's.
  await page.waitForTimeout(700);
  await page.keyboard.press("ControlOrMeta+z");
  await expect(exposure).toHaveAttribute("aria-valuetext", "0 stops");
  await expect(rangeOf(page, "Hue")).toHaveAttribute("aria-valuetext", "minus 15 degrees");
});

test("t14 the resets keep the focus when they become unavailable and announce", async ({
  page,
}) => {
  await open(page);
  await typeInto(field(page, "Exposure"), "1");
  await typeInto(field(page, "Contrast"), "20");
  const reset = panel(page).getByRole("button", { name: "Reset Exposure" });
  await reset.focus();
  await page.keyboard.press("Enter");
  await expect(rangeOf(page, "Exposure")).toHaveAttribute("aria-valuetext", "0 stops");
  await expect(reset).toBeFocused();
  await expect(reset).toHaveAttribute("aria-disabled", "true");
  await expect(announcements(page)).toHaveText("Exposure reset");
  // Unavailable, it does nothing.
  await page.keyboard.press("Enter");
  await expect(reset).toBeFocused();

  const all = panel(page).getByRole("button", { name: "Reset all" });
  await all.focus();
  await page.keyboard.press("Space");
  await expect(rangeOf(page, "Contrast")).toHaveAttribute("aria-valuetext", "0");
  await expect(all).toBeFocused();
  await expect(all).toHaveAttribute("aria-disabled", "true");
  await expect(announcements(page)).toHaveText("All adjustments reset");
});

test("t14 the compare button is pressed while held by pointer, Space and \\", async ({ page }) => {
  await open(page);
  await typeInto(field(page, "Exposure"), "1");
  const compare = panel(page).getByRole("button", { name: "Hold to compare" });
  await expect(compare).toHaveAttribute("aria-pressed", "false");

  const box = await compare.boundingBox();
  if (box === null) throw new Error("no compare button");
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down();
  await expect(compare).toHaveAttribute("aria-pressed", "true");
  await expect(announcements(page)).toHaveText("Showing original");
  await page.mouse.up();
  await expect(compare).toHaveAttribute("aria-pressed", "false");
  await expect(announcements(page)).toHaveText("Showing adjusted image");

  await compare.focus();
  await page.keyboard.down(" ");
  await expect(compare).toHaveAttribute("aria-pressed", "true");
  await page.keyboard.up(" ");
  await expect(compare).toHaveAttribute("aria-pressed", "false");

  await page.keyboard.down("Backslash");
  await expect(compare).toHaveAttribute("aria-pressed", "true");
  await expect(announcements(page)).toHaveText("Showing original");
  await page.keyboard.up("Backslash");
  await expect(compare).toHaveAttribute("aria-pressed", "false");
  await expect(announcements(page)).toHaveText("Showing adjusted image");
});

test("t14 the focus order of section 8", async ({ page }) => {
  await open(page);
  const button = (name: string) => panel(page).getByRole("button", { name, exact: true });
  const order: Locator[] = [
    button("Hold to compare"),
    button("Reset all"),
    field(page, "Exposure"),
    rangeOf(page, "Exposure"),
    button("Reset Exposure"),
    field(page, "Temperature"),
    rangeOf(page, "Temperature"),
    button("Reset Temperature and tint"),
    field(page, "Tint"),
    rangeOf(page, "Tint"),
    field(page, "Contrast"),
    rangeOf(page, "Contrast"),
    button("Reset Contrast"),
    field(page, "Brightness"),
    rangeOf(page, "Brightness"),
    button("Reset Brightness"),
    field(page, "Saturation"),
    rangeOf(page, "Saturation"),
    button("Reset Saturation"),
    field(page, "Hue"),
    rangeOf(page, "Hue"),
    button("Reset Hue"),
  ];
  const [first, ...rest] = order;
  await first?.focus();
  for (const next of rest) {
    await page.keyboard.press("Tab");
    await expect(next).toBeFocused();
  }
});
