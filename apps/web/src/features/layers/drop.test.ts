// SPEC-EDT-005 T-2: `dropCommand`. Before, after and on, for one and several moved nodes,
// within a parent and across parents, with moved nodes above and below the target; every
// refusal of FR-24. Property: on random trees and drops, applying the command to a model of
// the child lists puts the moved nodes where the drop position showed, in their own order,
// and a refused drop is one the model rejects or that changes nothing.
import type { LayerRow, NodeId, ParentRef } from "@chromavel/engine-client";
import { expect, test } from "vitest";

import { layerRow as row } from "./test-rows";
import { dropCommand, type DropPosition, type LayerRows } from "./tree";

function tree(rows: LayerRow[]): LayerRows {
  return { rows, byId: new Map(rows.map((r) => [r.id, r])) };
}

// Panel order, front to back: artboard A { S3, group G { G2, G1 }, S2, S1 }, artboard B
// { T1 }, shape P on the page; artboard Q on another page.
const page = (id: string) => ({ page: id });
const sample = tree([
  row("A", 0, "artboard", undefined, { hasChildren: true }),
  row("S3", 1, "shape", "A"),
  row("G", 1, "group", "A", { hasChildren: true }),
  row("G2", 2, "shape", "G"),
  row("G1", 2, "shape", "G"),
  row("S2", 1, "shape", "A"),
  row("S1", 1, "shape", "A"),
  row("B", 0, "artboard", undefined, { hasChildren: true }),
  row("T1", 1, "text", "B"),
  row("P", 0, "shape"),
  { ...row("Q", 0, "artboard"), parent: page("other") },
]);
const drop = (moved: NodeId[], at: NodeId, place: DropPosition["place"]) =>
  dropCommand(sample, moved, { row: at, place });
const into = (ids: NodeId[], parent: ParentRef, index: number) => ({
  type: "Reorder",
  ids,
  to: { type: "Into", parent, index },
});

test("t2 before, after and on, within a parent", () => {
  // A's children back to front: S1, S2, G, S3.
  expect(drop(["S1"], "S3", "before")).toEqual(into(["S1"], { node: "A" }, 3));
  expect(drop(["S1"], "G", "after")).toEqual(into(["S1"], { node: "A" }, 1));
  expect(drop(["S3"], "S1", "after")).toEqual(into(["S3"], { node: "A" }, 0));
  expect(drop(["S3"], "S2", "before")).toEqual(into(["S3"], { node: "A" }, 2));
});

test("t2 several moved nodes, above and below the target, keep their order", () => {
  // S3 is above G, S1 below it; sent back to front: S1, then S3.
  expect(drop(["S3", "S1"], "G", "after")).toEqual(into(["S1", "S3"], { node: "A" }, 1));
  expect(drop(["S1", "S3"], "S2", "before")).toEqual(into(["S1", "S3"], { node: "A" }, 1));
  // A node inside a moved group moves with the group.
  expect(drop(["G", "G1"], "S1", "after")).toEqual(into(["G"], { node: "A" }, 0));
});

test("t2 across parents: into a group, out to the artboard, onto the page", () => {
  expect(drop(["S1"], "G", "on")).toEqual(into(["S1"], { node: "G" }, 2));
  expect(drop(["S1"], "G2", "after")).toEqual(into(["S1"], { node: "G" }, 1));
  expect(drop(["G1"], "S1", "before")).toEqual(into(["G1"], { node: "A" }, 1));
  expect(drop(["S1", "T1"], "B", "on")).toEqual(into(["T1", "S1"], { node: "B" }, 0));
  expect(drop(["T1"], "P", "before")).toEqual(into(["T1"], page("page"), 1));
  expect(drop(["B"], "A", "before")).toEqual(into(["B"], page("page"), 2));
});

