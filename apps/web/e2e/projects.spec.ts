// SPEC-EDT-009 in the test-hooks build, stored designs from the home screen: the J3 journey
// (T-20), rename, duplicate, delete with the collection of unused assets (T-21), the
// new-design dialog's presets, custom size and "From image…" (T-22), and the keyboard-only
// flow with the accessibility checks of the home screen and its dialogs (T-29).
import {
  allSaved,
  artboardSize,
  drawScene,
  hooksReady,
  projectId,
  records,
  serialized,
  solidPng,
  storedDocument,
  storedDocumentName,
} from "./designs";
import { expect, type Page, standInGraphics, test } from "./fixtures";
import { expectNoAxeViolations, newDesign } from "./shell";

const PRESETS: [string, number, number][] = [
  ["Square post", 1080, 1080],
  ["Portrait post", 1080, 1350],
  ["Story", 1080, 1920],
  ["Wide post", 1200, 630],
  ["Presentation", 1920, 1080],
  ["Video thumbnail", 1280, 720],
  ["A4, 300 dpi", 2480, 3508],
  ["US Letter, 300 dpi", 2550, 3300],
  ["Poster 18 × 24 in, 300 dpi", 5400, 7200],
  ["Business card, 300 dpi", 1050, 600],
];

/** The card of design `name`; its link's name is the design's name and its time. */
function card(page: Page, name: string) {
  const escaped = name.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  return page
    .getByRole("list", { name: "Designs" })
    .getByRole("listitem")
    .filter({ has: page.getByRole("link", { name: new RegExp(`^${escaped} Edited`) }) });
}

async function openDialog(page: Page) {
  await page.goto("/");
  await page.getByRole("main").getByRole("button", { name: "New design" }).click();
  return page.getByRole("dialog", { name: "New design" });
}

/** The layer names of the open design. */
async function layerNames(page: Page): Promise<string[]> {
  await hooksReady(page);
  return page.evaluate(() =>
    (window.chromavelTestHooks?.stores().LayerTree ?? []).map((row) => row.name),
  );
}

async function documentId(page: Page): Promise<string | undefined> {
  await hooksReady(page);
  return page.evaluate(() => window.chromavelTestHooks?.stores().DocumentInfo?.id);
}

async function assetHashes(page: Page): Promise<string[]> {
  return page.evaluate(async () => (await window.chromavelTestHooks?.assets.list()) ?? []);
}

/** Opens the menu of the focused menu button and presses `Enter` on item `name`. */
async function chooseByKeyboard(page: Page, name: string) {
  // A menu that is still closing gives focus back to its trigger after it has gone.
  await expect(page.getByRole("menu")).toHaveCount(0);
  await page.keyboard.press("Enter");
  // The arrow keys move within the menu once it has taken focus.
  await expect(page.locator('[role="menuitem"]:focus')).toHaveCount(1);
  const item = page.getByRole("menuitem", { name, exact: true });
  for (let step = 0; step < 15; step++) {
    if (await item.evaluate((element) => element === document.activeElement).catch(() => false)) {
      break;
    }
    await page.keyboard.press("ArrowDown");
  }
  await expect(item).toBeFocused();
  await page.keyboard.press("Enter");
}

