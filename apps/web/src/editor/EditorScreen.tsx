// The editor, `/edit/:projectId` (SPEC-EDT-010 FR-3). Any identifier shows the same empty
// editor until stored projects arrive (M3.11).

import { EngineStatus } from "../app/EngineStatus";
import styles from "../app/screens/Screen.module.css";
import { useServices } from "../app/services";
import { useScreen } from "../app/useScreen";
import { t } from "../i18n/messages";

export function EditorScreen() {
  const title = t("editor.untitled");
  const heading = useScreen(title);
  const { client } = useServices();
  return (
    <div className={styles.screen}>
      <header className={styles.header}>
        <h1 ref={heading} tabIndex={-1} className={styles.title}>
          {title}
        </h1>
      </header>
      <main className={styles.main} aria-label={t("editor.region.canvas")} />
      <footer className={styles.footer}>
        <EngineStatus client={client} />
      </footer>
    </div>
  );
}
