// The home screen's list (SPEC-EDT-009 FR-10, FR-11, FR-55, FR-62, TR-5): the index's
// records, most recently modified first, reloaded when a project changes in this tab or
// another; the thumbnails as object URLs, revoked when their card goes or the picture
// changes.

import {
  type ProjectRecord,
  ProjectRequestError,
  type ProjectsClient,
} from "@chromavel/engine-client";
import { useEffect, useMemo, useRef, useState } from "react";

export type ProjectList =
  | { phase: "loading" }
  /** Storage cannot be used in this window (FR-11), or the index failed with `code`. */
  | { phase: "unavailable"; code: string }
  | { phase: "ready"; records: ProjectRecord[] };

export function useProjectList(
  projects: Pick<ProjectsClient, "list" | "onChanged"> | null,
): ProjectList {
  const [list, setList] = useState<ProjectList>(() =>
    projects === null
      ? { phase: "unavailable", code: "project.storage_unavailable" }
      : { phase: "loading" },
  );
  useEffect(() => {
    if (projects === null) return;
    let current = true;
    // A later load supersedes an earlier one still running.
    let serial = 0;
    const load = () => {
      serial += 1;
      const mine = serial;
      projects.list().then(
        (records) => {
          if (current && mine === serial) setList({ phase: "ready", records });
        },
        (error: unknown) => {
          if (!current || mine !== serial) return;
          const code = error instanceof ProjectRequestError ? error.code : "project.storage_failed";
          setList({ phase: "unavailable", code });
        },
      );
    };
    load();
    const stop = projects.onChanged(load);
    return () => {
      current = false;
      stop();
    };
  }, [projects]);
  return list;
}

/**
 * Object URLs of the records' thumbnails, by project ID (TR-5): one per picture, kept while
 * its card is listed with the same picture and revoked after.
 */
export function useThumbnailUrls(records: readonly ProjectRecord[]): ReadonlyMap<string, string> {
  // Records are read again on every change; a picture is the same while its time is.
  const cache = useRef(new Map<string, { at: string; url: string }>());
  const urls = useMemo(() => {
    const next = new Map<string, string>();
    for (const record of records) {
      if (record.thumbnail === null) continue;
      const at = record.thumbnailAt ?? "";
      let entry = cache.current.get(record.id);
      if (entry?.at !== at) {
        if (entry !== undefined) URL.revokeObjectURL(entry.url);
        entry = { at, url: URL.createObjectURL(record.thumbnail) };
        cache.current.set(record.id, entry);
      }
      next.set(record.id, entry.url);
    }
    return next;
  }, [records]);
  useEffect(() => {
    const kept = cache.current;
    for (const [id, entry] of kept) {
      if (urls.get(id) === entry.url) continue;
      URL.revokeObjectURL(entry.url);
      kept.delete(id);
    }
  }, [urls]);
  useEffect(() => {
    const kept = cache.current;
    return () => {
      for (const entry of kept.values()) URL.revokeObjectURL(entry.url);
      kept.clear();
    };
  }, []);
  return urls;
}
