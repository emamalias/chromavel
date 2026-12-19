// SPEC-EDT-009 T-7 and T-8, the index's part: records by ID, the list most recently
// modified first, the claim of the save sequence (FR-8) and a database of a newer
// version (TR-9), on `fake-indexeddb`.
import { IDBFactory } from "fake-indexeddb";
import { expect, test } from "vitest";

import { INDEX_DATABASE, ProjectIndex, type ProjectRecord } from "./index-db";

function record(id: string, modified: string, saveSeq = 0): ProjectRecord {
  return {
    id,
    name: `Design ${id}`,
    created: "2026-12-01T00:00:00.000Z",
    modified,
    size: 10,
    artboard: [1920, 1080],
    formatVersion: 1,
    documentId: `doc-${id}`,
    assets: [],
    thumbnail: null,
    thumbnailAt: null,
    saveSeq,
    exported: false,
  };
}

test("records are stored, read, listed most recently modified first, and deleted", async () => {
  const index = await ProjectIndex.open(new IDBFactory());
  expect(await index.list()).toEqual([]);
  await index.put(record("a", "2026-12-02T00:00:00.000Z"));
  await index.put(record("b", "2026-12-03T00:00:00.000Z"));
  await index.put(record("c", "2026-12-01T00:00:00.000Z"));
  expect((await index.list()).map((found) => found.id)).toEqual(["b", "a", "c"]);
  expect(await index.get("a")).toEqual(record("a", "2026-12-02T00:00:00.000Z"));
  expect(await index.get("missing")).toBeNull();
  await index.delete("b");
  await index.delete("missing");
  expect((await index.list()).map((found) => found.id)).toEqual(["a", "c"]);
});

test("a thumbnail is stored as a Blob", async () => {
  const index = await ProjectIndex.open(new IDBFactory());
  const thumbnail = new Blob([new Uint8Array([137, 80, 78, 71])], { type: "image/png" });
  await index.put({ ...record("a", "2026-12-02T00:00:00.000Z"), thumbnail });
  const stored = (await index.get("a"))?.thumbnail;
  expect(stored?.type).toBe("image/png");
  expect(new Uint8Array((await stored?.arrayBuffer()) ?? new ArrayBuffer(0))).toEqual(
    new Uint8Array([137, 80, 78, 71]),
  );
});

test("a claim with the current save sequence stores the next one", async () => {
  const index = await ProjectIndex.open(new IDBFactory());
  await index.put(record("a", "2026-12-02T00:00:00.000Z", 4));
  expect((await index.claim("a", 4)).saveSeq).toBe(5);
  expect((await index.get("a"))?.saveSeq).toBe(5);
  // Without an expected value (the home screen's actions), any value is claimed.
  expect((await index.claim("a")).saveSeq).toBe(6);
});

test("a claim with an old save sequence fails with project.conflict and changes nothing", async () => {
  const index = await ProjectIndex.open(new IDBFactory());
  await index.put(record("a", "2026-12-02T00:00:00.000Z", 4));
  await expect(index.claim("a", 3)).rejects.toMatchObject({
    code: "project.conflict",
    params: { saveSeq: 4 },
  });
  expect((await index.get("a"))?.saveSeq).toBe(4);
});

test("claiming or updating a missing record fails with project.storage_cleared", async () => {
  const index = await ProjectIndex.open(new IDBFactory());
  await expect(index.claim("a", 0)).rejects.toMatchObject({ code: "project.storage_cleared" });
  await expect(index.update("a", { name: "x" })).rejects.toMatchObject({
    code: "project.storage_cleared",
  });
  expect(await index.list()).toEqual([]);
});

test("update changes only the given fields", async () => {
  const index = await ProjectIndex.open(new IDBFactory());
  await index.put(record("a", "2026-12-02T00:00:00.000Z", 2));
  const updated = await index.update("a", { name: "Renamed", size: 99 });
  expect(updated).toEqual({
    ...record("a", "2026-12-02T00:00:00.000Z", 2),
    name: "Renamed",
    size: 99,
  });
  expect(await index.get("a")).toEqual(updated);
});

test("a database of a newer version makes storage unavailable (TR-9)", async () => {
  const factory = new IDBFactory();
  await new Promise<void>((resolve, reject) => {
    const request = factory.open(INDEX_DATABASE, 2);
    request.onsuccess = () => {
      request.result.close();
      resolve();
    };
    request.onerror = () => {
      reject(new Error("could not create the newer database"));
    };
  });
  await expect(ProjectIndex.open(factory)).rejects.toMatchObject({
    code: "project.storage_unavailable",
    params: { newer: true },
  });
});

test("an existing version 1 database keeps its records when opened again", async () => {
  const factory = new IDBFactory();
  const first = await ProjectIndex.open(factory);
  await first.put(record("a", "2026-12-02T00:00:00.000Z"));
  first.close();
  const second = await ProjectIndex.open(factory);
  expect((await second.list()).map((found) => found.id)).toEqual(["a"]);
});