test("t20 the J3 journey: create, draw, close, find it on the home screen, reopen", async ({
  page,
  context,
}) => {
  const dialog = await openDialog(page);
  await dialog.getByRole("button", { name: "Create" }).click();
  await expect(page).toHaveURL(/\/edit\/[0-9a-f-]{36}$/);
  const id = projectId(page.url());
  await drawScene(page);
  await allSaved(page);
  const before = await serialized(page);
  const capture = (target: Page) =>
    target.evaluate(async () => {
      const image = await window.chromavelTestHooks?.capture({ kind: "export", scale: 0.25 });
      return image === undefined ? null : Array.from(image.rgba);
    });
  const drawn = await capture(page).catch(() => null);
  await page.close();

  const again = await context.newPage();
  await again.addInitScript(standInGraphics);
  await again.goto("/");
  const listed = card(again, "Untitled design");
  await expect(listed).toHaveCount(1);
  await expect(listed.locator("img")).toHaveCount(1);
  await expect(listed).toContainText("Edited");
  await listed.getByRole("link").click();
  await expect(again).toHaveURL(new RegExp(`/edit/${id}$`));
  await allSaved(again);
  expect(await serialized(again)).toEqual(before);
  expect(await again.evaluate(() => window.chromavelTestHooks?.stores().History.canUndo)).toBe(
    false,
  );
  // The same pixels where the browser draws (Chromium always does, through SwiftShader).
  if (drawn !== null) expect(await capture(again)).toEqual(drawn);
});

test("t21 rename, duplicate and delete; unused assets are collected after 24 h", async ({
  page,
}) => {
  const url = await newDesign(page);
  const id = projectId(url);
  // An image, so that deleting the design leaves an unused asset.
  const png = Array.from(solidPng(8, 8, [20, 200, 90]));
  await hooksReady(page);
  await page.evaluate(
    (bytes) =>
      window.chromavelTestHooks?.dispatch({
        type: "ImportImage",
        bytes: new Uint8Array(bytes),
        name: "dot.png",
      }),
    png,
  );
  // The editor's title: renamed, and undone by one undo.
  await page.getByRole("button", { name: "Rename design" }).click();
  const field = page.getByRole("textbox", { name: "Design name" });
  await field.fill("Poster");
  await field.press("Enter");
  await expect(page.getByRole("heading", { level: 1, name: "Poster" })).toBeVisible();
  await page.getByRole("application").focus();
  await page.keyboard.press("Control+Z");
  await expect(page.getByRole("heading", { level: 1, name: "Untitled design" })).toBeVisible();
  await page.keyboard.press("Control+Shift+Z");
  await expect(page.getByRole("heading", { level: 1, name: "Poster" })).toBeVisible();
  await allSaved(page);
  const names = await layerNames(page);
  const originalId = await documentId(page);

  // From the home screen: rename.
  await page.goto("/");
  await card(page, "Poster").getByRole("button", { name: "Actions for Poster" }).click();
  await page.getByRole("menuitem", { name: "Rename" }).click();
  const rename = page.getByRole("dialog", { name: "Rename design" });
  await rename.getByRole("textbox", { name: "Design name" }).fill("Flyer");
  await rename.getByRole("button", { name: "Rename" }).click();
  await expect(card(page, "Flyer")).toHaveCount(1);
  expect(await storedDocumentName(page, id)).toBe("Flyer");

  // Duplicate: the same content, another document.
  await card(page, "Flyer").getByRole("button", { name: "Actions for Flyer" }).click();
  await page.getByRole("menuitem", { name: "Duplicate" }).click();
  await expect(card(page, "Flyer copy")).toHaveCount(1);
  await card(page, "Flyer copy").getByRole("link").click();
  await expect(page.getByRole("heading", { level: 1, name: "Flyer copy" })).toBeVisible();
  await expect.poll(() => layerNames(page)).toEqual(names);
  expect(await documentId(page)).not.toBe(originalId);
  await page.goto("/");
  await expect(card(page, "Flyer copy")).toHaveCount(1);

  // Delete both, with confirmation; the image is then unused.
  const hashes = await assetHashes(page);
  expect(hashes).toHaveLength(1);
  for (const name of ["Flyer copy", "Flyer"]) {
    await card(page, name)
      .getByRole("button", { name: `Actions for ${name}` })
      .click();
    await page.getByRole("menuitem", { name: "Delete" }).click();
    const confirm = page.getByRole("alertdialog", { name: `Delete “${name}”?` });
    await expect(confirm.getByRole("button", { name: "Cancel" })).toBeFocused();
    await confirm.getByRole("button", { name: "Delete" }).click();
    await expect(card(page, name)).toHaveCount(0);
  }
  expect((await records(page)).map((record) => record.id)).not.toContain(id);
  expect(await storedDocument(page, id)).toBeNull();
  const later = (hours: number) => new Date(Date.now() + hours * 3_600_000).toISOString();
  await page.evaluate((now) => window.chromavelTestHooks?.projects.collect(now), later(23));
  expect(await assetHashes(page)).toEqual(hashes);
  await page.evaluate((now) => window.chromavelTestHooks?.projects.collect(now), later(25));
  expect(await assetHashes(page)).toEqual([]);

  // An unknown ID creates nothing.
  await page.goto("/edit/00000000-0000-4000-8000-000000000000");
  await expect(page.getByRole("heading", { level: 1, name: "Design not found" })).toBeVisible();
});

