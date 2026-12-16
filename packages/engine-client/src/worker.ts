// Entry of the engine's module worker (SPEC-ENG-003 section 5). `#engine-wasm` is the
// release build of `chromavel-wasm`; the test-hooks build of `apps/web` aliases it to
// the test-hooks build (SPEC-ENG-003, "M1.3 subset").
import init, { EngineBridge, setPanicReporter } from "#engine-wasm";

import { serveEngine } from "./engine-worker";

serveEngine(
  {
    postMessage: (message, transfer = []) => {
      self.postMessage(message, { transfer });
    },
    addEventListener: (type, listener) => {
      self.addEventListener(type, listener);
    },
  },
  async () => {
    // Streaming instantiation of the module next to the glue code (TR-7).
    await init();
    return { createBridge: () => new EngineBridge(), setPanicReporter };
  },
);
