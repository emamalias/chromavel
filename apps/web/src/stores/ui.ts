// Interface state that is not a preference (SPEC-EDT-010 section 6): which editor panels
// are open, whether the About dialog is, and the last keyboard transform to announce
// (SPEC-EDT-002 section 8). Not persisted in M1.5.

import { createStore, type StoreApi } from "zustand/vanilla";

export type PanelSide = "left" | "right";

/** A keyboard transform to announce (SPEC-EDT-002 section 8). */
export type TransformKind =
  "moved" | "flipHorizontal" | "flipVertical" | "rotateClockwise" | "rotateCounterClockwise";

/** The last keyboard transform, numbered so that a repeat is a change. */
export interface TransformAnnouncement {
  kind: TransformKind;
  serial: number;
}

export interface UiState {
  panels: Record<PanelSide, boolean>;
  togglePanel: (side: PanelSide) => void;
  aboutOpen: boolean;
  setAboutOpen: (open: boolean) => void;
  transform: TransformAnnouncement | null;
  announceTransform: (kind: TransformKind) => void;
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
    transform: null,
    announceTransform: (kind) => {
      set(({ transform }) => ({ transform: { kind, serial: (transform?.serial ?? 0) + 1 } }));
    },
  }));
}
