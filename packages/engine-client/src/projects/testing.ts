// Test support of the project store (SPEC-EDT-009 section 10): an in-memory Origin
// Private File System (directories, files with synchronous access handles, an optional
// `move`, a clock for modification times, and failures injected at one step of a write),
// a fake of the engine's project functions over JSON, and storage over both with
// `fake-indexeddb`. Not used by any build.

import { IDBFactory } from "fake-indexeddb";

import type { NewDocumentParams, RewriteParams } from "../generated/protocol";
import { OpfsAssetStore } from "../jobs/opfs-store";
import { ProjectIndex } from "./index-db";
import type { ArchiveLike, PackerLike, ProjectModule, ProjectStorage } from "./serve";
import {
  type DirectoryEntry,
  type FileEntry,
  noFaults,
  ProjectFiles,
  type StorageFaults,
  type StoredFile,
  type SyncAccess,
} from "./store";

/** A step of a write that can be made to fail: the handle's opening, the write, the flush, the move. */
export type FailPoint = "open" | "write" | "flush" | "move";

function domError(name: string, message: string): DOMException {
  return new DOMException(message, name);
}

export class MemoryFileSystem {
  readonly root: MemoryDirectory;
  /** Whether file handles have `move` (FR-6 is the path without it). */
  withMove: boolean;
  /** The clock of modification times, in milliseconds. */
  now: () => number = () => 0;
  #failure: { point: FailPoint; name: string | null } | null = null;

  constructor(options: { withMove?: boolean } = {}) {
    this.withMove = options.withMove ?? true;
    this.root = new MemoryDirectory(this, "", null);
  }

  /** Makes `point` fail on every file, or on the file `name`, until `fail(null)`. */
  fail(point: FailPoint | null, name: string | null = null): void {
    this.#failure = point === null ? null : { point, name };
  }

  /** The injected failure at `point` for `name`, if there is one. */
  failure(point: FailPoint, name: string): DOMException | null {
    const failure = this.#failure;
    return failure?.point === point && (failure.name === null || failure.name === name)
      ? domError("InvalidStateError", `injected failure at ${point} of ${name}`)
      : null;
  }

  /** Throws the injected failure at `point` for `name`, if there is one. */
  check(point: FailPoint, name: string): void {
    const failure = this.failure(point, name);
    if (failure !== null) throw failure;
  }

  #walk(path: string): MemoryDirectory | MemoryFile | null {
    let entry: MemoryDirectory | MemoryFile = this.root;
    for (const part of path.split("/").filter((p) => p !== "")) {
      if (entry.kind !== "directory") return null;
      const next = entry.entries.get(part);
      if (next === undefined) return null;
      entry = next;
    }
    return entry;
  }

  /** The bytes of the file at `path`, or `null`. */
  bytes(path: string): Uint8Array | null {
    const entry = this.#walk(path);
    return entry?.kind === "file" ? entry.data.slice() : null;
  }

  /** The names in the directory at `path`, sorted; `null` when there is none. */
  names(path: string): string[] | null {
    const entry = this.#walk(path);
    return entry?.kind === "directory" ? [...entry.entries.keys()].sort() : null;
  }

  /** Writes a file at `path`, creating directories, as of `modified` (default: `now()`). */
  put(path: string, bytes: Uint8Array, modified = this.now()): void {
    const parts = path.split("/").filter((p) => p !== "");
    const name = parts.pop();
    if (name === undefined) throw new Error("no file name");
    let directory = this.root;
    for (const part of parts) {
      let next = directory.entries.get(part);
      if (next === undefined) {
        next = new MemoryDirectory(this, part, directory);
        directory.entries.set(part, next);
      }
      if (next.kind !== "directory") throw new Error(`${part} is a file`);
      directory = next;
    }
    const file = new MemoryFile(this, name, directory);
    file.data = bytes.slice();
    file.lastModified = modified;
    directory.entries.set(name, file);
  }
}

export class MemoryDirectory implements DirectoryEntry {
  readonly kind = "directory";
  readonly entries = new Map<string, MemoryDirectory | MemoryFile>();
  readonly #fs: MemoryFileSystem;

  constructor(
    fs: MemoryFileSystem,
    readonly name: string,
    readonly parent: MemoryDirectory | null,
  ) {
    this.#fs = fs;
  }

