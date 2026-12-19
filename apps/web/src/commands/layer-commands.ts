// The layer commands of SPEC-EDT-005 (FR-26 – FR-33): duplicate, delete, rename, the four
// order commands, group, ungroup, show/hide and lock/unlock. Each acts on the selection
// through an existing engine command and announces what it did once the engine has done it.
// They are editor commands, not panel internals: they run with the panel closed and with
// focus on the canvas.

import type { Command, LayerRow } from "@chromavel/engine-client";

import { t } from "../i18n/messages";
import type { LayerActionKind } from "../stores/ui";
import type { CommandContext } from "./context";
import type { CommandId, CommandSpec, MenuSpec, Shortcut } from "./registry";

/** The selected rows, in selection order, from the `LayerTree` view model. */
export function selectedRows(ctx: CommandContext): LayerRow[] {
  const client = ctx.services.client;
  if (client === null) return [];
  const { byId } = client.viewModels.layerTree.getState();
  return client.viewModels.selection.getState().state.ids.flatMap((id) => {
    const row = byId.get(id);
    return row === undefined ? [] : [row];
  });
}

/** FR-29: an open document that is not read-only, and a selection that is not empty. */
function editable(ctx: CommandContext): boolean {
  const client = ctx.services.client;
  if (client?.status !== "ready") return false;
  const info = client.viewModels.documentInfo.getState().state;
  return (
    info !== null && !info.readOnly && client.viewModels.selection.getState().state.ids.length > 0
  );
}

/** What a layer command sends, and what it announces once the engine has done it. */
interface Action {
  command: Command;
  announce: LayerActionKind;
}

interface LayerCommand {
  id: CommandId;
  titleKey: CommandSpec["titleKey"];
  shortcuts: Shortcut[];
  /** What else the command needs, besides FR-29's common rule. */
  needs?: (rows: LayerRow[]) => boolean;
  /** The action for these selected rows. */
  action: (rows: LayerRow[]) => Action;
}

function layerCommand({ id, titleKey, shortcuts, needs, action }: LayerCommand): CommandSpec {
  return {
    id,
    titleKey,
    scope: "editor",
    defaultShortcut: shortcuts,
    suspendInTextFields: true,
    isEnabled: (ctx) => editable(ctx) && (needs?.(selectedRows(ctx)) ?? true),
    run: (ctx) => {
      const rows = selectedRows(ctx);
      const { command, announce } = action(rows);
      ctx.services.client
        ?.dispatch(command)
        .then(() => {
          ctx.services.ui.getState().announce(announce, { count: rows.length });
        })
        .catch(() => undefined);
    },
  };
}

/** FR-27: hide every selected node when any is visible, otherwise show them all. */
function toggleVisible(rows: LayerRow[]): Action {
  const hide = rows.some((row) => row.visible);
  return {
    command: { type: "SetProps", patch: { visible: !hide } },
    announce: hide ? "hidden" : "shown",
  };
}

/** FR-27: lock every selected node when any is unlocked, otherwise unlock them all. */
function toggleLocked(rows: LayerRow[]): Action {
  const lock = rows.some((row) => !row.locked);
  return {
    command: { type: "SetProps", patch: { locked: lock } },
    announce: lock ? "locked" : "unlocked",
  };
}

/** `Mod` with `key`; `code` for the bracket keys, whose character depends on the layout. */
function mod(key: string, options: { code?: string; shift?: boolean } = {}): Shortcut {
  return { key, mod: true, ...options };
}

