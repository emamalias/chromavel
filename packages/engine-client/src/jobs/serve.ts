// The job worker's logic (SPEC-AST-001 section 5, "Jobs"; ADR-023), apart from the worker
// global so that it can be tested with a fake module and an in-memory store. Hashing,
// probing and decoding are the engine's Rust functions (`importJob`, `decodeJob` of
// `chromavel-wasm`); this file does the store I/O around them. An export's encoding
// (`encodeJob`, SPEC-EXP-001 FR-23) needs no store; the engine client sends it only to an
// encode worker, a second instance of this worker, so that it never waits behind autosave.

import type { EngineError, HostReply, HostRequest, Job, ParamValue } from "../generated/protocol";
import { projectError, type ProjectResult } from "../projects/messages";
import { performProject, type ProjectStorage } from "../projects/serve";
import { noFaults, type StorageFaults } from "../projects/store";
import type { FromJobs, ToJobs } from "./messages";
import { type AssetStore, storeConformance } from "./store";

/** The parts of the WebAssembly module the job worker uses. */
export interface JobModule {
  importJob(bytes: Uint8Array, maxDimension: number): HostReply;
  decodeJob(hash: string, bytes: Uint8Array, maxDimension: number): HostReply;
  encodeJob(
    width: number,
    height: number,
    pixels: Uint8Array,
    format: string,
    options: Record<string, ParamValue>,
  ): HostReply;
}

export interface JobScope {
  postMessage(message: FromJobs, transfer?: Transferable[]): void;
  addEventListener(type: "message", listener: (event: MessageEvent<ToJobs>) => void): void;
}

export interface JobServices {
  /** Loads the module; a rejection fails every job. */
  module(): Promise<JobModule>;
  /** Opens the store; a rejection fails every job with `asset.storage_failed`. */
  store(): Promise<AssetStore>;
  /** A fresh, empty store of the same kind for the conformance run, and its removal. */
  scratchStore(): Promise<{ store: AssetStore; remove(): Promise<void> }>;
  /**
   * Opens project storage (SPEC-EDT-009) with `faults`; a rejection fails every project
   * request with `project.storage_unavailable` (FR-11). Without it, so do they all.
   */
  projects?(faults: StorageFaults): Promise<ProjectStorage>;
  /** Whether `faults` and `paused` messages are honored: the test-hooks build only. */
  testHooks?: boolean;
}

function failed(code: string, debug: string, params?: EngineError["params"]): HostReply {
  return { type: "Failed", error: { code, severity: "error", debug, ...(params && { params }) } };
}

function describe(reason: unknown): string {
  return reason instanceof Error ? `${reason.name}: ${reason.message}` : String(reason);
}

/** Performs one host request. */
export async function performRequest(
  request: HostRequest,
  module: JobModule,
  store: AssetStore,
): Promise<HostReply> {
  if (request.type !== "Job") return failed("bridge.malformed_message", "not a job");
  const { job } = request;
  switch (job.type) {
    case "ImportAsset": {
      const reply = module.importJob(job.bytes, job.maxDimension);
      if (reply.type !== "Imported") return reply;
      try {
        await store.put(reply.asset.hash, job.bytes);
      } catch (reason) {
        return failed("asset.storage_failed", describe(reason));
      }
      return reply;
    }
    case "DecodeImage": {
      let bytes: Uint8Array | null;
      try {
        bytes = await store.get(job.hash);
      } catch (reason) {
        return failed("asset.storage_failed", describe(reason));
      }
      if (bytes === null) {
        return failed("asset.missing", "not in the asset store", { hash: job.hash });
      }
      return module.decodeJob(job.hash, bytes, job.maxDimension);
    }
    case "CheckAssets": {
      // SPEC-EDT-008 FR-11: which of a pasted fragment's images the store holds.
      const present: string[] = [];
      try {
        for (const hash of job.hashes) if (await store.contains(hash)) present.push(hash);
      } catch (reason) {
        return failed("asset.storage_failed", describe(reason));
      }
      return { type: "AssetsChecked", present };
    }
    case "EncodeImage":
      return encode(job, module);
  }
}

/** An export's `EncodeImage` (SPEC-EXP-001 FR-23); it touches no store. */
function encode(job: Extract<Job, { type: "EncodeImage" }>, module: JobModule): HostReply {
  try {
    return module.encodeJob(job.width, job.height, job.pixels, job.format, job.options);
  } catch (reason) {
    return failed("export.encode_failed", describe(reason));
  }
}

/** Buffers of `reply` that can be transferred rather than copied. */
function transferables(reply: HostReply): Transferable[] {
  if (reply.type === "Encoded") return [reply.bytes.buffer];
  return reply.type === "Imported" || reply.type === "Decoded" ? [reply.image.pixels.buffer] : [];
}

/** One step of work; a step that is not the last answers the next one. */
type Step = () => Promise<Step | null>;

/** The buffers of a project answer that are transferred rather than copied. */
function projectTransfer(result: ProjectResult): Transferable[] {
  if (!result.ok) return [];
  const value = result.value;
  if (value instanceof Uint8Array) return [value.buffer];
  if (typeof value !== "object" || value === null) return [];
  return Object.values(value)
    .filter((field): field is Uint8Array => field instanceof Uint8Array)
    .map((field) => field.buffer);
}

