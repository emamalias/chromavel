// T-7 (SPEC-ENG-003), M1.3 part: the client queues before ready, correlates results of
// commands and queries, and handles protocol mismatch, load failure, timeouts, fatal
// errors and dispose.
// The M2.3 part: view-model stores apply patches in revision order and recover from a
// revision gap with a snapshot.
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";

import {
  type Encoder,
  EngineClient,
  type EngineClientOptions,
  EngineRequestError,
  type EngineTransport,
  type ExportProgress,
  READY_TIMEOUT_MS,
  REQUEST_TIMEOUT_MS,
  type ToWorker,
} from "./client";
import {
  type CommandOutcome,
  type EngineError,
  type EngineEvent,
  type EngineInfo,
  type ExportRequest,
  type FromEngine,
  type HostReply,
  type HostRequest,
  type LayerRow,
  PROTOCOL_VERSION,
  type ToolState,
  type ViewModelPatch,
} from "./generated/protocol";
import { DEFAULT_VIEW_OPTIONS, emptySelection } from "./view-models";

const info: EngineInfo = {
  version: "0.1.0",
  buildHash: "unknown",
  protocol: PROTOCOL_VERSION,
  graphicsBackend: "none",
};

const options: EngineClientOptions = { config: { locale: "en", debug: false, readOnly: false } };

class FakeTransport implements EngineTransport {
  readonly sent: ToWorker[] = [];
  readonly transfers: Transferable[][] = [];
  terminated = false;
  #onMessage: (message: FromEngine) => void = () => undefined;
  #onError: (detail: string) => void = () => undefined;

  send(message: ToWorker, transfer: Transferable[] = []): void {
    this.sent.push(message);
    this.transfers.push(transfer);
  }

  listen(onMessage: (message: FromEngine) => void, onError: (detail: string) => void): void {
    this.#onMessage = onMessage;
    this.#onError = onError;
  }

  terminate(): void {
    this.terminated = true;
  }

  reply(message: FromEngine): void {
    this.#onMessage(message);
  }

  error(detail: string): void {
    this.#onError(detail);
  }

  ready(protocol = PROTOCOL_VERSION): void {
    this.reply({ kind: "ready", protocol, info, capabilities: { testHooks: false } });
  }

  /** IDs of the queries sent so far. */
  queryIds(): number[] {
    return this.sent.flatMap((message) => (message.kind === "query" ? [message.id] : []));
  }
}

async function failureOf(promise: Promise<unknown>): Promise<EngineError> {
  try {
    await promise;
  } catch (reason) {
    if (reason instanceof EngineRequestError) return reason.error;
    throw reason;
  }
  throw new Error("expected a rejection");
}

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  vi.useRealTimers();
});

describe("t7 handshake", () => {
  test("sends init with the protocol version and the config, and becomes ready", async () => {
    const transport = new FakeTransport();
    const created = EngineClient.create(transport, options);
    expect(transport.sent).toEqual([
      { kind: "init", protocol: PROTOCOL_VERSION, config: options.config },
    ]);
    transport.ready();
    const client = await created;
    expect(client.status).toBe("ready");
    expect(client.info).toEqual(info);
    expect(client.capabilities).toEqual({ testHooks: false });
  });

  test("notifies status listeners", () => {
    const transport = new FakeTransport();
    const client = EngineClient.start(transport, options);
    const seen: string[] = [];
    client.onStatusChange(() => seen.push(client.status));
    transport.ready();
    client.dispose();
    expect(seen).toEqual(["ready", "disposed"]);
  });

  test("a ready with another protocol version fails with bridge.protocol_mismatch", async () => {
    const transport = new FakeTransport();
    const created = EngineClient.create(transport, options);
    transport.ready(PROTOCOL_VERSION + 1);
    const error = await failureOf(created);
    expect(error.code).toBe("bridge.protocol_mismatch");
    expect(error.params).toEqual({ engine: PROTOCOL_VERSION + 1, client: PROTOCOL_VERSION });
    expect(transport.terminated).toBe(true);
  });

  test("a fatal from the engine before ready fails create", async () => {
    const transport = new FakeTransport();
    const created = EngineClient.create(transport, options);
    transport.reply({
      kind: "fatal",
      error: { code: "bridge.load_failed", severity: "fatal", debug: "instantiate" },
    });
    expect((await failureOf(created)).code).toBe("bridge.load_failed");
  });
});

