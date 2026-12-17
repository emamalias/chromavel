// Selection announcements (SPEC-EDT-002 FR-16): the canvas's polite live region says how many
// nodes are selected and names up to three of them, from the `Selection` and `LayerTree` view
// models. Changes within the delay are announced once, with the final state, so that a
// marquee does not flood the region.

import type { NodeId, SelectionState } from "@chromavel/engine-client";
import type { StoreApi } from "zustand";

import { t } from "../i18n/messages";

/** At most this many names are read out. */
const NAMED = 3;
/** Changes within this many milliseconds are announced once. */
export const ANNOUNCE_DELAY = 300;

/** The announcement for a selection of `ids`, named by `nameOf`. */
export function selectionMessage(
  ids: readonly NodeId[],
  nameOf: (id: NodeId) => string | undefined,
): string {
  if (ids.length === 0) return t("editor.selection.cleared");
  const names = ids
    .slice(0, NAMED)
    .map((id) => nameOf(id) ?? id)
    .join(", ");
  const rest = ids.length - NAMED;
  return rest > 0
    ? t("editor.selection.more", { count: ids.length, names, rest })
    : t("editor.selection.named", { count: ids.length, names });
}

/**
 * Writes the selection's announcement into `region` after each change, debounced. Returns a
 * function that stops it.
 */
export function connectAnnouncer(
  region: HTMLElement,
  selection: StoreApi<{ state: SelectionState }>,
  nameOf: (id: NodeId) => string | undefined,
  delay = ANNOUNCE_DELAY,
): () => void {
  let timer: ReturnType<typeof setTimeout> | undefined;
  let last = selection.getState().state.ids;
  const unsubscribe = selection.subscribe((model) => {
    const ids = model.state.ids;
    if (ids.length === last.length && ids.every((id, index) => id === last[index])) return;
    last = ids;
    clearTimeout(timer);
    timer = setTimeout(() => {
      region.textContent = selectionMessage(last, nameOf);
    }, delay);
  });
  return () => {
    clearTimeout(timer);
    unsubscribe();
  };
}
