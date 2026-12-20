// The editor's preferences on this device (SPEC-EDT-006 FR-26, FR-36 – FR-39): which editor
// panels are open and their widths, and the recent colors, kept in `localStorage` under
// "chromavel.preferences" across sessions; and the last export's settings (SPEC-EXP-001
// FR-32), absent until the first export; and the view options of SPEC-EDT-011 (FR-3), absent
// until they first change. Stored data that cannot be read is ignored and
// the defaults are used; export settings the exporters' schemas refuse are replaced by
// their defaults where they are used (`features/export/settings.ts`). Not document state.

import type { ParamValue, Unit, ViewOptions } from "@chromavel/engine-client";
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

/** The last export's settings (SPEC-EXP-001 section 6). */
export interface ExportPreference {
  /** An exporter's ID. */
  format: string;
  scale: number;
  /** By exporter ID, then parameter ID. */
  options: Record<string, Record<string, ParamValue>>;
}

export interface Preferences {
  version: 1;
  panels: Record<PanelSide, PanelPreference>;
  /** `#rrggbbaa`, newest first, distinct, at most twelve. */
  recentColors: string[];
  /** Absent until the first export. */
  export?: ExportPreference;
  /** The view options as the engine last reported them (SPEC-EDT-011 FR-3); the engine
   * checks their ranges when they are sent back. */
  viewOptions?: ViewOptions;
}

export interface PreferencesState extends Preferences {
  togglePanel: (side: PanelSide) => void;
  /** Sets a panel's width, kept within its limits; `null` returns it to the default. */
  setPanelWidth: (side: PanelSide, width: number | null) => void;
  /** Both panels back to their default widths. */
  resetPanels: () => void;
  /** Puts `color` (`#rrggbbaa`) first, dropping an equal one and the oldest past twelve. */
  addRecentColor: (color: string) => void;
  /** Remembers the settings of an export (SPEC-EXP-001 FR-32). */
  setExport: (settings: ExportPreference) => void;
  /** Remembers the view options (SPEC-EDT-011 FR-3). */
  setViewOptions: (options: ViewOptions) => void;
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

/** A stored value of a parameter, of any kind; its schema checks it where it is used. */
function isParamValue(value: unknown): value is ParamValue {
  if (typeof value === "boolean" || typeof value === "string") return true;
  if (typeof value === "number") return Number.isFinite(value);
  return (
    Array.isArray(value) &&
    value.length === 4 &&
    value.every((part) => typeof part === "number" && Number.isFinite(part))
  );
}

/** The stored export settings, with what is not of their shape left out. */
function parseExport(value: unknown): ExportPreference | undefined {
  if (typeof value !== "object" || value === null) return undefined;
  if (!("format" in value) || typeof value.format !== "string") return undefined;
  if (!("scale" in value) || typeof value.scale !== "number" || !Number.isFinite(value.scale)) {
    return undefined;
  }
  const options: ExportPreference["options"] = {};
  const stored: unknown = "options" in value ? value.options : null;
  if (typeof stored === "object" && stored !== null) {
    for (const [format, values] of Object.entries(stored) as [string, unknown][]) {
      if (typeof values !== "object" || values === null) continue;
      options[format] = Object.fromEntries(
        Object.entries(values).filter((entry): entry is [string, ParamValue] =>
          isParamValue(entry[1]),
        ),
      );
    }
  }
  return { format: value.format, scale: value.scale, options };
}

const UNITS: readonly Unit[] = ["px", "mm", "cm", "in", "pt"];
const FLAGS = [
  "rulers",
  "grid",
  "pixelGrid",
  "guides",
  "guidesLocked",
  "snapping",
  "snapGuides",
  "snapGrid",
  "snapObjects",
] as const satisfies readonly (keyof ViewOptions)[];

/** The stored view options, or nothing when any member is missing or of the wrong type;
 * the engine refuses values out of range (FR-3). */
export function parseViewOptions(value: unknown): ViewOptions | undefined {
  if (typeof value !== "object" || value === null) return undefined;
  const stored = value as Record<string, unknown>;
  const { unit, gridSpacing, gridMajor } = stored;
  if (typeof unit !== "string" || !UNITS.includes(unit as Unit)) return undefined;
  if (typeof gridSpacing !== "number" || !Number.isFinite(gridSpacing)) return undefined;
  if (typeof gridMajor !== "number" || !Number.isInteger(gridMajor)) return undefined;
  const options: Partial<ViewOptions> = { unit: unit as Unit, gridSpacing, gridMajor };
  for (const flag of FLAGS) {
    const flagValue = stored[flag];
    if (typeof flagValue !== "boolean") return undefined;
    options[flag] = flagValue;
  }
  return options as ViewOptions;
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
  const exported = "export" in value ? parseExport(value.export) : undefined;
  const viewOptions = "viewOptions" in value ? parseViewOptions(value.viewOptions) : undefined;
  return {
    version: 1,
    panels: {
      left: parsePanel("left", stored("left")),
      right: parsePanel("right", stored("right")),
    },
    recentColors,
    ...(exported !== undefined && { export: exported }),
    ...(viewOptions !== undefined && { viewOptions }),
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
    setExport: (settings) => {
      set({ export: settings });
    },
    setViewOptions: (viewOptions) => {
      set({ viewOptions });
    },
  }));
  store.subscribe(({ version, panels, recentColors, export: exported, viewOptions }, previous) => {
    if (
      panels === previous.panels &&
      recentColors === previous.recentColors &&
      exported === previous.export &&
      viewOptions === previous.viewOptions
    ) {
      return;
    }
    try {
      const value: Preferences = {
        version,
        panels,
        recentColors,
        ...(exported !== undefined && { export: exported }),
        ...(viewOptions !== undefined && { viewOptions }),
      };
      storage?.setItem(PREFERENCES_STORAGE_KEY, JSON.stringify(value));
    } catch {
      // A full or unavailable storage keeps the preferences for this session only.
    }
  });
  return store;
}
