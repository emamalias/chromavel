// SPEC-EDT-009 T-7, T-8 and T-10: the project requests of the job worker on the
// in-memory OPFS, `fake-indexeddb` and the fake engine functions of `testing.ts`. The
// real module runs in `wasm.test.ts` (T-11).
import { describe, expect, test, vi } from "vitest";

import type { ProjectRecord } from "./index-db";
import type { ProjectAnswers, ProjectRequest } from "./messages";
import { COLLECT_AGE_MS, performProject, type ProjectStorage } from "./serve";
import {
  decodeJson,
  encodeJson,
  type FakeDocument,
  fakeProjectFile,
  memoryStorage,
  TEST_START,
} from "./testing";

const HOUR = 60 * 60 * 1000;
const HASH_A = "a".repeat(64);
const HASH_B = "b".repeat(64);
const HASH_C = "c".repeat(64);

/** Runs `request` to its end; `steps` counts the yields between its steps. */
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

async function steps(storage: ProjectStorage, request: ProjectRequest): Promise<number> {
  const generator = performProject(request, storage);
  let count = 0;
  while ((await generator.next()).done !== true) count += 1;
  return count;
}

async function failure(promise: Promise<unknown>): Promise<unknown> {
  try {
    await promise;
  } catch (reason) {
    return reason;
  }
  throw new Error("expected a failure");
}

const PARAMS = {
  name: "Poster",
  pageName: "Page 1",
  artboardName: "Artboard 1",
  artboardSize: [1080, 1350] as [number, number],
};

function document(bytes: Uint8Array | null): FakeDocument {
  if (bytes === null) throw new Error("no document");
  return decodeJson(bytes) as FakeDocument;
}

async function withDocument(
  storage: ProjectStorage,
  content: Partial<FakeDocument> = {},
): Promise<ProjectRecord> {
  const created = await run(storage, { type: "create", params: PARAMS });
  const bytes = encodeJson({
    ...document((await run(storage, { type: "read", id: created.id })).bytes),
    ...content,
  });
  return run(storage, { type: "save", id: created.id, saveSeq: 0, bytes, formatVersion: 1 });
}

describe("create and delete (FR-7, T-7)", () => {
  test("create writes the document, then a record of its summary", async () => {
    const { fs, storage } = await memoryStorage();
    const created = await run(storage, { type: "create", params: PARAMS });
    expect(created).toMatchObject({
      id: "00000000-0000-4000-8000-000000000001",
      name: "Poster",
      artboard: [1080, 1350],
      formatVersion: 1,
      documentId: "doc-1",
      assets: [],
      thumbnail: null,
      saveSeq: 0,
      exported: false,
      created: new Date(TEST_START).toISOString(),
      modified: new Date(TEST_START).toISOString(),
    });
    const bytes = fs.bytes(`projects/${created.id}/document.json`);
    expect(created.size).toBe(bytes?.length);
    expect(document(bytes).name).toBe("Poster");
    expect(await run(storage, { type: "list" })).toEqual([created]);
    expect(await run(storage, { type: "get", id: created.id })).toEqual(created);
  });

  test("a failure between the document and the record leaves no record and no directory", async () => {
    const { fs, storage } = await memoryStorage();
    storage.index.put = () => Promise.reject(new DOMException("disk", "UnknownError"));
    await expect(run(storage, { type: "create", params: PARAMS })).rejects.toThrow();
    expect(await run(storage, { type: "list" })).toEqual([]);
    expect(fs.names("projects")).toEqual([]);
  });

  test("delete removes the record first; a failure after it leaves a directory that collect removes", async () => {
    const { fs, storage, advance } = await memoryStorage();
    const created = await run(storage, { type: "create", params: PARAMS });
    const remove = storage.files.remove.bind(storage.files);
    storage.files.remove = () => Promise.reject(new DOMException("disk", "UnknownError"));
    await expect(run(storage, { type: "delete", id: created.id })).rejects.toThrow();
    expect(await run(storage, { type: "get", id: created.id })).toBeNull();
    expect(fs.names("projects")).toEqual([created.id]);
    storage.files.remove = remove;
    advance(25 * HOUR);
    expect(await run(storage, { type: "collect" })).toEqual({ assets: 0, directories: 1 });
    expect(fs.names("projects")).toEqual([]);
  });

  test("delete removes the record and the directory with its partial files", async () => {
    const { fs, storage } = await memoryStorage();
    const created = await run(storage, { type: "create", params: PARAMS });
    fs.put(`projects/${created.id}/document.json.partial`, new Uint8Array([1]));
    expect(await run(storage, { type: "delete", id: created.id })).toBeNull();
    expect(await run(storage, { type: "list" })).toEqual([]);
    expect(fs.names("projects")).toEqual([]);
  });
});

