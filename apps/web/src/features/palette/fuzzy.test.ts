// SPEC-EDT-011 T-20: each class of FR-46 and their order, the stretch ordering, case,
// accents and spaces, no match, and 500 commands filtered within TR-11's 8 ms a keystroke.
import { expect, test } from "vitest";

import { match, normalize, search } from "./fuzzy";

test("t20 each class of FR-46", () => {
  expect(match("rul", "Rulers", "View")).toEqual({ rank: 1, span: 3 });
  expect(match("grid", "Layout grid", "View")).toEqual({ rank: 2, span: 4 });
  expect(match("uler", "Rulers", "View")).toEqual({ rank: 3, span: 4 });
  // The first letters of "Layout" and "grid": the stretch runs from "L" to "g".
  expect(match("lg", "Layout grid", "View")).toEqual({ rank: 4, span: 8 });
  expect(match("l g", "Layout grid", "View")).toEqual({ rank: 4, span: 8 });
  expect(match("lyt", "Layout grid", "View")).toEqual({ rank: 5, span: 6 });
  // Only with the group's name before the title.
  expect(match("vwrul", "Rulers", "View")).toEqual({ rank: 6, span: 8 });
  expect(match("zzz", "Rulers", "View")).toBeNull();
  expect(match("rulers view", "Rulers", "View")).toBeNull();
});

test("t20 classes come first, then the shorter stretch, then the given order", () => {
  const entries = [
    { title: "axxxbc", group: "x" },
    { title: "Zoom in", group: "View" },
    { title: "abxc", group: "x" },
    { title: "Abc", group: "x" },
    { title: "My abc", group: "x" },
    { title: "zabc", group: "x" },
    { title: "abc later", group: "x" },
  ];
  const found = search(
    entries.map((entry) => ({ title: normalize(entry.title), group: normalize(entry.group) })),
    "abc",
    (entry) => entry,
  );
  expect(found.map((entry) => entry.title)).toEqual([
    // Class 1 in the given order, then 2, 3, 5 by stretch.
    "abc",
    "abc later",
    "my abc",
    "zabc",
    "abxc",
    "axxxbc",
  ]);
  // An empty query keeps every entry in the given order.
  expect(search(entries, "  ", (entry) => entry)).toEqual(entries);
});

test("t20 case, accents, compatibility forms and runs of spaces are ignored", () => {
  expect(normalize("  ÉDIT \t guides  ")).toBe("edit guides");
  expect(normalize("Ｒｕｌｅｒｓ")).toBe("rulers");
  expect(match("edit   GUI", "Édit guides…", "View")).toEqual({ rank: 1, span: 8 });
  expect(match("e", "Élément", "Edit")?.rank).toBe(1);
  expect(match("RULERS", "rulers", "view")?.rank).toBe(1);
});

test("t20 500 commands are filtered within 8 ms a keystroke", () => {
  const words = ["align", "bring", "copy", "delete", "export", "flip", "group", "hide", "zoom"];
  const entries = Array.from({ length: 500 }, (_, index) => {
    const title = `${words[index % words.length] ?? ""} ${words[(index * 7) % words.length] ?? ""} item ${String(index)}`;
    return { title: normalize(title), group: normalize(index % 2 === 0 ? "Edit" : "Arrange") };
  });
  const query = "algrit";
  // Warm the functions up, then time each prefix as typed.
  search(entries, query, (entry) => entry);
  let slowest = 0;
  for (let length = 1; length <= query.length; length += 1) {
    const start = performance.now();
    search(entries, query.slice(0, length), (entry) => entry);
    slowest = Math.max(slowest, performance.now() - start);
  }
  console.info(`T-20 search over 500 commands: slowest keystroke ${slowest.toFixed(2)} ms`);
  expect(slowest).toBeLessThan(8);
});
