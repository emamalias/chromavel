// The commands and menus of M1.5 (SPEC-EDT-010 FR-16, FR-17, section 7).

import type { ThemeChoice } from "../stores/theme";
import type { PanelSide } from "../stores/ui";
import { moveToRegion } from "./regions";
import type { CommandRegistry, CommandSpec, MenuSpec } from "./registry";

const always = () => true;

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

function panelCommand(side: PanelSide, id: CommandSpec["id"], titleKey: CommandSpec["titleKey"]) {
  return {
    id,
    titleKey,
    scope: "editor",
    isEnabled: always,
    isChecked: (ctx) => ctx.services.ui.getState().panels[side],
    run: (ctx) => {
      ctx.services.ui.getState().togglePanel(side);
    },
  } satisfies CommandSpec;
}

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
  panelCommand("left", "view.toggleLayersPanel", "command.view.toggleLayersPanel"),
  panelCommand("right", "view.togglePropertiesPanel", "command.view.togglePropertiesPanel"),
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
  for (const spec of commands) registry.registerCommand(spec);
}

export const appMenus: MenuSpec[] = [
  { id: "file", titleKey: "menu.file", items: ["file.newDesign"] },
  {
    id: "view",
    titleKey: "menu.view",
    items: [
      "view.toggleLayersPanel",
      "view.togglePropertiesPanel",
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
      "view.nextRegion",
      "view.previousRegion",
    ],
  },
  { id: "help", titleKey: "menu.help", items: ["help.about"] },
];
