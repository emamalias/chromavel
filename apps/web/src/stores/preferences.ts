// The editor's preferences on this device (SPEC-EDT-006 FR-26, FR-36 – FR-39): which editor
// panels are open and their widths, and the recent colors, kept in `localStorage` under
// "chromavel.preferences" across sessions. Stored data that cannot be read is ignored and
// the defaults are used. Not document state.

import { createStore, type StoreApi } from "zustand/vanilla";

export const PREFERENCES_STORAGE_KEY = "chromavel.preferences";

/** At most this many recent colors are kept (FR-26). */
export const RECENT_COLORS = 12;

export type PanelSide = "left" | "right";

/** A panel's width limits in CSS px (FR-37). */
export const PANEL_LIMITS: Record<PanelSide, { min: number; max: number }> = {
  left: { min: 224, max: 480 },
  right: { min: 240, max: 480 },
};

export interface PanelPreference {
  open: boolean;
  /** CSS px; `null` until the user resizes the panel: SPEC-EDT-010's width. */
  width: number | null;
}

export interface Preferences {
  version: 1;
  panels: Record<PanelSide, PanelPreference>;
  /** `#rrggbbaa`, newest first, distinct, at most twelve. */
  recentColors: string[];
}

export interface PreferencesState extends Preferences {
  togglePanel: (side: PanelSide) => void;
  /** Sets a panel's width, kept within its limits; `null` returns it to the default. */
  setPanelWidth: (side: PanelSide, width: number | null) => void;
  /** Both panels back to their default widths. */
  resetPanels: () => void;
  /** Puts `color` (`#rrggbbaa`) first, dropping an equal one and the oldest past twelve. */
  addRecentColor: (color: string) => void;
}

const COLOR = /^#[0-9a-f]{8}$/;

export const DEFAULT_PREFERENCES: Preferences = {
  version: 1,
  panels: { left: { open: true, width: null }, right: { open: true, width: null } },
  recentColors: [],
};

/** `width` rounded and within the limits of `side`. */
function panelWidth(side: PanelSide, width: number): number {
  const { min, max } = PANEL_LIMITS[side];
  return Math.min(max, Math.max(min, Math.round(width)));
}

function parsePanel(side: PanelSide, value: unknown): PanelPreference {
  const fallback = DEFAULT_PREFERENCES.panels[side];
  if (typeof value !== "object" || value === null) return fallback;
  const open = "open" in value && typeof value.open === "boolean" ? value.open : fallback.open;
  const width =
    "width" in value && typeof value.width === "number" && Number.isFinite(value.width)
      ? panelWidth(side, value.width)
      : null;
  return { open, width };
}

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
  const panels = "panels" in value && typeof value.panels === "object" ? value.panels : null;
  const stored = (side: PanelSide): unknown =>
    panels !== null && side in panels ? (panels as Record<string, unknown>)[side] : null;
  return {
    version: 1,
    panels: {
      left: parsePanel("left", stored("left")),
      right: parsePanel("right", stored("right")),
    },
    recentColors,
  };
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
    togglePanel: (side) => {
      set(({ panels }) => ({
        panels: { ...panels, [side]: { ...panels[side], open: !panels[side].open } },
      }));
    },
    setPanelWidth: (side, width) => {
      const value = width === null ? null : panelWidth(side, width);
      set(({ panels }) =>
        panels[side].width === value
          ? {}
          : { panels: { ...panels, [side]: { ...panels[side], width: value } } },
      );
    },
    resetPanels: () => {
      set(({ panels }) => ({
        panels: {
          left: { ...panels.left, width: null },
          right: { ...panels.right, width: null },
        },
      }));
    },
    addRecentColor: (color) => {
      if (!COLOR.test(color)) return;
      set(({ recentColors }) => ({
        recentColors: [color, ...recentColors.filter((c) => c !== color)].slice(0, RECENT_COLORS),
      }));
    },
  }));
  store.subscribe(({ version, panels, recentColors }, previous) => {
    if (panels === previous.panels && recentColors === previous.recentColors) return;
    try {
      const value: Preferences = { version, panels, recentColors };
      storage?.setItem(PREFERENCES_STORAGE_KEY, JSON.stringify(value));
    } catch {
      // A full or unavailable storage keeps the preferences for this session only.
    }
  });
  return store;
}
