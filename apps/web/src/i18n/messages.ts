// The application's message catalog (SPEC-EDT-010 FR-24): English source messages in ICU
// message syntax. Translations are added to `translations` as `{ "<locale>": { … } }`.
// Development routes keep their messages in `src/dev/messages.ts`.

import type { EngineError } from "@chromavel/engine-client";

import { type Catalog, catalogLocales, createTranslator } from "./catalog";

const en = {
  "app.title": "Chromavel",
  "app.documentTitle": "{screen} – Chromavel",
  "start.empty.title": "No designs yet",
  "start.empty.body": "Your designs will appear here. Start one to open the editor.",
  "start.newDesign": "New design",
  "editor.untitled": "Untitled design",
  "editor.region.canvas": "Canvas",
  "notFound.title": "Page not found",
  "notFound.body": "There is nothing at this address.",
  "notFound.home": "Go to the start screen",
  "toast.region": "Notifications",
  "toast.close": "Close",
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
} as const;

export type MessageId = keyof typeof en;

export const catalog: Catalog<MessageId> = { source: en };

/** The locales the application has messages for. */
export const locales = catalogLocales(catalog);

/** Formats an application message in the active locale. */
export const t = createTranslator(catalog);

/**
 * The localized message for an engine error: `error.<code>` with the error's parameters.
 * Unknown codes, and messages whose parameters the error lacks, get the generic message.
 */
export function errorMessage(error: EngineError): string {
  const id = `error.${error.code}`;
  if (isMessageId(id)) {
    try {
      return t(id, error.params);
    } catch {
      // A missing parameter; the code alone still identifies the error.
    }
  }
  return t("error.generic", { code: error.code });
}

function isMessageId(id: string): id is MessageId {
  return Object.hasOwn(en, id);
}
