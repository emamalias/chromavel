// The shortcuts reference (SPEC-EDT-008 FR-39 – FR-42, section 8): a modal dialog that
// lists every shortcut of the screen it was opened on. Its command rows are generated
// from the registry, so a registered command appears without a change here; the editor's
// canvas keys follow. Each group is a headed table; each key a `Kbd` read as words.

import { Button, Dialog, DialogActions, Kbd, Modal } from "@chromavel/ui";
import { Fragment, useId } from "react";
import { useStore } from "zustand";

import { useServices } from "../../app/services";
import {
  type CommandRegistry,
  type Scope,
  type Shortcut,
  shortcutsFor,
} from "../../commands/registry";
import { formatShortcut, spokenShortcut } from "../../commands/shortcuts";
import { type MessageId, t } from "../../i18n/messages";
import { canvasKeys } from "./canvas-keys";
import styles from "./ShortcutsDialog.module.css";

/** The command groups in order, by the first part of a command's ID (FR-40). */
export const GROUPS: [prefix: string, titleKey: MessageId][] = [
  ["tool", "shortcuts.group.tools"],
  ["edit", "shortcuts.group.edit"],
  ["arrange", "shortcuts.group.arrange"],
  ["view", "shortcuts.group.view"],
  ["file", "shortcuts.group.file"],
  ["help", "shortcuts.group.help"],
];

/** The group of a command, by its ID; Help for an ID no group names (FR-40). */
export function commandGroup(id: string): string {
  const prefix = id.slice(0, id.indexOf("."));
  return GROUPS.some(([known]) => known === prefix) ? prefix : "help";
}

interface Row {
  title: string;
  /** Alternatives, each one or more parts pressed together. */
  keys: Shortcut[][];
}

interface Group {
  id: string;
  title: string;
  rows: Row[];
}

/** The groups of FR-40 for a screen of `scope`: commands with a shortcut on the platform,
 * then, in the editor, the canvas keys. */
export function shortcutGroups(commands: CommandRegistry, scope: Scope, apple: boolean): Group[] {
  const rows = new Map<string, Row[]>();
  for (const spec of commands.getCommands(scope)) {
    const shortcuts = shortcutsFor(spec, apple);
    if (shortcuts.length === 0) continue;
    const group = commandGroup(spec.id);
    rows.set(group, [
      ...(rows.get(group) ?? []),
      { title: t(spec.titleKey), keys: shortcuts.map((shortcut) => [shortcut]) },
    ]);
  }
  const groups: Group[] = GROUPS.flatMap(([prefix, titleKey]) => {
    const found = rows.get(prefix);
    return found === undefined ? [] : [{ id: prefix, title: t(titleKey), rows: found }];
  });
  if (scope !== "editor") return groups;
  for (const [group, titleKey] of [
    ["canvas", "shortcuts.group.canvas"],
    ["text", "shortcuts.group.text"],
  ] as const) {
    groups.push({
      id: group,
      title: t(titleKey),
      rows: canvasKeys
        .filter((key) => key.group === group)
        .map((key) => ({ title: t(key.titleKey), keys: key.keys })),
    });
  }
  return groups;
}

function Keys({ keys, apple }: { keys: Shortcut[][]; apple: boolean }) {
  return keys.map((parts, index) => (
    <Fragment key={index}>
      {index > 0 && ` ${t("shortcut.or")} `}
      <Kbd
        label={parts.map((part) => formatShortcut(part, apple)).join(" + ")}
        spoken={parts
          .map((part) => spokenShortcut(part, apple))
          .reduce((spoken, word) => t("shortcut.spoken.plus", { spoken, word }))}
      />
    </Fragment>
  ));
}

function GroupTable({ group, apple }: { group: Group; apple: boolean }) {
  const id = useId();
  return (
    <section className={styles.group} aria-labelledby={id}>
      <h3 id={id} className={styles.heading}>
        {group.title}
      </h3>
      <table className={styles.table} aria-labelledby={id}>
        <thead>
          <tr>
            <th scope="col">{t("shortcuts.column.action")}</th>
            <th scope="col">{t("shortcuts.column.shortcut")}</th>
          </tr>
        </thead>
        <tbody>
          {group.rows.map((row) => (
            <tr key={row.title}>
              <td>{row.title}</td>
              <td>
                <Keys keys={row.keys} apple={apple} />
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </section>
  );
}

export function ShortcutsDialog() {
  const { ui, engine, commands, applePlatform } = useServices();
  // The recovery dialog replaces any other dialog (SPEC-EDT-010 FR-29).
  const failed = useStore(engine, (state) => state.status === "failed");
  const scope = useStore(ui, (state) => state.shortcutsOpen);
  return (
    <Modal
      isOpen={scope !== null && !failed}
      onOpenChange={(isOpen) => {
        if (!isOpen) ui.getState().setShortcutsOpen(null);
      }}
    >
      <Dialog title={t("shortcuts.title")}>
        <div className={styles.body}>
          {scope !== null &&
            shortcutGroups(commands, scope, applePlatform).map((group) => (
              <GroupTable key={group.id} group={group} apple={applePlatform} />
            ))}
        </div>
        <DialogActions>
          <Button slot="close">{t("shortcuts.close")}</Button>
        </DialogActions>
      </Dialog>
    </Modal>
  );
}
