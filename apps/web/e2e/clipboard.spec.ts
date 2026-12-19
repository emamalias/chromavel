// SPEC-EDT-008 in the browser, against the test-hooks build. T-21: copy and paste in one
// design through the real system clipboard (Chromium) or the internal clipboard (Firefox);
// cut and paste, paste in place and "Paste" from the Edit menu; what the system clipboard
// holds; two designs in two pages of one browser context. T-22: content from other
// applications, the empty clipboard, a damaged carrier, a paste into a number field and
// into an edited text, and the copy time for 500 nodes (TR-1, Chromium).
import { expect, type Page, test } from "./fixtures";
import { newDesign } from "./shell";

type Json = Record<string, unknown>;

const GREY: [number, number, number, number] = [0.85, 0.85, 0.85, 1];

async function open(page: Page): Promise<void> {
  await page.setViewportSize({ width: 1280, height: 800 });
  await newDesign(page);
  await page.waitForFunction(() => {
    const viewport = window.chromavelTestHooks?.viewport();
    return viewport !== undefined && viewport.canvasSize[0] > 0 && viewport.zoom !== 1;
  });
}

function rect(name: string, x: number, y: number, w = 100, h = 80): Json {
  return {
    name,
    kind: "shape",
    geometry: { type: "rectangle", corner_radii: [0, 0, 0, 0] },
    size: [w, h],
    transform: [1, 0, 0, 1, x, y],
    fill: { type: "solid", color: GREY },
  };
}

