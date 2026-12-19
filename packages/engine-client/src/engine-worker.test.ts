// Worker side of the bridge (SPEC-ENG-003 section 5, edge cases): load failure, ordered
// handling while the module loads, a trap turned into `fatal` `engine.panic`, and a
// poisoned session that never calls the module again; and the canvas and frame loop of
// SPEC-EDT-001 section 5; a lost WebGL2 context (TD-42) and the test-hooks capture
// (SPEC-RND-001 T-13); the selection's picture (SPEC-EDT-008 FR-24). The real module is exercised in the browser by T-11 and T-12, and
// by `compositor.spec.ts`.
import { afterEach, expect, test, vi } from "vitest";

import type { DebugReply } from "./client";
import {
  type DebugCaptureLike,
  type EngineModule,
  type ExportStepLike,
  type SelectionImageReply,
  type SelectionPictureLike,
  serveEngine,
  type WorkerScope,
} from "./engine-worker";
import type { FromEngine } from "./generated/protocol";

class FakeScope implements WorkerScope {
  readonly posted: FromEngine[] = [];
  #listener: (event: MessageEvent) => void = () => undefined;
  /** Animation-frame callbacks not yet run. */
  frames: (() => void)[] = [];

  postMessage(message: FromEngine): void {
    this.posted.push(message);
  }

  addEventListener(_type: "message", listener: (event: MessageEvent) => void): void {
    this.#listener = listener;
  }

  deliver(data: unknown): void {
    this.#listener(new MessageEvent("message", { data }));
  }

  requestAnimationFrame(callback: () => void): void {
    this.frames.push(callback);
  }

  /** Runs the animation-frame callbacks requested so far. */
  runFrames(): void {
    const frames = this.frames;
    this.frames = [];
    for (const frame of frames) frame();
  }
}

/** What the fake bridge's canvas and frame calls did, and its frame requester. */
interface FakeCanvasCalls {
  attached: unknown[];
  frames: number;
  requestFrame: () => void;
  /** When set, `renderFrame` rejects as a trap does. */
  trapFrame: boolean;
  /** Answers of `debugCaptureScreen`, in turn; without it the bridge has no capture. */
  captures?: DebugCaptureLike[];
  /** Answers of `renderSelection` and `renderThumbnail`, in turn; without it the bridge has no canvas. */
  pictures?: SelectionPictureLike[];
  /** The sizes `renderThumbnail` was asked for. */
  thumbnails: number[];
}

afterEach(() => {
  vi.unstubAllGlobals();
});

/** A module whose bridge answers every message and panics on `{ panic: true }`. */
function fakeModule(
  calls: unknown[],
  canvas: FakeCanvasCalls = {
    attached: [],
    frames: 0,
    requestFrame: () => undefined,
    trapFrame: false,
    thumbnails: [],
  },
): EngineModule {
  let report: (message: string) => void = () => undefined;
  return {
    setPanicReporter(reporter) {
      report = reporter;
    },
    createBridge: () => ({
      handle(message) {
        calls.push(message);
        if (typeof message === "object" && message !== null && "panic" in message) {
          report("panicked at bridge.rs: DebugPanic requested");
          throw new WebAssembly.RuntimeError("unreachable");
        }
        return [
          {
            kind: "result",
            id: calls.length,
            ok: false,
            error: { code: "bridge.unknown_command", severity: "error" },
          },
        ];
      },
      attachCanvas(offscreen) {
        canvas.attached.push(offscreen);
        return Promise.resolve([
          {
            kind: "event",
            event: { type: "Notice", notice: { code: "attached", severity: "info" } },
          },
        ]);
      },
      renderFrame() {
        canvas.frames += 1;
        if (canvas.trapFrame) {
          report("panicked at canvas.rs");
          return Promise.reject(new WebAssembly.RuntimeError("unreachable"));
        }
        return Promise.resolve([
          { kind: "event", event: { type: "Notice", notice: { code: "frame", severity: "info" } } },
        ]);
      },
      setFrameRequester(callback) {
        canvas.requestFrame = callback;
      },
      ...(canvas.pictures === undefined
        ? {}
        : {
            renderSelection: () => {
              const next = canvas.pictures?.shift();
              if (next === undefined) throw new Error("no picture");
              return next;
            },
            renderThumbnail: (maxSide: number) => {
              canvas.thumbnails.push(maxSide);
              const next = canvas.pictures?.shift();
              if (next === undefined) throw new Error("no picture");
              return next;
            },
          }),
      ...(canvas.captures === undefined
        ? {}
        : {
            debugCaptureScreen: () => {
              const next = canvas.captures?.shift();
              if (next === undefined) throw new Error("render.invalid_request: no renderer");
              return next;
            },
          }),
    }),
  };
}

