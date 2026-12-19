// SPEC-EDT-004 in the browser, against the test-hooks build. T-12: each creation tool from
// the rail or its shortcut draws on the canvas through the engine; the new node is selected
// and the select tool is back; Enter places at the canvas center; one undo step each. T-14:
// keyboard-only creation with the shortcuts, Enter and the tool lock, and axe on the editor
// with a creation tool active. T-13: images dropped in a cascade inside the artboard and
// selected, an unsupported file's message, the picker, paste, and the busy indicator.
import { expect, type Page, test } from "./fixtures";
import { expectNoAxeViolations, newDesign } from "./shell";

interface Row {
  id: string;
  name: string;
  kind: string;
}

async function open(page: Page): Promise<{ x: number; y: number }> {
  await page.setViewportSize({ width: 1280, height: 800 });
  await newDesign(page);
  await page.waitForFunction(() => {
    const viewport = window.chromavelTestHooks?.viewport();
    return viewport !== undefined && viewport.canvasSize[0] > 0 && viewport.zoom !== 1;
  });
  const box = await page.getByRole("application", { name: "Canvas" }).boundingBox();
  if (box === null) throw new Error("no canvas");
  // The canvas center, inside the new design's artboard.
  return { x: box.x + box.width / 2, y: box.y + box.height / 2 };
}

async function rows(page: Page): Promise<Row[]> {
  return page.evaluate(() =>
    (window.chromavelTestHooks?.stores().LayerTree ?? []).map((row) => ({
      id: row.id,
      name: row.name,
      kind: row.kind,
    })),
  );
}

async function selected(page: Page): Promise<string[]> {
  return page.evaluate(() => window.chromavelTestHooks?.stores().Selection.ids ?? []);
}

/** The name of the single selected node, or "" while not exactly one node is selected; poll it. */
async function selectedName(page: Page): Promise<string> {
  const ids = await selected(page);
  if (ids.length !== 1) return "";
  const [id] = ids;
  return (await rows(page)).find((row) => row.id === id)?.name ?? "";
}

async function drag(page: Page, from: [number, number], to: [number, number]): Promise<void> {
  await page.mouse.move(from[0], from[1]);
  await page.mouse.down();
  await page.mouse.move(to[0], to[1], { steps: 6 });
  await page.mouse.up();
}

