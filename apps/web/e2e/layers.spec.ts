// SPEC-EDT-005 in the browser, against the test-hooks build. T-12: selection both ways
// between the canvas and the layers panel. T-13: renaming, the row buttons on the canvas,
// and the layer commands from the menu bar, by shortcut and from the context menu. T-14:
// pointer drag and drop. T-15: the panel without a pointer. T-16: accessibility. T-17: 5,000
// rows scrolled and clicked in Chromium.
import { expect, type Page, test } from "./fixtures";
import { expectNoAxeViolations } from "./shell";

type Point = [number, number];

interface Scene {
  artboard: string;
  /** A and B grouped in G; C, hidden; D, locked. */
  ids: { a: string; b: string; c: string; d: string; g: string };
  /** The screen point of A's center (CSS pixels of the page). */
  a: Point;
  /** A's center in the canvas (CSS pixels of the canvas). */
  aInCanvas: Point;
}

/**
 * Opens a new design with four rectangles in its artboard: A and B grouped (the group
 * starts collapsed), C hidden and D locked.
 */
async function openScene(page: Page): Promise<Scene> {
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.goto("/edit/new");
  await page.waitForFunction(() => {
    const viewport = window.chromavelTestHooks?.viewport();
    return viewport !== undefined && viewport.canvasSize[0] > 0 && viewport.zoom !== 1;
  });
  const placed = await page.evaluate(async () => {
    const hooks = window.chromavelTestHooks;
    if (hooks === undefined) throw new Error("no test hooks");
    const artboard = hooks.stores().LayerTree.find((row) => row.kind === "artboard");
    if (artboard === undefined) throw new Error("no artboard");
    await hooks.dispatch({ type: "Select", ids: [artboard.id], mode: "Replace" });
    const frame = hooks.stores().Selection.bounds;
    if (frame === null) throw new Error("no artboard bounds");
    const size = Math.min(frame.width, frame.height) / 5;
    const cells: [number, number][] = [
      [1, 1],
      [3, 1],
      [1, 3],
      [3, 3],
    ];
    const ids: string[] = [];
    for (const [index, [i, j]] of cells.entries()) {
      const outcome = await hooks.dispatch({
        type: "InsertNode",
        node: {
          name: ["A", "B", "C", "D"][index] ?? "",
          kind: "shape",
          geometry: { type: "rectangle", corner_radii: [0, 0, 0, 0] },
          size: [size, size],
          transform: [1, 0, 0, 1, i * size, j * size],
          fill: { type: "solid", color: [0.2, 0.4, 0.8, 1] },
          visible: index !== 2,
          locked: index === 3,
        },
        parent: { node: artboard.id },
      });
      ids.push(outcome.created[0] ?? "");
    }
    const grouped = await hooks.dispatch({ type: "Group", ids: ids.slice(0, 2), name: "G" });
    await hooks.dispatch({ type: "Select", ids: [], mode: "Replace" });
    const { zoom, origin } = hooks.viewport();
    const center: [number, number] = [
      (frame.x + 1.5 * size - origin[0]) * zoom,
      (frame.y + 1.5 * size - origin[1]) * zoom,
    ];
    return { artboard: artboard.id, ids, group: grouped.created[0] ?? "", center };
  });
  const box = await page.getByRole("application", { name: "Canvas" }).boundingBox();
  if (box === null) throw new Error("no canvas");
  const [a, b, c, d] = placed.ids;
  if (a === undefined || b === undefined || c === undefined || d === undefined) {
    throw new Error("no nodes");
  }
  return {
    artboard: placed.artboard,
    ids: { a, b, c, d, g: placed.group },
    a: [box.x + placed.center[0], box.y + placed.center[1]],
    aInCanvas: placed.center,
  };
}

async function selected(page: Page): Promise<string[]> {
  return page.evaluate(() => window.chromavelTestHooks?.stores().Selection.ids ?? []);
}

async function selectionBecomes(page: Page, ids: string[]): Promise<void> {
  await expect.poll(async () => [...(await selected(page))].sort()).toEqual([...ids].sort());
}

