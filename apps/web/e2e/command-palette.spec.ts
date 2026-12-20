// SPEC-EDT-011 T-25 in the browser, against the test-hooks build: `Mod`+`K` opens the
// command palette on the home screen and in the editor; "rul" puts "Rulers" first and `Enter`
// turns the rulers on; one command of every group runs from it, among them one that opens a
// dialog and one that changes the document; a disabled command does not run and says why;
// Escape clears the query and then closes the palette, as `Mod`+`K` does, and focus returns
// to the canvas. T-26's
// part: axe on the palette in both themes (the guides by keyboard are in
// `rulers-guides-a11y.spec.ts`).
import { expect, type Page, test } from "./fixtures";
import { expectNoAxeViolations, newDesign } from "./shell";

const canvas = (page: Page) => page.getByRole("application", { name: "Canvas" });
const palette = (page: Page) => page.getByRole("dialog", { name: "Command palette" });
const search = (page: Page) => palette(page).getByRole("searchbox", { name: "Search commands" });

async function open(page: Page): Promise<void> {
  await page.setViewportSize({ width: 1280, height: 800 });
  await newDesign(page);
  await page.waitForFunction(() => {
    const viewport = window.chromavelTestHooks?.viewport();
    return viewport !== undefined && viewport.canvasSize[0] > 0 && viewport.zoom !== 1;
  });
}

/** Opens the palette from the canvas, types `query` and expects `title` first. */
async function find(page: Page, query: string, title: string): Promise<void> {
  await canvas(page).focus();
  await page.keyboard.press("Control+K");
  await expect(palette(page)).toBeVisible();
  await expect(search(page)).toBeFocused();
  await page.keyboard.type(query);
  await expect(palette(page).getByRole("option").first()).toContainText(title);
}

/** Runs the first command for `query`, which must be `title`, from the canvas. */
async function run(page: Page, query: string, title: string): Promise<void> {
  await find(page, query, title);
  await page.keyboard.press("Enter");
  await expect(palette(page)).toHaveCount(0);
}

/** Inserts a rectangle in the artboard, selected; returns its ID. */
async function rectangle(page: Page): Promise<string> {
  return page.evaluate(async () => {
    const hooks = window.chromavelTestHooks;
    if (hooks === undefined) throw new Error("no test hooks");
    const artboard = hooks.stores().LayerTree.find((row) => row.kind === "artboard");
    if (artboard === undefined) throw new Error("no artboard");
    const outcome = await hooks.dispatch({
      type: "InsertNode",
      node: {
        name: "Box",
        kind: "shape",
        geometry: { type: "rectangle", corner_radii: [0, 0, 0, 0] },
        size: [200, 100],
        transform: [1, 0, 0, 1, 100, 100],
        fill: { type: "solid", color: [0.2, 0.4, 0.8, 1] },
      } as never,
      parent: { node: artboard.id },
    });
    const id = outcome.created[0] ?? "";
    await hooks.dispatch({ type: "Select", ids: [id], mode: "Replace" });
    return id;
  });
}

const layerCount = (page: Page) =>
  page.evaluate(() => window.chromavelTestHooks?.stores().LayerTree.length ?? 0);

test("t25 Mod+K opens the palette on the home screen and runs a command there", async ({
  page,
}) => {
  await page.goto("/");
  await page.getByRole("main").getByRole("button", { name: "Open file…" }).waitFor();
  await page.keyboard.press("Control+K");
  await expect(palette(page)).toBeVisible();
  await page.keyboard.type("keyboard short");
  await expect(palette(page).getByRole("option").first()).toContainText("Keyboard shortcuts");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("dialog", { name: "Keyboard shortcuts" })).toBeVisible();
});

test("t25 rul puts Rulers first and Enter turns the rulers on", async ({ page }) => {
  await open(page);
  await run(page, "rul", "Rulers");
  await expect(page.getByTestId("ruler-top")).toBeVisible();
  await expect(canvas(page)).toBeFocused();
  // Now on, the row says so.
  await find(page, "rul", "Rulers");
  await expect(palette(page).getByRole("option").first()).toContainText("On");
});

