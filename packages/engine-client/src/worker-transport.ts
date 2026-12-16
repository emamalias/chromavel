// The browser transport: one dedicated module worker per engine (SPEC-ENG-003 section 5).

import { EngineClient, type EngineClientOptions, type EngineTransport } from "./client";
import type { FromEngine } from "./generated/protocol";

/** A transport over `worker`, which runs `worker.ts`. */
export function workerTransport(worker: Worker): EngineTransport {
  return {
    send(message) {
      worker.postMessage(message);
    },
    listen(onMessage, onError) {
      worker.addEventListener("message", (event: MessageEvent<FromEngine>) => {
        onMessage(event.data);
      });
      // A worker script that fails to load or evaluate (network error, MIME type).
      worker.addEventListener("error", (event) => {
        event.preventDefault();
        onError(event.message || "the engine worker failed to load");
      });
      worker.addEventListener("messageerror", () => {
        onError("a message from the engine worker could not be deserialized");
      });
    },
    terminate() {
      worker.terminate();
    },
  };
}

/**
 * Starts an engine in a new worker; see `EngineClient.start`. `wrap`, if given, wraps the
 * worker's transport, as the development bridge inspector does to record messages.
 */
export function startEngine(
  options: EngineClientOptions,
  wrap: (transport: EngineTransport) => EngineTransport = (transport) => transport,
): EngineClient {
  const worker = new Worker(new URL("./worker.ts", import.meta.url), {
    type: "module",
    name: "chromavel-engine",
  });
  return EngineClient.start(wrap(workerTransport(worker)), options);
}
