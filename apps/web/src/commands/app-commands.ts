// The commands and menus of M1.5 (SPEC-EDT-010 FR-16, FR-17, section 7). The panel toggles
// and region navigation join them with the editor layout.

import type { ThemeChoice } from "../stores/theme";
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
  themeCommand("system", "command.view.theme.system"),
  themeCommand("light", "command.view.theme.light"),
  themeCommand("dark", "command.view.theme.dark"),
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
      {
        submenu: {
          id: "view.theme",
          titleKey: "menu.view.theme",
          selection: "single",
          items: ["view.theme.system", "view.theme.light", "view.theme.dark"],
        },
      },
    ],
  },
  { id: "help", titleKey: "menu.help", items: ["help.about"] },
];
