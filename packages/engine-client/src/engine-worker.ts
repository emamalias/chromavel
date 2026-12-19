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
//
// A lost WebGL2 context is not reported by `wgpu` (TD-42), so the worker watches the
// canvas: it draws no frames while the context is lost and attaches the canvas again,
// which creates a new renderer, once the browser restores it. Firefox throws
// `InvalidStateError` when `getContext` is called a second time on an `OffscreenCanvas`
// transferred to a worker, where other browsers return the existing context, so the
// canvas's `getContext` returns the context it created first (`shareContexts`).
//
// The selection's picture for the clipboard (SPEC-EDT-008 FR-24) arrives as a
// `render_selection` message with a `MessagePort`, and a stored project's thumbnail
// (SPEC-EDT-009 FR-14) as `render_thumbnail`; the worker reads either back, one poll per
// task, and answers on the port with the PNG's bytes, or without them.
//
// An export (SPEC-EXP-001 section 5, TR-4) is a task the session advances by steps: after
// an `Export` command, and after each host reply while the task waits, the worker calls
// `stepExport` once per macrotask, in the message queue, until the task is idle, so that
// input, commands and frames are served between steps, also while the page is hidden. The
// output's pixels for the encoder and the file's bytes move by transfer.
//
// In the test-hooks build the worker also serves `debug_capture` (the canvas's frame read
// back for the browser goldens, SPEC-RND-001 T-13) and `debug_lose_context`; each answers
// on the `MessagePort` the message carries.

import type { CapturedImage, CaptureRequest, DebugReply } from "./client";
import type { EngineError, FromEngine } from "./generated/protocol";

/** A frame being read back (test-hooks builds). */
export interface CaptureReadbackLike {
  poll(): CapturedImage | undefined;
  free(): void;
}

/** A capture's messages to post, and its readback once the session has settled. */
export interface DebugCaptureLike {
  replies: FromEngine[];
  readback?: CaptureReadbackLike;
}

/** The selection's picture being read back. */
export interface SelectionReadbackLike {
  /** The PNG once read back; `null` if that failed; `undefined` before. */
  poll(): Uint8Array | null | undefined;
  free(): void;
}

/** `renderSelection`'s messages to post, and its readback when there is a picture. */
export interface SelectionPictureLike {
  replies: FromEngine[];
  readback?: SelectionReadbackLike;
}

/** The worker's answer to `render_selection`, on the message's port. */
export interface SelectionImageReply {
  png?: Uint8Array;
}

/** The part of a `chromavel-wasm` `EngineBridge` the worker uses. */
export interface EngineBridgeLike {
  handle(message: unknown): FromEngine[];
  attachCanvas(canvas: OffscreenCanvas): Promise<FromEngine[]>;
  renderFrame(): Promise<FromEngine[]>;
  setFrameRequester(callback: () => void): void;
  /** Absent where there is no canvas (outside the browser). */
  renderSelection?(maxSide: number): SelectionPictureLike;
  /** Absent where there is no canvas (outside the browser). */
  renderThumbnail?(maxSide: number): SelectionPictureLike;
  /** Test-hooks builds only. */
  debugCaptureScreen?(
    width: number,
    height: number,
    devicePixelRatio: number,
    originX: number,
    originY: number,
    zoom: number,
  ): DebugCaptureLike;
  /** Test-hooks builds only. */
  debugCaptureExport?(scale: number): DebugCaptureLike;
  /** One step of the export task; absent in builds before SPEC-EXP-001. */
  stepExport?(): ExportStepLike;
}

/** `stepExport`'s answer: what the step did, and the messages to post. */
export interface ExportStepLike {
  step: "idle" | "waiting" | "more";
  replies: FromEngine[];
}

