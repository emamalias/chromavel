// T-7 (SPEC-ENG-003), M1.3 part: the client queues before ready, correlates results of
// commands and queries, and handles protocol mismatch, load failure, timeouts, fatal
// errors and dispose.
// Revision-gap recovery is tested with view models in M2.3.
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";

import {
  EngineClient,
  type EngineClientOptions,
  EngineRequestError,
  type EngineTransport,
  READY_TIMEOUT_MS,
  REQUEST_TIMEOUT_MS,
} from "./client";
import {
  type EngineError,
  type EngineEvent,
  type EngineInfo,
  type FromEngine,
  PROTOCOL_VERSION,
  type ToEngine,
} from "./generated/protocol";

const info: EngineInfo = {
  version: "0.1.0",
  buildHash: "unknown",
  protocol: PROTOCOL_VERSION,
  graphicsBackend: "none",
};

const options: EngineClientOptions = { config: { locale: "en", debug: false } };

class FakeTransport implements EngineTransport {
  readonly sent: ToEngine[] = [];
  terminated = false;
  #onMessage: (message: FromEngine) => void = () => undefined;
  #onError: (detail: string) => void = () => undefined;

  send(message: ToEngine): void {
    this.sent.push(message);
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
