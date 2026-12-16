// Worker side of the bridge (SPEC-ENG-003 section 5, edge cases): load failure, ordered
// handling while the module loads, a trap turned into `fatal` `engine.panic`, and a
// poisoned session that never calls the module again. The real module is exercised
// in the browser by T-11 and T-12.
import { expect, test } from "vitest";

import { type EngineModule, serveEngine, type WorkerScope } from "./engine-worker";
import type { FromEngine } from "./generated/protocol";

class FakeScope implements WorkerScope {
  readonly posted: FromEngine[] = [];
  #listener: (event: MessageEvent) => void = () => undefined;

  postMessage(message: FromEngine): void {
    this.posted.push(message);
  }

  addEventListener(_type: "message", listener: (event: MessageEvent) => void): void {
    this.#listener = listener;
  }

  deliver(data: unknown): void {
    this.#listener(new MessageEvent("message", { data }));
  }
}

/** A module whose bridge answers every message and panics on `{ panic: true }`. */
function fakeModule(calls: unknown[]): EngineModule {
  let report: (message: string) => void = () => undefined;
  return {
    setPanicReporter(reporter) {
      report = reporter;
    },
    createBridge: () => ({
      handle(message) {
        calls.push(message);
        if (typeof message === "object" && message !== null && "panic" in message) {
          report("panicked at bridge.rs: DebugPanic requested");
          throw new WebAssembly.RuntimeError("unreachable");
        }
        return [
          {
            kind: "result",
            id: calls.length,
            ok: false,
            error: { code: "bridge.unknown_command", severity: "error" },
          },
        ];
      },
    }),
  };
}

/** Lets queued promise callbacks run. */
async function settle(): Promise<void> {
  await new Promise((resolve) => setTimeout(resolve, 0));
}

test("messages received while the module loads are handled in order once it loads", async () => {
  const scope = new FakeScope();
  const calls: unknown[] = [];
  let finishLoading: (module: EngineModule) => void = () => undefined;
  serveEngine(
    scope,
    () =>
      new Promise((resolve) => {
        finishLoading = resolve;
      }),
  );
  scope.deliver({ id: 1 });
  scope.deliver({ id: 2 });
  await settle();
  expect(calls).toEqual([]);

  finishLoading(fakeModule(calls));
  await settle();
  expect(calls).toEqual([{ id: 1 }, { id: 2 }]);
  expect(scope.posted.map((reply) => (reply.kind === "result" ? reply.id : null))).toEqual([1, 2]);
});

test("a module that fails to load posts fatal bridge.load_failed and answers requests itself", async () => {
  const scope = new FakeScope();
  serveEngine(scope, () => Promise.reject(new TypeError("Failed to fetch")));
  scope.deliver({ kind: "query", id: 7, query: { type: "GetEngineInfo" } });
  await settle();
  expect(scope.posted).toEqual([
    {
      kind: "fatal",
      error: { code: "bridge.load_failed", severity: "fatal", debug: "TypeError: Failed to fetch" },
    },
    {
      kind: "result",
      id: 7,
      ok: false,
      error: { code: "bridge.session_poisoned", severity: "error" },
    },
  ]);
});

test("a bridge that cannot be created fails the load like a module that does not load", async () => {
  const scope = new FakeScope();
  serveEngine(scope, () =>
    Promise.resolve({
      ...fakeModule([]),
      createBridge: () => {
        throw new Error("no crypto.getRandomValues");
      },
    }),
  );
  scope.deliver({ kind: "query", id: 4, query: { type: "GetEngineInfo" } });
  await settle();
  expect(scope.posted).toEqual([
    {
      kind: "fatal",
      error: {
        code: "bridge.load_failed",
        severity: "fatal",
        debug: "Error: no crypto.getRandomValues",
      },
    },
    {
      kind: "result",
      id: 4,
      ok: false,
      error: { code: "bridge.session_poisoned", severity: "error" },
    },
  ]);
});

test("a trap posts fatal engine.panic with the panic message and poisons the session", async () => {
  const scope = new FakeScope();
  const calls: unknown[] = [];
  serveEngine(scope, () => Promise.resolve(fakeModule(calls)));
  scope.deliver({ panic: true });
  scope.deliver({ kind: "query", id: 3, query: { type: "GetEngineInfo" } });
  scope.deliver({ kind: "dispose" });
  await settle();

  expect(calls).toEqual([{ panic: true }]);
  expect(scope.posted).toEqual([
    {
      kind: "fatal",
      error: {
        code: "engine.panic",
        severity: "fatal",
        debug: "panicked at bridge.rs: DebugPanic requested",
      },
    },
    {
      kind: "result",
      id: 3,
      ok: false,
      error: { code: "bridge.session_poisoned", severity: "error" },
    },
  ]);
});