describe("read", () => {
  test("gives the record and the bytes; an unknown ID fails with project.not_found", async () => {
    const { storage } = await memoryStorage();
    const created = await run(storage, { type: "create", params: PARAMS });
    const read = await run(storage, { type: "read", id: created.id });
    expect(read.record).toEqual(created);
    expect(document(read.bytes).documentId).toBe("doc-1");
    await expect(run(storage, { type: "read", id: "unknown" })).rejects.toMatchObject({
      code: "project.not_found",
    });
  });

  test("a project without a stored document reads as null bytes (FR-23)", async () => {
    const { storage } = await memoryStorage();
    const created = await run(storage, { type: "create", params: PARAMS });
    await storage.files.remove(created.id);
    expect((await run(storage, { type: "read", id: created.id })).bytes).toBeNull();
  });

  test("an unreadable document.next.json is removed; a readable one is used (FR-6)", async () => {
    const { fs, storage } = await memoryStorage();
    const created = await run(storage, { type: "create", params: PARAMS });
    fs.put(`projects/${created.id}/document.next.json`, new TextEncoder().encode("{damaged"));
    expect(document((await run(storage, { type: "read", id: created.id })).bytes).name).toBe(
      "Poster",
    );
    const newer = encodeJson({
      ...document(fs.bytes(`projects/${created.id}/document.json`)),
      name: "Newer",
    });
    fs.put(`projects/${created.id}/document.next.json`, newer);
    expect(document((await run(storage, { type: "read", id: created.id })).bytes).name).toBe(
      "Newer",
    );
    expect(fs.names(`projects/${created.id}`)).toEqual(["document.json"]);
  });
});

describe("the save sequence (FR-8, T-8)", () => {
  test("a save with the current saveSeq writes and returns the next, with the cached fields", async () => {
    const { fs, storage, advance } = await memoryStorage();
    const created = await run(storage, { type: "create", params: PARAMS });
    advance(1000);
    const bytes = encodeJson({
      documentId: "doc-1",
      name: "Renamed in the editor",
      assets: [HASH_B, HASH_A],
      artboard: [500, 400],
    } satisfies FakeDocument);
    const saved = await run(storage, {
      type: "save",
      id: created.id,
      saveSeq: 0,
      bytes,
      formatVersion: 1,
    });
    expect(saved).toMatchObject({
      saveSeq: 1,
      name: "Renamed in the editor",
      artboard: [500, 400],
      assets: [HASH_A, HASH_B],
      size: bytes.length,
      modified: new Date(TEST_START + 1000).toISOString(),
      created: created.created,
    });
    expect(fs.bytes(`projects/${created.id}/document.json`)).toEqual(bytes);
  });

  test("a second writer with the old value fails with project.conflict and writes nothing", async () => {
    const { fs, storage } = await memoryStorage();
    const created = await run(storage, { type: "create", params: PARAMS });
    const first = encodeJson({ documentId: "doc-1", name: "First", assets: [], artboard: null });
    await run(storage, {
      type: "save",
      id: created.id,
      saveSeq: 0,
      bytes: first,
      formatVersion: 1,
    });
    const second = encodeJson({ documentId: "doc-1", name: "Second", assets: [], artboard: null });
    await expect(
      run(storage, { type: "save", id: created.id, saveSeq: 0, bytes: second, formatVersion: 1 }),
    ).rejects.toMatchObject({ code: "project.conflict" });
    expect(fs.bytes(`projects/${created.id}/document.json`)).toEqual(first);
    expect((await run(storage, { type: "get", id: created.id }))?.saveSeq).toBe(1);
  });

  test("rename and duplicate claim: the editor's next save then conflicts", async () => {
    for (const request of [
      (id: string): ProjectRequest => ({ type: "rename", id, name: "Renamed" }),
      (id: string): ProjectRequest => ({ type: "duplicate", id, name: "Copy" }),
    ]) {
      const { storage } = await memoryStorage();
      const created = await run(storage, { type: "create", params: PARAMS });
      await steps(storage, request(created.id));
      expect((await run(storage, { type: "get", id: created.id }))?.saveSeq).toBe(1);
      const bytes = encodeJson({ documentId: "doc-1", name: "Editor", assets: [], artboard: null });
      await expect(
        run(storage, { type: "save", id: created.id, saveSeq: 0, bytes, formatVersion: 1 }),
      ).rejects.toMatchObject({ code: "project.conflict" });
    }
  });

  test("a missing record gives project.storage_cleared", async () => {
    const { storage } = await memoryStorage();
    const bytes = encodeJson({ documentId: "doc-1", name: "X", assets: [], artboard: null });
    await expect(
      run(storage, { type: "save", id: "gone", saveSeq: 0, bytes, formatVersion: 1 }),
    ).rejects.toMatchObject({ code: "project.storage_cleared" });
  });

  test.each([
    ["quota", "project.quota_exceeded"],
    ["io", "project.storage_failed"],
  ] as const)(
    "a %s failure gives %s with the claimed saveSeq; the document is intact",
    async (kind, code) => {
      const { fs, storage } = await memoryStorage();
      const created = await run(storage, { type: "create", params: PARAMS });
      const before = fs.bytes(`projects/${created.id}/document.json`);
      storage.faults.failWrites = kind;
      const bytes = encodeJson({ documentId: "doc-1", name: "Lost", assets: [], artboard: null });
      expect(
        await failure(
          run(storage, { type: "save", id: created.id, saveSeq: 0, bytes, formatVersion: 1 }),
        ),
      ).toMatchObject({ code, params: { saveSeq: 1 } });
      expect(fs.bytes(`projects/${created.id}/document.json`)).toEqual(before);
      // The writer goes on from the claimed value.
      storage.faults.failWrites = null;
      const saved = await run(storage, {
        type: "save",
        id: created.id,
        saveSeq: 1,
        bytes,
        formatVersion: 1,
      });
      expect(saved).toMatchObject({ saveSeq: 2, name: "Lost" });
    },
  );
});