function canvasCalls(): FakeCanvasCalls {
  return {
    attached: [],
    frames: 0,
    requestFrame: () => undefined,
    trapFrame: false,
    thumbnails: [],
  };
}

/** The notice codes of `posted`, in order. */
function notices(posted: FromEngine[]): string[] {
  return posted.flatMap((reply) =>
    reply.kind === "event" && reply.event.type === "Notice" ? [reply.event.notice.code] : [],
  );
}

/** Lets queued promise callbacks run. */
async function settle(): Promise<void> {
  await new Promise((resolve) => setTimeout(resolve, 0));
}

test("messages received while the module loads are handled in order once it loads", async () => {
  const scope = new FakeScope();
  const calls: unknown[] = [];
  let finishLoading: (module: EngineModule) => void = () => undefined;
  serveEngine(
    scope,
    () =>
      new Promise((resolve) => {
        finishLoading = resolve;
      }),
  );
  scope.deliver({ id: 1 });
  scope.deliver({ id: 2 });
  await settle();
  expect(calls).toEqual([]);

  finishLoading(fakeModule(calls));
  await settle();
  expect(calls).toEqual([{ id: 1 }, { id: 2 }]);
  expect(scope.posted.map((reply) => (reply.kind === "result" ? reply.id : null))).toEqual([1, 2]);
});

test("a module that fails to load posts fatal bridge.load_failed and answers requests itself", async () => {
  const scope = new FakeScope();
  serveEngine(scope, () => Promise.reject(new TypeError("Failed to fetch")));
  scope.deliver({ kind: "query", id: 7, query: { type: "GetEngineInfo" } });
  await settle();
  expect(scope.posted).toEqual([
    {
      kind: "fatal",
      error: { code: "bridge.load_failed", severity: "fatal", debug: "TypeError: Failed to fetch" },
    },
    {
      kind: "result",
      id: 7,
      ok: false,
      error: { code: "bridge.session_poisoned", severity: "error" },
    },
  ]);
});

test("a bridge that cannot be created fails the load like a module that does not load", async () => {
  const scope = new FakeScope();
  serveEngine(scope, () =>
    Promise.resolve({
      ...fakeModule([]),
      createBridge: () => {
        throw new Error("no crypto.getRandomValues");
      },
    }),
  );
  scope.deliver({ kind: "query", id: 4, query: { type: "GetEngineInfo" } });
  await settle();
  expect(scope.posted).toEqual([
    {
      kind: "fatal",
      error: {
        code: "bridge.load_failed",
        severity: "fatal",
        debug: "Error: no crypto.getRandomValues",
      },
    },
    {
      kind: "result",
      id: 4,
      ok: false,
      error: { code: "bridge.session_poisoned", severity: "error" },
    },
  ]);
});

test("a trap posts fatal engine.panic with the panic message and poisons the session", async () => {
  const scope = new FakeScope();
  const calls: unknown[] = [];
  serveEngine(scope, () => Promise.resolve(fakeModule(calls)));
  scope.deliver({ panic: true });
  scope.deliver({ kind: "query", id: 3, query: { type: "GetEngineInfo" } });
  scope.deliver({ kind: "dispose" });
  await settle();

  expect(calls).toEqual([{ panic: true }]);
  expect(scope.posted).toEqual([
    {
      kind: "fatal",
      error: {
        code: "engine.panic",
        severity: "fatal",
        debug: "panicked at bridge.rs: DebugPanic requested",
      },
    },
    {
      kind: "result",
      id: 3,
      ok: false,
      error: { code: "bridge.session_poisoned", severity: "error" },
    },
  ]);
});

