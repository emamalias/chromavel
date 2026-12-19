// SPEC-EDT-006 in the browser, against the test-hooks build. T-18: each field of a rectangle
// typed in changes the canvas and the node, and one undo restores both; a calculation; an
// invalid entry changes nothing. T-19: scrubbing, the opacity slider, a drag in the color area
// and a run of ArrowUp presses are one history step each; Escape mid-drag adds none. T-20:
// mixed values, the sections of a mixed selection, a polygon and a star. T-25, its recent
// colors: a color committed is offered after a reload; its last-used style: a fill and a
// stroke set in the panel, then a rectangle drawn with the tool has them.
import { expect, type Locator, type Page, test } from "./fixtures";
import { newDesign } from "./shell";

type Json = Record<string, unknown>;

interface ShapeSpec {
  geometry: Json;
  fill: [number, number, number, number];
  size: number;
}

/** Opens a new design with shapes in its artboard; returns their IDs, the first selected. */
async function openScene(page: Page, shapes: ShapeSpec[]): Promise<string[]> {
  await page.setViewportSize({ width: 1280, height: 800 });
  await newDesign(page);
  await page.waitForFunction(() => {
    const viewport = window.chromavelTestHooks?.viewport();
    return viewport !== undefined && viewport.canvasSize[0] > 0 && viewport.zoom !== 1;
  });
  return page.evaluate(async (specs) => {
    const hooks = window.chromavelTestHooks;
    if (hooks === undefined) throw new Error("no test hooks");
    const artboard = hooks.stores().LayerTree.find((row) => row.kind === "artboard");
    if (artboard === undefined) throw new Error("no artboard");
    const ids: string[] = [];
    for (const [index, spec] of specs.entries()) {
      const outcome = await hooks.dispatch({
        type: "InsertNode",
        node: {
          name: `S${String(index + 1)}`,
          kind: "shape",
          geometry: spec.geometry,
          size: [spec.size, spec.size * 0.8],
          transform: [1, 0, 0, 1, 40 + index * 160, 40],
          fill: { type: "solid", color: spec.fill },
        } as never,
        parent: { node: artboard.id },
      });
      ids.push(outcome.created[0] ?? "");
    }
    await hooks.dispatch({ type: "Select", ids: ids.slice(0, 1), mode: "Replace" });
    return ids;
  }, shapes);
}

const RECT = { type: "rectangle", corner_radii: [0, 0, 0, 0] };
const GREY: [number, number, number, number] = [0.85, 0.85, 0.85, 1];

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

async function props(page: Page, id: string): Promise<Json> {
  return page.evaluate(async (node) => {
    const hooks = window.chromavelTestHooks;
    if (hooks === undefined) throw new Error("no test hooks");
    const result = await hooks.query({ type: "GetNodeProps", id: node });
    if (result.type !== "NodeProps") throw new Error("no node");
    return result.node;
  }, id);
}

async function undoLabel(page: Page): Promise<string> {
  return page.evaluate(() =>
    JSON.stringify(window.chromavelTestHooks?.stores().History.undoLabel ?? null),
  );
}

async function undo(page: Page): Promise<void> {
  await page.evaluate(async () => {
    await window.chromavelTestHooks?.dispatch({ type: "Undo" });
  });
}

async function select(page: Page, ids: string[]): Promise<void> {
  await page.evaluate(async (nodes) => {
    await window.chromavelTestHooks?.dispatch({ type: "Select", ids: nodes, mode: "Replace" });
  }, ids);
}

const panel = (page: Page) => page.getByRole("complementary", { name: "Properties" });
const field = (page: Page, name: string) =>
  panel(page).getByRole("spinbutton", { name, exact: true });
/**
 * Turns the stroke on or off by its switch, whose input is hidden: its label is pressed. The
 * panel shows values up to 100 ms late (FR-31), so the switch is first awaited in the other
 * state, as a user sees it before pressing.
 */
