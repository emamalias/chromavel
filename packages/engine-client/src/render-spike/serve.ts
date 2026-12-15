// Worker side of the rendering spike (M1.4): starts the spike renderer on the
// transferred canvas, renders every animation frame, reports frame timing, recovers
// from device loss by creating a new renderer on the same canvas, and reads frames back.
//
// A WebGPU device loss surfaces as `gpu.device_lost` from `render`. A WebGL2 context
// loss is not seen by `wgpu`, so the canvas's `webglcontextlost` event and
// `isContextLost()` are watched here; a new renderer is created on `webglcontextrestored`.
//
// Firefox throws `InvalidStateError` when `getContext` is called a second time on an
// OffscreenCanvas transferred to a worker, where other browsers return the existing
// context. `wgpu` calls it each time it creates a surface, so the canvas's `getContext`
// is wrapped to return the context it created first (`shareContexts`).

import type {
  FromSpike,
  RenderSpikeError,
  RenderSpikeInfo,
  SpikeBackend,
  SpikeIntermediate,
  SpikeSize,
  SpikeStats,
  ToSpike,
} from "./messages";

/** The part of `RenderSpike` (from `chromavel-wasm`) the worker uses. */
export interface SpikeRenderer {
  info(): RenderSpikeInfo;
  render(timeSeconds: number): boolean;
  resize(widthPx: number, heightPx: number, devicePixelRatio: number): void;
  readFrame(timeSeconds: number, widthPx: number, heightPx: number): SpikeReadback;
  destroyDevice(): void;
  free(): void;
}

export interface SpikeReadback {
  poll(): Uint8Array | undefined;
  free(): void;
}

export interface SpikeModule {
  create(
    canvas: OffscreenCanvas,
    backend: SpikeBackend,
    intermediate: SpikeIntermediate,
    widthPx: number,
    heightPx: number,
    devicePixelRatio: number,
  ): Promise<SpikeRenderer>;
  /** The message of the last panic, if the module panicked. */
  panicMessage(): string | undefined;
}

/** The worker's global scope and clock, replaceable in tests. */
export interface SpikeScope {
  postMessage(message: FromSpike, transfer?: Transferable[]): void;
  addEventListener(type: "message", listener: (event: MessageEvent<ToSpike>) => void): void;
  /** Calls `callback` before the next frame (`requestAnimationFrame` where workers have it). */
  requestFrame(callback: () => void): void;
  /** Resolves in a later task, so that WebGL2 fences can change. */
  nextTask(): Promise<void>;
  now(): number;
}

/** Interval of `stats` messages. */
export const STATS_INTERVAL_MS = 1000;
/** A simulated WebGL2 context loss is restored after this long, as a browser would. */
export const SIMULATED_RESTORE_DELAY_MS = 200;
/** A readback that has not completed after this many tasks fails. */
export const READBACK_MAX_POLLS = 600;

type State =
  | { kind: "idle" }
  | { kind: "starting" }
  | { kind: "running"; renderer: SpikeRenderer; info: RenderSpikeInfo; presented: boolean }
  | { kind: "lost" }
  | { kind: "failed" };