describe("t7 queueing and correlation", () => {
  test("requests made before ready are queued and sent in order after ready", async () => {
    const transport = new FakeTransport();
    const client = EngineClient.start(transport, options);
    const first = client.query({ type: "GetEngineInfo" });
    const second = client.query({ type: "GetEngineInfo" });
    expect(transport.queryIds()).toEqual([]);
    transport.ready();
    expect(transport.queryIds()).toEqual([1, 2]);

    transport.reply({
      kind: "result",
      id: 2,
      ok: false,
      error: { code: "x.second", severity: "error" },
    });
    transport.reply({ kind: "result", id: 1, ok: true, value: { type: "EngineInfo", ...info } });
    expect(await first).toEqual({ type: "EngineInfo", ...info });
    expect((await failureOf(second)).code).toBe("x.second");
  });

  test("commands and queries share one sequence of ids and resolve with their own values", async () => {
    const transport = new FakeTransport();
    const client = EngineClient.start(transport, options);
    transport.ready();
    const command = client.dispatch({
      type: "NewDocument",
      name: "Poster",
      pageName: "Page 1",
      artboardName: "Artboard",
      artboardSize: [1080, 1350],
    });
    const query = client.query({ type: "GetEngineInfo" });
    expect(transport.sent.slice(1).map((message) => message.kind)).toEqual(["command", "query"]);
    const created = ["0000000000000000000000000000001f"];
    transport.reply({
      kind: "result",
      id: 1,
      ok: true,
      value: { type: "CommandOutcome", created },
    });
    transport.reply({ kind: "result", id: 2, ok: true, value: { type: "EngineInfo", ...info } });
    expect(await command).toEqual({ type: "CommandOutcome", created });
    expect((await query).type).toBe("EngineInfo");
  });

  test("a value that does not answer the request rejects with bridge.malformed_message", async () => {
    const transport = new FakeTransport();
    const client = EngineClient.start(transport, options);
    transport.ready();
    const query = client.query({ type: "GetEngineInfo" });
    const command = client.dispatch({
      type: "NewDocument",
      name: "",
      pageName: "",
      artboardName: "",
      artboardSize: [1, 1],
    });
    transport.reply({
      kind: "result",
      id: 1,
      ok: true,
      value: { type: "CommandOutcome", created: [] },
    });
    transport.reply({ kind: "result", id: 2, ok: true, value: { type: "EngineInfo", ...info } });
    expect((await failureOf(query)).code).toBe("bridge.malformed_message");
    expect((await failureOf(command)).code).toBe("bridge.malformed_message");
  });

  test("a result for an unknown id is ignored", async () => {
    const transport = new FakeTransport();
    const client = EngineClient.start(transport, options);
    transport.ready();
    const answer = client.query({ type: "GetEngineInfo" });
    transport.reply({ kind: "result", id: 99, ok: true, value: { type: "EngineInfo", ...info } });
    transport.reply({ kind: "result", id: 1, ok: true, value: { type: "EngineInfo", ...info } });
    expect(await answer).toEqual({ type: "EngineInfo", ...info });
  });

  test("events reach subscribers until they unsubscribe", () => {
    const transport = new FakeTransport();
    const client = EngineClient.start(transport, options);
    const notices: string[] = [];
    const unsubscribe = client.on("Notice", (event) => notices.push(event.notice.code));
    const notice: EngineEvent = {
      type: "Notice",
      notice: { code: "bridge.malformed_message", severity: "warning" },
    };
    transport.reply({ kind: "event", event: notice });
    unsubscribe();
    transport.reply({ kind: "event", event: notice });
    expect(notices).toEqual(["bridge.malformed_message"]);
  });
});