test("t25 a command of every group runs from the palette", async ({ page }) => {
  await open(page);
  const id = await rectangle(page);

  // Tools: the rectangle tool.
  await run(page, "rectangle tool", "Rectangle tool");
  await expect(
    page.getByRole("toolbar", { name: "Tools" }).getByRole("button", { name: "Rectangle" }),
  ).toHaveAttribute("aria-pressed", "true");
  await page.evaluate(
    (target) =>
      window.chromavelTestHooks?.dispatch({ type: "Select", ids: [target], mode: "Replace" }),
    id,
  );

  // Edit: a command that changes the document, as one undo step.
  const count = await layerCount(page);
  await run(page, "duplicate", "Duplicate");
  await expect.poll(() => layerCount(page)).toBe(count + 1);
  await page.evaluate(() => window.chromavelTestHooks?.dispatch({ type: "Undo" }));
  await expect.poll(() => layerCount(page)).toBe(count);

  // Arrange: a flip of the selection.
  const transform = () =>
    page.evaluate(async (target) => {
      const result = await window.chromavelTestHooks?.query({ type: "GetNodeProps", id: target });
      return result?.type === "NodeProps" ? (result.node as { transform: number[] }).transform : [];
    }, id);
  const before = await transform();
  await run(page, "flip horiz", "Flip horizontal");
  await expect.poll(transform).not.toEqual(before);

  // View: the layout grid.
  await run(page, "layout grid", "Layout grid");
  await expect
    .poll(() => page.evaluate(() => window.chromavelTestHooks?.stores().ViewOptions.options.grid))
    .toBe(true);

  // File: a command that opens a dialog.
  await run(page, "export", "Export…");
  await expect(page.getByRole("dialog", { name: /^Export/ })).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("dialog")).toHaveCount(0);

  // Help: the shortcuts reference.
  await run(page, "keyboard shortcuts", "Keyboard shortcuts");
  await expect(page.getByRole("dialog", { name: "Keyboard shortcuts" })).toBeVisible();
});

test("t25 a disabled command does not run, and the palette closes with Escape and Mod+K", async ({
  page,
}) => {
  await open(page);
  // "Clear guides" without a guide: unavailable, with its reason, and the palette stays.
  await find(page, "clear guides", "Clear guides");
  await expect(palette(page).getByRole("option").first()).toContainText("This page has no guides.");
  await expect(palette(page).getByRole("option").first()).toHaveAttribute("aria-disabled", "true");
  await page.keyboard.press("Enter");
  await expect(palette(page)).toBeVisible();
  // Its reason is announced, and the count still due does not replace it.
  await expect(palette(page).getByRole("status")).toHaveText("This page has no guides.");
  await page.waitForTimeout(600);
  await expect(palette(page).getByRole("status")).toHaveText("This page has no guides.");

  // Escape clears the query, then closes the palette, and focus is back on the canvas.
  await page.keyboard.press("Escape");
  await expect(search(page)).toHaveValue("");
  await expect(palette(page)).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(palette(page)).toHaveCount(0);
  await expect(canvas(page)).toBeFocused();

  // So does Mod+K again.
  await page.keyboard.press("Control+K");
  await expect(palette(page)).toBeVisible();
  await page.keyboard.press("Control+K");
  await expect(palette(page)).toHaveCount(0);
  await expect(canvas(page)).toBeFocused();
});

// A full axe-core run crashes the content process of Playwright's Firefox on the editor
// (TD-28); Chromium checks it.
for (const colorScheme of ["light", "dark"] as const) {
  test.describe(`${colorScheme} theme`, () => {
    test.use({ colorScheme });

    test("t26 axe on the palette, listing and filtered", async ({ page, browserName }) => {
      test.skip(browserName === "firefox", "axe-core crashes Firefox's content process (TD-28)");
      await open(page);
      await canvas(page).focus();
      await page.keyboard.press("Control+K");
      await expect(palette(page)).toBeVisible();
      // The list scrolls, and is operated from the search field, which keeps focus and moves
      // the active option with the arrow keys (`aria-activedescendant`); axe looks for a
      // focusable element inside the scrolling region instead.
      const skip = ["scrollable-region-focusable"];
      await expectNoAxeViolations(page, "palette", skip);
      await page.keyboard.type("guide");
      await expect(palette(page).getByRole("option").first()).toBeVisible();
      await expectNoAxeViolations(page, "palette filtered", skip);
      await page.keyboard.type("zzzz");
      await expect(palette(page)).toContainText("No matching commands");
      await expectNoAxeViolations(page, "palette without results", skip);
    });
  });
}
