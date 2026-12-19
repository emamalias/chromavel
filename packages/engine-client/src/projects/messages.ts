// The project requests the job worker serves (SPEC-EDT-009 section 6) and their errors.

import type { ErrorParam, NewDocumentParams } from "../generated/protocol";
import type { ProjectRecord } from "./index-db";

/** What reading a project file noticed (FR-53); the job worker's `ArchiveReport`. */
export interface ImportReport {
  sourceVersion: number;
  migrations: number[];
  missingAssets: string[];
  damagedAssets: string[];
  clean: boolean;
}

export type ProjectRequest =
  | { type: "list" }
  | { type: "get"; id: string }
  | { type: "create"; params: NewDocumentParams }
  /** `bytes` is `null` when the project has no stored document (FR-23). */
  | { type: "read"; id: string }
  /** `saveSeq` is the value the writer last read or wrote (FR-8); `formatVersion` that of `bytes`. */
  | { type: "save"; id: string; saveSeq: number; bytes: Uint8Array; formatVersion: number }
  | { type: "setThumbnail"; id: string; png: Uint8Array }
  | { type: "rename"; id: string; name: string }
  | { type: "duplicate"; id: string; name: string }
  | { type: "delete"; id: string }
  /** Without `bytes`, the stored document; with them, the document the editor holds (FR-43, FR-47). */
  | { type: "pack"; id: string; bytes?: Uint8Array; formatVersion?: number }
  /** `name` is the file's, for messages. */
  | { type: "import"; name: string; bytes: Uint8Array }
  | { type: "raw"; id: string }
  /** FR-61; `now` (RFC 3339) replaces the present, for the test hooks. */
  | { type: "collect"; now?: string }
  | { type: "estimate" };

export interface ProjectAnswers {
  list: ProjectRecord[];
  get: ProjectRecord | null;
  create: ProjectRecord;
  read: { record: ProjectRecord; bytes: Uint8Array | null };
  save: ProjectRecord;
  setThumbnail: ProjectRecord;
  rename: ProjectRecord;
  duplicate: ProjectRecord;
  delete: null;
  pack: { file: Uint8Array; missing: number };
  import: { record: ProjectRecord; report: ImportReport };
  raw: Uint8Array | null;
  collect: { assets: number; directories: number };
  estimate: { usage: number; quota: number; persisted: boolean };
}

/** A failed project request: a code of SPEC-EDT-009 section 7, or a `format.*` code. */
export interface ProjectError {
  code: string;
  params?: Record<string, ErrorParam>;
  debug?: string;
}

export type ProjectResult = { ok: true; value: unknown } | { ok: false; error: ProjectError };

/** The faults the test hooks inject (SPEC-EDT-009 section 7); each field left out is unchanged. */
export interface ProjectFaults {
  failWrites?: "quota" | "io" | null;
  pauseBeforeMove?: boolean;
  estimate?: { usage: number; quota: number } | null;
}

/** A failure the store raises with its code. */
export class ProjectFailure extends Error {
  readonly code: string;
  readonly params: Record<string, ErrorParam> | undefined;

  constructor(code: string, debug?: string, params?: Record<string, ErrorParam>) {
    super(debug === undefined ? code : `${code}: ${debug}`);
    this.name = "ProjectFailure";
    this.code = code;
    this.params = params;
  }
}

function describe(reason: unknown): string {
  return reason instanceof Error ? `${reason.name}: ${reason.message}` : String(reason);
}

/**
 * The error a request answers with for `reason`: a `ProjectFailure`'s or an engine
 * error's code as it is, `project.quota_exceeded` for `QuotaExceededError`, and
 * `project.storage_failed` for anything else (section 7).
 */
export function projectError(reason: unknown): ProjectError {
  if (reason instanceof ProjectFailure) {
    return {
      code: reason.code,
      ...(reason.params && { params: reason.params }),
      debug: describe(reason),
    };
  }
  if (reason instanceof DOMException && reason.name === "QuotaExceededError") {
    return { code: "project.quota_exceeded", debug: describe(reason) };
  }
  if (typeof reason === "object" && reason !== null && "code" in reason) {
    const { code, params, debug } = reason as { code: unknown; params?: unknown; debug?: unknown };
    if (typeof code === "string") {
      return {
        code,
        ...(typeof params === "object" &&
          params !== null && { params: params as Record<string, ErrorParam> }),
        ...(typeof debug === "string" && { debug }),
      };
    }
  }
  return { code: "project.storage_failed", debug: describe(reason) };
}
