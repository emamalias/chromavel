// The editor's screens for a project it cannot show (SPEC-EDT-009 FR-22, FR-23, FR-37,
// section 8), in the layout of SPEC-EDT-010's not-found screen: "Design not found", "This
// design can't be opened" with the reason and "Download the stored data", and "This design
// is open in another tab" with "Open here".

import { Button, Region } from "@chromavel/ui";
import { Link } from "@tanstack/react-router";

import styles from "../app/screens/Screen.module.css";
import { useScreen } from "../app/useScreen";
import { projectErrorMessage, t } from "../i18n/messages";
import type { CannotOpen } from "./project-session";

export function DesignNotFoundScreen() {
  const title = t("project.notFound.title");
  const heading = useScreen(title);
  return (
    <div className={styles.screen}>
      <Region role="main" label={title} className={styles.main}>
        <h1 ref={heading} tabIndex={-1} className={styles.heading}>
          {title}
        </h1>
        <p className={styles.text}>{t("project.notFound.body")}</p>
        <Link to="/">{t("project.home")}</Link>
      </Region>
    </div>
  );
}

/** FR-37: another tab holds the project's lock; "Open here" takes it (FR-38). */
export function OpenElsewhereScreen({ openHere }: { openHere: () => void }) {
  const title = t("project.elsewhere.title");
  const heading = useScreen(title);
  return (
    <div className={styles.screen}>
      <Region role="main" label={title} className={styles.main}>
        <h1 ref={heading} tabIndex={-1} className={styles.heading}>
          {title}
        </h1>
        <p className={styles.text}>{t("project.elsewhere.body")}</p>
        <Button variant="primary" onPress={openHere}>
          {t("project.openHere")}
        </Button>
        <Link to="/">{t("project.home")}</Link>
      </Region>
    </div>
  );
}

export interface CannotOpenScreenProps {
  problem: CannotOpen;
  /** Downloads the stored `document.json`; absent when there is none. */
  download?: () => void;
}

export function CannotOpenScreen({ problem, download }: CannotOpenScreenProps) {
  const title = t("project.cannotOpen.title");
  const heading = useScreen(title);
  return (
    <div className={styles.screen}>
      <Region role="main" label={title} className={styles.main}>
        <h1 ref={heading} tabIndex={-1} className={styles.heading}>
          {title}
        </h1>
        <p className={styles.text}>{reason(problem)}</p>
        <p className={styles.text}>{t("project.cannotOpen.unchanged")}</p>
        {download !== undefined && (
          <Button onPress={download}>{t("project.cannotOpen.download")}</Button>
        )}
        <Link to="/">{t("project.home")}</Link>
      </Region>
    </div>
  );
}

function reason(problem: CannotOpen): string {
  switch (problem.reason) {
    case "tooNew":
      return t("project.cannotOpen.tooNew", {
        fileVersion: problem.fileVersion,
        supportedVersion: problem.supportedVersion,
      });
    case "damaged":
      return t("project.cannotOpen.damaged");
    case "storage":
      return projectErrorMessage(problem.code);
  }
}

/** Hands `bytes` to the browser as a download named `name`. */
export function downloadBytes(bytes: Uint8Array, name: string, type: string): void {
  const url = URL.createObjectURL(new Blob([bytes as Uint8Array<ArrayBuffer>], { type }));
  const link = document.createElement("a");
  link.href = url;
  link.download = name;
  document.body.append(link);
  link.click();
  link.remove();
  // Long enough for the browser to have read it.
  setTimeout(() => {
    URL.revokeObjectURL(url);
  }, 60_000);
}
