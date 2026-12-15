// The English message catalog (frontend-architecture.md, "Internationalization").
// TODO(TD-23): replace with the message catalog mechanism of M1.5 (ICU message syntax,
// plural and select, more languages); this one only substitutes `{name}` placeholders.

import type { EngineError, ErrorParam } from "@chromavel/engine-client";

const en = {
  "app.title": "Chromavel",
  "engine.starting": "Starting the engine…",
  "engine.info":
    "Engine {version} (build {buildHash}), protocol {protocol}, graphics backend: {graphicsBackend}",
  "engine.failed.title": "The engine stopped",
  "engine.failed.details": "Details",
  "engine.disposed": "The engine was shut down.",
  "error.bridge.load_failed":
    "The engine could not be loaded. Check your connection and reload the page.",
  "error.bridge.protocol_mismatch":
    "This page and its engine are from different versions (engine {engine}, page {client}). Reload the page.",
  "error.bridge.session_poisoned": "The engine is no longer available. Reload the page.",
  "error.engine.panic": "The engine hit an internal error. Reload the page to continue.",
  "error.generic": "Something went wrong ({code}).",
  "error.gpu.error": "The graphics device reported an error. Reload the page to continue.",
  "error.gpu.device_lost": "The graphics device was lost and could not be recovered.",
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

export type MessageId = keyof typeof en;

/** The message `id` with each `{name}` replaced by `params[name]`. */
export function t(id: MessageId, params: Readonly<Record<string, ErrorParam>> = {}): string {
  return en[id].replace(/\{(\w+)\}/g, (placeholder, name: string) => {
    const value = params[name];
    return value === undefined ? placeholder : String(value);
  });
}

/** The localized message for an engine error code; unknown codes get the generic message. */
export function errorMessage(error: EngineError): string {
  const id = `error.${error.code}`;
  return isMessageId(id) ? t(id, error.params) : t("error.generic", { code: error.code });
}

function isMessageId(id: string): id is MessageId {
  return Object.hasOwn(en, id);
}
