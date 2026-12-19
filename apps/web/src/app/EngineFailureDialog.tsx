// "The engine stopped" (SPEC-EDT-010 FR-29): when the engine client fails, a modal alert
// dialog opens over any screen with the error's message, its code and debug text under
// "Details", "Copy details" and "Reload". Neither Escape nor a click outside closes it.
// While a design is open it also says when the design was last saved (SPEC-EDT-009 FR-69).

import { AlertDialog, Button } from "@chromavel/ui";
import { useSyncExternalStore } from "react";
import { useStore } from "zustand";
import { createStore } from "zustand/vanilla";

import {
  currentSession,
  type SessionState,
  subscribeCurrentSession,
} from "../editor/project-session";
import { activeLocale } from "../i18n/catalog";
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
      <LastSaved />
      <details className={styles.details}>
        <summary>{t("engine.failed.details")}</summary>
        <pre data-testid="engine-failure-detail">{details}</pre>
      </details>
    </AlertDialog>
  );
}

const NO_SESSION = createStore<Pick<SessionState, "view" | "lastSaved">>(() => ({
  view: { phase: "loading" },
  lastSaved: null,
}));

/** FR-69: when the open design was last saved, or that it never was. */
function LastSaved() {
  const session = useSyncExternalStore(subscribeCurrentSession, currentSession);
  const store = session?.store ?? NO_SESSION;
  const open = useStore(store, (state) => state.view.phase === "open");
  const lastSaved = useStore(store, (state) => state.lastSaved);
  if (!open) return null;
  if (lastSaved === null) return <p>{t("engine.failed.neverSaved")}</p>;
  const date = new Date(lastSaved);
  const today = date.toDateString() === new Date().toDateString();
  const time = new Intl.DateTimeFormat(
    activeLocale(),
    today ? { timeStyle: "short" } : { dateStyle: "medium", timeStyle: "short" },
  ).format(date);
  return <p>{t("engine.failed.lastSaved", { time })}</p>;
}
