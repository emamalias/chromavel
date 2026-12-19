// The start screen, `/` (SPEC-EDT-010 FR-1, FR-2): the empty state and "New design".
// "Open file…" imports project files (SPEC-EDT-009 FR-51); the list comes with step 14.

import { Button, FolderOpen, Plus, Region } from "@chromavel/ui";

import { appMenus } from "../../commands/app-commands";
import { useCommandContext } from "../../commands/useCommands";
import { t } from "../../i18n/messages";
import { BrandMark } from "../BrandMark";
import { EngineStatus } from "../EngineStatus";
import { MenuBar } from "../MenuBar";
import { useScreen } from "../useScreen";
import styles from "./Screen.module.css";

export function StartScreen() {
  const heading = useScreen(null);
  const ctx = useCommandContext("app");
  return (
    <div className={styles.screen}>
      <Region role="banner" label={t("region.menuBar")} scheme="dark" className={styles.header}>
        <h1 ref={heading} tabIndex={-1} className={styles.title}>
          <BrandMark wordmark={false} />
          {t("app.title")}
        </h1>
        <MenuBar menus={appMenus} ctx={ctx} />
      </Region>
      <Region role="main" label={t("region.start")} className={styles.main}>
        <h2 className={styles.heading}>{t("start.empty.title")}</h2>
        <p className={styles.text}>{t("start.empty.body")}</p>
        <Button
          variant="primary"
          onPress={() => ctx.services.commands.runCommand("file.newDesign", ctx)}
        >
          <Plus aria-hidden size="1em" />
          {t("start.newDesign")}
        </Button>
        <Button onPress={() => ctx.services.commands.runCommand("file.openFile", ctx)}>
          <FolderOpen aria-hidden size="1em" />
          {t("command.file.openFile")}
        </Button>
      </Region>
      <Region role="contentinfo" label={t("region.statusBar")} className={styles.footer}>
        <EngineStatus />
      </Region>
    </div>
  );
}
