// The engine's status in a polite status region (SPEC-EDT-010 FR-14): "Starting the
// engine…", then "Engine {version} ready", or that it stopped or was shut down. The full
// engine information is in the About dialog; a failure opens the recovery dialog.

import { useStore } from "zustand";

import { t } from "../i18n/messages";
import { useServices } from "./services";

export function EngineStatus() {
  const { engine } = useServices();
  const { status, info } = useStore(engine);
  return (
    <p role="status" data-testid="engine-status">
      {status === "disposed"
        ? t("engine.disposed")
        : status === "failed"
          ? t("engine.failed")
          : info === null
            ? t("engine.starting")
            : t("engine.ready", { version: info.version })}
    </p>
  );
}