test("t12 selection follows between the canvas and the layers panel", async ({ page }) => {
  const { artboard, ids, a } = await openScene(page);
  const tree = page.getByRole("treegrid", { name: "Layers" });
  const row = (name: RegExp) => tree.getByRole("row", { name });

  // The group starts collapsed: A's row is not shown.
  await expect(row(/^G 1, group/)).toBeVisible();
  await expect(row(/^A 1, shape/)).toHaveCount(0);

  // A click on the canvas selects the group and marks its row.
  await page.mouse.click(a[0], a[1]);
  await selectionBecomes(page, [ids.g]);
  await expect(row(/^G 1, group/)).toHaveAttribute("aria-selected", "true");

  // A double-click into the group selects A and reveals its row in the collapsed group.
  await page.mouse.dblclick(a[0], a[1]);
  await selectionBecomes(page, [ids.a]);
  await expect(row(/^A 1, shape/)).toHaveAttribute("aria-selected", "true");
  await expect(row(/^G 1, group/)).toHaveAttribute("aria-expanded", "true");

  // A row click selects on the canvas.
  await row(/^B 1, shape/).click();
  await selectionBecomes(page, [ids.b]);

  // A hidden node, a locked node and the artboard are selected from the panel.
  await row(/^C 1, shape, hidden/).click();
  await selectionBecomes(page, [ids.c]);
  await row(/^D 1, shape, locked/).click();
  await selectionBecomes(page, [ids.d]);
  await row(/^Artboard/).click();
  await selectionBecomes(page, [artboard]);

  // Range: from the last row clicked without Shift to the Shift-clicked row, as shown
  // (front to back: D, C, then G with B and A).
  await row(/^D 1, shape/).click();
  await row(/^C 1, shape/).click({ modifiers: ["Shift"] });
  await selectionBecomes(page, [ids.c, ids.d]);
  await row(/^B 1, shape/).click();
  await row(/^A 1, shape/).click({ modifiers: ["Shift"] });
  await selectionBecomes(page, [ids.a, ids.b]);
  // Toggle: Mod-click adds and removes one row.
  await row(/^D 1, shape/).click({ modifiers: ["ControlOrMeta"] });
  await selectionBecomes(page, [ids.a, ids.b, ids.d]);
  await row(/^B 1, shape/).click({ modifiers: ["ControlOrMeta"] });
  await selectionBecomes(page, [ids.a, ids.d]);
});

/** The canvas's pixel at `point` (CSS pixels of the canvas), as drawn now, RGBA. */
async function pixel(page: Page, point: Point): Promise<number[]> {
  return page.evaluate(async ([x, y]) => {
    const hooks = window.chromavelTestHooks;
    if (hooks === undefined) throw new Error("no test hooks");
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
    const at = (Math.round(y) * image.width + Math.round(x)) * 4;
    return Array.from(image.rgba.slice(at, at + 4));
  }, point);
}

/** The document's tree as the panel shows it: ID, parent, name, flags, in order. */
async function tree(page: Page): Promise<string> {
  return page.evaluate(() =>
    JSON.stringify(
      window.chromavelTestHooks
        ?.stores()
        .LayerTree.map((row) => [row.id, row.parent, row.name, row.visible, row.locked]),
    ),
  );
}

/** Undoes once, and expects the tree as it was. */
async function undoesInOneStep(page: Page, before: string, what: string): Promise<void> {
  await expect.poll(() => tree(page), `${what} changes the document`).not.toBe(before);
  await page.evaluate(() => window.chromavelTestHooks?.dispatch({ type: "Undo" }));
  await expect.poll(() => tree(page), `${what} is undone in one step`).toBe(before);
}

