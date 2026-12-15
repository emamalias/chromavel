// A region's error boundary (SPEC-EDT-010 FR-28): after a render error, the region shows a
// message and "Try again" instead of its content; the other regions keep working. An error
// in this fallback reaches the screen's boundary (FR-27).

import { Button } from "@chromavel/ui";
import type { ReactNode } from "react";

import { t } from "../i18n/messages";
import { ErrorBoundary } from "./ErrorBoundary";
import styles from "./screens/Screen.module.css";

export function RegionBoundary({ children }: { children: ReactNode }) {
  return (
    <ErrorBoundary
      fallback={(_error, reset) => (
        <div className={styles.regionError}>
          <p>{t("region.error")}</p>
          <Button onPress={reset}>{t("region.retry")}</Button>
        </div>
      )}
    >
      {children}
    </ErrorBoundary>
  );
}
