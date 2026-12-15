// The start screen, `/` (SPEC-EDT-010 FR-1, FR-2): the empty state and "New design".
// Stored designs and the project list arrive with M3.11.

import { Button, Plus } from "@chromavel/ui";

import { appMenus } from "../../commands/app-commands";
import { useCommandContext } from "../../commands/useCommands";
import { t } from "../../i18n/messages";
import { EngineStatus } from "../EngineStatus";
import { MenuBar } from "../MenuBar";
import { useScreen } from "../useScreen";
import styles from "./Screen.module.css";

export function StartScreen() {
  const heading = useScreen(null);
  const ctx = useCommandContext("app");
  return (
    <div className={styles.screen}>
      <header className={styles.header}>
        <h1 ref={heading} tabIndex={-1} className={styles.title}>
          {t("app.title")}
        </h1>
        <MenuBar menus={appMenus} ctx={ctx} />
      </header>
      <main className={styles.main} aria-labelledby="start-empty-title">
        <h2 id="start-empty-title" className={styles.heading}>
          {t("start.empty.title")}
        </h2>
        <p className={styles.text}>{t("start.empty.body")}</p>
        <Button
          variant="primary"
          onPress={() => ctx.services.commands.runCommand("file.newDesign", ctx)}
        >
          <Plus aria-hidden size="1em" />
          {t("start.newDesign")}
        </Button>
      </main>
      <footer className={styles.footer}>
        <EngineStatus />
      </footer>
    </div>
  );
}
