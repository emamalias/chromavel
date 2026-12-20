// SPEC-EDT-006 against the test-hooks build. T-23, keyboard only: reach the panel with F6,
// move through the controls, type a value, step one, toggle a switch, choose from a select,
// open the picker, change the hue and close it, and resize the Properties panel with its
// handle. T-24: axe in light and dark on the panel filled for a shape and for a text, with
// the picker open, with an invalid message shown and with mixed values; the names, roles,
// values and descriptions of controls and handles; increased contrast and forced colors;
// every set, parameter and static choice `GetParamSchemas` returns has a catalog message.
// The pseudo-locale test with the panel filled is in `pseudo-locale.spec.ts`.
import { catalog } from "../src/i18n/messages";
import { expect, type Locator, type Page, test } from "./fixtures";
import { expectNoAxeViolations, newDesign } from "./shell";

type Json = Record<string, unknown>;

const GREY: [number, number, number, number] = [0.85, 0.85, 0.85, 1];
const BLUE: [number, number, number, number] = [0.2, 0.4, 0.8, 1];

async function open(page: Page): Promise<void> {
  await page.setViewportSize({ width: 1280, height: 800 });
  await newDesign(page);
  await page.waitForFunction(() => {
    const viewport = window.chromavelTestHooks?.viewport();
    return viewport !== undefined && viewport.canvasSize[0] > 0 && viewport.zoom !== 1;
  });
}

/** Inserts nodes in the artboard and selects them all; returns their IDs. */
async function insert(page: Page, nodes: Json[]): Promise<string[]> {
  return page.evaluate(async (specs) => {
    const hooks = window.chromavelTestHooks;
    if (hooks === undefined) throw new Error("no test hooks");
    const artboard = hooks.stores().LayerTree.find((row) => row.kind === "artboard");
    if (artboard === undefined) throw new Error("no artboard");
    const ids: string[] = [];
    for (const node of specs) {
      const outcome = await hooks.dispatch({
        type: "InsertNode",
        node: node as never,
        parent: { node: artboard.id },
      });
      ids.push(outcome.created[0] ?? "");
    }
    await hooks.dispatch({ type: "Select", ids, mode: "Replace" });
    return ids;
  }, nodes);
}

function rect(name: string, x: number, fill = GREY): Json {
  return {
    name,
    kind: "shape",
    geometry: { type: "rectangle", corner_radii: [0, 0, 0, 0] },
    size: [100, 80],
    transform: [1, 0, 0, 1, x, 40],
    fill: { type: "solid", color: fill },
  };
}

const TEXT: Json = {
  name: "Words",
  transform: [1, 0, 0, 1, 40, 200],
  kind: "text",
  content: "Hello",
  style: {
    family: "Inter",
    weight: 400,
    italic: false,
    size: 32,
    fill: { type: "solid", color: [0, 0, 0, 1] },
  },
  box: { mode: "auto_width" },
  align: "start",
};

async function node(page: Page, id: string): Promise<Json> {
  return page.evaluate(async (target) => {
    const result = await window.chromavelTestHooks?.query({ type: "GetNodeProps", id: target });
    if (result?.type !== "NodeProps") throw new Error("no node");
    return result.node;
  }, id);
}

const panel = (page: Page) => page.getByRole("complementary", { name: "Properties" });

const focused = (target: Locator) =>
  target.evaluate((element) => element === document.activeElement);

/** Presses Tab until `target` has focus. */
async function tabTo(page: Page, target: Locator, max = 80): Promise<void> {
  for (let step = 0; step < max; step += 1) {
    if (await focused(target)) return;
    await page.keyboard.press("Tab");
  }
  throw new Error("not reached by Tab");
}

