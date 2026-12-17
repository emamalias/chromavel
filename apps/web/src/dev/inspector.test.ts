// The bridge inspector of the development panel (SPEC-ENG-003 section 8).
import type { EngineTransport, FromEngine, ToWorker } from "@chromavel/engine-client";
import { expect, test } from "vitest";

import { createInspector, INSPECTOR_LIMIT } from "./inspector";

function fakeTransport() {
  const sent: ToWorker[] = [];
  const transfers: (Transferable[] | undefined)[] = [];
  let deliver: (message: FromEngine) => void = () => undefined;
  const transport: EngineTransport = {
    send: (message, transfer) => {
      sent.push(message);
      transfers.push(transfer);
    },
    listen: (onMessage) => {
      deliver = onMessage;
    },
    terminate: () => undefined,
  };
  return {
    transport,
    sent,
    transfers,
    receive: (message: FromEngine) => {
      deliver(message);
    },
  };
}

test("records both directions with kind, request ID, detail and round trip", () => {
  let clock = 100;
  const inspector = createInspector(() => clock);
  const fake = fakeTransport();
  const wrapped = inspector.wrap(fake.transport);
  const received: FromEngine[] = [];
  wrapped.listen(
    (message) => received.push(message),
    () => undefined,
  );

  wrapped.send({ kind: "command", id: 4, command: { type: "Undo" } });
  clock = 103.5;
  fake.receive({
    kind: "event",
    event: {
      type: "ViewModel",
      patch: {
        model: "History",
        revision: 2,
        state: { canUndo: false, canRedo: true, lastStepUnrecorded: false },
      },
    },
  });
  fake.receive({
    kind: "result",
    id: 4,
    ok: false,
    error: { code: "history.nothing_to_undo", severity: "error" },
  });

  expect(fake.sent).toHaveLength(1);
  expect(received.map((message) => message.kind)).toEqual(["event", "result"]);
  expect(inspector.store.getState().records).toEqual([
    { seq: 1, direction: "sent", kind: "command", id: 4, detail: "Undo", roundTripMs: null },
    {
      seq: 2,
      direction: "received",
      kind: "event",
      id: null,
      detail: "History",
      roundTripMs: null,
    },
    {
      seq: 3,
      direction: "received",
      kind: "result",
      id: 4,
      detail: "history.nothing_to_undo",
      roundTripMs: 3.5,
    },
  ]);
});

test(`keeps the last ${String(INSPECTOR_LIMIT)} messages`, () => {
  const inspector = createInspector(() => 0);
  const wrapped = inspector.wrap(fakeTransport().transport);
  for (let id = 1; id <= INSPECTOR_LIMIT + 5; id += 1) {
    wrapped.send({ kind: "query", id, query: { type: "GetEngineInfo" } });
  }
  const records = inspector.store.getState().records;
  expect(records).toHaveLength(INSPECTOR_LIMIT);
  expect(records[0]?.id).toBe(6);
  expect(records.at(-1)?.id).toBe(INSPECTOR_LIMIT + 5);
});

test("the transfer list passes through, so the canvas moves rather than being cloned", () => {
  const inspector = createInspector(() => 0);
  const fake = fakeTransport();
  const wrapped = inspector.wrap(fake.transport);
  const canvas = {} as OffscreenCanvas;
  wrapped.send({ kind: "attach_canvas", canvas }, [canvas]);
  expect(fake.transfers).toEqual([[canvas]]);
  expect(inspector.store.getState().records[0]).toMatchObject({
    kind: "attach_canvas",
    detail: null,
  });
});