  getDirectoryHandle(name: string, options: { create?: boolean } = {}): Promise<DirectoryEntry> {
    const found = this.entries.get(name);
    if (found?.kind === "file") return Promise.reject(domError("TypeMismatchError", name));
    if (found !== undefined) return Promise.resolve(found);
    if (options.create !== true) return Promise.reject(domError("NotFoundError", name));
    const created = new MemoryDirectory(this.#fs, name, this);
    this.entries.set(name, created);
    return Promise.resolve(created);
  }

  getFileHandle(name: string, options: { create?: boolean } = {}): Promise<FileEntry> {
    const found = this.entries.get(name);
    if (found?.kind === "directory") return Promise.reject(domError("TypeMismatchError", name));
    if (found !== undefined) return Promise.resolve(found);
    if (options.create !== true) return Promise.reject(domError("NotFoundError", name));
    const created = new MemoryFile(this.#fs, name, this);
    created.lastModified = this.#fs.now();
    this.entries.set(name, created);
    return Promise.resolve(created);
  }

  removeEntry(name: string, options: { recursive?: boolean } = {}): Promise<void> {
    const found = this.entries.get(name);
    if (found === undefined) return Promise.reject(domError("NotFoundError", name));
    if (found.kind === "directory" && found.entries.size > 0 && options.recursive !== true) {
      return Promise.reject(domError("InvalidModificationError", name));
    }
    this.entries.delete(name);
    return Promise.resolve();
  }

  async *values(): AsyncIterable<MemoryDirectory | MemoryFile> {
    for (const entry of [...this.entries.values()]) yield await Promise.resolve(entry);
  }

  async *keys(): AsyncIterable<string> {
    for (const name of [...this.entries.keys()]) yield await Promise.resolve(name);
  }
}

export class MemoryFile implements FileEntry {
  readonly kind = "file";
  data = new Uint8Array();
  lastModified = 0;
  /** Present only when the file system has `move`. */
  readonly move?: (name: string) => Promise<void>;
  #name: string;
  #open = false;
  readonly #fs: MemoryFileSystem;
  readonly #parent: MemoryDirectory;

  constructor(fs: MemoryFileSystem, name: string, parent: MemoryDirectory) {
    this.#fs = fs;
    this.#name = name;
    this.#parent = parent;
    if (fs.withMove) this.move = (target) => this.#move(target);
  }

  get name(): string {
    return this.#name;
  }

  #move(target: string): Promise<void> {
    const failure = this.#fs.failure("move", this.#name);
    if (failure !== null) return Promise.reject(failure);
    if (this.#parent.entries.get(this.#name) === this) this.#parent.entries.delete(this.#name);
    this.#name = target;
    this.#parent.entries.set(target, this);
    return Promise.resolve();
  }

  getFile(): Promise<StoredFile> {
    const data = this.data.slice();
    return Promise.resolve({
      size: data.length,
      lastModified: this.lastModified,
      arrayBuffer: () => Promise.resolve(data.buffer),
    });
  }

  createSyncAccessHandle(): Promise<SyncAccess> {
    const failure = this.#fs.failure("open", this.#name);
    if (failure !== null) return Promise.reject(failure);
    if (this.#open) {
      return Promise.reject(domError("NoModificationAllowedError", `${this.#name} is open`));
    }
    this.#open = true;
    const touch = (): void => {
      this.lastModified = this.#fs.now();
    };
    const access: SyncAccess = {
      write: (buffer, options = {}) => {
        this.#fs.check("write", this.#name);
        const at = options.at ?? 0;
        const grown = new Uint8Array(Math.max(this.data.length, at + buffer.length));
        grown.set(this.data);
        grown.set(buffer, at);
        this.data = grown;
        touch();
        return buffer.length;
      },
      truncate: (size) => {
        this.data = this.data.slice(0, size);
        touch();
      },
      flush: () => {
        this.#fs.check("flush", this.#name);
      },
      close: () => {
        this.#open = false;
      },
    };
    return Promise.resolve(access);
  }
}

/** The fake module's document: JSON of these fields. */
export interface FakeDocument {
  documentId: string;
  name: string;
  assets: string[];
  artboard: [number, number] | null;
  /** Kept as it is by a rewrite, as unknown data is. */
  extra?: string;
}

export function encodeJson(value: unknown): Uint8Array {
  return new TextEncoder().encode(JSON.stringify(value));
}

export function decodeJson(bytes: Uint8Array): unknown {
  return JSON.parse(new TextDecoder().decode(bytes));
}

/** Throws the engine's error value, which is not an `Error`, as the job functions do. */
function fail(code: string): never {
  // eslint-disable-next-line @typescript-eslint/only-throw-error
  throw { code, severity: "error" };
}

function readDocument(bytes: Uint8Array): FakeDocument {
  try {
    const document = decodeJson(bytes) as FakeDocument;
    if (typeof document.documentId !== "string") throw new Error("no ID");
    return document;
  } catch {
    fail("format.corrupt");
  }
}

interface FakeFile {
  kind: "fake-project";
  document: FakeDocument;
  created: string;
  assets: Record<string, number[]>;
  thumbnail: number[] | null;
}

/**
 * A fake of the engine's project functions (`ProjectModule`): documents are JSON of
 * `FakeDocument`, project files JSON of `FakeFile`. `steps` records each asset added or
 * read, for the order of FR-9.
 */
export function fakeProjectModule(): ProjectModule & { steps: string[] } {
  let next = 1;
  const steps: string[] = [];
  const nextId = (): string => `doc-${String(next++)}`;
  return {
    steps,
    formatVersion: () => 1,
    newDocument: (params: NewDocumentParams) =>
      encodeJson({
        documentId: nextId(),
        name: params.name,
        assets: [],
        artboard: params.artboardSize,
      } satisfies FakeDocument),
    rewriteDocument: (bytes: Uint8Array, _version: number, params: RewriteParams) => {
      const document = readDocument(bytes);
      if (params.name !== undefined) {
        const name = params.name.trim();
        if (name === "" || name.length > 200) fail("document.invalid_name");
        document.name = name;
      }
      if (params.newId === true) document.documentId = nextId();
      return encodeJson(document);
    },
    documentSummary: (bytes: Uint8Array, formatVersion: number) => {
      const document = readDocument(bytes);
      return {
        documentId: document.documentId,
        name: document.name,
        formatVersion,
        ...(document.artboard !== null && { artboard: document.artboard }),
        assets: [...document.assets].sort(),
      };
    },
    openArchive: (bytes: Uint8Array): ArchiveLike => {
      let file: FakeFile;
      try {
        file = decodeJson(bytes) as FakeFile;
      } catch {
        fail("format.not_a_project");
      }
      if ((file as { kind?: unknown }).kind !== "fake-project") fail("format.not_a_project");
      return {
        manifest: () => ({ created: file.created }),
        document: () => encodeJson(file.document),
        documentVersion: () => 1,
        report: () => ({
          sourceVersion: 1,
          migrations: [],
          missingAssets: file.document.assets.filter((hash) => !(hash in file.assets)),
          damagedAssets: [],
          clean: file.document.assets.every((hash) => hash in file.assets),
        }),
        thumbnail: () => (file.thumbnail === null ? undefined : new Uint8Array(file.thumbnail)),
        assets: () => Object.keys(file.assets).sort(),
        asset: (hash) => {
          steps.push(`read ${hash}`);
          const bytes = file.assets[hash];
          return bytes === undefined ? undefined : new Uint8Array(bytes);
        },
        free: () => undefined,
      };
    },
    packer: (document, _version, created, _modified, thumbnail): PackerLike => {
      const content = readDocument(document);
      const pending = [...new Set(content.assets)].sort();
      const assets: Record<string, number[]> = {};
      const missing: string[] = [];
      return {
        pending: () => [...pending],
        addAsset: (hash, bytes) => {
          if (pending.shift() !== hash) fail("project.storage_failed");
          steps.push(`add ${hash}`);
          if (bytes === undefined || bytes === null) missing.push(hash);
          else assets[hash] = [...bytes];
        },
        finish: () => {
          missing.push(...pending.splice(0));
          const file: FakeFile = {
            kind: "fake-project",
            document: content,
            created,
            assets,
            thumbnail: thumbnail === undefined ? null : [...thumbnail],
          };
          return { file: encodeJson(file), missing };
        },
        free: () => undefined,
      };
    },
  };
}

/** A fake project file of `document` with `assets` and an optional thumbnail. */
export function fakeProjectFile(
  document: FakeDocument,
  assets: Record<string, Uint8Array>,
  options: { created?: string; thumbnail?: Uint8Array } = {},
): Uint8Array {
  const file: FakeFile = {
    kind: "fake-project",
    document,
    created: options.created ?? "2026-12-01T08:00:00Z",
    assets: Object.fromEntries(Object.entries(assets).map(([hash, bytes]) => [hash, [...bytes]])),
    thumbnail: options.thumbnail === undefined ? null : [...options.thumbnail],
  };
  return encodeJson(file);
}

/** The start of the test clock. */
export const TEST_START = Date.parse("2026-12-19T10:00:00Z");

export interface TestStorage {
  fs: MemoryFileSystem;
  storage: ProjectStorage;
  /** Moves the clock of the store and of the file system forward. */
  advance: (ms: number) => void;
}

/** Project storage over a new in-memory file system and a new `fake-indexeddb`. */
export async function memoryStorage(
  options: {
    withMove?: boolean;
    module?: ProjectModule;
    faults?: StorageFaults;
    maxProjectFile?: number;
  } = {},
): Promise<TestStorage> {
  const fs = new MemoryFileSystem({ withMove: options.withMove ?? true });
  let time = TEST_START;
  fs.now = () => time;
  const faults = options.faults ?? noFaults();
  const assetsDirectory = await fs.root.getDirectoryHandle("assets", { create: true });
  let ids = 0;
  const storage: ProjectStorage = {
    module: options.module ?? fakeProjectModule(),
    files: new ProjectFiles(fs.root, faults),
    index: await ProjectIndex.open(new IDBFactory()),
    // The in-memory directory has every member the asset store uses.
    assets: OpfsAssetStore.over(assetsDirectory as unknown as FileSystemDirectoryHandle),
    assetsDirectory,
    faults,
    estimate: () => Promise.resolve({ usage: 100, quota: 1000, persisted: false }),
    now: () => new Date(time),
    uuid: () => `00000000-0000-4000-8000-${String(++ids).padStart(12, "0")}`,
    maxProjectFile: options.maxProjectFile ?? 2 ** 30,
  };
  return {
    fs,
    storage,
    advance: (ms) => {
      time += ms;
    },
  };
}
