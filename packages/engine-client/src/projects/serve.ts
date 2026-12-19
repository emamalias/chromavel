// The project requests of the job worker (SPEC-EDT-009 FR-1 – FR-11, FR-50 – FR-61):
// storage I/O around the engine's project functions. Each request is an async generator
// whose `yield`s mark the steps between which other storage requests are served (FR-9):
// packing and importing yield after each asset. The bytes are opaque here (TR-7).

import type { DocumentSummary, NewDocumentParams, RewriteParams } from "../generated/protocol";
import type { AssetStore } from "../jobs/store";
import { isAssetHash } from "../jobs/store";
import type { ProjectIndex, ProjectRecord } from "./index-db";
import {
  type ImportReport,
  type ProjectAnswers,
  ProjectFailure,
  type ProjectRequest,
} from "./messages";
import {
  type DirectoryEntry,
  type EntryTime,
  isNotFound,
  listFiles,
  type ProjectFiles,
  type StorageFaults,
} from "./store";

/** A project file being read: the job worker's `ProjectArchive`. */
export interface ArchiveLike {
  manifest(): { created: string };
  document(): Uint8Array;
  documentVersion(): number;
  report(): ImportReport;
  thumbnail(): Uint8Array | undefined;
  assets(): string[];
  asset(hash: string): Uint8Array | undefined;
  free(): void;
}

/** A project file being built: the job worker's `ProjectPacker`. */
export interface PackerLike {
  pending(): string[];
  addAsset(hash: string, bytes?: Uint8Array | null): void;
  finish(): { file: Uint8Array; missing: string[] };
  free(): void;
}

/** The engine's project functions in the job worker (`chromavel-wasm`). */
export interface ProjectModule {
  newDocument(params: NewDocumentParams): Uint8Array;
  rewriteDocument(bytes: Uint8Array, formatVersion: number, params: RewriteParams): Uint8Array;
  documentSummary(bytes: Uint8Array, formatVersion: number): DocumentSummary;
  /** The format version of the bytes the functions above and archives give. */
  formatVersion(): number;
  openArchive(bytes: Uint8Array): ArchiveLike;
  packer(
    document: Uint8Array,
    formatVersion: number,
    created: string,
    modified: string,
    thumbnail?: Uint8Array,
  ): PackerLike;
}

/** The parts of the engine's WebAssembly module behind `ProjectModule`. */
type EngineWasm = typeof import("#engine-wasm");

/** `ProjectModule` over the loaded WebAssembly module, in the job worker and in T-11. */
export function wasmProjectModule(
  wasm: Pick<
    EngineWasm,
    | "newDocument"
    | "rewriteDocument"
    | "documentSummary"
    | "formatVersion"
    | "ProjectArchive"
    | "ProjectPacker"
  >,
): ProjectModule {
  return {
    newDocument: (params) => wasm.newDocument(params),
    rewriteDocument: (bytes, version, params) => wasm.rewriteDocument(bytes, version, params),
    documentSummary: (bytes, version) => wasm.documentSummary(bytes, version),
    formatVersion: () => wasm.formatVersion(),
    openArchive: (bytes) => wasm.ProjectArchive.open(bytes),
    packer: (document, version, created, modified, thumbnail) =>
      new wasm.ProjectPacker(document, version, created, modified, thumbnail),
  };
}

export interface ProjectStorage {
  module: ProjectModule;
  files: ProjectFiles;
  index: ProjectIndex;
  /** The shared asset store, over `assetsDirectory`. */
  assets: AssetStore;
  assetsDirectory: DirectoryEntry;
  faults: StorageFaults;
  estimate(): Promise<{ usage: number; quota: number; persisted: boolean }>;
  now(): Date;
  /** A new project ID (FR-2). */
  uuid(): string;
  /** The largest project file read or written, `MAX_PROJECT_FILE` but in tests (FR-18, FR-19). */
  maxProjectFile: number;
}

/** 1 GiB (KL-44), as `MAX_PROJECT_FILE` of `chromavel-wasm`. */
export const MAX_PROJECT_FILE = 2 ** 30;

function tooLarge(size: number): ProjectFailure {
  return new ProjectFailure("project.too_large", `${String(size)} bytes`);
}

/** How old an unused asset or an orphaned directory must be to be collected (FR-61). */
export const COLLECT_AGE_MS = 24 * 60 * 60 * 1000;

/** A project file's thumbnail is stored as it is; it is shown only through `img` (TR-6). */
function thumbnailBlob(png: Uint8Array): Blob {
  // Buffers here are never shared, which TypeScript cannot know.
  return new Blob([png as Uint8Array<ArrayBuffer>], { type: "image/png" });
}

/** Whether `value` is an RFC 3339 time with a zone (FR-52). */
function isTime(value: string): boolean {
  return (
    /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(\.\d+)?(Z|[+-]\d{2}:\d{2})$/.test(value) &&
    !Number.isNaN(Date.parse(value))
  );
}

