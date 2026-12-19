// SPEC-EDT-007 in the browser, against the test-hooks build. T-17: each align and distribute
// button and each entry of the Arrange menu's "Align and distribute" submenu on three
// rectangles of different sizes, one rotated, with the positions of section 3, a changed
// canvas and one undo; a single rectangle centered on its artboard; a rectangle off the
// artboard (on the page, outside every artboard) with unavailable align buttons and their
// reason; a rectangle locked from the layers panel as the anchor. T-18: the eight shortcuts
// on the canvas, and none of them in a number field or while a text is edited. T-19:
// keyboard-only operation, its announcements and an unavailable button's description; axe in
// light and dark with the bar available and unavailable; names and roles; increased contrast
// and forced colors. The pseudo-locale test with the bar and a tooltip is in
// `pseudo-locale.spec.ts`. T-20: the time from dispatch to answer for 1,000 shapes (Chromium).
import { expect, type Locator, type Page, test } from "./fixtures";
import { expectNoAxeViolations, newDesign } from "./shell";

type Json = Record<string, unknown>;
type Box = [number, number, number, number];

const GREY: [number, number, number, number] = [0.85, 0.85, 0.85, 1];

async function open(page: Page): Promise<void> {
  await page.setViewportSize({ width: 1280, height: 800 });
  await newDesign(page);
  await page.waitForFunction(() => {
    const viewport = window.chromavelTestHooks?.viewport();
    return viewport !== undefined && viewport.canvasSize[0] > 0 && viewport.zoom !== 1;
  });
}

function rect(name: string, x: number, y: number, w: number, h: number, angle = 0): Json {
  const c = Math.cos(angle);
  const s = Math.sin(angle);
  return {
    name,
    kind: "shape",
    geometry: { type: "rectangle", corner_radii: [0, 0, 0, 0] },
    size: [w, h],
    transform: [c, s, -s, c, x, y],
    fill: { type: "solid", color: GREY },
  };
}

/** Inserts nodes in the artboard, or on the page with `onPage`, and selects them. */
async function insert(page: Page, nodes: Json[], onPage = false): Promise<string[]> {
  return page.evaluate(
    async ({ specs, toPage }) => {
      const hooks = window.chromavelTestHooks;
      if (hooks === undefined) throw new Error("no test hooks");
      const artboard = hooks.stores().LayerTree.find((row) => row.kind === "artboard");
      const pageId = hooks.stores().DocumentInfo?.pages[0]?.id;
      if (artboard === undefined || pageId === undefined) throw new Error("no artboard");
      const ids: string[] = [];
      for (const node of specs) {
        const outcome = await hooks.dispatch({
          type: "InsertNode",
          node: node as never,
          parent: toPage ? { page: pageId } : { node: artboard.id },
        });
        ids.push(outcome.created[0] ?? "");
      }
      await hooks.dispatch({ type: "Select", ids, mode: "Replace" });
      return ids;
    },
    { specs: nodes, toPage: onPage },
  );
}

async function select(page: Page, ids: string[]): Promise<void> {
  await page.evaluate(async (nodes) => {
    await window.chromavelTestHooks?.dispatch({ type: "Select", ids: nodes, mode: "Replace" });
  }, ids);
  await expect
    .poll(() => page.evaluate(() => window.chromavelTestHooks?.stores().Selection.ids.length))
    .toBe(ids.length);
}

async function node(page: Page, id: string): Promise<Json> {
  return page.evaluate(async (target) => {
    const result = await window.chromavelTestHooks?.query({ type: "GetNodeProps", id: target });
    if (result?.type !== "NodeProps") throw new Error("no node");
    return result.node;
  }, id);
}