function unavailable(reason: unknown): ProjectResult {
  const error = projectError(reason);
  return {
    ok: false,
    error:
      error.code === "project.storage_unavailable"
        ? error
        : { code: "project.storage_unavailable", ...(error.debug && { debug: error.debug }) },
  };
}

/**
 * Answers each message of `scope`, one step at a time. Project requests are taken before
 * queued jobs and after the step in progress; a request with several steps (a pack, an
 * import) goes back behind the project requests that arrived meanwhile after each step
 * (SPEC-EDT-009 FR-9). Jobs are answered in arrival order. The module and the stores load
 * with the first message that needs them, so an idle worker holds none of them.
 */
export function serveJobs(scope: JobScope, services: JobServices): void {
  let module: Promise<JobModule> | undefined;
  let store: Promise<AssetStore> | undefined;
  let projects: Promise<ProjectStorage> | undefined;
  const loadModule = (): Promise<JobModule> => (module ??= services.module());
  const loadStore = (): Promise<AssetStore> => (store ??= services.store());
  const storage: Step[] = [];
  const jobs: Step[] = [];
  let running = false;

  let paused = false;
  const pauseWaiters: (() => void)[] = [];
  const faults: StorageFaults = {
    ...noFaults(),
    paused: () => {
      paused = true;
      for (const waiter of pauseWaiters.splice(0)) waiter();
    },
  };
  const loadProjects = (): Promise<ProjectStorage> =>
    (projects ??=
      services.projects?.(faults) ??
      Promise.reject(new Error("no project storage in this worker")));

  async function pump(): Promise<void> {
    if (running) return;
    running = true;
    for (let step = storage.shift() ?? jobs.shift(); step; step = storage.shift() ?? jobs.shift()) {
      const next = await step();
      if (next !== null) storage.push(next);
    }
    running = false;
  }

  function enqueue(queue: Step[], step: Step): void {
    queue.push(step);
    void pump();
  }

  function project(message: Extract<ToJobs, { kind: "project" }>): Step {
    const answer = (result: ProjectResult): null => {
      scope.postMessage({ kind: "project", id: message.id, result }, projectTransfer(result));
      return null;
    };
    let steps: AsyncGenerator<void, unknown> | undefined;
    const step: Step = async () => {
      try {
        if (steps === undefined) {
          let opened: ProjectStorage;
          try {
            opened = await loadProjects();
          } catch (reason) {
            return answer(unavailable(reason));
          }
          steps = performProject(message.request, opened);
        }
        const next = await steps.next();
        return next.done === true ? answer({ ok: true, value: next.value }) : step;
      } catch (reason) {
        return answer({ ok: false, error: projectError(reason) });
      }
    };
    return step;
  }

  async function handle(
    message: Exclude<ToJobs, { kind: "project" | "faults" | "paused" }>,
  ): Promise<void> {
    switch (message.kind) {
      case "request": {
        let reply: HostReply;
        try {
          const { request } = message;
          // An encoding loads the module only: an encode worker never opens the store.
          reply =
            request.type === "Job" && request.job.type === "EncodeImage"
              ? encode(request.job, await loadModule())
              : await performRequest(request, await loadModule(), await loadStore());
        } catch (reason) {
          reply = failed("asset.storage_failed", `the job worker failed: ${describe(reason)}`);
        }
        scope.postMessage({ kind: "reply", id: message.id, reply }, transferables(reply));
        return;
      }
      case "list": {
        const hashes = await loadStore()
          .then((opened) => opened.list())
          .catch(() => []);
        scope.postMessage({ kind: "list", id: message.id, hashes });
        return;
      }
      case "conformance": {
        let failure: string | null;
        try {
          const scratch = await services.scratchStore();
          failure = await storeConformance(scratch.store);
          await scratch.remove();
        } catch (reason) {
          failure = describe(reason);
        }
        scope.postMessage({ kind: "conformance", id: message.id, failure });
        return;
      }
    }
  }

  scope.addEventListener("message", (event) => {
    const message = event.data;
    switch (message.kind) {
      case "project":
        enqueue(storage, project(message));
        return;
      case "faults":
        if (services.testHooks === true) {
          const { failWrites, pauseBeforeMove, estimate } = message.faults;
          if (failWrites !== undefined) faults.failWrites = failWrites;
          if (pauseBeforeMove !== undefined) {
            faults.pauseBeforeMove = pauseBeforeMove;
            paused = false;
          }
          if (estimate !== undefined) faults.estimate = estimate;
        }
        scope.postMessage({ kind: "faults", id: message.id });
        return;
      case "paused":
        if (services.testHooks !== true) return;
        if (paused) scope.postMessage({ kind: "paused", id: message.id });
        else
          pauseWaiters.push(() => {
            scope.postMessage({ kind: "paused", id: message.id });
          });
        return;
      default:
        enqueue(jobs, async () => {
          await handle(message);
          return null;
        });
    }
  });
}