test("t2 FR-24: every refusal", () => {
  // Into a moved node or inside one.
  expect(drop(["G"], "G", "on")).toBeNull();
  expect(drop(["G"], "G1", "before")).toBeNull();
  // An artboard into anything but a page.
  expect(drop(["B"], "A", "on")).toBeNull();
  expect(drop(["B"], "S1", "after")).toBeNull();
  // On a row that is not a container.
  expect(drop(["S1"], "S2", "on")).toBeNull();
  // Across pages.
  expect(drop(["P"], "Q", "before")).toBeNull();
  expect(drop(["S1"], "Q", "on")).toBeNull();
  // Where it is already.
  expect(drop(["S1"], "S2", "after")).toBeNull();
  expect(drop(["S2"], "S1", "before")).toBeNull();
  expect(drop(["S3"], "A", "on")).toBeNull();
  expect(drop(["S1", "S2"], "G", "after")).toBeNull();
  // Unknown nodes.
  expect(drop(["X"], "S1", "after")).toBeNull();
  expect(drop(["S1"], "X", "after")).toBeNull();
});

// --- Property ---------------------------------------------------------------------------

/** A model of the document: child lists back to front, per parent key. */
interface Model {
  children: Map<string, NodeId[]>;
  kind: Map<NodeId, LayerRow["kind"]>;
  pages: string[];
}
const key = (parent: ParentRef) => ("page" in parent ? `p:${parent.page}` : `n:${parent.node}`);

/** The rows of the model in panel order: pages in order, children front to back, pre-order. */
function rowsOf(model: Model): LayerRow[] {
  const rows: LayerRow[] = [];
  const walk = (parent: ParentRef, depth: number) => {
    const list = model.children.get(key(parent)) ?? [];
    for (const [index, id] of [...list.entries()].reverse()) {
      const kids = model.children.get(`n:${id}`) ?? [];
      rows.push({
        ...row(id, depth, model.kind.get(id) ?? "shape"),
        parent,
        index,
        hasChildren: kids.length > 0,
      });
      walk({ node: id }, depth + 1);
    }
  };
  for (const p of model.pages) walk({ page: p }, 0);
  return rows;
}

function random(seed: number) {
  let state = seed >>> 0;
  return (n: number) => {
    state = (state + 0x6d2b79f5) >>> 0;
    let t = state;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) % n;
  };
}

function randomModel(pick: (n: number) => number): Model {
  const model: Model = { children: new Map(), kind: new Map(), pages: ["p1", "p2"] };
  let next = 0;
  const add = (parent: ParentRef, kind: LayerRow["kind"]) => {
    const id = `n${String((next += 1))}`;
    model.kind.set(id, kind);
    const list = model.children.get(key(parent)) ?? [];
    list.push(id);
    model.children.set(key(parent), list);
    return id;
  };
  const fill = (parent: ParentRef, depth: number) => {
    for (let i = pick(4); i > 0; i -= 1) {
      const kind =
        depth < 3 && pick(3) === 0
          ? "group"
          : ((["shape", "text", "image"] as const)[pick(3)] ?? "shape");
      const id = add(parent, kind);
      if (kind === "group") fill({ node: id }, depth + 1);
    }
  };
  for (const p of model.pages) {
    for (let i = 1 + pick(2); i > 0; i -= 1) fill({ node: add({ page: p }, "artboard") }, 1);
    fill({ page: p }, 1);
  }
  return model;
}

/** The parent of `id` in the model. */
function parentOf(model: Model, id: NodeId): string | undefined {
  for (const [k, list] of model.children) if (list.includes(id)) return k;
  return undefined;
}

/** Applies `Into` as the engine does; `null` when the engine would reject it. */
function apply(model: Model, ids: NodeId[], parent: ParentRef, index: number): Model | null {
  const target = key(parent);
  // A cycle: the new parent is a moved node or inside one.
  for (let k: string | undefined = target; k?.startsWith("n:") === true;) {
    const node = k.slice(2);
    if (ids.includes(node)) return null;
    k = parentOf(model, node);
  }
  const children = new Map(
    [...model.children].map(([k, list]) => [k, list.filter((id) => !ids.includes(id))]),
  );
  const list = children.get(target) ?? [];
  if (index > list.length) return null;
  list.splice(index, 0, ...ids);
  children.set(target, list);
  return { ...model, children };
}