describe("t7 timeouts and load failure", () => {
  test("no ready within the ready timeout fails with bridge.load_failed and rejects queued requests", async () => {
    const transport = new FakeTransport();
    const client = EngineClient.start(transport, options);
    const queued = client.query({ type: "GetEngineInfo" });
    vi.advanceTimersByTime(READY_TIMEOUT_MS);
    expect(client.status).toBe("failed");
    expect(client.failure?.code).toBe("bridge.load_failed");
    expect((await failureOf(queued)).code).toBe("bridge.load_failed");
    expect((await failureOf(client.ready)).code).toBe("bridge.load_failed");
    expect(transport.terminated).toBe(true);
  });

  test("a transport error fails with bridge.load_failed", async () => {
    const transport = new FakeTransport();
    const created = EngineClient.create(transport, options);
    transport.error("worker script returned 404");
    const error = await failureOf(created);
    expect(error).toEqual({
      code: "bridge.load_failed",
      severity: "fatal",
      debug: "worker script returned 404",
    });
  });

  test("a slow request emits a bridge.timeout notice and stays pending", async () => {
    const transport = new FakeTransport();
    const client = EngineClient.start(transport, options);
    transport.ready();
    const notices: EngineError[] = [];
    client.on("Notice", (event) => notices.push(event.notice));
    const answer = client.query({ type: "GetEngineInfo" });
    vi.advanceTimersByTime(REQUEST_TIMEOUT_MS);
    expect(notices).toEqual([{ code: "bridge.timeout", severity: "warning", params: { id: 1 } }]);
    transport.reply({ kind: "result", id: 1, ok: true, value: { type: "EngineInfo", ...info } });
    expect((await answer).type).toBe("EngineInfo");
  });

  test("an answered request emits no timeout notice", () => {
    const transport = new FakeTransport();
    const client = EngineClient.start(transport, options);
    transport.ready();
    const notices: EngineError[] = [];
    client.on("Notice", (event) => notices.push(event.notice));
    void client.query({ type: "GetEngineInfo" });
    transport.reply({ kind: "result", id: 1, ok: true, value: { type: "EngineInfo", ...info } });
    vi.advanceTimersByTime(REQUEST_TIMEOUT_MS);
    expect(notices).toEqual([]);
  });
});

describe("t7 fatal and dispose", () => {
  test("fatal fails the client, rejects pending requests and refuses later ones without sending", async () => {
    const transport = new FakeTransport();
    const client = EngineClient.start(transport, options);
    transport.ready();
    const pending = client.query({ type: "DebugPanic" });
    const panic: EngineError = { code: "engine.panic", severity: "fatal", debug: "boom" };
    transport.reply({ kind: "fatal", error: panic });

    expect(client.status).toBe("failed");
    expect(client.failure).toEqual(panic);
    expect(await failureOf(pending)).toEqual(panic);
    const sentBefore = transport.sent.length;
    expect((await failureOf(client.query({ type: "GetEngineInfo" }))).code).toBe(
      "bridge.session_poisoned",
    );
    expect(transport.sent.length).toBe(sentBefore);
  });

  test("dispose sends dispose, rejects pending requests and refuses later ones", async () => {
    const transport = new FakeTransport();
    const client = EngineClient.start(transport, options);
    transport.ready();
    const pending = client.query({ type: "GetEngineInfo" });
    client.dispose();

    expect(transport.sent.at(-1)).toEqual({ kind: "dispose" });
    expect(transport.terminated).toBe(true);
    expect(client.status).toBe("disposed");
    expect((await failureOf(pending)).code).toBe("bridge.session_poisoned");
    expect((await failureOf(client.query({ type: "GetEngineInfo" }))).code).toBe(
      "bridge.session_poisoned",
    );
  });

  test("dispose before ready rejects create and sends nothing more", async () => {
    const transport = new FakeTransport();
    const client = EngineClient.start(transport, options);
    const queued = client.query({ type: "GetEngineInfo" });
    client.dispose();
    transport.ready();

    expect(transport.sent).toEqual([
      { kind: "init", protocol: PROTOCOL_VERSION, config: options.config },
    ]);
    expect(client.status).toBe("disposed");
    expect((await failureOf(client.ready)).code).toBe("bridge.session_poisoned");
    expect((await failureOf(queued)).code).toBe("bridge.session_poisoned");
  });
});

