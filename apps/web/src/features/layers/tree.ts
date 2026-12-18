// Pure functions over the `LayerTree` view model's rows (SPEC-EDT-005 section 6): which rows
// are expanded and shown, ancestors, selection ranges, and the nested items the tree widget
// renders. They hold no document state: every input is a view model or interface state.

import type { LayerRow, NodeId } from "@chromavel/engine-client";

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
