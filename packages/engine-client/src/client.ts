// EngineClient (SPEC-ENG-003 section 7, "Client API"): starts the engine, performs the
// handshake, sends commands and queries and correlates their results, queues requests
// made before `ready`, and reports load failures, timeouts and fatal errors.
// `sendInput` forwards the canvas host's normalized input (SPEC-EDT-001); it has no reply.
// `attachCanvas` moves the editor's canvas to the engine, which draws on it.
// `renderSelection` asks the worker for the selection's picture (SPEC-EDT-008 FR-24).
// `export` runs the export task of SPEC-EXP-001 (FR-9, FR-23, section 7): it submits
// `Export`, routes the task's `EncodeImage` job to an encode worker started for that export
// and ended with it, and reports `Progress`; `cancel` sends `CancelTask` and ends the worker.
// `debugCapture` and `debugLoseContext` exist for browser tests against the test-hooks
// build (SPEC-RND-001 T-13); other builds answer them with an error.

import {
  type Capabilities,
  type Command,
  type CommandOutcome,
  type EngineError,
  type EngineEvent,
  type EngineInfo,
  type Exported,
  type ExporterInfo,
  type ExportRequest,
  type FromEngine,
  type HostReply,
  type HostRequest,
  type InputEvent,
  PROTOCOL_VERSION,
  type Query,
  type QueryResult,
  type ResultValue,
  type SessionConfig,
  type TaskStage,
  type ToEngine,
} from "./generated/protocol";
import { createViewModelStores, type ViewModelStores, ViewModelSync } from "./view-models";

/**
 * A message to the engine's worker: a protocol message, or the canvas the engine
 * draws on (SPEC-EDT-001 section 5), which the worker's adapter takes itself because
 * an `OffscreenCanvas` is not data the bridge decodes.
 */
export type ToWorker =
  | ToEngine
  | { kind: "attach_canvas"; canvas: OffscreenCanvas }
  | { kind: "render_selection"; maxSide: number; port: MessagePort }
  | { kind: "render_thumbnail"; maxSide: number; port: MessagePort }
  | { kind: "debug_capture"; request: CaptureRequest; port: MessagePort }
  | { kind: "debug_lose_context"; port: MessagePort };

/**
 * What `debugCapture` reads back: the canvas at a size and exact view
 * (`screen = (page − origin) × zoom`), or the first artboard exported at `scale` on a
 * transparent background.
 */
export type CaptureRequest =
  | {
      kind: "screen";
      /** CSS pixels. */
      size: [number, number];
      devicePixelRatio: number;
      origin: [number, number];
      zoom: number;
    }
  | { kind: "export"; scale: number };

/** A read-back image: premultiplied RGBA8, rows top to bottom. */
export interface CapturedImage {
  width: number;
  height: number;
  rgba: Uint8Array;
}

/** The worker's answer to a debug message, on the message's port. */
export type DebugReply = { ok: true; image?: CapturedImage } | { ok: false; error: string };

/**
 * A channel to one engine: a worker in the browser, a fake in unit tests (TR-5).
 * `listen` is called once, before the first `send`.
 */
export interface EngineTransport {
  /** `transfer` lists objects of `message` that are moved rather than copied. */
  send(message: ToWorker, transfer?: Transferable[]): void;
  /** `onError` reports a transport failure, such as a worker script that did not load. */
  listen(onMessage: (message: FromEngine) => void, onError: (detail: string) => void): void;
  terminate(): void;
}

/** Lifecycle of a client (SPEC-ENG-003 section 7). */
export type EngineStatus = "starting" | "ready" | "failed" | "disposed";

/** Rejection reason of every request and of `ready`; carries the engine's error. */
export class EngineRequestError extends Error {
  readonly error: EngineError;

  constructor(error: EngineError) {
    super(error.debug === undefined ? error.code : `${error.code}: ${error.debug}`);
    this.name = "EngineRequestError";
    this.error = error;
  }
}

