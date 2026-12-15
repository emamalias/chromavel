// The theme choice (SPEC-EDT-010 FR-21 – FR-22): "system" follows `prefers-color-scheme`
// through CSS; "light" and "dark" are an override, stored in `localStorage` so that
// public/theme-init.js can apply it before first paint (frontend-architecture.md, "State").

import { createStore, type StoreApi } from "zustand/vanilla";

export const THEME_STORAGE_KEY = "chromavel.theme";

export type ThemeChoice = "system" | "light" | "dark";

export interface ThemeState {
  theme: ThemeChoice;
  /** Sets the theme, stores the override (or removes it for "system") and applies it. */
  setTheme: (theme: ThemeChoice) => void;
}

/** Where the theme is applied: the `data-theme` attribute that tokens.css reads. */
export type ThemeRoot = Pick<HTMLElement, "dataset">;

/** A stored value as a theme; anything but "light" or "dark" means "system". */
export function parseTheme(value: string | null): ThemeChoice {
  return value === "light" || value === "dark" ? value : "system";
}

/** `localStorage`, or `null` where reading it throws (privacy settings, sandboxing). */
export function browserStorage(): Storage | null {
  try {
    return window.localStorage;
  } catch {
    return null;
  }
}

export function applyTheme(root: ThemeRoot, theme: ThemeChoice): void {
  if (theme === "system") delete root.dataset.theme;
  else root.dataset.theme = theme;
}

/**
 * Creates the theme store from the stored override, removing an invalid stored value.
 * When storage is unavailable or fails, an override lasts for the session only.
 */
export function createThemeStore(storage: Storage | null, root: ThemeRoot): StoreApi<ThemeState> {
  const stored = attempt(() => storage?.getItem(THEME_STORAGE_KEY) ?? null) ?? null;
  const initial = parseTheme(stored);
  if (stored !== null && initial === "system") {
    attempt(() => {
      storage?.removeItem(THEME_STORAGE_KEY);
    });
  }
  const store = createStore<ThemeState>()((set) => ({
    theme: initial,
    setTheme: (theme) => {
      attempt(() => {
        if (theme === "system") storage?.removeItem(THEME_STORAGE_KEY);
        else storage?.setItem(THEME_STORAGE_KEY, theme);
      });
      set({ theme });
    },
  }));
  applyTheme(root, initial);
  store.subscribe(({ theme }) => {
    applyTheme(root, theme);
  });
  return store;
}

/** Applies theme changes made in the application's other tabs (the `storage` event). */
export function syncThemeAcrossTabs(
  store: StoreApi<ThemeState>,
  target: Pick<Window, "addEventListener" | "removeEventListener">,
): () => void {
  const onStorage = (event: StorageEvent) => {
    // A `null` key means the other tab cleared storage.
    if (event.key === THEME_STORAGE_KEY || event.key === null) {
      store.setState({ theme: parseTheme(event.key === null ? null : event.newValue) });
    }
  };
  target.addEventListener("storage", onStorage);
  return () => {
    target.removeEventListener("storage", onStorage);
  };
}

function attempt<T>(action: () => T): T | undefined {
  try {
    return action();
  } catch {
    return undefined;
  }
}
