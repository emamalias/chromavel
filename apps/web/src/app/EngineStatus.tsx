// Shows the engine's status and the information from `GetEngineInfo` (SPEC-ENG-003
// section 8, M1.3). The full-screen recovery dialog arrives with M1.5.

import type { EngineClient, EngineInfo } from "@chromavel/engine-client";
import { useEffect, useState, useSyncExternalStore } from "react";

import { errorMessage, t } from "../i18n/messages";

export function EngineStatus({ client }: { client: EngineClient }) {
  const status = useSyncExternalStore(
    (onChange) => client.onStatusChange(onChange),
    () => client.status,
  );
  const [info, setInfo] = useState<EngineInfo | null>(null);

  useEffect(() => {
    let current = true;
    // A rejection means the client failed; `status` reports that.
    client.query({ type: "GetEngineInfo" }).then(
      (result) => {
        if (current) setInfo(result);
      },
      () => undefined,
    );
    return () => {
      current = false;
    };
  }, [client]);

  const failure = client.failure;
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
