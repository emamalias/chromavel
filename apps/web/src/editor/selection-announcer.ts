// Selection announcements (SPEC-EDT-002 FR-16): the canvas's polite live region says how many
// nodes are selected and names up to three of them, from the `Selection` and `LayerTree` view
// models. Changes within the delay are announced once, with the final state, so that a
// marquee does not flood the region. Keyboard transforms (section 8) are announced the same
// way: the selection's new position after nudges, or what an Arrange command did.

import type { NodeId, SelectionState } from "@chromavel/engine-client";
import type { StoreApi } from "zustand";

import { t } from "../i18n/messages";
import type { TransformAnnouncement, TransformKind } from "../stores/ui";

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

/** The announcement of a keyboard transform; `moved` reads the selection's new position. */
export function transformMessage(kind: TransformKind, selection: SelectionState): string | null {
  if (kind !== "moved") return t(`editor.transform.${kind}`);
  const bounds = selection.bounds;
  if (bounds === null) return null;
  return t("editor.transform.moved", { x: bounds.x, y: bounds.y });
}

/** Whether focus is in the layers panel's tree, whose rows announce their own selected state
 * (SPEC-EDT-005 FR-14). */
export function focusInLayers(): boolean {
  return document.activeElement?.closest('[role="treegrid"]') != null;
}

/**
 * Writes the selection's announcement into `region` after each change, debounced, and the
 * announcement of each keyboard transform in `transforms`. A selection change is not announced
 * while `quiet` holds. Returns a function that stops it.
 */
export function connectAnnouncer(
  region: HTMLElement,
  selection: StoreApi<{ state: SelectionState }>,
  nameOf: (id: NodeId) => string | undefined,
  transforms?: StoreApi<{ transform: TransformAnnouncement | null }>,
  delay = ANNOUNCE_DELAY,
  quiet: () => boolean = focusInLayers,
): () => void {
  let timer: ReturnType<typeof setTimeout> | undefined;
  const later = (message: () => string | null) => {
    clearTimeout(timer);
    timer = setTimeout(() => {
      const text = message();
      if (text !== null) region.textContent = text;
    }, delay);
  };
  let last = selection.getState().state.ids;
  const unsubscribe = selection.subscribe((model) => {
    const ids = model.state.ids;
    if (ids.length === last.length && ids.every((id, index) => id === last[index])) return;
    last = ids;
    if (quiet()) return;
    later(() => selectionMessage(last, nameOf));
  });
  const unsubscribeTransforms = transforms?.subscribe((state, previous) => {
    const transform = state.transform;
    if (transform === null || transform === previous.transform) return;
    later(() => transformMessage(transform.kind, selection.getState().state));
  });
  return () => {
    clearTimeout(timer);
    unsubscribe();
    unsubscribeTransforms?.();
  };
}