test("t23 the panel without a pointer", async ({ page }) => {
  await open(page);
  const [id = ""] = await insert(page, [rect("R", 40)]);
  await page.getByRole("application", { name: "Canvas" }).focus();

  // F6 cycles the regions until focus is in the panel.
  const region = panel(page);
  for (
    let step = 0;
    step < 8 && !(await region.evaluate((el) => el.contains(document.activeElement)));
    step += 1
  ) {
    await page.keyboard.press("F6");
  }
  await expect.poll(() => region.evaluate((el) => el.contains(document.activeElement))).toBe(true);

  // Type a value.
  const x = region.getByRole("spinbutton", { name: "X position", exact: true });
  await tabTo(page, x);
  await page.keyboard.press("ControlOrMeta+a");
  await page.keyboard.type("40+20");
  await page.keyboard.press("Enter");
  await expect.poll(async () => ((await node(page, id)).transform as number[])[4]).toBe(60);

  // Step one.
  const width = region.getByRole("spinbutton", { name: "Width", exact: true });
  await tabTo(page, width);
  await page.keyboard.press("ArrowUp");
  await expect.poll(async () => ((await node(page, id)).size as number[])[0]).toBe(101);

  // Open the picker, change the hue, close it.
  const swatch = region.getByRole("button", { name: /^Fill color, / });
  await tabTo(page, swatch);
  await page.keyboard.press("Enter");
  const picker = page.getByRole("dialog", { name: "Fill color" });
  await expect(picker).toBeVisible();
  const hue = picker.getByRole("slider", { name: "Hue" });
  await tabTo(page, hue, 10);
  const before = JSON.stringify(((await node(page, id)).fill as Json).color);
  // The grey has no hue to show: give it some saturation first, from the area.
  const area = picker.getByRole("slider").first();
  await tabTo(page, area, 10);
  for (let step = 0; step < 10; step += 1) await page.keyboard.press("ArrowRight");
  await tabTo(page, hue, 10);
  for (let step = 0; step < 10; step += 1) await page.keyboard.press("ArrowRight");
  await expect
    .poll(async () => JSON.stringify(((await node(page, id)).fill as Json).color))
    .not.toBe(before);
  await page.keyboard.press("Escape");
  await expect(picker).toHaveCount(0);
  await expect(swatch).toBeFocused();

  // Toggle a switch.
  const stroke = region.getByRole("checkbox", { name: "Stroke" });
  await tabTo(page, stroke);
  await page.keyboard.press("Space");
  await expect.poll(async () => (await node(page, id)).stroke !== undefined).toBe(true);

  // Choose from a select.
  // The stroke's controls are enabled with the next panel update.
  const cap = region.getByRole("button", { name: /Cap$/ });
  await expect(cap).toBeEnabled();
  await tabTo(page, cap);
  await page.keyboard.press("Enter");
  await expect(page.getByRole("listbox")).toBeVisible();
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("listbox")).toHaveCount(0);
  await expect.poll(async () => ((await node(page, id)).stroke as Json).cap).not.toBe("butt");

  // Resize the Properties panel with its handle.
  const handle = page.getByRole("separator", { name: "Resize Properties panel" });
  await tabTo(page, handle);
  const widthBefore = Number(await handle.getAttribute("aria-valuenow"));
  await page.keyboard.press("ArrowLeft");
  await expect(handle).toHaveAttribute("aria-valuenow", String(widthBefore + 16));
});

// A full axe-core run crashes the content process of Playwright's Firefox on the editor
// (TD-28); Chromium checks it.
for (const colorScheme of ["light", "dark"] as const) {
  test.describe(`${colorScheme} theme`, () => {
    test.use({ colorScheme });

    test("t24 axe on the panel for a shape, a text, the picker, an invalid entry and mixed values", async ({
      page,
      browserName,
    }) => {
      test.skip(browserName === "firefox", "axe-core crashes Firefox's content process (TD-28)");
      await open(page);
      const [a = "", b = ""] = await insert(page, [rect("A", 40), rect("B", 200, BLUE)]);
      // Mixed values: two rectangles with different fills and positions.
      await expect(panel(page).getByRole("spinbutton", { name: "X position" })).toHaveAttribute(
        "placeholder",
        "Mixed",
      );
      await expectNoAxeViolations(page, "panel with mixed values");

      await page.evaluate(
        (id) => window.chromavelTestHooks?.dispatch({ type: "Select", ids: [id], mode: "Replace" }),
        a,
      );
      await expect(panel(page).getByRole("spinbutton", { name: "X position" })).toHaveValue(/40/);
      await expectNoAxeViolations(page, "panel for a shape");

      // An invalid entry and its message.
      const x = panel(page).getByRole("spinbutton", { name: "X position", exact: true });
      await x.click();
      await x.press("ControlOrMeta+a");
      await x.pressSequentially("4/");
      await x.press("Enter");
      await expect(x).toHaveAttribute("aria-invalid", "true");
      await expectNoAxeViolations(page, "panel with an invalid entry");
      await x.press("Escape");

      await panel(page)
        .getByRole("button", { name: /^Fill color, / })
        .click();
      await expect(page.getByRole("dialog", { name: "Fill color" })).toBeVisible();
      await expectNoAxeViolations(page, "color picker open");
      await page.keyboard.press("Escape");

      const [text = ""] = await insert(page, [TEXT]);
      await expect(panel(page).getByRole("heading", { name: "Text" })).toBeVisible();
      await expectNoAxeViolations(page, "panel for a text");
      expect(text).not.toBe(b);
    });
  });
}

