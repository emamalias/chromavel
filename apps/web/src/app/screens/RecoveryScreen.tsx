// The recovery screen (SPEC-EDT-010 FR-27): replaces the screen after a render error
// outside the regions, with an explanation, "Reload" and the copyable details.

import { Button, Region } from "@chromavel/ui";

import { t } from "../../i18n/messages";
import { copyDetails } from "../copyDetails";
import { errorDetails } from "../ErrorBoundary";
import { useScreen } from "../useScreen";
import styles from "./Screen.module.css";

export function RecoveryScreen({ error }: { error: unknown }) {
  const title = t("recovery.title");
  useScreen(title);
  const details = errorDetails(error);
  return (
    <div className={styles.screen}>
      <Region role="main" label={title} className={styles.main}>
        <h1 className={styles.heading}>{title}</h1>
        <p className={styles.text}>{t("recovery.body")}</p>
        <div className={styles.actions}>
          <Button onPress={() => void copyDetails(details)}>{t("recovery.copy")}</Button>
          {/* The way out has initial focus (section 8). */}
          <Button
            variant="primary"
            // eslint-disable-next-line jsx-a11y/no-autofocus
            autoFocus
            onPress={() => {
              location.reload();
            }}
          >
            {t("recovery.reload")}
          </Button>
        </div>
        <details className={styles.details}>
          <summary>{t("recovery.details")}</summary>
          <pre>{details}</pre>
        </details>
      </Region>
    </div>
  );
}
