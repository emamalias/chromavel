// Worker side of the rendering spike (M1.4) against a fake module and canvas: start,
// frame statistics, recovery from a WebGPU device loss and from a WebGL2 context loss,
// readback polling, failures, and the shared `getContext` that Firefox needs. The real
// module is exercised in browsers by apps/web/e2e/render-spike.spec.ts.
import { expect, test } from "vitest";

import type { FromSpike, RenderSpikeInfo, SpikeBackend, ToSpike } from "./messages";
import {
  serveRenderSpike,
  SIMULATED_RESTORE_DELAY_MS,
  type SpikeModule,
  type SpikeRenderer,
  type SpikeScope,
  STATS_INTERVAL_MS,
} from "./serve";

class FakeScope implements SpikeScope {
  readonly posted: FromSpike[] = [];
  time = 0;
  #listener: (event: MessageEvent<ToSpike>) => void = () => undefined;
  #frame: (() => void) | undefined;

  postMessage(message: FromSpike): void {
    this.posted.push(message);
  }

  addEventListener(_type: "message", listener: (event: MessageEvent<ToSpike>) => void): void {
    this.#listener = listener;
  }

  requestFrame(callback: () => void): void {
    this.#frame = callback;
  }

  nextTask(): Promise<void> {
    return settle();
  }

  now(): number {
    return this.time;
  }

  deliver(data: ToSpike): void {
    this.#listener(new MessageEvent("message", { data }));
  }

  /** Advances the clock by `ms` and runs the pending frame callback. */
  frame(ms = 16): void {
    this.time += ms;
    const callback = this.#frame;
    this.#frame = undefined;
    callback?.();
  }

  kinds(): string[] {
    return this.posted.map((message) => message.kind);
  }
}

/** A canvas that, like Firefox's in a worker, throws on a second `getContext` call. */
class FakeCanvas extends EventTarget {
  getContextCalls = 0;
  readonly context = new FakeWebGl2();

  getContext(type: string): unknown {
    this.getContextCalls++;
    if (this.getContextCalls > 1) throw new Error("InvalidStateError: second getContext");
    return type === "webgl2" ? this.context : null;
  }
}

class FakeWebGl2 {
  lost = false;
  restored = 0;

  isContextLost(): boolean {
    return this.lost;
  }

  /** Like WebGL, returns null on a lost context. */
  getExtension(name: string) {
    if (name !== "WEBGL_lose_context" || this.lost) return null;
    return {
      loseContext: () => {
        this.lost = true;
      },
      restoreContext: () => {
        this.lost = false;
        this.restored++;
      },
    };
  }
}

/** Carries `code` and `debug` like the object `RenderSpike` throws. */
class SpikeFailure extends Error {
  readonly code: string;
  readonly debug: string;

  constructor(code: string, debug: string) {
    super(code);
    this.code = code;
    this.debug = debug;
  }
}

interface Control {
  created: number;
  freed: number;
  failNextCreate?: { code: string; debug: string } | undefined;
  deviceLost: boolean;
  trap: boolean;
  readbackPolls: number;
}

function newControl(): Control {
  return { created: 0, freed: 0, deviceLost: false, trap: false, readbackPolls: 1 };
}

function fakeModule(control: Control): SpikeModule {
  return {
    panicMessage: () => "panicked at render.rs",
    create: (canvas, backend: SpikeBackend) => {
      if (control.failNextCreate !== undefined) {
        const error = control.failNextCreate;
        control.failNextCreate = undefined;
        return Promise.reject(new SpikeFailure(error.code, error.debug));
      }
      // As `wgpu` does: each new surface asks the canvas for its context.
      if (backend === "webgl2") canvas.getContext("webgl2");
      control.created++;
      control.deviceLost = false;
      const info: RenderSpikeInfo = {
        backend: backend === "webgl2" ? "webgl2" : "webgpu",
        adapter: "fake",
        surfaceFormat: "Bgra8Unorm",
        intermediateFormat: "Rgba16Float",
        float16Renderable: true,
        maxTextureDimension2d: 8192,
      };
      const renderer: SpikeRenderer = {
        info: () => info,
        render: () => {
          if (control.trap) throw new WebAssembly.RuntimeError("unreachable");
          if (control.deviceLost) {
            throw new SpikeFailure("gpu.device_lost", "Destroyed: device destroyed");
          }
          return true;
        },
        resize: () => undefined,
        destroyDevice: () => {
          control.deviceLost = true;
        },
        readFrame: () => {
          let polls = 0;
          return {
            poll: () =>
              ++polls < control.readbackPolls ? undefined : new Uint8Array([1, 2, 3, 4]),
            free: () => undefined,
          };
        },
        free: () => {
          control.freed++;
        },
      };
      return Promise.resolve(renderer);
    },
  };
}

/** Lets queued promise callbacks and zero-delay timers run. */
async function settle(): Promise<void> {
  await new Promise((resolve) => setTimeout(resolve, 0));
}

function start(backend: SpikeBackend, control: Control) {
  const scope = new FakeScope();
  const canvas = new FakeCanvas();
  serveRenderSpike(scope, () => Promise.resolve(fakeModule(control)));
  scope.deliver({
    kind: "start",
    canvas: canvas as unknown as OffscreenCanvas,
    backend,
    intermediate: "auto",
    widthPx: 800,
    heightPx: 600,
    devicePixelRatio: 2,
  });
  return { scope, canvas };
}

