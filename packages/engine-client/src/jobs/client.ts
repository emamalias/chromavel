// The main thread's side of the job worker (SPEC-AST-001 section 5): performs the engine's
// host requests there (`EngineClientOptions.host`) and answers with their replies. A second
// instance of the same worker is an export's encode worker (SPEC-EXP-001 FR-23,
// `JobHost.startEncoder`), started for one export and ended with it.

import type { HostReply, HostRequest } from "../generated/protocol";
import type { ProjectFaults, ProjectRequest, ProjectResult } from "../projects/messages";
import type { FromJobs, ToJobs } from "./messages";

/** A channel to the job worker; a fake in unit tests. */
export interface JobWorker {
  postMessage(message: ToJobs, transfer?: Transferable[]): void;
  addEventListener(type: "message", listener: (event: MessageEvent<FromJobs>) => void): void;
  addEventListener(type: "error", listener: (event: ErrorEvent) => void): void;
  terminate(): void;
}

type Waiting = (message: FromJobs) => void;

export class JobHost {
  readonly #start: () => JobWorker;
  #worker: JobWorker | null = null;
  readonly #waiting = new Map<number, Waiting>();
  #nextId = 1;
  #failure: string | null = null;

  /** `start` creates the worker, on the first request: pages that never import hold none. */
  constructor(start: () => JobWorker) {
    this.#start = start;
  }

  #connect(): JobWorker {
    if (this.#worker !== null) return this.#worker;
    const worker = this.#start();
    this.#worker = worker;
    worker.addEventListener("message", (event) => {
      const waiting = this.#waiting.get(event.data.id);
      this.#waiting.delete(event.data.id);
      waiting?.(event.data);
    });
    worker.addEventListener("error", (event) => {
      event.preventDefault();
      this.#failure = event.message || "the job worker failed to load";
      const waiting = [...this.#waiting.values()];
      this.#waiting.clear();
      for (const answer of waiting) answer(this.#failed(-1));
    });
    return worker;
  }

  /** Starts a job worker running `job-worker.ts`. */
  static start(): JobHost {
    return new JobHost(
      () =>
        new Worker(new URL("../job-worker.ts", import.meta.url), {
          type: "module",
          name: "chromavel-jobs",
        }),
    );
  }

  #failedReply(): HostReply {
    return {
      type: "Failed",
      error: { code: "asset.storage_failed", severity: "error", debug: this.#failure ?? "" },
    };
  }

  #failed(id: number): FromJobs {
    return { kind: "reply", id, reply: this.#failedReply() };
  }

  #send(message: (id: number) => ToJobs, transfer: Transferable[] = []): Promise<FromJobs> {
    const id = this.#nextId++;
    if (this.#failure !== null) return Promise.resolve(this.#failed(id));
    const worker = this.#connect();
    return new Promise((resolve) => {
      this.#waiting.set(id, resolve);
      worker.postMessage(message(id), transfer);
    });
  }

  /** Starts an encode worker: the job worker's script in a worker of its own. */
  static startEncoder(): JobHost {
    return new JobHost(
      () =>
        new Worker(new URL("../job-worker.ts", import.meta.url), {
          type: "module",
          name: "chromavel-encode",
        }),
    );
  }

  /**
   * Performs `request`; never rejects: failures are `Failed` replies. The bytes of an
   * import and the pixels of an encoding are transferred to the worker, so the caller must
   * not use them afterwards.
   */
  readonly run = async (request: HostRequest): Promise<HostReply> => {
    const transfer =
      request.type === "Job" && request.job.type === "ImportAsset"
        ? [request.job.bytes.buffer]
        : request.type === "Job" && request.job.type === "EncodeImage"
          ? [request.job.pixels.buffer]
          : [];
    const answer = await this.#send((id) => ({ kind: "request", id, request }), transfer);
    return answer.kind === "reply" ? answer.reply : this.#failedReply();
  };

  /** The stored asset hashes. */
  async list(): Promise<string[]> {
    const answer = await this.#send((id) => ({ kind: "list", id }));
    return answer.kind === "list" ? answer.hashes : [];
  }

  /** Runs the store conformance cases on a scratch store; `null` when all pass. */
  async conformance(): Promise<string | null> {
    const answer = await this.#send((id) => ({ kind: "conformance", id }));
    return answer.kind === "conformance" ? answer.failure : (this.#failure ?? "no answer");
  }

  /**
   * Performs a project storage request (SPEC-EDT-009 section 6); never rejects. A worker
   * that failed answers `project.storage_failed`. `transfer` moves the request's buffers.
   */
  async project(request: ProjectRequest, transfer: Transferable[] = []): Promise<ProjectResult> {
    const answer = await this.#send((id) => ({ kind: "project", id, request }), transfer);
    return answer.kind === "project"
      ? answer.result
      : {
          ok: false,
          error: { code: "project.storage_failed", debug: this.#failure ?? "no answer" },
        };
  }

  /** Test hooks: sets the faults the project store injects. */
  async faults(faults: ProjectFaults): Promise<void> {
    await this.#send((id) => ({ kind: "faults", id, faults }));
  }

  /** Test hooks: resolves once a write stopped by `pauseBeforeMove` has flushed its partial file. */
  async paused(): Promise<void> {
    await this.#send((id) => ({ kind: "paused", id }));
  }

  /** Ends the worker; what is waiting is answered as failed, and later requests fail. */
  terminate(): void {
    this.#worker?.terminate();
    this.#failure ??= "the worker was ended";
    const waiting = [...this.#waiting.entries()];
    this.#waiting.clear();
    for (const [id, answer] of waiting) answer(this.#failed(id));
  }
}
