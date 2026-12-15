// The start screen, `/` (SPEC-EDT-010 FR-1, FR-2): the empty state and "New design".
// Stored designs and the project list arrive with M3.11.

import { Button, Plus } from "@chromavel/ui";
import { useNavigate } from "@tanstack/react-router";

import { t } from "../../i18n/messages";
import { EngineStatus } from "../EngineStatus";
import { useServices } from "../services";
import { useScreen } from "../useScreen";
import styles from "./Screen.module.css";

export function StartScreen() {
  const heading = useScreen(null);
  const navigate = useNavigate();
  const { client } = useServices();
  const newDesign = () => {
    void navigate({ to: "/edit/$projectId", params: { projectId: crypto.randomUUID() } });
  };
  return (
    <div className={styles.screen}>
      <header className={styles.header}>
        <h1 ref={heading} tabIndex={-1} className={styles.title}>
          {t("app.title")}
        </h1>
      </header>
      <main className={styles.main} aria-labelledby="start-empty-title">
        <h2 id="start-empty-title" className={styles.heading}>
          {t("start.empty.title")}
        </h2>
        <p className={styles.text}>{t("start.empty.body")}</p>
        <Button variant="primary" onPress={newDesign}>
          <Plus aria-hidden size="1em" />
          {t("start.newDesign")}
        </Button>
      </main>
      <footer className={styles.footer}>
        <EngineStatus client={client} />
      </footer>
    </div>
  );
}
