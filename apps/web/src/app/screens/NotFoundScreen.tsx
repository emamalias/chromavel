// The not-found screen (SPEC-EDT-010 FR-4): any path without a route, and in production
// builds the development routes.

import { Region } from "@chromavel/ui";
import { Link } from "@tanstack/react-router";

import { t } from "../../i18n/messages";
import { useScreen } from "../useScreen";
import styles from "./Screen.module.css";

export function NotFoundScreen() {
  const title = t("notFound.title");
  const heading = useScreen(title);
  return (
    <div className={styles.screen}>
      <Region role="main" label={title} className={styles.main}>
        <h1 ref={heading} tabIndex={-1} className={styles.heading}>
          {title}
        </h1>
        <p className={styles.text}>{t("notFound.body")}</p>
        <Link to="/">{t("notFound.home")}</Link>
      </Region>
    </div>
  );
}
