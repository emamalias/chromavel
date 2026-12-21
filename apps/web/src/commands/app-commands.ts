// The commands and menus of M1.5 (SPEC-EDT-010 FR-16, FR-17, section 7), the zoom commands
// of SPEC-EDT-001 (FR-6, section 8), the tool commands of SPEC-EDT-003 (FR-22) and the
// Arrange menu of SPEC-EDT-002 (FR-30, section 8), which the engine carries out,
// "Place image…" of SPEC-EDT-004 (FR-20), the menus' layer commands of SPEC-EDT-005
// (FR-31), the alignment and distribution commands of SPEC-EDT-007 (FR-21, FR-23), and the
// clipboard commands and the Edit menu of SPEC-EDT-008 (FR-32 – FR-34), and the project
// commands and the File menu of SPEC-EDT-009 (section 3), and "Export…" of SPEC-EXP-001
// (FR-27), and "Show original" of SPEC-IMG-001 (section 8), held, and the view aids of
// SPEC-EDT-011 (FR-52), whose commands are in `view-commands.ts`.

import type { Command, EngineClient, Label } from "@chromavel/engine-client";

import { holdCompare, releaseCompare } from "../editor/compare";
import { canPlace, pickImages } from "../editor/place-images";
import { browserPickers, saveToFile } from "../editor/project-files";
import { currentSession } from "../editor/project-session";
import { labelMessage, t } from "../i18n/messages";
import type { PanelSide } from "../stores/preferences";
import type { ThemeChoice } from "../stores/theme";
import type { HistoryActionKind, TransformKind } from "../stores/ui";
import { alignMenu, arrangeCommands as alignCommands } from "./arrange-commands";
import { clipboardCommands } from "./clipboard-commands";
import type { CommandContext } from "./context";
import { layerCommands } from "./layer-commands";
import { moveToRegion } from "./regions";
import type { CommandRegistry, CommandSpec, MenuSpec, Shortcut } from "./registry";
import { viewAidItems, viewCommands } from "./view-commands";

const always = () => true;

/** Whether the selection is one or more images, all of them (SPEC-IMG-001 section 8). */
function imagesSelected(client: EngineClient | null): boolean {
  if (client?.status !== "ready" || client.viewModels.documentInfo.getState().state === null) {
    return false;
  }
  const { ids } = client.viewModels.selection.getState().state;
  const { byId } = client.viewModels.layerTree.getState();
  return ids.length > 0 && ids.every((id) => byId.get(id)?.kind === "image");
}
/** Renaming needs what placing does: a ready engine with an editable document. */
const canRename = canPlace;

/** Saving to a file needs a ready engine with a document, read-only or not (FR-47). */
function canSaveToFile(client: EngineClient | null): client is EngineClient {
  return client?.status === "ready" && client.viewModels.documentInfo.getState().state !== null;
}

/** Exporting needs a ready engine with a document that has an artboard (FR-27). */
function canExport(client: EngineClient | null): client is EngineClient {
  return (
    client?.status === "ready" &&
    (client.viewModels.documentInfo.getState().state?.artboards.length ?? 0) > 0
  );
}

function themeCommand(theme: ThemeChoice, titleKey: CommandSpec["titleKey"]): CommandSpec {
  return {
    id: `view.theme.${theme}`,
    titleKey,
    scope: "app",
    isEnabled: always,
    isChecked: (ctx) => ctx.services.theme.getState().theme === theme,
    run: (ctx) => {
      ctx.services.theme.getState().setTheme(theme);
    },
  };
}

function panelCommand(
  side: PanelSide,
  id: CommandSpec["id"],
  titleKey: CommandSpec["titleKey"],
  shortcut: Shortcut,
) {
  return {
    id,
    titleKey,
    scope: "editor",
    defaultShortcut: [shortcut],
    suspendInTextFields: true,
    isEnabled: always,
    isChecked: (ctx) => ctx.services.preferences.getState().panels[side].open,
    run: (ctx) => {
      ctx.services.preferences.getState().togglePanel(side);
    },
  } satisfies CommandSpec;
}

/** Whether the editor has a document to zoom. */
function hasDocument(ctx: CommandContext): boolean {
  const client = ctx.services.client;
  return client?.status === "ready" && client.viewModels.documentInfo.getState().state !== null;
}

/** A command that sends `command` to the engine while a document is open; a rejection is
 * reported by the client. */
function zoomCommand(
  id: CommandSpec["id"],
  titleKey: CommandSpec["titleKey"],
  shortcuts: CommandSpec["defaultShortcut"],
  command: Command,
): CommandSpec {
  return {
    id,
    titleKey,
    scope: "editor",
    defaultShortcut: shortcuts ?? [],
    suspendInTextFields: true,
    isEnabled: hasDocument,
    run: (ctx) => {
      ctx.services.client?.dispatch(command).catch(() => undefined);
    },
  };
}

