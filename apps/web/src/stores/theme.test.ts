// SPEC-EDT-010 T-4: the theme store and the pre-paint script agree on the stored value;
// invalid and failing storage are handled; changes in other tabs apply.
/// <reference types="node" />
import { readFileSync } from "node:fs";
import { runInNewContext } from "node:vm";

import { expect, test } from "vitest";

import {
  createThemeStore,
  parseTheme,
  syncThemeAcrossTabs,
  THEME_STORAGE_KEY,
  type ThemeRoot,
} from "./theme";

const prePaintScript = readFileSync(new URL("../../public/theme-init.js", import.meta.url), "utf8");

function memoryStorage(initial: Record<string, string> = {}): Storage {
  const items = new Map(Object.entries(initial));
  return {
    get length() {
      return items.size;
    },
    clear: () => {
      items.clear();
    },
    getItem: (key) => items.get(key) ?? null,
    key: (index) => [...items.keys()][index] ?? null,
    removeItem: (key) => {
      items.delete(key);
    },
    setItem: (key, value) => {
      items.set(key, value);
    },
  };
}

function failingStorage(): Storage {
  const fail = () => {
    throw new DOMException("denied", "SecurityError");
  };
  return { length: 0, clear: fail, getItem: fail, key: fail, removeItem: fail, setItem: fail };
}

function root(): ThemeRoot {
  return { dataset: {} };
}

/** The `data-theme` value the pre-paint script sets with `storage`. */
function prePaint(storage: Storage): string | undefined {
  const element = root();
  runInNewContext(prePaintScript, {
    localStorage: storage,
    document: { documentElement: element },
  });
  return element.dataset.theme;
}

test.each([["light"], ["dark"], ["bogus"], [null]])(
  "t4 the pre-paint script and the store agree for a stored %s",
  (stored) => {
    const initial = stored === null ? {} : { [THEME_STORAGE_KEY]: stored };
    const element = root();
    createThemeStore(memoryStorage(initial), element);
    expect(prePaint(memoryStorage(initial))).toBe(element.dataset.theme);
  },
);

test("t4 an invalid stored value is removed and means system", () => {
  const storage = memoryStorage({ [THEME_STORAGE_KEY]: "bogus" });
  const element = root();
  const store = createThemeStore(storage, element);
  expect(store.getState().theme).toBe("system");
  expect(storage.getItem(THEME_STORAGE_KEY)).toBeNull();
  expect(element.dataset.theme).toBeUndefined();
});

test("t4 setTheme stores the override, applies it, and system removes it", () => {
  const storage = memoryStorage();
  const element = root();
  const store = createThemeStore(storage, element);
  store.getState().setTheme("dark");
  expect(storage.getItem(THEME_STORAGE_KEY)).toBe("dark");
  expect(element.dataset.theme).toBe("dark");
  expect(prePaint(storage)).toBe("dark");
  store.getState().setTheme("system");
  expect(storage.getItem(THEME_STORAGE_KEY)).toBeNull();
  expect(element.dataset.theme).toBeUndefined();
});

test("t4 failing or missing storage: system at start, overrides last for the session", () => {
  for (const storage of [failingStorage(), null]) {
    const element = root();
    const store = createThemeStore(storage, element);
    expect(store.getState().theme).toBe("system");
    store.getState().setTheme("light");
    expect(store.getState().theme).toBe("light");
    expect(element.dataset.theme).toBe("light");
  }
  expect(prePaint(failingStorage())).toBeUndefined();
});

test("t4 a change in another tab applies; clearing storage returns to system", () => {
  const element = root();
  const store = createThemeStore(memoryStorage(), element);
  const target = new EventTarget();
  const stop = syncThemeAcrossTabs(store, target);
  const storageEvent = (key: string | null, newValue: string | null) =>
    Object.assign(new Event("storage"), { key, newValue });

  target.dispatchEvent(storageEvent(THEME_STORAGE_KEY, "dark"));
  expect(store.getState().theme).toBe("dark");
  expect(element.dataset.theme).toBe("dark");
  target.dispatchEvent(storageEvent("unrelated", "light"));
  expect(store.getState().theme).toBe("dark");
  target.dispatchEvent(storageEvent(null, null));
  expect(store.getState().theme).toBe("system");

  stop();
  target.dispatchEvent(storageEvent(THEME_STORAGE_KEY, "light"));
  expect(store.getState().theme).toBe("system");
});

test("t4 parseTheme accepts only light and dark as overrides", () => {
  expect(parseTheme("light")).toBe("light");
  expect(parseTheme("dark")).toBe("dark");
  expect(parseTheme("system")).toBe("system");
  expect(parseTheme("")).toBe("system");
  expect(parseTheme(null)).toBe("system");
});