test("t12 each creation tool draws, selects the new node and returns to select", async ({
  page,
}) => {
  const { x, y } = await open(page);
  const rail = page.getByRole("toolbar", { name: "Tools" });
  const select = rail.getByRole("button", { name: "Select" });
  const tools: [string, string][] = [
    ["Rectangle", "r"],
    ["Ellipse", "o"],
    ["Line", "l"],
    ["Polygon", "y"],
    ["Star", "Shift+Y"],
    ["Text", "t"],
  ];
  let count = (await rows(page)).length;
  for (const [index, [name, key]] of tools.entries()) {
    // Alternately from the rail and by the shortcut.
    if (index % 2 === 0) await rail.getByRole("button", { name, exact: true }).click();
    else {
      await page.getByRole("application", { name: "Canvas" }).focus();
      await page.keyboard.press(key);
    }
    await expect(rail.getByRole("button", { name, exact: true })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
    const offset = index * 12 - 30;
    await drag(page, [x - 60 + offset, y - 60 + offset], [x + offset, y + offset]);
    await expect.poll(() => selectedName(page)).toBe(`${name} 1`);
    await expect(select).toHaveAttribute("aria-pressed", "true");
    count += 1;
    await expect.poll(async () => (await rows(page)).length).toBe(count);
  }

  // The placed text box is empty and edited at once (SPEC-TYP-002 FR-6), and an empty box
  // is removed when editing ends; typing arrives with the text-input proxy (T-0209), so the
  // test gives it content by command.
  const [text] = await selected(page);
  if (text === undefined) throw new Error("no text selected");
  await page.evaluate(
    (id) =>
      window.chromavelTestHooks?.dispatch({ type: "EditText", id, range: [0, 0], insert: "Text" }),
    text,
  );

  // Enter places at the canvas center; Undo removes it in one step.
  await page.getByRole("application", { name: "Canvas" }).focus();
  await page.keyboard.press("r");
  await page.keyboard.press("Enter");
  await expect.poll(() => selectedName(page)).toBe("Rectangle 2");
  await expect.poll(async () => (await rows(page)).length).toBe(count + 1);
  await page.evaluate(() => window.chromavelTestHooks?.dispatch({ type: "Undo" }));
  await expect.poll(async () => (await rows(page)).length).toBe(count);
  await expect.poll(() => selectedName(page)).toBe("Text 1");
});

test("t14 keyboard-only creation with the tool lock, and axe with a creation tool", async ({
  page,
  browserName,
}) => {
  await open(page);
  const rail = page.getByRole("toolbar", { name: "Tools" });
  const canvas = page.getByRole("application", { name: "Canvas" });
  const lock = rail.getByRole("button", { name: "Keep tool active" });
  const before = (await rows(page)).length;

  // The lock by keyboard: focus it in the rail and press Space.
  await lock.focus();
  await page.keyboard.press("Space");
  await expect(lock).toHaveAttribute("aria-pressed", "true");

  await canvas.focus();
  await page.keyboard.press("o");
  await page.keyboard.press("Enter");
  await page.keyboard.press("Enter");
  await expect.poll(async () => (await rows(page)).length).toBe(before + 2);
  const ellipse = rail.getByRole("button", { name: "Ellipse", exact: true });
  await expect(ellipse).toHaveAttribute("aria-pressed", "true");
  await expect.poll(() => selectedName(page)).toBe("Ellipse 2");

  // A full axe run on the editor crashes Firefox's content process (TD-28).
  if (browserName !== "firefox") {
    await expectNoAxeViolations(page, "editor with a creation tool");
  }

  // Escape returns to select; without the lock, the tool returns after one creation.
  await canvas.focus();
  await page.keyboard.press("Escape");
  await expect(rail.getByRole("button", { name: "Select" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  await lock.focus();
  await page.keyboard.press("Space");
  await expect(lock).toHaveAttribute("aria-pressed", "false");
  await canvas.focus();
  await page.keyboard.press("t");
  await page.keyboard.press("Enter");
  await expect.poll(() => selectedName(page)).toBe("Text 1");
  await expect(rail.getByRole("button", { name: "Select" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
});

interface FileSpec {
  name: string;
  type: string;
  /** A PNG of this size, filled; absent: the text "hello". */
  size?: [number, number];
}

/** The files' bytes, made in the page (PNG through an `OffscreenCanvas`). */
async function fileBytes(page: Page, specs: FileSpec[]): Promise<number[][]> {
  return page.evaluate(async (specs) => {
    const bytes: number[][] = [];
    for (const spec of specs) {
      if (spec.size === undefined) {
        bytes.push(Array.from(new TextEncoder().encode("hello")));
        continue;
      }
      const canvas = new OffscreenCanvas(spec.size[0], spec.size[1]);
      const context = canvas.getContext("2d");
      if (context === null) throw new Error("no 2D context");
      context.fillStyle = "#3366cc";
      context.fillRect(0, 0, spec.size[0], spec.size[1]);
      const blob = await canvas.convertToBlob({ type: "image/png" });
      bytes.push(Array.from(new Uint8Array(await blob.arrayBuffer())));
    }
    return bytes;
  }, specs);
}

/** A `DataTransfer` in the page holding the files. */
async function transfer(page: Page, specs: FileSpec[]) {
  const bytes = await fileBytes(page, specs);
  return page.evaluateHandle(
    ({ specs, bytes }) => {
      const data = new DataTransfer();
      specs.forEach((spec, index) => {
        data.items.add(
          new File([new Uint8Array(bytes[index] ?? [])], spec.name, { type: spec.type }),
        );
      });
      return data;
    },
    { specs, bytes },
  );
}

/** Page bounds of node `id`, by selecting it. */
async function boundsOf(page: Page, id: string): Promise<[number, number, number, number]> {
  return page.evaluate(async (id) => {
    const hooks = window.chromavelTestHooks;
    if (hooks === undefined) throw new Error("no test hooks");
    await hooks.dispatch({ type: "Select", ids: [id], mode: "Replace" });
    const bounds = hooks.stores().Selection.bounds;
    if (bounds === null) throw new Error("no bounds");
    return [bounds.x, bounds.y, bounds.width, bounds.height] as [number, number, number, number];
  }, id);
}

async function images(page: Page): Promise<Row[]> {
  return (await rows(page)).filter((row) => row.kind === "image");
}

test("t13 images dropped, picked and pasted are placed; failures and the busy state show", async ({
  page,
  browserName,
}) => {
  // Placed images are stored in OPFS, which WebKit's ephemeral sessions lack (KL-22,
  // `assets.spec.ts`); Safari's regular windows are part of the manual check, T-0096.
  test.skip(browserName === "webkit", "no OPFS in WebKit's ephemeral sessions (KL-22)");
  const { x, y } = await open(page);
  const canvas = page.getByRole("application", { name: "Canvas" });
  const box = await canvas.boundingBox();
  if (box === null) throw new Error("no canvas");
  const artboard = (await rows(page)).find((row) => row.kind === "artboard");
  if (artboard === undefined) throw new Error("no artboard");
  const artboardBounds = await boundsOf(page, artboard.id);
  await page.evaluate(() =>
    window.chromavelTestHooks?.dispatch({ type: "Select", ids: [], mode: "Replace" }),
  );

  // Two images and a text file dropped at a point inside the artboard: the images are
  // placed in a cascade, centered at the point and 24 CSS px further; the last is selected;
  // the text file gets a message naming it.
  const drop = await transfer(page, [
    { name: "first.png", type: "image/png", size: [40, 30] },
    { name: "notes.txt", type: "text/plain" },
    { name: "second.png", type: "image/png", size: [40, 30] },
  ]);
  const at = { clientX: x - 30, clientY: y - 20 };
  await canvas.dispatchEvent("dragover", { dataTransfer: drop, ...at });
  await canvas.dispatchEvent("drop", { dataTransfer: drop, ...at });
  await expect(
    page.getByText("notes.txt could not be placed: it is not a supported image type."),
  ).toBeVisible();
  await expect.poll(async () => (await images(page)).length).toBe(2);
  await expect.poll(() => selectedName(page)).toBe("second");
  const placed = await images(page);
  const first = placed.find((row) => row.name === "first");
  const second = placed.find((row) => row.name === "second");
  if (first === undefined || second === undefined) throw new Error("no images");
  const zoom = await page.evaluate(() => window.chromavelTestHooks?.viewport().zoom ?? 1);
  const [ax, ay, aw, ah] = await boundsOf(page, first.id);
  const [bx, by] = await boundsOf(page, second.id);
  // The text file between them took a place in the cascade: positions are fixed when the
  // files are submitted, before any fails.
  expect(bx - ax).toBeCloseTo(48 / zoom, 3);
  expect(by - ay).toBeCloseTo(48 / zoom, 3);
  const [artX, artY, artW, artH] = artboardBounds;
  expect(ax).toBeGreaterThanOrEqual(artX);
  expect(ay).toBeGreaterThanOrEqual(artY);
  expect(ax + aw).toBeLessThanOrEqual(artX + artW);
  expect(ay + ah).toBeLessThanOrEqual(artY + artH);
  // Centered at the drop point.
  const [originX, originY] = await page.evaluate(
    () => window.chromavelTestHooks?.viewport().origin ?? [0, 0],
  );
  expect(ax + aw / 2).toBeCloseTo(originX + (at.clientX - box.x) / zoom, 1);
  expect(ay + ah / 2).toBeCloseTo(originY + (at.clientY - box.y) / zoom, 1);

  // The picker, from the rail's Image item.
  const [picked] = await fileBytes(page, [
    { name: "picked.png", type: "image/png", size: [20, 20] },
  ]);
  const chooser = page.waitForEvent("filechooser");
  await page
    .getByRole("toolbar", { name: "Tools" })
    .getByRole("button", { name: "Place image…" })
    .click();
  await (
    await chooser
  ).setFiles({
    name: "picked.png",
    mimeType: "image/png",
    buffer: Buffer.from(picked ?? []),
  });
  await expect.poll(() => selectedName(page)).toBe("picked");

  // Paste on the canvas. Only Chromium hands a script-made clipboard's files to the page;
  // the other browsers' paste is covered by the unit tests (T-11).
  const expected = browserName === "chromium" ? 5 : 4;
  if (browserName === "chromium") {
    await canvas.focus();
    const paste = await transfer(page, [{ name: "pasted.png", type: "image/png", size: [20, 20] }]);
    await canvas.evaluate((element, data) => {
      element.dispatchEvent(new ClipboardEvent("paste", { clipboardData: data, bubbles: true }));
    }, paste);
    await expect.poll(() => selectedName(page)).toBe("pasted");
  }

  // A large image takes longer than 300 ms: the status bar says so, then it is placed
  // downscaled, with a message.
  const large = await transfer(page, [
    { name: "large.png", type: "image/png", size: [9000, 2000] },
  ]);
  await canvas.dispatchEvent("drop", { dataTransfer: large, ...at });
  await expect(page.getByTestId("placing-status")).toHaveText("Placing images…");
  await expect.poll(() => selectedName(page), { timeout: 30_000 }).toBe("large");
  await expect(page.getByTestId("placing-status")).toHaveText("");
  await expect(page.getByText(/An image of 9,000 × 2,000 pixels is shown at/)).toBeVisible();
  expect((await images(page)).length).toBe(expected);
});