test("frame requests become one animation frame, drawn in the message queue", async () => {
  const scope = new FakeScope();
  const canvas = canvasCalls();
  serveEngine(scope, () => Promise.resolve(fakeModule([], canvas)));
  await settle();
  canvas.requestFrame();
  canvas.requestFrame();
  expect(scope.frames).toHaveLength(1);

  scope.runFrames();
  await settle();
  expect(canvas.frames).toBe(1);
  expect(notices(scope.posted)).toEqual(["frame"]);

  // A request after the frame ran asks for another.
  canvas.requestFrame();
  expect(scope.frames).toHaveLength(1);
});

/** An `OffscreenCanvas` stand-in with events and one WebGL2 context. */
class FakeOffscreenCanvas extends EventTarget {
  readonly width = 1;
  contextsCreated = 0;

  getContext(): object {
    this.contextsCreated += 1;
    return { context: this.contextsCreated };
  }
}

test("an attach_canvas message hands its OffscreenCanvas to the bridge", async () => {
  vi.stubGlobal("OffscreenCanvas", FakeOffscreenCanvas);
  const scope = new FakeScope();
  const calls: unknown[] = [];
  const canvas = canvasCalls();
  serveEngine(scope, () => Promise.resolve(fakeModule(calls, canvas)));
  const offscreen = new FakeOffscreenCanvas();
  scope.deliver({ kind: "attach_canvas", canvas: offscreen });
  // Without a canvas the message is the bridge's to answer as malformed.
  scope.deliver({ kind: "attach_canvas", canvas: {} });
  await settle();
  expect(canvas.attached).toEqual([offscreen]);
  expect(calls).toEqual([{ kind: "attach_canvas", canvas: {} }]);
  expect(notices(scope.posted)).toEqual(["attached"]);
});

test("a trap while drawing a frame posts fatal engine.panic", async () => {
  const scope = new FakeScope();
  const canvas = canvasCalls();
  canvas.trapFrame = true;
  serveEngine(scope, () => Promise.resolve(fakeModule([], canvas)));
  await settle();
  canvas.requestFrame();
  scope.runFrames();
  await settle();
  expect(scope.posted).toEqual([
    {
      kind: "fatal",
      error: { code: "engine.panic", severity: "fatal", debug: "panicked at canvas.rs" },
    },
  ]);
  // Nothing is drawn after the session is poisoned.
  canvas.requestFrame();
  scope.runFrames();
  await settle();
  expect(canvas.frames).toBe(1);
});

test("a lost WebGL2 context draws no frames and attaches the canvas again once restored", async () => {
  // TD-42.
  vi.stubGlobal("OffscreenCanvas", FakeOffscreenCanvas);
  const scope = new FakeScope();
  const canvas = canvasCalls();
  serveEngine(scope, () => Promise.resolve(fakeModule([], canvas)));
  const offscreen = new FakeOffscreenCanvas();
  scope.deliver({ kind: "attach_canvas", canvas: offscreen });
  await settle();
  // The canvas's contexts are shared: a second renderer gets the first context.
  expect(offscreen.getContext()).toBe(offscreen.getContext());
  expect(offscreen.contextsCreated).toBe(1);

  const lost = new Event("webglcontextlost", { cancelable: true });
  offscreen.dispatchEvent(lost);
  expect(lost.defaultPrevented).toBe(true);
  canvas.requestFrame();
  scope.runFrames();
  await settle();
  expect(canvas.frames).toBe(0);

  offscreen.dispatchEvent(new Event("webglcontextrestored"));
  await settle();
  expect(canvas.attached).toEqual([offscreen, offscreen]);
  canvas.requestFrame();
  scope.runFrames();
  await settle();
  expect(canvas.frames).toBe(1);
});

