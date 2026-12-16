// The engine's state as the interface shows it (SPEC-EDT-010 section 5, "Engine state in
// the UI"): the client's status and failure, and the `GetEngineInfo` result once the engine
// is ready. One subscription made at start-up writes it; the status bar, the About dialog,
// the canvas host and the recovery dialog read it.

import type { EngineClient, EngineError, EngineInfo, EngineStatus } from "@chromavel/engine-client";
import { createStore, type StoreApi } from "zustand/vanilla";

export interface EngineState {
  status: EngineStatus;
  info: EngineInfo | null;
  failure: EngineError | null;
}

/** What the store needs from the client; `EngineClient` provides it. */
export type EngineSource = Pick<EngineClient, "status" | "failure" | "onStatusChange" | "query">;

/** Creates the store and keeps it in step with `client`; returns the store. */
export function createEngineStore(client: EngineSource): StoreApi<EngineState> {
  const store = createStore<EngineState>(() => ({
    status: client.status,
    info: null,
    failure: client.failure,
  }));
  const update = () => {
    store.setState({ status: client.status, failure: client.failure });
    if (client.status === "ready" && store.getState().info === null) {
      client.query({ type: "GetEngineInfo" }).then(
        (result) => {
          // The engine answers `GetEngineInfo` with `EngineInfo` (SPEC-ENG-003 section 7).
          if (result.type !== "EngineInfo") return;
          const { version, buildHash, protocol, graphicsBackend } = result;
          store.setState({ info: { version, buildHash, protocol, graphicsBackend } });
        },
        // A rejection means the client failed or was disposed; the status reports that.
        () => undefined,
      );
    }
  };
  client.onStatusChange(update);
  update();
  return store;
}
