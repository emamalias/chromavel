// Layer rows for the layers panel's tests.
import type { LayerRow, NodeId } from "@chromavel/engine-client";

/** A row; `parent` is a node ID, or absent for the page. */
export function layerRow(
  id: NodeId,
  depth: number,
  kind: LayerRow["kind"],
  parent?: NodeId,
  extra: Partial<LayerRow> = {},
): LayerRow {
  return {
    id,
    parent: parent === undefined ? { page: "page" } : { node: parent },
    depth,
    index: 0,
    name: id,
    kind,
    visible: true,
    locked: false,
    hasChildren: false,
    adjusted: false,
    ...extra,
  };
}
