// SPEC-EDT-009 T-11: import and pack with the real WebAssembly module in Node, on the
// in-memory OPFS and `fake-indexeddb`. The version 1 fixture is imported, packed again and
// read back; a file imported twice gets two `DocumentId`s; damaged, foreign and too-new
// files are refused with their `format.*` codes and store nothing; the 1 GiB bound is
// checked with a lowered limit. Needs `just build-wasm` (which `just check` runs first).
import { beforeAll, expect, test } from "vitest";

import init, * as wasm from "#engine-wasm";

import type { ProjectAnswers, ProjectRequest } from "./messages";
import { performProject, type ProjectStorage, wasmProjectModule } from "./serve";
import { memoryStorage, TEST_START } from "./testing";

// Node's file system, without Node's types in this package.
const fs = (
  globalThis as unknown as {
    process: { getBuiltinModule(id: "node:fs"): { readFileSync: (path: URL) => Uint8Array } };
  }
).process.getBuiltinModule("node:fs");
const readFileSync = fs.readFileSync;

const FIXTURE = new URL(
  "../../../../tests/fixtures/format/v1/all-kinds.chromavel",
  import.meta.url,
);
const FIXTURE_ASSET = "b722cba95d07726382fd3aff0c04046648f06b0e1ad90d39e9fc1cf1e248c087";
const module = wasmProjectModule(wasm);

beforeAll(async () => {
  await init({
    module_or_path: readFileSync(new URL("../../wasm/chromavel_engine_bg.wasm", import.meta.url)),
  });
});

function fixture(): Uint8Array {
  return new Uint8Array(readFileSync(FIXTURE));
}

async function run<T extends ProjectRequest["type"]>(
  storage: ProjectStorage,
  request: Extract<ProjectRequest, { type: T }>,
): Promise<ProjectAnswers[T]> {
  const steps = performProject(request, storage);
  for (;;) {
    const next = await steps.next();
    if (next.done === true) return next.value as ProjectAnswers[T];
  }
}

// CRC-32 and a zip of stored entries, to write a file the fixture cannot provide.
function crc32(bytes: Uint8Array): number {
  let crc = 0xffffffff;
  for (const byte of bytes) {
    crc ^= byte;
    for (let bit = 0; bit < 8; bit += 1) crc = crc & 1 ? (crc >>> 1) ^ 0xedb88320 : crc >>> 1;
  }
  return (crc ^ 0xffffffff) >>> 0;
}

function zip(entries: [string, string][]): Uint8Array {
  const encoder = new TextEncoder();
  const parts: number[] = [];
  const central: number[] = [];
  const u16 = (out: number[], value: number): void => {
    out.push(value & 0xff, (value >>> 8) & 0xff);
  };
  const u32 = (out: number[], value: number): void => {
    u16(out, value & 0xffff);
    u16(out, (value >>> 16) & 0xffff);
  };
  for (const [name, text] of entries) {
    const nameBytes = encoder.encode(name);
    const data = encoder.encode(text);
    const crc = crc32(data);
    const offset = parts.length;
    const header = (out: number[], signature: number, centralEntry: boolean): void => {
      u32(out, signature);
      if (centralEntry) u16(out, 20);
      for (const value of [20, 0, 0, 0, 0x21]) u16(out, value);
      u32(out, crc);
      u32(out, data.length);
      u32(out, data.length);
      u16(out, nameBytes.length);
      u16(out, 0);
    };
    header(parts, 0x04034b50, false);
    parts.push(...nameBytes, ...data);
    header(central, 0x02014b50, true);
    for (const value of [0, 0, 0]) u16(central, value);
    u32(central, 0);
    u32(central, offset);
    central.push(...nameBytes);
  }
  const end: number[] = [];
  u32(end, 0x06054b50);
  for (const value of [0, 0, entries.length, entries.length]) u16(end, value);
  u32(end, central.length);
  u32(end, parts.length);
  u16(end, 0);
  return new Uint8Array([...parts, ...central, ...end]);
}