describe("rename, duplicate, raw and the thumbnail (T-10)", () => {
  test("rename rewrites the stored document with the name; an invalid name changes nothing", async () => {
    const { fs, storage } = await memoryStorage();
    const created = await run(storage, { type: "create", params: PARAMS });
    const renamed = await run(storage, { type: "rename", id: created.id, name: "  Flyer  " });
    expect(renamed).toMatchObject({ name: "Flyer", saveSeq: 1, documentId: "doc-1" });
    expect(document(fs.bytes(`projects/${created.id}/document.json`)).name).toBe("Flyer");
    await expect(run(storage, { type: "rename", id: created.id, name: " " })).rejects.toMatchObject(
      {
        code: "document.invalid_name",
      },
    );
    expect((await run(storage, { type: "get", id: created.id }))?.saveSeq).toBe(1);
    await expect(run(storage, { type: "rename", id: "unknown", name: "x" })).rejects.toMatchObject({
      code: "project.not_found",
    });
  });

  test("duplicate makes a new project with a new DocumentId, the name, the assets and the thumbnail", async () => {
    const { storage, advance } = await memoryStorage();
    const source = await withDocument(storage, { assets: [HASH_A] });
    const png = new Uint8Array([137, 80, 78, 71]);
    await run(storage, { type: "setThumbnail", id: source.id, png });
    await run(storage, { type: "pack", id: source.id });
    advance(5000);
    const copy = await run(storage, { type: "duplicate", id: source.id, name: "Poster copy" });
    expect(copy).toMatchObject({
      name: "Poster copy",
      assets: [HASH_A],
      exported: false,
      saveSeq: 0,
      created: new Date(TEST_START + 5000).toISOString(),
      modified: new Date(TEST_START + 5000).toISOString(),
    });
    expect(copy.id).not.toBe(source.id);
    expect(copy.documentId).not.toBe(source.documentId);
    expect(new Uint8Array((await copy.thumbnail?.arrayBuffer()) ?? new ArrayBuffer(0))).toEqual(
      png,
    );
    expect((await run(storage, { type: "list" }))[0]?.id).toBe(copy.id);
  });

  test("raw gives the stored bytes as they are, or null", async () => {
    const { fs, storage } = await memoryStorage();
    const created = await run(storage, { type: "create", params: PARAMS });
    fs.put(`projects/${created.id}/document.json`, new TextEncoder().encode("garbage"));
    expect(await run(storage, { type: "raw", id: created.id })).toEqual(
      new TextEncoder().encode("garbage"),
    );
    await storage.files.remove(created.id);
    expect(await run(storage, { type: "raw", id: created.id })).toBeNull();
  });

  test("setThumbnail stores the PNG and its time; estimate gives the override", async () => {
    const { storage } = await memoryStorage();
    const created = await run(storage, { type: "create", params: PARAMS });
    const updated = await run(storage, {
      type: "setThumbnail",
      id: created.id,
      png: new Uint8Array([1]),
    });
    expect(updated.thumbnail?.type).toBe("image/png");
    expect(updated.thumbnailAt).toBe(new Date(TEST_START).toISOString());
    expect(await run(storage, { type: "estimate" })).toEqual({
      usage: 100,
      quota: 1000,
      persisted: false,
    });
    storage.faults.estimate = { usage: 950, quota: 1000 };
    expect(await run(storage, { type: "estimate" })).toEqual({
      usage: 950,
      quota: 1000,
      persisted: false,
    });
  });
});

