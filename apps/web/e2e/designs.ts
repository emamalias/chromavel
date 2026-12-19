// Helpers of the stored-design suites of SPEC-EDT-009 (`projects.spec.ts`,
// `autosave.spec.ts`, `project-storage.spec.ts`, `project-files.spec.ts`), through the test
// hooks of the test-hooks build.
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { crc32, inflateRawSync } from "node:zlib";

import { expect, type Page } from "./fixtures";
import { encodePng } from "./png";

/** Waits for the test hooks. */
export async function hooksReady(page: Page) {
  await page.waitForFunction(() => window.chromavelTestHooks !== undefined);
}

/** The project ID of an editor URL. */
export function projectId(url: string): string {
  return new URL(url).pathname.split("/").at(-1) ?? "";
}

/** Waits until the status bar says every change is stored. */
export async function allSaved(page: Page) {
  await expect(page.getByTestId("save-status")).toHaveText("All changes saved");
}

/** Renames the open design through the engine. */
export async function renameDesign(page: Page, name: string) {
  await hooksReady(page);
  await page.evaluate(
    (value) => window.chromavelTestHooks?.dispatch({ type: "SetDocumentName", name: value }),
    name,
  );
}

/** Two shapes and a text on the first artboard (the J3 journey's drawing). */
export async function drawScene(page: Page) {
  await hooksReady(page);
  await page.evaluate(async () => {
    const hooks = window.chromavelTestHooks;
    if (hooks === undefined) throw new Error("no test hooks");
    const artboard = hooks.stores().LayerTree.find((row) => row.kind === "artboard");
    if (artboard === undefined) throw new Error("no artboard");
    const nodes = [
      {
        name: "Left",
        kind: "shape",
        geometry: { type: "rectangle", corner_radii: [0, 0, 0, 0] },
        size: [300, 200],
        transform: [1, 0, 0, 1, 120, 120],
        fill: { type: "solid", color: [0.2, 0.4, 0.8, 1] },
      },
      {
        name: "Right",
        kind: "shape",
        geometry: { type: "ellipse" },
        size: [240, 240],
        transform: [1, 0, 0, 1, 900, 300],
        fill: { type: "solid", color: [0.9, 0.3, 0.2, 1] },
      },
      {
        name: "Title",
        kind: "text",
        content: "Hello",
        transform: [1, 0, 0, 1, 200, 600],
        style: {
          family: "Inter",
          weight: 400,
          italic: false,
          size: 96,
          fill: { type: "solid", color: [0, 0, 0, 1] },
        },
        box: { mode: "auto_width" },
        align: "start",
      },
    ];
    for (const node of nodes) {
      await hooks.dispatch({
        type: "InsertNode",
        node: node as never,
        parent: { node: artboard.id },
      });
    }
  });
}

/** `SerializeDocument` of the open design. */
export async function serialized(page: Page): Promise<number[]> {
  await hooksReady(page);
  return page.evaluate(async () => {
    const result = await window.chromavelTestHooks?.query({ type: "SerializeDocument" });
    if (result?.type !== "Document") throw new Error(`unexpected ${String(result?.type)}`);
    return Array.from(result.bytes);
  });
}

/** The stored document of project `id`, as the project store holds it; `null` without
 * one, and for a project that no longer exists. */
export async function storedDocument(page: Page, id: string): Promise<number[] | null> {
  await hooksReady(page);
  return page.evaluate(async (projectId) => {
    try {
      return (await window.chromavelTestHooks?.projects.raw(projectId)) ?? null;
    } catch (error) {
      if (String(error).includes("project.not_found")) return null;
      throw error;
    }
  }, id);
}

/** The `name` in the stored document of project `id`. */
export async function storedDocumentName(page: Page, id: string): Promise<string | undefined> {
  const bytes = await storedDocument(page, id);
  if (bytes === null) return undefined;
  const json = JSON.parse(Buffer.from(bytes).toString("utf8")) as { name?: string };
  return json.name;
}

/** The project records of the store. */
export async function records(page: Page) {
  await hooksReady(page);
  return page.evaluate(async () => (await window.chromavelTestHooks?.projects.list()) ?? []);
}

