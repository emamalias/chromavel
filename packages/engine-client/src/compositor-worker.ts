// Entry of the compositor worker of `/dev/compositor` (SPEC-RND-001 T-13): the same
// WebAssembly module as the engine worker, driving its `CompositorHarness` on an
// `OffscreenCanvas` of its own.
import init, { CompositorHarness } from "#engine-wasm";

import { serveCompositor } from "./compositor/serve";

serveCompositor(
  {
    postMessage: (message, transfer = []) => {
      self.postMessage(message, { transfer });
    },
    addEventListener: (type, listener) => {
      self.addEventListener(type, listener);
    },
    nextTask: () =>
      new Promise((resolve) => {
        setTimeout(resolve, 0);
      }),
  },
  async (backend) => {
    await init();
    return CompositorHarness.create(new OffscreenCanvas(1, 1), backend);
  },
);