describe("t7 view models", () => {
  const parent = { node: "000000000000000000000000000000aa" } as const;
  const row = (id: string, name: string, index: number): LayerRow => ({
    id,
    parent,
    depth: 1,
    index,
    name,
    kind: "shape",
    visible: true,
    locked: false,
    hasChildren: false,
    adjusted: false,
  });
  const a = row("0000000000000000000000000000000a", "A", 0);
  const b = row("0000000000000000000000000000000b", "B", 1);
  const event = (patch: ViewModelPatch): FromEngine => ({
    kind: "event",
    event: { type: "ViewModel", patch },
  });

  function readyClient() {
    const transport = new FakeTransport();
    const client = EngineClient.start(transport, options);
    transport.ready();
    return { transport, client };
  }

  test("the stores start empty at revision 0", () => {
    const { client } = readyClient();
    expect(client.viewModels.layerTree.getState()).toEqual({
      revision: 0,
      rows: [],
      byId: new Map(),
    });
    expect(client.viewModels.documentInfo.getState()).toEqual({ revision: 0, state: null });
  });

  test("patches in revision order apply: reset, upsert, remove and order", () => {
    const { client, transport } = readyClient();
    const layers = client.viewModels.layerTree;
    transport.reply(event({ model: "LayerTree", revision: 1, reset: [b, a] }));
    expect(layers.getState().rows).toEqual([b, a]);

    const renamed = { ...a, name: "Renamed" };
    transport.reply(event({ model: "LayerTree", revision: 2, upsert: [renamed] }));
    expect(layers.getState().rows).toEqual([b, renamed]);
    expect(layers.getState().byId.get(a.id)).toEqual(renamed);

    transport.reply(event({ model: "LayerTree", revision: 3, order: [a.id, b.id] }));
    expect(layers.getState().rows).toEqual([renamed, b]);

    transport.reply(event({ model: "LayerTree", revision: 4, remove: [b.id], order: [a.id] }));
    expect(layers.getState()).toEqual({
      revision: 4,
      rows: [renamed],
      byId: new Map([[a.id, renamed]]),
    });

    transport.reply(
      event({
        model: "History",
        revision: 1,
        state: {
          canUndo: true,
          canRedo: false,
          undoLabel: { code: "command.insert_node" },
          lastStepUnrecorded: false,
        },
      }),
    );
    expect(client.viewModels.history.getState().state.canUndo).toBe(true);
    // Nothing asked for a snapshot.
    expect(transport.queryIds()).toEqual([]);
  });

  test("a stale or repeated patch is ignored", () => {
    const { client, transport } = readyClient();
    transport.reply(event({ model: "LayerTree", revision: 1, reset: [a] }));
    transport.reply(event({ model: "LayerTree", revision: 1, reset: [b] }));
    expect(client.viewModels.layerTree.getState().rows).toEqual([a]);
  });

  test("a revision gap asks for one snapshot and ignores patches until it arrives", async () => {
    const { client, transport } = readyClient();
    const layers = client.viewModels.layerTree;
    transport.reply(event({ model: "LayerTree", revision: 1, reset: [a] }));
    // Revision 2 was missed.
    transport.reply(event({ model: "LayerTree", revision: 3, upsert: [b], order: [b.id, a.id] }));
    transport.reply(event({ model: "LayerTree", revision: 4, remove: [a.id], order: [b.id] }));
    const queries = transport.sent.filter((message) => message.kind === "query");
    expect(queries).toEqual([
      { kind: "query", id: 1, query: { type: "GetViewModel", model: "LayerTree" } },
    ]);
    expect(layers.getState().revision).toBe(1);

    transport.reply({
      kind: "result",
      id: 1,
      ok: true,
      value: { type: "ViewModel", patch: { model: "LayerTree", revision: 4, reset: [b] } },
    });
    await vi.runAllTimersAsync();
    expect(layers.getState().rows).toEqual([b]);
    expect(layers.getState().revision).toBe(4);
    // Patches continue from the snapshot.
    const renamed = { ...b, name: "Renamed" };
    transport.reply(event({ model: "LayerTree", revision: 5, upsert: [renamed] }));
    expect(layers.getState().rows).toEqual([renamed]);
  });

  test("a gap in one model does not hold back the others", () => {
    const { client, transport } = readyClient();
    transport.reply(event({ model: "LayerTree", revision: 2, reset: [a] }));
    transport.reply(event({ model: "Selection", revision: 1, state: emptySelection([a.id]) }));
    expect(client.viewModels.selection.getState().state.ids).toEqual([a.id]);
    expect(client.viewModels.layerTree.getState().revision).toBe(0);
  });

  test("the tool model (SPEC-EDT-003) is kept as sent", () => {
    const { client, transport } = readyClient();
    expect(client.viewModels.tool.getState().state.cursor).toBe("default");
    const state: ToolState = {
      tools: ["chromavel.tool.hand"],
      active: "chromavel.tool.hand",
      current: "chromavel.tool.hand",
      cursor: "grabbing",
      locked: false,
    };
    transport.reply(event({ model: "Tool", revision: 1, state }));
    expect(client.viewModels.tool.getState()).toEqual({ revision: 1, state });
    // A repeated revision is ignored.
    transport.reply(event({ model: "Tool", revision: 1, state: { ...state, cursor: "grab" } }));
    expect(client.viewModels.tool.getState().state.cursor).toBe("grabbing");
  });

  test("SPEC-EDT-011 the guides, view options and rulers models are kept as sent", () => {
    const { client, transport } = readyClient();
    expect(client.viewModels.guides.getState()).toEqual({ revision: 0, state: { guides: [] } });
    expect(client.viewModels.viewOptions.getState().state).toEqual({
      options: DEFAULT_VIEW_OPTIONS,
      unitSize: 1,
    });
    expect(client.viewModels.rulers.getState().state).toBeNull();
    const guides = {
      guides: [
        { id: "00000000000000000000000000000004", axis: "vertical" as const, position: 12.5 },
      ],
    };
    transport.reply(event({ model: "Guides", revision: 1, state: guides }));
    expect(client.viewModels.guides.getState()).toEqual({ revision: 1, state: guides });
    const options = {
      options: { ...DEFAULT_VIEW_OPTIONS, rulers: true, unit: "mm" as const },
      unitSize: 96 / 25.4,
    };
    transport.reply(event({ model: "ViewOptions", revision: 1, state: options }));
    expect(client.viewModels.viewOptions.getState()).toEqual({ revision: 1, state: options });
    const scale = { first: -26, spacing: 100, firstValue: -50, step: 50, divisions: 5 };
    const rulers = { unit: "px" as const, decimals: 0, horizontal: scale, vertical: scale };
    transport.reply(event({ model: "Rulers", revision: 1, state: rulers }));
    expect(client.viewModels.rulers.getState()).toEqual({ revision: 1, state: rulers });
    transport.reply(event({ model: "Rulers", revision: 2, state: null }));
    expect(client.viewModels.rulers.getState()).toEqual({ revision: 2, state: null });
  });

  test("SPEC-EDT-012 the pages model is kept as sent, null without a document", () => {
    const { client, transport } = readyClient();
    expect(client.viewModels.pages.getState()).toEqual({ revision: 0, state: null });
    const id = "00000000000000000000000000000002";
    const state = {
      pages: [{ id, name: "Cover", artboards: 1 }],
      active: id,
      currentArtboard: "00000000000000000000000000000003",
    };
    transport.reply(event({ model: "Pages", revision: 1, state }));
    expect(client.viewModels.pages.getState()).toEqual({ revision: 1, state });
    const labels = {
      labels: [
        {
          id: "00000000000000000000000000000003",
          name: "Artboard 1",
          zone: [10, 20, 240, 20] as [number, number, number, number],
          selected: false,
          locked: false,
        },
      ],
    };
    transport.reply(event({ model: "ArtboardLabels", revision: 1, state: labels }));
    expect(client.viewModels.artboardLabels.getState()).toEqual({ revision: 1, state: labels });
  });

  test("a failed snapshot lets the next gap ask again", async () => {
    const { client, transport } = readyClient();
    transport.reply(event({ model: "Selection", revision: 2, state: emptySelection() }));
    transport.reply({
      kind: "result",
      id: 1,
      ok: false,
      error: { code: "bridge.unknown_command", severity: "error" },
    });
    await vi.runAllTimersAsync();
    transport.reply(event({ model: "Selection", revision: 3, state: emptySelection() }));
    expect(transport.queryIds()).toEqual([1, 2]);
    expect(client.viewModels.selection.getState().revision).toBe(0);
  });
});