/** Attempts of a capture before it reports that the session did not settle. */
export const CAPTURE_ATTEMPTS = 400;
/** Milliseconds between the attempts of a capture. */
export const CAPTURE_INTERVAL_MS = 25;
/** Polls of a readback, one per task, before it reports a timeout. */
const READBACK_POLLS = 2_000;
/** Milliseconds before a context lost by `debug_lose_context` is restored. */
const RESTORE_DELAY_MS = 50;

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
  /** The editor's canvas, once attached. */
  let canvas: OffscreenCanvas | undefined;
  let contexts = new Map<string, unknown>();
  let contextLost = false;
  /** Whether a step of the export task is scheduled. */
  let stepping = false;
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
          // Nothing can be drawn while the context is lost; restoring it draws again.
          if (!contextLost) enqueue(() => engine.renderFrame());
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
    for (const reply of replies) scope.postMessage(reply, transferOf(reply));
  }

  /** Steps the export task once per macrotask, after the messages queued, until it is idle. */
  function stepExport(): void {
    if (stepping) return;
    stepping = true;
    const tick = (): void => {
      queue = queue.then(async () => {
        const engine = await bridge;
        if (poisoned || engine?.stepExport === undefined) {
          stepping = false;
          return;
        }
        let result: ExportStepLike;
        try {
          result = engine.stepExport();
        } catch (reason) {
          stepping = false;
          fatal({
            code: "engine.panic",
            severity: "fatal",
            debug: panicMessage ?? describe(reason),
          });
          return;
        }
        await run(() => result.replies);
        if (result.step === "idle") {
          stepping = false;
          return;
        }
        setTimeout(tick, 0);
      });
    };
    setTimeout(tick, 0);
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
    const attached = attachedCanvas(message);
    if (attached === undefined) {
      await run(() => engine.handle(message));
      if (startsExportStep(message)) stepExport();
      return;
    }
    canvas = attached;
    contexts = shareContexts(attached);
    watchContext(attached, engine);
    await run(() => engine.attachCanvas(attached));
  }

  /** Watches `target` for a lost WebGL2 context and attaches it again once restored. */
  function watchContext(target: OffscreenCanvas, engine: EngineBridgeLike): void {
    target.addEventListener("webglcontextlost", (event) => {
      // Without this the browser never restores the context.
      event.preventDefault();
      contextLost = true;
    });
    target.addEventListener("webglcontextrestored", () => {
      contextLost = false;
      enqueue(() => engine.attachCanvas(target));
    });
  }

  /** `debug_capture`: tries until the session has settled, letting other messages in between. */
  function capture(request: CaptureRequest, port: MessagePort, attempt: number): void {
    queue = queue.then(async () => {
      const engine = await bridge;
      if (poisoned || engine === null) {
        reply(port, { ok: false, error: "bridge.session_poisoned" });
        return;
      }
      let result: DebugCaptureLike | undefined;
      try {
        result =
          request.kind === "screen"
            ? engine.debugCaptureScreen?.(
                request.size[0],
                request.size[1],
                request.devicePixelRatio,
                request.origin[0],
                request.origin[1],
                request.zoom,
              )
            : engine.debugCaptureExport?.(request.scale);
      } catch (reason) {
        reply(port, { ok: false, error: describe(reason) });
        return;
      }
      if (result === undefined) {
        reply(port, { ok: false, error: "no capture in this build" });
        return;
      }
      const { replies, readback } = result;
      await run(() => replies);
      if (readback !== undefined) {
        void readBack(readback, port);
      } else if (attempt + 1 >= CAPTURE_ATTEMPTS) {
        reply(port, { ok: false, error: "the session did not settle" });
      } else {
        setTimeout(() => {
          capture(request, port, attempt + 1);
        }, CAPTURE_INTERVAL_MS);
      }
    });
  }

  /** `render_selection` or `render_thumbnail`: a picture, after the messages queued before it. */
  function renderPicture({ kind, maxSide, port }: PictureMessage): void {
    queue = queue.then(async () => {
      const engine = await bridge;
      if (poisoned || engine === null || contextLost) {
        answerPicture(port, undefined);
        return;
      }
      let picture: SelectionPictureLike | undefined;
      try {
        picture =
          kind === "render_selection"
            ? engine.renderSelection?.(maxSide)
            : engine.renderThumbnail?.(maxSide);
      } catch (reason) {
        fatal({ code: "engine.panic", severity: "fatal", debug: panicMessage ?? describe(reason) });
        answerPicture(port, undefined);
        return;
      }
      if (picture === undefined) {
        answerPicture(port, undefined);
        return;
      }
      const { replies, readback } = picture;
      await run(() => replies);
      if (readback === undefined) answerPicture(port, undefined);
      else void readPicture(readback, port);
    });
  }

  /** `debug_lose_context`: loses the canvas's WebGL2 context and restores it soon after. */
  function loseContext(port: MessagePort): void {
    const context = contexts.get("webgl2") as WebGL2RenderingContext | undefined;
    const extension = context?.getExtension("WEBGL_lose_context") ?? null;
    if (canvas === undefined || extension === null) {
      reply(port, { ok: false, error: "no WebGL2 context" });
      return;
    }
    extension.loseContext();
    setTimeout(() => {
      extension.restoreContext();
      reply(port, { ok: true });
    }, RESTORE_DELAY_MS);
  }

  scope.addEventListener("message", (event) => {
    const message: unknown = event.data;
    const picture = pictureMessage(message);
    if (picture !== undefined) {
      renderPicture(picture);
      return;
    }
    const debug = debugMessage(message);
    if (debug?.kind === "debug_capture") {
      capture(debug.request, debug.port, 0);
      return;
    }
    if (debug?.kind === "debug_lose_context") {
      loseContext(debug.port);
      return;
    }
    queue = queue.then(async () => {
      await handle(await bridge, message);
    });
  });
}

