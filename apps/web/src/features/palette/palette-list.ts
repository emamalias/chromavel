// The command palette's list (SPEC-EDT-011 FR-43 – FR-47): every command the screen offers
// except those whose spec says `palette: false`, in the order of the groups and, within a
// group, of registration (FR-45); a query orders them by the search of FR-46. A row holds
// what the palette shows of its command when the list is built.

import type { CommandContext } from "../../commands/context";
import { type CommandRegistry, type Shortcut, shortcutsFor } from "../../commands/registry";
import { t } from "../../i18n/messages";
import { commandGroup, GROUPS } from "../shortcuts/ShortcutsDialog";
import { normalize, search } from "./fuzzy";

export interface PaletteRow {
  id: string;
  /** The title, the state-dependent one where the command has one. */
  title: string;
  /** The group's name (FR-44). */
  group: string;
  /** The first shortcut on the platform. */
  shortcut: Shortcut | undefined;
  /** A toggle, or a member of a choice, that is on. */
  on: boolean;
  enabled: boolean;
  /** Why it is disabled, when it is and the command says. */
  reason: string | null;
  /** The title and group as the search compares them. */
  searchable: { title: string; group: string };
}

/** The rows of every command the screen of `ctx` offers to the palette, in FR-45's order. */
export function paletteRows(
  commands: CommandRegistry,
  ctx: CommandContext,
  apple: boolean,
): PaletteRow[] {
  const groups = new Map(GROUPS.map(([prefix, titleKey], index) => [prefix, { titleKey, index }]));
  const rows = commands
    .getCommands(ctx.scope)
    .filter((spec) => spec.palette !== false)
    .map((spec, order) => {
      const prefix = commandGroup(spec.id);
      const group = groups.get(prefix);
      const groupTitle = group === undefined ? "" : t(group.titleKey);
      const title = spec.title?.(ctx) ?? t(spec.titleKey);
      const enabled = spec.isEnabled(ctx);
      const row: PaletteRow = {
        id: spec.id,
        title,
        group: groupTitle,
        shortcut: shortcutsFor(spec, apple)[0],
        on: spec.isChecked?.(ctx) ?? false,
        enabled,
        reason: enabled ? null : (spec.disabledReason?.(ctx) ?? null),
        searchable: { title: normalize(title), group: normalize(groupTitle) },
      };
      return { row, rank: group?.index ?? GROUPS.length, order };
    });
  rows.sort((a, b) => a.rank - b.rank || a.order - b.order);
  return rows.map(({ row }) => row);
}

/** The rows that match `query`, best first (FR-46). */
export function filterRows(rows: readonly PaletteRow[], query: string): PaletteRow[] {
  return search(rows, query, (row) => row.searchable);
}