/** Serves the spike in `scope`; the module loads at once and messages wait for it. */
export function serveRenderSpike(scope: SpikeScope, load: () => Promise<SpikeModule>): void {
  const module = load();
  let loaded: SpikeModule | undefined;
  module.then(
    (value) => (loaded = value),
    () => undefined,
  );
  let state: State = { kind: "idle" };
  let canvas: OffscreenCanvas | undefined;
  let contexts = new Map<string, unknown>();
  let backend: SpikeBackend = "auto";
  let intermediate: SpikeIntermediate = "auto";
  let size: SpikeSize = { widthPx: 1, heightPx: 1, devicePixelRatio: 1 };
  let startedAt = 0;
  let lostAt: number | undefined;
  /** Set while a simulated loss waits for its restore; `getExtension` returns null on a lost context. */
  let simulatedLoss: WEBGL_lose_context | undefined;
  let stats = newStats(0);

  async function create(): Promise<void> {
    if (canvas === undefined) return;
    state = { kind: "starting" };
    let spike: SpikeModule;
    try {
      spike = await module;
    } catch (reason) {
      fail({ code: "bridge.load_failed", debug: String(reason) });
      return;
    }
    try {
      const renderer = await spike.create(
        canvas,
        backend,
        intermediate,
        size.widthPx,
        size.heightPx,
        size.devicePixelRatio,
      );
      state = { kind: "running", renderer, info: renderer.info(), presented: false };
    } catch (reason) {
      fail(spikeError(reason));
    }
  }

  function fail(error: RenderSpikeError): void {
    if (state.kind === "running") release(state.renderer);
    state = { kind: "failed" };
    scope.postMessage({ kind: "failed", error });
  }

  function onLoss(detail: string): void {
    if (state.kind !== "running") return;
    const lostBackend = state.info.backend;
    release(state.renderer);
    state = { kind: "lost" };
    lostAt = scope.now();
    scope.postMessage({ kind: "device_lost", detail });
    // WebGL2 waits for `webglcontextrestored`; a WebGPU device can be requested at once.
    if (lostBackend !== "webgl2") void create();
  }

  function frame(): void {
    if (state.kind === "failed") return;
    scope.requestFrame(frame);
    if (state.kind !== "running") return;
    if (state.info.backend === "webgl2" && webGl2(contexts)?.isContextLost() === true) {
      onLoss("WebGL2 context lost");
      return;
    }
    const now = scope.now();
    let presented: boolean;
    try {
      presented = state.renderer.render((now - startedAt) / 1000);
    } catch (reason) {
      const error = spikeError(reason);
      if (error.code === "gpu.device_lost") onLoss(error.debug);
      else fail(error);
      return;
    }
    const end = scope.now();
    if (!presented) return;
    if (!state.presented) {
      state.presented = true;
      if (lostAt === undefined) {
        scope.postMessage({ kind: "started", info: state.info, firstFrameMs: end - startedAt });
      } else {
        scope.postMessage({ kind: "recovered", info: state.info, recoveryMs: end - lostAt });
        lostAt = undefined;
      }
      stats = newStats(end);
      return;
    }
    stats.record(end, end - now);
    if (end - stats.since >= STATS_INTERVAL_MS) {
      scope.postMessage({ kind: "stats", stats: { ...stats.summary(), size } });
      stats = newStats(end);
    }
  }

  function loseDevice(): void {
    if (state.kind !== "running") return;
    if (state.info.backend === "webgpu") {
      state.renderer.destroyDevice();
      return;
    }
    const extension = webGl2(contexts)?.getExtension("WEBGL_lose_context");
    if (extension === null || extension === undefined) return;
    simulatedLoss = extension;
    extension.loseContext();
  }

  async function readFrame(message: Extract<ToSpike, { kind: "read_frame" }>): Promise<void> {
    const { id } = message;
    if (state.kind !== "running") {
      scope.postMessage({
        kind: "frame_failed",
        id,
        error: { code: "gpu.unavailable", debug: `renderer ${state.kind}` },
      });
      return;
    }
    let readback: SpikeReadback | undefined;
    try {
      readback = state.renderer.readFrame(message.timeSeconds, message.widthPx, message.heightPx);
      for (let poll = 0; poll < READBACK_MAX_POLLS; poll++) {
        const pixels = readback.poll();
        if (pixels !== undefined) {
          const copy = new Uint8Array(pixels);
          scope.postMessage({ kind: "frame", id, pixels: copy }, [copy.buffer]);
          return;
        }
        await scope.nextTask();
      }
      scope.postMessage({
        kind: "frame_failed",
        id,
        error: { code: "gpu.error", debug: "readback timed out" },
      });
    } catch (reason) {
      scope.postMessage({ kind: "frame_failed", id, error: spikeError(reason) });
    } finally {
      readback?.free();
    }
  }

  function watchContext(target: OffscreenCanvas): void {
    target.addEventListener("webglcontextlost", (event) => {
      // Without this the browser never restores the context.
      event.preventDefault();
      onLoss("webglcontextlost");
      const extension = simulatedLoss;
      if (extension !== undefined) {
        simulatedLoss = undefined;
        setTimeout(() => {
          extension.restoreContext();
        }, SIMULATED_RESTORE_DELAY_MS);
      }
    });
    target.addEventListener("webglcontextrestored", () => {
      if (state.kind === "lost") void create();
    });
  }

  function spikeError(reason: unknown): RenderSpikeError {
    if (isSpikeError(reason)) return { code: reason.code, debug: reason.debug };
    // Anything else is a trap: the module panicked and cannot be used again.
    return { code: "engine.panic", debug: loaded?.panicMessage() ?? String(reason) };
  }

  scope.addEventListener("message", (event) => {
    const message = event.data;
    switch (message.kind) {
      case "start":
        if (state.kind !== "idle") return;
        canvas = message.canvas;
        contexts = shareContexts(canvas);
        backend = message.backend;
        intermediate = message.intermediate;
        size = sizeOf(message);
        startedAt = scope.now();
        watchContext(canvas);
        void create();
        scope.requestFrame(frame);
        return;
      case "resize":
        size = sizeOf(message);
        if (state.kind === "running") {
          state.renderer.resize(message.widthPx, message.heightPx, message.devicePixelRatio);
        }
        return;
      case "lose_device":
        loseDevice();
        return;
      case "read_frame":
        void readFrame(message);
        return;
    }
  });
}

