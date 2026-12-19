// The home screen's rules (SPEC-EDT-009 FR-41, FR-45, FR-55, FR-58 – FR-60): design names,
// the name of a copy, the refusal of a change to a project another tab has open, the
// request for persistent storage, and the cards' relative times.

import { ProjectRequestError } from "@chromavel/engine-client";

import { type LockManagerLike, ProjectLock } from "../../editor/project-lock";
import { activeLocale } from "../../i18n/catalog";
import { t } from "../../i18n/messages";

/** The longest design name, in characters (FR-13). */
export const NAME_MAX = 200;

/** The characters of `text` as the engine counts them: code points (FR-13). */
function codePoints(text: string): string[] {
  return Array.from(text);
}

/** `name` trimmed, or `null` when it is empty or longer than {@link NAME_MAX} (FR-13). */
export function validName(name: string): string | null {
  const trimmed = name.trim();
  return trimmed.length === 0 || codePoints(trimmed).length > NAME_MAX ? null : trimmed;
}

/** "{name} copy" (FR-59), shortening the name so that the result stays a valid name. */
export function copyName(name: string): string {
  const full = t("home.copyName", { name });
  const extra = codePoints(full).length - NAME_MAX;
  if (extra <= 0) return full;
  const characters = codePoints(name);
  return t("home.copyName", { name: characters.slice(0, characters.length - extra).join("") });
}

/**
 * Runs `action` while holding the lock of project `id`, so that no editor opens it meanwhile;
 * refused with `project.locked` while another tab holds it (FR-41). Without Web Locks the
 * save sequence alone guards (FR-40).
 */
export async function whileUnlocked<T>(
  locks: LockManagerLike | null,
  id: string,
  action: () => Promise<T>,
): Promise<T> {
  if (locks === null) return action();
  const lock = await ProjectLock.request(locks, id, "ifAvailable");
  if (lock === null) throw new ProjectRequestError({ code: "project.locked" });
  try {
    return await action();
  } finally {
    lock.release();
  }
}

export interface StorageManagerLike {
  persisted(): Promise<boolean>;
  persist(): Promise<boolean>;
}

/**
 * FR-45: asks for persistent storage in the action that creates or imports a project, when
 * it is not persistent yet, without waiting for the answer (Firefox asks the user).
 */
export function requestPersistence(
  storage: Partial<StorageManagerLike> | undefined = typeof navigator === "undefined"
    ? undefined
    : navigator.storage,
): void {
  const { persisted, persist } = storage ?? {};
  if (persisted === undefined || persist === undefined) return;
  void persisted.call(storage).then(
    (already) => {
      if (!already) void persist.call(storage).catch(() => undefined);
    },
    () => undefined,
  );
}

const UNITS: [Intl.RelativeTimeFormatUnit, number][] = [
  ["year", 365 * 24 * 3600],
  ["month", 30 * 24 * 3600],
  ["week", 7 * 24 * 3600],
  ["day", 24 * 3600],
  ["hour", 3600],
  ["minute", 60],
];

/** The `{time}` of "Edited {time}" (FR-55): from `now` to `iso`, in the negotiated locale. */
export function relativeTime(iso: string, now: Date): string {
  const format = new Intl.RelativeTimeFormat(activeLocale(), { numeric: "auto" });
  const seconds = (new Date(iso).getTime() - now.getTime()) / 1000;
  for (const [unit, size] of UNITS) {
    if (Math.abs(seconds) >= size) return format.format(Math.round(seconds / size), unit);
  }
  return format.format(0, "second");
}

/** The exact time of `iso`, for the card's `title` (FR-55). */
export function exactTime(iso: string): string {
  return new Intl.DateTimeFormat(activeLocale(), {
    dateStyle: "medium",
    timeStyle: "short",
  }).format(new Date(iso));
}