describe("host requests (SPEC-AST-001, ADR-023)", () => {
  const request: HostRequest = {
    type: "Job",
    job: { type: "DecodeImage", hash: "ab".repeat(32), maxDimension: 8192 },
  };
  const decode: FromEngine = {
    kind: "host_request",
    id: 4,
    request,
  };

  test("are performed by the host and answered with host_reply, moving the pixels", async () => {
    const pixels = new Uint8Array(4);
    const requests: HostRequest[] = [];
    const transport = new FakeTransport();
    EngineClient.start(transport, {
      ...options,
      host: (request) => {
        requests.push(request);
        return Promise.resolve({
          type: "Decoded",
          image: { width: 1, height: 1, levels: 1, pixels },
        });
      },
    });
    transport.ready();
    transport.reply(decode);
    await vi.runAllTimersAsync();
    expect(requests).toEqual([request]);
    const reply = transport.sent.at(-1);
    expect(reply?.kind).toBe("host_reply");
    expect(reply?.kind === "host_reply" && reply.id).toBe(4);
    expect(transport.transfers.at(-1)).toEqual([pixels.buffer]);
  });

  test("without a host are answered asset.storage_failed", async () => {
    const transport = new FakeTransport();
    EngineClient.start(transport, options);
    transport.ready();
    transport.reply(decode);
    await vi.runAllTimersAsync();
    const reply = transport.sent.at(-1);
    expect(
      reply?.kind === "host_reply" && reply.reply.type === "Failed" && reply.reply.error.code,
    ).toBe("asset.storage_failed");
  });

  test("a host that rejects is answered with a failure, and a disposed client sends nothing", async () => {
    const transport = new FakeTransport();
    const client = EngineClient.start(transport, {
      ...options,
      host: () => Promise.reject(new Error("boom")),
    });
    transport.ready();
    transport.reply(decode);
    await vi.runAllTimersAsync();
    const reply = transport.sent.at(-1);
    expect(reply?.kind === "host_reply" && reply.reply.type).toBe("Failed");
    const sent = transport.sent.length;
    client.dispose();
    transport.reply(decode);
    await vi.runAllTimersAsync();
    expect(transport.sent.filter((message) => message.kind === "host_reply")).toHaveLength(1);
    expect(transport.sent.length).toBe(sent + 1);
  });
});

