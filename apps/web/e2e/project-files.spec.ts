// SPEC-EDT-009 in the test-hooks build, project files (T-26 and T-27 in part; the CLI's
// `validate` and `render` of the saved file and the fixture of the CLI's tests come with
// T-0238): "Save to file…" by `Mod`+`S` through a stubbed save picker, again through the
// kept handle without a picker, and as a download where there is no picker; the file opened
// from the home screen in a fresh context by "Open file…" and by `Mod`+`O`; a file that is
// not a project gives its message and stores nothing.
import { readFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";

import type { TestInfo } from "@playwright/test";

import { cli, hooksReady, serialized, solidPng, writeZip, zipEntries } from "./designs";
import { expect, type Page, standInGraphics, test } from "./fixtures";
import { encodePng } from "./png";
import { newDesign, workerGraphics } from "./shell";

/** The version 1 fixture the CLI's tests write (SPEC-ENG-004 T-5). */
const FIXTURE = fileURLToPath(
  new URL("../../../tests/fixtures/format/v1/all-kinds.chromavel", import.meta.url),
);

/** The scale of the export compared with the CLI's `render`. */
const SCALE = 0.25;

/** A text and an image added to the open design. */
async function textAndImage(page: Page) {
  const png = Array.from(solidPng(64, 48, [30, 160, 90]));
  await page.evaluate(async (bytes) => {
    const hooks = window.chromavelTestHooks;
    if (hooks === undefined) throw new Error("no test hooks");
    const artboard = hooks.stores().LayerTree.find((row) => row.kind === "artboard");
    if (artboard === undefined) throw new Error("no artboard");
    await hooks.dispatch({
      type: "InsertNode",
      node: {
        name: "Title",
        kind: "text",
        content: "Round",
        transform: [1, 0, 0, 1, 60, 200],
        style: {
          family: "Inter",
          weight: 400,
          italic: false,
          size: 72,
          fill: { type: "solid", color: [0, 0, 0, 1] },
        },
        box: { mode: "auto_width" },
        align: "start",
      } as never,
      parent: { node: artboard.id },
    });
    await hooks.dispatch({ type: "ImportImage", bytes: new Uint8Array(bytes), name: "photo.png" });
  }, png);
  await expect
    .poll(() =>
      page.evaluate(() =>
        (window.chromavelTestHooks?.stores().LayerTree ?? []).some((row) => row.kind === "image"),
      ),
    )
    .toBe(true);
}

/** The open design's first artboard exported, against the CLI's `render` of `file`. */
async function matchesCliRender(page: Page, testInfo: TestInfo, file: string, name: string) {
  const reference = testInfo.outputPath(`${name}-cli.png`);
  const rendered = cli(["render", file, "--scale", String(SCALE), "--output", reference]);
  expect(rendered.status, rendered.stderr).toBe(0);
  const image = await page.evaluate(async (scale) => {
    const hooks = window.chromavelTestHooks;
    if (hooks === undefined) throw new Error("no test hooks");
    const { width, height, rgba } = await hooks.capture({ kind: "export", scale });
    return { width, height, rgba: Array.from(rgba) };
  }, SCALE);
  const actual = testInfo.outputPath(`${name}-editor.png`);
  const { writeFile } = await import("node:fs/promises");
  await writeFile(actual, encodePng(image.width, image.height, image.rgba));
  const compared = cli([
    "compare",
    reference,
    actual,
    "--tolerance",
    "cross-backend",
    "--difference",
    testInfo.outputPath(`${name}-difference.png`),
  ]);
  expect(compared.status, `${compared.stdout}${compared.stderr}`).toBe(0);
}

/** Opens `file` from the home screen's "Open file…". */
async function openFromHome(page: Page, file: { name: string; buffer: Buffer } | string) {
  // The file input, also where Chromium offers the open picker.
  await page.addInitScript(withoutPickers);
  await page.goto("/");
  const chooser = page.waitForEvent("filechooser");
  await page.getByRole("main").getByRole("button", { name: "Open file…" }).click();
  await (
    await chooser
  ).setFiles(
    typeof file === "string"
      ? file
      : { name: file.name, mimeType: "application/octet-stream", buffer: file.buffer },
  );
}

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
}, testInfo) => {
  await page.addInitScript(withoutPickers);
  await newDesign(page);
  await scene(page, "Downloaded");
  await textAndImage(page);
  const names = await layerNames(page);
  const download = page.waitForEvent("download");
  await page.keyboard.press("Control+S");
  const file = await download;
  expect(file.suggestedFilename()).toBe("Downloaded.chromavel");
  await expect(page.getByText("Saved to Downloaded.chromavel")).toBeVisible();
  // The CLI tells a project file from a script by its extension.
  const path = testInfo.outputPath("Downloaded.chromavel");
  await file.saveAs(path);
  // The CLI accepts the file, with its image, and draws what the editor draws.
  const validated = cli(["validate", path]);
  expect(validated.status, validated.stderr).toBe(0);
  expect(validated.stdout).toContain("1 asset(s)");
  expect(validated.stdout).not.toContain("missing");
  if (await workerGraphics(page)) await matchesCliRender(page, testInfo, path, "downloaded");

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

test("t26 the CLI's version 1 fixture opens as it migrates", async ({ page }, testInfo) => {
  // The CLI's own migration of the fixture is the reference.
  const converted = testInfo.outputPath("all-kinds.chromavel");
  const result = cli(["convert", FIXTURE, converted]);
  expect(result.status, result.stderr).toBe(0);
  const expected = JSON.parse(
    zipEntries(await readFile(converted))
      .get("document.json")
      ?.toString("utf8") ?? "null",
  ) as Record<string, unknown>;

  await openFromHome(page, FIXTURE);
  await expect(page.getByRole("heading", { level: 1, name: "All kinds" })).toBeVisible();
  await hooksReady(page);
  const opened = JSON.parse(Buffer.from(await serialized(page)).toString("utf8")) as Record<
    string,
    unknown
  >;
  expect(opened).toEqual(expected);
});

test("t27 a truncated file and one of a newer format give their messages", async ({ page }) => {
  const fixture = await readFile(FIXTURE);
  await page.goto("/");
  await hooksReady(page);
  const before = await projectCount(page);

  await openFromHome(page, {
    name: "cut.chromavel",
    buffer: fixture.subarray(0, Math.floor(fixture.length / 2)),
  });
  await expect(page.getByText("cut.chromavel can't be opened")).toBeVisible();
  // Without the end of the archive there is no ZIP to read.
  await expect(page.getByText("It is not a Chromavel design.")).toBeVisible();

  const entries = zipEntries(fixture);
  const manifest = JSON.parse(entries.get("manifest.json")?.toString("utf8") ?? "{}") as Record<
    string,
    unknown
  >;
  entries.set("manifest.json", Buffer.from(JSON.stringify({ ...manifest, format_version: 999 })));
  await openFromHome(page, { name: "future.chromavel", buffer: writeZip(entries) });
  await expect(page.getByText("future.chromavel can't be opened")).toBeVisible();
  await expect(
    page.getByText(
      "It was saved by a newer version of Chromavel (format version 999); this version opens up to format version 1.",
    ),
  ).toBeVisible();
  await hooksReady(page);
  expect(await projectCount(page)).toBe(before);
});

test("t27 a file with a missing image opens with its notice and the icon", async ({
  page,
}, testInfo) => {
  const entries = zipEntries(await readFile(FIXTURE));
  for (const name of [...entries.keys()]) {
    if (name.startsWith("assets/")) entries.delete(name);
  }
  const file = testInfo.outputPath("missing.chromavel");
  const { writeFile } = await import("node:fs/promises");
  await writeFile(file, writeZip(entries));

  await openFromHome(page, file);
  await expect(page.getByRole("heading", { level: 1, name: "All kinds" })).toBeVisible();
  await expect(page.getByText("1 image was missing or damaged in the file.")).toBeVisible();
  await hooksReady(page);
  await expect
    .poll(() =>
      page.evaluate(() => window.chromavelTestHooks?.stores().DocumentInfo?.missingAssets.length),
    )
    .toBe(1);
  // The placeholder draws the missing-image icon as the CLI's export does.
  if (await workerGraphics(page)) await matchesCliRender(page, testInfo, file, "missing");
});
