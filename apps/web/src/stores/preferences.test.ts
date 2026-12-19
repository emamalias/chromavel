// SPEC-EDT-006 T-17, its preferences part: widths, open panels and recent colors are written
// and read back by a new store; invalid, partial and oversized stored data fall back to
// defaults without an error; twelve recent colors are kept, newest first, without
// duplicates; widths stay within their limits.
import { expect, test } from "vitest";

import {
  createPreferencesStore,
  DEFAULT_PREFERENCES,
  PANEL_LIMITS,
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
    panels: DEFAULT_PREFERENCES.panels,
    recentColors: ["#00ff0080", "#ff0000ff"],
  });
});

test("t17 widths and open panels are written and read back by a new store", () => {
  const storage = memoryStorage();
  const first = createPreferencesStore(storage);
  first.getState().setPanelWidth("left", 300.4);
  first.getState().togglePanel("right");
  const second = createPreferencesStore(storage);
  expect(second.getState().panels).toEqual({
    left: { open: true, width: 300 },
    right: { open: false, width: null },
  });
  second.getState().togglePanel("right");
  second.getState().setPanelWidth("right", 400);
  second.getState().resetPanels();
  expect(createPreferencesStore(storage).getState().panels).toEqual(DEFAULT_PREFERENCES.panels);
});

test("t17 widths stay within the panel's limits", () => {
  const store = createPreferencesStore(memoryStorage());
  store.getState().setPanelWidth("left", 10);
  store.getState().setPanelWidth("right", 10_000);
  expect(store.getState().panels.left.width).toBe(PANEL_LIMITS.left.min);
  expect(store.getState().panels.right.width).toBe(PANEL_LIMITS.right.max);
  store.getState().setPanelWidth("left", null);
  expect(store.getState().panels.left.width).toBeNull();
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
    '{"version":1,"panels":7}',
    '{"version":1,"panels":{"left":null,"right":{"open":"no","width":"wide"}}}',
  ]) {
    expect(parsePreferences(text)).toEqual(DEFAULT_PREFERENCES);
  }
  const mixed = { version: 1, recentColors: ["#ff0000ff", 7, "red", "#ff0000ff", "#00ff00ff"] };
  expect(parsePreferences(JSON.stringify(mixed)).recentColors).toEqual(["#ff0000ff", "#00ff00ff"]);
  const many = Array.from({ length: 1000 }, (_, n) => hex(n));
  const oversized = parsePreferences(JSON.stringify({ version: 1, recentColors: many }));
  expect(oversized.recentColors).toEqual(many.slice(0, RECENT_COLORS));
  const panels = parsePreferences(
    JSON.stringify({
      version: 1,
      panels: { left: { width: 9e9 }, right: { open: false, width: 1 } },
    }),
  ).panels;
  expect(panels).toEqual({
    left: { open: true, width: PANEL_LIMITS.left.max },
    right: { open: false, width: PANEL_LIMITS.right.min },
  });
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

test("SPEC-EXP-001 t20 the last export's settings are written and read back; damage is dropped", () => {
  const storage = memoryStorage();
  const first = createPreferencesStore(storage);
  expect(first.getState().export).toBeUndefined();
  const settings = {
    format: "chromavel.export.jpeg",
    scale: 1.5,
    options: {
      "chromavel.export.jpeg": {
        "chromavel.export.jpeg.quality": 70,
        "chromavel.export.jpeg.background": [0, 0, 0, 1] as [number, number, number, number],
      },
    },
  };
  first.getState().setExport(settings);
  expect(createPreferencesStore(storage).getState().export).toEqual(settings);
  // What is not of the settings' shape is left out; the schemas check the rest where used.
  const damaged = parsePreferences(
    JSON.stringify({
      version: 1,
      export: {
        format: "chromavel.export.png",
        scale: 2,
        options: { "chromavel.export.png": { a: "fast", b: null, c: [1, 2] }, x: 3 },
      },
    }),
  );
  expect(damaged.export).toEqual({
    format: "chromavel.export.png",
    scale: 2,
    options: { "chromavel.export.png": { a: "fast" } },
  });
  expect(parsePreferences(JSON.stringify({ version: 1, export: { scale: 2 } })).export).toBe(
    undefined,
  );
});