test("attachCanvas moves the canvas, queued until ready like the other messages", () => {
  // SPEC-EDT-001 section 5: the canvas is transferred, not copied.
  const transport = new FakeTransport();
  const client = EngineClient.start(transport, options);
  const canvas = { width: 1, height: 1 } as unknown as OffscreenCanvas;
  client.attachCanvas(canvas);
  client.sendInput({ type: "Pan", delta: [1, 2] });
  client.sendInput({ type: "Pan", delta: [3, 4] }, 1234.5);
  expect(transport.sent.map((message) => message.kind)).toEqual(["init"]);

  transport.ready();
  expect(transport.sent.map((message) => message.kind)).toEqual([
    "init",
    "attach_canvas",
    "input",
    "input",
  ]);
  expect(transport.sent.slice(2)).toEqual([
    { kind: "input", event: { type: "Pan", delta: [1, 2] } },
    { kind: "input", event: { type: "Pan", delta: [3, 4] }, time: 1234.5 },
  ]);
  expect(transport.sent[1]).toEqual({ kind: "attach_canvas", canvas });
  expect(transport.transfers[1]).toEqual([canvas]);

  client.dispose();
  client.attachCanvas(canvas);
  expect(transport.sent.at(-1)?.kind).toBe("dispose");
});

test("renderSelection asks the worker on a port and resolves with the PNG or null", async () => {
  // SPEC-EDT-008 FR-24.
  const transport = new FakeTransport();
  const client = EngineClient.start(transport, options);
  transport.ready();
  const picture = client.renderSelection(4096);
  const message = transport.sent.at(-1);
  if (message?.kind !== "render_selection") throw new Error("no render_selection");
  expect(message.maxSide).toBe(4096);
  expect(transport.transfers.at(-1)).toEqual([message.port]);
  message.port.postMessage({ png: new Uint8Array([1, 2]) });
  expect(await picture).toEqual(new Uint8Array([1, 2]));

  const none = client.renderSelection(10);
  const second = transport.sent.at(-1);
  if (second?.kind !== "render_selection") throw new Error("no render_selection");
  second.port.postMessage({});
  expect(await none).toBeNull();

  client.dispose();
  expect(await client.renderSelection(10)).toBeNull();
});