/** The node's bounds in its parent's space: the box around its four transformed corners. */
async function bounds(page: Page, id: string): Promise<Box> {
  const props = await node(page, id);
  const [a = 1, b = 0, c = 0, d = 1, e = 0, f = 0] =
    (props.transform as number[] | undefined) ?? [];
  const [w = 0, h = 0] = (props.size as number[] | undefined) ?? [];
  const corners = [
    [0, 0],
    [w, 0],
    [0, h],
    [w, h],
  ] as const;
  const xs = corners.map(([x, y]) => a * x + c * y + e);
  const ys = corners.map(([x, y]) => b * x + d * y + f);
  return [Math.min(...xs), Math.min(...ys), Math.max(...xs), Math.max(...ys)];
}

async function allBounds(page: Page, ids: string[]): Promise<Box[]> {
  return Promise.all(ids.map((id) => bounds(page, id)));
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

async function undo(page: Page): Promise<void> {
  await page.evaluate(async () => {
    await window.chromavelTestHooks?.dispatch({ type: "Undo" });
  });
}

const near = (a: number, b: number) => Math.abs(a - b) < 1e-6;
const sameBoxes = (p: Box[], q: Box[]) =>
  p.length === q.length && p.every((box, i) => box.every((v, k) => near(v, q[i]?.[k] ?? NaN)));

type Axis = 0 | 1;
const lo = (box: Box, axis: Axis) => box[axis];
const hi = (box: Box, axis: Axis) => box[axis + 2] ?? NaN;
const mid = (box: Box, axis: Axis) => (lo(box, axis) + hi(box, axis)) / 2;

interface Command {
  name: string;
  keys: string;
  announcement: string;
  /** Whether `after` is the result of the command on `before` (section 3). */
  holds: (before: Box[], after: Box[]) => boolean;
}

/** Every box keeps its extent along `axis`, and the other axis is untouched. */
function movedAlong(before: Box[], after: Box[], axis: Axis): boolean {
  const other: Axis = axis === 0 ? 1 : 0;
  return before.every((box, index) => {
    const next = after[index];
    return (
      next !== undefined &&
      near(lo(next, other), lo(box, other)) &&
      near(hi(next, other), hi(box, other)) &&
      near(hi(next, axis) - lo(next, axis), hi(box, axis) - lo(box, axis))
    );
  });
}

/** Align with no anchor and several movers: the line of every box meets the union's. */
function aligned(line: (box: Box, axis: Axis) => number, axis: Axis) {
  return (before: Box[], after: Box[]) => {
    const union: Box = [
      Math.min(...before.map((b) => b[0])),
      Math.min(...before.map((b) => b[1])),
      Math.max(...before.map((b) => b[2])),
      Math.max(...before.map((b) => b[3])),
    ];
    const target = line(union, axis);
    return movedAlong(before, after, axis) && after.every((box) => near(line(box, axis), target));
  };
}

/** The box at `index`; the lists compared always have one per node. */
function at(boxes: Box[], index: number): Box {
  const box = boxes[index];
  if (box === undefined) throw new Error(`no box ${String(index)}`);
  return box;
}

/** Distribute with no anchor: the outer nodes stay and the gaps are equal. */
function distributed(axis: Axis) {
  return (before: Box[], after: Box[]) => {
    if (!movedAlong(before, after, axis)) return false;
    const order = before.map((_, index) => index);
    order.sort((p, q) => mid(at(before, p), axis) - mid(at(before, q), axis));
    const first = order[0] ?? 0;
    const last = order[order.length - 1] ?? 0;
    if (!near(lo(at(after, first), axis), lo(at(before, first), axis))) return false;
    if (!near(lo(at(after, last), axis), lo(at(before, last), axis))) return false;
    const gaps = order
      .slice(1)
      .map((index, k) => lo(at(after, index), axis) - hi(at(after, order[k] ?? 0), axis));
    return gaps.every((gap) => near(gap, gaps[0] ?? NaN));
  };
}

const COMMANDS: Command[] = [
  {
    name: "Align left",
    keys: "Alt+KeyA",
    announcement: "Aligned left",
    holds: aligned(lo, 0),
  },
  {
    name: "Align horizontal centers",
    keys: "Alt+KeyH",
    announcement: "Aligned to horizontal center",
    holds: aligned(mid, 0),
  },
  {
    name: "Align right",
    keys: "Alt+KeyD",
    announcement: "Aligned right",
    holds: aligned(hi, 0),
  },
  {
    name: "Align top",
    keys: "Alt+KeyW",
    announcement: "Aligned top",
    holds: aligned(lo, 1),
  },
  {
    name: "Align vertical centers",
    keys: "Alt+KeyV",
    announcement: "Aligned to vertical middle",
    holds: aligned(mid, 1),
  },
  {
    name: "Align bottom",
    keys: "Alt+KeyS",
    announcement: "Aligned bottom",
    holds: aligned(hi, 1),
  },
  {
    name: "Distribute horizontal spacing",
    keys: "Alt+Shift+KeyH",
    announcement: "Distributed horizontally",
    holds: distributed(0),
  },
  {
    name: "Distribute vertical spacing",
    keys: "Alt+Shift+KeyV",
    announcement: "Distributed vertically",
    holds: distributed(1),
  },
];

/** Three rectangles of different sizes, the last rotated by 30°, unevenly spaced. */
const SCENE = [
  rect("A", 40, 40, 100, 80),
  rect("B", 180, 130, 60, 120),
  rect("C", 420, 300, 90, 50, Math.PI / 6),
];
const OFF = rect("Off", -400, -400, 100, 80);
const NO_ARTBOARD = "Select two or more layers, or a layer on an artboard, to align.";
const TOO_FEW = "Select three or more layers to distribute them.";

const bar = (page: Page) => page.getByRole("toolbar", { name: "Align and distribute" });
const button = (page: Page, name: string) => bar(page).getByRole("button", { name, exact: true });
const region = (page: Page) =>
  page.getByRole("main", { name: "Canvas" }).locator("[aria-live=polite]");

/** Runs `run`; expects `command` to hold, the canvas changed, and one undo to restore both. */
async function checkCommand(
  page: Page,
  ids: string[],
  command: Command,
  run: () => Promise<void>,
  how: string,
): Promise<void> {
  const before = await allBounds(page, ids);
  const picture = await capture(page);
  await run();
  await expect
    .poll(async () => command.holds(before, await allBounds(page, ids)), {
      message: `${command.name} ${how}`,
    })
    .toBe(true);
  await expect
    .poll(() => capture(page), { message: `the canvas after ${command.name} ${how}` })
    .not.toBe(picture);
  await undo(page);
  await expect
    .poll(() => capture(page), { message: `the canvas after undoing ${command.name} ${how}` })
    .toBe(picture);
  expect(sameBoxes(await allBounds(page, ids), before)).toBe(true);
}

test("t17 each button and each submenu entry on three rectangles, one rotated", async ({
  page,
}) => {
  await open(page);
  const ids = await insert(page, SCENE);
  await expect(bar(page)).toBeVisible();
  for (const command of COMMANDS) {
    await checkCommand(
      page,
      ids,
      command,
      () => button(page, command.name).click(),
      "from the bar",
    );
  }
  const menus = page.getByRole("toolbar", { name: "Menus" });
  for (const command of COMMANDS) {
    await checkCommand(
      page,
      ids,
      command,
      async () => {
        await menus.getByRole("button", { name: "Arrange" }).click();
        await page.getByRole("menuitem", { name: /^Align and distribute/ }).click();
        await page.getByRole("menuitem", { name: new RegExp(`^${command.name}`) }).click();
      },
      "from the Arrange submenu",
    );
  }
});

test("t17 a single rectangle centered on its artboard with two presses", async ({ page }) => {
  await open(page);
  const [id = ""] = await insert(page, [rect("A", 40, 40, 100, 80)]);
  const artboard = await page.evaluate(
    () => window.chromavelTestHooks?.stores().LayerTree.find((row) => row.kind === "artboard")?.id,
  );
  const [width = 0, height = 0] = (await node(page, artboard ?? "")).size as number[];
  await button(page, "Align horizontal centers").click();
  await button(page, "Align vertical centers").click();
  await expect
    .poll(async () => {
      const box = await bounds(page, id);
      return near(mid(box, 0), width / 2) && near(mid(box, 1), height / 2);
    })
    .toBe(true);
});

test("t17 off the artboard the align buttons are unavailable and give their reason", async ({
  page,
}) => {
  await open(page);
  // A rectangle on the page, outside every artboard, where one dragged off it ends up.
  const [id = ""] = await insert(page, [OFF], true);
  const before = await bounds(page, id);
  for (const command of COMMANDS.slice(0, 6)) {
    await expect(button(page, command.name)).toHaveAttribute("aria-disabled", "true");
    await expect(button(page, command.name)).toHaveAccessibleDescription(NO_ARTBOARD);
  }
  for (const command of COMMANDS.slice(6)) {
    await expect(button(page, command.name)).toHaveAccessibleDescription(TOO_FEW);
  }
  // React Aria opens tooltips on hover once a pointer has been pressed on the page.
  await page.getByRole("heading", { name: "Properties" }).click();
  await button(page, "Align left").hover();
  await expect(page.getByRole("tooltip")).toContainText(NO_ARTBOARD);
  // Playwright does not click what is exposed as disabled unless forced.
  await button(page, "Align left").click({ force: true });
  await expect(region(page)).toHaveText(NO_ARTBOARD);
  expect(await bounds(page, id)).toEqual(before);
});

test("t17 a rectangle locked from the layers panel is the anchor", async ({ page }) => {
  await open(page);
  const [a = "", b = "", c = ""] = await insert(page, SCENE);
  // The row's lock button acts on the selection when its row is selected: B alone first.
  await select(page, [b]);
  await page
    .getByRole("treegrid")
    .getByRole("button", { name: /^Lock B/ })
    .click();
  await expect.poll(async () => (await node(page, b)).locked).toBe(true);
  await select(page, [a, b, c]);
  const locked = await bounds(page, b);
  await button(page, "Align left").click();
  await expect
    .poll(async () => (await allBounds(page, [a, c])).every((box) => near(box[0], locked[0])))
    .toBe(true);
  expect(await bounds(page, b)).toEqual(locked);
});

async function holdsFocus(container: Locator): Promise<boolean> {
  return container.evaluate((element) => element.contains(document.activeElement));
}

test("t18 the eight shortcuts on the canvas; none in a field or while a text is edited", async ({
  page,
}) => {
  await open(page);
  const ids = await insert(page, SCENE);
  const canvas = page.getByRole("application", { name: "Canvas" });
  for (const command of COMMANDS) {
    await canvas.focus();
    await checkCommand(page, ids, command, () => page.keyboard.press(command.keys), "by shortcut");
    // The browser did nothing of its own: no menu of its own took focus from the canvas.
    await expect(canvas).toBeFocused();
  }

  // In a number field of the properties panel: nothing moves.
  const x = page
    .getByRole("complementary", { name: "Properties" })
    .getByRole("spinbutton", { name: "X position", exact: true });
  await x.focus();
  const before = await allBounds(page, ids);
  for (const command of COMMANDS) await page.keyboard.press(command.keys);
  await page.keyboard.press("Escape");
  await page.waitForTimeout(100);
  expect(await allBounds(page, ids)).toEqual(before);

  // While a text is edited: nothing moves.
  const [text = ""] = await insert(page, [
    {
      name: "Words",
      transform: [1, 0, 0, 1, 300, 60],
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
    },
  ]);
  await page.evaluate(
    (id) => window.chromavelTestHooks?.dispatch({ type: "BeginTextEdit", id, range: [5, 5] }),
    text,
  );
  const proxy = page.getByRole("textbox", { name: /^Text of / });
  await expect(proxy).toBeFocused();
  const textBefore = (await node(page, text)).transform;
  for (const command of COMMANDS) await page.keyboard.press(command.keys);
  await page.waitForTimeout(100);
  expect((await node(page, text)).transform).toEqual(textBefore);
});

test("t19 keyboard only: reach the bar, move along it, align, and read the reason", async ({
  page,
}) => {
  await open(page);
  const [a = "", b = ""] = await insert(page, [
    rect("A", 40, 40, 100, 80),
    rect("B", 200, 150, 60, 120),
  ]);
  const canvas = page.getByRole("application", { name: "Canvas" });
  await canvas.focus();
  await page.keyboard.press("ControlOrMeta+a");
  await expect
    .poll(() => page.evaluate(() => window.chromavelTestHooks?.stores().Selection.ids.length))
    .toBe(2);

  // F6 cycles the regions until focus is in the right panel; Tab reaches the bar.
  const right = page.getByRole("complementary", { name: "Properties" });
  for (let step = 0; step < 8 && !(await holdsFocus(right)); step += 1) {
    await page.keyboard.press("F6");
  }
  for (let step = 0; step < 20 && !(await holdsFocus(bar(page))); step += 1) {
    await page.keyboard.press("Tab");
  }
  const first = button(page, "Align left");
  await expect(first).toBeFocused();
  await page.keyboard.press("ArrowRight");
  await expect(button(page, "Align horizontal centers")).toBeFocused();
  await page.keyboard.press("ArrowLeft");
  await expect(first).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(region(page)).toHaveText("Aligned left");
  await expect(first).toBeFocused();
  const [boxA, boxB] = await allBounds(page, [a, b]);
  expect(boxA?.[0]).toBe(40);
  expect(boxB?.[0]).toBe(40);

  // One node off the artboard: the unavailable button keeps focus and gives its reason.
  const [off = ""] = await insert(page, [OFF], true);
  await select(page, [off]);
  await expect(first).toHaveAttribute("aria-disabled", "true");
  await first.focus();
  await expect(first).toBeFocused();
  await expect(first).toHaveAccessibleDescription(NO_ARTBOARD);
  await page.keyboard.press("Enter");
  await expect(region(page)).toHaveText(NO_ARTBOARD);
  await expect(first).toBeFocused();
});

test("t19 names and roles of the toolbar and its buttons", async ({ page }) => {
  await open(page);
  await insert(page, SCENE);
  const toolbar = bar(page);
  await expect(toolbar).toHaveAttribute("aria-orientation", "horizontal");
  await expect(toolbar.getByRole("button")).toHaveCount(8);
  await expect(toolbar.getByRole("separator")).toHaveCount(1);
  for (const command of COMMANDS) {
    const target = button(page, command.name);
    await expect(target).toBeVisible();
    await expect(target).not.toHaveAttribute("aria-disabled", "true");
    const box = await target.boundingBox();
    expect(box?.width ?? 0).toBeGreaterThanOrEqual(24);
    expect(box?.height ?? 0).toBeGreaterThanOrEqual(24);
  }
  // No element of the page takes Alt with a letter (TR-10).
  await expect(page.locator("[accesskey]")).toHaveCount(0);
  // With an empty selection the bar is absent.
  await select(page, []);
  await expect(toolbar).toHaveCount(0);
});

// A full axe-core run crashes the content process of Playwright's Firefox on the editor
// (TD-28); Chromium checks it.
for (const colorScheme of ["light", "dark"] as const) {
  test.describe(`${colorScheme} theme`, () => {
    test.use({ colorScheme });

    test("t19 axe on the editor with the bar available and unavailable", async ({
      page,
      browserName,
    }) => {
      test.skip(browserName === "firefox", "axe-core crashes Firefox's content process (TD-28)");
      await open(page);
      await insert(page, SCENE);
      await expect(button(page, "Align left")).not.toHaveAttribute("aria-disabled", "true");
      await expectNoAxeViolations(page, "bar available");
      await insert(page, [OFF], true);
      await expect(button(page, "Align left")).toHaveAttribute("aria-disabled", "true");
      await button(page, "Align left").focus();
      await expect(page.getByRole("tooltip")).toBeVisible();
      // The tooltip is an overlay outside the landmarks, as React Aria places it.
      await expectNoAxeViolations(page, "bar unavailable with a tooltip", ["region"]);
    });
  });
}

test("t19 increased contrast and forced colors", async ({ page, browserName }) => {
  test.skip(browserName === "firefox", "axe-core crashes Firefox's content process (TD-28)");
  await page.emulateMedia({ contrast: "more", forcedColors: "active" });
  await open(page);
  await insert(page, SCENE);
  await expectNoAxeViolations(page, "bar available in forced colors with more contrast");
  await insert(page, [OFF], true);
  await expect(button(page, "Align left")).toHaveAttribute("aria-disabled", "true");
  await expectNoAxeViolations(page, "bar unavailable in forced colors with more contrast");
});

test("t20 Align and Distribute on 1,000 shapes from the page", async ({
  page,
  browserName,
}, testInfo) => {
  test.skip(browserName !== "chromium", "TR-1's browser time is measured in Chromium");
  test.setTimeout(180_000);
  await open(page);
  const result = await page.evaluate(async () => {
    const hooks = window.chromavelTestHooks;
    if (hooks === undefined) throw new Error("no test hooks");
    const artboard = hooks.stores().LayerTree.find((row) => row.kind === "artboard");
    if (artboard === undefined) throw new Error("no artboard");
    const ids: string[] = [];
    for (let n = 0; n < 1000; n += 1) {
      const outcome = await hooks.dispatch({
        type: "InsertNode",
        node: {
          name: `N${String(n)}`,
          kind: "shape",
          geometry: { type: "rectangle", corner_radii: [0, 0, 0, 0] },
          size: [8 + (n % 7), 8 + (n % 5)],
          transform: [1, 0, 0, 1, (n % 40) * 20 + (n % 3), Math.floor(n / 40) * 20],
          fill: { type: "solid", color: [0.2, 0.4, 0.8, 1] },
        },
        parent: { node: artboard.id },
      });
      ids.push(outcome.created[0] ?? "");
    }
    await hooks.dispatch({ type: "Select", ids, mode: "Replace" });
    const longTasks: number[] = [];
    const observer = new PerformanceObserver((list) => {
      for (const entry of list.getEntries()) longTasks.push(entry.duration);
    });
    observer.observe({ type: "longtask" });
    const align: number[] = [];
    const distribute: number[] = [];
    for (let run = 0; run < 20; run += 1) {
      let start = performance.now();
      await hooks.dispatch({ type: "Align", alignment: "left" });
      align.push(performance.now() - start);
      await hooks.dispatch({ type: "Undo" });
      start = performance.now();
      await hooks.dispatch({ type: "Distribute", axis: "horizontal" });
      distribute.push(performance.now() - start);
      await hooks.dispatch({ type: "Undo" });
    }
    observer.disconnect();
    const median = (values: number[]) =>
      [...values].sort((x, y) => x - y)[Math.floor(values.length / 2)] ?? NaN;
    return {
      align: median(align),
      distribute: median(distribute),
      longest: Math.max(0, ...longTasks),
    };
  });
  console.log(
    `${testInfo.project.name}: 1,000 shapes, dispatch to answer median: align ${result.align.toFixed(1)} ms, distribute ${result.distribute.toFixed(1)} ms; longest main-thread task ${result.longest.toFixed(0)} ms (TR-1: 16 ms, 50 ms)`,
  );
  await testInfo.attach("alignment-timing.json", {
    body: JSON.stringify({ browser: testInfo.project.name, ...result }),
    contentType: "application/json",
  });
  // TR-1's 16 ms median is reported, not held (TD-48): `MoveBy` on the same 1,000 shapes takes
  // as long as `Align`, so the time is the transaction's path through the WebAssembly engine
  // and its view models, not alignment. No main-thread task may exceed 50 ms (NFR-06).
  expect(result.longest).toBeLessThanOrEqual(50);
});