function text(name: string, x: number, y: number, content: string): Json {
  return {
    name,
    transform: [1, 0, 0, 1, x, y],
    kind: "text",
    content,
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
}

/** Inserts nodes in the artboard and selects them. */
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

async function node(page: Page, id: string): Promise<Json> {
  return page.evaluate(async (target) => {
    const result = await window.chromavelTestHooks?.query({ type: "GetNodeProps", id: target });
    if (result?.type !== "NodeProps") throw new Error("no node");
    return result.node;
  }, id);
}

async function selection(page: Page): Promise<string[]> {
  return page.evaluate(() => [...(window.chromavelTestHooks?.stores().Selection.ids ?? [])]);
}

async function layerCount(page: Page): Promise<number> {
  return page.evaluate(() => window.chromavelTestHooks?.stores().LayerTree.length ?? 0);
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

const canvas = (page: Page) => page.getByRole("application", { name: "Canvas" });
const region = (page: Page) =>
  page.getByRole("main", { name: "Canvas" }).locator("[aria-live=polite]");

/** The translation of a node, its transform's last two entries. */
async function offset(page: Page, id: string): Promise<[number, number]> {
  const transform = (await node(page, id)).transform as number[];
  return [transform[4] ?? NaN, transform[5] ?? NaN];
}

test.beforeEach(async ({ context, browserName }) => {
  if (browserName === "chromium") {
    await context.grantPermissions(["clipboard-read", "clipboard-write"]);
  }
});

test("t21 copy and paste in one design: offset copies with new IDs, one undo", async ({ page }) => {
  await open(page);
  const ids = await insert(page, [
    rect("A", 40, 40),
    rect("B", 200, 60),
    text("Words", 60, 200, "Hello"),
  ]);
  const before = await capture(page);
  const count = await layerCount(page);
  await canvas(page).focus();
  await page.keyboard.press("ControlOrMeta+c");
  await expect(region(page)).toHaveText("Copied 3 layers");
  await page.keyboard.press("ControlOrMeta+v");
  await expect(region(page)).toHaveText("Pasted 3 layers");
  const copies = await selection(page);
  expect(copies).toHaveLength(3);
  for (const copy of copies) expect(ids).not.toContain(copy);
  const originals = await Promise.all(ids.map((id) => offset(page, id)));
  const pasted = await Promise.all(copies.map((id) => offset(page, id)));
  pasted.forEach(([x, y], index) => {
    expect(x).toBe((originals[index]?.[0] ?? NaN) + 16);
    expect(y).toBe((originals[index]?.[1] ?? NaN) + 16);
  });
  expect((await node(page, copies[2] ?? "")).content).toBe("Hello");
  await expect.poll(() => capture(page)).not.toBe(before);
  await page.keyboard.press("ControlOrMeta+z");
  await expect.poll(() => layerCount(page)).toBe(count);
  await expect.poll(() => capture(page)).toBe(before);
});

test("t21 cut and paste at the same place; paste in place", async ({ page }) => {
  await open(page);
  const ids = await insert(page, [rect("A", 40, 40), rect("B", 200, 60)]);
  const places = await Promise.all(ids.map((id) => offset(page, id)));
  const count = await layerCount(page);
  await canvas(page).focus();
  await page.keyboard.press("ControlOrMeta+x");
  await expect(region(page)).toHaveText("Cut 2 layers");
  await expect.poll(() => layerCount(page)).toBe(count - 2);
  await page.keyboard.press("ControlOrMeta+v");
  await expect(region(page)).toHaveText("Pasted 2 layers");
  const pasted = await selection(page);
  expect(await Promise.all(pasted.map((id) => offset(page, id)))).toEqual(places);

  // Paste in place, with the cut nodes' copies still there: no offset.
  await page.keyboard.press("ControlOrMeta+Shift+v");
  await expect.poll(() => layerCount(page)).toBe(count + 2);
  const inPlace = await selection(page);
  for (const id of inPlace) expect(pasted).not.toContain(id);
  expect(await Promise.all(inPlace.map((id) => offset(page, id)))).toEqual(places);
});

test("t21 Paste from the Edit menu", async ({ page }) => {
  await open(page);
  const [id = ""] = await insert(page, [rect("A", 40, 40)]);
  await canvas(page).focus();
  await page.keyboard.press("ControlOrMeta+c");
  await expect(region(page)).toHaveText("Copied layer");
  const count = await layerCount(page);
  const menus = page.getByRole("toolbar", { name: "Menus" });
  await menus.getByRole("button", { name: "Edit" }).click();
  await page.getByRole("menuitem", { name: "Paste", exact: true }).click();
  await expect.poll(() => layerCount(page)).toBe(count + 1);
  const [copy = ""] = await selection(page);
  expect(copy).not.toBe(id);
  const [x, y] = await offset(page, id);
  expect(await offset(page, copy)).toEqual([x + 16, y + 16]);
});

test("t21 the system clipboard holds the carrier, plain text and a picture", async ({
  page,
  browserName,
}) => {
  test.skip(browserName !== "chromium", "only Chromium lets the test read the clipboard");
  await open(page);
  await insert(page, [rect("A", 40, 40), text("Words", 60, 200, "Hello")]);
  await canvas(page).focus();
  await page.keyboard.press("ControlOrMeta+c");
  await expect(region(page)).toHaveText("Copied 2 layers");
  const held = await page.evaluate(async () => {
    const [item] = await navigator.clipboard.read();
    if (item === undefined) throw new Error("empty clipboard");
    const html = await (await item.getType("text/html")).text();
    const plain = await (await item.getType("text/plain")).text();
    const png = await item.getType("image/png");
    const bitmap = await createImageBitmap(png);
    const surface = new OffscreenCanvas(bitmap.width, bitmap.height);
    const context = surface.getContext("2d");
    if (context === null) throw new Error("no 2D context");
    context.drawImage(bitmap, 0, 0);
    const pixels = context.getImageData(0, 0, bitmap.width, bitmap.height).data;
    let opaque = 0;
    for (let index = 3; index < pixels.length; index += 4) if ((pixels[index] ?? 0) > 0) opaque++;
    return {
      types: [...item.types].sort(),
      html,
      plain,
      opaque,
      size: [bitmap.width, bitmap.height],
    };
  });
  expect(held.types).toEqual(["image/png", "text/html", "text/plain"]);
  expect(held.html).toContain("data-chromavel-fragment=");
  expect(held.plain).toContain("Hello");
  expect(held.opaque).toBeGreaterThan(0);
});

/** PNG bytes of a `size` square in blue, made in the page. */
async function pngBytes(page: Page, size = 40): Promise<number[]> {
  return page.evaluate(async (side) => {
    const surface = new OffscreenCanvas(side, side);
    const context = surface.getContext("2d");
    if (context === null) throw new Error("no 2D context");
    context.fillStyle = "#3366cc";
    context.fillRect(0, 0, side, side);
    const blob = await surface.convertToBlob({ type: "image/png" });
    return Array.from(new Uint8Array(await blob.arrayBuffer()));
  }, size);
}

test("t21 two designs: an image and a shape copied in one page and pasted in another", async ({
  page,
  context,
  browserName,
}) => {
  test.skip(browserName !== "chromium", "only Chromium carries the system clipboard between pages");
  await open(page);
  const bytes = await pngBytes(page);
  const image = await page.evaluate(async (data) => {
    const hooks = window.chromavelTestHooks;
    if (hooks === undefined) throw new Error("no test hooks");
    const outcome = await hooks.dispatch({
      type: "ImportImage",
      bytes: new Uint8Array(data),
      name: "blue.png",
    });
    return outcome.created[0] ?? "";
  }, bytes);
  const [shape = ""] = await insert(page, [rect("A", 300, 300)]);
  await page.evaluate(
    (ids) => window.chromavelTestHooks?.dispatch({ type: "Select", ids, mode: "Replace" }),
    [image, shape],
  );
  const asset = (await node(page, image)).asset;
  expect(asset).toBeTruthy();
  await canvas(page).focus();
  await page.keyboard.press("ControlOrMeta+c");
  await expect(region(page)).toHaveText("Copied 2 layers");

  const second = await context.newPage();
  await open(second);
  const blank = await capture(second);
  const count = await layerCount(second);
  await canvas(second).focus();
  await second.keyboard.press("ControlOrMeta+v");
  await expect(region(second)).toHaveText("Pasted 2 layers");
  expect(await layerCount(second)).toBe(count + 2);
  const pasted = await Promise.all((await selection(second)).map((id) => node(second, id)));
  expect(pasted.map((props) => props.kind).sort()).toEqual(["image", "shape"]);
  expect(pasted.find((props) => props.kind === "image")?.asset).toEqual(asset);
  await expect.poll(() => capture(second)).not.toBe(blank);
});

/** Writes one clipboard item, as another application would (Chromium only). */
async function writeClipboard(page: Page, items: Record<string, string | number[]>): Promise<void> {
  await page.evaluate(async (entries) => {
    const blobs: Record<string, Blob> = {};
    for (const [type, value] of Object.entries(entries)) {
      blobs[type] = new Blob([typeof value === "string" ? value : new Uint8Array(value)], { type });
    }
    await navigator.clipboard.write([new ClipboardItem(blobs)]);
  }, items);
}

async function lastSelected(page: Page): Promise<Json> {
  const [id = ""] = await selection(page);
  return node(page, id);
}

test.describe("t22 from other applications", () => {
  test.skip(
    ({ browserName }) => browserName !== "chromium",
    "only Chromium lets a test write the system clipboard; the unit tests (T-16) cover the rest",
  );

  test("a PNG creates an image node, plain text a text node", async ({ page }) => {
    await open(page);
    const count = await layerCount(page);
    await writeClipboard(page, { "image/png": await pngBytes(page) });
    await canvas(page).focus();
    await page.keyboard.press("ControlOrMeta+v");
    await expect.poll(() => layerCount(page)).toBe(count + 1);
    expect((await lastSelected(page)).kind).toBe("image");

    await writeClipboard(page, { "text/plain": "From another application" });
    await canvas(page).focus();
    await page.keyboard.press("ControlOrMeta+v");
    await expect(region(page)).toHaveText("Pasted text");
    await expect.poll(() => layerCount(page)).toBe(count + 2);
    const pasted = await lastSelected(page);
    expect(pasted.kind).toBe("text");
    expect(pasted.content).toBe("From another application");
  });

  test("HTML with a script is never interpreted: its plain text is pasted", async ({ page }) => {
    await open(page);
    const messages: string[] = [];
    page.on("console", (message) => messages.push(message.text()));
    page.on("dialog", (dialog) => {
      messages.push(`dialog: ${dialog.message()}`);
      void dialog.dismiss();
    });
    // Every element added to the page from here on that the pasted HTML holds.
    await page.evaluate(() => {
      const added: string[] = [];
      (window as { added?: string[] }).added = added;
      new MutationObserver((records) => {
        for (const record of records) {
          for (const item of record.addedNodes) {
            if (!(item instanceof Element)) continue;
            for (const element of [item, ...item.querySelectorAll("*")]) {
              if (["SCRIPT", "IMG", "P"].includes(element.tagName)) added.push(element.tagName);
            }
          }
        }
      }).observe(document, { childList: true, subtree: true });
    });
    await writeClipboard(page, {
      "text/html":
        '<p>Safe words</p><script>window.pwned = 1; alert("script")</script><img src="x" onerror="window.pwned = 2; console.log(\'image\')">',
      "text/plain": "Safe words",
    });
    await canvas(page).focus();
    await page.keyboard.press("ControlOrMeta+v");
    await expect(region(page)).toHaveText("Pasted text");
    expect((await lastSelected(page)).content).toBe("Safe words");
    await page.waitForTimeout(200);
    expect(await page.evaluate(() => (window as { pwned?: number }).pwned)).toBeUndefined();
    expect(messages).toEqual([]);
    expect(await page.evaluate(() => (window as { added?: string[] }).added)).toEqual([]);
  });

  test("an empty clipboard says so; a damaged carrier shows its error and changes nothing", async ({
    page,
  }) => {
    await open(page);
    await insert(page, [rect("A", 40, 40)]);
    const count = await layerCount(page);
    await writeClipboard(page, { "text/plain": "" });
    await canvas(page).focus();
    await page.keyboard.press("ControlOrMeta+v");
    await expect(page.getByText("Nothing to paste.")).toBeVisible();
    expect(await layerCount(page)).toBe(count);

    await writeClipboard(page, { "text/html": '<div data-chromavel-fragment="AAAA"></div>' });
    await canvas(page).focus();
    await page.keyboard.press("ControlOrMeta+v");
    await expect(page.getByText("The copied content could not be read.")).toBeVisible();
    expect(await layerCount(page)).toBe(count);
  });

  test("in a number field and while a text is edited, the paste goes to the text", async ({
    page,
  }) => {
    await open(page);
    const [id = ""] = await insert(page, [text("Words", 60, 200, "Hello")]);
    const count = await layerCount(page);
    await writeClipboard(page, { "text/plain": "42" });
    const x = page
      .getByRole("complementary", { name: "Properties" })
      .getByRole("spinbutton", { name: "X position", exact: true });
    await x.focus();
    await page.keyboard.press("ControlOrMeta+a");
    await page.keyboard.press("ControlOrMeta+v");
    await expect(x).toHaveValue("42");
    await page.keyboard.press("Escape");
    expect(await layerCount(page)).toBe(count);

    await writeClipboard(page, { "text/plain": " there" });
    await page.evaluate(
      (target) =>
        window.chromavelTestHooks?.dispatch({ type: "BeginTextEdit", id: target, range: [5, 5] }),
      id,
    );
    await expect(page.getByRole("textbox", { name: /^Text of / })).toBeFocused();
    await page.keyboard.press("ControlOrMeta+v");
    await expect.poll(async () => (await node(page, id)).content).toBe("Hello there");
    expect(await layerCount(page)).toBe(count);
  });
});

test("t22 copying 500 nodes: from Copy to the representations ready (TR-1)", async ({
  page,
  browserName,
}, testInfo) => {
  test.skip(browserName !== "chromium", "TR-1's browser time is measured in Chromium");
  test.setTimeout(180_000);
  await open(page);
  const bytes = await pngBytes(page, 16);
  // 439 rectangles, 40 texts, an image and 20 groups (of 40 of those leaves): 500 nodes,
  // 460 of them selected roots.
  await page.evaluate(async (png) => {
    const hooks = window.chromavelTestHooks;
    if (hooks === undefined) throw new Error("no test hooks");
    const artboard = hooks.stores().LayerTree.find((row) => row.kind === "artboard");
    if (artboard === undefined) throw new Error("no artboard");
    const leaf = async (n: number) => {
      const isText = n % 11 === 10;
      const transform = [1, 0, 0, 1, (n % 30) * 24, Math.floor(n / 30) * 24];
      const outcome = await hooks.dispatch({
        type: "InsertNode",
        node: (isText
          ? {
              name: `T${String(n)}`,
              kind: "text",
              transform,
              content: `Text ${String(n)}`,
              style: {
                family: "Inter",
                weight: 400,
                italic: false,
                size: 12,
                fill: { type: "solid", color: [0, 0, 0, 1] },
              },
              box: { mode: "auto_width" },
              align: "start",
            }
          : {
              name: `R${String(n)}`,
              kind: "shape",
              geometry: { type: "rectangle", corner_radii: [0, 0, 0, 0] },
              size: [16, 16],
              transform,
              fill: { type: "solid", color: [0.2, 0.4, 0.8, 1] },
            }) as never,
        parent: { node: artboard.id },
      });
      return outcome.created[0] ?? "";
    };
    const ids: string[] = [];
    for (let n = 0; n < 479; n += 1) ids.push(await leaf(n));
    for (let g = 0; g < 20; g += 1) {
      await hooks.dispatch({ type: "Group", ids: ids.slice(g * 2, g * 2 + 2), name: "Group" });
    }
    await hooks.dispatch({ type: "ImportImage", bytes: new Uint8Array(png), name: "image.png" });
    await hooks.dispatch({ type: "SelectAll" });
  }, bytes);
  await expect
    .poll(() => page.evaluate(() => window.chromavelTestHooks?.stores().Selection.ids.length))
    .toBe(460);

  // The time from the key to the carrier and the plain text being ready to write.
  await page.evaluate(() => {
    const state = { start: 0, times: [] as number[], longTasks: [] as number[] };
    (window as { copyTiming?: typeof state }).copyTiming = state;
    window.addEventListener("keydown", () => (state.start = performance.now()), { capture: true });
    const write = navigator.clipboard.write.bind(navigator.clipboard);
    navigator.clipboard.write = async (items) => {
      const [item] = items;
      if (item !== undefined) {
        await Promise.all([item.getType("text/html"), item.getType("text/plain")]);
        state.times.push(performance.now() - state.start);
      }
      return write(items);
    };
    new PerformanceObserver((list) => {
      for (const entry of list.getEntries()) state.longTasks.push(entry.duration);
    }).observe({ type: "longtask" });
  });
  await canvas(page).focus();
  for (let run = 1; run <= 10; run += 1) {
    await page.keyboard.press("ControlOrMeta+c");
    await expect(region(page)).toHaveText("Copied 460 layers");
    await expect
      .poll(() =>
        page.evaluate(
          () => (window as { copyTiming?: { times: number[] } }).copyTiming?.times.length,
        ),
      )
      .toBe(run);
    await page.evaluate(() => window.chromavelTestHooks?.dispatch({ type: "SelectAll" }));
  }
  const result = await page.evaluate(() => {
    const state = (window as { copyTiming?: { times: number[]; longTasks: number[] } }).copyTiming;
    const times = [...(state?.times ?? [])].sort((x, y) => x - y);
    return {
      median: times[Math.floor(times.length / 2)] ?? NaN,
      longest: Math.max(0, ...(state?.longTasks ?? [])),
    };
  });
  console.log(
    `${testInfo.project.name}: 500 nodes, Copy to representations ready median ${result.median.toFixed(1)} ms; longest main-thread task ${result.longest.toFixed(0)} ms (TR-1: 100 ms, 50 ms)`,
  );
  await testInfo.attach("copy-timing.json", {
    body: JSON.stringify({ browser: testInfo.project.name, ...result }),
    contentType: "application/json",
  });
  // On CI the time is reported, not held (TR-1).
  if (process.env.CI === undefined) expect(result.median).toBeLessThanOrEqual(100);
  expect(result.longest).toBeLessThanOrEqual(50);
});