/** Whether the canvas selection is not empty. */
function hasSelection(ctx: CommandContext): boolean {
  return (ctx.services.client?.viewModels.selection.getState().state.ids.length ?? 0) > 0;
}

/** An open document that is not read-only. */
function writable(ctx: CommandContext): boolean {
  return (
    hasDocument(ctx) &&
    ctx.services.client?.viewModels.documentInfo.getState().state?.readOnly === false
  );
}

/**
 * Undo or redo (SPEC-ENG-002 section 8, SPEC-EDT-008 FR-34, FR-36): titled with the step's
 * label ("Undo Move layer"), disabled without a step, and announced ("Undid: Move layer").
 * In a text field the browser's own undo applies; the text being edited sends its own.
 */
function historyCommand(direction: "undo" | "redo"): CommandSpec {
  const undo = direction === "undo";
  const label = (ctx: CommandContext): Label | undefined => {
    const state = ctx.services.client?.viewModels.history.getState().state;
    return undo ? state?.undoLabel : state?.redoLabel;
  };
  const announce: HistoryActionKind = undo ? "undid" : "redid";
  return {
    id: `edit.${direction}`,
    titleKey: undo ? "command.edit.undo" : "command.edit.redo",
    scope: "editor",
    defaultShortcut: undo
      ? [{ key: "z", mod: true }]
      : [
          { key: "z", mod: true, shift: true },
          { key: "y", mod: true, platform: "other" },
        ],
    suspendInTextFields: true,
    title: (ctx) => {
      const step = label(ctx);
      if (step === undefined) return t(undo ? "command.edit.undo" : "command.edit.redo");
      const key = undo ? "command.edit.undoStep" : "command.edit.redoStep";
      return t(key, { label: labelMessage(step) });
    },
    isEnabled: (ctx) => {
      const state = ctx.services.client?.viewModels.history.getState().state;
      return writable(ctx) && (undo ? state?.canUndo : state?.canRedo) === true;
    },
    run: (ctx) => {
      const step = label(ctx);
      const name = step === undefined ? undefined : labelMessage(step);
      ctx.services.client
        ?.dispatch({ type: undo ? "Undo" : "Redo" })
        .then(() => {
          ctx.services.ui.getState().announce(announce, name === undefined ? {} : { name });
        })
        .catch(() => undefined);
    },
  };
}

/** Undo and Redo, first in the Edit menu (SPEC-EDT-008 FR-34). */
export const historyCommands: CommandSpec[] = [historyCommand("undo"), historyCommand("redo")];

/** The Edit menu's selection commands (SPEC-EDT-002 FR-13, section 8). */
const selectionCommands: CommandSpec[] = [
  zoomCommand("edit.selectAll", "command.edit.selectAll", [{ key: "a", mod: true }], {
    type: "SelectAll",
  }),
  {
    ...zoomCommand("edit.deselectAll", "command.edit.deselectAll", [], {
      type: "Select",
      ids: [],
      mode: "Replace",
    }),
    isEnabled: (ctx) => hasDocument(ctx) && hasSelection(ctx),
  },
];

/** An Arrange command (SPEC-EDT-002 FR-30): sends `command` with a selection, and announces
 * what it did once the engine has done it (section 8). */
function arrangeCommand(
  id: CommandSpec["id"],
  titleKey: CommandSpec["titleKey"],
  shortcuts: Shortcut[],
  command: Command,
  announce: TransformKind,
): CommandSpec {
  return {
    id,
    titleKey,
    scope: "editor",
    defaultShortcut: shortcuts,
    suspendInTextFields: true,
    isEnabled: (ctx) => hasDocument(ctx) && hasSelection(ctx),
    run: (ctx) => {
      ctx.services.client
        ?.dispatch(command)
        .then(() => {
          ctx.services.ui.getState().announce(announce);
        })
        .catch(() => undefined);
    },
  };
}

/** The Arrange menu's commands (SPEC-EDT-002 section 8). */
const arrangeCommands: CommandSpec[] = [
  arrangeCommand(
    "arrange.flipHorizontal",
    "command.arrange.flipHorizontal",
    [{ key: "h", shift: true }],
    { type: "Flip", axis: "horizontal" },
    "flipHorizontal",
  ),
  arrangeCommand(
    "arrange.flipVertical",
    "command.arrange.flipVertical",
    [{ key: "v", shift: true }],
    { type: "Flip", axis: "vertical" },
    "flipVertical",
  ),
  arrangeCommand(
    "arrange.rotateClockwise",
    "command.arrange.rotateClockwise",
    [],
    { type: "RotateBy", angle: 90 },
    "rotateClockwise",
  ),
  arrangeCommand(
    "arrange.rotateCounterClockwise",
    "command.arrange.rotateCounterClockwise",
    [],
    { type: "RotateBy", angle: -90 },
    "rotateCounterClockwise",
  ),
];