async function record(storage: ProjectStorage, id: string): Promise<ProjectRecord> {
  const found = await storage.index.get(id);
  if (found === null) throw new ProjectFailure("project.not_found", `no record ${id}`);
  return found;
}

/** The stored document of `record`; a missing one fails with `format.corrupt`. */
async function stored(storage: ProjectStorage, found: ProjectRecord): Promise<Uint8Array> {
  const bytes = await readDocument(storage, found);
  if (bytes === null) throw new ProjectFailure("format.corrupt", "no stored document");
  return bytes;
}

function readDocument(storage: ProjectStorage, found: ProjectRecord): Promise<Uint8Array | null> {
  const { module } = storage;
  return storage.files.read(found.id, (bytes) => {
    try {
      module.documentSummary(bytes, module.formatVersion());
      return true;
    } catch {
      return false;
    }
  });
}

/** The record's cached fields for `bytes` (FR-4); `assets` is `null` when it does not read. */
function cached(
  module: ProjectModule,
  bytes: Uint8Array,
  formatVersion: number,
): Pick<ProjectRecord, "name" | "size" | "artboard" | "formatVersion" | "documentId" | "assets"> {
  const summary = module.documentSummary(bytes, formatVersion);
  return {
    name: summary.name,
    size: bytes.length,
    artboard: summary.artboard ?? null,
    formatVersion: summary.formatVersion,
    documentId: summary.documentId,
    assets: summary.assets,
  };
}

/** Writes `bytes` as the document of a new project, then its record (FR-7). */
async function createProject(
  storage: ProjectStorage,
  bytes: Uint8Array,
  fields: Pick<ProjectRecord, "created" | "thumbnail" | "thumbnailAt" | "exported">,
): Promise<ProjectRecord> {
  const now = storage.now().toISOString();
  const created: ProjectRecord = {
    id: storage.uuid(),
    ...cached(storage.module, bytes, storage.module.formatVersion()),
    ...fields,
    modified: now,
    saveSeq: 0,
  };
  try {
    await storage.files.write(created.id, bytes);
    await storage.index.put(created);
  } catch (reason) {
    await storage.files.remove(created.id).catch(() => undefined);
    throw reason;
  }
  return created;
}

/**
 * Claims `id` (FR-8), writes `bytes` and updates the cached fields. A failure after the
 * claim carries the claimed `saveSeq` in its params, so that the writer can try again.
 */
async function write(
  storage: ProjectStorage,
  id: string,
  bytes: Uint8Array,
  formatVersion: number,
  expected?: number,
): Promise<ProjectRecord> {
  const claimed = await storage.index.claim(id, expected);
  try {
    await storage.files.write(id, bytes);
    let fields: Partial<ProjectRecord>;
    try {
      fields = cached(storage.module, bytes, formatVersion);
    } catch {
      fields = { size: bytes.length, assets: null };
    }
    return await storage.index.update(id, { ...fields, modified: storage.now().toISOString() });
  } catch (reason) {
    const failure = reason instanceof ProjectFailure ? reason : null;
    if (failure?.code === "project.storage_cleared") throw failure;
    const error =
      reason instanceof DOMException && reason.name === "QuotaExceededError"
        ? "project.quota_exceeded"
        : (failure?.code ?? "project.storage_failed");
    throw new ProjectFailure(error, reason instanceof Error ? reason.message : String(reason), {
      saveSeq: claimed.saveSeq,
    });
  }
}

async function collect(storage: ProjectStorage, now: number): Promise<ProjectAnswers["collect"]> {
  const records = await storage.index.list();
  const ids = new Set(records.map((found) => found.id));
  const old = (entry: EntryTime): boolean => now - entry.modified > COLLECT_AGE_MS;
  let directories = 0;
  for (const directory of await storage.files.directories()) {
    if (!ids.has(directory.name) && old(directory)) {
      await storage.files.remove(directory.name);
      directories += 1;
    }
  }
  let assets = 0;
  if (records.some((found) => found.assets === null)) return { assets, directories };
  const referenced = new Set(records.flatMap((found) => found.assets ?? []));
  for (const file of await listFiles(storage.assetsDirectory)) {
    const unused = isAssetHash(file.name) && !referenced.has(file.name);
    if ((unused || file.name.endsWith(".partial")) && old(file)) {
      try {
        await storage.assetsDirectory.removeEntry(file.name);
        if (unused) assets += 1;
      } catch (reason) {
        if (!isNotFound(reason)) throw reason;
      }
    }
  }
  return { assets, directories };
}

