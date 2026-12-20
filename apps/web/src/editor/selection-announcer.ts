// Selection announcements (SPEC-EDT-002 FR-16): the canvas's polite live region says how many
// nodes are selected and names up to three of them, from the `Selection` and `LayerTree` view
// models. Changes within the delay are announced once, with the final state, so that a
// marquee does not flood the region. Actions are announced the same way, in place of the
// selection change they cause: the selection's new position after nudges, what an Arrange
// command did (section 8), and what a layer command did (SPEC-EDT-005 FR-33).

import type { NodeId, SelectionState } from "@chromavel/engine-client";
import type { StoreApi } from "zustand";

import { t } from "../i18n/messages";
import type { ActionAnnouncement } from "../stores/ui";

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

/** The announcement of an action; a move reads the selection's new position. */
export function actionMessage(
  action: ActionAnnouncement,
  selection: SelectionState,
): string | null {
  const { kind, count, name } = action;
  switch (kind) {
    case "moved": {
      const bounds = selection.bounds;
      if (bounds === null) return null;
      return t("editor.transform.moved", { x: bounds.x, y: bounds.y });
    }
    case "flipHorizontal":
    case "flipVertical":
    case "rotateClockwise":
    case "rotateCounterClockwise":
      return t(`editor.transform.${kind}`);
    case "ungrouped":
      return t("editor.action.ungrouped");
    case "pastedText":
      return t("editor.action.pastedText");
    case "renamed":
      return t("editor.action.renamed", { name: name ?? "" });
    case "undid":
    case "redid":
      return name === undefined
        ? t(`editor.action.${kind}Unnamed`)
        : t(`editor.action.${kind}`, { name });
    case "invalidValue":
      return t("editor.action.invalidValue", { name: name ?? "" });
    case "unavailable":
      return name ?? null;
    case "optionOn":
    case "optionOff":
      return t(`editor.action.${kind}`, { name: name ?? "" });
    case "guideAdded":
    case "guideMoved":
    case "guideRemoved":
    case "guidesCleared":
      return t(`editor.action.${kind}`);
    case "adjustReset":
      return t("announce.adjust.reset", { name: name ?? "" });
    case "adjustResetAll":
      return t("announce.adjust.resetAll");
    case "compareOn":
      return t("announce.compare.on");
    case "compareOff":
      return t("announce.compare.off");
    case "alignedLeft":
    case "alignedHorizontalCenter":
    case "alignedRight":
    case "alignedTop":
    case "alignedVerticalMiddle":
    case "alignedBottom":
    case "distributedHorizontal":
    case "distributedVertical":
      return t(`editor.action.${kind}`);
    default:
      return t(`editor.action.${kind}`, { count });
  }
}

/** Whether focus is in the layers panel's tree, whose rows announce their own selected state
 * (SPEC-EDT-005 FR-14). */
export function focusInLayers(): boolean {
  return document.activeElement?.closest('[role="treegrid"]') != null;
}

/**
 * Writes the selection's announcement into `region` after each change, debounced, and the
 * announcement of each action in `actions`. A selection change is not announced
 * while `quiet` holds. Returns a function that stops it.
 */
export function connectAnnouncer(
  region: HTMLElement,
  selection: StoreApi<{ state: SelectionState }>,
  nameOf: (id: NodeId) => string | undefined,
  actions?: StoreApi<{ action: ActionAnnouncement | null }>,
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
  const unsubscribeActions = actions?.subscribe((state, previous) => {
    const action = state.action;
    if (action === null || action === previous.action) return;
    later(() => actionMessage(action, selection.getState().state));
  });
  return () => {
    clearTimeout(timer);
    unsubscribe();
    unsubscribeActions?.();
  };
}