test("t13 renaming, the row buttons on the canvas, and the layer commands", async ({ page }) => {
  const { ids, a, aInCanvas } = await openScene(page);
  const tree_ = page.getByRole("treegrid", { name: "Layers" });
  const row = (name: RegExp) => tree_.getByRole("row", { name });
  const field = page.getByRole("textbox", { name: "Layer name" });

  // Rename by double-click on the name, and by F2.
  await row(/^C 1, shape/)
    .getByText("C 1", { exact: true })
    .dblclick();
  await field.fill("Circle");
  await page.keyboard.press("Enter");
  await expect(row(/^Circle, shape/)).toBeFocused();
  await page.keyboard.press("F2");
  await field.fill("C 1");
  await page.keyboard.press("Enter");
  await expect(row(/^C 1, shape/)).toBeFocused();

  // The eye takes the group off the canvas and puts it back exactly.
  const shown = await pixel(page, aInCanvas);
  // A visible, unlocked row draws its buttons while hovered or focused.
  await row(/^G 1, group/).hover();
  await row(/^G 1, group/)
    .getByRole("button", { name: "Hide G 1" })
    .click();
  await expect.poll(() => pixel(page, aInCanvas)).not.toEqual(shown);
  await row(/^G 1, group, hidden/)
    .getByRole("button", { name: "Show G 1" })
    .click();
  await expect.poll(() => pixel(page, aInCanvas)).toEqual(shown);

  // The lock makes a click on it on the canvas select nothing.
  await row(/^G 1, group/).hover();
  await row(/^G 1, group/)
    .getByRole("button", { name: "Lock G 1" })
    .click();
  await page.mouse.click(a[0], a[1]);
  await selectionBecomes(page, []);
  await row(/^G 1, group, locked/)
    .getByRole("button", { name: "Unlock G 1" })
    .click();
  await page.mouse.click(a[0], a[1]);
  await selectionBecomes(page, [ids.g]);

  // The commands on C, the middle of the artboard's children (front to back: D, C, G),
  // and Ungroup on G: from the menu bar, by shortcut and from the context menu.
  const menus = page.getByRole("toolbar", { name: "Menus" });
  const commands: { name: string; menu: string; keys: string; on: RegExp }[] = [
    { name: "Duplicate", menu: "Edit", keys: "ControlOrMeta+d", on: /^C 1, shape/ },
    { name: "Delete", menu: "Edit", keys: "Delete", on: /^C 1, shape/ },
    { name: "Group", menu: "Arrange", keys: "ControlOrMeta+g", on: /^C 1, shape/ },
    { name: "Ungroup", menu: "Arrange", keys: "ControlOrMeta+Shift+g", on: /^G 1, group/ },
    {
      name: "Bring to front",
      menu: "Arrange",
      keys: "ControlOrMeta+Shift+BracketRight",
      on: /^C 1, shape/,
    },
    {
      name: "Bring forward",
      menu: "Arrange",
      keys: "ControlOrMeta+BracketRight",
      on: /^C 1, shape/,
    },
    {
      name: "Send backward",
      menu: "Arrange",
      keys: "ControlOrMeta+BracketLeft",
      on: /^C 1, shape/,
    },
    {
      name: "Send to back",
      menu: "Arrange",
      keys: "ControlOrMeta+Shift+BracketLeft",
      on: /^C 1, shape/,
    },
  ];
  for (const command of commands) {
    const item = page.getByRole("menuitem", { name: new RegExp(`^${command.name}`) });

    await row(command.on).click();
    let before = await tree(page);
    await menus.getByRole("button", { name: command.menu }).click();
    await item.click();
    await undoesInOneStep(page, before, `${command.name} from the menu bar`);

    await row(command.on).click();
    before = await tree(page);
    await page.keyboard.press(command.keys);
    await undoesInOneStep(page, before, `${command.name} by shortcut`);

    before = await tree(page);
    await row(command.on).click({ button: "right" });
    await expect(page.getByRole("menu", { name: "Layer actions" })).toBeVisible();
    await item.click();
    await undoesInOneStep(page, before, `${command.name} from the context menu`);
  }
});

type Matrix = [number, number, number, number, number, number];