/** The zoom commands (SPEC-EDT-001 FR-6). Browsers reserve Mod + digits, so fits use Shift. */
const zoomCommands: CommandSpec[] = [
  zoomCommand(
    "view.zoomIn",
    "command.view.zoomIn",
    [
      { key: "=", mod: true },
      { key: "+", mod: true },
      { key: "+", mod: true, shift: true },
    ],
    { type: "ZoomStep", direction: "In" },
  ),
  zoomCommand(
    "view.zoomOut",
    "command.view.zoomOut",
    [
      { key: "-", mod: true },
      { key: "_", mod: true, shift: true },
    ],
    { type: "ZoomStep", direction: "Out" },
  ),
  zoomCommand("view.zoomTo100", "command.view.zoomTo100", [{ key: "0", mod: true }], {
    type: "ZoomTo",
    zoom: 1,
  }),
  zoomCommand("view.fitAll", "command.view.fitAll", [{ key: "1", code: "Digit1", shift: true }], {
    type: "ZoomToFit",
    target: { type: "All" },
  }),
  zoomCommand(
    "view.fitSelection",
    "command.view.fitSelection",
    [{ key: "2", code: "Digit2", shift: true }],
    { type: "ZoomToFit", target: { type: "Selection" } },
  ),
  zoomCommand(
    "view.fitArtboard",
    "command.view.fitArtboard",
    [{ key: "3", code: "Digit3", shift: true }],
    { type: "ZoomToFit", target: { type: "Artboard" } },
  ),
];

/** The zoom commands in menu order: the View menu and the status bar's zoom menu. */
export const zoomMenu: MenuSpec = {
  id: "view.zoom",
  titleKey: "menu.view.zoom",
  items: [
    "view.zoomIn",
    "view.zoomOut",
    "view.zoomTo100",
    "separator",
    "view.fitAll",
    "view.fitSelection",
    "view.fitArtboard",
  ],
};

/** The select tool's ID in the engine's tool registry (SPEC-EDT-002 FR-17). */
export const SELECT_TOOL = "chromavel.tool.select";
/** The hand tool's ID in the engine's tool registry (SPEC-EDT-003 FR-13). */
export const HAND_TOOL = "chromavel.tool.hand";
/** The creation tools' IDs in the engine's tool registry (SPEC-EDT-004 FR-1). */
export const RECTANGLE_TOOL = "chromavel.tool.rectangle";
export const ELLIPSE_TOOL = "chromavel.tool.ellipse";
export const LINE_TOOL = "chromavel.tool.line";
export const POLYGON_TOOL = "chromavel.tool.polygon";
export const STAR_TOOL = "chromavel.tool.star";
export const TEXT_TOOL = "chromavel.tool.text";
/** The artboard tool's ID (SPEC-EDT-012 FR-17). */
export const ARTBOARD_TOOL = "chromavel.tool.artboard";

/** A command that makes the engine's tool `tool` active; checked while it is. */
function toolCommand(
  id: CommandSpec["id"],
  titleKey: CommandSpec["titleKey"],
  tool: string,
  shortcut: Shortcut,
): CommandSpec {
  return {
    id,
    titleKey,
    scope: "editor",
    defaultShortcut: [shortcut],
    suspendInTextFields: true,
    isEnabled: (ctx) => ctx.services.client?.status === "ready",
    isChecked: (ctx) => ctx.services.client?.viewModels.tool.getState().state.active === tool,
    run: (ctx) => {
      ctx.services.client?.dispatch({ type: "SetTool", tool }).catch(() => undefined);
    },
  };
}

/** The tool commands (SPEC-EDT-003 FR-22, SPEC-EDT-002 and SPEC-EDT-004 section 8), by the
 * engine's tool ID. */
