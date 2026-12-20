// SPEC-EDT-008 T-23 in the browser, against the test-hooks build: every shortcut of the map
// that runs a command, pressed with focus on the canvas, has its effect, and the browser does
// nothing of its own (the key's default is prevented and focus stays on the canvas), in
// Chromium and Firefox; `Alt`+`L` and `Alt`+`P` toggle the panels; `Mod`+`/` and `?` open the
// reference dialog; with an emulated Apple platform Cmd runs the commands, Ctrl does not, and
// menus show symbols; every shortcut a menu shows is in the reference dialog with the same
// text. SPEC-EDT-011 T-28: the six view shortcuts and `Mod`+`K`, with focus on the canvas,
// have their effect and the browser does nothing; the View and Help menus show them; the two
// new canvas keys are in the reference.
import { expect, type Page, test } from "./fixtures";
import { newDesign } from "./shell";

type Json = Record<string, unknown>;

async function open(page: Page): Promise<void> {
  await page.setViewportSize({ width: 1280, height: 800 });
  await newDesign(page);
  await page.waitForFunction(() => {
    const viewport = window.chromavelTestHooks?.viewport();
    return viewport !== undefined && viewport.canvasSize[0] > 0 && viewport.zoom !== 1;
  });
}

function rect(name: string, x: number, y: number): Json {
  return {
    name,
    kind: "shape",
    geometry: { type: "rectangle", corner_radii: [0, 0, 0, 0] },
    size: [100, 80],
    transform: [1, 0, 0, 1, x, y],
    fill: { type: "solid", color: [0.85, 0.85, 0.85, 1] },
  };
}

/** Three rectangles in the artboard; returns their IDs. */
async function scene(page: Page): Promise<string[]> {
  return page.evaluate(
    async (specs) => {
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
      return ids;
    },
    [rect("A", 40, 40), rect("B", 200, 150), rect("C", 400, 300)],
  );
}

async function select(page: Page, ids: string[]): Promise<void> {
  await page.evaluate(
    (nodes) => window.chromavelTestHooks?.dispatch({ type: "Select", ids: nodes, mode: "Replace" }),
    ids,
  );
}

/** Everything a shortcut can change: the tree, the selection, the nodes' properties, the
 * viewport and the active tool. */
async function snapshot(page: Page, ids: string[]): Promise<string> {
  return page.evaluate(async (nodes) => {
    const hooks = window.chromavelTestHooks;
    if (hooks === undefined) throw new Error("no test hooks");
    const props = [];
    for (const id of nodes) {
      const result = await hooks.query({ type: "GetNodeProps", id }).catch(() => null);
      props.push(result?.type === "NodeProps" ? result.node : null);
    }
    const tool = document.querySelector("[aria-label='Tools'] [aria-pressed='true']");
    return JSON.stringify({
      tree: hooks.stores().LayerTree,
      selection: hooks.stores().Selection.ids,
      props,
      viewport: hooks.viewport(),
      tool: tool?.getAttribute("aria-label") ?? tool?.textContent,
    });
  }, ids);
}

/**
 * Records, for every key pressed from now on, whether its default was prevented, once the
 * event has been dispatched: from the capture phase, since a handler may stop it (React Aria's
 * search field does, and dispatches an untrusted copy to its list, which is ignored).
 */
async function watchDefaults(page: Page): Promise<void> {
  await page.evaluate(() => {
    const seen: string[] = [];
    (window as { prevented?: string[] }).prevented = seen;
    window.addEventListener(
      "keydown",
      (event) => {
        if (!event.isTrusted || ["Control", "Shift", "Alt", "Meta"].includes(event.key)) return;
        const index = seen.push("dispatching") - 1;
        setTimeout(() => {
          seen[index] = event.defaultPrevented ? "prevented" : `not prevented: ${event.key}`;
        }, 0);
      },
      true,
    );
  });
}

async function lastDefault(page: Page): Promise<string | undefined> {
  return page.evaluate(
    () =>
      new Promise<string | undefined>((resolve) => {
        setTimeout(() => {
          resolve((window as { prevented?: string[] }).prevented?.at(-1));
        }, 0);
      }),
  );
}

const canvas = (page: Page) => page.getByRole("application", { name: "Canvas" });

interface Case {
  keys: string;
  /** The names of the rectangles selected first; absent: B; empty: leave the selection. */
  selected?: string[];
  /** Undo the change afterwards, so that the next case starts from the scene. */
  undo?: boolean;
  /** The change is on the clipboard, not in the snapshot: the announcement instead. */
  announces?: string;
  /** The browser keeps the key's default: `Mod`+`V` reaches the page as a `paste` event
   * (FR-26), whose default the editor prevents. */
  native?: boolean;
}

