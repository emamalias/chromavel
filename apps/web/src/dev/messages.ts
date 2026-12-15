// Messages of the development routes (SPEC-EDT-010 section 5): kept out of the
// application catalog so that production builds do not carry them.

import { type Catalog, createTranslator } from "../i18n/catalog";

const en = {
  "spike.title": "Rendering spike",
  "spike.options": "Renderer options",
  "spike.backend.auto": "Automatic backend",
  "spike.backend.webgpu": "Force WebGPU",
  "spike.backend.webgl2": "Force WebGL2",
  "spike.intermediate.unorm8": "Force 8-bit intermediate target",
  "spike.canvas": "Test scene: six rotating, semi-transparent textured squares",
  "spike.status.starting": "Starting the renderer…",
  "spike.status.running": "Rendering.",
  "spike.status.recovering": "The graphics device was lost. Recovering…",
  "spike.status.failed": "The renderer stopped.",
  "spike.unsupported.title": "This device cannot run Chromavel",
  "spike.unsupported.body":
    "Chromavel needs WebGPU or WebGL2 graphics, which this browser or device does not provide. Try another browser, or turn on hardware acceleration in the browser's settings.",
  "spike.details": "Details",
  "spike.loseDevice": "Simulate device loss",
  "spike.fact.backend": "Backend",
  "spike.fact.adapter": "Adapter",
  "spike.fact.surfaceFormat": "Surface format",
  "spike.fact.intermediateFormat": "Intermediate format",
  "spike.fact.float16": "16-bit float targets",
  "spike.fact.maxTexture": "Maximum texture size",
  "spike.fact.canvasSize": "Canvas size",
  "spike.fact.firstFrame": "First frame",
  "spike.fact.frameRate": "Frames per second",
  "spike.fact.maxFrameInterval": "Longest frame interval",
  "spike.fact.renderTime": "CPU time per frame",
  "spike.fact.recoveries": "Device losses",
  "spike.fact.lastRecovery": "Last recovery",
  "spike.recoveries": "{losses} lost, {recoveries} recovered",
  "spike.ms": "{value} ms",
  "spike.canvasSize": "{width} × {height} device pixels, device-pixel ratio {ratio}",
  "spike.yes": "Yes",
  "spike.no": "No",
} as const;

export type DevMessageId = keyof typeof en;

export const devCatalog: Catalog<DevMessageId> = { source: en };

/** Formats a development-route message in the active locale. */
export const t = createTranslator(devCatalog);
