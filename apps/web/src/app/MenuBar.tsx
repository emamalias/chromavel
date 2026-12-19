// The menu bar (SPEC-EDT-010 FR-8, FR-15, FR-17, FR-18): a toolbar of menu buttons, each
// menu generated from a MenuSpec and the command registry. Commands the screen does not
// offer are left out; disabled commands are shown disabled; checkable commands are shown as
// a choice or as toggles; items show their shortcut.

import {
  Button,
  Menu,
  MenuItem,
  MenuSection,
  MenuSeparator,
  MenuTrigger,
  SubmenuTrigger,
  Toolbar,
} from "@chromavel/ui";
import type { ReactNode } from "react";
import { useStore } from "zustand";

import type { CommandContext } from "../commands/context";
import { type CommandSpec, type MenuSpec, shortcutsFor } from "../commands/registry";
import { formatShortcut } from "../commands/shortcuts";
import { t } from "../i18n/messages";

type Entry = { kind: "command"; spec: CommandSpec } | { kind: "submenu"; menu: MenuSpec };

/** The menu's entries offered in `ctx`, in groups split at separators; empty groups dropped. */
function groups(menu: MenuSpec, ctx: CommandContext): Entry[][] {
  const result: Entry[][] = [[]];
  for (const item of menu.items) {
    if (item === "separator") {
      result.push([]);
    } else if (typeof item === "string") {
      const spec = ctx.services.commands.getCommand(item);
      if (spec === undefined) throw new Error(`menu ${menu.id} names unknown command ${item}`);
      if (spec.scope === "app" || spec.scope === ctx.scope) {
        result.at(-1)?.push({ kind: "command", spec });
      }
    } else if (groups(item.submenu, ctx).length > 0) {
      result.at(-1)?.push({ kind: "submenu", menu: item.submenu });
    }
  }
  return result.filter((group) => group.length > 0);
}

function CommandItem({ spec, ctx }: { spec: CommandSpec; ctx: CommandContext }) {
  const shortcut = shortcutsFor(spec, ctx.services.applePlatform)[0];
  return (
    <MenuItem
      id={spec.id}
      isDisabled={!spec.isEnabled(ctx)}
      onAction={() => {
        ctx.services.commands.runCommand(spec.id, ctx);
      }}
      {...(shortcut === undefined
        ? {}
        : { shortcut: formatShortcut(shortcut, ctx.services.applePlatform) })}
    >
      {spec.title?.(ctx) ?? t(spec.titleKey)}
    </MenuItem>
  );
}

export function MenuEntries({ menu, ctx }: { menu: MenuSpec; ctx: CommandContext }): ReactNode {
  return groups(menu, ctx).map((group, index) => {
    const checkable = group.every((entry) => entry.kind === "command" && entry.spec.isChecked);
    const key = `group-${String(index)}`;
    const items = group.map((entry) =>
      entry.kind === "command" ? (
        <CommandItem key={entry.spec.id} spec={entry.spec} ctx={ctx} />
      ) : (
        <SubmenuTrigger key={entry.menu.id}>
          <MenuItem id={entry.menu.id}>{t(entry.menu.titleKey)}</MenuItem>
          <Menu isSubmenu>
            <MenuEntries menu={entry.menu} ctx={ctx} />
          </Menu>
        </SubmenuTrigger>
      ),
    );
    const separator = index > 0 && <MenuSeparator key={`${key}-separator`} />;
    if (!checkable) return [separator, ...items];
    const selected = group.flatMap((entry) =>
      entry.kind === "command" && entry.spec.isChecked?.(ctx) === true ? [entry.spec.id] : [],
    );
    return [
      separator,
      <MenuSection
        key={key}
        aria-label={t(menu.titleKey)}
        selectionMode={menu.selection ?? "multiple"}
        selectedKeys={selected}
      >
        {items}
      </MenuSection>,
    ];
  });
}

export function MenuBar({ menus, ctx }: { menus: MenuSpec[]; ctx: CommandContext }) {
  // When the engine fails, open menus close for the recovery dialog (FR-29): a new key
  // mounts the menu buttons afresh, closed.
  const failed = useStore(ctx.services.engine, (state) => state.status === "failed");
  return (
    <Toolbar key={failed ? "failed" : "running"} label={t("menu.bar")}>
      {menus
        .filter((menu) => groups(menu, ctx).length > 0)
        .map((menu) => (
          <MenuTrigger key={menu.id}>
            <Button variant="quiet">{t(menu.titleKey)}</Button>
            <Menu>
              <MenuEntries menu={menu} ctx={ctx} />
            </Menu>
          </MenuTrigger>
        ))}
    </Toolbar>
  );
}