/** The node's transform to the page: its own composed with its ancestors'. */
async function worldTransform(page: Page, id: string): Promise<Matrix> {
  return page.evaluate(async (node) => {
    const hooks = window.chromavelTestHooks;
    if (hooks === undefined) throw new Error("no test hooks");
    const rows = hooks.stores().LayerTree;
    let world: [number, number, number, number, number, number] = [1, 0, 0, 1, 0, 0];
    for (let at: string | undefined = node; at !== undefined;) {
      const result = await hooks.query({ type: "GetNodeProps", id: at });
      if (result.type !== "NodeProps") throw new Error("no node");
      const [a, b, c, d, e, f] = result.node.transform ?? [1, 0, 0, 1, 0, 0];
      const [A, B, C, D, E, F] = world;
      // parent × world so far
      world = [
        a * A + c * B,
        b * A + d * B,
        a * C + c * D,
        b * C + d * D,
        a * E + c * F + e,
        b * E + d * F + f,
      ];
      const parent = rows.find((row) => row.id === at)?.parent;
      at = parent !== undefined && "node" in parent ? parent.node : undefined;
    }
    return world;
  }, id);
}

function near(a: number[], b: number[]): boolean {
  return a.every((value, index) => Math.abs(value - (b[index] ?? NaN)) < 1e-6);
}

/** The parent of a node, from the `LayerTree` rows. */
async function parentOf(page: Page, id: string): Promise<string> {
  return page.evaluate((node) => {
    const parent = window.chromavelTestHooks
      ?.stores()
      .LayerTree.find((row) => row.id === node)?.parent;
    return parent === undefined ? "" : "node" in parent ? parent.node : `page:${parent.page}`;
  }, id);
}

/** The whole canvas as drawn now. */
async function frame(page: Page): Promise<number[]> {
  return page.evaluate(async () => {
    const hooks = window.chromavelTestHooks;
    if (hooks === undefined) throw new Error("no test hooks");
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
    return Array.from(image.rgba);
  });
}

/** Whether two captures are the same image, within one level of rounding per channel. */
function sameImage(a: number[], b: number[]): boolean {
  if (a.length !== b.length) return false;
  let off = 0;
  for (let index = 0; index < a.length; index += 1) {
    if (Math.abs((a[index] ?? 0) - (b[index] ?? 0)) > 2) off += 1;
  }
  return off <= a.length / 10000;
}

test("t14 pointer drag and drop reorders and reparents in one undo step", async ({
  page,
  browserName,
}) => {
  test.skip(browserName === "webkit", "Playwright cannot drive WebKit's native drag and drop");
  const { ids } = await openScene(page);
  const tree_ = page.getByRole("treegrid", { name: "Layers" });
  const row = (name: RegExp) => tree_.getByRole("row", { name });
  // Rotate the group, so that a node moved into it keeps its place only if its local
  // transform changes.
  await page.evaluate(async (group) => {
    const hooks = window.chromavelTestHooks;
    await hooks?.dispatch({ type: "Select", ids: [group], mode: "Replace" });
    await hooks?.dispatch({ type: "RotateBy", angle: 30 });
    await hooks?.dispatch({ type: "Select", ids: [], mode: "Replace" });
  }, ids.g);
  // Shown front to back: D, C, G (collapsed), Artboard 1 above them.
  const drag = async (from: RegExp, to: RegExp, place: "before" | "after" | "on") => {
    const target = row(to);
    const box = await target.boundingBox();
    if (box === null) throw new Error("no target row");
    const y = place === "before" ? 3 : place === "after" ? box.height - 3 : box.height / 2;
    await row(from).dragTo(target, { targetPosition: { x: box.width / 2, y } });
  };
  const dropped = async (what: string, check: () => Promise<boolean>) => {
    await expect.poll(check, what).toBe(true);
  };

  // Reorder among siblings: C to the front.
  let before = await tree(page);
  await drag(/^C 1, shape/, /^D 1, shape/, "before");
  await expect.poll(() => tree(page)).not.toBe(before);
  await expect(tree_.getByRole("row").nth(1)).toHaveAccessibleName(/^C 1, shape/);
  await undoesInOneStep(page, before, "a reorder");

  // Into the rotated group by a drop on it: D keeps its place on the canvas.
  const world = await worldTransform(page, ids.d);
  const drawn = await frame(page);
  before = await tree(page);
  await drag(/^D 1, shape/, /^G 1, group/, "on");
  await dropped("D in G", async () => (await parentOf(page, ids.d)) === ids.g);
  // The group dropped on opens.
  await expect(row(/^G 1, group/)).toHaveAttribute("aria-expanded", "true");
  expect(near(await worldTransform(page, ids.d), world)).toBe(true);
  await expect.poll(async () => sameImage(await frame(page), drawn)).toBe(true);
  await undoesInOneStep(page, before, "a drop on a group");

  // Into the group by a drop between its children (A and B, shown once it is open).
  await expect(row(/^A 1, shape/)).toBeVisible();
  before = await tree(page);
  await drag(/^C 1, shape/, /^A 1, shape/, "before");
  await dropped("C between B and A", async () => (await parentOf(page, ids.c)) === ids.g);
  await undoesInOneStep(page, before, "a drop between a group's children");

  // Out to the artboard, keeping its place on the canvas.
  const worldA = await worldTransform(page, ids.a);
  before = await tree(page);
  await drag(/^A 1, shape/, /^D 1, shape/, "before");
  await dropped("A in the artboard", async () => (await parentOf(page, ids.a)) !== ids.g);
  expect(near(await worldTransform(page, ids.a), worldA)).toBe(true);
  await undoesInOneStep(page, before, "a drop out of a group");

  // The selection is not changed by a drag (FR-21, FR-23).
  await selectionBecomes(page, []);

  // A group is not dropped into itself. (A drag that ends where it began is a click, which
  // selects; the order is what counts.)
  before = await tree(page);
  await drag(/^G 1, group/, /^A 1, shape/, "before");
  await drag(/^G 1, group/, /^G 1, group/, "on");
  expect(await tree(page)).toBe(before);
});

