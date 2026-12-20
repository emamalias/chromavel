// SPEC-EDT-010 T-17: with the pseudo-locale, every text node and accessible name on the
// screens and dialogs of T-11 is a transformed message ("[…]"), so no user-visible string
// bypasses the catalog (NFR-94). Values that are not language are exempt: content marked
// `translate="no"` (version, build) and shortcut keys (`kbd`, whose modifier names are
// messages). Strings React Aria supplies itself are accepted by open question 6. Test-hooks
// build.
import { solidPng } from "./designs";
import { expect, type Locator, type Page, test } from "./fixtures";
import { newDesign, openEditor, panic, withoutOffscreenCanvas } from "./shell";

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

// Accessible names and descriptions React Aria Components supplies internally (open
// question 6): the dismiss buttons, and the layers panel's expanders and drag buttons with
// their instructions (SPEC-EDT-005 FR-4, FR-25), and the role description the color area
// appends to its name (SPEC-EDT-006's picker).
const REACT_ARIA = [
  /^aria-label: Dismiss$/,
  /^aria-label: (Expand|Collapse)$/,
  /^aria-label: Drag /,
  /^aria-label: \[.*\], Color picker$/,
  /^text: (Click|Press Enter|Long press|Double tap) to start dragging\.$/,
];

async function expectTranslated(page: Page, label: string) {
  expect(
    (await untranslated(page)).filter((entry) => !REACT_ARIA.some((known) => known.test(entry))),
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

  // Help: About is its last item, after the command palette and the shortcuts.
  await menuBar.getByRole("button").last().click();
  await page.getByRole("menuitem").last().click();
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

test("t17 the layers panel filled, with its context menu (SPEC-EDT-005 T-16)", async ({ page }) => {
  await newDesign(page, PSEUDO);
  await page.waitForFunction(() => (window.chromavelTestHooks?.stores().LayerTree.length ?? 0) > 0);
  // Layer names are document data: shown with `translate="no"`, inside translated row names.
  await page.evaluate(async () => {
    const hooks = window.chromavelTestHooks;
    const artboard = hooks?.stores().LayerTree.find((row) => row.kind === "artboard");
    if (hooks === undefined || artboard === undefined) throw new Error("no artboard");
    for (const name of ["One", "Two"]) {
      await hooks.dispatch({
        type: "InsertNode",
        node: {
          name,
          kind: "shape",
          geometry: { type: "rectangle", corner_radii: [0, 0, 0, 0] },
          size: [10, 10],
          transform: [1, 0, 0, 1, 0, 0],
          fill: { type: "solid", color: [0, 0, 0, 1] },
        },
        parent: { node: artboard.id },
      } as never);
    }
  });
  const rows = page.getByRole("treegrid").getByRole("row");
  await expect(rows).toHaveCount(3);
  await expectTranslated(page, "layers panel filled");
  await rows.nth(1).click();
  await page.keyboard.press("Shift+F10");
  await expect(page.getByRole("menu")).toBeVisible();
  await expectTranslated(page, "layers context menu");
});

test("t17 the properties panel filled, with the picker open (SPEC-EDT-006 T-24)", async ({
  page,
}) => {
  await newDesign(page, PSEUDO);
  await page.waitForFunction(() => (window.chromavelTestHooks?.stores().LayerTree.length ?? 0) > 0);
  await page.evaluate(async () => {
    const hooks = window.chromavelTestHooks;
    const artboard = hooks?.stores().LayerTree.find((row) => row.kind === "artboard");
    if (hooks === undefined || artboard === undefined) throw new Error("no artboard");
    const outcome = await hooks.dispatch({
      type: "InsertNode",
      node: {
        name: "One",
        kind: "shape",
        geometry: { type: "rectangle", corner_radii: [0, 0, 0, 0] },
        size: [100, 80],
        transform: [1, 0, 0, 1, 0, 0],
        fill: { type: "solid", color: [0, 0, 0, 1] },
        stroke: {
          paint: { type: "solid", color: [1, 0, 0, 1] },
          width: 2,
          cap: "butt",
          join: "miter",
          miter_limit: 4,
        },
      },
      parent: { node: artboard.id },
    } as never);
    await hooks.dispatch({ type: "Select", ids: outcome.created, mode: "Replace" });
  });
  const panel = page.getByRole("complementary").filter({ has: page.getByRole("spinbutton") });
  await expect(panel.getByRole("spinbutton").first()).toBeVisible();
  await expectTranslated(page, "properties panel filled");
  await panel.getByRole("button", { name: /#000000/ }).click();
  await expect(page.getByRole("dialog")).toBeVisible();
  await expectTranslated(page, "color picker open");
});

test("t17 the alignment bar with a tooltip open (SPEC-EDT-007 T-19)", async ({ page }) => {
  await newDesign(page, PSEUDO);
  await page.waitForFunction(() => (window.chromavelTestHooks?.stores().LayerTree.length ?? 0) > 0);
  await page.evaluate(async () => {
    const hooks = window.chromavelTestHooks;
    const artboard = hooks?.stores().LayerTree.find((row) => row.kind === "artboard");
    if (hooks === undefined || artboard === undefined) throw new Error("no artboard");
    const outcome = await hooks.dispatch({
      type: "InsertNode",
      node: {
        name: "One",
        kind: "shape",
        geometry: { type: "rectangle", corner_radii: [0, 0, 0, 0] },
        size: [100, 80],
        transform: [1, 0, 0, 1, 0, 0],
        fill: { type: "solid", color: [0, 0, 0, 1] },
      },
      parent: { node: artboard.id },
    } as never);
    await hooks.dispatch({ type: "Select", ids: outcome.created, mode: "Replace" });
  });
  // One layer: the distribute buttons are unavailable and give their reason.
  const bar = page.getByRole("toolbar").filter({ has: page.getByRole("separator") });
  const last = bar.getByRole("button").last();
  await expect(last).toHaveAttribute("aria-disabled", "true");
  await last.focus();
  await expect(page.getByRole("tooltip")).toBeVisible();
  await expectTranslated(page, "alignment bar with a tooltip");
});

test("t17 the canvas's context menu and the shortcuts dialog (SPEC-EDT-008 T-24)", async ({
  page,
}) => {
  await page.setViewportSize({ width: 1280, height: 800 });
  await newDesign(page, PSEUDO);
  await page.waitForFunction(() => {
    const viewport = window.chromavelTestHooks?.viewport();
    return viewport !== undefined && viewport.canvasSize[0] > 0 && viewport.zoom !== 1;
  });
  const canvas = page.locator("[role=application]");
  // The pasteboard above the artboard: the "Canvas" menu.
  await canvas.click({ button: "right", position: { x: 310, y: 100 } });
  await expect(page.getByRole("menu")).toBeVisible();
  await expectTranslated(page, "the canvas's context menu");
  await page.keyboard.press("Escape");
  await expect(page.getByRole("menu")).toBeHidden();
  await canvas.focus();
  await page.keyboard.press("ControlOrMeta+Slash");
  await expect(page.getByRole("dialog")).toBeVisible();
  await expectTranslated(page, "the shortcuts dialog");
});

test("t17 the home screen, its menu, the new-design dialog and the storage banner (SPEC-EDT-009 T-29)", async ({
  page,
}) => {
  await openEditor(page, PSEUDO);
  await page.waitForFunction(() => window.chromavelTestHooks !== undefined);
  // A failed save shows the banner.
  await page.evaluate(() => window.chromavelTestHooks?.projects.failWrites("quota"));
  await page.evaluate(() =>
    window.chromavelTestHooks?.dispatch({ type: "SetDocumentName", name: "[Design]" }),
  );
  const banner = page.getByRole("alert").filter({ has: page.getByRole("button") });
  await expect(banner).toBeVisible();
  await expectTranslated(page, "storage banner");
  await page.evaluate(() => window.chromavelTestHooks?.projects.failWrites(null));
  await banner.getByRole("button").last().click();
  await expect(banner).toHaveCount(0);

  // The home screen with a design and the nearly-full note; a stored design read again
  // through the hooks makes it read the estimate again.
  await page.goto(`/${PSEUDO}`);
  await page.waitForFunction(() => window.chromavelTestHooks !== undefined);
  await page.evaluate(async () => {
    await window.chromavelTestHooks?.projects.setEstimate(95, 100);
    await window.chromavelTestHooks?.projects.create("[Second]");
  });
  await expect(page.getByRole("main").getByRole("listitem")).toHaveCount(2);
  await expect(page.getByRole("main").getByRole("status").first()).toBeVisible();
  // Dates are formatted by the browser for the locale, not taken from the catalog.
  await page.locator("time").evaluateAll((times) => {
    for (const time of times) time.setAttribute("translate", "no");
  });
  await expectTranslated(page, "home screen");

  await page.getByRole("main").getByRole("listitem").first().getByRole("button").click();
  await expect(page.getByRole("menu")).toBeVisible();
  await expectTranslated(page, "card menu");
  await page.keyboard.press("Escape");
  await expect(page.getByRole("menu")).toHaveCount(0);

  await page.getByRole("main").getByRole("button").first().click();
  await expect(page.getByRole("dialog")).toBeVisible();
  await expectTranslated(page, "new-design dialog");
});

test("t17 the export dialog in each state and the status bar's export (SPEC-EXP-001 T-21)", async ({
  page,
}) => {
  // A download, as without the File System Access API: the real save picker would wait.
  await page.addInitScript(() => {
    for (const name of ["showSaveFilePicker", "showOpenFilePicker"]) {
      Object.defineProperty(window, name, { value: undefined, configurable: true });
    }
  });
  await openEditor(page, PSEUDO);
  await page.waitForFunction(() => window.chromavelTestHooks !== undefined);
  const dialog = page.getByRole("dialog");
  await page.keyboard.press("ControlOrMeta+Shift+E");
  await expect(page.getByTestId("export-summary")).toBeVisible();
  // Sizes and scales are numbers formatted for the locale, not taken from the catalog.
  await page.getByTestId("export-summary").evaluate((summary) => {
    summary.setAttribute("translate", "no");
  });
  await expectTranslated(page, "export settings");

  // Invalid: the largest scale of an artboard of 8,000 px.
  await page.keyboard.press("Escape");
  await page.evaluate(async () => {
    const hooks = window.chromavelTestHooks;
    const artboard = hooks?.stores().DocumentInfo?.artboards[0];
    if (hooks === undefined || artboard === undefined) throw new Error("no artboard");
    await hooks.dispatch({
      type: "SetProps",
      ids: [artboard.id],
      patch: { kind: "artboard", size: [8000, 8000] },
    });
  });
  await page.keyboard.press("ControlOrMeta+Shift+E");
  await dialog.getByRole("radio").last().click();
  await expect(page.getByTestId("export-invalid")).toBeVisible();
  await expectTranslated(page, "export invalid");
  await dialog.getByRole("radio").first().click();
  await expect(page.getByTestId("export-invalid")).toHaveCount(0);

  // Running, held at encoding, in the dialog and in the status bar.
  await page.evaluate(() => {
    window.chromavelTestHooks?.exports.pauseEncode(true);
  });
  // "Export", once the estimate of the settings is back.
  const submit = dialog.getByRole("button").last();
  await expect(submit).toBeEnabled();
  await submit.click();
  await expect(dialog.getByRole("progressbar")).toBeVisible();
  await expectTranslated(page, "export running");
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  await expect(page.getByRole("contentinfo").getByRole("button").last()).toBeVisible();
  await expectTranslated(page, "status bar export");
  await page.evaluate(() => {
    window.chromavelTestHooks?.exports.pauseEncode(false);
  });
});

/** Elements of `root` whose text is cut off: wider than their box, which clips it. */
async function clipped(root: Locator): Promise<string[]> {
  return root.evaluate((element) => {
    const found: string[] = [];
    for (const node of element.querySelectorAll<HTMLElement>("*")) {
      if (node.childElementCount > 0 || node.textContent.trim() === "") continue;
      // Visually hidden labels are 1 px boxes on purpose.
      if (node.clientWidth <= 1 || node.clientHeight <= 1) continue;
      const style = getComputedStyle(node);
      const clips = style.overflowX !== "visible" || style.textOverflow === "ellipsis";
      if (clips && node.scrollWidth > node.clientWidth + 1) found.push(node.textContent);
    }
    return found;
  });
}

test("t17 the Adjust section, the layer badge and the shortcuts dialog's row (SPEC-IMG-001 T-14)", async ({
  page,
}) => {
  await page.setViewportSize({ width: 1280, height: 800 });
  await newDesign(page, PSEUDO);
  await page.waitForFunction(() => (window.chromavelTestHooks?.stores().LayerTree.length ?? 0) > 0);
  const png = Array.from(solidPng(80, 60, [200, 120, 60]));
  await page.evaluate(async (bytes) => {
    const hooks = window.chromavelTestHooks;
    if (hooks === undefined) throw new Error("no test hooks");
    const outcome = await hooks.dispatch({
      type: "ImportImage",
      bytes: new Uint8Array(bytes),
      name: "photo.png",
    });
    await hooks.dispatch({ type: "Select", ids: outcome.created, mode: "Replace" });
    await hooks.dispatch({ type: "SetParam", param: "chromavel.adjust.exposure.stops", value: 1 });
  }, png);
  const panel = page.getByRole("complementary").filter({ has: page.getByRole("slider") });
  // Opacity, the seven parameters of the six, and the test build's invert.
  await expect(panel.getByRole("slider")).toHaveCount(9);
  // The layer row's badge.
  await expect(page.locator("[data-adjusted]")).toHaveCount(1);
  await expectTranslated(page, "the Adjust section and the layer badge");
  // The section of the six: the one with the compare button.
  const section = panel.getByRole("region").filter({ has: page.locator("[aria-pressed]") });
  await expect(section).toHaveCount(1);
  expect(await clipped(section), "clipped text in the Adjust section").toEqual([]);

  await page.locator("[role=application]").focus();
  await page.keyboard.press("ControlOrMeta+Slash");
  const dialog = page.getByRole("dialog");
  await expect(dialog).toBeVisible();
  await expect(dialog.getByRole("row").filter({ hasText: "\\" })).toHaveCount(1);
  await expectTranslated(page, "the shortcuts dialog with the compare key");
});

test("t17 the rulers, the View menu's view aids, the guides and grid dialogs and the palette (SPEC-EDT-011 T-27)", async ({
  page,
}) => {
  await page.setViewportSize({ width: 1280, height: 800 });
  await newDesign(page, PSEUDO);
  await page.waitForFunction(() => {
    const viewport = window.chromavelTestHooks?.viewport();
    return viewport !== undefined && viewport.canvasSize[0] > 0 && viewport.zoom !== 1;
  });
  const canvas = page.locator("[role=application]");
  // An announcement of a toggle ("Rulers on"), with the rulers and their corner shown.
  await canvas.focus();
  await page.keyboard.press("Shift+R");
  await expect(page.getByTestId("ruler-top")).toBeVisible();
  await expect(page.getByRole("main").locator("[aria-live=polite]").first()).not.toBeEmpty();
  await expectTranslated(page, "the rulers and an announcement");
  // The corner's units menu.
  await page.locator("[class*=corner] button").click();
  await expect(page.getByRole("menu")).toBeVisible();
  await expectTranslated(page, "the ruler units menu");
  await page.keyboard.press("Escape");
  await expect(page.getByRole("menu")).toHaveCount(0);

  // The View menu's submenus: Units and Snap to, the two before "Grid settings…".
  const menuBar = page.getByRole("banner").getByRole("toolbar");
  for (const index of [0, 1]) {
    await menuBar.getByRole("button").nth(3).click();
    const submenus = page.getByRole("menuitem").filter({ has: page.locator("svg") });
    // After the Theme submenu.
    await submenus.nth((await submenus.count()) - 2 + index).hover();
    await expect(page.getByRole("menu")).toHaveCount(2);
    await expectTranslated(page, `the View menu's submenu ${String(index)}`);
    await page.keyboard.press("Escape");
    await page.keyboard.press("Escape");
    await expect(page.getByRole("menu")).toHaveCount(0);
  }

  // The guides dialog with guides, and the grid dialog.
  await page.evaluate(async () => {
    const hooks = window.chromavelTestHooks;
    await hooks?.dispatch({ type: "AddGuide", axis: "horizontal", position: 200 });
    await hooks?.dispatch({ type: "AddGuide", axis: "vertical", position: 300 });
    await hooks?.dispatch({ type: "SetViewOptions", options: { guides: false } });
  });
  // Not the menus' popovers, which are dialogs too while they fade out.
  const dialog = page.getByRole("dialog").filter({ has: page.locator("h2") });
  await canvas.focus();
  await page.keyboard.press("ControlOrMeta+k");
  await expect(dialog).toBeVisible();
  // The palette, listing, with a disabled row's reason announced, and without results.
  await expectTranslated(page, "the command palette");
  await page.keyboard.press("ArrowDown");
  await page.keyboard.type("zzzz");
  await expect(dialog.getByRole("status")).not.toBeEmpty();
  await expectTranslated(page, "the command palette without results");
  await page.keyboard.press("Escape");
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);

  for (const [id, label] of [
    ["view.gridSettings", "the grid settings dialog"],
    ["view.guides", "the guides dialog"],
  ] as const) {
    await menuBar.getByRole("button").nth(3).click();
    await page.locator(`[role=menuitem][data-key="${id}"]`).click();
    await expect(dialog).toBeVisible();
    await expectTranslated(page, label);
    await page.keyboard.press("Escape");
    await expect(dialog).toHaveCount(0);
  }
});