test("the version 1 fixture is imported with its asset, record and report, and packed again", async () => {
  const { fs, storage } = await memoryStorage({ module });
  const { record, report } = await run(storage, {
    type: "import",
    name: "all-kinds.chromavel",
    bytes: fixture(),
  });
  expect(record).toMatchObject({
    created: "2026-12-16T09:00:00.000Z",
    modified: new Date(TEST_START).toISOString(),
    exported: true,
    formatVersion: wasm.formatVersion(),
    assets: [FIXTURE_ASSET],
    saveSeq: 0,
  });
  expect(record.documentId).toBe("00000000000000000000000000000001");
  expect(report).toMatchObject({ sourceVersion: 1, missingAssets: [], damagedAssets: [] });
  expect(fs.bytes(`assets/${FIXTURE_ASSET}`)?.length).toBe(101);

  const stored = (await run(storage, { type: "read", id: record.id })).bytes;
  if (stored === null) throw new Error("no stored document");
  expect(module.documentSummary(stored, record.formatVersion).name).toBe(record.name);

  const packed = await run(storage, { type: "pack", id: record.id });
  expect(packed.missing).toBe(0);
  const archive = wasm.ProjectArchive.open(packed.file);
  try {
    expect(archive.assets()).toEqual([FIXTURE_ASSET]);
    expect(archive.manifest().created).toBe(record.created);
    const summary = module.documentSummary(archive.document(), archive.documentVersion());
    expect(summary.documentId).toBe(record.documentId);
    expect(summary.name).toBe(record.name);
  } finally {
    archive.free();
  }
});

test("a file imported twice gives two DocumentIds", async () => {
  const { storage } = await memoryStorage({ module });
  const first = await run(storage, { type: "import", name: "a", bytes: fixture() });
  const second = await run(storage, { type: "import", name: "a", bytes: fixture() });
  expect(first.record.documentId).not.toBe(second.record.documentId);
  expect(first.record.id).not.toBe(second.record.id);
  expect(second.record.name).toBe(first.record.name);
});

test("damaged, foreign and too-new files give their format codes and store nothing", async () => {
  const { fs, storage } = await memoryStorage({ module });
  const manifest = JSON.stringify({
    format: "chromavel",
    format_version: 999,
    generator: { name: "Chromavel", version: "9.0.0" },
    document_id: "00000000000000000000000000000002",
    created: "2026-12-16T09:00:00Z",
    modified: "2026-12-16T09:30:00Z",
  });
  const cases: [Uint8Array, RegExp][] = [
    [fixture().slice(0, Math.floor(fixture().length / 2)), /^format\./],
    [new TextEncoder().encode("just some text, renamed to .chromavel"), /^format\./],
    [
      zip([
        ["manifest.json", manifest],
        ["document.json", "{}"],
      ]),
      /^format\.too_new$/,
    ],
  ];
  for (const [bytes, code] of cases) {
    const failure = await run(storage, { type: "import", name: "bad", bytes }).catch(
      (reason: unknown) => reason,
    );
    expect((failure as { code: string }).code).toMatch(code);
  }
  expect(await run(storage, { type: "list" })).toEqual([]);
  expect(fs.names("projects") ?? []).toEqual([]);
});

test("the size bound refuses a file to import and one to pack (lowered limit)", async () => {
  const { storage } = await memoryStorage({ module, maxProjectFile: 1000 });
  await expect(
    run(storage, { type: "import", name: "big", bytes: fixture() }),
  ).rejects.toMatchObject({
    code: "project.too_large",
  });
  const created = await run(storage, {
    type: "create",
    params: {
      name: "Small",
      pageName: "Page 1",
      artboardName: "Artboard",
      artboardSize: [100, 100],
    },
  });
  storage.maxProjectFile = 10;
  await expect(run(storage, { type: "pack", id: created.id })).rejects.toMatchObject({
    code: "project.too_large",
  });
});

test("create, rename and duplicate with the real engine", async () => {
  const { storage } = await memoryStorage({ module });
  const created = await run(storage, {
    type: "create",
    params: {
      name: "Poster",
      pageName: "Page 1",
      artboardName: "Artboard",
      artboardSize: [1080, 1350],
    },
  });
  expect(created).toMatchObject({ name: "Poster", artboard: [1080, 1350], assets: [] });
  const renamed = await run(storage, { type: "rename", id: created.id, name: "Flyer" });
  expect(renamed).toMatchObject({ name: "Flyer", documentId: created.documentId, saveSeq: 1 });
  await expect(
    run(storage, { type: "rename", id: created.id, name: "x".repeat(201) }),
  ).rejects.toMatchObject({
    code: "document.invalid_name",
  });
  const copy = await run(storage, { type: "duplicate", id: created.id, name: "Flyer copy" });
  expect(copy.name).toBe("Flyer copy");
  expect(copy.documentId).not.toBe(created.documentId);
});