test("the first presented frame reports started with the renderer info", async () => {
  const { scope } = start("webgpu", newControl());
  await settle();
  scope.frame();
  expect(scope.posted).toEqual([
    {
      kind: "started",
      firstFrameMs: 16,
      info: expect.objectContaining({ backend: "webgpu" }) as unknown,
    },
  ]);
});

test("frame statistics are posted once per interval with the canvas size", async () => {
  const { scope } = start("webgpu", newControl());
  await settle();
  scope.frame();
  scope.deliver({ kind: "resize", widthPx: 1000, heightPx: 500, devicePixelRatio: 1.5 });
  for (let elapsed = 0; elapsed < STATS_INTERVAL_MS; elapsed += 20) scope.frame(20);
  expect(scope.posted.find((message) => message.kind === "stats")).toEqual({
    kind: "stats",
    stats: {
      size: { widthPx: 1000, heightPx: 500, devicePixelRatio: 1.5 },
      frames: 50,
      meanFrameIntervalMs: 20,
      maxFrameIntervalMs: 20,
      meanRenderMs: 0,
    },
  });
});

test("a lost WebGPU device is replaced at once and reported as recovered", async () => {
  const control = newControl();
  const { scope } = start("webgpu", control);
  await settle();
  scope.frame();
  scope.deliver({ kind: "lose_device" });
  scope.frame();
  await settle();
  scope.frame();
  expect(scope.kinds()).toEqual(["started", "device_lost", "recovered"]);
  expect(control).toMatchObject({ created: 2, freed: 1 });
});

test("a lost WebGL2 context is restored, then replaced on the canvas's first context", async () => {
  const control = newControl();
  const { scope, canvas } = start("webgl2", control);
  await settle();
  scope.frame();
  scope.deliver({ kind: "lose_device" });
  // The browser dispatches the event in a later task.
  const lost = new Event("webglcontextlost", { cancelable: true });
  canvas.dispatchEvent(lost);
  expect(lost.defaultPrevented).toBe(true);
  scope.frame();
  expect(scope.kinds()).toEqual(["started", "device_lost"]);

  await new Promise((resolve) => setTimeout(resolve, SIMULATED_RESTORE_DELAY_MS + 10));
  expect(canvas.context.restored).toBe(1);
  canvas.dispatchEvent(new Event("webglcontextrestored"));
  await settle();
  scope.frame();
  expect(scope.kinds()).toEqual(["started", "device_lost", "recovered"]);
  // The second renderer got the first context instead of a second `getContext` call.
  expect(control.created).toBe(2);
  expect(canvas.getContextCalls).toBe(1);
});

test("a WebGL2 context found lost before its event arrives is handled as a loss", async () => {
  const { scope, canvas } = start("webgl2", newControl());
  await settle();
  scope.frame();
  canvas.context.lost = true;
  scope.frame();
  expect(scope.kinds()).toEqual(["started", "device_lost"]);
});

test("no adapter fails with gpu.unavailable", async () => {
  const control = newControl();
  control.failNextCreate = { code: "gpu.unavailable", debug: "no adapter" };
  const { scope } = start("auto", control);
  await settle();
  expect(scope.posted).toEqual([
    { kind: "failed", error: { code: "gpu.unavailable", debug: "no adapter" } },
  ]);
});

test("a trap fails with engine.panic and the panic message, and rendering stops", async () => {
  const control = newControl();
  const { scope } = start("webgpu", control);
  await settle();
  scope.frame();
  control.trap = true;
  scope.frame();
  scope.frame();
  expect(scope.posted.slice(1)).toEqual([
    { kind: "failed", error: { code: "engine.panic", debug: "panicked at render.rs" } },
  ]);
  expect(control.freed).toBe(1);
});

test("a readback is polled once per task until its pixels arrive", async () => {
  const control = newControl();
  control.readbackPolls = 3;
  const { scope } = start("webgpu", control);
  await settle();
  scope.frame();
  scope.deliver({ kind: "read_frame", id: 7, timeSeconds: 1, widthPx: 1, heightPx: 1 });
  for (let task = 0; task < 4; task++) await settle();
  expect(scope.posted.at(-1)).toEqual({
    kind: "frame",
    id: 7,
    pixels: new Uint8Array([1, 2, 3, 4]),
  });
});

test("a readback before the renderer runs fails", () => {
  const { scope } = start("webgpu", newControl());
  scope.deliver({ kind: "read_frame", id: 1, timeSeconds: 0, widthPx: 1, heightPx: 1 });
  expect(scope.posted).toEqual([
    {
      kind: "frame_failed",
      id: 1,
      error: { code: "gpu.unavailable", debug: "renderer starting" },
    },
  ]);
});

test("a module that fails to load fails with bridge.load_failed", async () => {
  const scope = new FakeScope();
  serveRenderSpike(scope, () => Promise.reject(new Error("404")));
  scope.deliver({
    kind: "start",
    canvas: new FakeCanvas() as unknown as OffscreenCanvas,
    backend: "auto",
    intermediate: "auto",
    widthPx: 1,
    heightPx: 1,
    devicePixelRatio: 1,
  });
  await settle();
  expect(scope.posted).toEqual([
    { kind: "failed", error: { code: "bridge.load_failed", debug: "Error: 404" } },
  ]);
});
