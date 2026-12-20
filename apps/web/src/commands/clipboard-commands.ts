// The clipboard commands of SPEC-EDT-008 (FR-32, FR-33, the first table of section 3):
// "Cut", "Copy", "Paste", "Paste in place" and "Paste here". `Mod`+`V` is delivered by the browser as a
// `paste` event (FR-26), so "Paste"'s shortcut is `native`: shown in menus, left alone by the
// shortcut handler. While a text is edited, "Cut", "Copy" and "Paste" act on the text and
// "Paste in place" and "Paste here" are disabled (FR-30). "Paste here" pastes at the point
// where the canvas's context menu was opened, and is offered only there (FR-29, FR-47).

import type { EngineClient } from "@chromavel/engine-client";

import { copySelection, pasteFromCommand } from "../features/clipboard/clipboard";
import type { CommandContext } from "./context";
import type { CommandSpec } from "./registry";

/** A ready engine with an open document. */
function openClient(ctx: CommandContext): EngineClient | null {
  const client = ctx.services.client;
  if (client?.status !== "ready") return null;
  return client.viewModels.documentInfo.getState().state === null ? null : client;
}

/** An open document that is not read-only (FR-33). */
function writable(ctx: CommandContext): EngineClient | null {
  const client = openClient(ctx);
  return client?.viewModels.documentInfo.getState().state?.readOnly === false ? client : null;
}

function editingText(client: EngineClient): boolean {
  return client.viewModels.tool.getState().state.textInput !== undefined;
}

function hasSelection(client: EngineClient): boolean {
  return client.viewModels.selection.getState().state.ids.length > 0;
}

export const clipboardCommands: CommandSpec[] = [
  {
    id: "edit.cut",
    titleKey: "command.edit.cut",
    scope: "editor",
    defaultShortcut: [{ key: "x", mod: true }],
    suspendInTextFields: true,
    isEnabled: (ctx) => {
      const client = writable(ctx);
      return client !== null && (editingText(client) || hasSelection(client));
    },
    run: (ctx) => {
      const client = writable(ctx);
      if (client !== null) void copySelection(client, ctx.services.ui, true);
    },
  },
  {
    // Copying changes nothing, so it is enabled in read-only sessions (FR-33).
    id: "edit.copy",
    titleKey: "command.edit.copy",
    scope: "editor",
    defaultShortcut: [{ key: "c", mod: true }],
    suspendInTextFields: true,
    isEnabled: (ctx) => {
      const client = openClient(ctx);
      return client !== null && (editingText(client) || hasSelection(client));
    },
    run: (ctx) => {
      const client = openClient(ctx);
      if (client !== null) void copySelection(client, ctx.services.ui);
    },
  },
  {
    id: "edit.paste",
    titleKey: "command.edit.paste",
    scope: "editor",
    defaultShortcut: [{ key: "v", mod: true, native: true }],
    suspendInTextFields: true,
    isEnabled: (ctx) => writable(ctx) !== null,
    run: (ctx) => {
      const client = writable(ctx);
      if (client === null) return;
      const { ui, applePlatform } = ctx.services;
      void pasteFromCommand(client, ui, { type: "Auto" }, applePlatform);
    },
  },
  {
    id: "edit.pasteInPlace",
    titleKey: "command.edit.pasteInPlace",
    scope: "editor",
    defaultShortcut: [{ key: "v", mod: true, shift: true }],
    suspendInTextFields: true,
    isEnabled: (ctx) => {
      const client = writable(ctx);
      return client !== null && !editingText(client);
    },
    run: (ctx) => {
      const client = writable(ctx);
      if (client === null) return;
      const { ui, applePlatform } = ctx.services;
      void pasteFromCommand(client, ui, { type: "InPlace" }, applePlatform);
    },
  },
  {
    id: "edit.pasteHere",
    titleKey: "command.edit.pasteHere",
    scope: "editor",
    // It needs the point of a context menu (SPEC-EDT-011 FR-43).
    palette: false,
    isEnabled: (ctx) => {
      const client = writable(ctx);
      return (
        client !== null && !editingText(client) && ctx.services.ui.getState().contextPoint !== null
      );
    },
    run: (ctx) => {
      const client = writable(ctx);
      const { ui, applePlatform } = ctx.services;
      const point = ui.getState().contextPoint;
      if (client === null || point === null) return;
      void pasteFromCommand(client, ui, { type: "At", canvas: point }, applePlatform);
    },
  },
];