describe("collecting unused assets (FR-61, T-10)", () => {
  async function assets(): Promise<Awaited<ReturnType<typeof memoryStorage>> & { id: string }> {
    const setup = await memoryStorage();
    const { fs, storage } = setup;
    const created = await withDocument(storage, { assets: [HASH_A] });
    fs.put(`assets/${HASH_A}`, new Uint8Array([1]), TEST_START - 48 * HOUR);
    fs.put(`assets/${HASH_B}`, new Uint8Array([2]), TEST_START - 48 * HOUR);
    fs.put(`assets/${HASH_C}`, new Uint8Array([3]), TEST_START - 1 * HOUR);
    fs.put(`assets/${HASH_C}.partial`, new Uint8Array([3]), TEST_START - 1 * HOUR);
    fs.put(`assets/${HASH_B}.partial`, new Uint8Array([2]), TEST_START - 48 * HOUR);
    fs.put("projects/orphan/document.json", new Uint8Array([4]), TEST_START - 48 * HOUR);
    fs.put("projects/young-orphan/document.json", new Uint8Array([5]), TEST_START - 1 * HOUR);
    return { ...setup, id: created.id };
  }

  test("deletes unreferenced assets and partial files older than 24 h, and old orphaned directories", async () => {
    const { fs, storage, id } = await assets();
    expect(await run(storage, { type: "collect" })).toEqual({ assets: 1, directories: 1 });
    expect(fs.names("assets")).toEqual([HASH_A, HASH_C, `${HASH_C}.partial`]);
    expect(fs.names("projects")).toEqual([id, "young-orphan"].sort());
  });

  test("a time 25 h ahead collects the young ones; 23 h ahead does not", async () => {
    const { fs, storage } = await assets();
    const at = (hours: number): string => new Date(TEST_START + hours * HOUR).toISOString();
    expect(await run(storage, { type: "collect", now: at(23) })).toEqual({
      assets: 1,
      directories: 1,
    });
    expect(fs.names("assets")).toContain(HASH_C);
    expect(await run(storage, { type: "collect", now: at(25) })).toEqual({
      assets: 1,
      directories: 1,
    });
    expect(fs.names("assets")).toEqual([HASH_A]);
    expect(COLLECT_AGE_MS).toBe(24 * HOUR);
  });

  test("nothing is deleted from the asset store while a record's assets are unknown", async () => {
    const { fs, storage, id } = await assets();
    await storage.index.update(id, { assets: null });
    expect(await run(storage, { type: "collect" })).toEqual({ assets: 0, directories: 1 });
    expect(fs.names("assets")).toHaveLength(5);
  });
});