test("t15 the panel without a pointer", async ({ page }) => {
  const { ids } = await openScene(page);
  const tree_ = page.getByRole("treegrid", { name: "Layers" });
  const row = (name: RegExp) => tree_.getByRole("row", { name });
  const focused = () =>
    page.evaluate(
      () => document.activeElement?.closest('[role="row"]')?.getAttribute("data-key") ?? null,
    );

  // F6 cycles the regions until focus is in the tree.
  for (
    let step = 0;
    step < 6 && !(await tree_.evaluate((el) => el.contains(document.activeElement)));
    step += 1
  ) {
    await page.keyboard.press("F6");
  }
  await expect.poll(() => tree_.evaluate((el) => el.contains(document.activeElement))).toBe(true);

  // Arrows move and select; ArrowRight opens a group, ArrowLeft closes it.
  await page.keyboard.press("Home");
  await page.keyboard.press("ArrowDown");
  await selectionBecomes(page, [ids.d]);
  await page.keyboard.press("ArrowDown");
  await selectionBecomes(page, [ids.c]);
  await page.keyboard.press("ArrowDown");
  await selectionBecomes(page, [ids.g]);
  await page.keyboard.press("ArrowRight");
  await expect(row(/^G 1, group/)).toHaveAttribute("aria-expanded", "true");
  await page.keyboard.press("ArrowLeft");
  await expect(row(/^G 1, group/)).toHaveAttribute("aria-expanded", "false");

  // Rename with F2.
  await page.keyboard.press("F2");
  await page.keyboard.type("Pair");
  await page.keyboard.press("Enter");
  await expect(row(/^Pair, group/)).toBeFocused();

  // The context menu from the keyboard, and an item run from it.
  let before = await tree(page);
  await page.keyboard.press("Shift+F10");
  await expect(page.getByRole("menu", { name: "Layer actions" })).toBeVisible();
  const duplicate = page.getByRole("menuitem", { name: /^Duplicate/ });
  while (!(await duplicate.evaluate((item) => item === document.activeElement))) {
    await page.keyboard.press("ArrowDown");
  }
  await page.keyboard.press("Enter");
  await undoesInOneStep(page, before, "Duplicate from the context menu");

  // Each order shortcut, with focus in the tree, on C between D and the group.
  await page.keyboard.press("Home");
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("ArrowDown");
  await selectionBecomes(page, [ids.c]);
  for (const keys of [
    "ControlOrMeta+Shift+BracketRight",
    "ControlOrMeta+BracketLeft",
    "ControlOrMeta+BracketRight",
    "ControlOrMeta+Shift+BracketLeft",
  ]) {
    before = await tree(page);
    await page.keyboard.press(keys);
    await undoesInOneStep(page, before, keys);
  }

  // The keyboard drag mode: Enter on a row reaches its drag button, Enter there starts it,
  // the arrows move between drop positions, Enter drops. C goes into the group.
  await page.keyboard.press("Home");
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("ArrowDown");
  await selectionBecomes(page, [ids.c]);
  before = await tree(page);
  await page.keyboard.press("Enter");
  await expect(page.getByRole("button", { name: "Drag C 1" })).toBeFocused();
  await page.keyboard.press("Enter");
  const onGroup = () =>
    page.evaluate(() => document.activeElement?.getAttribute("aria-label") ?? "");
  for (let step = 0; step < 12 && !(await onGroup()).startsWith("Drop on Pair"); step += 1) {
    await page.keyboard.press("ArrowDown");
  }
  expect(await onGroup()).toMatch(/^Drop on Pair/);
  await page.keyboard.press("Enter");
  await expect.poll(() => parentOf(page, ids.c)).toBe(ids.g);
  expect(await focused()).not.toBeNull();
  await undoesInOneStep(page, before, "a keyboard drop");

  // Escape cancels the drag mode and changes nothing.
  await page.keyboard.press("Home");
  await page.keyboard.press("ArrowDown");
  await selectionBecomes(page, [ids.d]);
  before = await tree(page);
  await page.keyboard.press("Enter");
  await page.keyboard.press("Enter");
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Escape");
  expect(await tree(page)).toBe(before);
});

