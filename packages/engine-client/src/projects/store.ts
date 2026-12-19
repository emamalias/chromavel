// The stored documents of local projects (SPEC-EDT-009 FR-1, FR-5, FR-6, FR-70): one
// `projects/<projectId>/document.json` per project in the Origin Private File System,
// replaced by an atomic write. Used from the job worker only, where synchronous access
// handles exist. The bytes are opaque here: the engine reads them (TR-7).

/** The directory of the projects at the root of OPFS. */
export const PROJECTS_DIRECTORY = "projects";
export const DOCUMENT_FILE = "document.json";
export const PARTIAL_FILE = "document.json.partial";
export const NEXT_FILE = "document.next.json";

/** The parts of OPFS this store uses; the browser's handles have them, and so does `testing.ts`. */
export interface SyncAccess {
  write(buffer: Uint8Array, options?: { at?: number }): number;
  truncate(size: number): void;
  flush(): void;
  close(): void;
}

export interface StoredFile {
  readonly size: number;
  readonly lastModified: number;
  arrayBuffer(): Promise<ArrayBuffer>;
}

export interface FileEntry {
  readonly kind: "file";
  readonly name: string;
  getFile(): Promise<StoredFile>;
  createSyncAccessHandle(): Promise<SyncAccess>;
  /** Missing in some browsers (FR-6). */
  move?(name: string): Promise<void>;
}

export interface DirectoryEntry {
  readonly kind: "directory";
  readonly name: string;
  getDirectoryHandle(name: string, options?: { create?: boolean }): Promise<DirectoryEntry>;
  getFileHandle(name: string, options?: { create?: boolean }): Promise<FileEntry>;
  removeEntry(name: string, options?: { recursive?: boolean }): Promise<void>;
  values(): AsyncIterable<FileEntry | DirectoryEntry>;
}

/** Faults injected by the test hooks (SPEC-EDT-009 section 7); none in normal use. */
export interface StorageFaults {
  /** Document writes fail with `QuotaExceededError` or an I/O error. */
  failWrites: "quota" | "io" | null;
  /** A write stops for good once its partial file is flushed, and calls `paused`. */
  pauseBeforeMove: boolean;
  /** Replaces `navigator.storage.estimate()`. */
  estimate: { usage: number; quota: number } | null;
  paused(): void;
}

export function noFaults(): StorageFaults {
  return { failWrites: null, pauseBeforeMove: false, estimate: null, paused: () => undefined };
}

export function isNotFound(reason: unknown): boolean {
  return reason instanceof DOMException && reason.name === "NotFoundError";
}

/** Replaces the content of `file` with `bytes` and flushes it. */
async function writeFile(file: FileEntry, bytes: Uint8Array): Promise<void> {
  const access = await file.createSyncAccessHandle();
  try {
    access.truncate(0);
    access.write(bytes, { at: 0 });
    access.flush();
  } finally {
    access.close();
  }
}

async function readFile(directory: DirectoryEntry, name: string): Promise<Uint8Array | null> {
  try {
    const file = await (await directory.getFileHandle(name)).getFile();
    return new Uint8Array(await file.arrayBuffer());
  } catch (reason) {
    if (isNotFound(reason)) return null;
    throw reason;
  }
}

async function removeFile(directory: DirectoryEntry, name: string): Promise<void> {
  try {
    await directory.removeEntry(name);
  } catch (reason) {
    if (!isNotFound(reason)) throw reason;
  }
}

/** Never resolves: a write stopped by `pauseBeforeMove`. */
function stopped(faults: StorageFaults): Promise<never> {
  faults.paused();
  return new Promise<never>(() => undefined);
}

/** The name and last modification (milliseconds since the epoch) of a file or directory. */
export interface EntryTime {
  name: string;
  modified: number;
}

/** The files directly in `directory`. */
export async function listFiles(directory: DirectoryEntry): Promise<EntryTime[]> {
  const files: EntryTime[] = [];
  for await (const entry of directory.values()) {
    if (entry.kind === "file") {
      files.push({ name: entry.name, modified: (await entry.getFile()).lastModified });
    }
  }
  return files;
}