export const layerCommands: CommandSpec[] = [
  layerCommand({
    id: "edit.duplicate",
    titleKey: "command.edit.duplicate",
    shortcuts: [mod("d")],
    action: () => ({ command: { type: "Duplicate" }, announce: "duplicated" }),
  }),
  layerCommand({
    id: "edit.delete",
    titleKey: "command.edit.delete",
    shortcuts: [{ key: "Delete" }, { key: "Backspace" }],
    action: () => ({ command: { type: "DeleteNodes" }, announce: "deleted" }),
  }),
  {
    // FR-28: the panel opens, reveals the node and starts renaming it; the rename field
    // sends the name and announces it (FR-18).
    id: "edit.rename",
    titleKey: "command.edit.rename",
    scope: "editor",
    defaultShortcut: [{ key: "F2" }],
    suspendInTextFields: true,
    isEnabled: (ctx) => editable(ctx) && selectedRows(ctx).length === 1,
    run: (ctx) => {
      const [row] = selectedRows(ctx);
      if (row === undefined) return;
      const preferences = ctx.services.preferences.getState();
      if (!preferences.panels.left.open) preferences.togglePanel("left");
      ctx.services.ui.getState().setRenaming(row.id);
    },
  },
  layerCommand({
    id: "arrange.bringToFront",
    titleKey: "command.arrange.bringToFront",
    shortcuts: [mod("]", { code: "BracketRight", shift: true })],
    action: () => ({
      command: { type: "Reorder", to: { type: "Front" } },
      announce: "broughtToFront",
    }),
  }),
  layerCommand({
    id: "arrange.bringForward",
    titleKey: "command.arrange.bringForward",
    shortcuts: [mod("]", { code: "BracketRight" })],
    action: () => ({
      command: { type: "Reorder", to: { type: "Forward" } },
      announce: "broughtForward",
    }),
  }),
  layerCommand({
    id: "arrange.sendBackward",
    titleKey: "command.arrange.sendBackward",
    shortcuts: [mod("[", { code: "BracketLeft" })],
    action: () => ({
      command: { type: "Reorder", to: { type: "Backward" } },
      announce: "sentBackward",
    }),
  }),
  layerCommand({
    id: "arrange.sendToBack",
    titleKey: "command.arrange.sendToBack",
    shortcuts: [mod("[", { code: "BracketLeft", shift: true })],
    action: () => ({ command: { type: "Reorder", to: { type: "Back" } }, announce: "sentToBack" }),
  }),
  layerCommand({
    id: "arrange.group",
    titleKey: "command.arrange.group",
    shortcuts: [mod("g")],
    needs: (rows) => rows.every((row) => row.kind !== "artboard"),
    action: () => ({
      command: { type: "Group", name: t("layers.groupName") },
      announce: "grouped",
    }),
  }),
  layerCommand({
    id: "arrange.ungroup",
    titleKey: "command.arrange.ungroup",
    shortcuts: [mod("g", { shift: true })],
    needs: (rows) => rows.every((row) => row.kind === "group"),
    action: () => ({ command: { type: "Ungroup" }, announce: "ungrouped" }),
  }),
  layerCommand({
    id: "arrange.toggleVisible",
    titleKey: "command.arrange.toggleVisible",
    shortcuts: [mod("h", { shift: true })],
    action: toggleVisible,
  }),
  layerCommand({
    id: "arrange.toggleLocked",
    titleKey: "command.arrange.toggleLocked",
    shortcuts: [mod("l", { shift: true })],
    action: toggleLocked,
  }),
];

/** The layers panel's context menu (FR-20), with the clipboard first (SPEC-EDT-008 FR-44). */
export const layersContextMenu: MenuSpec = {
  id: "layers.context",
  titleKey: "layers.menu",
  items: [
    "edit.cut",
    "edit.copy",
    "edit.paste",
    "edit.pasteInPlace",
    "separator",
    "edit.rename",
    "edit.duplicate",
    "edit.delete",
    "separator",
    "arrange.group",
    "arrange.ungroup",
    "separator",
    "arrange.toggleVisible",
    "arrange.toggleLocked",
    "separator",
    "arrange.bringToFront",
    "arrange.bringForward",
    "arrange.sendBackward",
    "arrange.sendToBack",
  ],
};
