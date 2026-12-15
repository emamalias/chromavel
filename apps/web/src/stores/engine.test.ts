// The engine state store (SPEC-EDT-010 section 5) against a fake client.
import type { EngineError, EngineStatus, Query, QueryResult } from "@chromavel/engine-client";
import { expect, test, vi } from "vitest";

import { createEngineStore, type EngineSource } from "./engine";

const info = { version: "0.1.0", buildHash: "abc1234", protocol: 1, graphicsBackend: "none" };

function fakeClient(query: (q: Query) => Promise<QueryResult>) {
  const listeners = new Set<() => void>();
  const client = {
    status: "starting" as EngineStatus,
    failure: null as EngineError | null,
    onStatusChange(listener: () => void) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    query: vi.fn(query),
  };
  const set = (status: EngineStatus, failure: EngineError | null = null) => {
    client.status = status;
    client.failure = failure;
    for (const listener of listeners) listener();
  };
  return { client: client as EngineSource & typeof client, set };
}

test("mirrors the status and loads the engine information once ready", async () => {
  const { client, set } = fakeClient(() =>
    Promise.resolve({ type: "EngineInfo", ...info } as QueryResult),
  );
  const store = createEngineStore(client);
  expect(store.getState()).toEqual({ status: "starting", info: null, failure: null });
  expect(client.query).not.toHaveBeenCalled();

  set("ready");
  expect(store.getState().status).toBe("ready");
  await vi.waitFor(() => {
    expect(store.getState().info).toEqual(info);
  });
  expect(client.query).toHaveBeenCalledExactlyOnceWith({ type: "GetEngineInfo" });
});

test("records the failure; a rejected query leaves the information empty", async () => {
  const failure: EngineError = { code: "engine.panic", params: {}, debug: "boom" } as EngineError;
  const { client, set } = fakeClient(() => Promise.reject(new Error("poisoned")));
  const store = createEngineStore(client);
  set("ready");
  set("failed", failure);
  await Promise.resolve();
  expect(store.getState()).toEqual({ status: "failed", info: null, failure });
});
