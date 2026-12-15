// Shows the engine's status and the information from `GetEngineInfo` (SPEC-ENG-003
// section 8, M1.3), read from the engine store. The status bar's wording (SPEC-EDT-010
// FR-14) and the recovery dialog (FR-29) replace this with steps 7 and 8.

import { useStore } from "zustand";

import { errorMessage, t } from "../i18n/messages";
import { useServices } from "./services";

export function EngineStatus() {
  const { engine } = useServices();
  const { status, info, failure } = useStore(engine);
  if (status === "failed" && failure !== null) {
    return (
      <section role="alert" aria-labelledby="engine-failed-title">
        <h2 id="engine-failed-title">{t("engine.failed.title")}</h2>
        <p>{errorMessage(failure)}</p>
        {failure.debug !== undefined && (
          <details>
            <summary>{t("engine.failed.details")}</summary>
            <pre data-testid="engine-failure-detail">{failure.debug}</pre>
          </details>
        )}
      </section>
    );
  }
  return (
    <p role="status" data-testid="engine-status">
      {status === "disposed"
        ? t("engine.disposed")
        : info === null
          ? t("engine.starting")
          : t("engine.info", { ...info })}
    </p>
  );
}