export const toolCommands: Record<string, CommandSpec> = {
  [SELECT_TOOL]: toolCommand("tool.select", "command.tool.select", SELECT_TOOL, { key: "v" }),
  [HAND_TOOL]: toolCommand("tool.hand", "command.tool.hand", HAND_TOOL, { key: "h" }),
  [RECTANGLE_TOOL]: toolCommand("tool.rectangle", "command.tool.rectangle", RECTANGLE_TOOL, {
    key: "r",
  }),
  [ELLIPSE_TOOL]: toolCommand("tool.ellipse", "command.tool.ellipse", ELLIPSE_TOOL, { key: "o" }),
  [LINE_TOOL]: toolCommand("tool.line", "command.tool.line", LINE_TOOL, { key: "l" }),
  [POLYGON_TOOL]: toolCommand("tool.polygon", "command.tool.polygon", POLYGON_TOOL, { key: "y" }),
  [STAR_TOOL]: toolCommand("tool.star", "command.tool.star", STAR_TOOL, { key: "y", shift: true }),
  [TEXT_TOOL]: toolCommand("tool.text", "command.tool.text", TEXT_TOOL, { key: "t" }),
  [ARTBOARD_TOOL]: toolCommand("tool.artboard", "command.tool.artboard", ARTBOARD_TOOL, {
    key: "a",
  }),
};

const commands: CommandSpec[] = [
  {
    id: "file.newDesign",
    titleKey: "command.file.newDesign",
    scope: "app",
    isEnabled: always,
    run: (ctx) => {
      ctx.openNewDesign();
    },
  },
  {
    id: "file.openFile",
    titleKey: "command.file.openFile",
    scope: "app",
    defaultShortcut: [{ key: "o", mod: true }],
    isEnabled: always,
    run: (ctx) => {
      ctx.openFile();
    },
  },
  {
    id: "file.saveToFile",
    titleKey: "command.file.saveToFile",
    scope: "editor",
    defaultShortcut: [{ key: "s", mod: true }],
    isEnabled: (ctx) => canSaveToFile(ctx.services.client),
    run: (ctx) => {
      const { client, ui } = ctx.services;
      const session = currentSession();
      if (!canSaveToFile(client) || session === null) return;
      const name = client.viewModels.documentInfo.getState().state?.name ?? "";
      void saveToFile({ session, name, ui, pickers: browserPickers() });
    },
  },
  {
    id: "file.export",
    titleKey: "command.file.export",
    scope: "editor",
    defaultShortcut: [{ key: "e", mod: true, shift: true }],
    isEnabled: (ctx) => canExport(ctx.services.client),
    // While an export runs, the dialog opens in its running state (FR-27).
    run: (ctx) => {
      if (canExport(ctx.services.client)) ctx.services.ui.getState().setExportOpen(true);
    },
  },
  {
    id: "file.rename",
    titleKey: "command.file.rename",
    scope: "editor",
    isEnabled: (ctx) => canRename(ctx.services.client),
    run: (ctx) => {
      if (canRename(ctx.services.client)) ctx.services.ui.getState().setRenamingDesign(true);
    },
  },
  {
    id: "file.home",
    titleKey: "command.file.home",
    scope: "editor",
    isEnabled: always,
    run: (ctx) => {
      ctx.goHome();
    },
  },
  {
    id: "file.placeImage",
    titleKey: "command.file.placeImage",
    scope: "editor",
    defaultShortcut: [{ key: "k", mod: true, shift: true }],
    isEnabled: (ctx) => canPlace(ctx.services.client),
    run: (ctx) => {
      const { client, ui } = ctx.services;
      if (canPlace(client)) pickImages(client, ui);
    },
  },
  // SPEC-EDT-008 FR-36: `Alt` + a letter is matched by the physical key, as the align
  // commands' are, since `Alt` changes the character on Apple platforms.
  panelCommand("left", "view.toggleLayersPanel", "command.view.toggleLayersPanel", {
    key: "l",
    code: "KeyL",
    alt: true,
  }),
  panelCommand("right", "view.togglePropertiesPanel", "command.view.togglePropertiesPanel", {
    key: "p",
    code: "KeyP",
    alt: true,
  }),
  {
    // SPEC-EDT-006 section 7: both panels back to their default widths.
    id: "view.resetPanels",
    titleKey: "command.view.resetPanels",
    scope: "editor",
    isEnabled: always,
    run: (ctx) => {
      ctx.services.preferences.getState().resetPanels();
    },
  },
  {
    // SPEC-IMG-001 section 8: held, so in no menu; enabled when the Adjust section is shown,
    // which is for a selection of images only.
    id: "view.showOriginal",
    titleKey: "command.view.showOriginal",
    scope: "editor",
    defaultShortcut: [{ key: "\\" }],
    suspendInTextFields: true,
    // Held, so it cannot be run from a list (SPEC-EDT-011 FR-43).
    palette: false,
    isEnabled: (ctx) => imagesSelected(ctx.services.client),
    run: (ctx) => {
      holdCompare(ctx.services);
    },
    release: (ctx) => {
      releaseCompare(ctx.services);
    },
  },
  themeCommand("system", "command.view.theme.system"),
  themeCommand("light", "command.view.theme.light"),
  themeCommand("dark", "command.view.theme.dark"),
  {
    id: "view.nextRegion",
    titleKey: "command.view.nextRegion",
    scope: "app",
    defaultShortcut: [{ key: "F6" }],
    isEnabled: always,
    run: () => {
      moveToRegion("forward");
    },
  },
  {
    id: "view.previousRegion",
    titleKey: "command.view.previousRegion",
    scope: "app",
    defaultShortcut: [{ key: "F6", shift: true }],
    isEnabled: always,
    run: () => {
      moveToRegion("backward");
    },
  },
  {
    // SPEC-EDT-011 FR-42: on every screen, listing what that screen offers. Inside a modal
    // dialog no shortcut runs, so it cannot open over one; the palette closes itself on
    // `Mod`+`K`.
    id: "help.commandPalette",
    titleKey: "command.help.commandPalette",
    scope: "app",
    defaultShortcut: [{ key: "k", mod: true }],
    palette: false,
    isEnabled: always,
    run: (ctx) => {
      ctx.services.ui.getState().setPalette(ctx);
    },
  },
  {
    // SPEC-EDT-008 FR-39 – FR-42: on every screen, listing what that screen offers.
    id: "help.shortcuts",
    titleKey: "command.help.shortcuts",
    scope: "app",
    defaultShortcut: [
      { key: "/", code: "Slash", mod: true },
      { key: "?", code: "Slash", shift: true },
    ],
    suspendInTextFields: true,
    isEnabled: always,
    run: (ctx) => {
      ctx.services.ui.getState().setShortcutsOpen(ctx.scope);
    },
  },
  {
    id: "help.about",
    titleKey: "command.help.about",
    scope: "app",
    isEnabled: always,
    run: (ctx) => {
      ctx.services.ui.getState().setAboutOpen(true);
    },
  },
];