async function setStroke(page: Page, on: boolean): Promise<void> {
  const box = panel(page).getByRole("checkbox", { name: "Stroke" });
  await expect(box).toBeChecked({ checked: !on });
  await box.locator("xpath=ancestor::label[1]").click();
  await expect(box).toBeChecked({ checked: on });
}
const hexField = (page: Page) =>
  panel(page).getByRole("textbox", { name: "Fill color hex code" }).first();

/** Types `text` into `target` and commits it with Enter. */
async function typeInto(target: Locator, text: string): Promise<void> {
  await target.click();
  await target.press("ControlOrMeta+a");
  await target.pressSequentially(text);
  await target.press("Enter");
}

/** Does `edit`, then expects the canvas changed, `check` to hold, and one undo to restore. */
async function oneStep(
  page: Page,
  id: string,
  edit: () => Promise<void>,
  check: (node: Json) => boolean,
): Promise<void> {
  const before = await capture(page);
  const label = await undoLabel(page);
  await edit();
  await expect.poll(() => capture(page)).not.toBe(before);
  await expect.poll(async () => check(await props(page, id))).toBe(true);
  await undo(page);
  await expect.poll(() => capture(page)).toBe(before);
  expect(await undoLabel(page)).toBe(label);
}

const near = (a: unknown, b: number) => typeof a === "number" && Math.abs(a - b) < 1e-3;
const transform = (node: Json) => (node.transform as number[] | undefined) ?? [1, 0, 0, 1, 0, 0];
const size = (node: Json) => (node.size as number[] | undefined) ?? [];

test("t18 each field of a rectangle typed in; a calculation; an invalid entry", async ({
  page,
}) => {
  const [id = ""] = await openScene(page, [{ geometry: RECT, fill: GREY, size: 100 }]);
  await expect(field(page, "X position")).toHaveValue("40");

  await oneStep(
    page,
    id,
    () => typeInto(field(page, "X position"), "10"),
    (n) => near(transform(n)[4], 10),
  );
  await oneStep(
    page,
    id,
    () => typeInto(field(page, "Y position"), "60/3"),
    (n) => near(transform(n)[5], 20),
  );
  await oneStep(
    page,
    id,
    () => typeInto(field(page, "Width"), "150"),
    (n) => near(size(n)[0], 150),
  );
  await oneStep(
    page,
    id,
    () => typeInto(field(page, "Height"), "50"),
    (n) => near(size(n)[1], 50),
  );
  await oneStep(
    page,
    id,
    () => typeInto(field(page, "Rotation"), "30"),
    (n) => near(Math.atan2(transform(n)[1] ?? 0, transform(n)[0] ?? 1), Math.PI / 6),
  );
  await oneStep(
    page,
    id,
    () => typeInto(field(page, "Opacity"), "50"),
    (n) => near(n.opacity, 0.5),
  );
  await oneStep(
    page,
    id,
    () => typeInto(field(page, "Corner radius"), "12"),
    (n) => ((n.geometry as Json).corner_radii as number[]).every((r) => near(r, 12)),
  );
  await oneStep(
    page,
    id,
    () => typeInto(hexField(page), "#ff0000"),
    (n) => JSON.stringify((n.fill as Json).color) === "[1,0,0,1]",
  );
  await oneStep(
    page,
    id,
    () => setStroke(page, true),
    (n) => n.stroke !== undefined,
  );

  // Stroke on, then its width, cap and join: one step each.
  await setStroke(page, true);
  await expect(field(page, "Stroke width")).toBeEnabled();
  await oneStep(
    page,
    id,
    () => typeInto(field(page, "Stroke width"), "8"),
    (n) => near((n.stroke as Json).width, 8),
  );
  for (const [name, option, key, value] of [
    ["Cap", "Round", "cap", "round"],
    ["Join", "Bevel", "join", "bevel"],
  ] as const) {
    const label = await undoLabel(page);
    await panel(page)
      .getByRole("button", { name: new RegExp(name) })
      .click();
    await page.getByRole("option", { name: option }).click();
    await expect.poll(async () => ((await props(page, id)).stroke as Json)[key]).toBe(value);
    await undo(page);
    expect(await undoLabel(page)).toBe(label);
  }

  // Invalid: nothing changes, and the message shows.
  const before = await capture(page);
  const label = await undoLabel(page);
  await typeInto(field(page, "Width"), "abc");
  await expect(
    panel(page).getByText("Enter a number or a calculation such as 120+16."),
  ).toBeVisible();
  expect(await undoLabel(page)).toBe(label);
  expect(await capture(page)).toBe(before);
});

