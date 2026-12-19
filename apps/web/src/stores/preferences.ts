// The editor's preferences on this device (SPEC-EDT-006 FR-26, FR-39): kept in
// `localStorage` under "chromavel.preferences" across sessions. Stored data that cannot be
// read is ignored and the defaults are used. Not document state.

import { createStore, type StoreApi } from "zustand/vanilla";

export const PREFERENCES_STORAGE_KEY = "chromavel.preferences";

/** At most this many recent colors are kept (FR-26). */
export const RECENT_COLORS = 12;

export interface Preferences {
  version: 1;
  /** `#rrggbbaa`, newest first, distinct, at most twelve. */
  recentColors: string[];
}

export interface PreferencesState extends Preferences {
  /** Puts `color` (`#rrggbbaa`) first, dropping an equal one and the oldest past twelve. */
  addRecentColor: (color: string) => void;
}

const COLOR = /^#[0-9a-f]{8}$/;

export const DEFAULT_PREFERENCES: Preferences = { version: 1, recentColors: [] };

/** The preferences in `text`, or the defaults for what cannot be read. */
export function parsePreferences(text: string | null): Preferences {
  if (text === null) return DEFAULT_PREFERENCES;
  let value: unknown;
  try {
    value = JSON.parse(text);
  } catch {
    return DEFAULT_PREFERENCES;
  }
  if (typeof value !== "object" || value === null || !("version" in value)) {
    return DEFAULT_PREFERENCES;
  }
  if (value.version !== 1) return DEFAULT_PREFERENCES;
  const recent = "recentColors" in value ? value.recentColors : [];
  const recentColors = Array.isArray(recent)
    ? [
        ...new Set(
          recent.filter((color): color is string => typeof color === "string" && COLOR.test(color)),
        ),
      ].slice(0, RECENT_COLORS)
    : [];
  return { version: 1, recentColors };
}

export function createPreferencesStore(storage: Storage | null): StoreApi<PreferencesState> {
  let initial = DEFAULT_PREFERENCES;
  try {
    initial = parsePreferences(storage?.getItem(PREFERENCES_STORAGE_KEY) ?? null);
  } catch {
    // Storage that cannot be read (a privacy mode) leaves the defaults.
  }
  const store = createStore<PreferencesState>((set) => ({
    ...initial,
    addRecentColor: (color) => {
      if (!COLOR.test(color)) return;
      set(({ recentColors }) => ({
        recentColors: [color, ...recentColors.filter((c) => c !== color)].slice(0, RECENT_COLORS),
      }));
    },
  }));
  store.subscribe(({ version, recentColors }) => {
    try {
      storage?.setItem(PREFERENCES_STORAGE_KEY, JSON.stringify({ version, recentColors }));
    } catch {
      // A full or unavailable storage keeps the preferences for this session only.
    }
  });
  return store;
}
