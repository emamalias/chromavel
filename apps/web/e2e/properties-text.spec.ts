// SPEC-EDT-006 T-21, against the test-hooks build: the text controls. Family (each bundled
// family offered), size, weight (only the family's weights offered), italic, color and
// alignment change the canvas capture and the node; a style change while the text is being
// edited keeps the caret, and the next typed character lands where it was; a text in a
// family that is neither registered nor bundled shows the note naming the family drawn.
import { expect, type Locator, type Page, test } from "./fixtures";
import { newDesign } from "./shell";

type Json = Record<string, unknown>;

const P = "chromavel.props.";

async function open(page: Page): Promise<void> {
  await page.setViewportSize({ width: 1280, height: 800 });
  await newDesign(page);
  await page.waitForFunction(() => {
    const viewport = window.chromavelTestHooks?.viewport();
    return viewport !== undefined && viewport.canvasSize[0] > 0 && viewport.zoom !== 1;
  });
}

/** Inserts a 600-unit-wide text node in the artboard, selects it, and returns its ID. */
async function insertText(page: Page, family: string, content: string): Promise<string> {
  return page.evaluate(
    async ({ family: name, content: body }) => {
      const hooks = window.chromavelTestHooks;
      if (hooks === undefined) throw new Error("no test hooks");
      const artboard = hooks.stores().LayerTree.find((row) => row.kind === "artboard");
      if (artboard === undefined) throw new Error("no artboard");
      const outcome = await hooks.dispatch({
        type: "InsertNode",
        node: {
          name: "Words",
          transform: [1, 0, 0, 1, 60, 60],
          kind: "text",
          content: body,
          style: {
            family: name,
            weight: 400,
            italic: false,
            size: 32,
            fill: { type: "solid", color: [0, 0, 0, 1] },
          },
          box: { mode: "fixed_width", width: 600 },
          align: "start",
        } as never,
        parent: { node: artboard.id },
      });
      const id = outcome.created[0] ?? "";
      await hooks.dispatch({ type: "Select", ids: [id], mode: "Replace" });
      return id;
    },
    { family, content },
  );
}

/** A hash of the first artboard exported at half scale. */
async function capture(page: Page): Promise<number> {
  return page.evaluate(async () => {
    const hooks = window.chromavelTestHooks;
    if (hooks === undefined) throw new Error("no test hooks");
    const { rgba } = await hooks.capture({ kind: "export", scale: 0.5 });
    let hash = 2166136261;
    for (const byte of rgba) hash = Math.imul(hash ^ byte, 16777619);
    return hash >>> 0;
  });
}

async function node(page: Page, id: string): Promise<Json> {
  return page.evaluate(async (target) => {
    const hooks = window.chromavelTestHooks;
    if (hooks === undefined) throw new Error("no test hooks");
    const result = await hooks.query({ type: "GetNodeProps", id: target });
    if (result.type !== "NodeProps") throw new Error("no node");
    return result.node;
  }, id);
}

const style = async (page: Page, id: string) => (await node(page, id)).style as Json;

const panel = (page: Page) => page.getByRole("complementary", { name: "Properties" });

/** Chooses `option` in the panel's select named `name`. */
async function choose(page: Page, name: string, option: string): Promise<void> {
  await panel(page).getByRole("button", { name }).click();
  await page.getByRole("listbox").getByRole("option", { name: option, exact: true }).click();
  await expect(page.getByRole("listbox")).toHaveCount(0);
}

/** The options a select offers, by name. */
async function options(page: Page, name: string): Promise<string[]> {
  await panel(page).getByRole("button", { name }).click();
  const listbox = page.getByRole("listbox");
  await expect(listbox).toBeVisible();
  const names = await listbox.getByRole("option").allTextContents();
  await page.keyboard.press("Escape");
  await expect(listbox).toHaveCount(0);
  return names.map((text) => text.trim());
}

async function typeInto(target: Locator, text: string): Promise<void> {
  await target.click();
  await target.press("ControlOrMeta+a");
  await target.pressSequentially(text);
  await target.press("Enter");
}

/** Does `edit`, then expects the canvas changed and `check` to hold. */
async function changes(page: Page, edit: () => Promise<void>, check: () => Promise<boolean>) {
  const before = await capture(page);
  await edit();
  await expect.poll(() => capture(page)).not.toBe(before);
  await expect.poll(check).toBe(true);
}

