// The Chromavel mark and wordmark: a ring of four colour segments beside the product name.
// The ring is decorative; the name is text from the catalog.

import { t } from "../i18n/messages";
import styles from "./BrandMark.module.css";

const SEGMENTS = [styles.segment1, styles.segment2, styles.segment3, styles.segment4];

export function BrandMark({ wordmark = true }: { wordmark?: boolean }) {
  return (
    <span className={styles.brand}>
      <svg className={styles.mark} viewBox="0 0 24 24" aria-hidden focusable="false">
        {SEGMENTS.map((segment, index) => (
          <circle
            key={segment}
            className={segment}
            cx="12"
            cy="12"
            r="8"
            pathLength="100"
            strokeDasharray="21 79"
            strokeDashoffset={-25 * index - 2}
          />
        ))}
      </svg>
      {wordmark && <span className={styles.wordmark}>{t("app.title")}</span>}
    </span>
  );
}
