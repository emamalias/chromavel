// The view commands of SPEC-EDT-011 (FR-51 – FR-54, section 8): the six toggles, the units,
// the snap targets, the two dialogs and "Clear guides". Toggles send `SetViewOptions` with
// the opposite of what the `ViewOptions` view model reports and are checked from it, so a
// menu shows the engine's state, never an optimistic one.

import type { EngineClient, Unit, ViewOptions } from "@chromavel/engine-client";

import { t } from "../i18n/messages";
import type { CommandContext } from "./context";
import type { CommandSpec, MenuSpec, Shortcut } from "./registry";

/** The view options that are on or off. */
export type ViewFlag = {
  [K in keyof ViewOptions]: ViewOptions[K] extends boolean ? K : never;
}[keyof ViewOptions];

/** The engine client, when it is ready. */
function readyClient(ctx: CommandContext): EngineClient | null {
  const client = ctx.services.client;
  return client?.status === "ready" ? client : null;
}

const ready = (ctx: CommandContext) => readyClient(ctx) !== null;

/** The options the engine last reported; `null` until it is ready. */
export function viewOptions(ctx: CommandContext): ViewOptions | null {
  return readyClient(ctx)?.viewModels.viewOptions.getState().state.options ?? null;
}

function hasDocument(ctx: CommandContext): boolean {
  return readyClient(ctx)?.viewModels.documentInfo.getState().state != null;
}

/** A toggle of `option`, announced as "<title> on" or "<title> off" (FR-54). */
function toggle(
  id: CommandSpec["id"],
  titleKey: CommandSpec["titleKey"],
  option: ViewFlag,
  shortcut?: Shortcut,
): CommandSpec {
  return {
    id,
    titleKey,
    scope: "editor",
    ...(shortcut === undefined ? {} : { defaultShortcut: [shortcut], suspendInTextFields: true }),
    isEnabled: ready,
    isChecked: (ctx) => viewOptions(ctx)?.[option] === true,
    run: (ctx) => {
      const client = readyClient(ctx);
      const options = viewOptions(ctx);
      if (client === null || options === null) return;
      const on = !options[option];
      client
        .dispatch({ type: "SetViewOptions", options: { [option]: on } })
        .then(() => {
          ctx.services.ui.getState().announce(on ? "optionOn" : "optionOff", { name: t(titleKey) });
        })
        .catch(() => undefined);
    },
  };
}

function unitCommand(unit: Unit, titleKey: CommandSpec["titleKey"]): CommandSpec {
  return {
    id: `view.unit.${unit}`,
    titleKey,
    scope: "editor",
    isEnabled: ready,
    isChecked: (ctx) => viewOptions(ctx)?.unit === unit,
    run: (ctx) => {
      readyClient(ctx)
        ?.dispatch({ type: "SetViewOptions", options: { unit } })
        .catch(() => undefined);
    },
  };
}

/** Why "Clear guides" cannot run with a document open, or `null` when it can. */
function clearReason(ctx: CommandContext): string | null {
  const client = readyClient(ctx);
  const info = client?.viewModels.documentInfo.getState().state;
  if (client === null || info == null) return null;
  if (info.readOnly) return t("error.session.read_only");
  return client.viewModels.guides.getState().state.guides.length === 0 ? t("guides.empty") : null;
}

export const viewCommands: CommandSpec[] = [
  toggle("view.toggleRulers", "command.view.toggleRulers", "rulers", {
    key: "R",
    code: "KeyR",
    shift: true,
  }),
  toggle("view.toggleGrid", "command.view.toggleGrid", "grid", {
    key: "'",
    code: "Quote",
    mod: true,
  }),
  toggle("view.togglePixelGrid", "command.view.togglePixelGrid", "pixelGrid", {
    key: "'",
    code: "Quote",
    mod: true,
    shift: true,
  }),
  toggle("view.toggleGuides", "command.view.toggleGuides", "guides", {
    key: ";",
    code: "Semicolon",
    mod: true,
  }),
  toggle("view.toggleGuidesLocked", "command.view.toggleGuidesLocked", "guidesLocked", {
    key: ";",
    code: "Semicolon",
    mod: true,
    alt: true,
  }),
  toggle("view.toggleSnapping", "command.view.toggleSnapping", "snapping", {
    key: ";",
    code: "Semicolon",
    mod: true,
    shift: true,
  }),
  unitCommand("px", "command.view.unit.px"),
  unitCommand("mm", "command.view.unit.mm"),
  unitCommand("cm", "command.view.unit.cm"),
  unitCommand("in", "command.view.unit.in"),
  unitCommand("pt", "command.view.unit.pt"),
  toggle("view.snap.guides", "command.view.snap.guides", "snapGuides"),
  toggle("view.snap.grid", "command.view.snap.grid", "snapGrid"),
  toggle("view.snap.objects", "command.view.snap.objects", "snapObjects"),
  {
    id: "view.gridSettings",
    titleKey: "command.view.gridSettings",
    scope: "editor",
    isEnabled: ready,
    run: (ctx) => {
      ctx.services.ui.getState().setGridSettingsOpen(true);
    },
  },
  {
    id: "view.guides",
    titleKey: "command.view.guides",
    scope: "editor",
    isEnabled: hasDocument,
    run: (ctx) => {
      ctx.services.ui.getState().setGuidesOpen(true);
    },
  },
  {
    id: "view.clearGuides",
    titleKey: "command.view.clearGuides",
    scope: "editor",
    isEnabled: (ctx) => hasDocument(ctx) && clearReason(ctx) === null,
    disabledReason: clearReason,
    run: (ctx) => {
      readyClient(ctx)
        ?.dispatch({ type: "ClearGuides" })
        .then(() => {
          ctx.services.ui.getState().announce("guidesCleared");
        })
        .catch(() => undefined);
    },
  },
];

/** The units, in the View menu and in the rulers' corner (FR-9). */
export const unitsMenu: MenuSpec = {
  id: "view.units",
  titleKey: "menu.view.units",
  selection: "single",
  items: ["view.unit.px", "view.unit.mm", "view.unit.cm", "view.unit.in", "view.unit.pt"],
};

/** The View menu's two groups of FR-52, separated. */
export const viewAidItems: MenuSpec["items"] = [
  "view.toggleRulers",
  "view.toggleGrid",
  "view.togglePixelGrid",
  "view.toggleGuides",
  "view.toggleGuidesLocked",
  "view.toggleSnapping",
  "separator",
  { submenu: unitsMenu },
  {
    submenu: {
      id: "view.snapTo",
      titleKey: "menu.view.snapTo",
      selection: "multiple",
      items: ["view.snap.guides", "view.snap.grid", "view.snap.objects"],
    },
  },
  "view.gridSettings",
  "view.guides",
  "view.clearGuides",
];
