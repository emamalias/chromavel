// Main-thread side of `/dev/compositor` (SPEC-RND-001 T-13): starts a compositor worker
// and asks it to draw command scripts.

import type {
  CompositorBackend,
  CompositorImage,
  CompositorInfo,
  CompositorJob,
  FromCompositor,
  ToCompositor,
} from "./messages";

/** Rejection reason of `start` and `draw`. */
export class CompositorError extends Error {
  readonly code: string;

  constructor(code: string, debug: string) {
    super(`${code}: ${debug}`);
    this.name = "CompositorError";
    this.code = code;
  }
}

interface Pending {
  resolve(image: CompositorImage): void;
  reject(reason: CompositorError): void;
}

/** The parts of a `Worker` the client uses. */
export type CompositorWorker = Pick<Worker, "postMessage" | "addEventListener">;

export class CompositorClient {
  readonly info: CompositorInfo;
  readonly #worker: CompositorWorker;
  readonly #pending: Map<number, Pending>;
  #nextId = 1;

  /** Starts a compositor worker on `backend`; rejects if no renderer can be had. */
  static start(
    backend: CompositorBackend,
    worker: CompositorWorker = new Worker(new URL("../compositor-worker.ts", import.meta.url), {
      type: "module",
      name: "chromavel-compositor",
    }),
  ): Promise<CompositorClient> {
    const pending = new Map<number, Pending>();
    return new Promise((resolve, reject) => {
      worker.addEventListener("message", (event: MessageEvent<FromCompositor>) => {
        const message = event.data;
        switch (message.kind) {
          case "started":
            resolve(new CompositorClient(worker, pending, message.info));
            break;
          case "failed":
            reject(new CompositorError(message.error.code, message.error.debug));
            break;
          case "image":
            pending.get(message.id)?.resolve(message.image);
            pending.delete(message.id);
            break;
          case "draw_failed":
            pending
              .get(message.id)
              ?.reject(new CompositorError(message.error.code, message.error.debug));
            pending.delete(message.id);
            break;
        }
      });
      worker.addEventListener("error", (event) => {
        event.preventDefault();
        reject(new CompositorError("bridge.load_failed", event.message || "worker failed to load"));
      });
      const start: ToCompositor = { kind: "start", backend };
      worker.postMessage(start);
    });
  }

  private constructor(
    worker: CompositorWorker,
    pending: Map<number, Pending>,
    info: CompositorInfo,
  ) {
    this.#worker = worker;
    this.#pending = pending;
    this.info = info;
  }

  /** Draws `job` and resolves with the read-back image (premultiplied RGBA8). */
  draw(job: CompositorJob): Promise<CompositorImage> {
    const id = this.#nextId++;
    return new Promise((resolve, reject) => {
      this.#pending.set(id, { resolve, reject });
      const message: ToCompositor = { kind: "draw", id, job };
      this.#worker.postMessage(message);
    });
  }
}
