// SPEC-EDT-010 T-8: checkSupport with each capability removed, and with neither WebGPU nor
// WebGL2.
import { expect, test, vi } from "vitest";

import { checkSupport, type SupportEnvironment } from "./support";

/** A document whose canvases answer `getContext` with `getContext`. */
function probe(getContext: () => unknown): SupportEnvironment["document"] {
  return { createElement: () => ({ getContext }) } as unknown as SupportEnvironment["document"];
}

function environment(overrides: Partial<SupportEnvironment> = {}, webgl2 = true) {
  const loseContext = vi.fn();
  const context = { getExtension: () => ({ loseContext }) };
  const env: SupportEnvironment = {
    Worker: vi.fn(),
    WebAssembly: {},
    OffscreenCanvas: vi.fn(),
    HTMLCanvasElement: { prototype: { transferControlToOffscreen: () => undefined } },
    navigator: {},
    document: probe(() => (webgl2 ? context : null)),
    ...overrides,
  };
  return { env, loseContext };
}

test("t8 a capable browser lacks nothing, and the WebGL2 probe is released", () => {
  const { env, loseContext } = environment();
  expect(checkSupport(env)).toEqual([]);
  expect(loseContext).toHaveBeenCalledOnce();
});

test("t8 each missing capability is reported", () => {
  expect(checkSupport(environment({ Worker: undefined }).env)).toEqual(["worker"]);
  expect(checkSupport(environment({ WebAssembly: undefined }).env)).toEqual(["webassembly"]);
  expect(checkSupport(environment({ OffscreenCanvas: undefined }).env)).toEqual([
    "offscreenCanvas",
  ]);
  expect(checkSupport(environment({ HTMLCanvasElement: { prototype: {} } }).env)).toEqual([
    "offscreenCanvas",
  ]);
});

test("t8 graphics: WebGPU alone or WebGL2 alone is enough; neither is reported", () => {
  expect(checkSupport(environment({ navigator: { gpu: {} } }, false).env)).toEqual([]);
  expect(checkSupport(environment({}, true).env)).toEqual([]);
  expect(checkSupport(environment({}, false).env)).toEqual(["graphics"]);
  const throwing = environment({
    document: probe(() => {
      throw new Error("blocked");
    }),
  });
  expect(checkSupport(throwing.env)).toEqual(["graphics"]);
});

test("t8 everything missing is listed in order", () => {
  const { env } = environment(
    { Worker: undefined, WebAssembly: undefined, OffscreenCanvas: undefined },
    false,
  );
  expect(checkSupport(env)).toEqual(["worker", "webassembly", "offscreenCanvas", "graphics"]);
});