test("t22 each preset, a custom size and invalid sizes", async ({ page }) => {
  test.setTimeout(120_000);
  for (const [name, width, height] of PRESETS) {
    const dialog = await openDialog(page);
    await dialog.getByRole("option", { name: new RegExp(`^${name}`) }).click();
    await dialog.getByRole("button", { name: "Create" }).click();
    await expect(page).toHaveURL(/\/edit\/[0-9a-f-]{36}$/);
    await expect.poll(() => artboardSize(page), name).toEqual([width, height]);
  }
  const dialog = await openDialog(page);
  const widthField = dialog.getByRole("spinbutton", { name: "Width" });
  const heightField = dialog.getByRole("spinbutton", { name: "Height" });
  for (const invalid of ["0", "16385", "1.5", "wide"]) {
    await widthField.fill(invalid);
    await widthField.press("Enter");
    await expect(dialog.getByRole("button", { name: "Create" }), invalid).toBeDisabled();
  }
  await widthField.fill("640");
  await widthField.press("Enter");
  await heightField.fill("480");
  await heightField.press("Enter");
  await expect(dialog.getByRole("option", { name: /^Custom/ })).toHaveAttribute(
    "aria-selected",
    "true",
  );
  await dialog.getByRole("button", { name: "Create" }).click();
  await expect.poll(() => artboardSize(page)).toEqual([640, 480]);
});

test("t22 From image: the artboard has the image's size and the image covers it", async ({
  page,
}) => {
  const dialog = await openDialog(page);
  const chooser = page.waitForEvent("filechooser");
  await dialog.getByRole("button", { name: "From image…" }).click();
  await (
    await chooser
  ).setFiles({
    name: "Sunset.png",
    mimeType: "image/png",
    buffer: solidPng(1600, 900, [250, 120, 30]),
  });
  await expect(page.getByRole("heading", { level: 1, name: "Sunset" })).toBeVisible();
  await expect.poll(() => artboardSize(page)).toEqual([1600, 900]);
  const bounds = async () =>
    page.evaluate(async () => {
      const hooks = window.chromavelTestHooks;
      const image = hooks?.stores().LayerTree.find((row) => row.kind === "image");
      if (hooks === undefined || image === undefined) return null;
      const result = await hooks.query({ type: "GetNodeProps", id: image.id });
      if (result.type !== "NodeProps") return null;
      const node = result.node as unknown as { transform?: number[]; size: [number, number] };
      const [a = 1, b = 0, c = 0, d = 1, e = 0, f = 0] = node.transform ?? [];
      const [w, h] = node.size;
      const xs = [e, e + a * w, e + c * h, e + a * w + c * h];
      const ys = [f, f + b * w, f + d * h, f + b * w + d * h];
      return [Math.min(...xs), Math.min(...ys), Math.max(...xs), Math.max(...ys)].map(
        (value) => Math.round(value * 1000) / 1000,
      );
    });
  await expect.poll(bounds).toEqual([0, 0, 1600, 900]);
  await page.getByRole("application").focus();
  await page.keyboard.press("Control+Z");
  await expect.poll(bounds).toBeNull();
});

