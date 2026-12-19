// The project index (SPEC-EDT-009 FR-3, FR-8, TR-9): the IndexedDB database `chromavel`,
// version 1, with the object store `projects` of one record per project. The record's
// name, artboard, format version and asset hashes are a cache of the stored document,
// which the engine computes (FR-4).

import { ProjectFailure } from "./messages";

export const INDEX_DATABASE = "chromavel";
export const INDEX_VERSION = 1;
export const PROJECTS_STORE = "projects";

export interface ProjectRecord {
  /** The project ID (FR-2); the key. */
  id: string;
  name: string;
  /** RFC 3339, UTC. */
  created: string;
  /** RFC 3339, UTC; the last completed write of the document. */
  modified: string;
  /** Bytes of `document.json`. */
  size: number;
  artboard: [number, number] | null;
  formatVersion: number;
  documentId: string;
  /** Hashes of the asset table; `null` when the summary failed (FR-61). */
  assets: string[] | null;
  /** PNG, at most 512 px on its longer side. */
  thumbnail: Blob | null;
  thumbnailAt: string | null;
  /** FR-8; starts at 0. */
  saveSeq: number;
  /** Ever saved to a file, or imported from one. */
  exported: boolean;
}

function done<T>(request: IDBRequest<T>): Promise<T> {
  return new Promise((resolve, reject) => {
    request.onsuccess = () => {
      resolve(request.result);
    };
    request.onerror = () => {
      reject(request.error ?? new DOMException("request failed", "UnknownError"));
    };
  });
}

function committed(transaction: IDBTransaction): Promise<void> {
  return new Promise((resolve, reject) => {
    transaction.oncomplete = () => {
      resolve();
    };
    const fail = (): void => {
      reject(transaction.error ?? new DOMException("transaction aborted", "AbortError"));
    };
    transaction.onerror = fail;
    transaction.onabort = fail;
  });
}

/** Most recently modified first (FR-55). */
function byModified(left: ProjectRecord, right: ProjectRecord): number {
  return left.modified < right.modified ? 1 : left.modified > right.modified ? -1 : 0;
}

export class ProjectIndex {
  readonly #db: IDBDatabase;

  private constructor(db: IDBDatabase) {
    this.#db = db;
  }

  /**
   * Opens the index, creating it on first use. A database of a newer version fails with
   * `project.storage_unavailable` and `{ newer: true }` (TR-9).
   */
  static async open(factory: IDBFactory): Promise<ProjectIndex> {
    const request = factory.open(INDEX_DATABASE, INDEX_VERSION);
    request.onupgradeneeded = () => {
      const db = request.result;
      if (!db.objectStoreNames.contains(PROJECTS_STORE)) {
        db.createObjectStore(PROJECTS_STORE, { keyPath: "id" });
      }
    };
    try {
      return new ProjectIndex(await done(request));
    } catch (reason) {
      const newer = reason instanceof DOMException && reason.name === "VersionError";
      throw new ProjectFailure(
        "project.storage_unavailable",
        reason instanceof Error ? reason.message : String(reason),
        newer ? { newer: true } : undefined,
      );
    }
  }

  close(): void {
    this.#db.close();
  }

  async list(): Promise<ProjectRecord[]> {
    const transaction = this.#db.transaction(PROJECTS_STORE, "readonly");
    const records = await done(
      transaction.objectStore(PROJECTS_STORE).getAll() as IDBRequest<ProjectRecord[]>,
    );
    return records.sort(byModified);
  }

  async get(id: string): Promise<ProjectRecord | null> {
    const transaction = this.#db.transaction(PROJECTS_STORE, "readonly");
    const record = await done(
      transaction.objectStore(PROJECTS_STORE).get(id) as IDBRequest<ProjectRecord | undefined>,
    );
    return record ?? null;
  }

  /** Stores a new record, or replaces one. */
  async put(record: ProjectRecord): Promise<void> {
    const transaction = this.#db.transaction(PROJECTS_STORE, "readwrite");
    transaction.objectStore(PROJECTS_STORE).put(record);
    await committed(transaction);
  }

  async delete(id: string): Promise<void> {
    const transaction = this.#db.transaction(PROJECTS_STORE, "readwrite");
    transaction.objectStore(PROJECTS_STORE).delete(id);
    await committed(transaction);
  }

  /**
   * Reads the record and changes it with `change` in one transaction; a missing record
   * fails with `missing`. `change` may throw to abort without writing.
   */
  async #change(
    id: string,
    missing: string,
    change: (record: ProjectRecord) => ProjectRecord,
  ): Promise<ProjectRecord> {
    const transaction = this.#db.transaction(PROJECTS_STORE, "readwrite");
    const store = transaction.objectStore(PROJECTS_STORE);
    const finished = committed(transaction);
    let changed: ProjectRecord;
    try {
      const record = (await done(store.get(id) as IDBRequest<ProjectRecord | undefined>)) ?? null;
      if (record === null) throw new ProjectFailure(missing, `no record ${id}`);
      changed = change(record);
      store.put(changed);
    } catch (reason) {
      transaction.abort();
      await finished.catch(() => undefined);
      throw reason;
    }
    await finished;
    return changed;
  }

  /**
   * Claims a write of `id` (FR-8): fails with `project.conflict` unless the record's
   * `saveSeq` is `expected` (any value when `expected` is left out, for the home screen's
   * actions), and stores `saveSeq + 1`. A missing record fails with
   * `project.storage_cleared`. Answers the claimed record.
   */
  claim(id: string, expected?: number): Promise<ProjectRecord> {
    return this.#change(id, "project.storage_cleared", (record) => {
      if (expected !== undefined && record.saveSeq !== expected) {
        throw new ProjectFailure("project.conflict", `saveSeq ${String(record.saveSeq)}`, {
          saveSeq: record.saveSeq,
        });
      }
      return { ...record, saveSeq: record.saveSeq + 1 };
    });
  }

  /** Updates the fields of `patch`; a missing record fails with `project.storage_cleared`. */
  update(id: string, patch: Partial<Omit<ProjectRecord, "id">>): Promise<ProjectRecord> {
    return this.#change(id, "project.storage_cleared", (record) => ({ ...record, ...patch }));
  }
}