test("t21 family, weight, size, italic, color and alignment change the canvas and the node", async ({
  page,
}) => {
  await open(page);
  const id = await insertText(page, "Inter", "Hello type");
  await expect(panel(page).getByRole("heading", { name: "Text" })).toBeVisible();

  // Italic first, in Inter, which has an italic face (JetBrains Mono has none and is drawn
  // upright).
  await changes(
    page,
    () =>
      panel(page)
        .getByRole("checkbox", { name: "Italic" })
        .locator("xpath=ancestor::label[1]")
        .click(),
    async () => (await style(page, id)).italic === true,
  );

  // Each bundled family is offered, as `ListFonts` reports them.
  const bundled = await page.evaluate(async () => {
    const result = await window.chromavelTestHooks?.query({ type: "ListFonts" });
    if (result?.type !== "Fonts") throw new Error("no fonts");
    return result.families.filter((family) => family.bundled).map((family) => family.name);
  });
  expect(bundled.length).toBeGreaterThan(1);
  const families = await options(page, "Font family");
  for (const family of bundled) expect(families).toContain(family);

  await changes(
    page,
    () => choose(page, "Font family", "JetBrains Mono"),
    async () => (await style(page, id)).family === "JetBrains Mono",
  );
  // Only the weights the family covers are offered: JetBrains Mono stops at 800.
  const weights = await options(page, "Font weight");
  const offered = await page.evaluate(
    (param) => window.chromavelTestHooks?.stores().Selection.choices[param]?.length ?? 0,
    `${P}text.weight`,
  );
  expect(weights).toHaveLength(offered);
  expect(weights).toContain("Extra bold");
  expect(weights).not.toContain("Black");
  await changes(
    page,
    () => choose(page, "Font weight", "Bold"),
    async () => (await style(page, id)).weight === 700,
  );
  await changes(
    page,
    () => typeInto(panel(page).getByRole("spinbutton", { name: "Font size" }), "48"),
    async () => (await style(page, id)).size === 48,
  );
  await changes(
    page,
    () => typeInto(panel(page).getByRole("textbox", { name: "Text color hex code" }), "#ff0000"),
    async () => JSON.stringify(((await style(page, id)).fill as Json).color) === "[1,0,0,1]",
  );
  await changes(
    page,
    () => choose(page, "Alignment", "Center"),
    async () => (await node(page, id)).align === "center",
  );
});

test("t21 a style change while the text is edited keeps the caret", async ({ page }) => {
  await open(page);
  const id = await insertText(page, "Inter", "Hello");
  // Edit with the caret after "He".
  await page.evaluate(
    (target) =>
      window.chromavelTestHooks?.dispatch({ type: "BeginTextEdit", id: target, range: [2, 2] }),
    id,
  );
  const proxy = page.getByRole("textbox", { name: /^Text of / });
  await expect(proxy).toBeFocused();
  await expect(panel(page).getByRole("heading", { name: "Text" })).toBeVisible();
  const before = await capture(page);
  await panel(page)
    .getByRole("checkbox", { name: "Italic" })
    .locator("xpath=ancestor::label[1]")
    .click();
  await expect.poll(async () => (await style(page, id)).italic).toBe(true);
  await expect.poll(() => capture(page)).not.toBe(before);
  // Still editing: the proxy is there, and typing in it lands at the caret.
  await expect(proxy).toHaveCount(1);
  await proxy.focus();
  await page.keyboard.type("X");
  await expect.poll(async () => (await node(page, id)).content).toBe("HeXllo");
  // A typed size also leaves the editing session open.
  await typeInto(panel(page).getByRole("spinbutton", { name: "Font size" }), "40");
  await expect.poll(async () => (await style(page, id)).size).toBe(40);
  await proxy.focus();
  await page.keyboard.type("Y");
  await expect.poll(async () => (await node(page, id)).content).toBe("HeXYllo");
});

test("t21 a missing family shows the note naming the family drawn", async ({ page }) => {
  await open(page);
  await insertText(page, "Missing Grotesk", "Absent");
  const family = panel(page).getByRole("button", { name: "Font family" });
  await expect(family).toBeVisible();
  await expect(panel(page).getByText("Missing font. Shown in Inter.")).toBeVisible();
  await expect(family).toHaveAccessibleDescription("Missing font. Shown in Inter.");
});