/** The newest modification of the files under `directory`, or 0 when it holds none. */
async function newest(directory: DirectoryEntry): Promise<number> {
  let latest = 0;
  for await (const entry of directory.values()) {
    const modified =
      entry.kind === "file" ? (await entry.getFile()).lastModified : await newest(entry);
    latest = Math.max(latest, modified);
  }
  return latest;
}

export class ProjectFiles {
  readonly #root: DirectoryEntry;
  readonly #faults: StorageFaults;
  #projects: DirectoryEntry | undefined;

  constructor(root: DirectoryEntry, faults: StorageFaults = noFaults()) {
    this.#root = root;
    this.#faults = faults;
  }

  async #directory(): Promise<DirectoryEntry> {
    return (this.#projects ??= await this.#root.getDirectoryHandle(PROJECTS_DIRECTORY, {
      create: true,
    }));
  }

  async #project(id: string, create: boolean): Promise<DirectoryEntry | null> {
    try {
      return await (await this.#directory()).getDirectoryHandle(id, { create });
    } catch (reason) {
      if (isNotFound(reason)) return null;
      throw reason;
    }
  }

  /**
   * Replaces the stored document of `id` (FR-5): `document.json.partial` is written,
   * flushed and closed, then moved onto `document.json`. Without `move`, through
   * `document.next.json` (FR-6). Until it resolves, the previous document is complete.
   */
  async write(id: string, bytes: Uint8Array): Promise<void> {
    const failure = this.#faults.failWrites;
    if (failure === "quota") throw new DOMException("injected", "QuotaExceededError");
    if (failure === "io") throw new DOMException("injected", "InvalidStateError");
    const directory = await this.#project(id, true);
    if (directory === null) throw new DOMException("no project directory", "NotFoundError");
    const partial = await directory.getFileHandle(PARTIAL_FILE, { create: true });
    if (typeof partial.move === "function") {
      await writeFile(partial, bytes);
      if (this.#faults.pauseBeforeMove) await stopped(this.#faults);
      await partial.move(DOCUMENT_FILE);
      return;
    }
    // Without `move` the partial file stays empty; it is removed with the project.
    await writeFile(await directory.getFileHandle(NEXT_FILE, { create: true }), bytes);
    if (this.#faults.pauseBeforeMove) await stopped(this.#faults);
    await writeFile(await directory.getFileHandle(DOCUMENT_FILE, { create: true }), bytes);
    await removeFile(directory, NEXT_FILE);
  }

  /**
   * The stored document of `id` as it is, or `null` when there is none. A
   * `document.next.json` that `readable` accepts is the newer version and replaces
   * `document.json` first; one it does not accept is removed (FR-6). The partial file is
   * never read (FR-70).
   */
  async read(id: string, readable: (bytes: Uint8Array) => boolean): Promise<Uint8Array | null> {
    const directory = await this.#project(id, false);
    if (directory === null) return null;
    const next = await readFile(directory, NEXT_FILE);
    if (next !== null) {
      if (readable(next)) {
        await writeFile(await directory.getFileHandle(DOCUMENT_FILE, { create: true }), next);
      }
      await removeFile(directory, NEXT_FILE);
    }
    return readFile(directory, DOCUMENT_FILE);
  }

  /** `document.json` of `id` as it is, without the recovery of `read` (FR-23). */
  async raw(id: string): Promise<Uint8Array | null> {
    const directory = await this.#project(id, false);
    return directory === null ? null : readFile(directory, DOCUMENT_FILE);
  }

  /** Removes the directory of `id` with everything in it; a missing one is no error. */
  async remove(id: string): Promise<void> {
    try {
      await (await this.#directory()).removeEntry(id, { recursive: true });
    } catch (reason) {
      if (!isNotFound(reason)) throw reason;
    }
  }

  /** Every project directory, with the newest modification of what it holds (FR-61). */
  async directories(): Promise<EntryTime[]> {
    const found: EntryTime[] = [];
    for await (const entry of (await this.#directory()).values()) {
      if (entry.kind === "directory") {
        found.push({ name: entry.name, modified: await newest(entry) });
      }
    }
    return found;
  }
}
