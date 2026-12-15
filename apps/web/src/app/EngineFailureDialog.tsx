// "The engine stopped" (SPEC-EDT-010 FR-29): when the engine client fails, a modal alert
// dialog opens over any screen with the error's message, its code and debug text under
// "Details", "Copy details" and "Reload". Neither Escape nor a click outside closes it.

import { AlertDialog, Button } from "@chromavel/ui";
import { useStore } from "zustand";

import { errorMessage, t } from "../i18n/messages";
import { copyDetails } from "./copyDetails";
import styles from "./screens/Screen.module.css";
import { useServices } from "./services";

export function EngineFailureDialog() {
  const { engine } = useServices();
  const failure = useStore(engine, (state) => (state.status === "failed" ? state.failure : null));
  if (failure === null) return null;
  const details = failure.debug === undefined ? failure.code : `${failure.code}\n${failure.debug}`;
  return (
    <AlertDialog
      isOpen
      title={t("engine.failed.title")}
      action={{
        label: t("recovery.reload"),
        onPress: () => {
          location.reload();
        },
      }}
      secondaryActions={
        <Button onPress={() => void copyDetails(details)}>{t("recovery.copy")}</Button>
      }
    >
      <p>{errorMessage(failure)}</p>
      <details className={styles.details}>
        <summary>{t("engine.failed.details")}</summary>
        <pre data-testid="engine-failure-detail">{details}</pre>
      </details>
    </AlertDialog>
  );
}