export interface EngineClientOptions {
  config: SessionConfig;
  /** After this long without a result, a `bridge.timeout` notice is emitted; the request stays pending. */
  requestTimeoutMs?: number;
  /** Without `ready` this long after `init`, the client fails with `bridge.load_failed`. */
  readyTimeoutMs?: number;
  /**
   * Performs the engine's host requests (ADR-023), in the browser the job worker's
   * `JobHost.run`. Without it, every request is answered `asset.storage_failed`.
   */
  host?: (request: HostRequest) => Promise<HostReply>;
  /**
   * Starts the encode worker of one export (SPEC-EXP-001 FR-23), in the browser a second
   * job worker. Without it, `EncodeImage` is answered `export.encode_failed`.
   */
  encoder?: () => Encoder;
}

/** A worker that performs one export's `EncodeImage` job; ended when the export ends. */
export interface Encoder {
  /** Never rejects: failures are `Failed` replies. The pixels are transferred. */
  run(request: HostRequest): Promise<HostReply>;
  terminate(): void;
}

/** What `export`'s progress callback receives (SPEC-EXP-001 FR-9). */
export interface ExportProgress {
  fraction: number;
  stage: TaskStage;
}

/** A running export (SPEC-EXP-001 section 7). */
export interface ExportHandle {
  /** The request ID of the `Export` command: the task of `Progress` and `CancelTask`. */
  readonly task: number;
  /** The file, or an `EngineRequestError` (`export.cancelled` after `cancel`). */
  readonly result: Promise<Exported>;
  /** Ends the export at any stage; does nothing once it has ended. */
  cancel(): void;
}

/** The export whose `EncodeImage` the client routes to its encode worker. */
interface RunningExport {
  task: number;
  encoder: Encoder | null;
  ended: boolean;
}

/** SPEC-ENG-003, "Errors". */
export const REQUEST_TIMEOUT_MS = 30_000;
/** SPEC-ENG-003, "Edge cases". */
export const READY_TIMEOUT_MS = 10_000;

interface Pending {
  resolve(value: ResultValue): void;
  reject(reason: EngineRequestError): void;
  timer: ReturnType<typeof setTimeout>;
}

type EventHandlers = {
  [T in EngineEvent["type"]]: Set<(event: Extract<EngineEvent, { type: T }>) => void>;
};

export class EngineClient {
  /** Resolves when the engine is ready; rejects with the failure if it never becomes ready. */
  readonly ready: Promise<void>;

