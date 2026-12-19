// SPEC-EDT-006 T-17, its preferences part: recent colors are written and read back by a new
// store; invalid, partial and oversized stored data fall back to defaults without an error;
// twelve are kept, newest first, without duplicates. Panel widths arrive with T-0105.
import { expect, test } from "vitest";

import {
  createPreferencesStore,
  DEFAULT_PREFERENCES,
  parsePreferences,
  PREFERENCES_STORAGE_KEY,
  RECENT_COLORS,
} from "./preferences";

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

const hex = (n: number) => `#${n.toString(16).padStart(6, "0")}ff`;

test("t17 recent colors are written and read back by a new store", () => {
  const storage = memoryStorage();
  const first = createPreferencesStore(storage);
  first.getState().addRecentColor("#ff0000ff");
  first.getState().addRecentColor("#00ff0080");
  const second = createPreferencesStore(storage);
  expect(second.getState().recentColors).toEqual(["#00ff0080", "#ff0000ff"]);
  expect(JSON.parse(storage.getItem(PREFERENCES_STORAGE_KEY) ?? "")).toEqual({
    version: 1,
    recentColors: ["#00ff0080", "#ff0000ff"],
  });
});

test("t17 twelve recent colors, newest first, without duplicates", () => {
  const store = createPreferencesStore(memoryStorage());
  for (let n = 0; n < 20; n += 1) store.getState().addRecentColor(hex(n));
  store.getState().addRecentColor(hex(15));
  const { recentColors } = store.getState();
  expect(recentColors).toHaveLength(RECENT_COLORS);
  expect(recentColors[0]).toBe(hex(15));
  expect(recentColors[1]).toBe(hex(19));
  expect(new Set(recentColors).size).toBe(RECENT_COLORS);
  // Not a stored color: ignored.
  store.getState().addRecentColor("red");
  expect(store.getState().recentColors[0]).toBe(hex(15));
});

test("t17 invalid, partial and oversized stored data fall back without an error", () => {
  for (const text of [
    null,
    "",
    "{",
    "null",
    "[]",
    '"x"',
    '{"version":2,"recentColors":["#ff0000ff"]}',
    '{"version":1}',
    '{"version":1,"recentColors":"#ff0000ff"}',
  ]) {
    expect(parsePreferences(text)).toEqual(DEFAULT_PREFERENCES);
  }
  const mixed = { version: 1, recentColors: ["#ff0000ff", 7, "red", "#ff0000ff", "#00ff00ff"] };
  expect(parsePreferences(JSON.stringify(mixed)).recentColors).toEqual(["#ff0000ff", "#00ff00ff"]);
  const many = Array.from({ length: 1000 }, (_, n) => hex(n));
  const oversized = parsePreferences(JSON.stringify({ version: 1, recentColors: many }));
  expect(oversized.recentColors).toEqual(many.slice(0, RECENT_COLORS));
  // Storage that throws leaves the defaults, and writes are dropped.
  const failing = memoryStorage();
  failing.getItem = () => {
    throw new Error("denied");
  };
  failing.setItem = () => {
    throw new Error("full");
  };
  const store = createPreferencesStore(failing);
  expect(store.getState().recentColors).toEqual([]);
  store.getState().addRecentColor("#ff0000ff");
  expect(store.getState().recentColors).toEqual(["#ff0000ff"]);
});
