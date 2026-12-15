// Main-thread side of the rendering spike (M1.4): transfers a canvas to a new spike
// worker and forwards size changes, device-loss simulation and frame readbacks.

import type {
  FromSpike,
  RenderSpikeError,
  SpikeBackend,
  SpikeIntermediate,
  SpikeSize,
  ToSpike,
} from "./messages";

export interface RenderSpikeOptions {
  backend: SpikeBackend;
  intermediate: SpikeIntermediate;
}

/** Rejection reason of `readFrame`. */
export class RenderSpikeFrameError extends Error {
  readonly error: RenderSpikeError;

  constructor(error: RenderSpikeError) {
    super(`${error.code}: ${error.debug}`);
    this.name = "RenderSpikeFrameError";
    this.error = error;
  }
}

interface PendingFrame {
  resolve(pixels: Uint8Array<ArrayBuffer>): void;
  reject(reason: RenderSpikeFrameError): void;
}

export class RenderSpikeClient {
  readonly #worker: Worker;
  readonly #listeners = new Set<(message: FromSpike) => void>();
  readonly #frames = new Map<number, PendingFrame>();
  #nextFrameId = 1;

  /** Transfers `canvas` to a new spike worker and starts rendering at `size`. */
  static start(
    canvas: HTMLCanvasElement,
    size: SpikeSize,
    options: RenderSpikeOptions,
  ): RenderSpikeClient {
    const worker = new Worker(new URL("../render-spike-worker.ts", import.meta.url), {
      type: "module",
      name: "chromavel-render-spike",
    });
    return new RenderSpikeClient(worker, canvas.transferControlToOffscreen(), size, options);
  }

  constructor(
    worker: Worker,
    offscreen: OffscreenCanvas,
    size: SpikeSize,
    options: RenderSpikeOptions,
  ) {
    this.#worker = worker;
    worker.addEventListener("message", (event: MessageEvent<FromSpike>) => {
      this.#receive(event.data);
    });
    worker.addEventListener("error", (event) => {
      event.preventDefault();
      this.#receive({
        kind: "failed",
        error: { code: "bridge.load_failed", debug: event.message || "worker failed to load" },
      });
    });
    this.#send({ kind: "start", canvas: offscreen, ...options, ...size }, [offscreen]);
  }

  /** Calls `listener` with every message from the worker; returns a function that unsubscribes. */
  onMessage(listener: (message: FromSpike) => void): () => void {
    this.#listeners.add(listener);
    return () => {
      this.#listeners.delete(listener);
    };
  }

  resize(size: SpikeSize): void {
    this.#send({ kind: "resize", ...size });
  }

  /** Destroys the WebGPU device or loses the WebGL2 context; the worker recovers. */
  loseDevice(): void {
    this.#send({ kind: "lose_device" });
  }

  /** The scene at `timeSeconds`, rendered offscreen at the given size, as RGBA8 pixels. */
  readFrame(
    timeSeconds: number,
    widthPx: number,
    heightPx: number,
  ): Promise<Uint8Array<ArrayBuffer>> {
    const id = this.#nextFrameId++;
    return new Promise((resolve, reject) => {
      this.#frames.set(id, { resolve, reject });
      this.#send({ kind: "read_frame", id, timeSeconds, widthPx, heightPx });
    });
  }

  terminate(): void {
    this.#worker.terminate();
    for (const frame of this.#frames.values()) {
      frame.reject(new RenderSpikeFrameError({ code: "gpu.unavailable", debug: "terminated" }));
    }
    this.#frames.clear();
  }

  #send(message: ToSpike, transfer: Transferable[] = []): void {
    this.#worker.postMessage(message, transfer);
  }

  #receive(message: FromSpike): void {
    if (message.kind === "frame" || message.kind === "frame_failed") {
      const frame = this.#frames.get(message.id);
      this.#frames.delete(message.id);
      if (message.kind === "frame") frame?.resolve(message.pixels);
      else frame?.reject(new RenderSpikeFrameError(message.error));
    }
    for (const listener of this.#listeners) listener(message);
  }
}
