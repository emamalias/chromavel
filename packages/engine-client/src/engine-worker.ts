// Worker side of the bridge (SPEC-ENG-003 section 5): loads the WebAssembly module,
// passes every message to the engine in arrival order, and posts the replies.
// A module that fails to load becomes `fatal` `bridge.load_failed`; a trap during a
// call (a panic, since the release profile aborts) becomes `fatal` `engine.panic` with
// the recorded panic message. After either, the module is never called again and
// requests are answered here with `bridge.session_poisoned`.
//
// The editor canvas (SPEC-EDT-001 section 5) arrives as an `attach_canvas` message, which
// the adapter takes itself. Each frame the session asks for becomes one animation frame,
// however often it asks before then; the frame is drawn in the message queue, like the
// canvas attach, as both wait for the GPU.

import type { EngineError, FromEngine } from "./generated/protocol";

/** The part of a `chromavel-wasm` `EngineBridge` the worker uses. */
export interface EngineBridgeLike {
  handle(message: unknown): FromEngine[];
  attachCanvas(canvas: OffscreenCanvas): Promise<FromEngine[]>;
  renderFrame(): Promise<FromEngine[]>;
  setFrameRequester(callback: () => void): void;
}

/** The part of the `chromavel-wasm` bindings the worker uses. */
export interface EngineModule {
  createBridge(): EngineBridgeLike;
  setPanicReporter(reporter: (message: string) => void): void;
}

/** The part of the worker's global scope the worker uses. */
export interface WorkerScope {
  postMessage(message: FromEngine, transfer?: Transferable[]): void;
  addEventListener(type: "message", listener: (event: MessageEvent) => void): void;
  /** Calls `callback` before the next display frame. */
  requestAnimationFrame(callback: () => void): void;
}

/** Serves the engine in `scope`. Loading starts at once; messages wait for it. */
export function serveEngine(scope: WorkerScope, load: () => Promise<EngineModule>): void {
  let panicMessage: string | undefined;
  let poisoned = false;
  let queue = Promise.resolve();
  let frameRequested = false;
  // A module that does not load and a bridge that cannot be created (for example
  // without a random source for IDs) both fail the load.
  const bridge = load()
    .then((module) => {
      module.setPanicReporter((message) => {
        panicMessage = message;
      });
      const engine = module.createBridge();
      engine.setFrameRequester(() => {
        if (frameRequested) return;
        frameRequested = true;
        scope.requestAnimationFrame(() => {
          frameRequested = false;
          enqueue(() => engine.renderFrame());
        });
      });
      return engine;
    })
    .catch((reason: unknown) => {
      fatal({ code: "bridge.load_failed", severity: "fatal", debug: describe(reason) });
      return null;
    });

  function fatal(error: EngineError): void {
    poisoned = true;
    scope.postMessage({ kind: "fatal", error });
  }

  /** Runs `call` on the engine after everything queued before it; posts its replies. */
  function enqueue(call: (engine: EngineBridgeLike) => FromEngine[] | Promise<FromEngine[]>): void {
    queue = queue.then(async () => {
      const engine = await bridge;
      if (poisoned || engine === null) return;
      await run(() => call(engine));
    });
  }

  /** Posts the replies of `call`; a trap becomes `engine.panic`. */
  async function run(call: () => FromEngine[] | Promise<FromEngine[]>): Promise<void> {
    let replies: FromEngine[];
    try {
      replies = await call();
    } catch (reason) {
      fatal({ code: "engine.panic", severity: "fatal", debug: panicMessage ?? describe(reason) });
      return;
    }
    for (const reply of replies) {
      // Imported bytes move to the main thread rather than being copied (SPEC-AST-001).
      const transfer =
        reply.kind === "host_request" &&
        reply.request.type === "Job" &&
        reply.request.job.type === "ImportAsset"
          ? [reply.request.job.bytes.buffer]
          : [];
      scope.postMessage(reply, transfer);
    }
  }

  async function handle(engine: Awaited<typeof bridge>, message: unknown): Promise<void> {
    if (poisoned || engine === null) {
      const id = requestId(message);
      if (id !== undefined) {
        scope.postMessage({
          kind: "result",
          id,
          ok: false,
          error: { code: "bridge.session_poisoned", severity: "error" },
        });
      }
      return;
    }
    const canvas = attachedCanvas(message);
    await run(() => (canvas === undefined ? engine.handle(message) : engine.attachCanvas(canvas)));
  }

  scope.addEventListener("message", (event) => {
    const message: unknown = event.data;
    queue = queue.then(async () => {
      await handle(await bridge, message);
    });
  });
}

/**
 * The canvas of an `attach_canvas` message; `undefined` for other messages, and for one
 * without an `OffscreenCanvas`, which the bridge then answers as malformed.
 */
function attachedCanvas(message: unknown): OffscreenCanvas | undefined {
  if (typeof message !== "object" || message === null || !("kind" in message)) return undefined;
  if (message.kind !== "attach_canvas" || !("canvas" in message)) return undefined;
  const { canvas } = message;
  return typeof OffscreenCanvas !== "undefined" && canvas instanceof OffscreenCanvas
    ? canvas
    : undefined;
}

/** The `id` of a request, if it has a readable one. */
function requestId(message: unknown): number | undefined {
  if (typeof message !== "object" || message === null || !("id" in message)) return undefined;
  return typeof message.id === "number" ? message.id : undefined;
}

function describe(reason: unknown): string {
  return reason instanceof Error ? `${reason.name}: ${reason.message}` : String(reason);
}