test("t24 names, roles, values and descriptions of the controls and handles", async ({ page }) => {
  await open(page);
  await insert(page, [rect("A", 40)]);
  const region = panel(page);
  const x = region.getByRole("spinbutton", { name: "X position", exact: true });
  await expect(x).toHaveAttribute("aria-valuenow", "40");
  await expect(region.getByRole("spinbutton", { name: "Width", exact: true })).toHaveAttribute(
    "aria-valuenow",
    "100",
  );
  const opacity = region.getByRole("slider", { name: "Opacity" });
  await expect(opacity).toHaveValue("100");
  await expect(opacity).toHaveAttribute("aria-valuetext", "100 percent");
  await expect(region.getByRole("checkbox", { name: "Fill" })).toBeChecked();
  await expect(region.getByRole("checkbox", { name: "Stroke" })).not.toBeChecked();
  await expect(region.getByRole("button", { name: "Fill color, #D9D9D9" })).toBeVisible();
  await expect(region.getByRole("textbox", { name: "Fill color hex code" })).toHaveValue("#D9D9D9");
  for (const name of ["Resize Layers panel", "Resize Properties panel"]) {
    const handle = page.getByRole("separator", { name });
    await expect(handle).toHaveAttribute("aria-orientation", "vertical");
    await expect(handle).toHaveAttribute("aria-valuenow", /^\d+$/);
  }
  // A field's invalid message describes it.
  await x.click();
  await x.press("ControlOrMeta+a");
  await x.pressSequentially("4/");
  await x.press("Enter");
  await expect(x).toHaveAccessibleDescription("Enter a number or a calculation such as 120+16.");
});

test("t24 increased contrast and forced colors", async ({ page, browserName }) => {
  test.skip(browserName === "firefox", "axe-core crashes Firefox's content process (TD-28)");
  await page.emulateMedia({ contrast: "more", forcedColors: "active" });
  await open(page);
  await insert(page, [rect("A", 40), rect("B", 200, BLUE)]);
  await expectNoAxeViolations(page, "mixed values in forced colors with more contrast");
  await page.evaluate(() => {
    const hooks = window.chromavelTestHooks;
    const first = hooks?.stores().Selection.ids[0];
    if (first !== undefined)
      void hooks?.dispatch({ type: "Select", ids: [first], mode: "Replace" });
  });
  await expect(panel(page).getByRole("spinbutton", { name: "X position" })).toHaveValue(/\d/);
  await expectNoAxeViolations(page, "a shape in forced colors with more contrast");
});

test("t24 every set, parameter and static choice has a catalog message", async ({ page }) => {
  await open(page);
  const schemas = await page.evaluate(async () => {
    const result = await window.chromavelTestHooks?.query({ type: "GetParamSchemas" });
    if (result?.type !== "ParamSchemas") throw new Error("no schemas");
    return result.schemas;
  });
  const messages = catalog.source as Record<string, string>;
  const short = (id: string) => id.replace(/^chromavel\.props\./, "");
  const missing: string[] = [];
  for (const schema of schemas) {
    if (!(`properties.section.${short(schema.id)}` in messages)) missing.push(schema.id);
    for (const param of schema.params) {
      const key = `properties.param.${short(param.id)}`;
      if (!(key in messages)) missing.push(param.id);
      if (param.kind.type === "choice") {
        for (const choice of param.kind.choices) {
          const id = `properties.choice.${short(param.id)}.${String(choice)}`;
          if (!(id in messages)) missing.push(id);
        }
      }
    }
  }
  expect(schemas.length).toBeGreaterThanOrEqual(8);
  expect(missing).toEqual([]);
});