test("renderThumbnail asks the worker on a port for the thumbnail (SPEC-EDT-009 FR-14)", async () => {
  const transport = new FakeTransport();
  const client = EngineClient.start(transport, options);
  transport.ready();
  const thumbnail = client.renderThumbnail(512);
  const message = transport.sent.at(-1);
  if (message?.kind !== "render_thumbnail") throw new Error("no render_thumbnail");
  expect(message.maxSide).toBe(512);
  message.port.postMessage({ png: new Uint8Array([3]) });
  expect(await thumbnail).toEqual(new Uint8Array([3]));
  client.dispose();
  expect(await client.renderThumbnail(512)).toBeNull();
});

describe("export (SPEC-EXP-001 T-20, the client's part)", () => {
  const request: ExportRequest = {
    target: { type: "Artboard", id: "00000000000000000000000000000003" },
    scale: 2,
    format: "chromavel.export.png",
  };

  class FakeEncoder implements Encoder {
    readonly runs: HostRequest[] = [];
    terminated = false;
    answer: (request: HostRequest) => Promise<HostReply> = () =>
      Promise.resolve({ type: "Encoded", bytes: new Uint8Array([1, 2, 3]) });

    run(request: HostRequest): Promise<HostReply> {
      this.runs.push(request);
      return this.answer(request);
    }

    terminate(): void {
      this.terminated = true;
    }
  }

  function exporting(encoder: FakeEncoder | null = new FakeEncoder()) {
    const transport = new FakeTransport();
    const host = vi.fn(() => Promise.resolve<HostReply>({ type: "AssetsChecked", present: [] }));
    const started: FakeEncoder[] = [];
    const client = EngineClient.start(transport, {
      ...options,
      host,
      ...(encoder !== null && {
        encoder: () => {
          started.push(encoder);
          return encoder;
        },
      }),
    });
    transport.ready();
    return { transport, client, host, started };
  }

  const encodeJob = (id: number): FromEngine => ({
    kind: "host_request",
    id,
    request: {
      type: "Job",
      job: {
        type: "EncodeImage",
        width: 1,
        height: 1,
        pixels: new Uint8Array(4),
        format: "chromavel.export.png",
        options: {},
      },
    },
  });

  const exported = {
    bytes: new Uint8Array([9]),
    mediaType: "image/png",
    extension: "png",
    size: [2, 2] as [number, number],
    warnings: [],
  };

  const answer = (id: number): FromEngine => ({
    kind: "result",
    id,
    ok: true,
    value: { type: "CommandOutcome", created: [], exported } satisfies CommandOutcome,
  });

  test("submits Export under its task, routes EncodeImage to an encode worker and ends it", async () => {
    const { transport, client, host, started } = exporting();
    const progress: ExportProgress[] = [];
    const handle = client.export(request, (step) => progress.push(step));
    const sent = transport.sent.at(-1);
    expect(sent).toEqual({
      kind: "command",
      id: handle.task,
      command: { type: "Export", request },
    });
    transport.reply({
      kind: "event",
      event: { type: "Progress", task: handle.task, fraction: 0.35, stage: "render" },
    });
    transport.reply({
      kind: "event",
      event: { type: "Progress", task: handle.task + 99, fraction: 0.5, stage: "render" },
    });
    expect(progress).toEqual([{ fraction: 0.35, stage: "render" }]);
    expect(started).toHaveLength(0);
    transport.reply(encodeJob(7));
    await vi.runAllTimersAsync();
    expect(host).not.toHaveBeenCalled();
    expect(started).toHaveLength(1);
    const encoder = started[0];
    expect(encoder?.runs).toHaveLength(1);
    const reply = transport.sent.at(-1);
    expect(reply).toMatchObject({ kind: "host_reply", id: 7, reply: { type: "Encoded" } });
    expect(transport.transfers.at(-1)).toHaveLength(1);
    expect(encoder?.terminated).toBe(false);
    transport.reply(answer(handle.task));
    await expect(handle.result).resolves.toEqual(exported);
    expect(encoder?.terminated).toBe(true);
  });

  test("a failed export ends the encode worker and rejects with the code", async () => {
    const { transport, client, started } = exporting();
    const handle = client.export(request);
    transport.reply(encodeJob(7));
    await vi.runAllTimersAsync();
    transport.reply({
      kind: "result",
      id: handle.task,
      ok: false,
      error: { code: "export.device_lost", severity: "error" },
    });
    expect((await failureOf(handle.result)).code).toBe("export.device_lost");
    expect(started[0]?.terminated).toBe(true);
  });

  test("cancel sends CancelTask and ends the encode worker", async () => {
    const { transport, client, started } = exporting();
    const handle = client.export(request);
    transport.reply(encodeJob(7));
    await vi.runAllTimersAsync();
    handle.cancel();
    expect(transport.sent.at(-1)).toMatchObject({
      kind: "command",
      command: { type: "CancelTask", task: handle.task },
    });
    expect(started[0]?.terminated).toBe(true);
    transport.reply({
      kind: "result",
      id: handle.task,
      ok: false,
      error: { code: "export.cancelled", severity: "info" },
    });
    expect((await failureOf(handle.result)).code).toBe("export.cancelled");
    const sent = transport.sent.length;
    handle.cancel();
    expect(transport.sent.length).toBe(sent);
  });

  test("a failing or missing encode worker is export.encode_failed", async () => {
    const failing = new FakeEncoder();
    failing.answer = () =>
      Promise.resolve({
        type: "Failed",
        error: { code: "asset.storage_failed", severity: "error", debug: "did not load" },
      });
    const first = exporting(failing);
    first.client.export(request);
    first.transport.reply(encodeJob(7));
    await vi.runAllTimersAsync();
    expect(first.transport.sent.at(-1)).toMatchObject({
      kind: "host_reply",
      reply: { type: "Failed", error: { code: "export.encode_failed", debug: "did not load" } },
    });

    const throwing = new FakeEncoder();
    throwing.answer = () => Promise.reject(new Error("crashed"));
    const second = exporting(throwing);
    second.client.export(request);
    second.transport.reply(encodeJob(7));
    await vi.runAllTimersAsync();
    expect(second.transport.sent.at(-1)).toMatchObject({
      reply: { type: "Failed", error: { code: "export.encode_failed" } },
    });

    const none = exporting(null);
    none.client.export(request);
    none.transport.reply(encodeJob(7));
    await vi.runAllTimersAsync();
    expect(none.transport.sent.at(-1)).toMatchObject({
      reply: { type: "Failed", error: { code: "export.encode_failed" } },
    });
    // Without a running export there is no encode worker to send it to.
    const idle = exporting();
    idle.transport.reply(encodeJob(8));
    await vi.runAllTimersAsync();
    expect(idle.started).toHaveLength(0);
    expect(idle.transport.sent.at(-1)).toMatchObject({
      reply: { type: "Failed", error: { code: "export.encode_failed" } },
    });
  });

  test("debugHoldEncode keeps the encoded file until released", async () => {
    const { transport, client } = exporting();
    client.export(request);
    client.debugHoldEncode(true);
    transport.reply(encodeJob(7));
    await vi.runAllTimersAsync();
    expect(transport.sent.some((message) => message.kind === "host_reply")).toBe(false);
    client.debugHoldEncode(false);
    await vi.runAllTimersAsync();
    expect(transport.sent.at(-1)).toMatchObject({ kind: "host_reply", id: 7 });
  });

  test("listExporters and estimateExport wrap their queries", async () => {
    const { transport, client } = exporting();
    const listed = client.listExporters();
    const list = transport.sent.at(-1);
    expect(list).toMatchObject({ kind: "query", query: { type: "ListExporters" } });
    transport.reply({
      kind: "result",
      id: list?.kind === "query" ? list.id : -1,
      ok: true,
      value: { type: "Exporters", exporters: [] },
    });
    await expect(listed).resolves.toEqual([]);
    const estimated = client.estimateExport(request);
    const estimate = transport.sent.at(-1);
    expect(estimate).toMatchObject({ query: { type: "EstimateExport", request } });
    transport.reply({
      kind: "result",
      id: estimate?.kind === "query" ? estimate.id : -1,
      ok: true,
      value: { type: "ExportEstimate", size: [2, 2], bytes: 2, max_scale: 4 },
    });
    await expect(estimated).resolves.toMatchObject({ bytes: 2, max_scale: 4 });
  });
});