/** Sends a `debug_capture` and resolves with the worker's answer. */
function requestCapture(scope: FakeScope): Promise<DebugReply> {
  const channel = new MessageChannel();
  const answer = new Promise<DebugReply>((resolve) => {
    channel.port1.onmessage = (event: MessageEvent<DebugReply>) => {
      channel.port1.close();
      resolve(event.data);
    };
  });
  scope.deliver({
    kind: "debug_capture",
    request: { kind: "screen", size: [2, 1], devicePixelRatio: 1, origin: [0, 0], zoom: 1 },
    port: channel.port2,
  });
  return answer;
}

test("a capture posts its messages and tries again until the session has settled", async () => {
  // SPEC-RND-001 T-13 through the worker: the first attempt's host request is posted
  // and messages delivered between attempts are handled.
  const scope = new FakeScope();
  const calls: unknown[] = [];
  const canvas = canvasCalls();
  let polls = 0;
  const notice = (code: string): FromEngine => ({
    kind: "event",
    event: { type: "Notice", notice: { code, severity: "info" } },
  });
  canvas.captures = [
    { replies: [notice("decode requested")] },
    {
      replies: [notice("settled")],
      readback: {
        poll: () => {
          polls += 1;
          return polls < 2
            ? undefined
            : { width: 2, height: 1, rgba: new Uint8Array([1, 2, 3, 4, 5, 6, 7, 8]) };
        },
        free: () => undefined,
      },
    },
  ];
  serveEngine(scope, () => Promise.resolve(fakeModule(calls, canvas)));
  const answer = requestCapture(scope);
  await settle();
  scope.deliver({ kind: "host_reply" });
  expect(await answer).toEqual({
    ok: true,
    image: { width: 2, height: 1, rgba: new Uint8Array([1, 2, 3, 4, 5, 6, 7, 8]) },
  });
  expect(notices(scope.posted)).toEqual(["decode requested", "settled"]);
  expect(calls).toEqual([{ kind: "host_reply" }]);
});

test("a capture fails in a build without test hooks and on an engine error", async () => {
  const scope = new FakeScope();
  serveEngine(scope, () => Promise.resolve(fakeModule([])));
  expect(await requestCapture(scope)).toEqual({ ok: false, error: "no capture in this build" });

  const failing = new FakeScope();
  const canvas = canvasCalls();
  canvas.captures = [];
  serveEngine(failing, () => Promise.resolve(fakeModule([], canvas)));
  expect(await requestCapture(failing)).toEqual({
    ok: false,
    error: "Error: render.invalid_request: no renderer",
  });
});

/** Sends a `render_selection` (or `kind`) and resolves with the worker's answer. */
function requestPicture(
  scope: FakeScope,
  kind: "render_selection" | "render_thumbnail" = "render_selection",
): Promise<SelectionImageReply> {
  const channel = new MessageChannel();
  const answer = new Promise<SelectionImageReply>((resolve) => {
    channel.port1.onmessage = (event: MessageEvent<SelectionImageReply>) => {
      channel.port1.close();
      resolve(event.data);
    };
  });
  scope.deliver({ kind, maxSide: kind === "render_selection" ? 4096 : 512, port: channel.port2 });
  return answer;
}

test("the selection's picture is polled until read back and answered on the port", async () => {
  const scope = new FakeScope();
  const canvas = canvasCalls();
  let polls = 0;
  let freed = 0;
  const png = new Uint8Array([137, 80, 78, 71]);
  canvas.pictures = [
    {
      replies: [
        { kind: "event", event: { type: "Notice", notice: { code: "n", severity: "info" } } },
      ],
      readback: {
        poll: () => {
          polls += 1;
          return polls < 3 ? undefined : png;
        },
        free: () => {
          freed += 1;
        },
      },
    },
    { replies: [] },
    {
      replies: [],
      readback: {
        poll: () => null,
        free: () => {
          freed += 1;
        },
      },
    },
  ];
  serveEngine(scope, () => Promise.resolve(fakeModule([], canvas)));
  expect(await requestPicture(scope)).toEqual({ png: new Uint8Array([137, 80, 78, 71]) });
  expect(notices(scope.posted)).toEqual(["n"]);
  // Nothing to draw, and a failed readback: no picture.
  expect(await requestPicture(scope)).toEqual({});
  expect(await requestPicture(scope)).toEqual({});
  expect(freed).toBe(2);
  // Without a canvas in the build.
  const bare = new FakeScope();
  serveEngine(bare, () => Promise.resolve(fakeModule([])));
  expect(await requestPicture(bare)).toEqual({});
});

