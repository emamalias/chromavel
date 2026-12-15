// Messages between the main thread and the rendering-spike worker (M1.4). The spike is
// not part of the bridge protocol (SPEC-ENG-003): it has no document and is replaced by
// the renderer of M2.4, so its few messages are defined here rather than in Rust.

import type { RenderSpikeError, RenderSpikeInfo } from "#engine-wasm";

export type { RenderSpikeError, RenderSpikeInfo };

/** `auto` prefers WebGPU and falls back to WebGL2. */
export type SpikeBackend = "auto" | "webgpu" | "webgl2";
/** `unorm8` forces the 8-bit intermediate target that devices without float targets use (OQ-06). */
export type SpikeIntermediate = "auto" | "unorm8";

export interface SpikeSize {
  widthPx: number;
  heightPx: number;
  devicePixelRatio: number;
}

export type ToSpike =
  | ({
      kind: "start";
      canvas: OffscreenCanvas;
      backend: SpikeBackend;
      intermediate: SpikeIntermediate;
    } & SpikeSize)
  | ({ kind: "resize" } & SpikeSize)
  /** Simulates a device loss: destroys the WebGPU device or loses the WebGL2 context. */
  | { kind: "lose_device" }
  /** Renders the scene at `timeSeconds` offscreen and returns its pixels. */
  | { kind: "read_frame"; id: number; timeSeconds: number; widthPx: number; heightPx: number };

/** Frame timing over the last reporting interval. */
export interface SpikeStats {
  /** The canvas size the renderer was last given. */
  size: SpikeSize;
  frames: number;
  /** Mean time between presented frames. */
  meanFrameIntervalMs: number;
  /** Longest time between presented frames. */
  maxFrameIntervalMs: number;
  /** Mean CPU time of one `render` call (encoding and submission, not GPU time). */
  meanRenderMs: number;
}

export type FromSpike =
  /** The first frame was presented `firstFrameMs` after the worker received `start`. */
  | { kind: "started"; info: RenderSpikeInfo; firstFrameMs: number }
  | { kind: "stats"; stats: SpikeStats }
  | { kind: "device_lost"; detail: string }
  /** A new device renders again, `recoveryMs` after the loss was noticed. */
  | { kind: "recovered"; info: RenderSpikeInfo; recoveryMs: number }
  /** The renderer could not start or stopped for good. */
  | { kind: "failed"; error: RenderSpikeError }
  /** RGBA8 pixels, premultiplied, rows top to bottom. */
  | { kind: "frame"; id: number; pixels: Uint8Array<ArrayBuffer> }
  | { kind: "frame_failed"; id: number; error: RenderSpikeError };