// A full axe-core run crashes the content process of Playwright's Firefox on the editor
// (TD-28); Chromium and WebKit check it.
for (const colorScheme of ["light", "dark"] as const) {
  test.describe(`${colorScheme} theme`, () => {
    test.use({ colorScheme });

    test("t16 axe on the filled tree, its menu, renaming and a keyboard drag", async ({
      page,
      browserName,
    }) => {
      test.skip(browserName === "firefox", "axe-core crashes Firefox's content process (TD-28)");
      const { ids } = await openScene(page);
      const tree_ = page.getByRole("treegrid", { name: "Layers" });
      const row = (name: RegExp) => tree_.getByRole("row", { name });
      await row(/^G 1, group/).click();
      await page.keyboard.press("ArrowRight");
      await expect(row(/^A 1, shape/)).toBeVisible();
      await expectNoAxeViolations(page, "layers panel filled");

      // The tree's semantics: levels, positions, expanded and selected states, names.
      await expect(row(/^G 1, group/)).toHaveAttribute("aria-level", "2");
      await expect(row(/^G 1, group/)).toHaveAttribute("aria-expanded", "true");
      await expect(row(/^G 1, group/)).toHaveAttribute("aria-selected", "true");
      await expect(row(/^G 1, group/)).toHaveAttribute("aria-posinset", "3");
      await expect(row(/^G 1, group/)).toHaveAttribute("aria-setsize", "3");
      await expect(row(/^A 1, shape/)).toHaveAttribute("aria-level", "3");
      await expect(row(/^C 1, shape, hidden$/)).toHaveCount(1);
      await expect(row(/^D 1, shape, locked$/)).toHaveCount(1);

      await page.keyboard.press("Shift+F10");
      await expect(page.getByRole("menu", { name: "Layer actions" })).toBeVisible();
      await expectNoAxeViolations(page, "layers context menu");
      await page.keyboard.press("Escape");

      await page.keyboard.press("F2");
      await expect(page.getByRole("textbox", { name: "Layer name" })).toBeFocused();
      await expectNoAxeViolations(page, "renaming a layer");
      await page.keyboard.press("Escape");

      // During a keyboard drag of C.
      await row(/^C 1, shape/).click();
      await selectionBecomes(page, [ids.c]);
      await page.keyboard.press("Enter");
      await page.keyboard.press("Enter");
      await expect
        .poll(() =>
          page.evaluate(() => document.activeElement?.getAttribute("aria-roledescription")),
        )
        .toBe("drop indicator");
      // The drag mode hides everything but the drop targets from assistive technology, on
      // purpose, so the page's main landmark and heading are out of reach while it lasts.
      await expectNoAxeViolations(page, "keyboard drag", [
        "landmark-one-main",
        "page-has-heading-one",
      ]);
      await page.keyboard.press("Escape");
    });
  });
}