export function registerAppCommands(registry: CommandRegistry) {
  for (const spec of [
    ...commands,
    ...historyCommands,
    ...clipboardCommands,
    ...selectionCommands,
    ...arrangeCommands,
    ...alignCommands,
    ...layerCommands,
    ...zoomCommands,
    ...viewCommands,
    ...Object.values(toolCommands),
  ]) {
    registry.registerCommand(spec);
  }
}

export const appMenus: MenuSpec[] = [
  {
    id: "file",
    titleKey: "menu.file",
    // SPEC-EDT-009 section 3; commands of the editor are left out on the home screen.
    items: [
      "file.newDesign",
      "file.openFile",
      "separator",
      "file.saveToFile",
      "file.export",
      "file.rename",
      "separator",
      "file.placeImage",
      "separator",
      "file.home",
    ],
  },
  {
    id: "edit",
    titleKey: "menu.edit",
    // SPEC-EDT-008 FR-34.
    items: [
      "edit.undo",
      "edit.redo",
      "separator",
      "edit.cut",
      "edit.copy",
      "edit.paste",
      "edit.pasteInPlace",
      "edit.duplicate",
      "edit.delete",
      "separator",
      "edit.selectAll",
      "edit.deselectAll",
      "separator",
      "edit.rename",
    ],
  },
  {
    id: "arrange",
    titleKey: "menu.arrange",
    items: [
      "arrange.bringToFront",
      "arrange.bringForward",
      "arrange.sendBackward",
      "arrange.sendToBack",
      "separator",
      "arrange.group",
      "arrange.ungroup",
      "separator",
      "arrange.toggleVisible",
      "arrange.toggleLocked",
      "separator",
      "arrange.flipHorizontal",
      "arrange.flipVertical",
      "separator",
      "arrange.rotateClockwise",
      "arrange.rotateCounterClockwise",
      "separator",
      { submenu: alignMenu },
    ],
  },
  {
    id: "view",
    titleKey: "menu.view",
    items: [
      "view.toggleLayersPanel",
      "view.togglePropertiesPanel",
      "separator",
      "view.resetPanels",
      "separator",
      {
        submenu: {
          id: "view.theme",
          titleKey: "menu.view.theme",
          selection: "single",
          items: ["view.theme.system", "view.theme.light", "view.theme.dark"],
        },
      },
      "separator",
      ...zoomMenu.items,
      "separator",
      ...viewAidItems,
      "separator",
      "view.nextRegion",
      "view.previousRegion",
    ],
  },
  {
    id: "help",
    titleKey: "menu.help",
    items: ["help.commandPalette", "separator", "help.shortcuts", "help.about"],
  },
];
