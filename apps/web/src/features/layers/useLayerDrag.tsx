// Drag and drop in the layers panel (SPEC-EDT-005 FR-21 – FR-25): React Aria's drag and drop
// on the tree, with pointer drags and its keyboard drag mode. Where a drop is offered and
// what it sends both come from `dropCommand`, the one pure function of the drop (TR-6); the
// panel computes no parent or index of its own.

import type { EngineClient, NodeId } from "@chromavel/engine-client";
import {
  cx,
  type DragAndDropOptions,
  DropIndicator,
  type DropTarget,
  useDragAndDrop,
} from "@chromavel/ui";
import { useMemo, useRef } from "react";
import type { StoreApi } from "zustand";

import { t } from "../../i18n/messages";
import type { UiState } from "../../stores/ui";
import styles from "./Layers.module.css";
import { dropCommand, type DropPosition, NO_EXPANSION, withExpanded } from "./tree";

/** The drag type of the panel's own rows; nothing else is accepted (FR-22). */
const LAYER_DRAG_TYPE = "application/x-chromavel-layer";

/** After this long, React Aria no longer reacts to a drop's collection changes. */
const DROP_SETTLED_MS = 100;

/** The drop position of a tree drop target; the empty area is not one (FR-22). */
function position(target: DropTarget): DropPosition | null {
  return target.type === "item" ? { row: String(target.key), place: target.dropPosition } : null;
}

export function useLayerDrag(client: EngineClient, ui: StoreApi<UiState>, readOnly: boolean) {
  // FR-21: a selected row drags the whole selection, also rows inside collapsed groups; an
  // unselected row drags its node alone and leaves the selection as it is.
  const dragged = useRef<NodeId[]>([]);
  const options = useMemo((): DragAndDropOptions => {
    const movedFor = (keys: Iterable<unknown>): NodeId[] => {
      const ids = [...keys].map(String);
      const selection = client.viewModels.selection.getState().state.ids;
      return ids.some((id) => selection.includes(id)) ? [...selection] : ids;
    };
    const command = (target: DropTarget) => {
      const at = position(target);
      return at === null
        ? null
        : dropCommand(client.viewModels.layerTree.getState(), dragged.current, at);
    };
    return {
      isDisabled: readOnly,
      acceptedDragTypes: [LAYER_DRAG_TYPE],
      getItems: (keys) => {
        dragged.current = movedFor(keys);
        return dragged.current.map((id) => ({ [LAYER_DRAG_TYPE]: id }));
      },
      onDragStart: (event) => {
        dragged.current = movedFor(event.keys);
      },
      onDragEnd: () => {
        dragged.current = [];
      },
      // FR-24: a refused position is not offered.
      getDropOperation: (target) => (command(target) === null ? "cancel" : "move"),
      // FR-23: one `Reorder`; a collapsed container dropped on opens.
      onMove: (event) => {
        const reorder = command(event.target);
        const at = position(event.target);
        if (reorder === null || at === null) return;
        const count = reorder.ids?.length ?? 0;
        client
          .dispatch(reorder)
          .then(() => {
            ui.getState().announce("movedLayers", { count });
          })
          .catch(() => undefined);
        const row = client.viewModels.layerTree.getState().byId.get(at.row);
        if (at.place !== "on" || row === undefined) return;
        // The container opens once React Aria's drop has settled: for 50 ms after a drop it
        // takes rows that appear for inserted items and selects them, which the controlled
        // selection would answer forever (TD-46).
        setTimeout(() => {
          const state = ui.getState();
          const docId = client.viewModels.documentInfo.getState().state?.id ?? null;
          const base = state.layersDocument === docId ? state.expansion : NO_EXPANSION;
          state.setExpansion(docId, withExpanded(base, row, true));
        }, DROP_SETTLED_MS);
      },
      renderDropIndicator: (target) => (
        <DropIndicator
          target={target}
          className={({ isDropTarget }) => cx(styles.dropLine, isDropTarget && styles.dropActive)}
        />
      ),
      // Section 8: a drag of several rows shows their number.
      renderDragPreview: () => (
        <div className={styles.dragPreview}>
          {dragged.current.length === 1
            ? (client.viewModels.layerTree.getState().byId.get(dragged.current[0] ?? "")?.name ??
              "")
            : t("layers.dragCount", { count: dragged.current.length })}
        </div>
      ),
    };
  }, [client, ui, readOnly]);
  return useDragAndDrop(options).dragAndDropHooks;
}
