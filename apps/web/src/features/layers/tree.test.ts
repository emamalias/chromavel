// SPEC-EDT-005 T-1: shown rows for expanded and collapsed rows, the default expansion by kind,
// ancestors, ranges in both directions, revealing, and the nested items that keep their
// identity when nothing in them changed.
import type { LayerRow, NodeId } from "@chromavel/engine-client";
import { expect, test } from "vitest";

import { layerRow as row } from "./test-rows";
import {
  ancestors,
  hiddenInTree,
  isExpanded,
  nest,
  NO_EXPANSION,
  range,
  revealed,
  shownRows,
  withExpanded,
} from "./tree";

// artboard A { group G { shape S1, text T1 }, image I }, shape P on the page.
const rows: LayerRow[] = [
  row("A", 0, "artboard", undefined, { hasChildren: true }),
  row("G", 1, "group", "A", { hasChildren: true }),
  row("S1", 2, "shape", "G"),
  row("T1", 2, "text", "G"),
  row("I", 1, "image", "A"),
  row("P", 0, "shape"),
];
const byId = new Map(rows.map((r) => [r.id, r]));
const get = (id: NodeId): LayerRow => {
  const found = byId.get(id);
  if (found === undefined) throw new Error(id);
  return found;
};
const ids = (list: readonly LayerRow[]) => list.map((r) => r.id);

test("t1 artboards start expanded and other containers collapsed", () => {
  expect(isExpanded(get("A"), NO_EXPANSION)).toBe(true);
  expect(isExpanded(get("G"), NO_EXPANSION)).toBe(false);
  expect(ids(shownRows(rows, NO_EXPANSION))).toEqual(["A", "G", "I", "P"]);
});

test("t1 expanding and collapsing changes the shown rows", () => {
  const open = withExpanded(NO_EXPANSION, get("G"), true);
  expect(ids(shownRows(rows, open))).toEqual(["A", "G", "S1", "T1", "I", "P"]);
  const closed = withExpanded(open, get("A"), false);
  expect(ids(shownRows(rows, closed))).toEqual(["A", "P"]);
  // The group stays open inside the closed artboard.
  expect(ids(shownRows(rows, withExpanded(closed, get("A"), true)))).toEqual(ids(rows));
  expect(withExpanded(open, get("G"), true)).toBe(open);
});

test("t1 ancestors are nearest first; hidden ancestors dim their descendants", () => {
  expect(ancestors(byId, "S1")).toEqual(["G", "A"]);
  expect(ancestors(byId, "P")).toEqual([]);
  expect(ancestors(byId, "missing")).toEqual([]);
  const hidden = new Map(byId);
  hidden.set("G", { ...get("G"), visible: false });
  expect(hiddenInTree(hidden, "T1")).toBe(true);
  expect(hiddenInTree(hidden, "I")).toBe(false);
});

test("t1 revealing opens every ancestor of the nodes", () => {
  const closed = withExpanded(NO_EXPANSION, get("A"), false);
  const shown = revealed(byId, closed, ["T1"]);
  expect(ids(shownRows(rows, shown))).toEqual(ids(rows));
  expect(revealed(byId, NO_EXPANSION, ["P"])).toBe(NO_EXPANSION);
});

test("t1 ranges run between shown rows in both directions", () => {
  const shown = shownRows(rows, NO_EXPANSION);
  expect(range(shown, "G", "P")).toEqual(["G", "I", "P"]);
  expect(range(shown, "P", "G")).toEqual(["G", "I", "P"]);
  expect(range(shown, "missing", "I")).toEqual(["I"]);
  expect(range(shown, "G", "S1")).toEqual([]);
});

test("t1 nested items keep their identity unless their row or children changed", () => {
  const open = withExpanded(NO_EXPANSION, get("G"), true);
  const first = nest(rows, open);
  expect(first.items.map((item) => item.id)).toEqual(["A", "P"]);
  expect(first.byId.get("G")?.children.map((item) => item.id)).toEqual(["S1", "T1"]);

  const renamed = rows.map((r) => (r.id === "T1" ? { ...r, name: "Title" } : r));
  const second = nest(renamed, open, first.byId);
  expect(second.byId.get("S1")).toBe(first.byId.get("S1"));
  expect(second.byId.get("I")).toBe(first.byId.get("I"));
  expect(second.byId.get("P")).toBe(first.byId.get("P"));
  expect(second.byId.get("T1")).not.toBe(first.byId.get("T1"));
  expect(second.byId.get("G")).not.toBe(first.byId.get("G"));

  // A collapsed group lists no children.
  expect(nest(rows, NO_EXPANSION).byId.get("G")?.children).toEqual([]);
});
