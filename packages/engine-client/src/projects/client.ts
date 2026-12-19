// The page's side of project storage (SPEC-EDT-009 section 7, `ProjectsClient`): one
// method per request of the job worker, rejecting with `ProjectRequestError`, and the
// `changed` broadcast that home screens in every tab listen to (FR-10). Bytes are passed
// through, never read (TR-7); the buffers given to `save`, `setThumbnail`, `pack` and
// `import` are transferred to the worker, so the caller must not use them afterwards.

import type { ErrorParam, NewDocumentParams } from "../generated/protocol";
import type { ProjectRecord } from "./index-db";
import type {
  ProjectAnswers,
  ProjectError,
  ProjectFaults,
  ProjectRequest,
  ProjectResult,
} from "./messages";

/** The name of the channel of FR-10. */
export const PROJECTS_CHANNEL = "chromavel.projects";

/** What `ProjectsClient` needs of `JobHost`. */
export interface ProjectJobs {
  project(request: ProjectRequest, transfer?: Transferable[]): Promise<ProjectResult>;
  faults(faults: ProjectFaults): Promise<void>;
  paused(): Promise<void>;
}

/** A `BroadcastChannel`, or a fake in tests. */
export interface ChangeChannel {
  postMessage(message: unknown): void;
  addEventListener(type: "message", listener: (event: MessageEvent) => void): void;
  close(): void;
}

export class ProjectRequestError extends Error {
  readonly code: string;
  readonly params: Record<string, ErrorParam> | undefined;
  readonly debug: string | undefined;

  constructor(error: ProjectError) {
    super(error.debug === undefined ? error.code : `${error.code}: ${error.debug}`);
    this.name = "ProjectRequestError";
    this.code = error.code;
    this.params = error.params;
    this.debug = error.debug;
  }
}

function isChanged(data: unknown): data is { type: "changed"; id: string } {
  return (
    typeof data === "object" &&
    data !== null &&
    (data as { type?: unknown }).type === "changed" &&
    typeof (data as { id?: unknown }).id === "string"
  );
}

export class ProjectsClient {
  readonly #jobs: ProjectJobs;
  readonly #channel: ChangeChannel | null;
  readonly #listeners = new Set<(id: string) => void>();

  /** `channel` defaults to the `BroadcastChannel` of FR-10 where there is one. */
  constructor(jobs: ProjectJobs, channel?: ChangeChannel | null) {
    this.#jobs = jobs;
    this.#channel =
      channel !== undefined
        ? channel
        : typeof BroadcastChannel === "function"
          ? new BroadcastChannel(PROJECTS_CHANNEL)
          : null;
    this.#channel?.addEventListener("message", (event) => {
      if (isChanged(event.data)) this.#notify(event.data.id);
    });
  }

  #notify(id: string): void {
    for (const listener of this.#listeners) listener(id);
  }

  async #request<T extends ProjectRequest["type"]>(
    request: Extract<ProjectRequest, { type: T }>,
    transfer: Transferable[] = [],
  ): Promise<ProjectAnswers[T]> {
    const result = await this.#jobs.project(request, transfer);
    if (!result.ok) throw new ProjectRequestError(result.error);
    return result.value as ProjectAnswers[T];
  }

  /** Tells this tab's listeners and the other tabs that `id` changed (FR-10). */
  #changed(id: string): void {
    this.#channel?.postMessage({ type: "changed", id });
    this.#notify(id);
  }

  async #changing<T>(answer: Promise<T>, id: (value: T) => string): Promise<T> {
    const value = await answer;
    this.#changed(id(value));
    return value;
  }

  /** Calls `listener` with the project ID after any project changed, here or in another tab. */
  onChanged(listener: (id: string) => void): () => void {
    this.#listeners.add(listener);
    return () => {
      this.#listeners.delete(listener);
    };
  }

  /** Every record, most recently modified first. */
  list(): Promise<ProjectRecord[]> {
    return this.#request({ type: "list" });
  }

  get(id: string): Promise<ProjectRecord | null> {
    return this.#request({ type: "get", id });
  }

  create(params: NewDocumentParams): Promise<ProjectRecord> {
    return this.#changing(this.#request({ type: "create", params }), (record) => record.id);
  }

  /** The record and the stored document's bytes, `null` when there is none (FR-20, FR-23). */
  read(id: string): Promise<ProjectAnswers["read"]> {
    return this.#request({ type: "read", id });
  }

  /**
   * Writes `bytes` (of `formatVersion`) as the stored document (FR-29). `saveSeq` is the
   * value of the record this writer last read or wrote; the answer carries the next one.
   * After a claim, a failure's `params.saveSeq` is the claimed value.
   */
  save(
    id: string,
    saveSeq: number,
    bytes: Uint8Array,
    formatVersion: number,
  ): Promise<ProjectRecord> {
    return this.#changing(
      this.#request({ type: "save", id, saveSeq, bytes, formatVersion }, [bytes.buffer]),
      () => id,
    );
  }

  setThumbnail(id: string, png: Uint8Array): Promise<ProjectRecord> {
    return this.#changing(this.#request({ type: "setThumbnail", id, png }, [png.buffer]), () => id);
  }

  rename(id: string, name: string): Promise<ProjectRecord> {
    return this.#changing(this.#request({ type: "rename", id, name }), () => id);
  }

  /** A new project from the stored document of `id` (FR-59). */
  duplicate(id: string, name: string): Promise<ProjectRecord> {
    return this.#changing(this.#request({ type: "duplicate", id, name }), (record) => record.id);
  }

  async delete(id: string): Promise<void> {
    await this.#request({ type: "delete", id });
    this.#changed(id);
  }

  /**
   * A project file of the stored document, or of `document` (bytes of `formatVersion`),
   * with the record's thumbnail; `missing` counts the assets the store lacked (FR-18).
   */
  pack(
    id: string,
    document?: { bytes: Uint8Array; formatVersion: number },
  ): Promise<ProjectAnswers["pack"]> {
    if (document === undefined) return this.#request({ type: "pack", id });
    const { bytes, formatVersion } = document;
    return this.#request({ type: "pack", id, bytes, formatVersion }, [bytes.buffer]);
  }

  /** Imports the project file `bytes`, named `name`, as a new project (FR-52). */
  import(name: string, bytes: Uint8Array): Promise<ProjectAnswers["import"]> {
    return this.#changing(
      this.#request({ type: "import", name, bytes }, [bytes.buffer]),
      ({ record }) => record.id,
    );
  }

  /** The stored `document.json` as it is (FR-23). */
  raw(id: string): Promise<Uint8Array | null> {
    return this.#request({ type: "raw", id });
  }

  /** Removes unused assets and orphaned directories (FR-61); `now` for the test hooks. */
  collect(now?: string): Promise<ProjectAnswers["collect"]> {
    return this.#request(now === undefined ? { type: "collect" } : { type: "collect", now });
  }

  estimate(): Promise<ProjectAnswers["estimate"]> {
    return this.#request({ type: "estimate" });
  }

  /** Test hooks: the faults of SPEC-EDT-009 section 7; ignored outside the test-hooks build. */
  injectFaults(faults: ProjectFaults): Promise<void> {
    return this.#jobs.faults(faults);
  }

  /** Test hooks: resolves once a write stopped by `pauseBeforeMove` has flushed its partial file. */
  paused(): Promise<void> {
    return this.#jobs.paused();
  }

  close(): void {
    this.#channel?.close();
    this.#listeners.clear();
  }
}
