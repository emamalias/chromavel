// @vitest-environment jsdom
// SPEC-EDT-010 T-6, menus: generated from the registry; editor commands hidden on other
// screens; disabled commands disabled; the theme as one choice; shortcuts shown; the About
// dialog opens from Help and closes with Escape, returning focus. SPEC-EDT-008 T-18: every
// menu shows its commands' shortcuts on both platforms.
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, test, vi } from "vitest";

import { appMenus, registerAppCommands, zoomMenu } from "../commands/app-commands";
import { canvasMenu, canvasSelectionMenu } from "../commands/context-menus";
import { layersContextMenu } from "../commands/layer-commands";
import { type MenuSpec, shortcutsFor } from "../commands/registry";
import { formatShortcut } from "../commands/shortcuts";
import { t } from "../i18n/messages";
import { testContext, testServices } from "../test/services";
import { AboutDialog } from "./AboutDialog";
import { MenuBar } from "./MenuBar";
import { ServicesContext } from "./services";

function setup(scope: "app" | "editor", menus: MenuSpec[] = appMenus) {
  const services = testServices();
  registerAppCommands(services.commands);
  const run = vi.fn();
  services.commands.registerCommand({
    id: "test.editorOnly",
    titleKey: "command.file.newDesign",
    scope: "editor",
    defaultShortcut: [{ key: "F6", shift: true }],
    isEnabled: () => true,
    run,
  });
  services.commands.registerCommand({
    id: "test.disabled",
    titleKey: "command.help.about",
    scope: "app",
    isEnabled: () => false,
    run,
  });
  const ctx = testContext(scope, services);
  render(
    <ServicesContext value={services}>
      <MenuBar menus={menus} ctx={ctx} />
      <AboutDialog />
    </ServicesContext>,
  );
  return { services, run, user: userEvent.setup() };
}

const testMenus: MenuSpec[] = [
  { id: "editor", titleKey: "menu.view", items: ["test.editorOnly"] },
  { id: "mixed", titleKey: "menu.help", items: ["test.disabled", "separator", "test.editorOnly"] },
];

test("t6 the menu bar is a toolbar of the registry's menus", async () => {
  const { user } = setup("app");
  const bar = screen.getByRole("toolbar", { name: "Menus" });
  const buttons = within(bar).getAllByRole("button");
  expect(buttons.map((button) => button.textContent)).toEqual(["File", "View", "Help"]);

  await user.click(within(bar).getByRole("button", { name: "File" }));
  const items = within(screen.getByRole("menu")).getAllByRole("menuitem");
  expect(items.map((item) => item.textContent)).toEqual(["New design…", "Open file…Ctrl+O"]);
});

test("t6 editor commands do not appear on other screens; empty menus are left out", async () => {
  const { user } = setup("app", testMenus);
  const buttons = within(screen.getByRole("toolbar")).getAllByRole("button");
  expect(buttons.map((button) => button.textContent)).toEqual(["Help"]);
  await user.click(screen.getByRole("button", { name: "Help" }));
  expect(within(screen.getByRole("menu")).getAllByRole("menuitem")).toHaveLength(1);
  expect(screen.queryByRole("separator")).toBeNull();
});

test("t6 disabled commands are shown disabled and do not run; items show shortcuts", async () => {
  const { user, run } = setup("editor", testMenus);
  await user.click(screen.getByRole("button", { name: "Help" }));
  const disabled = screen.getByRole("menuitem", { name: "About Chromavel" });
  const editorOnly = screen.getByRole("menuitem", { name: /^New design/ });
  expect(disabled.getAttribute("aria-disabled")).toBe("true");
  expect(editorOnly.textContent).toContain("Shift+F6");
  expect(screen.getByRole("separator")).toBeDefined();
  await user.click(disabled);
  expect(run).not.toHaveBeenCalled();
  await user.click(editorOnly);
  expect(run).toHaveBeenCalledOnce();
});

