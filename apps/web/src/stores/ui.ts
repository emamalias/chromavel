// Interface state that is not a preference (SPEC-EDT-010 section 6): which editor panels
// are open and whether the About dialog is. Not persisted in M1.5.

import { createStore, type StoreApi } from "zustand/vanilla";

export type PanelSide = "left" | "right";

export interface UiState {
  panels: Record<PanelSide, boolean>;
  togglePanel: (side: PanelSide) => void;
  aboutOpen: boolean;
  setAboutOpen: (open: boolean) => void;
}

export function createUiStore(): StoreApi<UiState> {
  return createStore<UiState>((set) => ({
    panels: { left: true, right: true },
    togglePanel: (side) => {
      set(({ panels }) => ({ panels: { ...panels, [side]: !panels[side] } }));
    },
    aboutOpen: false,
    setAboutOpen: (aboutOpen) => {
      set({ aboutOpen });
    },
  }));
}
