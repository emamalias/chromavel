// The browser transport: one dedicated module worker per engine (SPEC-ENG-003 section 5).

import { EngineClient, type EngineClientOptions, type EngineTransport } from "./client";
import { loadFont } from "./fonts";
import type { FromEngine, HostReply, HostRequest } from "./generated/protocol";
import { JobHost } from "./jobs/client";

/** A transport over `worker`, which runs `worker.ts`. */
export function workerTransport(worker: Worker): EngineTransport {
  return {
    send(message, transfer = []) {
      worker.postMessage(message, transfer);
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
 * Without `options.host`, a job worker performs the engine's jobs (`jobs`), and the
 * bundled fonts it asks for are fetched from the application's build. Each export
 * encodes in a job worker of its own (SPEC-EXP-001 FR-23).
 */
export function startEngine(
  options: EngineClientOptions,
  wrap: (transport: EngineTransport) => EngineTransport = (transport) => transport,
): { client: EngineClient; jobs: JobHost | null } {
  const worker = new Worker(new URL("./worker.ts", import.meta.url), {
    type: "module",
    name: "chromavel-engine",
  });
  const jobs = options.host === undefined ? JobHost.start() : null;
  const host =
    jobs === null
      ? undefined
      : (request: HostRequest): Promise<HostReply> =>
          request.type === "LoadFont" ? loadFont(request.file) : jobs.run(request);
  const client = EngineClient.start(wrap(workerTransport(worker)), {
    encoder: () => JobHost.startEncoder(),
    ...options,
    ...(host !== undefined && { host }),
  });
  if (jobs !== null) {
    client.onStatusChange(() => {
      if (client.status === "failed" || client.status === "disposed") jobs.terminate();
    });
  }
  return { client, jobs };
}
