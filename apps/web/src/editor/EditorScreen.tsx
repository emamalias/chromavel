// The editor, `/edit/:projectId` (SPEC-EDT-010 FR-3). Any identifier shows the same empty
// editor until stored projects arrive (M3.11).

import { EngineStatus } from "../app/EngineStatus";
import { MenuBar } from "../app/MenuBar";
import styles from "../app/screens/Screen.module.css";
import { useScreen } from "../app/useScreen";
import { appMenus } from "../commands/app-commands";
import { useCommandContext } from "../commands/useCommands";
import { t } from "../i18n/messages";

export function EditorScreen() {
  const title = t("editor.untitled");
  const heading = useScreen(title);
  const ctx = useCommandContext("editor");
  return (
    <div className={styles.screen}>
      <header className={styles.header}>
        <MenuBar menus={appMenus} ctx={ctx} />
        <h1 ref={heading} tabIndex={-1} className={styles.title}>
          {title}
        </h1>
      </header>
      <main className={styles.main} aria-label={t("editor.region.canvas")} />
      <footer className={styles.footer}>
        <EngineStatus />
      </footer>
    </div>
  );
}