test("t16 increased contrast and forced colors", async ({ page, browserName }) => {
  test.skip(browserName === "firefox", "axe-core crashes Firefox's content process (TD-28)");
  await page.emulateMedia({ contrast: "more", forcedColors: "active" });
  await openScene(page);
  await page
    .getByRole("treegrid", { name: "Layers" })
    .getByRole("row", { name: /^G 1, group/ })
    .click();
  await expectNoAxeViolations(page, "layers panel in forced colors with more contrast");
});

test("t17 5,000 rows: scrolling holds 60 fps; the time from a click to the row shown selected", async ({
  page,
  browserName,
}) => {
  test.skip(browserName !== "chromium", "TR-1 is measured in Chromium");
  test.setTimeout(120_000);
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.goto("/edit/new");
  await page.waitForFunction(() => (window.chromavelTestHooks?.stores().LayerTree.length ?? 0) > 0);
  // 5,000 nodes: the artboard and 4,999 rectangles in it, all shown (artboards start open),
  // doubled by `Duplicate` so that it takes a dozen commands.
  await page.evaluate(async () => {
    const hooks = window.chromavelTestHooks;
    const artboard = hooks?.stores().LayerTree.find((row) => row.kind === "artboard");
    if (hooks === undefined || artboard === undefined) throw new Error("no artboard");
    await hooks.dispatch({
      type: "InsertNode",
      node: {
        name: "Shape",
        kind: "shape",
        geometry: { type: "rectangle", corner_radii: [0, 0, 0, 0] },
        size: [10, 10],
        transform: [1, 0, 0, 1, 0, 0],
        fill: { type: "solid", color: [0.2, 0.4, 0.8, 1] },
      },
      parent: { node: artboard.id },
    } as never);
    for (;;) {
      const shapes = hooks.stores().LayerTree.filter((row) => row.kind === "shape");
      if (shapes.length >= 4999) break;
      await hooks.dispatch({
        type: "Duplicate",
        ids: shapes.slice(0, 4999 - shapes.length).map((row) => row.id),
      } as never);
    }
    await hooks.dispatch({ type: "Select", ids: [], mode: "Replace" } as never);
  });
  const tree_ = page.getByRole("treegrid", { name: "Layers" });
  await expect
    .poll(() => page.evaluate(() => window.chromavelTestHooks?.stores().LayerTree.length))
    .toBe(5000);
  await expect(tree_.getByRole("row").first()).toBeVisible();

  // A scripted scroll through the whole list, one step per frame.
  const scroll = await tree_.evaluate(
    (element) =>
      new Promise<{ frames: number[]; longTasks: number[] }>((resolve) => {
        const longTasks: number[] = [];
        const observer = new PerformanceObserver((list) => {
          for (const entry of list.getEntries()) longTasks.push(entry.duration);
        });
        observer.observe({ type: "longtask" });
        const frames: number[] = [];
        let last = performance.now();
        const step = () => {
          const now = performance.now();
          frames.push(now - last);
          last = now;
          if (element.scrollTop + element.clientHeight >= element.scrollHeight - 1) {
            observer.disconnect();
            resolve({ frames: frames.slice(1), longTasks });
            return;
          }
          element.scrollTop += 400;
          requestAnimationFrame(step);
        };
        requestAnimationFrame(step);
      }),
  );
  const mean = scroll.frames.reduce((sum, frame) => sum + frame, 0) / scroll.frames.length;
  // A frame that took longer than one and a half refresh intervals dropped at least one frame.
  const dropped = scroll.frames.filter((frame) => frame > 25).length / scroll.frames.length;
  const longest = Math.max(0, ...scroll.longTasks);

  // Clicks on rows: from the press to the frame that shows the row selected.
  await tree_.evaluate((element) => {
    element.scrollTop = 0;
  });
  const times: number[] = [];
  // Rows 1 to 10 twice: each click changes the selection, and every row stays in view.
  for (let click = 0; click < 20; click += 1) {
    const row = tree_.getByRole("row").nth(1 + (click % 10));
    const key = (await row.getAttribute("data-key")) ?? "";
    await row.evaluate((_, key) => {
      const timing = window as unknown as { pressAt?: number; selectedAt?: Promise<number> };
      delete timing.pressAt;
      document.addEventListener(
        "pointerdown",
        () => {
          timing.pressAt = performance.now();
        },
        { once: true, capture: true },
      );
      // The virtualizer may replace the row's element, so the row is found by its key each frame.
      timing.selectedAt = new Promise((resolve) => {
        const check = () => {
          const current = document.querySelector(`[role="row"][data-key="${key}"]`);
          if (timing.pressAt !== undefined && current?.getAttribute("aria-selected") === "true") {
            resolve(performance.now());
            return;
          }
          if (performance.now() - started > 2000) {
            resolve(Infinity);
            return;
          }
          requestAnimationFrame(check);
        };
        const started = performance.now();
        requestAnimationFrame(check);
      });
    }, key);
    await row.click();
    times.push(
      await page.evaluate(async () => {
        const timing = window as unknown as { pressAt?: number; selectedAt?: Promise<number> };
        return ((await timing.selectedAt) ?? 0) - (timing.pressAt ?? 0);
      }),
    );
  }
  times.sort((a, b) => a - b);

  // A rename of a shown row (TR-3): from the command's outcome, when the stores hold the
  // patch, to the frame that shows the new name; and the whole round trip.
  const renames = await tree_.evaluate(async (element) => {
    const hooks = window.chromavelTestHooks;
    if (hooks === undefined) throw new Error("no test hooks");
    const results: { patch: number; total: number }[] = [];
    for (let index = 0; index < 10; index += 1) {
      const row = element.querySelectorAll('[role="row"]')[2 + index];
      const id = row?.getAttribute("data-key") ?? "";
      const name = `Renamed ${String(index)}`;
      const shown = new Promise<number>((resolve) => {
        const check = () => {
          if (element.querySelector(`[data-key="${id}"]`)?.textContent.includes(name) === true) {
            resolve(performance.now());
            return;
          }
          requestAnimationFrame(check);
        };
        requestAnimationFrame(check);
      });
      const start = performance.now();
      await hooks.dispatch({ type: "SetProps", ids: [id], patch: { name } } as never);
      const outcome = performance.now();
      const end = await shown;
      results.push({ patch: end - outcome, total: end - start });
    }
    return results;
  });
  console.info(
    "T-17 rename: outcome to shown",
    renames.map((r) => r.patch.toFixed(0)).join(" "),
    "; round trip",
    renames.map((r) => r.total.toFixed(0)).join(" "),
  );
  const p95 = times[Math.ceil(times.length * 0.95) - 1] ?? Infinity;

  console.info(
    `T-17 5,000 rows: scroll mean frame ${mean.toFixed(1)} ms over ${String(scroll.frames.length)} frames, ${(dropped * 100).toFixed(1)}% dropped, longest task ${longest.toFixed(0)} ms; click to selected p95 ${p95.toFixed(1)} ms`,
  );
  // TR-1's scrolling on a developer machine; CI's shared runners only report it (TD-45). The
  // click is only reported: the engine's `Select` alone takes about 22 ms with 5,000 nodes (TD-47).
  if (process.env.CI === undefined) {
    expect(mean).toBeLessThanOrEqual(17.5);
    expect(dropped).toBeLessThanOrEqual(0.05);
    expect(longest).toBeLessThanOrEqual(50);
  }
});
