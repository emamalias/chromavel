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
