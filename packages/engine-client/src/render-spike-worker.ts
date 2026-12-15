// Entry of the rendering-spike worker (M1.4): the same WebAssembly module as the
// engine worker, driven through the spike's `RenderSpike` class instead of the bridge.
import init, { RenderSpike, setPanicReporter } from "#engine-wasm";

import { serveRenderSpike } from "./render-spike/serve";

/** Frame interval where a worker has no `requestAnimationFrame`. */
const FALLBACK_FRAME_INTERVAL_MS = 16;

serveRenderSpike(
  {
    postMessage: (message, transfer = []) => {
      // `{ transfer }` suits both the window and the worker signature of `postMessage`.
      self.postMessage(message, { transfer });
    },
    addEventListener: (type, listener) => {
      self.addEventListener(type, listener);
    },
    // Workers have `requestAnimationFrame` in Chrome, Firefox and Safari 16.4+.
    requestFrame: (callback) =>
      "requestAnimationFrame" in self
        ? requestAnimationFrame(callback)
        : setTimeout(callback, FALLBACK_FRAME_INTERVAL_MS),
    nextTask: () =>
      new Promise((resolve) => {
        setTimeout(resolve, 0);
      }),
    now: () => performance.now(),
  },
  async () => {
    await init();
    let panicMessage: string | undefined;
    setPanicReporter((message) => {
      panicMessage = message;
    });
    return {
      create: (canvas, backend, intermediate, widthPx, heightPx, devicePixelRatio) =>
        RenderSpike.create(canvas, backend, intermediate, widthPx, heightPx, devicePixelRatio),
      panicMessage: () => panicMessage,
    };
  },
);
