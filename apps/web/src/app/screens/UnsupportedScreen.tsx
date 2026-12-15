// The unsupported-device screen (SPEC-EDT-010 FR-30, section 8): what the browser lacks,
// in plain language, and which browsers are supported. The engine is not started.

import { Region } from "@chromavel/ui";

import { t } from "../../i18n/messages";
import type { Capability } from "../support";
import { useScreen } from "../useScreen";
import styles from "./Screen.module.css";

export function UnsupportedScreen({ missing }: { missing: Capability[] }) {
  const title = t("unsupported.title");
  useScreen(title);
  return (
    <div className={styles.screen}>
      <Region role="main" label={title} className={styles.main}>
        <h1 className={styles.heading}>{title}</h1>
        <p className={styles.text}>{t("unsupported.intro")}</p>
        <ul className={styles.list}>
          {missing.map((capability) => (
            <li key={capability}>{t(`unsupported.${capability}`)}</li>
          ))}
        </ul>
        <p className={styles.text}>{t("unsupported.browsers")}</p>
      </Region>
    </div>
  );
}
