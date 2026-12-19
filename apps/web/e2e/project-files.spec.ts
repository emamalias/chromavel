// SPEC-EDT-009 in the test-hooks build, project files (T-26 and T-27 in part; the CLI's
// `validate` and `render` of the saved file and the fixture of the CLI's tests come with
// T-0238): "Save to file…" by `Mod`+`S` through a stubbed save picker, again through the
// kept handle without a picker, and as a download where there is no picker; the file opened
// from the home screen in a fresh context by "Open file…" and by `Mod`+`O`; a file that is
// not a project gives its message and stores nothing.
import { expect, type Page, standInGraphics, test } from "./fixtures";
import { newDesign } from "./shell";

/** The design with two named rectangles on its artboard, renamed to `name`. */
async function scene(page: Page, name: string) {
  await page.waitForFunction(() => window.chromavelTestHooks !== undefined);
  await page.evaluate(async (title) => {
    const hooks = window.chromavelTestHooks;
    if (hooks === undefined) throw new Error("no test hooks");
    const artboard = hooks.stores().LayerTree.find((row) => row.kind === "artboard");
    if (artboard === undefined) throw new Error("no artboard");
    for (const [label, x] of [
      ["Left", 40],
      ["Right", 300],
    ] as const) {
      await hooks.dispatch({
        type: "InsertNode",
        node: {
          name: label,
          kind: "shape",
          geometry: { type: "rectangle", corner_radii: [0, 0, 0, 0] },
          size: [100, 80],
          transform: [1, 0, 0, 1, x, 40],
          fill: { type: "solid", color: [0.2, 0.4, 0.8, 1] },
        } as never,
        parent: { node: artboard.id },
      });
    }
    await hooks.dispatch({ type: "SetDocumentName", name: title });
  }, name);
}

async function layerNames(page: Page): Promise<string[]> {
  return page.evaluate(() =>
    (window.chromavelTestHooks?.stores().LayerTree ?? []).map((row) => row.name),
  );
}

interface SavedFiles {
  savedFiles: { name: string; bytes: number[] }[];
  savePicks: () => number;
}

/** Replaces the save picker by one that keeps what is written in `window.savedFiles`. */
function stubSavePicker() {
  const saved: SavedFiles["savedFiles"] = [];
  let picks = 0;
  Object.assign(window, {
    savedFiles: saved,
    savePicks: () => picks,
    showSaveFilePicker: (options: { suggestedName: string }) => {
      picks += 1;
      const name = options.suggestedName;
      return Promise.resolve({
        name,
        createWritable: () =>
          Promise.resolve({
            write: async (blob: Blob) => {
              saved.push({ name, bytes: [...new Uint8Array(await blob.arrayBuffer())] });
            },
            close: () => Promise.resolve(),
          }),
      });
    },
  });
}

/** No pickers of the File System Access API, as in Firefox and Safari. */
function withoutPickers() {
  for (const name of ["showSaveFilePicker", "showOpenFilePicker"]) {
    Object.defineProperty(window, name, { value: undefined, configurable: true });
  }
}

async function projectCount(page: Page): Promise<number> {
  return page.evaluate(async () => (await window.chromavelTestHooks?.projects.list())?.length ?? 0);
}

test("t26 save to file through the picker, again without it, and open it elsewhere", async ({
  page,
  browser,
  browserName,
}) => {
  test.skip(browserName !== "chromium", "the save picker is Chromium's");
  await page.addInitScript(stubSavePicker);
  await newDesign(page);
  await scene(page, "Round trip");
  const names = await layerNames(page);
  await page.keyboard.press("Control+S");
  await expect(page.getByText("Saved to Round trip.chromavel")).toBeVisible();
  // FR-48: the kept handle, no second picker.
  await page.keyboard.press("Control+S");
  await page.waitForFunction(() => (window as unknown as SavedFiles).savedFiles.length === 2);
  expect(await page.evaluate(() => (window as unknown as SavedFiles).savePicks())).toBe(1);
  const bytes = await page.evaluate(
    () => (window as unknown as SavedFiles).savedFiles[1]?.bytes ?? [],
  );

  const other = await browser.newContext();
  const fresh = await other.newPage();
  await fresh.addInitScript(standInGraphics);
  await fresh.addInitScript(withoutPickers);
  await fresh.goto("/");
  const chooser = fresh.waitForEvent("filechooser");
  await fresh.getByRole("main").getByRole("button", { name: "Open file…" }).click();
  await (
    await chooser
  ).setFiles({
    name: "Round trip.chromavel",
    mimeType: "application/octet-stream",
    buffer: Buffer.from(bytes),
  });
  await expect(fresh).toHaveURL(/\/edit\/[0-9a-f-]{36}$/);
  await expect(fresh.getByRole("heading", { level: 1, name: "Round trip" })).toBeVisible();
  await fresh.waitForFunction(() => window.chromavelTestHooks !== undefined);
  await expect.poll(() => layerNames(fresh)).toEqual(names);
  await other.close();
});

test("t26 without a picker the file is downloaded and opens with Mod+O", async ({
  page,
  browser,
}) => {
  await page.addInitScript(withoutPickers);
  await newDesign(page);
  await scene(page, "Downloaded");
  const names = await layerNames(page);
  const download = page.waitForEvent("download");
  await page.keyboard.press("Control+S");
  const file = await download;
  expect(file.suggestedFilename()).toBe("Downloaded.chromavel");
  await expect(page.getByText("Saved to Downloaded.chromavel")).toBeVisible();
  const path = await file.path();

  const other = await browser.newContext();
  const fresh = await other.newPage();
  await fresh.addInitScript(standInGraphics);
  await fresh.addInitScript(withoutPickers);
  await fresh.goto("/");
  await fresh.getByRole("main").getByRole("button", { name: "Open file…" }).waitFor();
  const chooser = fresh.waitForEvent("filechooser");
  await fresh.keyboard.press("Control+O");
  await (await chooser).setFiles(path);
  await expect(fresh.getByRole("heading", { level: 1, name: "Downloaded" })).toBeVisible();
  await fresh.waitForFunction(() => window.chromavelTestHooks !== undefined);
  await expect.poll(() => layerNames(fresh)).toEqual(names);
  await other.close();
});

test("t27 a file that is not a project gives its message and stores nothing", async ({ page }) => {
  await page.addInitScript(withoutPickers);
  await newDesign(page);
  await page.waitForFunction(() => window.chromavelTestHooks !== undefined);
  const before = await projectCount(page);
  const chooser = page.waitForEvent("filechooser");
  await page.getByRole("button", { name: "File", exact: true }).click();
  await page.getByRole("menuitem", { name: "Open file…" }).click();
  await (
    await chooser
  ).setFiles({
    name: "notes.chromavel",
    mimeType: "text/plain",
    buffer: Buffer.from("not a design"),
  });
  await expect(page.getByText("notes.chromavel can't be opened")).toBeVisible();
  await expect(page.getByText("It is not a Chromavel design.")).toBeVisible();
  expect(await projectCount(page)).toBe(before);
  // The editor stays on its design.
  await expect(page).toHaveURL(/\/edit\/[0-9a-f-]{36}$/);
});