/** A PNG of `width` × `height` in one opaque color. */
export function solidPng(width: number, height: number, rgb: [number, number, number]): Buffer {
  const pixels: number[] = [];
  for (let index = 0; index < width * height; index++) pixels.push(...rgb, 255);
  return encodePng(width, height, pixels);
}

/** The first artboard's size in the open design. */
export async function artboardSize(page: Page): Promise<[number, number] | undefined> {
  await hooksReady(page);
  return page.evaluate(() => {
    const artboard = window.chromavelTestHooks?.stores().DocumentInfo?.artboards[0];
    return artboard === undefined ? undefined : artboard.size;
  });
}

/** The `chromavel` CLI of the debug build, which `just test-e2e` builds first. */
export const CLI = fileURLToPath(new URL("../../../target/debug/chromavel", import.meta.url));

/** Runs the CLI with `args`; its exit status and output. */
export function cli(args: string[]): { status: number | null; stdout: string; stderr: string } {
  const result = spawnSync(CLI, args, { encoding: "utf8" });
  expect(result.error, `run ${CLI}: build it with cargo build -p chromavel-cli`).toBeUndefined();
  return { status: result.status, stdout: result.stdout, stderr: result.stderr };
}

/** The entries of a `.chromavel` file (a ZIP archive), read from its central directory. */
export function zipEntries(file: Buffer): Map<string, Buffer> {
  let end = file.length - 22;
  while (end >= 0 && file.readUInt32LE(end) !== 0x06054b50) end -= 1;
  if (end < 0) throw new Error("not a ZIP archive");
  const entries = new Map<string, Buffer>();
  let at = file.readUInt32LE(end + 16);
  for (let entry = file.readUInt16LE(end + 10); entry > 0; entry--) {
    const method = file.readUInt16LE(at + 10);
    const size = file.readUInt32LE(at + 20);
    const nameLength = file.readUInt16LE(at + 28);
    const name = file.toString("utf8", at + 46, at + 46 + nameLength);
    const local = file.readUInt32LE(at + 42);
    const start = local + 30 + file.readUInt16LE(local + 26) + file.readUInt16LE(local + 28);
    const data = file.subarray(start, start + size);
    entries.set(name, method === 0 ? Buffer.from(data) : inflateRawSync(data));
    at += 46 + nameLength + file.readUInt16LE(at + 30) + file.readUInt16LE(at + 32);
  }
  return entries;
}

/** A ZIP archive of `entries`, stored without compression. */
export function writeZip(entries: Map<string, Buffer>): Buffer {
  const locals: Buffer[] = [];
  const central: Buffer[] = [];
  let offset = 0;
  for (const [name, data] of entries) {
    const fileName = Buffer.from(name, "utf8");
    const crc = crc32(data);
    const local = Buffer.alloc(30);
    local.writeUInt32LE(0x04034b50, 0);
    local.writeUInt16LE(20, 4);
    local.writeUInt32LE(crc, 14);
    local.writeUInt32LE(data.length, 18);
    local.writeUInt32LE(data.length, 22);
    local.writeUInt16LE(fileName.length, 26);
    const header = Buffer.alloc(46);
    header.writeUInt32LE(0x02014b50, 0);
    header.writeUInt16LE(20, 4);
    header.writeUInt16LE(20, 6);
    header.writeUInt32LE(crc, 16);
    header.writeUInt32LE(data.length, 20);
    header.writeUInt32LE(data.length, 24);
    header.writeUInt16LE(fileName.length, 28);
    header.writeUInt32LE(offset, 42);
    locals.push(local, fileName, data);
    central.push(header, fileName);
    offset += 30 + fileName.length + data.length;
  }
  const directory = Buffer.concat(central);
  const end = Buffer.alloc(22);
  end.writeUInt32LE(0x06054b50, 0);
  end.writeUInt16LE(entries.size, 8);
  end.writeUInt16LE(entries.size, 10);
  end.writeUInt32LE(directory.length, 12);
  end.writeUInt32LE(offset, 16);
  return Buffer.concat([...locals, directory, end]);
}

/** The `document.json` of a `.chromavel` file. */
export function documentOfFile(file: Buffer): { name?: string } {
  const json = zipEntries(file).get("document.json");
  if (json === undefined) throw new Error("no document.json");
  return JSON.parse(json.toString("utf8")) as { name?: string };
}