/** Builds a project file of `bytes`, one asset per step (FR-18). */
async function* pack(
  storage: ProjectStorage,
  found: ProjectRecord | null,
  bytes: Uint8Array,
  formatVersion: number,
): AsyncGenerator<void, ProjectAnswers["pack"]> {
  const thumbnail =
    found?.thumbnail == null ? undefined : new Uint8Array(await found.thumbnail.arrayBuffer());
  const now = storage.now().toISOString();
  const packer = storage.module.packer(
    bytes,
    formatVersion,
    found?.created ?? now,
    found?.modified ?? now,
    thumbnail,
  );
  try {
    for (const hash of packer.pending()) {
      yield;
      packer.addAsset(hash, await storage.assets.get(hash));
    }
    const { file, missing } = packer.finish();
    if (file.length > storage.maxProjectFile) throw tooLarge(file.length);
    // The file is made whether or not the record can be written (FR-43).
    if (found !== null)
      await storage.index.update(found.id, { exported: true }).catch(() => undefined);
    return { file, missing: missing.length };
  } finally {
    packer.free();
  }
}

/** Reads a project file into a new project, one asset per step (FR-52). */
async function* importFile(
  storage: ProjectStorage,
  bytes: Uint8Array,
): AsyncGenerator<void, ProjectAnswers["import"]> {
  const { module } = storage;
  if (bytes.length > storage.maxProjectFile) throw tooLarge(bytes.length);
  const archive = module.openArchive(bytes);
  try {
    for (const hash of archive.assets()) {
      yield;
      const asset = archive.asset(hash);
      if (asset !== undefined) await storage.assets.put(hash, asset);
    }
    let document = archive.document();
    const version = archive.documentVersion();
    const { documentId } = module.documentSummary(document, version);
    const records = await storage.index.list();
    if (records.some((found) => found.documentId === documentId)) {
      document = module.rewriteDocument(document, version, { newId: true });
    }
    const { created } = archive.manifest();
    const thumbnail = archive.thumbnail();
    const now = storage.now().toISOString();
    const imported = await createProject(storage, document, {
      created: isTime(created) ? new Date(created).toISOString() : now,
      thumbnail: thumbnail === undefined ? null : thumbnailBlob(thumbnail),
      thumbnailAt: thumbnail === undefined ? null : now,
      exported: true,
    });
    return { record: imported, report: archive.report() };
  } finally {
    archive.free();
  }
}

/** Performs `request` in steps; the generator's value is the answer. */
export async function* performProject(
  request: ProjectRequest,
  storage: ProjectStorage,
): AsyncGenerator<void, unknown> {
  const { module, index } = storage;
  switch (request.type) {
    case "list":
      return await index.list();
    case "get":
      return await index.get(request.id);
    case "create":
      return await createProject(storage, module.newDocument(request.params), {
        created: storage.now().toISOString(),
        thumbnail: null,
        thumbnailAt: null,
        exported: false,
      });
    case "read": {
      const found = await record(storage, request.id);
      return { record: found, bytes: await readDocument(storage, found) };
    }
    case "save":
      return await write(
        storage,
        request.id,
        request.bytes,
        request.formatVersion,
        request.saveSeq,
      );
    case "setThumbnail":
      return await index.update(request.id, {
        thumbnail: thumbnailBlob(request.png),
        thumbnailAt: storage.now().toISOString(),
      });
    case "rename": {
      const found = await record(storage, request.id);
      const bytes = module.rewriteDocument(await stored(storage, found), found.formatVersion, {
        name: request.name,
      });
      return await write(storage, found.id, bytes, module.formatVersion(), found.saveSeq);
    }
    case "duplicate": {
      const found = await record(storage, request.id);
      const bytes = module.rewriteDocument(await stored(storage, found), found.formatVersion, {
        name: request.name,
        newId: true,
      });
      // Duplicating claims the source as renaming does (FR-8).
      await index.claim(found.id, found.saveSeq);
      const now = storage.now().toISOString();
      return await createProject(storage, bytes, {
        created: now,
        thumbnail: found.thumbnail,
        thumbnailAt: found.thumbnail === null ? null : now,
        exported: false,
      });
    }
    case "delete":
      await index.delete(request.id);
      await storage.files.remove(request.id);
      return null;
    case "pack": {
      if (request.bytes !== undefined) {
        // The editor's document, also when its record is gone (FR-43).
        const found = await storage.index.get(request.id);
        const version = request.formatVersion ?? module.formatVersion();
        return yield* pack(storage, found, request.bytes, version);
      }
      const found = await record(storage, request.id);
      return yield* pack(storage, found, await stored(storage, found), found.formatVersion);
    }
    case "import":
      return yield* importFile(storage, request.bytes);
    case "raw": {
      const found = await record(storage, request.id);
      return await storage.files.raw(found.id);
    }
    case "collect": {
      const now = request.now === undefined ? storage.now().getTime() : Date.parse(request.now);
      return await collect(storage, now);
    }
    case "estimate": {
      const estimate = await storage.estimate();
      const override = storage.faults.estimate;
      return override === null ? estimate : { ...estimate, ...override };
    }
  }
}