/** Drags from `from` by `dx`, `dy` CSS px in steps; `during` runs before the release. */
async function drag(
  page: Page,
  from: { x: number; y: number },
  dx: number,
  dy: number,
  during?: () => Promise<void>,
): Promise<void> {
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  for (let step = 1; step <= 6; step += 1) {
    await page.mouse.move(from.x + (dx * step) / 6, from.y + (dy * step) / 6);
  }
  await during?.();
  await page.mouse.up();
}

async function center(locator: Locator): Promise<{ x: number; y: number }> {
  const box = await locator.boundingBox();
  if (box === null) throw new Error("not shown");
  return { x: box.x + box.width / 2, y: box.y + box.height / 2 };
}

test("t19 scrubbing, the slider, the color area and a run of steps are one step each", async ({
  page,
}) => {
  const [id = ""] = await openScene(page, [{ geometry: RECT, fill: GREY, size: 100 }]);
  const label = panel(page).getByText("W", { exact: true });
  await expect(field(page, "Width")).toHaveValue("100");

  // A scrub on the W label: the canvas changes mid-drag, one step on release.
  const first = await capture(page);
  await oneStep(
    page,
    id,
    async () => {
      await drag(page, await center(label), 60, 0, async () => {
        await expect.poll(() => capture(page)).not.toBe(first);
      });
    },
    (n) => near(size(n)[0], 160),
  );

  // Escape mid-drag adds nothing.
  const steps = await undoLabel(page);
  await drag(page, await center(label), 40, 0, async () => {
    await expect.poll(() => capture(page)).not.toBe(first);
    await page.keyboard.press("Escape");
  });
  await expect.poll(() => capture(page)).toBe(first);
  expect(await undoLabel(page)).toBe(steps);

  // The opacity slider: a drag from its end toward its middle.
  const thumb = panel(page).getByRole("slider", { name: "Opacity" });
  const handle = await center(thumb.locator(".."));
  await oneStep(
    page,
    id,
    () => drag(page, handle, -60, 0),
    (n) => typeof n.opacity === "number" && n.opacity < 0.9,
  );

  // A drag in the color area.
  await panel(page)
    .getByRole("button", { name: /^Fill color, / })
    .click();
  const area = page.getByRole("dialog", { name: "Fill color" }).locator("[class*=colorArea]");
  const box = await area.boundingBox();
  if (box === null) throw new Error("no area");
  await oneStep(
    page,
    id,
    () =>
      drag(page, { x: box.x + box.width * 0.8, y: box.y + box.height * 0.3 }, 0, box.height * 0.4),
    (n) => JSON.stringify((n.fill as Json).color) !== JSON.stringify(GREY),
  );
  await page.keyboard.press("Escape");

  // A run of ArrowUp presses.
  await oneStep(
    page,
    id,
    async () => {
      await field(page, "X position").focus();
      for (let n = 0; n < 5; n += 1) await page.keyboard.press("ArrowUp");
      await page.waitForTimeout(700);
    },
    (n) => near(transform(n)[4], 45),
  );
});