test("a thumbnail is asked of the bridge with its size and answered on the port", async () => {
  // SPEC-EDT-009 FR-14.
  const scope = new FakeScope();
  const canvas = canvasCalls();
  const png = new Uint8Array([137, 80]);
  canvas.pictures = [{ replies: [], readback: { poll: () => png, free: () => undefined } }];
  serveEngine(scope, () => Promise.resolve(fakeModule([], canvas)));
  expect(await requestPicture(scope, "render_thumbnail")).toEqual({
    png: new Uint8Array([137, 80]),
  });
  expect(canvas.thumbnails).toEqual([512]);
  const bare = new FakeScope();
  serveEngine(bare, () => Promise.resolve(fakeModule([])));
  expect(await requestPicture(bare, "render_thumbnail")).toEqual({});
});

test("an export is stepped once per task until idle, between messages, moving its buffers", async () => {
  // SPEC-EXP-001 section 5 and TR-4: each step is a macrotask of its own, after the
  // messages that arrived; a host reply wakes a task that waits; the encoder's pixels and
  // the file move by transfer.
  const scope = new (class extends FakeScope {
    readonly transfers: Transferable[][] = [];
    override postMessage(message: FromEngine, transfer: Transferable[] = []): void {
      super.postMessage(message);
      this.transfers.push(transfer);
    }
  })();
  const log: string[] = [];
  const pixels = new Uint8Array(4);
  const bytes = new Uint8Array(2);
  const steps: ExportStepLike[] = [
    { step: "more", replies: [] },
    {
      step: "waiting",
      replies: [
        {
          kind: "host_request",
          id: 1,
          request: {
            type: "Job",
            job: {
              type: "EncodeImage",
              width: 1,
              height: 1,
              pixels,
              format: "chromavel.export.png",
              options: {},
            },
          },
        },
      ],
    },
    { step: "idle", replies: [] },
    {
      step: "idle",
      replies: [
        {
          kind: "result",
          id: 5,
          ok: true,
          value: {
            type: "CommandOutcome",
            created: [],
            exported: {
              bytes,
              mediaType: "image/png",
              extension: "png",
              size: [1, 1],
              warnings: [],
            },
          },
        },
      ],
    },
  ];
  serveEngine(scope, () =>
    Promise.resolve({
      setPanicReporter: () => undefined,
      createBridge: () => ({
        handle(message) {
          log.push(`handle ${(message as { kind: string }).kind}`);
          return [];
        },
        attachCanvas: () => Promise.resolve([]),
        renderFrame: () => Promise.resolve([]),
        setFrameRequester: () => undefined,
        stepExport() {
          log.push("step");
          return steps.shift() ?? { step: "idle", replies: [] };
        },
      }),
    }),
  );
  const run = async () => {
    for (let index = 0; index < 10; index++) await settle();
  };
  scope.deliver({ kind: "command", id: 5, command: { type: "Export", request: {} } });
  await settle();
  scope.deliver({ kind: "input", event: {} });
  await run();
  // The input arrived before the first step ran, and was handled before it.
  expect(log).toEqual(["handle command", "handle input", "step", "step", "step"]);
  const encode = scope.posted.findIndex((message) => message.kind === "host_request");
  expect(scope.transfers[encode]).toEqual([pixels.buffer]);
  // Idle: no more steps until a host reply arrives.
  scope.deliver({
    kind: "host_reply",
    id: 1,
    reply: { type: "Encoded", bytes: new Uint8Array(1) },
  });
  await run();
  expect(log.slice(5)).toEqual(["handle host_reply", "step"]);
  const answer = scope.posted.findIndex((message) => message.kind === "result");
  expect(scope.transfers[answer]).toEqual([bytes.buffer]);
});
