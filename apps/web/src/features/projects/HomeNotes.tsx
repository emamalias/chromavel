// The home screen's notes above the list (SPEC-EDT-009 FR-11, FR-44, FR-46, section 8):
// designs cannot be stored in this window; browser storage is almost full; designs stored
// only in this browser, which may clear them; and the storage in use with the quota.

import type { ProjectRecord, ProjectsClient } from "@chromavel/engine-client";
import { TriangleAlert } from "@chromavel/ui";
import { useEffect, useState } from "react";

import { activeLocale } from "../../i18n/catalog";
import { projectErrorMessage, t } from "../../i18n/messages";
import styles from "./Home.module.css";

/** The share of the quota at which storage is nearly full (FR-44). */
export const NEARLY_FULL = 0.9;

export type Estimate = Awaited<ReturnType<ProjectsClient["estimate"]>>;

/**
 * The browser's estimate, read when the screen opens and after a project changed (FR-44):
 * `undefined` until the first answer, `null` when there is none.
 */
export function useStorageEstimate(
  projects: Pick<ProjectsClient, "estimate" | "onChanged"> | null,
): Estimate | null | undefined {
  const [estimate, setEstimate] = useState<Estimate | null | undefined>(
    projects === null ? null : undefined,
  );
  useEffect(() => {
    if (projects === null) return;
    let current = true;
    const read = () => {
      projects.estimate().then(
        (value) => {
          if (current) setEstimate(value);
        },
        () => {
          if (current) setEstimate((known) => known ?? null);
        },
      );
    };
    read();
    const stop = projects.onChanged(read);
    return () => {
      current = false;
      stop();
    };
  }, [projects]);
  return estimate;
}

const BYTE_UNITS = ["byte", "kilobyte", "megabyte", "gigabyte", "terabyte"] as const;

/** `bytes` in the largest unit below it, such as "12 MB" (FR-46). */
export function formatBytes(bytes: number): string {
  let value = bytes;
  let unit = 0;
  while (value >= 1000 && unit < BYTE_UNITS.length - 1) {
    value /= 1000;
    unit += 1;
  }
  return new Intl.NumberFormat(activeLocale(), {
    style: "unit",
    unit: BYTE_UNITS[unit],
    unitDisplay: "short",
    maximumFractionDigits: value < 10 && unit > 0 ? 1 : 0,
  }).format(value);
}

export interface HomeNotesProps {
  /** The index's failure code when storage cannot be used (FR-11). */
  unavailable: string | null;
  records: readonly ProjectRecord[];
  estimate: Estimate | null;
}

export function HomeNotes({ unavailable, records, estimate }: HomeNotesProps) {
  if (unavailable !== null) {
    return (
      <div role="alert" className={styles.note}>
        <TriangleAlert aria-hidden size="1em" />
        <p>
          {projectErrorMessage(unavailable)} {t("home.unavailable.body")}
        </p>
      </div>
    );
  }
  const nearlyFull =
    estimate !== null && estimate.quota > 0 && estimate.usage / estimate.quota >= NEARLY_FULL;
  const onlyHere = records.filter((record) => !record.exported).length;
  return (
    <>
      {nearlyFull && (
        <div role="status" className={styles.note}>
          <TriangleAlert aria-hidden size="1em" />
          <p>{t("project.nearlyFull")}</p>
        </div>
      )}
      {estimate !== null && !estimate.persisted && onlyHere > 0 && (
        <p className={styles.notice}>{t("home.notBackup", { count: onlyHere })}</p>
      )}
      {estimate !== null && estimate.quota > 0 && (
        <p className={styles.usage}>
          {t("home.usage", {
            usage: formatBytes(estimate.usage),
            quota: formatBytes(estimate.quota),
          })}
        </p>
      )}
    </>
  );
}