/** The shortcuts of FR-36 that run a command with focus on the canvas, in an order where each
 * changes something. Mod is Control here; the Apple test covers Command. */
const CASES: Case[] = [
  { keys: "Control+c", announces: "Copied layer" },
  { keys: "Control+v", undo: true, native: true },
  { keys: "Control+Shift+v", undo: true },
  { keys: "Control+x", undo: true },
  { keys: "Control+d", undo: true },
  { keys: "Delete", undo: true },
  { keys: "Backspace", undo: true },
  { keys: "Control+a" },
  { keys: "Control+Shift+BracketRight", undo: true },
  { keys: "Control+BracketRight", undo: true },
  { keys: "Control+BracketLeft", undo: true },
  { keys: "Control+Shift+BracketLeft", undo: true },
  { keys: "Control+g", selected: ["A", "B"] },
  { keys: "Control+Shift+g", selected: [], undo: true },
  { keys: "Control+Shift+h", undo: true },
  { keys: "Control+Shift+l", undo: true },
  { keys: "Shift+h", undo: true },
  { keys: "Shift+v", undo: true },
  { keys: "Alt+a", selected: ["A", "B"], undo: true },
  { keys: "Alt+h", selected: ["A", "B"], undo: true },
  { keys: "Alt+d", selected: ["A", "B"], undo: true },
  { keys: "Alt+w", selected: ["A", "B"], undo: true },
  { keys: "Alt+v", selected: ["A", "B"], undo: true },
  { keys: "Alt+s", selected: ["A", "B"], undo: true },
  { keys: "Alt+Shift+h", selected: ["A", "B", "C"], undo: true },
  { keys: "Alt+Shift+v", selected: ["A", "B", "C"], undo: true },
  { keys: "Control+Equal" },
  { keys: "Control+Minus" },
  { keys: "Control+0" },
  { keys: "Shift+Digit1" },
  { keys: "Shift+Digit2" },
  { keys: "Shift+Digit3" },
  { keys: "r" },
  { keys: "o" },
  { keys: "l" },
  { keys: "y" },
  { keys: "Shift+y" },
  { keys: "t" },
  { keys: "h" },
  { keys: "v" },
];

test("t23 every shortcut has its effect on the canvas and the browser does nothing", async ({
  page,
}) => {
  test.setTimeout(120_000);
  await open(page);
  const ids = await scene(page);
  const named: Record<string, string> = { A: ids[0] ?? "", B: ids[1] ?? "", C: ids[2] ?? "" };
  await watchDefaults(page);
  const region = page.getByRole("main", { name: "Canvas" }).locator("[aria-live=polite]");

  for (const item of CASES) {
    // "Ungroup" acts on the group made by the case before it, which is selected.
    if (item.selected === undefined || item.selected.length > 0) {
      await select(
        page,
        (item.selected ?? ["B"]).map((name) => named[name] ?? ""),
      );
    }
    await canvas(page).focus();
    const before = await snapshot(page, ids);
    await page.keyboard.press(item.keys);
    if (item.announces !== undefined) {
      await expect(region, item.keys).toHaveText(item.announces);
    } else {
      await expect.poll(() => snapshot(page, ids), { message: item.keys }).not.toBe(before);
    }
    expect(await lastDefault(page), item.keys).toBe(
      item.native === true ? `not prevented: ${item.keys.slice(-1)}` : "prevented",
    );
    await expect(canvas(page), item.keys).toBeFocused();
    if (item.undo === true) {
      await page.evaluate(() => window.chromavelTestHooks?.dispatch({ type: "Undo" }));
    }
  }

  // Undo and redo, both ways, after a deletion.
  await select(page, [named.B ?? ""]);
  await canvas(page).focus();
  for (const keys of ["Delete", "Control+z", "Control+Shift+z", "Control+z", "Control+y"]) {
    const before = await snapshot(page, ids);
    await page.keyboard.press(keys);
    await expect.poll(() => snapshot(page, ids), { message: keys }).not.toBe(before);
    expect(await lastDefault(page), keys).toBe("prevented");
    await expect(canvas(page), keys).toBeFocused();
  }

  // F2 renames the selection in the layers panel; "Place image…" opens the file picker.
  await page.keyboard.press("Control+z");
  await select(page, [named.A ?? ""]);
  await canvas(page).focus();
  await page.keyboard.press("F2");
  await expect(page.getByRole("textbox", { name: "Layer name" })).toBeFocused();
  await page.keyboard.press("Escape");
  await canvas(page).focus();
  const chooser = page.waitForEvent("filechooser");
  await page.keyboard.press("Control+Shift+k");
  await chooser;
  expect(await lastDefault(page)).toBe("prevented");
});