test("t6 the theme submenu is one choice that shows and sets the theme", async () => {
  const { services, user } = setup("app");
  await user.click(screen.getByRole("button", { name: "View" }));
  await user.keyboard("{ArrowDown}{ArrowRight}");
  const choices = await screen.findAllByRole("menuitemradio");
  expect(choices.map((item) => [item.textContent, item.getAttribute("aria-checked")])).toEqual([
    ["System", "true"],
    ["Light", "false"],
    ["Dark", "false"],
  ]);
  await user.click(screen.getByRole("menuitemradio", { name: "Dark" }));
  expect(services.theme.getState().theme).toBe("dark");
  await waitFor(() => {
    expect(screen.queryByRole("menu")).toBeNull();
  });

  await user.click(screen.getByRole("button", { name: "View" }));
  await user.keyboard("{ArrowDown}{ArrowRight}");
  const dark = await screen.findByRole("menuitemradio", { name: "Dark" });
  expect(dark.getAttribute("aria-checked")).toBe("true");
});

test("t6 About opens from Help with the engine state and closes with Escape", async () => {
  const { services, user } = setup("app");
  const help = screen.getByRole("button", { name: "Help" });
  await user.click(help);
  await user.click(screen.getByRole("menuitem", { name: "About Chromavel" }));
  const dialog = await screen.findByRole("dialog", { name: "About Chromavel" });
  expect(dialog.textContent).toContain("MIT License");
  expect(dialog.textContent).toContain("Starting the engine…");

  services.engine.setState({
    status: "ready",
    info: { version: "0.1.0", buildHash: "abc1234", protocol: 1, graphicsBackend: "webgl2" },
  });
  await waitFor(() => {
    expect(dialog.textContent).toContain("abc1234");
  });
  expect(dialog.textContent).toContain("WebGL 2");

  await user.keyboard("{Escape}");
  await waitFor(() => {
    expect(screen.queryByRole("dialog")).toBeNull();
  });
  expect(services.ui.getState().aboutOpen).toBe(false);
  await waitFor(() => {
    expect(document.activeElement).toBe(help);
  });
});

/** Every `MenuSpec` of the application: the menu bar's, their submenus, and the menus
 * shown elsewhere. */
function allMenus(): MenuSpec[] {
  const result: MenuSpec[] = [];
  const visit = (menu: MenuSpec) => {
    result.push(menu);
    for (const item of menu.items) if (typeof item === "object") visit(item.submenu);
  };
  for (const menu of [...appMenus, zoomMenu, layersContextMenu, canvasSelectionMenu, canvasMenu]) {
    visit(menu);
  }
  return result;
}

test("SPEC-EDT-008 t18 every menu item shows its command's first shortcut on the platform", async () => {
  for (const apple of [false, true]) {
    for (const menu of allMenus()) {
      const services = { ...testServices(), applePlatform: apple };
      registerAppCommands(services.commands);
      const ctx = testContext("editor", services);
      const { unmount } = render(
        <ServicesContext value={services}>
          <MenuBar menus={[menu]} ctx={ctx} />
        </ServicesContext>,
      );
      const user = userEvent.setup();
      await user.click(screen.getByRole("button", { name: t(menu.titleKey) }));
      // Toggles and choices are `menuitemcheckbox` and `menuitemradio`.
      const items = screen.getByRole("menu").querySelectorAll('[role^="menuitem"]');
      expect(items.length, menu.id).toBeGreaterThan(0);
      for (const item of items) {
        const id = item.getAttribute("data-key") ?? "";
        const spec = services.commands.getCommand(id);
        if (spec === undefined) continue; // A submenu's item.
        const first = shortcutsFor(spec, apple)[0];
        const shown = item.querySelector("kbd")?.textContent ?? null;
        expect(shown, `${menu.id} ${id}`).toBe(
          first === undefined ? null : formatShortcut(first, apple),
        );
      }
      await user.keyboard("{Escape}");
      unmount();
    }
  }
});
