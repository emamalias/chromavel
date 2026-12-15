// The unsupported-device check (SPEC-EDT-010 FR-30), run on the main thread before the
// engine starts. `navigator.gpu` being present does not prove that an adapter exists; the
// engine requests one and reports `gpu.unavailable` once it renders (M2.4).

export type Capability = "worker" | "webassembly" | "offscreenCanvas" | "graphics";

/** The parts of the browser the check reads; `window` provides them. */
export interface SupportEnvironment {
  Worker?: unknown;
  WebAssembly?: unknown;
  OffscreenCanvas?: unknown;
  HTMLCanvasElement?: { prototype: object };
  navigator: { gpu?: unknown };
  document: Pick<Document, "createElement">;
}

/** The capabilities the browser lacks, in the order the screen lists them. */
export function checkSupport(env: SupportEnvironment): Capability[] {
  const missing: Capability[] = [];
  if (typeof env.Worker !== "function") missing.push("worker");
  if (typeof env.WebAssembly !== "object" || env.WebAssembly === null) missing.push("webassembly");
  if (
    typeof env.OffscreenCanvas !== "function" ||
    env.HTMLCanvasElement === undefined ||
    !("transferControlToOffscreen" in env.HTMLCanvasElement.prototype)
  ) {
    missing.push("offscreenCanvas");
  }
  if (env.navigator.gpu === undefined && !hasWebGl2(env.document)) missing.push("graphics");
  return missing;
}

function hasWebGl2(document: Pick<Document, "createElement">): boolean {
  try {
    const context = document.createElement("canvas").getContext("webgl2");
    if (context === null) return false;
    // Release the probe at once so that it does not count against the context limit.
    context.getExtension("WEBGL_lose_context")?.loseContext();
    return true;
  } catch {
    return false;
  }
}