test("t20 mixed values, a mixed selection's sections, a polygon and a star", async ({ page }) => {
  const [a = "", b = "", polygon = "", star = ""] = await openScene(page, [
    { geometry: RECT, fill: GREY, size: 100 },
    { geometry: RECT, fill: [0.2, 0.4, 0.8, 1], size: 120 },
    { geometry: { type: "polygon", sides: 6 }, fill: GREY, size: 100 },
    { geometry: { type: "star", points: 5, inner_ratio: 0.5 }, fill: GREY, size: 100 },
  ]);
  await select(page, [a, b]);
  await expect(field(page, "Width")).toHaveAttribute("placeholder", "Mixed");
  await expect(panel(page).getByRole("button", { name: "Fill color, Mixed" })).toBeVisible();

  // A width typed in applies to both, in one step.
  const label = await undoLabel(page);
  await typeInto(field(page, "Width"), "90");
  await expect.poll(async () => size(await props(page, a))[0]).toBe(90);
  await expect.poll(async () => size(await props(page, b))[0]).toBe(90);
  await undo(page);
  await expect.poll(async () => size(await props(page, b))[0]).toBe(120);
  expect(await undoLabel(page)).toBe(label);

  // A hex code typed in applies to both, in one step.
  await typeInto(hexField(page), "#00ff00");
  for (const node of [a, b]) {
    await expect
      .poll(async () => JSON.stringify(((await props(page, node)).fill as Json).color))
      .toBe("[0,1,0,1]");
  }
  await undo(page);
  expect(await undoLabel(page)).toBe(label);

  // A rectangle and a polygon: no rectangle section.
  await select(page, [a, polygon]);
  await expect(panel(page).getByRole("heading", { level: 3 })).toHaveText([
    "Layout",
    "Appearance",
    "Fill",
    "Stroke",
  ]);

  // A polygon's sides, a star's points and ratio.
  await select(page, [polygon]);
  await oneStep(
    page,
    polygon,
    () => typeInto(field(page, "Sides"), "8"),
    (n) => (n.geometry as Json).sides === 8,
  );
  await select(page, [star]);
  await oneStep(
    page,
    star,
    () => typeInto(field(page, "Points"), "7"),
    (n) => (n.geometry as Json).points === 7,
  );
  await oneStep(
    page,
    star,
    () => typeInto(field(page, "Inner radius ratio"), "30"),
    (n) => near((n.geometry as Json).inner_ratio, 0.3),
  );
});

test("t25 recent colors are offered after a reload", async ({ page }) => {
  await openScene(page, [{ geometry: RECT, fill: GREY, size: 120 }]);
  await typeInto(hexField(page), "#ff0000");
  await expect(hexField(page)).toHaveValue(/^#FF0000$/i);
  await page.reload();
  await openScene(page, [{ geometry: RECT, fill: GREY, size: 120 }]);
  await panel(page)
    .getByRole("button", { name: /^Fill color, / })
    .click();
  const recent = page
    .getByRole("dialog", { name: "Fill color" })
    .getByRole("list", { name: "Recent colors" });
  await expect(recent.getByRole("button", { name: /^#FF0000/i })).toBeVisible();
});

test("t25 a fill and a stroke set in the panel style the next rectangle drawn", async ({
  page,
}) => {
  await openScene(page, [{ geometry: RECT, fill: GREY, size: 100 }]);
  await typeInto(hexField(page), "#ff0000");
  await setStroke(page, true);
  await typeInto(field(page, "Stroke width"), "6");
  await expect
    .poll(async () => {
      const ids = await page.evaluate(
        () => window.chromavelTestHooks?.stores().Selection.ids ?? [],
      );
      return ((await props(page, ids[0] ?? "")).stroke as Json | undefined)?.width;
    })
    .toBe(6);
  const rail = page.getByRole("toolbar", { name: "Tools" });
  await rail.getByRole("button", { name: "Rectangle", exact: true }).click();
  const canvas = await page.getByRole("application", { name: "Canvas" }).boundingBox();
  if (canvas === null) throw new Error("no canvas");
  const from = { x: canvas.x + canvas.width * 0.6, y: canvas.y + canvas.height * 0.6 };
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  await page.mouse.move(from.x + 80, from.y + 60, { steps: 6 });
  await page.mouse.up();
  await expect
    .poll(async () => {
      const ids = await page.evaluate(
        () => window.chromavelTestHooks?.stores().Selection.ids ?? [],
      );
      const node = await props(page, ids[0] ?? "");
      const stroke = node.stroke as Json | undefined;
      return [node.name, JSON.stringify((node.fill as Json | undefined)?.color), stroke?.width];
    })
    .toEqual(["Rectangle 1", "[1,0,0,1]", 6]);
});
