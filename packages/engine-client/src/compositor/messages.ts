// Messages between the main thread and the compositor worker of `/dev/compositor`
// (SPEC-RND-001 T-13): the golden scenes drawn by the compositor in the browser. Like the
// rendering spike, this runs beside the bridge until the editor canvas renders through
// the session (M3.1), so its few messages are defined here rather than in Rust.

import type { CompositorImage, CompositorInfo, RenderSpikeError } from "#engine-wasm";

export type { CompositorImage, CompositorInfo };

/** `auto` prefers WebGPU and falls back to WebGL2. */
export type CompositorBackend = "auto" | "webgpu" | "webgl2";

/** What to draw: a command script (JSON) in screen mode at a size, or exported at a scale. */
export type CompositorJob =
  | {
      kind: "screen";
      script: string;
      widthPx: number;
      heightPx: number;
      devicePixelRatio: number;
    }
  | { kind: "export"; script: string; scale: number };

export type ToCompositor =
  { kind: "start"; backend: CompositorBackend } | { kind: "draw"; id: number; job: CompositorJob };

export type FromCompositor =
  | { kind: "started"; info: CompositorInfo }
  /** The renderer could not start. */
  | { kind: "failed"; error: RenderSpikeError }
  | { kind: "image"; id: number; image: CompositorImage }
  | { kind: "draw_failed"; id: number; error: RenderSpikeError };
