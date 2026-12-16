// Entry of the compositor worker of `/dev/compositor` (SPEC-RND-001 T-13): the same
// WebAssembly module as the engine worker, driving its `CompositorHarness` on an
// `OffscreenCanvas` of its own, with the bundled fonts.
import init, { CompositorHarness } from "#engine-wasm";

import { serveCompositor } from "./compositor/serve";
import { BUNDLED_FONT_URLS, loadFont } from "./fonts";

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
    const harness = await CompositorHarness.create(new OffscreenCanvas(1, 1), backend);
    // Every bundled font, which scripts load by name (SPEC-TYP-001); a font that fails
    // to load leaves its text to the fallbacks, as in the editor.
    await Promise.all(
      Object.keys(BUNDLED_FONT_URLS).map(async (file) => {
        const reply = await loadFont(file);
        if (reply.type === "Font") harness.addFont(file, reply.bytes);
      }),
    );
    return harness;
  },
);
