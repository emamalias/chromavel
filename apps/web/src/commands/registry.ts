// The command registry (SPEC-EDT-010 FR-15 – FR-18, section 7; frontend-architecture.md,
// "Commands"). Every user-invocable action is a command registered here; the menu bar and
// the shortcut handler are generated from the registry, and nothing else defines one.

import { developmentBuild } from "../app/build";
import type { MessageId } from "../i18n/messages";
import type { CommandContext } from "./context";

/** Which screens offer a command: every screen, or the editor only. */
export type Scope = "app" | "editor";

/**
 * A key combination. `key` is a `KeyboardEvent.key` value; `mod` is Cmd on macOS and Ctrl
 * elsewhere.
 */
export interface Shortcut {
  key: string;
  /**
   * A `KeyboardEvent.code` to match instead of `key`, for a key whose character depends on
   * Shift or the layout, such as Shift+1 (`!` on a US layout); `key` is then what menus show.
   */
  code?: string;
  mod?: boolean;
  shift?: boolean;
  alt?: boolean;
  /**
   * The browser delivers this shortcut as a clipboard event (SPEC-EDT-008 FR-26): the
   * shortcut handler leaves the key alone, and menus show it.
   */
  native?: boolean;
  /** Only on Apple platforms, or only on the others; absent: on every platform
   * (SPEC-EDT-008 FR-35). */
  platform?: "apple" | "other";
}

/** Command IDs are namespaced by their menu, for example `file.newDesign`. */
export type CommandId = `${string}.${string}`;

export interface CommandSpec {
  id: CommandId;
  titleKey: MessageId;
  scope: Scope;
  defaultShortcut?: Shortcut[];
  /** Its shortcuts do nothing while focus is in a text field, where the keys type or edit. */
  suspendInTextFields?: boolean;
  /**
   * The title in menus when it depends on state, such as "Undo Move layer" (SPEC-ENG-002
   * section 8); absent: `titleKey`'s message.
   */
  title?: (ctx: CommandContext) => string;
  isEnabled: (ctx: CommandContext) => boolean;
  /**
   * Why the command is disabled, localized (SPEC-EDT-007 FR-25); `null` when it is enabled
   * or when there is nothing to say.
   */
  disabledReason?: (ctx: CommandContext) => string | null;
  /** Marks toggles and members of a choice, such as the selected theme, in menus. */
  isChecked?: (ctx: CommandContext) => boolean;
  run: (ctx: CommandContext) => void;
  /**
   * Makes the command a held one, such as "Show original" (SPEC-IMG-001 section 8): `run`
   * on its key's press (repeats included, so `run` ignores them), `release` on the key's
   * release, when the window loses focus and when the page is hidden. A held command is in
   * no menu, since a menu item cannot be held.
   */
  release?: (ctx: CommandContext) => void;
  /** `false` keeps the command out of the command palette (SPEC-EDT-011 FR-43); absent: listed. */
  palette?: boolean;
}

/** A menu: command IDs, submenus and separators, in order. */
export interface MenuSpec {
  id: string;
  titleKey: MessageId;
  /**
   * How a run of checkable commands (those with `isChecked`) between separators is shown:
   * as one choice (`single`, the default for a submenu of choices) or as independent
   * toggles (`multiple`, the default).
   */
  selection?: "single" | "multiple";
  items: MenuItemSpec[];
}

export type MenuItemSpec = CommandId | { submenu: MenuSpec } | "separator";

export interface CommandRegistry {
  /** Adds a command; registering an ID twice is a programming error. */
  registerCommand: (spec: CommandSpec) => void;
  getCommand: (id: string) => CommandSpec | undefined;
  /** The commands offered on a screen of `scope`, in registration order. */
  getCommands: (scope: Scope) => CommandSpec[];
  /** Runs a command if the screen offers it and it is enabled; returns whether it ran. */
  runCommand: (id: string, ctx: CommandContext) => boolean;
}

/** The shortcuts of `spec` on this platform, in order; menus show the first (SPEC-EDT-008
 * FR-35, FR-37). */
export function shortcutsFor(spec: CommandSpec, apple: boolean): Shortcut[] {
  const platform = apple ? "apple" : "other";
  return (spec.defaultShortcut ?? []).filter(
    (shortcut) => shortcut.platform === undefined || shortcut.platform === platform,
  );
}

/** Whether a screen of `scope` offers `spec`. */
export function offeredIn(spec: CommandSpec, scope: Scope): boolean {
  return spec.scope === "app" || spec.scope === scope;
}

export function createCommandRegistry(): CommandRegistry {
  const commands = new Map<string, CommandSpec>();
  return {
    registerCommand(spec) {
      if (commands.has(spec.id)) {
        // Tests and development builds catch the mistake; a production build keeps the
        // first registration rather than stopping the application.
        if (developmentBuild) throw new Error(`command ${spec.id} is already registered`);
        return;
      }
      commands.set(spec.id, spec);
    },
    getCommand: (id) => commands.get(id),
    getCommands: (scope) => [...commands.values()].filter((spec) => offeredIn(spec, scope)),
    runCommand(id, ctx) {
      const spec = commands.get(id);
      if (spec === undefined || !offeredIn(spec, ctx.scope) || !spec.isEnabled(ctx)) return false;
      spec.run(ctx);
      return true;
    },
  };
}
