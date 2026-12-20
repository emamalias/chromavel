// SPEC-IMG-001 T-21 and T-26 in the browser. In the test-hooks build, which registers the
// test adjustment `chromavel.test.invert`, the properties panel shows its section for a
// selected image: a typed value inverts the image and one undo restores it, a slider drag
// changes the canvas while it lasts and is one step, Escape during a drag on the label
// restores the value, two images with different values show "Mixed" and a typed value
// reaches both, the value and the pixels are back after a reload, and axe finds nothing; the
// test adjustment's section follows the "Adjust" section of the six basic ones. In the
// production build, which registers the six basic adjustments but not the test one, the
// version 1 fixture with `invert` added to its image opens with the notice of content from a
// newer version, draws as the fixture does, and shows no section for it.
//
// T-26 (the M4.2 panel) runs on the test-hooks build, which has the six basic adjustments as
// the production build does, because its imports and captures need the test hooks: the
// canonical order, the resets, the layer badge, hold to compare by button and by `\`,
// `Escape` during a slider drag and the double-click on a thumb, two images, and the unknown
// adjustments of an opened design. A read-only session has no way in from the web app
// (`main.tsx` always starts an editable one), so T-25's panel test covers it.
import { readFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";

import { allSaved, hooksReady, solidPng, writeZip, zipEntries } from "./designs";
import { expect, type Locator, type Page, test } from "./fixtures";
import { decodePng } from "./png";
import { expectNoAxeViolations, newDesign } from "./shell";

type Json = Record<string, unknown>;

const INVERT = "chromavel.test.invert";
/** The image's color, and the same inverted at amount 1. */
const RED: [number, number, number] = [220, 40, 40];
const CYAN: [number, number, number] = [35, 215, 215];

const panel = (page: Page) => page.getByRole("complementary", { name: "Properties" });
const amountField = (page: Page) =>
  panel(page).getByRole("spinbutton", { name: "Amount", exact: true });
const amountSlider = (page: Page) => panel(page).getByRole("slider", { name: "Amount" });

/** Skips the running test unless its project is the test-hooks build (`hooks`) or the other. */
function only(hooks: boolean): void {
  const name = test.info().project.name;
  test.skip(
    name.endsWith("-test-hooks") !== hooks,
    hooks ? "needs the test adjustment" : "needs a build without it",
  );
}

/** Imports `count` solid red images into the open design; returns their IDs, in order. */
async function importImages(page: Page, count: number): Promise<string[]> {
  await hooksReady(page);
  const png = Array.from(solidPng(80, 60, RED));
  return page.evaluate(
    async ({ bytes, count: n }) => {
      const hooks = window.chromavelTestHooks;
      if (hooks === undefined) throw new Error("no test hooks");
      const ids: string[] = [];
      for (let index = 0; index < n; index += 1) {
        const outcome = await hooks.dispatch({
          type: "ImportImage",
          bytes: new Uint8Array(bytes),
          name: `photo-${String(index + 1)}.png`,
        });
        const id = outcome.created[0];
        if (id === undefined) throw new Error("no image");
        ids.push(id);
        // Placed side by side, so that each has pixels of its own.
        await hooks.dispatch({
          type: "SetProps",
          ids: [id],
          patch: { transform: [1, 0, 0, 1, 40 + index * 120, 40] },
        } as never);
      }
      await hooks.dispatch({ type: "Select", ids: ids.slice(0, 1), mode: "Replace" });
      return ids;
    },
    { bytes: png, count },
  );
}

async function props(page: Page, id: string): Promise<Json> {
  return page.evaluate(async (node) => {
    const result = await window.chromavelTestHooks?.query({ type: "GetNodeProps", id: node });
    if (result?.type !== "NodeProps") throw new Error("no node");
    return result.node;
  }, id);
}

/** The `invert` amount stored on an image, or null without one. */
async function amount(page: Page, id: string): Promise<number | null> {
  const node = await props(page, id);
  const stack = (node.adjustments as { id: string; params?: Json }[] | undefined) ?? [];
  const value = stack.find((instance) => instance.id === INVERT)?.params?.amount;
  return typeof value === "number" ? value : null;
}

/** The color of the artboard's export at the center of image `id`, as the canvas draws it. */
async function pixel(page: Page, id: string): Promise<[number, number, number]> {
  const node = await props(page, id);
  const transform = (node.transform as number[] | undefined) ?? [1, 0, 0, 1, 0, 0];
  const size = (node.size as number[] | undefined) ?? [0, 0];
  const center = [
    (transform[4] ?? 0) + (size[0] ?? 0) / 2,
    (transform[5] ?? 0) + (size[1] ?? 0) / 2,
  ];
  return page.evaluate(async ([x, y]) => {
    const hooks = window.chromavelTestHooks;
    if (hooks === undefined) throw new Error("no test hooks");
    const { width, rgba } = await hooks.capture({ kind: "export", scale: 0.5 });
    const at = (Math.floor((y ?? 0) / 2) * width + Math.floor((x ?? 0) / 2)) * 4;
    return [rgba[at] ?? 0, rgba[at + 1] ?? 0, rgba[at + 2] ?? 0] as [number, number, number];
  }, center);
}

const near = (a: number[], b: number[]) =>
  a.every((value, i) => Math.abs(value - (b[i] ?? 0)) <= 2);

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

/** Types `text` into `target` and commits it with Enter. */
async function typeInto(target: Locator, text: string): Promise<void> {
  await target.click();
  await target.press("ControlOrMeta+a");
  await target.pressSequentially(text);
  await target.press("Enter");
}

/** A pointer drag by `dx` from `from`; `during` runs before the release. */
async function drag(
  page: Page,
  from: { x: number; y: number },
  dx: number,
  during?: () => Promise<void>,
): Promise<void> {
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  for (let step = 1; step <= 6; step += 1) await page.mouse.move(from.x + (dx * step) / 6, from.y);
  await during?.();
  await page.mouse.up();
}

/** A new design at a size where the panel is docked. */
async function openDesign(page: Page): Promise<void> {
  await page.setViewportSize({ width: 1280, height: 800 });
  await newDesign(page);
}

test.describe("test-hooks build", () => {
  test("t21 the section of the test adjustment edits the image", async ({ page, browserName }) => {
    only(true);
    await openDesign(page);
    const [id = ""] = await importImages(page, 1);
    await expect(panel(page).getByRole("heading", { level: 3, name: "Invert" })).toBeVisible();
    // The test adjustment is registered after the six basic ones, which share the "Adjust"
    // section (SPEC-IMG-001 FR-20, FR-21).
    const headings = await panel(page).getByRole("heading", { level: 3 }).allTextContents();
    expect(headings.indexOf("Invert")).toBeGreaterThan(headings.indexOf("Adjust"));
    expect(headings.indexOf("Adjust")).toBeGreaterThan(-1);
    await expect(amountSlider(page)).toHaveCount(1);
    await expect(amountField(page)).toHaveValue("0");
    await expect.poll(() => pixel(page, id).then((color) => near(color, RED))).toBe(true);
    const label = await undoLabel(page);

    // Typing 1 inverts the image; one undo restores it.
    await typeInto(amountField(page), "1");
    await expect.poll(() => amount(page, id)).toBe(1);
    await expect.poll(() => pixel(page, id).then((color) => near(color, CYAN))).toBe(true);
    await undo(page);
    await expect.poll(() => amount(page, id)).toBe(null);
    await expect.poll(() => pixel(page, id).then((color) => near(color, RED))).toBe(true);
    expect(await undoLabel(page)).toBe(label);

    // A slider drag changes the canvas while it lasts and is one step.
    // From 30% of the track to 70%.
    const box = await panel(page).getByRole("group", { name: "Amount" }).boundingBox();
    if (box === null) throw new Error("no slider");
    const start = { x: box.x + box.width * 0.3, y: box.y + box.height / 2 };
    const width = box.width * 0.4;
    await drag(page, start, width, async () => {
      await expect.poll(() => pixel(page, id).then((color) => near(color, RED))).toBe(false);
      expect(await undoLabel(page)).toBe(label);
    });
    await expect.poll(async () => ((await amount(page, id)) ?? 0) > 0).toBe(true);
    await expect.poll(() => undoLabel(page)).toContain("command.set_adjustment");
    await undo(page);
    await expect.poll(() => amount(page, id)).toBe(null);
    expect(await undoLabel(page)).toBe(label);

    // Escape during a drag on the field's label restores the value and records nothing (the
    // slider's own Escape is T-26's).
    const name = await panel(page).getByText("Amount", { exact: true }).first().boundingBox();
    if (name === null) throw new Error("no label");
    await drag(page, { x: name.x + name.width / 2, y: name.y + name.height / 2 }, 60, async () => {
      await expect.poll(() => pixel(page, id).then((color) => near(color, RED))).toBe(false);
      await page.keyboard.press("Escape");
    });
    await expect.poll(() => pixel(page, id).then((color) => near(color, RED))).toBe(true);
    expect(await amount(page, id)).toBe(null);
    expect(await undoLabel(page)).toBe(label);

    // axe crashes Firefox's page on the editor (TD-28).
    if (browserName === "chromium") {
      await expectNoAxeViolations(page, "the panel with the adjustment's section");
    }
  });

  test("t21 two images show Mixed, and a typed value reaches both", async ({ page }) => {
    only(true);
    await openDesign(page);
    const [a = "", b = ""] = await importImages(page, 2);
    await typeInto(amountField(page), "0.4");
    await expect.poll(() => amount(page, a)).toBe(0.4);
    await page.evaluate(
      async (ids) => {
        await window.chromavelTestHooks?.dispatch({ type: "Select", ids, mode: "Replace" });
      },
      [a, b],
    );
    await expect(amountField(page)).toHaveAttribute("placeholder", "Mixed");
    await typeInto(amountField(page), "1");
    await expect.poll(() => amount(page, a)).toBe(1);
    await expect.poll(() => amount(page, b)).toBe(1);
    await expect(amountField(page)).toHaveValue("1");
  });

  test("t21 the value and the pixels are back after a reload", async ({ page }) => {
    only(true);
    await openDesign(page);
    const [id = ""] = await importImages(page, 1);
    await typeInto(amountField(page), "1");
    await expect.poll(() => amount(page, id)).toBe(1);
    await allSaved(page);

    await page.reload();
    await hooksReady(page);
    await expect
      .poll(() =>
        page.evaluate(() =>
          (window.chromavelTestHooks?.stores().LayerTree ?? []).some((row) => row.kind === "image"),
        ),
      )
      .toBe(true);
    await page.evaluate(async (node) => {
      await window.chromavelTestHooks?.dispatch({ type: "Select", ids: [node], mode: "Replace" });
    }, id);
    await expect(amountField(page)).toHaveValue("1");
    await expect.poll(() => pixel(page, id).then((color) => near(color, CYAN))).toBe(true);
  });
});

/** The version 1 fixture the CLI's tests write (SPEC-ENG-004 T-5). */
const FIXTURE = fileURLToPath(
  new URL("../../../tests/fixtures/format/v1/all-kinds.chromavel", import.meta.url),
);
/** The fixture's image node. */
const FIXTURE_IMAGE = "00000000000000000000000000000014";

/** The fixture with `invert` at 1 on its image. */
async function inverted(): Promise<Buffer> {
  const entries = zipEntries(await readFile(FIXTURE));
  const document = JSON.parse(entries.get("document.json")?.toString("utf8") ?? "{}") as unknown;
  let found = false as boolean;
  const visit = (value: unknown): void => {
    if (Array.isArray(value)) {
      value.forEach(visit);
    } else if (value !== null && typeof value === "object") {
      const node = value as Json;
      if (node.id === FIXTURE_IMAGE && node.kind === "image") {
        node.adjustments = [{ id: INVERT, params: { amount: 1 } }];
        found = true;
      }
      Object.values(node).forEach(visit);
    }
  };
  visit(document);
  if (!found) throw new Error("no image in the fixture");
  entries.set("document.json", Buffer.from(JSON.stringify(document)));
  return writeZip(entries);
}

/** The file input in place of the open picker, as `project-files.spec.ts` does. */
function withoutPickers() {
  for (const name of ["showSaveFilePicker", "showOpenFilePicker"]) {
    Object.defineProperty(window, name, { value: undefined, configurable: true });
  }
}

/** Opens `file` from the home screen's "Open file…" and waits for the editor. */
async function openFile(page: Page, file: { name: string; buffer: Buffer }): Promise<void> {
  await page.goto("/");
  const chooser = page.waitForEvent("filechooser");
  await page.getByRole("main").getByRole("button", { name: "Open file…" }).click();
  await (
    await chooser
  ).setFiles({ name: file.name, mimeType: "application/octet-stream", buffer: file.buffer });
  await expect(page).toHaveURL(/\/edit\/[0-9a-f-]{36}$/);
  await expect(page.getByTestId("save-status")).not.toBeEmpty();
}

/** The canvas as shown once it has settled, after closing the notifications over it. */
async function settledCanvas(page: Page): Promise<string> {
  const close = page.getByRole("region", { name: "Notifications" }).getByRole("button", {
    name: "Close",
  });
  while ((await close.count()) > 0) await close.first().click();
  const canvas = page.getByRole("application", { name: "Canvas" });
  let last = "";
  await expect
    .poll(async () => {
      const current = decodePng(await canvas.screenshot()).rgba.join(",");
      const same = current === last;
      last = current;
      return same;
    })
    .toBe(true);
  return last;
}

test.describe("production build", () => {
  test("t21 an adjustment this build lacks is reported, kept and not drawn", async ({ page }) => {
    only(false);
    await page.setViewportSize({ width: 1280, height: 800 });
    await page.addInitScript(withoutPickers);
    await openFile(page, { name: "all-kinds.chromavel", buffer: await readFile(FIXTURE) });
    const plain = await settledCanvas(page);

    await openFile(page, { name: "inverted.chromavel", buffer: await inverted() });
    await expect(
      page.getByText(
        "It contains content from a newer version of Chromavel, which is kept but not shown.",
      ),
    ).toBeVisible();
    expect(await settledCanvas(page)).toBe(plain);

    await page
      .getByRole("treegrid", { name: "Layers" })
      .getByRole("row", { name: /Gradient/ })
      .click();
    await expect(panel(page).getByRole("heading", { level: 3 }).first()).toBeVisible();
    await expect(panel(page).getByRole("heading", { level: 3, name: "Invert" })).toHaveCount(0);
    await expect(panel(page).getByRole("slider", { name: "Amount" })).toHaveCount(0);
    // The six basic adjustments are there (SPEC-IMG-001 FR-20).
    await expect(panel(page).getByRole("slider", { name: "Exposure" })).toBeVisible();
  });
});

// SPEC-IMG-001 T-26: the M4.2 panel.

const EXPOSURE = "chromavel.adjust.exposure";
const HUE = "chromavel.adjust.hue";

interface Instance {
  id: string;
  enabled?: boolean;
  params?: Json;
}

async function stack(page: Page, id: string): Promise<Instance[]> {
  return ((await props(page, id)).adjustments as Instance[] | undefined) ?? [];
}

const ids = async (page: Page, id: string) => (await stack(page, id)).map((i) => i.id);

/** A parameter's stored value; its default, 0 for the basic ones, when not stored. */
async function param(page: Page, id: string, adjustment: string, name: string): Promise<number> {
  const value = (await stack(page, id)).find((i) => i.id === adjustment)?.params?.[name];
  return typeof value === "number" ? value : 0;
}

async function select(page: Page, nodes: string[]): Promise<void> {
  await page.evaluate(async (selected) => {
    await window.chromavelTestHooks?.dispatch({ type: "Select", ids: selected, mode: "Replace" });
  }, nodes);
}

/** The export's pixels inside image `id`, away from its edges, as one string. */
async function region(page: Page, id: string): Promise<string> {
  const node = await props(page, id);
  const transform = (node.transform as number[] | undefined) ?? [1, 0, 0, 1, 0, 0];
  const size = (node.size as number[] | undefined) ?? [0, 0];
  const box = [transform[4] ?? 0, transform[5] ?? 0, size[0] ?? 0, size[1] ?? 0];
  return page.evaluate(async ([x = 0, y = 0, w = 0, h = 0]) => {
    const hooks = window.chromavelTestHooks;
    if (hooks === undefined) throw new Error("no test hooks");
    const { width, rgba } = await hooks.capture({ kind: "export", scale: 1 });
    const out: number[] = [];
    for (let row = y + 4; row < y + h - 4; row += 1) {
      const at = (row * width + x + 4) * 4;
      out.push(...rgba.slice(at, at + (w - 8) * 4));
    }
    return out.join(",");
  }, box);
}

/** The color the canvas shows now at the center of image `id`. */
async function shown(page: Page, id: string): Promise<[number, number, number]> {
  const node = await props(page, id);
  const transform = (node.transform as number[] | undefined) ?? [1, 0, 0, 1, 0, 0];
  const size = (node.size as number[] | undefined) ?? [0, 0];
  const local = [
    (transform[4] ?? 0) + (size[0] ?? 0) / 2,
    (transform[5] ?? 0) + (size[1] ?? 0) / 2,
  ];
  return page.evaluate(async ([x = 0, y = 0]) => {
    const hooks = window.chromavelTestHooks;
    if (hooks === undefined) throw new Error("no test hooks");
    const artboard = hooks.stores().LayerTree.find((row) => row.kind === "artboard");
    if (artboard === undefined) throw new Error("no artboard");
    const frame = await hooks.query({ type: "GetNodeProps", id: artboard.id });
    if (frame.type !== "NodeProps") throw new Error("no artboard");
    const at = (frame.node.transform as number[] | undefined) ?? [1, 0, 0, 1, 0, 0];
    const { zoom, origin } = hooks.viewport();
    const canvas = document.querySelector("canvas");
    if (canvas === null) throw new Error("no canvas");
    const { width, height } = canvas.getBoundingClientRect();
    const image = await hooks.capture({
      kind: "screen",
      size: [Math.round(width), Math.round(height)],
      devicePixelRatio: 1,
      origin,
      zoom,
    });
    const sx = Math.round(((at[4] ?? 0) + x - origin[0]) * zoom);
    const sy = Math.round(((at[5] ?? 0) + y - origin[1]) * zoom);
    const index = (sy * image.width + sx) * 4;
    return [image.rgba[index] ?? 0, image.rgba[index + 1] ?? 0, image.rgba[index + 2] ?? 0] as [
      number,
      number,
      number,
    ];
  }, local);
}

const field = (page: Page, name: string) =>
  panel(page).getByRole("spinbutton", { name, exact: true });
const rangeOf = (page: Page, name: string) =>
  panel(page).getByRole("slider", { name, exact: true });
/** The visible track of the slider named `name`. */
const trackOf = (page: Page, name: string) =>
  panel(page)
    .locator("[class*=track]")
    .filter({ has: page.getByRole("slider", { name, exact: true }) });
const layerRow = (page: Page, name: RegExp) =>
  page.getByRole("treegrid", { name: "Layers" }).getByRole("row", { name });

test.describe("test-hooks build, the M4.2 panel", () => {
  test("t26 canonical order, one reset, Reset all and the layer badge", async ({ page }) => {
    only(true);
    await openDesign(page);
    const [a = "", b = ""] = await importImages(page, 2);
    const plain = await region(page, a);
    await expect(layerRow(page, /^photo-1[^,]*, image$/)).toBeVisible();
    // The reference: the second image with exposure alone.
    await select(page, [b]);
    await typeInto(field(page, "Exposure"), "1");
    await expect.poll(() => param(page, b, EXPOSURE, "stops")).toBe(1);
    const exposed = await region(page, b);
    expect(exposed).not.toBe(plain);

    await select(page, [a]);
    await typeInto(field(page, "Hue"), "90");
    await expect.poll(() => ids(page, a)).toEqual([HUE]);
    // The badge comes with the first changed value.
    await expect(layerRow(page, /^photo-1[^,]*, image, has adjustments$/)).toBeVisible();
    await typeInto(field(page, "Exposure"), "1");
    // Exposure goes before hue, in the canonical order (FR-21).
    await expect.poll(() => ids(page, a)).toEqual([EXPOSURE, HUE]);
    const both = await region(page, a);
    expect(both).not.toBe(exposed);

    // "Reset" on hue: its value is back, the exposure's pixels stay, and it is one step.
    await panel(page).getByRole("button", { name: "Reset Hue" }).click();
    await expect.poll(() => param(page, a, HUE, "degrees")).toBe(0);
    expect(await param(page, a, EXPOSURE, "stops")).toBe(1);
    await expect.poll(() => region(page, a)).toBe(exposed);
    await undo(page);
    await expect.poll(() => param(page, a, HUE, "degrees")).toBe(90);
    await expect.poll(() => region(page, a)).toBe(both);

    // "Reset all" gives the unadjusted image, and the badge goes.
    await panel(page).getByRole("button", { name: "Reset all" }).click();
    await expect.poll(() => region(page, a)).toBe(plain);
    expect(await param(page, a, EXPOSURE, "stops")).toBe(0);
    await expect(layerRow(page, /^photo-1[^,]*, image$/)).toBeVisible();
    await expect(panel(page).getByRole("button", { name: "Reset all" })).toHaveAttribute(
      "aria-disabled",
      "true",
    );
  });

  test("t26 holding the compare button or the key shows the original, with no step", async ({
    page,
  }) => {
    only(true);
    await openDesign(page);
    const [a = ""] = await importImages(page, 1);
    await expect.poll(() => shown(page, a).then((color) => near(color, RED))).toBe(true);
    await typeInto(field(page, "Exposure"), "2");
    await expect.poll(() => shown(page, a).then((color) => near(color, RED))).toBe(false);
    const adjusted = await shown(page, a);
    const label = await undoLabel(page);

    const compare = panel(page).getByRole("button", { name: "Hold to compare" });
    const box = await compare.boundingBox();
    if (box === null) throw new Error("no compare button");
    await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
    await page.mouse.down();
    await expect(compare).toHaveAttribute("aria-pressed", "true");
    await expect.poll(() => shown(page, a).then((color) => near(color, RED))).toBe(true);
    // Only the screen: an export still has the adjustment (TR-15).
    expect(near(await pixel(page, a), RED)).toBe(false);
    await page.mouse.up();
    await expect(compare).toHaveAttribute("aria-pressed", "false");
    await expect.poll(() => shown(page, a).then((color) => near(color, adjusted))).toBe(true);

    await page.keyboard.down("Backslash");
    await expect(compare).toHaveAttribute("aria-pressed", "true");
    await expect.poll(() => shown(page, a).then((color) => near(color, RED))).toBe(true);
    await page.keyboard.up("Backslash");
    await expect(compare).toHaveAttribute("aria-pressed", "false");
    await expect.poll(() => shown(page, a).then((color) => near(color, adjusted))).toBe(true);
    expect(await undoLabel(page)).toBe(label);
    expect(await param(page, a, EXPOSURE, "stops")).toBe(2);
  });

  test("t26 Escape during a slider drag restores it; a double-click on the thumb resets", async ({
    page,
  }) => {
    only(true);
    await openDesign(page);
    const [a = ""] = await importImages(page, 1);
    const label = await undoLabel(page);
    const box = await trackOf(page, "Exposure").boundingBox();
    if (box === null) throw new Error("no slider");
    const start = { x: box.x + box.width * 0.5, y: box.y + box.height / 2 };
    await drag(page, start, box.width * 0.3, async () => {
      await expect.poll(() => shown(page, a).then((color) => near(color, RED))).toBe(false);
      await page.keyboard.press("Escape");
    });
    await expect.poll(() => shown(page, a).then((color) => near(color, RED))).toBe(true);
    expect(await param(page, a, EXPOSURE, "stops")).toBe(0);
    expect(await undoLabel(page)).toBe(label);
    await expect(field(page, "Exposure")).toHaveValue("0");

    await typeInto(field(page, "Exposure"), "1.5");
    await expect.poll(() => param(page, a, EXPOSURE, "stops")).toBe(1.5);
    await trackOf(page, "Exposure").locator("[class*=thumb]").dblclick();
    await expect.poll(() => param(page, a, EXPOSURE, "stops")).toBe(0);
    // One step: one undo gives the typed value, a second the start.
    await undo(page);
    await expect.poll(() => param(page, a, EXPOSURE, "stops")).toBe(1.5);
    await undo(page);
    await expect.poll(() => param(page, a, EXPOSURE, "stops")).toBe(0);
    expect(await undoLabel(page)).toBe(label);
  });

  test("t26 two images with different values: Mixed, the indicator, one change for both", async ({
    page,
  }) => {
    only(true);
    await openDesign(page);
    const [a = "", b = ""] = await importImages(page, 2);
    await typeInto(field(page, "Exposure"), "1");
    await expect.poll(() => param(page, a, EXPOSURE, "stops")).toBe(1);
    await select(page, [a, b]);
    await expect(field(page, "Exposure")).toHaveAttribute("placeholder", "Mixed");
    await expect(rangeOf(page, "Exposure")).toHaveAccessibleDescription(/Changed from default/);
    await expect(rangeOf(page, "Hue")).not.toHaveAccessibleDescription(/Changed from default/);
    await rangeOf(page, "Exposure").focus();
    await page.keyboard.press("End");
    await expect.poll(() => param(page, a, EXPOSURE, "stops")).toBe(5);
    await expect.poll(() => param(page, b, EXPOSURE, "stops")).toBe(5);
    await expect(field(page, "Exposure")).toHaveValue("5");
  });

  test("t26 an unknown adjustment is listed and removed as one step", async ({ page }) => {
    only(true);
    await page.setViewportSize({ width: 1280, height: 800 });
    await page.addInitScript(withoutPickers);
    await openFile(page, { name: "glow.chromavel", buffer: await withGlow() });
    await hooksReady(page);
    await expect(
      page.getByText(
        "It contains content from a newer version of Chromavel, which is kept but not shown.",
      ),
    ).toBeVisible();
    const unknown = () =>
      page.evaluate(() => window.chromavelTestHooks?.stores().DocumentInfo?.unknownAdjustments);
    await expect.poll(unknown).toEqual([GLOW]);
    await select(page, [FIXTURE_IMAGE]);
    const list = panel(page).getByRole("list", { name: "Unavailable adjustments" });
    await expect(list.getByText("Unavailable adjustment", { exact: true })).toBeVisible();
    await expect(list.getByText(GLOW)).toBeVisible();
    await expect(layerRow(page, /^Gradient.*, has adjustments$/)).toBeVisible();

    await list.getByRole("button", { name: `Remove unavailable adjustment ${GLOW}` }).click();
    await expect.poll(() => ids(page, FIXTURE_IMAGE)).toEqual([EXPOSURE, HUE]);
    await expect(list).toHaveCount(0);
    await expect.poll(unknown).toEqual([]);
    await undo(page);
    await expect.poll(() => ids(page, FIXTURE_IMAGE)).toEqual([EXPOSURE, GLOW, HUE]);
    await expect.poll(unknown).toEqual([GLOW]);
    await expect(list.getByText(GLOW)).toBeVisible();
  });
});

const GLOW = "vendor.filter.glow";

/** The fixture with `vendor.filter.glow` between two basic adjustments on its image. */
async function withGlow(): Promise<Buffer> {
  const entries = zipEntries(await readFile(FIXTURE));
  const document = JSON.parse(entries.get("document.json")?.toString("utf8") ?? "{}") as unknown;
  const visit = (value: unknown): void => {
    if (Array.isArray(value)) {
      value.forEach(visit);
    } else if (value !== null && typeof value === "object") {
      const node = value as Json;
      if (node.id === FIXTURE_IMAGE && node.kind === "image") {
        node.adjustments = [
          { id: EXPOSURE, params: { stops: 1 } },
          { id: GLOW, params: { radius: 3 } },
          { id: HUE, params: { degrees: 30 } },
        ];
      }
      Object.values(node).forEach(visit);
    }
  };
  visit(document);
  entries.set("document.json", Buffer.from(JSON.stringify(document)));
  return writeZip(entries);
}