test("t23 Alt+L and Alt+P toggle the panels; Mod+/ and ? open the dialog", async ({ page }) => {
  await open(page);
  const layers = page.getByRole("complementary", { name: "Layers" });
  const properties = page.getByRole("complementary", { name: "Properties" });
  await canvas(page).focus();
  await page.keyboard.press("Alt+l");
  await expect(layers).toBeHidden();
  await page.keyboard.press("Alt+l");
  await expect(layers).toBeVisible();
  await page.keyboard.press("Alt+p");
  await expect(properties).toBeHidden();
  await page.keyboard.press("Alt+p");
  await expect(properties).toBeVisible();

  const dialog = page.getByRole("dialog", { name: "Keyboard shortcuts" });
  await canvas(page).focus();
  await page.keyboard.press("Control+Slash");
  await expect(dialog).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(dialog).toBeHidden();
  await canvas(page).focus();
  await page.keyboard.press("Shift+Slash");
  await expect(dialog).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(dialog).toBeHidden();
});

test.describe("t23 on an Apple platform", () => {
  test.beforeEach(async ({ page }) => {
    await page.addInitScript(() => {
      Object.defineProperty(Navigator.prototype, "platform", {
        get: () => "MacIntel",
        configurable: true,
      });
    });
  });

  test("Cmd runs the commands, Ctrl does not, and menus show symbols", async ({ page }) => {
    await open(page);
    const ids = await scene(page);
    await select(page, [ids[1] ?? ""]);
    const count = () =>
      page.evaluate(() => window.chromavelTestHooks?.stores().Selection.ids.length);
    await canvas(page).focus();
    await page.keyboard.press("Control+a");
    await page.waitForTimeout(100);
    expect(await count()).toBe(1);
    await page.keyboard.press("Meta+a");
    await expect.poll(count).toBe(3);

    const rows = () => page.evaluate(() => window.chromavelTestHooks?.stores().LayerTree.length);
    const before = (await rows()) ?? 0;
    await page.keyboard.press("Control+d");
    await page.waitForTimeout(100);
    expect(await rows()).toBe(before);
    await page.keyboard.press("Meta+d");
    await expect.poll(rows).toBe(before + 3);
    // Ctrl+Y is not Redo on Apple platforms; Cmd+Shift+Z is.
    await page.keyboard.press("Meta+z");
    await expect.poll(rows).toBe(before);
    await page.keyboard.press("Control+y");
    await page.waitForTimeout(100);
    expect(await rows()).toBe(before);
    await page.keyboard.press("Meta+Shift+z");
    await expect.poll(rows).toBe(before + 3);

    const menus = page.getByRole("toolbar", { name: "Menus" });
    await menus.getByRole("button", { name: "Edit" }).click();
    await expect(page.getByRole("menuitem", { name: "Copy", exact: true })).toContainText("⌘C");
    await expect(page.getByRole("menuitem", { name: "Paste in place", exact: true })).toContainText(
      "⇧⌘V",
    );
  });
});

/** Every menu item's title and shown shortcut, among the open menus. */
async function shownShortcuts(page: Page): Promise<[string, string][]> {
  return page.evaluate(() =>
    [...document.querySelectorAll("[role=menuitem]")].flatMap((item) => {
      const kbd = item.querySelector("kbd");
      if (kbd === null) return [];
      const label = item.querySelector("[slot=label]")?.textContent ?? "";
      return [[label.trim(), kbd.textContent.trim()] as [string, string]];
    }),
  );
}

