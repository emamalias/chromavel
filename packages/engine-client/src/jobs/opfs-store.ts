// The browser's asset store (SPEC-AST-001 section 5, "Store implementations"): one file per
// hash in a directory of the Origin Private File System, `assets/` by default, shared by
// all local projects. Used from the job worker only, where synchronous access handles
// exist in every browser.

import { type AssetStore, isAssetHash } from "./store";

/** The directory of the application's assets. */
export const ASSETS_DIRECTORY = "assets";

/** A file handle with the worker-only synchronous access of OPFS. */
interface SyncFileHandle extends FileSystemFileHandle {
  createSyncAccessHandle(): Promise<{
    write(buffer: Uint8Array, options?: { at?: number }): number;
    truncate(size: number): void;
    flush(): void;
    close(): void;
  }>;
  move?(name: string): Promise<void>;
}

function isNotFound(reason: unknown): boolean {
  return reason instanceof DOMException && reason.name === "NotFoundError";
}

async function write(file: FileSystemFileHandle, bytes: Uint8Array): Promise<void> {
  const sync = file as SyncFileHandle;
  if (typeof sync.createSyncAccessHandle === "function") {
    const access = await sync.createSyncAccessHandle();
    try {
      access.truncate(0);
      access.write(bytes, { at: 0 });
      access.flush();
    } finally {
      access.close();
    }
    return;
  }
  const writable = await file.createWritable();
  // Buffers here are never shared, which TypeScript cannot know.
  await writable.write(bytes as Uint8Array<ArrayBuffer>);
  await writable.close();
}

export class OpfsAssetStore implements AssetStore {
  readonly #directory: FileSystemDirectoryHandle;

  private constructor(directory: FileSystemDirectoryHandle) {
    this.#directory = directory;
  }

  /** A store over `directory`; the project store shares it (SPEC-EDT-009 FR-1). */
  static over(directory: FileSystemDirectoryHandle): OpfsAssetStore {
    return new OpfsAssetStore(directory);
  }

  /** Opens (creating it if needed) the directory `name` at the root of OPFS. */
  static async open(name: string = ASSETS_DIRECTORY): Promise<OpfsAssetStore> {
    const root = await navigator.storage.getDirectory();
    return new OpfsAssetStore(await root.getDirectoryHandle(name, { create: true }));
  }

  /** Removes the directory `name` and everything in it; for test stores. */
  static async remove(name: string): Promise<void> {
    const root = await navigator.storage.getDirectory();
    try {
      await root.removeEntry(name, { recursive: true });
    } catch (reason) {
      if (!isNotFound(reason)) throw reason;
    }
  }

  async #file(hash: string): Promise<File | null> {
    try {
      return await (await this.#directory.getFileHandle(hash)).getFile();
    } catch (reason) {
      if (isNotFound(reason)) return null;
      throw reason;
    }
  }

  /**
   * Writes `<hash>.partial` and renames it, so that a write cut short never leaves a
   * truncated asset under its hash. Where `move` is missing the asset is written in place;
   * a stored file of another length is written again, and decoding checks the hash.
   */
  async put(hash: string, bytes: Uint8Array): Promise<void> {
    if ((await this.#file(hash))?.size === bytes.length) return;
    const partial = (await this.#directory.getFileHandle(`${hash}.partial`, {
      create: true,
    })) as SyncFileHandle;
    await write(partial, bytes);
    if (typeof partial.move === "function") {
      await partial.move(hash);
      return;
    }
    await write(await this.#directory.getFileHandle(hash, { create: true }), bytes);
    await this.#directory.removeEntry(`${hash}.partial`);
  }

  async get(hash: string): Promise<Uint8Array | null> {
    const file = await this.#file(hash);
    return file === null ? null : new Uint8Array(await file.arrayBuffer());
  }

  async contains(hash: string): Promise<boolean> {
    return (await this.#file(hash)) !== null;
  }

  async delete(hash: string): Promise<void> {
    try {
      await this.#directory.removeEntry(hash);
    } catch (reason) {
      if (!isNotFound(reason)) throw reason;
    }
  }

  async list(): Promise<string[]> {
    const hashes: string[] = [];
    // `keys()` is in every browser with OPFS; TypeScript's DOM library lacks it.
    const directory = this.#directory as FileSystemDirectoryHandle & {
      keys(): AsyncIterable<string>;
    };
    for await (const name of directory.keys()) {
      if (isAssetHash(name)) hashes.push(name);
    }
    return hashes.sort();
  }
}
