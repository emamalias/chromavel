// Interface state that is not a preference (SPEC-EDT-010 section 6): which shell dialog is
// open. Not persisted.

import { createStore, type StoreApi } from "zustand/vanilla";

export interface UiState {
  aboutOpen: boolean;
  setAboutOpen: (open: boolean) => void;
}

export function createUiStore(): StoreApi<UiState> {
  return createStore<UiState>((set) => ({
    aboutOpen: false,
    setAboutOpen: (aboutOpen) => {
      set({ aboutOpen });
    },
  }));
}