// TODO(TD-25): M2.4 decides how the renderer keeps one context per canvas.
/**
 * Makes `canvas.getContext` return the first context of each type on later calls, and
 * returns the contexts it created, by type. See the Firefox note at the top.
 */
function shareContexts(canvas: OffscreenCanvas): Map<string, unknown> {
  const contexts = new Map<string, unknown>();
  const getContext = canvas.getContext.bind(canvas) as (type: string, options?: unknown) => unknown;
  Object.defineProperty(canvas, "getContext", {
    value: (type: string, options?: unknown): unknown => {
      if (!contexts.has(type)) {
        const context = getContext(type, options);
        if (context === null) return null;
        contexts.set(type, context);
      }
      return contexts.get(type);
    },
  });
  return contexts;
}

/** The WebGL2 context `wgpu` created, if any. */
function webGl2(contexts: Map<string, unknown>): WebGL2RenderingContext | undefined {
  return contexts.get("webgl2") as WebGL2RenderingContext | undefined;
}

function sizeOf({ widthPx, heightPx, devicePixelRatio }: SpikeSize): SpikeSize {
  return { widthPx, heightPx, devicePixelRatio };
}

/** Frees a renderer; after a trap the module may throw again, which changes nothing. */
function release(renderer: SpikeRenderer): void {
  try {
    renderer.free();
  } catch {
    // The renderer is unusable either way.
  }
}

function isSpikeError(value: unknown): value is RenderSpikeError {
  return (
    typeof value === "object" &&
    value !== null &&
    "code" in value &&
    typeof value.code === "string" &&
    "debug" in value &&
    typeof value.debug === "string"
  );
}

function newStats(since: number) {
  let frames = 0;
  let last = since;
  let intervalTotal = 0;
  let intervalMax = 0;
  let renderTotal = 0;
  return {
    since,
    record(at: number, renderMs: number): void {
      const interval = at - last;
      last = at;
      frames++;
      intervalTotal += interval;
      intervalMax = Math.max(intervalMax, interval);
      renderTotal += renderMs;
    },
    summary(): Omit<SpikeStats, "size"> {
      return {
        frames,
        meanFrameIntervalMs: frames === 0 ? 0 : intervalTotal / frames,
        maxFrameIntervalMs: intervalMax,
        meanRenderMs: frames === 0 ? 0 : renderTotal / frames,
      };
    },
  };
}
