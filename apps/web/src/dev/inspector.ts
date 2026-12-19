// The bridge inspector of the development panel (SPEC-ENG-003 section 8): records the last
// 200 messages between the client and the engine, in both directions, with their kind,
// request ID and, for a result, the time since its request was sent. It wraps the engine's
// transport, so the client and the engine are unchanged. Development and test-hooks builds
// only.

import type { EngineTransport, FromEngine, ToWorker } from "@chromavel/engine-client";
import { createStore, type StoreApi } from "zustand/vanilla";

/** How many messages the inspector keeps. */
export const INSPECTOR_LIMIT = 200;

export interface BridgeRecord {
  /** Increases by one per message. */
  seq: number;
  direction: "sent" | "received";
  kind: (ToWorker | FromEngine)["kind"];
  /** The request ID of a command, query or result. */
  id: number | null;
  /** The command, query, event or result type, or a result's error code. */
  detail: string | null;
  /** For a result: milliseconds from its request to it. */
  roundTripMs: number | null;
}

export interface InspectorState {
  records: readonly BridgeRecord[];
}

export interface Inspector {
  store: StoreApi<InspectorState>;
  wrap: (transport: EngineTransport) => EngineTransport;
}

function sentDetail(message: ToWorker): [number | null, string | null] {
  switch (message.kind) {
    case "command":
      return [message.id, message.command.type];
    case "query":
      return [message.id, message.query.type];
    case "host_reply":
      return [null, message.reply.type];
    case "input":
      return [null, message.event.type];
    case "init":
    case "dispose":
    case "attach_canvas":
    case "render_selection":
    case "render_thumbnail":
    case "debug_capture":
    case "debug_lose_context":
      return [null, null];
  }
}

function receivedDetail(message: FromEngine): [number | null, string | null] {
  switch (message.kind) {
    case "result":
      return [message.id, message.ok ? message.value.type : message.error.code];
    case "event":
      return [
        null,
        message.event.type === "ViewModel"
          ? message.event.patch.model
          : message.event.type === "Notice"
            ? message.event.notice.code
            : message.event.type === "DocumentDirty"
              ? `dirty ${message.event.revision}`
              : message.event.type === "Progress"
                ? `progress ${message.event.stage} ${String(message.event.fraction)}`
                : `frame ${String(message.event.frame)}`,
      ];
    case "fatal":
      return [null, message.error.code];
    case "host_request":
      return [
        null,
        message.request.type === "Job" ? message.request.job.type : message.request.type,
      ];
    case "ready":
      return [null, null];
  }
}

/** An inspector; `now` is the clock, in milliseconds. */
export function createInspector(now: () => number = () => performance.now()): Inspector {
  const store = createStore<InspectorState>(() => ({ records: [] }));
  const sentAt = new Map<number, number>();
  let seq = 0;
  const record = (entry: Omit<BridgeRecord, "seq">) => {
    seq += 1;
    const records = [...store.getState().records, { seq, ...entry }];
    store.setState({ records: records.slice(-INSPECTOR_LIMIT) });
  };
  return {
    store,
    wrap: (transport) => ({
      send(message, transfer) {
        const [id, detail] = sentDetail(message);
        if (id !== null) sentAt.set(id, now());
        record({ direction: "sent", kind: message.kind, id, detail, roundTripMs: null });
        // The transfer list moves the canvas and pixel buffers rather than copying them.
        transport.send(message, transfer);
      },
      listen(onMessage, onError) {
        transport.listen((message) => {
          const [id, detail] = receivedDetail(message);
          let roundTripMs: number | null = null;
          if (message.kind === "result") {
            const start = sentAt.get(message.id);
            sentAt.delete(message.id);
            if (start !== undefined) roundTripMs = now() - start;
          }
          record({ direction: "received", kind: message.kind, id, detail, roundTripMs });
          onMessage(message);
        }, onError);
      },
      terminate() {
        transport.terminate();
      },
    }),
  };
}
