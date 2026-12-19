// Opening the canvas's context menu (SPEC-EDT-008 FR-45 – FR-47): `Shift`+`F10` and the
// context-menu key on the canvas, or the browser's `contextmenu` event (a secondary press, or
// a keyboard's where a browser sends one without those keys), asks the engine what the menu acts on with `GetContextTarget`, sends `Select` when the
// answer changes the selection, keeps the answered point as the context point, and shows the
// menu there. The browser's own menu stays suppressed on the canvas. The interface does no
// hit testing and no geometry: the engine answers both.

import type { EngineClient, NodeId } from "@chromavel/engine-client";
import type { StoreApi } from "zustand/vanilla";

import { fromKeyboard, isMenuKey, isTextField, KEY_ECHO_MS } from "../commands/shortcuts";
import type { UiState } from "../stores/ui";

/** What to show: the menu's point on the canvas, CSS px, and whether the selection is
 * empty, which picks the "Canvas" menu over the "Selection" menu (FR-48). */
export interface CanvasMenuRequest {
  anchor: [number, number];
  empty: boolean;
}

function same(a: readonly NodeId[], b: readonly NodeId[]): boolean {
  return a.length === b.length && a.every((id, index) => id === b[index]);
}

/**
 * Opens the canvas's context menu on `layer`, the canvas's container: `show` is called with
 * the request once the engine has answered and the selection is what the menu acts on.
 * Returns a function that stops it.
 */
export function connectCanvasMenu(
  layer: HTMLElement,
  client: EngineClient,
  ui: StoreApi<UiState>,
  show: (request: CanvasMenuRequest) => void,
): () => void {
  let latest = 0;
  /** When a key last opened the menu, ms. */
  let keyed = -Infinity;
  /** No menu while a text is edited or a gesture is shown (FR-45). */
  const busy = () => {
    const tool = client.viewModels.tool.getState().state;
    return tool.textInput !== undefined || tool.readout !== undefined;
  };
  const open = async (canvas?: [number, number]) => {
    if (client.status !== "ready" || client.viewModels.documentInfo.getState().state === null) {
      return;
    }
    if (busy()) return;
    latest += 1;
    const request = latest;
    let answer;
    try {
      answer = await client.query({
        type: "GetContextTarget",
        ...(canvas === undefined ? {} : { canvas }),
      });
    } catch {
      return;
    }
    // An answer to an earlier request is dropped.
    if (request !== latest || answer.type !== "ContextTarget") return;
    let ids = client.viewModels.selection.getState().state.ids;
    if (answer.select !== undefined && !same(answer.select, ids)) {
      try {
        await client.dispatch({ type: "Select", ids: answer.select, mode: "Replace" });
      } catch {
        return;
      }
      if (request !== latest) return;
      ids = answer.select;
    }
    ui.getState().setContextPoint(answer.anchor);
    show({ anchor: answer.anchor, empty: ids.length === 0 });
  };
  // Firefox sends no `contextmenu` event for `Shift`+`F10` on every platform, so the keys
  // are handled here, as the layers panel does.
  const onKeyDown = (event: KeyboardEvent) => {
    if (!isMenuKey(event) || isTextField(event.target)) return;
    event.preventDefault();
    keyed = event.timeStamp;
    void open();
  };
  const onContextMenu = (event: MouseEvent) => {
    // The text being edited keeps the browser's menu (KL-43).
    if (isTextField(event.target)) return;
    event.preventDefault();
    if (fromKeyboard(event)) {
      // The event a browser sends for the key that has just opened the menu.
      if (event.timeStamp - keyed < KEY_ECHO_MS) return;
      void open();
      return;
    }
    // A pointer gesture in progress: a button other than the secondary is held.
    if ((event.buttons & ~2) !== 0) return;
    const bounds = layer.getBoundingClientRect();
    void open([event.clientX - bounds.left, event.clientY - bounds.top]);
  };
  layer.addEventListener("keydown", onKeyDown);
  layer.addEventListener("contextmenu", onContextMenu);
  return () => {
    latest += 1;
    layer.removeEventListener("keydown", onKeyDown);
    layer.removeEventListener("contextmenu", onContextMenu);
  };
}