test("t23 every shortcut a menu shows is in the reference dialog with the same text", async ({
  page,
}) => {
  await open(page);
  const ids = await scene(page);
  await select(page, ids);
  const menus = page.getByRole("toolbar", { name: "Menus" });
  const names = await menus.getByRole("button").allTextContents();
  const shown: [string, string][] = [];
  for (const name of names) {
    await menus.getByRole("button", { name, exact: true }).click();
    await expect(page.getByRole("menu").first()).toBeVisible();
    shown.push(...(await shownShortcuts(page)));
    // Submenus: open each and read it too.
    const triggers = page.locator("[role=menuitem][aria-haspopup]");
    for (let index = 0; index < (await triggers.count()); index += 1) {
      await triggers.nth(index).hover();
      await expect(page.getByRole("menu")).toHaveCount(2);
      shown.push(...(await shownShortcuts(page)));
      await page.keyboard.press("ArrowLeft");
    }
    await page.keyboard.press("Escape");
    await expect(page.getByRole("menu")).toHaveCount(0);
  }
  expect(shown.length).toBeGreaterThan(20);

  await canvas(page).focus();
  await page.keyboard.press("Control+Slash");
  const dialog = page.getByRole("dialog", { name: "Keyboard shortcuts" });
  await expect(dialog).toBeVisible();
  const listed = await dialog.evaluate((element) =>
    [...element.querySelectorAll("tbody tr")].map((row) => {
      const [title, keys] = row.querySelectorAll("td");
      return {
        title: title?.textContent.trim() ?? "",
        keys: [...(keys?.querySelectorAll("kbd > [aria-hidden]") ?? [])].map((kbd) =>
          kbd.textContent.trim(),
        ),
      };
    }),
  );
  for (const [shownTitle, keys] of shown) {
    // Undo and Redo name the step in menus ("Undo Insert layer"); the dialog names the command.
    const title = shownTitle.replace(/^(Undo|Redo) .*/, "$1");
    const row = listed.find((entry) => entry.title === title);
    expect(row, `${title} in the dialog`).toBeDefined();
    expect(row?.keys, title).toContain(keys);
  }
});

/** SPEC-EDT-011's six view shortcuts and the option each toggles (FR-51). */
const VIEW_SHORTCUTS: [keys: string, option: string, title: string, shown: string][] = [
  ["Shift+R", "rulers", "Rulers", "Shift+R"],
  ["Control+Quote", "grid", "Layout grid", "Ctrl+'"],
  ["Control+Shift+Quote", "pixelGrid", "Pixel grid", "Ctrl+Shift+'"],
  ["Control+Semicolon", "guides", "Guides", "Ctrl+;"],
  ["Control+Alt+Semicolon", "guidesLocked", "Lock guides", "Ctrl+Alt+;"],
  ["Control+Shift+Semicolon", "snapping", "Snapping", "Ctrl+Shift+;"],
];

test("t28 the view shortcuts and Mod+K have their effect on the canvas and the browser does nothing", async ({
  page,
}) => {
  await open(page);
  await watchDefaults(page);
  const options = () =>
    page.evaluate(
      () => window.chromavelTestHooks?.stores().ViewOptions.options as Record<string, unknown>,
    );
  for (const [keys, option] of VIEW_SHORTCUTS) {
    await canvas(page).focus();
    const before = (await options())[option];
    await page.keyboard.press(keys);
    await expect.poll(async () => (await options())[option], { message: keys }).toBe(!before);
    expect(await lastDefault(page), keys).toBe("prevented");
    await expect(canvas(page), keys).toBeFocused();
    // Back as it was, for the next.
    await page.keyboard.press(keys);
    await expect.poll(async () => (await options())[option], { message: keys }).toBe(before);
  }
  // Mod+K opens the palette instead of the browser's search, and closes it again.
  await canvas(page).focus();
  await page.keyboard.press("Control+K");
  const palette = page.getByRole("dialog", { name: "Command palette" });
  await expect(palette).toBeVisible();
  expect(await lastDefault(page)).toBe("prevented");
  await page.keyboard.press("Control+K");
  await expect(palette).toHaveCount(0);
  expect(await lastDefault(page)).toBe("prevented");
  await expect(canvas(page)).toBeFocused();
});

test("t28 the View and Help menus show the new shortcuts, and the reference lists the canvas keys", async ({
  page,
}) => {
  await open(page);
  const menus = page.getByRole("toolbar", { name: "Menus" });
  await menus.getByRole("button", { name: "View" }).click();
  for (const [, , title, shown] of VIEW_SHORTCUTS) {
    await expect(
      page.getByRole("menuitemcheckbox", { name: title, exact: true }),
      title,
    ).toContainText(shown);
  }
  await page.keyboard.press("Escape");
  await menus.getByRole("button", { name: "Help" }).click();
  await expect(page.getByRole("menuitem", { name: "Command palette…", exact: true })).toContainText(
    "Ctrl+K",
  );
  await page.keyboard.press("Escape");

  await canvas(page).focus();
  await page.keyboard.press("Control+Slash");
  const reference = page.getByRole("dialog", { name: "Keyboard shortcuts" });
  await expect(reference).toBeVisible();
  for (const row of [
    "While dragging: move without snapping",
    "Add a guide",
    "Command palette…",
    ...VIEW_SHORTCUTS.map(([, , title]) => title),
  ]) {
    await expect(reference.getByRole("row").filter({ hasText: row }).first(), row).toBeVisible();
  }
});
