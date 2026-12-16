import { describe, expect, it } from "vitest";

import { CompositorClient, CompositorError, type CompositorWorker } from "./client";
import type { FromCompositor, ToCompositor } from "./messages";

/** A worker that answers through `reply`. */
function fakeWorker(
  reply: (message: ToCompositor) => FromCompositor | undefined,
): CompositorWorker {
  const target = new EventTarget();
  const worker = {
    addEventListener: target.addEventListener.bind(target),
    postMessage: (message: ToCompositor) => {
      const answer = reply(message);
      if (answer !== undefined) {
        queueMicrotask(() => target.dispatchEvent(new MessageEvent("message", { data: answer })));
      }
    },
  };
  return worker;
}

const INFO = { backend: "webgl2", adapter: "test" };

describe("CompositorClient", () => {
  it("starts and draws", async () => {
    const image = { width: 1, height: 1, rgba: new Uint8Array(4) };
    const worker = fakeWorker((message) => {
      if (message.kind === "start") return { kind: "started", info: INFO };
      if (message.job.kind === "export") return { kind: "image", id: message.id, image };
      return {
        kind: "draw_failed",
        id: message.id,
        error: { code: "script.invalid", debug: "no view" },
      };
    });
    const client = await CompositorClient.start("auto", worker);
    expect(client.info).toEqual(INFO);
    await expect(client.draw({ kind: "export", script: "{}", scale: 1 })).resolves.toBe(image);
    await expect(
      client.draw({
        kind: "screen",
        script: "{}",
        widthPx: 1,
        heightPx: 1,
        devicePixelRatio: 1,
      }),
    ).rejects.toEqual(new CompositorError("script.invalid", "no view"));
  });

  it("rejects when the renderer cannot start", async () => {
    const worker = fakeWorker(() => ({
      kind: "failed",
      error: { code: "gpu.unavailable", debug: "no adapter" },
    }));
    await expect(CompositorClient.start("webgpu", worker)).rejects.toThrow(
      "gpu.unavailable: no adapter",
    );
  });
});
