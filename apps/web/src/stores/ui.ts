// Interface state that is not a preference (SPEC-EDT-010 section 6; which editor panels are
// open, a preference, is in the preferences store): whether the About dialog and the new-design dialog are open, the
// last action to announce (SPEC-EDT-002 section 8, SPEC-EDT-005 FR-33), how many image
// placements run (SPEC-EDT-004 FR-25) and project files are built (SPEC-EDT-009), and the layers panel's expanded rows and the row
// being renamed (SPEC-EDT-005 FR-4, FR-17), and whether the design's title is being renamed
// (SPEC-EDT-009 FR-25), and the export dialog with the state of an export (SPEC-EXP-001
// FR-27 – FR-31), and whether the compare control is held (SPEC-IMG-001 FR-22), and the
// guides and grid settings dialogs (SPEC-EDT-011 FR-15, FR-53). Not persisted.

import type { DocumentId, NodeId, TaskStage } from "@chromavel/engine-client";
import { createStore, type StoreApi } from "zustand/vanilla";

import type { CommandContext } from "../commands/context";
import type { Scope } from "../commands/registry";
import { type Expansion, NO_EXPANSION } from "../features/layers/tree";

export type { PanelSide } from "./preferences";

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

/** An alignment or distribution done (SPEC-EDT-007 FR-26). */
export type ArrangeActionKind =
  | "alignedLeft"
  | "alignedHorizontalCenter"
  | "alignedRight"
  | "alignedTop"
  | "alignedVerticalMiddle"
  | "alignedBottom"
  | "distributedHorizontal"
  | "distributedVertical";

/** A control pressed while it cannot be used (SPEC-EDT-007 FR-25); `name` is the reason,
 * already localized. */
export type UnavailableActionKind = "unavailable";

/** A copy, cut or paste done (SPEC-EDT-008 FR-22, FR-23, FR-29). */
export type ClipboardActionKind = "copied" | "cut" | "pasted" | "pastedText";

/** An undo or a redo done (SPEC-ENG-002 section 8); `name` is the step's label. */
export type HistoryActionKind = "undid" | "redid";

/** An adjustment reset, named by `name`, or every one; the compare preview starting or
 * ending (SPEC-IMG-001 section 8). */
export type AdjustActionKind = "adjustReset" | "adjustResetAll" | "compareOn" | "compareOff";

/** A guide command done, or a view option turned on or off, named by `name`
 * (SPEC-EDT-011 FR-54). */
export type ViewActionKind =
  "guideAdded" | "guideMoved" | "guideRemoved" | "guidesCleared" | "optionOn" | "optionOff";

export type ActionKind =
  | ViewActionKind
  | TransformKind
  | LayerActionKind
  | FieldActionKind
  | ArrangeActionKind
  | UnavailableActionKind
  | ClipboardActionKind
  | HistoryActionKind
  | AdjustActionKind;

/** The last action done, numbered so that a repeat is a change: how many layers it acted
 * on, and the new name of a rename. */
export interface ActionAnnouncement {
  kind: ActionKind;
  count: number;
  name?: string;
  serial: number;
}

/** Where an export is (SPEC-EXP-001 section 8): its settings, running, or failed. */
export type ExportPhase =
  | {
      phase: "settings";
      /** The last export was cancelled: "Export cancelled" is announced. */
      cancelled?: boolean;
    }
  | { phase: "running"; fraction: number; stage: TaskStage; cancel: () => void }
  | {
      phase: "failed";
      /** The error's localized message and what the user can do. */
      message: string;
      /** Offers the file as a download, when writing it through the picker failed. */
      download: (() => void) | null;
    };

