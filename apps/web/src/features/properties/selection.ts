// The selection as the properties panel shows it (SPEC-EDT-006 FR-31, TR-2): a change of the
// selected nodes or of the list of sets is shown at once; changes of values alone at most
// once every 100 ms, always ending on the latest, so that the panel follows a gesture
// without taking its frames.

import type { SelectionState } from "@chromavel/engine-client";
import { useEffect, useState } from "react";
import type { StoreApi } from "zustand";

/** Values alone update at most this often. */
export const VALUE_INTERVAL_MS = 100;

function sameList(a: readonly string[], b: readonly string[]): boolean {
  return a.length === b.length && a.every((item, index) => item === b[index]);
}

/** Whether `next` selects other nodes, or other sets, than `shown`. */
export function structureChanged(shown: SelectionState, next: SelectionState): boolean {
  return !sameList(shown.ids, next.ids) || !sameList(shown.schemas, next.schemas);
}

/** The selection store's state, with value changes throttled (FR-31). */
export function useThrottledSelection(
  store: StoreApi<{ state: SelectionState }>,
  interval = VALUE_INTERVAL_MS,
): SelectionState {
  const [shown, setShown] = useState(() => store.getState().state);
  useEffect(() => {
    let current = store.getState().state;
    let last = 0;
    let timer: ReturnType<typeof setTimeout> | null = null;
    const show = (state: SelectionState) => {
      if (timer !== null) {
        clearTimeout(timer);
        timer = null;
      }
      last = performance.now();
      current = state;
      setShown(state);
    };
    show(store.getState().state);
    const unsubscribe = store.subscribe(({ state }) => {
      if (state === current) return;
      if (structureChanged(current, state)) {
        show(state);
        return;
      }
      // Never longer than the interval, should the clock go back.
      const wait = Math.min(interval, last + interval - performance.now());
      if (wait <= 0) {
        show(state);
        return;
      }
      timer ??= setTimeout(() => {
        timer = null;
        show(store.getState().state);
      }, wait);
    });
    return () => {
      unsubscribe();
      if (timer !== null) clearTimeout(timer);
    };
  }, [store, interval]);
  return shown;
}
