// Interface state that is not a preference (SPEC-EDT-010 section 6): which editor panels
// are open, whether the About dialog is, and the last action to announce (SPEC-EDT-002
// section 8, SPEC-EDT-005 FR-33), how many image placements run (SPEC-EDT-004 FR-25), and the
// layers panel's expanded rows and the row being renamed (SPEC-EDT-005 FR-4, FR-17). Not
// persisted.

import type { DocumentId, NodeId } from "@chromavel/engine-client";
import { createStore, type StoreApi } from "zustand/vanilla";

import { type Expansion, NO_EXPANSION } from "../features/layers/tree";

export type PanelSide = "left" | "right";

/** A keyboard transform to announce (SPEC-EDT-002 section 8). */
export type TransformKind =
  "moved" | "flipHorizontal" | "flipVertical" | "rotateClockwise" | "rotateCounterClockwise";

/** A layer action to announce (SPEC-EDT-005 FR-33). */
export type LayerActionKind =
  | "duplicated"
  | "deleted"
  | "grouped"
  | "ungrouped"
  | "hidden"
  | "shown"
  | "locked"
  | "unlocked"
  | "broughtToFront"
  | "broughtForward"
  | "sentBackward"
  | "sentToBack"
  | "renamed"
  | "movedLayers";

/** A value a field did not accept (SPEC-EDT-006 FR-21); `name` is the field's. */
export type FieldActionKind = "invalidValue";

export type ActionKind = TransformKind | LayerActionKind | FieldActionKind;

/** The last action done, numbered so that a repeat is a change: how many layers it acted
 * on, and the new name of a rename. */
export interface ActionAnnouncement {
  kind: ActionKind;
  count: number;
  name?: string;
  serial: number;
}

export interface UiState {
  panels: Record<PanelSide, boolean>;
  togglePanel: (side: PanelSide) => void;
  aboutOpen: boolean;
  setAboutOpen: (open: boolean) => void;
  action: ActionAnnouncement | null;
  /** Announces an action the engine has done, on `count` layers (default one). */
  announce: (kind: ActionKind, details?: { count?: number; name?: string }) => void;
  /** Image placements in progress (SPEC-EDT-004 FR-25). */
  placing: number;
  beginPlacing: () => void;
  endPlacing: () => void;
  /** The layers panel's expanded rows (SPEC-EDT-005 FR-4), for the document `layersDocument`. */
  expansion: Expansion;
  layersDocument: DocumentId | null;
  /** Replaces the expansion; a different document starts over from the defaults. */
  setExpansion: (document: DocumentId | null, expansion: Expansion) => void;
  /** The row whose name is being edited (FR-17). */
  renaming: NodeId | null;
  setRenaming: (id: NodeId | null) => void;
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
    action: null,
    announce: (kind, details) => {
      set(({ action }) => ({
        action: {
          kind,
          count: details?.count ?? 1,
          ...(details?.name === undefined ? {} : { name: details.name }),
          serial: (action?.serial ?? 0) + 1,
        },
      }));
    },
    placing: 0,
    beginPlacing: () => {
      set(({ placing }) => ({ placing: placing + 1 }));
    },
    endPlacing: () => {
      set(({ placing }) => ({ placing: Math.max(0, placing - 1) }));
    },
    expansion: NO_EXPANSION,
    layersDocument: null,
    setExpansion: (layersDocument, expansion) => {
      set({ layersDocument, expansion });
    },
    renaming: null,
    setRenaming: (renaming) => {
      set({ renaming });
    },
  }));
}
