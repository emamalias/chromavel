// SPEC-EDT-010 T-17: with the pseudo-locale, every text node and accessible name on the
// screens and dialogs of T-11 is a transformed message ("[…]"), so no user-visible string
// bypasses the catalog (NFR-94). Values that are not language are exempt: content marked
// `translate="no"` (version, build) and shortcut keys (`kbd`, whose modifier names are
// messages). Strings React Aria supplies itself are accepted by open question 6. Test-hooks
// build.
import { expect, type Page, test } from "./fixtures";
import { openEditor, panic, withoutOffscreenCanvas } from "./shell";

const PSEUDO = "?locale=en-XA";

/** Text and accessible names on the page that are not transformed messages. */
async function untranslated(page: Page): Promise<string[]> {
  return page.evaluate(() => {
    const message = (text: string) => /^\[[^]*\]$/.test(text.trim());
    const exempt = (element: Element | null) =>
      element?.closest('[translate="no"], kbd, script, style, [aria-hidden="true"]') != null;
    const found: string[] = [];
    const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    for (let node = walker.nextNode(); node !== null; node = walker.nextNode()) {
      const text = node.textContent?.trim() ?? "";
      if (text !== "" && !message(text) && !exempt(node.parentElement)) found.push(`text: ${text}`);
    }
    for (const element of document.querySelectorAll("[aria-label], [title], [placeholder]")) {
      for (const name of ["aria-label", "title", "placeholder"]) {
        // Empty values show nothing (React Aria's inputs carry `title=""`).
        const value = element.getAttribute(name);
        if (value !== null && value !== "" && !message(value) && !exempt(element)) {
          found.push(`${name}: ${value}`);
        }
      }
    }
    return found;
  });
}

// Accessible names React Aria Components supplies internally (open question 6).
const REACT_ARIA = new Set(["aria-label: Dismiss"]);

async function expectTranslated(page: Page, label: string) {
  expect(
    (await untranslated(page)).filter((entry) => !REACT_ARIA.has(entry)),
    label,
  ).toEqual([]);
}

test("t17 start, not-found and recovery screens", async ({ page }) => {
  await page.goto(`/${PSEUDO}`);
  await expect(page.getByRole("status")).toHaveText(/^\[.*\]$/);
  await expect(page).toHaveTitle(/^\[.*\]$/);
  await expectTranslated(page, "start");

  await page.goto(`/no-such-page${PSEUDO}`);
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(/^\[.*\]$/);
  await expectTranslated(page, "not found");

  await page.goto(`/dev/recovery${PSEUDO}`);
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(/^\[.*\]$/);
  // The details are the error's own text, not a message.
  await page.locator("details pre").evaluate((pre) => {
    pre.setAttribute("translate", "no");
  });
  await expectTranslated(page, "recovery screen");
});

test("t17 unsupported-device screen", async ({ page }) => {
  await withoutOffscreenCanvas(page);
  await page.goto(`/${PSEUDO}`);
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(/^\[.*\]$/);
  await expectTranslated(page, "unsupported device");
});

test("t17 editor, menus and About", async ({ page }) => {
  await openEditor(page, PSEUDO);
  await expectTranslated(page, "editor");
  // The menu bar; the tool rail is a toolbar too.
  const menuBar = page.getByRole("banner").getByRole("toolbar");
  for (const menu of await menuBar.getByRole("button").all()) {
    await menu.click();
    await expect(page.getByRole("menu")).toBeVisible();
    await expectTranslated(page, `menu ${String(await menu.textContent())}`);
    await page.keyboard.press("Escape");
    await expect(page.getByRole("menu")).toHaveCount(0);
  }
  // View, after File, Edit and Arrange: its Theme item opens a submenu.
  await menuBar.getByRole("button").nth(3).click();
  await page
    .getByRole("menuitem")
    .filter({ has: page.locator("svg") })
    .first()
    .hover();
  await expect(page.getByRole("menuitemradio").first()).toBeVisible();
  await expectTranslated(page, "theme submenu");
  await page.keyboard.press("Escape");
  await page.keyboard.press("Escape");

  await menuBar.getByRole("button").last().click();
  await page.getByRole("menuitem").first().click();
  await expect(page.getByRole("dialog").filter({ has: page.locator("h2") })).toBeVisible();
  await expectTranslated(page, "About dialog");
});

test("t17 recovery dialog", async ({ page }) => {
  await openEditor(page, PSEUDO);
  await panic(page);
  await expect(page.getByRole("alertdialog")).toBeVisible();
  await page.getByRole("alertdialog").locator("summary").click();
  // The details are the engine's code and debug text, not messages.
  await page.getByTestId("engine-failure-detail").evaluate((pre) => {
    pre.setAttribute("translate", "no");
  });
  await expectTranslated(page, "recovery dialog");
});