describe("pack and import with the fake module (FR-18, FR-52)", () => {
  test("pack adds one asset per step, counts the missing ones and sets exported", async () => {
    const { fs, storage } = await memoryStorage();
    const created = await withDocument(storage, { assets: [HASH_A, HASH_B, HASH_C] });
    fs.put(`assets/${HASH_A}`, new Uint8Array([1]));
    fs.put(`assets/${HASH_C}`, new Uint8Array([3]));
    expect(await steps(storage, { type: "pack", id: created.id })).toBe(3);
    const packed = await run(storage, { type: "pack", id: created.id });
    expect(packed.missing).toBe(1);
    expect((await run(storage, { type: "get", id: created.id }))?.exported).toBe(true);
    expect(decodeJson(packed.file)).toMatchObject({ assets: { [HASH_A]: [1], [HASH_C]: [3] } });
  });

  test("pack of given bytes packs them instead of the stored document", async () => {
    const { storage } = await memoryStorage();
    const created = await run(storage, { type: "create", params: PARAMS });
    const bytes = encodeJson({ documentId: "doc-1", name: "Held", assets: [], artboard: null });
    const packed = await run(storage, { type: "pack", id: created.id, bytes, formatVersion: 1 });
    expect(decodeJson(packed.file)).toMatchObject({ document: { name: "Held" } });
  });

  test("pack of given bytes works without the record and when the index fails (FR-43)", async () => {
    const { storage } = await memoryStorage();
    const bytes = encodeJson({ documentId: "doc-1", name: "Kept", assets: [], artboard: null });
    const id = "00000000-0000-4000-8000-0000000000ff";
    const packed = await run(storage, { type: "pack", id, bytes, formatVersion: 1 });
    expect(decodeJson(packed.file)).toMatchObject({ document: { name: "Kept" } });

    const created = await run(storage, { type: "create", params: PARAMS });
    vi.spyOn(storage.index, "update").mockRejectedValue(
      new DOMException("full", "QuotaExceededError"),
    );
    const copy = await run(storage, {
      type: "pack",
      id: created.id,
      bytes: encodeJson({ documentId: "doc-2", name: "Copy", assets: [], artboard: null }),
      formatVersion: 1,
    });
    expect(decodeJson(copy.file)).toMatchObject({ document: { name: "Copy" } });
  });

  test("import stores the assets and a record with the file's times and thumbnail", async () => {
    const { fs, storage } = await memoryStorage();
    const file = fakeProjectFile(
      { documentId: "doc-file", name: "Imported", assets: [HASH_A, HASH_B], artboard: [10, 20] },
      { [HASH_A]: new Uint8Array([7]) },
      { created: "2026-11-01T12:00:00Z", thumbnail: new Uint8Array([9]) },
    );
    expect(await steps(storage, { type: "import", name: "a.chromavel", bytes: file })).toBe(1);
    const { record, report } = await run(storage, {
      type: "import",
      name: "a.chromavel",
      bytes: file,
    });
    expect(record).toMatchObject({
      name: "Imported",
      created: "2026-11-01T12:00:00.000Z",
      modified: new Date(TEST_START).toISOString(),
      exported: true,
      artboard: [10, 20],
    });
    expect(record.thumbnail?.type).toBe("image/png");
    expect(report).toMatchObject({ missingAssets: [HASH_B], clean: false });
    expect(fs.bytes(`assets/${HASH_A}`)).toEqual(new Uint8Array([7]));
  });

  test("a file imported twice gets a new DocumentId; a bad creation time becomes the present", async () => {
    const { storage } = await memoryStorage();
    const file = fakeProjectFile(
      { documentId: "doc-file", name: "Twice", assets: [], artboard: null },
      {},
      { created: "yesterday" },
    );
    const first = await run(storage, { type: "import", name: "t.chromavel", bytes: file });
    const second = await run(storage, { type: "import", name: "t.chromavel", bytes: file });
    expect(first.record.documentId).toBe("doc-file");
    expect(second.record.documentId).not.toBe("doc-file");
    expect(first.record.created).toBe(new Date(TEST_START).toISOString());
  });

  test("a file that is not a project stores nothing; one over the limit is too large", async () => {
    const { fs, storage } = await memoryStorage({ maxProjectFile: 100 });
    await expect(
      run(storage, { type: "import", name: "x", bytes: new TextEncoder().encode("text") }),
    ).rejects.toMatchObject({ code: "format.not_a_project" });
    await expect(
      run(storage, { type: "import", name: "x", bytes: new Uint8Array(101) }),
    ).rejects.toMatchObject({
      code: "project.too_large",
    });
    expect(await run(storage, { type: "list" })).toEqual([]);
    expect(fs.names("projects") ?? []).toEqual([]);
  });
});