/**
 * The buffers of `reply` that move rather than being copied: an import's bytes
 * (SPEC-AST-001), an export's pixels for its encoder and the exported file (SPEC-EXP-001
 * FR-25).
 */
function transferOf(reply: FromEngine): Transferable[] {
  if (reply.kind === "host_request" && reply.request.type === "Job") {
    const { job } = reply.request;
    if (job.type === "ImportAsset") return [job.bytes.buffer];
    if (job.type === "EncodeImage") return [job.pixels.buffer];
  }
  if (reply.kind === "result" && reply.ok && reply.value.type === "CommandOutcome") {
    const exported = reply.value.exported;
    if (exported !== undefined) return [exported.bytes.buffer];
  }
  return [];
}

/** Whether `message` can start or wake the export task: `Export`, or a host reply. */
function startsExportStep(message: unknown): boolean {
  if (typeof message !== "object" || message === null || !("kind" in message)) return false;
  if (message.kind === "host_reply") return true;
  return (
    message.kind === "command" &&
    "command" in message &&
    typeof message.command === "object" &&
    message.command !== null &&
    "type" in message.command &&
    message.command.type === "Export"
  );
}

/** Polls `readback` once per task and answers on `port`. */
async function readBack(readback: CaptureReadbackLike, port: MessagePort): Promise<void> {
  try {
    for (let poll = 0; poll < READBACK_POLLS; poll++) {
      const image = readback.poll();
      if (image !== undefined) {
        const rgba = new Uint8Array(image.rgba);
        reply(port, { ok: true, image: { width: image.width, height: image.height, rgba } }, [
          rgba.buffer,
        ]);
        return;
      }
      await new Promise((resolve) => setTimeout(resolve, 0));
    }
    reply(port, { ok: false, error: "the readback timed out" });
  } catch (reason) {
    reply(port, { ok: false, error: describe(reason) });
  } finally {
    readback.free();
  }
}

/** Polls the selection's picture once per task and answers on `port`. */
async function readPicture(readback: SelectionReadbackLike, port: MessagePort): Promise<void> {
  try {
    for (let poll = 0; poll < READBACK_POLLS; poll++) {
      const png = readback.poll();
      if (png !== undefined) {
        answerPicture(port, png ?? undefined);
        return;
      }
      await new Promise((resolve) => setTimeout(resolve, 0));
    }
    answerPicture(port, undefined);
  } catch {
    answerPicture(port, undefined);
  } finally {
    readback.free();
  }
}

/** Answers a picture message, moving the PNG's bytes. */
function answerPicture(port: MessagePort, png: Uint8Array | undefined): void {
  const message: SelectionImageReply = png === undefined ? {} : { png };
  port.postMessage(message, png === undefined ? [] : [png.buffer]);
  port.close();
}

interface PictureMessage {
  kind: "render_selection" | "render_thumbnail";
  maxSide: number;
  port: MessagePort;
}

/** A `render_selection` or `render_thumbnail` message with its port; `undefined` otherwise. */
function pictureMessage(message: unknown): PictureMessage | undefined {
  if (typeof message !== "object" || message === null || !("kind" in message)) return undefined;
  const { kind } = message;
  if (kind !== "render_selection" && kind !== "render_thumbnail") return undefined;
  if (!("port" in message) || !("maxSide" in message)) return undefined;
  const { port, maxSide } = message;
  if (!(port instanceof MessagePort) || typeof maxSide !== "number") return undefined;
  return { kind, maxSide, port };
}

function reply(port: MessagePort, message: DebugReply, transfer: Transferable[] = []): void {
  port.postMessage(message, transfer);
  port.close();
}

/** A `debug_capture` or `debug_lose_context` message with its port; `undefined` otherwise. */
function debugMessage(
  message: unknown,
):
  | { kind: "debug_capture"; request: CaptureRequest; port: MessagePort }
  | { kind: "debug_lose_context"; port: MessagePort }
  | undefined {
  if (typeof message !== "object" || message === null || !("kind" in message)) return undefined;
  if (!("port" in message) || !(message.port instanceof MessagePort)) return undefined;
  const { port } = message;
  if (message.kind === "debug_lose_context") return { kind: "debug_lose_context", port };
  if (message.kind === "debug_capture" && "request" in message) {
    return { kind: "debug_capture", request: message.request as CaptureRequest, port };
  }
  return undefined;
}

/**
 * Makes `canvas.getContext` return the context it created first for each type, as
 * Firefox throws on a second call for an `OffscreenCanvas` in a worker; the map holds
 * the contexts created.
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
