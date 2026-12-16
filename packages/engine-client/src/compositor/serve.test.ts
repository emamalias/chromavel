import { describe, expect, it } from "vitest";

import type { FromCompositor, ToCompositor } from "./messages";
import { type Harness, serveCompositor } from "./serve";

const INFO = { backend: "webgl2", adapter: "test" };

function image() {
  return { width: 1, height: 1, rgba: new Uint8Array([1, 2, 3, 255]) };
}

/** A harness whose read-backs are ready on the second poll. */
function harness(): Harness {
  const pending = () => {
    let polls = 0;
    return { poll: () => (++polls < 2 ? undefined : image()) };
  };
  return {
    info: () => INFO,
    screen: pending,
    export: (script) => {
      if (script === "bad")
        throw Object.assign(new Error("bad"), { code: "script.invalid", debug: "bad" });
      return pending();
    },
  };
}

function serve(create: () => Promise<Harness>) {
  const posted: FromCompositor[] = [];
  let listener: ((event: MessageEvent<ToCompositor>) => void) | undefined;
  serveCompositor(
    {
      postMessage: (message) => posted.push(message),
      addEventListener: (_type, added) => {
        listener = added;
      },
      nextTask: () => Promise.resolve(),
    },
    create,
  );
  const send = (data: ToCompositor) => {
    listener?.({ data } as MessageEvent<ToCompositor>);
  };
  const settle = () => new Promise((resolve) => setTimeout(resolve, 0));
  return { posted, send, settle };
}

describe("serveCompositor", () => {
  it("starts, then answers draws in order with their images", async () => {
    const { posted, send, settle } = serve(() => Promise.resolve(harness()));
    send({ kind: "start", backend: "webgl2" });
    send({
      kind: "draw",
      id: 1,
      job: { kind: "screen", script: "{}", widthPx: 1, heightPx: 1, devicePixelRatio: 1 },
    });
    send({ kind: "draw", id: 2, job: { kind: "export", script: "{}", scale: 1 } });
    send({ kind: "draw", id: 3, job: { kind: "export", script: "bad", scale: 1 } });
    await settle();
    expect(posted).toEqual([
      { kind: "started", info: INFO },
      { kind: "image", id: 1, image: image() },
      { kind: "image", id: 2, image: image() },
      { kind: "draw_failed", id: 3, error: { code: "script.invalid", debug: "bad" } },
    ]);
  });

  it("reports a renderer that cannot start, and fails draws", async () => {
    const { posted, send, settle } = serve(() => Promise.reject(new Error("no adapter")));
    send({ kind: "start", backend: "webgpu" });
    send({ kind: "draw", id: 1, job: { kind: "export", script: "{}", scale: 1 } });
    await settle();
    expect(posted).toEqual([
      { kind: "failed", error: { code: "gpu.error", debug: "Error: no adapter" } },
      {
        kind: "draw_failed",
        id: 1,
        error: { code: "gpu.unavailable", debug: "the renderer did not start" },
      },
    ]);
  });
});