  readonly #transport: EngineTransport;
  readonly #requestTimeoutMs: number;
  readonly #host: (request: HostRequest) => Promise<HostReply>;
  readonly #encoder: (() => Encoder) | null;
  #export: RunningExport | null = null;
  /** Test hooks: `Encoded` replies wait here while held (SPEC-EXP-001 T-10). */
  #encodeHold: (() => void)[] | null = null;
  readonly #sync: ViewModelSync;
  #status: EngineStatus = "starting";
  #info: EngineInfo | null = null;
  #capabilities: Capabilities | null = null;
  #failure: EngineError | null = null;
  #nextId = 1;
  #queue: [ToWorker, Transferable[]][] = [];
  readonly #pending = new Map<number, Pending>();
  readonly #statusListeners = new Set<() => void>();
  readonly #eventHandlers: EventHandlers = {
    Notice: new Set(),
    ViewModel: new Set(),
    FrameStats: new Set(),
    DocumentDirty: new Set(),
    Progress: new Set(),
  };
  #readyTimer: ReturnType<typeof setTimeout> | undefined;
  #resolveReady: () => void = () => undefined;
  #rejectReady: (reason: EngineRequestError) => void = () => undefined;

  /** Starts the engine and returns at once with status `starting`; requests are queued until `ready`. */
  static start(transport: EngineTransport, options: EngineClientOptions): EngineClient {
    return new EngineClient(transport, options);
  }

  /** Starts the engine and resolves once it is ready; rejects with an `EngineRequestError` otherwise. */
  static async create(
    transport: EngineTransport,
    options: EngineClientOptions,
  ): Promise<EngineClient> {
    const client = EngineClient.start(transport, options);
    await client.ready;
    return client;
  }

  /** The view-model stores; only the client writes them (SPEC-ENG-003 section 7). */
  readonly viewModels: ViewModelStores = createViewModelStores();

  private constructor(transport: EngineTransport, options: EngineClientOptions) {
    this.#transport = transport;
    this.#sync = new ViewModelSync(this.viewModels, (model) => {
      this.query({ type: "GetViewModel", model }).then(
        (result) => {
          if (result.type === "ViewModel") this.#sync.applySnapshot(result.patch);
          else this.#sync.snapshotFailed(model);
        },
        () => {
          this.#sync.snapshotFailed(model);
        },
      );
    });
    this.#requestTimeoutMs = options.requestTimeoutMs ?? REQUEST_TIMEOUT_MS;
    this.#host = options.host ?? noHost;
    this.#encoder = options.encoder ?? null;
    this.ready = new Promise<void>((resolve, reject) => {
      this.#resolveReady = resolve;
      this.#rejectReady = reject;
    });
    // A failure is also reported through `status`, so callers need not await `ready`.
    this.ready.catch(() => undefined);
    transport.listen(
      (message) => {
        this.#receive(message);
      },
      (detail) => {
        this.#fail(loadFailed(detail));
      },
    );
    if (this.#status !== "starting") return;
    transport.send({ kind: "init", protocol: PROTOCOL_VERSION, config: options.config });
    this.#readyTimer = setTimeout(() => {
      this.#fail(loadFailed("no ready message"));
    }, options.readyTimeoutMs ?? READY_TIMEOUT_MS);
  }

  get status(): EngineStatus {
    return this.#status;
  }

  /** Engine information from `ready`; `null` until then. */
  get info(): EngineInfo | null {
    return this.#info;
  }

  /** Capabilities from `ready`; `null` until then. */
  get capabilities(): Capabilities | null {
    return this.#capabilities;
  }

  /** The error that failed the client; `null` unless the status is `failed`. */
  get failure(): EngineError | null {
    return this.#failure;
  }

  /** Calls `listener` after every status change; returns a function that unsubscribes. */
  onStatusChange(listener: () => void): () => void {
    this.#statusListeners.add(listener);
    return () => {
      this.#statusListeners.delete(listener);
    };
  }

  /** Subscribes to one event type; returns a function that unsubscribes. */
  on<T extends EngineEvent["type"]>(
    type: T,
    handler: (event: Extract<EngineEvent, { type: T }>) => void,
  ): () => void {
    const handlers: EventHandlers[T] = this.#eventHandlers[type];
    handlers.add(handler);
    return () => {
      handlers.delete(handler);
    };
  }

  /** Sends a command; resolves with its outcome or rejects with an `EngineRequestError`. */
  async dispatch(command: Command): Promise<CommandOutcome> {
    const value = await this.#request((id) => ({ kind: "command", id, command }));
    if (value.type !== "CommandOutcome") throw new EngineRequestError(unexpected(value));
    return value;
  }

  /** Sends a query; resolves with its result or rejects with an `EngineRequestError`. */
  async query(query: Query): Promise<QueryResult> {
    const value = await this.#request((id) => ({ kind: "query", id, query }));
    if (value.type === "CommandOutcome") throw new EngineRequestError(unexpected(value));
    return value;
  }

  /** `ListExporters` (SPEC-EXP-001 FR-17): the registered exporters, in order. */
  async listExporters(): Promise<ExporterInfo[]> {
    const result = await this.query({ type: "ListExporters" });
    if (result.type !== "Exporters") throw new EngineRequestError(unexpected(result));
    return result.exporters;
  }

  /** `EstimateExport` (FR-18): the output's size, the file's rough size and validity. */
  async estimateExport(
    request: ExportRequest,
  ): Promise<Extract<QueryResult, { type: "ExportEstimate" }>> {
    const result = await this.query({ type: "EstimateExport", request });
    if (result.type !== "ExportEstimate") throw new EngineRequestError(unexpected(result));
    return result;
  }

  /**
   * Exports (SPEC-EXP-001 FR-9 – FR-25): submits `Export` and reports its `Progress` to
   * `onProgress`. The encode worker starts when the task asks for its encoding and ends
   * with the export; `cancel` sends `CancelTask` and ends it, and `result` then rejects
   * with `export.cancelled`. The engine runs one export at a time (`export.busy`).
   */
  export(request: ExportRequest, onProgress?: (progress: ExportProgress) => void): ExportHandle {
    const task = this.#nextId;
    const running: RunningExport = { task, encoder: null, ended: false };
    const unsubscribe = this.on("Progress", (event) => {
      if (event.task === task && !running.ended) {
        onProgress?.({ fraction: event.fraction, stage: event.stage });
      }
    });
    const end = () => {
      running.ended = true;
      unsubscribe();
      running.encoder?.terminate();
      running.encoder = null;
      if (this.#export === running) this.#export = null;
    };
    // A second export is refused by the engine; the first keeps its encoder.
    this.#export ??= running;
    const result = this.#request((id) => ({
      kind: "command",
      id,
      command: { type: "Export", request },
    })).then(
      (value) => {
        end();
        if (value.type !== "CommandOutcome" || value.exported === undefined) {
          throw new EngineRequestError(unexpected(value));
        }
        return value.exported;
      },
      (reason: unknown) => {
        end();
        throw reason;
      },
    );
    return {
      task,
      result,
      cancel: () => {
        if (running.ended) return;
        this.dispatch({ type: "CancelTask", task }).catch(() => undefined);
        running.encoder?.terminate();
        running.encoder = null;
      },
    };
  }

  /** Test hook: while `hold` is on, encoded files wait before they reach the engine. */
  debugHoldEncode(hold: boolean): void {
    if (hold) {
      this.#encodeHold ??= [];
      return;
    }
    const waiting = this.#encodeHold ?? [];
    this.#encodeHold = null;
    for (const release of waiting) release();
  }

  /**
   * Sends a normalized input event (SPEC-EDT-001), with the time it happened as
   * `performance.timeOrigin + event.timeStamp` for latency statistics; dropped once the
   * client failed or was disposed.
   */
  sendInput(event: InputEvent, time?: number): void {
    if (this.#status === "failed" || this.#status === "disposed") return;
    this.#send(time === undefined ? { kind: "input", event } : { kind: "input", event, time });
  }

  /**
   * Moves `canvas` to the engine, which creates its renderer on it and draws the
   * document there (SPEC-EDT-001 section 5). Call it once per engine, with a canvas
   * from `transferControlToOffscreen`. A renderer that cannot be created is reported
   * as a `gpu.unavailable` notice. Dropped once the client failed or was disposed.
   */
  attachCanvas(canvas: OffscreenCanvas): void {
    if (this.#status === "failed" || this.#status === "disposed") return;
    this.#send({ kind: "attach_canvas", canvas }, [canvas]);
  }

  /**
   * The selection's picture (SPEC-EDT-008 FR-24): the selected nodes on a transparent
   * background at one pixel per page unit, scaled down so that neither side exceeds
   * `maxSide`, as an 8-bit RGBA PNG. `null` without a canvas, with nothing to draw, and
   * when the readback fails; never rejects.
   */
  renderSelection(maxSide: number): Promise<Uint8Array | null> {
    return this.#picture("render_selection", maxSide);
  }

  /**
   * The thumbnail of a stored project (SPEC-EDT-009 FR-14): the first artboard of the
   * first page with its background, scaled down so that neither side exceeds `maxSide`,
   * never enlarged, as an 8-bit RGBA PNG. `null` without a canvas or an artboard, and
   * when the readback fails; never rejects.
   */
  renderThumbnail(maxSide: number): Promise<Uint8Array | null> {
    return this.#picture("render_thumbnail", maxSide);
  }

  #picture(
    kind: "render_selection" | "render_thumbnail",
    maxSide: number,
  ): Promise<Uint8Array | null> {
    if (this.#status === "failed" || this.#status === "disposed") return Promise.resolve(null);
    const channel = new MessageChannel();
    return new Promise((resolve) => {
      channel.port1.onmessage = (event: MessageEvent<{ png?: Uint8Array }>) => {
        channel.port1.close();
        resolve(event.data.png ?? null);
      };
      this.#send({ kind, maxSide, port: channel.port2 }, [channel.port2]);
    });
  }

  /**
   * Test hook: sets the canvas's size and view, or exports the first artboard, once
   * the session has settled (fonts loaded, images decoded, content refined), and reads
   * the frame back. Rejects in builds without test hooks.
   */
  debugCapture(request: CaptureRequest): Promise<CapturedImage> {
    return this.#debug((port) => ({ kind: "debug_capture", request, port })).then((image) => {
      if (image === undefined) throw new Error("no image");
      return image;
    });
  }

  /** Test hook: loses the canvas's WebGL2 context and restores it 50 ms later. */
  debugLoseContext(): Promise<void> {
    return this.#debug((port) => ({ kind: "debug_lose_context", port })).then(() => undefined);
  }

  #debug(message: (port: MessagePort) => ToWorker): Promise<CapturedImage | undefined> {
    if (this.#status === "failed" || this.#status === "disposed") {
      return Promise.reject(new EngineRequestError(poisoned()));
    }
    const channel = new MessageChannel();
    return new Promise((resolve, reject) => {
      channel.port1.onmessage = (event: MessageEvent<DebugReply>) => {
        channel.port1.close();
        const answer = event.data;
        if (answer.ok) resolve(answer.image);
        else reject(new Error(answer.error));
      };
      this.#send(message(channel.port2), [channel.port2]);
    });
  }

  #request(message: (id: number) => ToEngine): Promise<ResultValue> {
    if (this.#status === "failed" || this.#status === "disposed") {
      return Promise.reject(new EngineRequestError(poisoned()));
    }
    const id = this.#nextId++;
    return new Promise<ResultValue>((resolve, reject) => {
      const timer = setTimeout(() => {
        this.#emit({
          type: "Notice",
          notice: { code: "bridge.timeout", severity: "warning", params: { id } },
        });
      }, this.#requestTimeoutMs);
      this.#pending.set(id, { resolve, reject, timer });
      this.#send(message(id));
    });
  }

  /** Ends the session and the worker. Pending and later requests reject with `bridge.session_poisoned`. */
  dispose(): void {
    if (this.#status === "disposed") return;
    if (this.#status === "ready") this.#transport.send({ kind: "dispose" });
    this.#close(poisoned());
    this.#setStatus("disposed");
  }

  #send(message: ToWorker, transfer: Transferable[] = []): void {
    if (this.#status === "starting") {
      this.#queue.push([message, transfer]);
    } else {
      this.#transport.send(message, transfer);
    }
  }

  #receive(message: FromEngine): void {
    if (this.#status === "failed" || this.#status === "disposed") return;
    switch (message.kind) {
      case "ready":
        this.#onReady(message.protocol, message.info, message.capabilities);
        return;
      case "result": {
        const pending = this.#pending.get(message.id);
        if (pending === undefined) return;
        this.#pending.delete(message.id);
        clearTimeout(pending.timer);
        if (message.ok) {
          pending.resolve(message.value);
        } else {
          pending.reject(new EngineRequestError(message.error));
        }
        return;
      }
      case "event":
        if (message.event.type === "ViewModel") this.#sync.applyPatch(message.event.patch);
        this.#emit(message.event);
        return;
      case "fatal":
        this.#fail(message.error);
        return;
      case "host_request":
        this.#perform(message.id, message.request);
        return;
    }
  }

  /** Performs a host request and sends its reply, moving the pixels rather than copying them. */
  #perform(id: number, request: HostRequest): void {
    const performed =
      request.type === "Job" && request.job.type === "EncodeImage"
        ? this.#encode(request)
        : this.#host(request).catch((reason: unknown) => noHost(request, String(reason)));
    performed.then(
      (reply) => {
        if (this.#status !== "ready") return;
        const transfer =
          reply.type === "Imported" || reply.type === "Decoded"
            ? [reply.image.pixels.buffer]
            : reply.type === "Font" || reply.type === "Encoded"
              ? [reply.bytes.buffer]
              : [];
        this.#transport.send({ kind: "host_reply", id, reply }, transfer);
      },
      () => undefined,
    );
  }

  /**
   * `EncodeImage` in the running export's encode worker (FR-23), never in the shared job
   * worker; any failure of the worker is `export.encode_failed`.
   */
  async #encode(request: HostRequest): Promise<HostReply> {
    const running = this.#export;
    if (running === null || running.ended || this.#encoder === null) {
      return encodeFailed("no encode worker for this export");
    }
    let reply: HostReply;
    try {
      running.encoder ??= this.#encoder();
      reply = await running.encoder.run(request);
    } catch (reason) {
      return encodeFailed(String(reason));
    }
    if (reply.type === "Failed" && !reply.error.code.startsWith("export.")) {
      return encodeFailed(reply.error.debug ?? reply.error.code);
    }
    const hold = this.#encodeHold;
    if (hold !== null) await new Promise<void>((release) => hold.push(release));
    return reply;
  }

  #onReady(protocol: number, info: EngineInfo, capabilities: Capabilities): void {
    if (this.#status !== "starting") return;
    if (protocol !== PROTOCOL_VERSION) {
      this.#fail({
        code: "bridge.protocol_mismatch",
        severity: "fatal",
        params: { engine: protocol, client: PROTOCOL_VERSION },
      });
      return;
    }
    clearTimeout(this.#readyTimer);
    this.#info = info;
    this.#capabilities = capabilities;
    this.#setStatus("ready");
    const queued = this.#queue;
    this.#queue = [];
    for (const [message, transfer] of queued) this.#transport.send(message, transfer);
    this.#resolveReady();
  }

  #fail(error: EngineError): void {
    if (this.#status === "failed" || this.#status === "disposed") return;
    this.#failure = error;
    this.#close(error);
    this.#setStatus("failed");
  }

  /** Rejects everything outstanding with `reason` and stops the transport. */
  #close(reason: EngineError): void {
    clearTimeout(this.#readyTimer);
    this.#queue = [];
    for (const pending of this.#pending.values()) {
      clearTimeout(pending.timer);
      pending.reject(new EngineRequestError(reason));
    }
    this.#pending.clear();
    this.#rejectReady(new EngineRequestError(reason));
    this.#transport.terminate();
  }

  #setStatus(status: EngineStatus): void {
    this.#status = status;
    for (const listener of this.#statusListeners) listener();
  }

  #emit(event: EngineEvent): void {
    // Each set holds handlers of its own event type, which `event.type` selects.
    const handlers = this.#eventHandlers[event.type] as Set<(event: EngineEvent) => void>;
    for (const handler of handlers) handler(event);
  }
}

/** The answer to host requests when no host performs them. */
function noHost(_request: HostRequest, debug = "no host performs requests"): Promise<HostReply> {
  return Promise.resolve({
    type: "Failed",
    error: { code: "asset.storage_failed", severity: "error", debug },
  });
}

function encodeFailed(debug: string): HostReply {
  return { type: "Failed", error: { code: "export.encode_failed", severity: "error", debug } };
}

function loadFailed(detail: string): EngineError {
  return { code: "bridge.load_failed", severity: "fatal", debug: detail };
}

/** A result whose value does not answer the kind of request it correlates with. */
function unexpected(value: ResultValue): EngineError {
  return { code: "bridge.malformed_message", severity: "error", debug: `unexpected ${value.type}` };
}

function poisoned(): EngineError {
  return { code: "bridge.session_poisoned", severity: "error" };
}
