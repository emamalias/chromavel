// The compositor worker's logic, apart from the worker global so that it can be tested
// with a fake harness.

import type { RenderSpikeError } from "#engine-wasm";

import type {
  CompositorBackend,
  CompositorImage,
  CompositorInfo,
  CompositorJob,
  FromCompositor,
  ToCompositor,
} from "./messages";

/** The parts of the WebAssembly `CompositorHarness` the worker uses. */
export interface Harness {
  info(): CompositorInfo;
  screen(
    script: string,
    widthPx: number,
    heightPx: number,
    devicePixelRatio: number,
  ): { poll(): CompositorImage | undefined };
  export(script: string, scale: number): { poll(): CompositorImage | undefined };
}

export interface CompositorScope {
  postMessage(message: FromCompositor, transfer?: Transferable[]): void;
  addEventListener(type: "message", listener: (event: MessageEvent<ToCompositor>) => void): void;
  /** Resolves in a later task, so that read-back callbacks can run. */
  nextTask(): Promise<void>;
}

/** The harness throws `RenderSpikeError` objects; anything else is a `gpu.error`. */
function asError(reason: unknown): RenderSpikeError {
  if (typeof reason === "object" && reason !== null && "code" in reason && "debug" in reason) {
    return { code: String(reason.code), debug: String(reason.debug) };
  }
  return { code: "gpu.error", debug: String(reason) };
}

/** Starts the harness on `start` and answers each `draw` with its read-back image. */
export function serveCompositor(
  scope: CompositorScope,
  create: (backend: CompositorBackend) => Promise<Harness>,
): void {
  let harness: Promise<Harness> | undefined;
  // Draws run one after another: the harness has one renderer.
  let queue = Promise.resolve();

  async function draw(id: number, job: CompositorJob): Promise<void> {
    const ready = await harness?.catch(() => undefined);
    if (ready === undefined) {
      scope.postMessage({
        kind: "draw_failed",
        id,
        error: { code: "gpu.unavailable", debug: "the renderer did not start" },
      });
      return;
    }
    try {
      const pending =
        job.kind === "screen"
          ? ready.screen(job.script, job.widthPx, job.heightPx, job.devicePixelRatio)
          : ready.export(job.script, job.scale);
      let image = pending.poll();
      while (image === undefined) {
        await scope.nextTask();
        image = pending.poll();
      }
      scope.postMessage({ kind: "image", id, image }, [image.rgba.buffer]);
    } catch (reason) {
      scope.postMessage({ kind: "draw_failed", id, error: asError(reason) });
    }
  }

  scope.addEventListener("message", (event) => {
    const message = event.data;
    if (message.kind === "start") {
      harness = create(message.backend);
      harness.then(
        (ready) => {
          scope.postMessage({ kind: "started", info: ready.info() });
        },
        (reason: unknown) => {
          scope.postMessage({ kind: "failed", error: asError(reason) });
        },
      );
    } else {
      queue = queue.then(() => draw(message.id, message.job));
    }
  });
}
