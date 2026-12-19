// SPEC-EDT-009 T-6: the atomic write of a stored document (FR-5), its fallback without
// `move` (FR-6) and the partial files that are never read (FR-70), on the in-memory OPFS.
import { describe, expect, test } from "vitest";

import { noFaults, ProjectFiles } from "./store";
import { type FailPoint, MemoryFileSystem } from "./testing";

const ID = "00000000-0000-4000-8000-000000000001";
const DIR = `projects/${ID}`;
const OLD = new TextEncoder().encode("old document");
const NEW = new TextEncoder().encode("new document, longer");
const readable = (): boolean => true;

async function stored(withMove = true): Promise<{ fs: MemoryFileSystem; files: ProjectFiles }> {
  const fs = new MemoryFileSystem({ withMove });
  const files = new ProjectFiles(fs.root);
  await files.write(ID, OLD);
  return { fs, files };
}

describe("with move", () => {
  test("a write, then a read, gives the bytes; no partial file stays", async () => {
    const { fs, files } = await stored();
    await files.write(ID, NEW);
    expect(await files.read(ID, readable)).toEqual(NEW);
    expect(fs.names(DIR)).toEqual(["document.json"]);
  });

  test.each<FailPoint>(["open", "write", "flush", "move"])(
    "a write that fails at %s leaves the previous document readable",
    async (point) => {
      const { fs, files } = await stored();
      fs.fail(point, "document.json.partial");
      await expect(files.write(ID, NEW)).rejects.toThrow(/injected failure/);
      fs.fail(null);
      expect(await files.read(ID, readable)).toEqual(OLD);
      // And the next write succeeds over what the failed one left.
      await files.write(ID, NEW);
      expect(await files.read(ID, readable)).toEqual(NEW);
    },
  );

  test("a leftover partial file is never read and is overwritten", async () => {
    const { fs, files } = await stored();
    fs.put(`${DIR}/document.json.partial`, new TextEncoder().encode("garbage, cut sh"));
    expect(await files.read(ID, readable)).toEqual(OLD);
    await files.write(ID, NEW);
    expect(await files.read(ID, readable)).toEqual(NEW);
    expect(fs.names(DIR)).toEqual(["document.json"]);
  });

  test("a write stopped before the move leaves the previous document, and says so", async () => {
    const fs = new MemoryFileSystem();
    let paused = 0;
    const faults = { ...noFaults(), paused: () => (paused += 1) };
    const files = new ProjectFiles(fs.root, faults);
    await files.write(ID, OLD);
    faults.pauseBeforeMove = true;
    let finished = false;
    void files.write(ID, NEW).then(() => (finished = true));
    await new Promise((resolve) => setTimeout(resolve, 10));
    expect(paused).toBe(1);
    expect(finished).toBe(false);
    expect(fs.bytes(`${DIR}/document.json.partial`)).toEqual(NEW);
    expect(await new ProjectFiles(fs.root).read(ID, readable)).toEqual(OLD);
  });

  test("injected write failures are a quota error and an I/O error", async () => {
    const fs = new MemoryFileSystem();
    const faults = noFaults();
    const files = new ProjectFiles(fs.root, faults);
    faults.failWrites = "quota";
    await expect(files.write(ID, NEW)).rejects.toMatchObject({ name: "QuotaExceededError" });
    faults.failWrites = "io";
    await expect(files.write(ID, NEW)).rejects.toMatchObject({ name: "InvalidStateError" });
    expect(await files.read(ID, readable)).toBeNull();
  });
});

describe("without move (FR-6)", () => {
  test("a write goes through document.next.json, which is removed after", async () => {
    const { fs, files } = await stored(false);
    await files.write(ID, NEW);
    expect(await files.read(ID, readable)).toEqual(NEW);
    expect(fs.names(DIR)).toEqual(["document.json", "document.json.partial"]);
    expect(fs.bytes(`${DIR}/document.json.partial`)).toEqual(new Uint8Array());
  });

  test("a stop while document.next.json is written leaves the previous document", async () => {
    const { fs, files } = await stored(false);
    fs.fail("write", "document.next.json");
    await expect(files.write(ID, NEW)).rejects.toThrow();
    fs.fail(null);
    // The cut-short copy does not read, so it is removed and the previous one kept.
    expect(await files.read(ID, (bytes) => bytes.length === NEW.length)).toEqual(OLD);
    expect(fs.names(DIR)).not.toContain("document.next.json");
  });

  test("a stop while document.json is written in place recovers the complete copy", async () => {
    const { fs, files } = await stored(false);
    fs.fail("write", "document.json");
    await expect(files.write(ID, NEW)).rejects.toThrow();
    fs.fail(null);
    // document.json was truncated by the stopped write; document.next.json is complete.
    expect(fs.bytes(`${DIR}/document.json`)).toEqual(new Uint8Array());
    expect(await files.read(ID, (bytes) => bytes.length === NEW.length)).toEqual(NEW);
    expect(fs.names(DIR)).not.toContain("document.next.json");
    expect(fs.bytes(`${DIR}/document.json`)).toEqual(NEW);
  });

  test("a stop before document.next.json is removed reads the new version", async () => {
    const { fs, files } = await stored(false);
    fs.put(`${DIR}/document.next.json`, NEW);
    expect(await files.read(ID, readable)).toEqual(NEW);
    expect(fs.names(DIR)).not.toContain("document.next.json");
  });

  test("with move, a document.next.json found is handled the same way", async () => {
    const { fs, files } = await stored();
    fs.put(`${DIR}/document.next.json`, new TextEncoder().encode("damaged"));
    expect(await files.read(ID, () => false)).toEqual(OLD);
    expect(fs.names(DIR)).toEqual(["document.json"]);
  });
});

test("raw reads document.json as it is, without the recovery", async () => {
  const { fs, files } = await stored();
  fs.put(`${DIR}/document.next.json`, NEW);
  expect(await files.raw(ID)).toEqual(OLD);
  expect(fs.names(DIR)).toContain("document.next.json");
  expect(await files.raw("missing")).toBeNull();
});

test("remove deletes the directory with its partial files; directories have their times", async () => {
  const { fs, files } = await stored();
  fs.now = () => 5000;
  await files.write("other", NEW);
  fs.put(`${DIR}/document.json.partial`, NEW, 9000);
  expect(await files.directories()).toEqual([
    { name: ID, modified: 9000 },
    { name: "other", modified: 5000 },
  ]);
  await files.remove(ID);
  await files.remove(ID);
  expect(fs.names("projects")).toEqual(["other"]);
  expect(await files.read(ID, readable)).toBeNull();
});
