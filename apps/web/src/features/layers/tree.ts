// Pure functions over the `LayerTree` view model's rows (SPEC-EDT-005 section 6): which rows
// are expanded and shown, ancestors, selection ranges, the nested items the tree widget
// renders, and the command for a drop. They hold no document state: every input is a view model or interface state.

import type { Command, LayerRow, NodeId, ParentRef } from "@chromavel/engine-client";

/** FR-4: which rows are open, as differences from the defaults (artboards open, others closed). */
export interface Expansion {
  /** Rows other than artboards that the user opened. */
  expanded: ReadonlySet<NodeId>;
  /** Artboards that the user closed. */
  collapsed: ReadonlySet<NodeId>;
}

export const NO_EXPANSION: Expansion = { expanded: new Set(), collapsed: new Set() };

/** Whether `row` is expanded: its own choice, else the default of its kind. */
export function isExpanded(row: LayerRow, expansion: Expansion): boolean {
  return row.kind === "artboard"
    ? !expansion.collapsed.has(row.id)
    : expansion.expanded.has(row.id);
}

/** `expansion` with `row` opened or closed. */
export function withExpanded(expansion: Expansion, row: LayerRow, open: boolean): Expansion {
  if (isExpanded(row, expansion) === open) return expansion;
  if (row.kind === "artboard") {
    const collapsed = new Set(expansion.collapsed);
    if (open) collapsed.delete(row.id);
    else collapsed.add(row.id);
    return { ...expansion, collapsed };
  }
  const expanded = new Set(expansion.expanded);
  if (open) expanded.add(row.id);
  else expanded.delete(row.id);
  return { ...expansion, expanded };
}

/** FR-1: the rows that are not inside a collapsed row, in panel order. */
export function shownRows(rows: readonly LayerRow[], expansion: Expansion): LayerRow[] {
  const shown: LayerRow[] = [];
  // Rows are a pre-order walk: a closed row hides every following row deeper than it.
  let hiddenBelow = Number.POSITIVE_INFINITY;
  for (const row of rows) {
    if (row.depth > hiddenBelow) continue;
    hiddenBelow = Number.POSITIVE_INFINITY;
    shown.push(row);
    if (row.hasChildren && !isExpanded(row, expansion)) hiddenBelow = row.depth;
  }
  return shown;
}

/** The node's ancestors, nearest first (FR-3, FR-5). Unknown IDs have none. */
export function ancestors(byId: ReadonlyMap<NodeId, LayerRow>, id: NodeId): NodeId[] {
  const result: NodeId[] = [];
  let parent = byId.get(id)?.parent;
  while (parent !== undefined && "node" in parent) {
    result.push(parent.node);
    parent = byId.get(parent.node)?.parent;
  }
  return result;
}

/** Whether the node or one of its ancestors is hidden (FR-3). */
export function hiddenInTree(byId: ReadonlyMap<NodeId, LayerRow>, id: NodeId): boolean {
  if (byId.get(id)?.visible === false) return true;
  return ancestors(byId, id).some((ancestor) => byId.get(ancestor)?.visible === false);
}

/** `expansion` with every ancestor of `ids` opened (FR-5). */
export function revealed(
  byId: ReadonlyMap<NodeId, LayerRow>,
  expansion: Expansion,
  ids: readonly NodeId[],
): Expansion {
  let result = expansion;
  for (const id of ids) {
    for (const ancestor of ancestors(byId, id)) {
      const row = byId.get(ancestor);
      if (row !== undefined) result = withExpanded(result, row, true);
    }
  }
  return result;
}

/** FR-9: the shown rows from `anchor` to `to`, both included, in panel order. */
export function range(shown: readonly LayerRow[], anchor: NodeId, to: NodeId): NodeId[] {
  const from = shown.findIndex((row) => row.id === anchor);
  const end = shown.findIndex((row) => row.id === to);
  if (end < 0) return [];
  if (from < 0) return [to];
  const [low, high] = from <= end ? [from, end] : [end, from];
  return shown.slice(low, high + 1).map((row) => row.id);
}

/** One item of the tree widget: a row and, when it is expanded, its children's items. */
export interface LayerItem {
  id: NodeId;
  row: LayerRow;
  children: readonly LayerItem[];
}

const NO_CHILDREN: readonly LayerItem[] = [];

/**
 * The shown rows nested for the tree widget. An item whose row and children are unchanged is
 * taken from `previous`, so that the widget re-renders only what changed (TR-2).
 */
