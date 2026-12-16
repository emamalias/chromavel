// Worker side of the bridge (SPEC-ENG-003 section 5): loads the WebAssembly module,
// passes every message to the engine in arrival order, and posts the replies.
// A module that fails to load becomes `fatal` `bridge.load_failed`; a trap during a
// call (a panic, since the release profile aborts) becomes `fatal` `engine.panic` with
// the recorded panic message. After either, the module is never called again and
// requests are answered here with `bridge.session_poisoned`.

import type { EngineError, FromEngine } from "./generated/protocol";

/** The part of the `chromavel-wasm` bindings the worker uses. */
export interface EngineModule {
  createBridge(): { handle(message: unknown): FromEngine[] };
  setPanicReporter(reporter: (message: string) => void): void;
}

/** The part of the worker's global scope the worker uses. */
export interface WorkerScope {
  postMessage(message: FromEngine, transfer?: Transferable[]): void;
  addEventListener(type: "message", listener: (event: MessageEvent) => void): void;
}

/** Serves the engine in `scope`. Loading starts at once; messages wait for it. */
export function serveEngine(scope: WorkerScope, load: () => Promise<EngineModule>): void {
  let panicMessage: string | undefined;
  let poisoned = false;
  let queue = Promise.resolve();
  // A module that does not load and a bridge that cannot be created (for example
  // without a random source for IDs) both fail the load.
  const bridge = load()
    .then((module) => {
      module.setPanicReporter((message) => {
        panicMessage = message;
      });
      return module.createBridge();
    })
    .catch((reason: unknown) => {
      fatal({ code: "bridge.load_failed", severity: "fatal", debug: describe(reason) });
      return null;
    });

  function fatal(error: EngineError): void {
    poisoned = true;
    scope.postMessage({ kind: "fatal", error });
  }

  function handle(engine: Awaited<typeof bridge>, message: unknown): void {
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
    let replies: FromEngine[];
    try {
      replies = engine.handle(message);
    } catch (reason) {
      fatal({ code: "engine.panic", severity: "fatal", debug: panicMessage ?? describe(reason) });
      return;
    }
    for (const reply of replies) {
      // Imported bytes move to the main thread rather than being copied (SPEC-AST-001).
      const transfer =
        reply.kind === "host_request" &&
        reply.request.type === "Job" &&
        reply.request.job.type === "ImportAsset"
          ? [reply.request.job.bytes.buffer]
          : [];
      scope.postMessage(reply, transfer);
    }
  }

  scope.addEventListener("message", (event) => {
    const message: unknown = event.data;
    queue = queue.then(async () => {
      handle(await bridge, message);
    });
  });
}

/** The `id` of a request, if it has a readable one. */
function requestId(message: unknown): number | undefined {
  if (typeof message !== "object" || message === null || !("id" in message)) return undefined;
  return typeof message.id === "number" ? message.id : undefined;
}

function describe(reason: unknown): string {
  return reason instanceof Error ? `${reason.name}: ${reason.message}` : String(reason);
}