test("t29 the home screen and its dialogs by keyboard alone, without axe violations", async ({
  page,
  browserName,
}) => {
  test.skip(browserName === "firefox", "axe-core crashes Firefox's content process (TD-28)");
  await page.goto("/");
  await page.getByRole("main").getByRole("button", { name: "New design" }).focus();
  await page.keyboard.press("Enter");
  const dialog = page.getByRole("dialog", { name: "New design" });
  await expect(dialog.getByRole("textbox", { name: "Name" })).toBeFocused();
  await expectNoAxeViolations(page, "the new-design dialog");
  await page.keyboard.type("Keyboard");
  await page.keyboard.press("Tab");
  // The arrow keys choose a preset.
  await page.keyboard.press("ArrowUp");
  await expect(dialog.getByRole("option", { name: /^Wide post/ })).toHaveAttribute(
    "aria-selected",
    "true",
  );
  await page.keyboard.press("Tab");
  await expect(dialog.getByRole("spinbutton", { name: "Width" })).toBeFocused();
  await page.keyboard.press("Control+A");
  await page.keyboard.type("800");
  await page.keyboard.press("Enter");
  // Enter commits the field and keeps focus there (SPEC-EDT-006 FR-17); the Tab order
  // reaches "Create" after the fields and the other buttons.
  for (const name of ["Height", "From image…", "Cancel", "Create"]) {
    await page.keyboard.press("Tab");
    await expect(
      dialog.getByRole(name === "Height" ? "spinbutton" : "button", { name }),
    ).toBeFocused();
  }
  await page.keyboard.press("Enter");
  await expect(page.getByRole("heading", { level: 1, name: "Keyboard" })).toBeVisible();
  await expect.poll(() => artboardSize(page)).toEqual([800, 630]);
  await allSaved(page);

  // Back to the home screen from the File menu.
  await page.getByRole("button", { name: "File", exact: true }).focus();
  await chooseByKeyboard(page, "Back to your designs");
  await expect(page).toHaveURL(/\/$/);
  const actions = page.getByRole("button", { name: "Actions for Keyboard", exact: true });
  await expect(actions).toBeVisible();
  await expectNoAxeViolations(page, "the home screen with a design");

  await actions.focus();
  await chooseByKeyboard(page, "Rename");
  const rename = page.getByRole("dialog", { name: "Rename design" });
  await expect(rename.getByRole("textbox", { name: "Design name" })).toBeFocused();
  await expectNoAxeViolations(page, "the rename dialog");
  await page.keyboard.type("Keys");
  await page.keyboard.press("Enter");
  await expect(card(page, "Keys")).toHaveCount(1);

  await page.getByRole("button", { name: "Actions for Keys", exact: true }).focus();
  await chooseByKeyboard(page, "Duplicate");
  await expect(card(page, "Keys copy")).toHaveCount(1);
  // The duplicate's card settles (its thumbnail, the source's busy state) before the next menu.
  await expect(page.locator("li[aria-busy]")).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Actions for Keys", exact: true })).toBeEnabled();

  await expect(page.getByRole("menu")).toHaveCount(0);
  await page.getByRole("button", { name: "Actions for Keys", exact: true }).focus();
  const download = page.waitForEvent("download");
  await chooseByKeyboard(page, "Download");
  expect((await download).suggestedFilename()).toBe("Keys.chromavel");

  await page.getByRole("button", { name: "Actions for Keys copy" }).focus();
  await chooseByKeyboard(page, "Delete");
  const confirm = page.getByRole("alertdialog", { name: "Delete “Keys copy”?" });
  await expect(confirm.getByRole("button", { name: "Cancel" })).toBeFocused();
  await expectNoAxeViolations(page, "the delete dialog");
  await page.keyboard.press("Tab");
  await page.keyboard.press("Enter");
  await expect(card(page, "Keys copy")).toHaveCount(0);
  await expect(card(page, "Keys")).toHaveCount(1);
});