export interface UiState {
  aboutOpen: boolean;
  setAboutOpen: (open: boolean) => void;
  /** Whether the dialog "New design" is open (SPEC-EDT-009 FR-63). */
  newDesignOpen: boolean;
  setNewDesignOpen: (open: boolean) => void;
  /** The screen whose shortcuts the reference dialog lists while it is open
   * (SPEC-EDT-008 FR-39, FR-42); `null`: closed. */
  shortcutsOpen: Scope | null;
  setShortcutsOpen: (scope: Scope | null) => void;
  /** The context of the screen the command palette was opened on, while it is open
   * (SPEC-EDT-011 FR-42, FR-48): its commands run with it; `null`: closed. */
  palette: CommandContext | null;
  setPalette: (ctx: CommandContext | null) => void;
  /** The canvas point, CSS px, where the canvas's context menu was opened, while it is open
   * (SPEC-EDT-008 FR-47); "Paste here" pastes there. */
  contextPoint: [number, number] | null;
  setContextPoint: (point: [number, number] | null) => void;
  action: ActionAnnouncement | null;
  /** Announces an action the engine has done, on `count` layers (default one). */
  announce: (kind: ActionKind, details?: { count?: number; name?: string }) => void;
  /** Image placements in progress (SPEC-EDT-004 FR-25). */
  placing: number;
  beginPlacing: () => void;
  endPlacing: () => void;
  /** Project files being built for "Save to file…" (SPEC-EDT-009 section 8). */
  preparingFile: number;
  beginPreparingFile: () => void;
  endPreparingFile: () => void;
  /** The layers panel's expanded rows (SPEC-EDT-005 FR-4), for the document `layersDocument`. */
  expansion: Expansion;
  layersDocument: DocumentId | null;
  /** Replaces the expansion; a different document starts over from the defaults. */
  setExpansion: (document: DocumentId | null, expansion: Expansion) => void;
  /** The row whose name is being edited (FR-17). */
  renaming: NodeId | null;
  setRenaming: (id: NodeId | null) => void;
  /** Whether the editor's title is a text field (SPEC-EDT-009 FR-25). */
  renamingDesign: boolean;
  setRenamingDesign: (renaming: boolean) => void;
  /** The nearly-full warning was dismissed in this tab (SPEC-EDT-009 section 8). */
  storageWarningDismissed: boolean;
  dismissStorageWarning: () => void;
  /** Whether the export dialog is shown (SPEC-EXP-001 FR-27); an export runs on without it. */
  exportOpen: boolean;
  setExportOpen: (open: boolean) => void;
  exporting: ExportPhase;
  setExporting: (phase: ExportPhase) => void;
  /** Whether the canvas shows the selected images without their adjustments, while the
   * compare control or its key is held (SPEC-IMG-001 FR-22). */
  comparing: boolean;
  setComparing: (comparing: boolean) => void;
  /** Whether the dialog "Guides" is open (SPEC-EDT-011 FR-53). */
  guidesOpen: boolean;
  setGuidesOpen: (open: boolean) => void;
  /** Whether the dialog "Grid settings" is open (SPEC-EDT-011 FR-15). */
  gridSettingsOpen: boolean;
  setGridSettingsOpen: (open: boolean) => void;
}

export function createUiStore(): StoreApi<UiState> {
  return createStore<UiState>((set) => ({
    aboutOpen: false,
    setAboutOpen: (aboutOpen) => {
      set({ aboutOpen });
    },
    newDesignOpen: false,
    setNewDesignOpen: (newDesignOpen) => {
      set({ newDesignOpen });
    },
    contextPoint: null,
    setContextPoint: (contextPoint) => {
      set({ contextPoint });
    },
    shortcutsOpen: null,
    setShortcutsOpen: (shortcutsOpen) => {
      set({ shortcutsOpen });
    },
    palette: null,
    setPalette: (palette) => {
      set({ palette });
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
    preparingFile: 0,
    beginPreparingFile: () => {
      set(({ preparingFile }) => ({ preparingFile: preparingFile + 1 }));
    },
    endPreparingFile: () => {
      set(({ preparingFile }) => ({ preparingFile: Math.max(0, preparingFile - 1) }));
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
    renamingDesign: false,
    setRenamingDesign: (renamingDesign) => {
      set({ renamingDesign });
    },
    storageWarningDismissed: false,
    dismissStorageWarning: () => {
      set({ storageWarningDismissed: true });
    },
    exportOpen: false,
    setExportOpen: (exportOpen) => {
      set({ exportOpen });
    },
    exporting: { phase: "settings" },
    setExporting: (exporting) => {
      set({ exporting });
    },
    comparing: false,
    setComparing: (comparing) => {
      set({ comparing });
    },
    guidesOpen: false,
    setGuidesOpen: (guidesOpen) => {
      set({ guidesOpen });
    },
    gridSettingsOpen: false,
    setGridSettingsOpen: (gridSettingsOpen) => {
      set({ gridSettingsOpen });
    },
  }));
}