const pageKeyOf = (model: Model, id: NodeId): string | undefined => {
  let k = parentOf(model, id);
  while (k?.startsWith("n:") === true) k = parentOf(model, k.slice(2));
  return k;
};

test("t2 property: a drop puts the moved nodes where it showed, or is refused for a reason", () => {
  const places = ["before", "after", "on"] as const;
  let offered = 0;
  for (let seed = 1; seed <= 2000; seed += 1) {
    const pick = random(seed);
    const model = randomModel(pick);
    const rows = rowsOf(model);
    if (rows.length === 0) continue;
    const moved = rows.filter(() => pick(4) === 0).map((r) => r.id);
    if (moved.length === 0) moved.push(rows[pick(rows.length)]?.id ?? "");
    const target = rows[pick(rows.length)];
    if (target === undefined) continue;
    const place = places[pick(3)] ?? "on";
    const command = dropCommand(tree(rows), moved, { row: target.id, place });
    const context = `seed ${String(seed)}: ${moved.join(",")} ${place} ${target.id}`;

    if (command === null) {
      // Refused: the target is moved, "on" a leaf, or the naive move is rejected, crosses
      // pages, puts an artboard off a page, or changes nothing.
      const top = moved.filter(
        (id) => !moved.some((other) => other !== id && isInside(model, id, other)),
      );
      const reasons =
        top.some((id) => id === target.id || isInside(model, target.id, id)) ||
        (place === "on" && target.kind !== "artboard" && target.kind !== "group") ||
        naiveRefused(model, rows, top, target, place);
      expect(reasons, context).toBe(true);
      continue;
    }
    offered += 1;
    const { to } = command;
    const ids = command.ids ?? [];
    if (to.type !== "Into") throw new Error("not Into");
    const after = apply(model, ids, to.parent, to.index);
    expect(after, context).not.toBeNull();
    if (after === null) continue;
    const list = after.children.get(key(to.parent)) ?? [];
    const start = list.indexOf(ids[0] ?? "");
    // Together, in their own order: back to front as their rows were front to back, reversed.
    expect(list.slice(start, start + ids.length), context).toEqual(ids);
    const order = rows
      .map((r) => r.id)
      .filter((id) => ids.includes(id))
      .reverse();
    expect(ids, context).toEqual(order);
    // Where the position showed.
    if (place === "on") expect(start + ids.length, context).toBe(list.length);
    if (place === "before") expect(list[start - 1], context).toBe(target.id);
    if (place === "after") expect(list[start + ids.length], context).toBe(target.id);
    // Something changed.
    expect(
      rowsOf(after).map((r) => [r.id, r.parent]),
      context,
    ).not.toEqual(rows.map((r) => [r.id, r.parent]));
  }
  expect(offered).toBeGreaterThan(100);
});

function isInside(model: Model, id: NodeId, ancestor: NodeId): boolean {
  for (let k = parentOf(model, id); k?.startsWith("n:") === true; k = parentOf(model, k.slice(2))) {
    if (k.slice(2) === ancestor) return true;
  }
  return false;
}

/** Whether the move the position shows is rejected by the model, or by FR-24, or changes nothing. */
function naiveRefused(
  model: Model,
  rows: LayerRow[],
  ids: NodeId[],
  target: LayerRow,
  place: DropPosition["place"],
): boolean {
  const parent: ParentRef = place === "on" ? { node: target.id } : target.parent;
  const ordered = rows
    .map((r) => r.id)
    .filter((id) => ids.includes(id))
    .reverse();
  const siblings = (model.children.get(key(parent)) ?? []).filter((id) => !ids.includes(id));
  const index =
    place === "on" ? siblings.length : siblings.indexOf(target.id) + (place === "before" ? 1 : 0);
  const after = apply(model, ordered, parent, index);
  if (after === null) return true;
  const pageKey = "page" in parent ? key(parent) : pageKeyOf(model, parent.node);
  if (ordered.some((id) => pageKeyOf(model, id) !== pageKey)) return true;
  if (ordered.some((id) => model.kind.get(id) === "artboard" && !("page" in parent))) return true;
  return JSON.stringify([...after.children].sort()) === JSON.stringify([...model.children].sort());
}