export function nest(
  rows: readonly LayerRow[],
  expansion: Expansion,
  previous: ReadonlyMap<NodeId, LayerItem> = new Map(),
): { items: readonly LayerItem[]; byId: Map<NodeId, LayerItem> } {
  const byId = new Map<NodeId, LayerItem>();
  const shown = shownRows(rows, expansion);
  let index = 0;
  // The items at `depth` from `index` on, while the rows stay at that depth or deeper.
  const level = (depth: number): readonly LayerItem[] => {
    const items: LayerItem[] = [];
    for (let row = shown[index]; row !== undefined && row.depth >= depth; row = shown[index]) {
      index += 1;
      const open = row.hasChildren && isExpanded(row, expansion);
      const built = open ? level(row.depth + 1) : NO_CHILDREN;
      const old = previous.get(row.id);
      const children = old !== undefined && sameItems(old.children, built) ? old.children : built;
      const item =
        old?.row === row && old.children === children ? old : { id: row.id, row, children };
      byId.set(row.id, item);
      items.push(item);
    }
    return items;
  };
  return { items: level(0), byId };
}

function sameItems(a: readonly LayerItem[], b: readonly LayerItem[]): boolean {
  return a.length === b.length && a.every((item, index) => item === b[index]);
}

/** FR-22: a drop position as the tree reports it. */
export interface DropPosition {
  row: NodeId;
  place: "before" | "after" | "on";
}

/** The rows the drop computation reads: the `LayerTree` view model. */
export interface LayerRows {
  rows: readonly LayerRow[];
  byId: ReadonlyMap<NodeId, LayerRow>;
}

export type ReorderCommand = Extract<Command, { type: "Reorder" }>;

const sameParent = (a: ParentRef, b: ParentRef): boolean =>
  "page" in a ? "page" in b && a.page === b.page : "node" in b && a.node === b.node;

/** The page a node is on: the parent of its outermost ancestor. */
function pageOf(byId: ReadonlyMap<NodeId, LayerRow>, id: NodeId): string | null {
  let row = byId.get(id);
  while (row !== undefined && "node" in row.parent) row = byId.get(row.parent.node);
  return row !== undefined && "page" in row.parent ? row.parent.page : null;
}

/** A parent's children back to front (index 0 = back), from the rows in panel order. */
function childList(rows: readonly LayerRow[], parent: ParentRef): NodeId[] {
  return rows
    .filter((row) => sameParent(row.parent, parent))
    .map((row) => row.id)
    .reverse();
}

/**
 * FR-23, FR-24 (TR-6): the one `Reorder` for dropping `moved` at `position`, or `null` when
 * the drop is refused. A moved node inside another moved node moves with it. The moved
 * nodes keep their order among themselves: they are sent back to front, as `Into` inserts
 * them, and `index` counts the parent's children without them (0 = back).
 */
export function dropCommand(
  tree: LayerRows,
  moved: readonly NodeId[],
  position: DropPosition,
): ReorderCommand | null {
  const { rows, byId } = tree;
  const given = new Set(moved.filter((id) => byId.has(id)));
  const inMoved = (id: NodeId) => given.has(id) || ancestors(byId, id).some((a) => given.has(a));
  // Panel order is front to back in a pre-order walk; reversed, the moved nodes are back to
  // front among themselves.
  const ids = rows
    .filter((row) => given.has(row.id) && !ancestors(byId, row.id).some((a) => given.has(a)))
    .map((row) => row.id)
    .reverse();
  const target = byId.get(position.row);
  if (ids.length === 0 || target === undefined || inMoved(target.id)) return null;

  let parent: ParentRef;
  let index: number;
  if (position.place === "on") {
    if (target.kind !== "artboard" && target.kind !== "group") return null;
    parent = { node: target.id };
    index = childList(rows, parent).filter((id) => !given.has(id)).length;
  } else {
    parent = target.parent;
    const siblings = childList(rows, parent).filter((id) => !given.has(id));
    const at = siblings.indexOf(target.id);
    // Before a row is directly in front of it; after it, directly behind.
    index = position.place === "before" ? at + 1 : at;
  }

  // FR-24: not into a moved node; artboards only on a page; not across pages.
  if ("node" in parent && inMoved(parent.node)) return null;
  const page = "page" in parent ? parent.page : pageOf(byId, parent.node);
  for (const id of ids) {
    const row = byId.get(id);
    if (row === undefined) return null;
    if (row.kind === "artboard" && !("page" in parent)) return null;
    if (pageOf(byId, id) !== page) return null;
  }
  // FR-24: nor where it would leave the order as it is.
  const current = childList(rows, parent);
  if (ids.every((id) => current.includes(id))) {
    const next = current.filter((id) => !given.has(id));
    next.splice(index, 0, ...ids);
    if (next.every((id, at) => id === current[at])) return null;
  }
  return { type: "Reorder", ids, to: { type: "Into", parent, index } };
}
