// The command palette (SPEC-EDT-011 FR-42 – FR-50, section 8): a modal dialog in the upper
// third of the window with a search field over the list of the screen's commands. Choosing
// an enabled row closes the palette, returns focus to where it was and runs the command
// through the registry, as a menu item does; choosing a disabled one says why and keeps
// the palette open. The number of results is announced as the list changes. Announcements
// go to the dialog's own status region, since the modal hides the rest of the page.

import { Dialog, Kbd, Modal, SearchList } from "@chromavel/ui";
import { type KeyboardEvent, useEffect, useMemo, useRef, useState } from "react";
import { flushSync } from "react-dom";
import { useStore } from "zustand";

import { useServices } from "../../app/services";
import type { CommandContext } from "../../commands/context";
import { formatShortcut, spokenShortcut } from "../../commands/shortcuts";
import { t } from "../../i18n/messages";
import styles from "./CommandPalette.module.css";
import { filterRows, type PaletteRow, paletteRows } from "./palette-list";

/** The shortest time between two announcements of the result count (FR-50). */
export const COUNT_INTERVAL = 500;

function RowContent({ row, apple }: { row: PaletteRow; apple: boolean }) {
  return (
    <>
      <span className={styles.text}>
        <span className={styles.title}>{row.title}</span>
        <span className={styles.detail}>{row.reason ?? row.group}</span>
      </span>
      {row.on && <span className={styles.on}>{t("palette.on")}</span>}
      {row.shortcut !== undefined && (
        <Kbd
          label={formatShortcut(row.shortcut, apple)}
          spoken={spokenShortcut(row.shortcut, apple)}
        />
      )}
    </>
  );
}

function PaletteBody({ ctx, close }: { ctx: CommandContext; close: () => void }) {
  const { commands, applePlatform } = ctx.services;
  // Where focus was before the palette opened: it returns there before a command runs.
  const returnTo = useRef(document.activeElement);
  const rows = useMemo(
    () => paletteRows(commands, ctx, applePlatform),
    [commands, ctx, applePlatform],
  );
  const [query, setQuery] = useState("");
  const [message, setMessage] = useState("");
  const results = useMemo(() => filterRows(rows, query), [rows, query]);
  const byId = useMemo(() => new Map(rows.map((row) => [row.id, row])), [rows]);

  // FR-50: the count, at most once per interval, ending with the final state.
  const announced = useRef({ at: -Infinity, first: true });
  const pending = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  useEffect(() => {
    if (announced.current.first) {
      announced.current.first = false;
      return;
    }
    const wait = Math.max(0, announced.current.at + COUNT_INTERVAL - performance.now());
    pending.current = setTimeout(() => {
      announced.current.at = performance.now();
      setMessage(t("palette.count", { count: results.length }));
    }, wait);
    return () => {
      clearTimeout(pending.current);
    };
  }, [results]);

  /** Says why a row cannot run; a count still waiting would replace it, so it is dropped. */
  const refuse = (reason: string) => {
    clearTimeout(pending.current);
    setMessage(reason);
  };

  const unavailable = (id: string) => {
    const row = byId.get(id);
    refuse(row?.reason ?? t("palette.unavailable"));
  };

  const choose = (id: string) => {
    const spec = commands.getCommand(id);
    if (spec?.isEnabled(ctx) !== true) {
      // It was disabled after the list was built (section 9).
      refuse(spec?.disabledReason?.(ctx) ?? t("palette.unavailable"));
      return;
    }
    flushSync(close);
    const target = returnTo.current;
    if (target instanceof HTMLElement && target.isConnected) target.focus();
    commands.runCommand(id, ctx);
  };

  const keyDown = (event: KeyboardEvent) => {
    const mod = applePlatform ? event.metaKey : event.ctrlKey;
    if (mod && !event.shiftKey && !event.altKey && event.key.toLowerCase() === "k") {
      // `Mod`+`K` closes the palette (FR-49); the browser's own use of it is prevented.
      event.preventDefault();
      close();
    }
  };

  return (
    <>
      <SearchList
        searchLabel={t("palette.search")}
        listLabel={t("palette.list")}
        emptyText={t("palette.none")}
        query={query}
        onQueryChange={setQuery}
        options={results.map((row) => ({
          id: row.id,
          textValue: row.title,
          unavailable: !row.enabled,
          children: <RowContent row={row} apple={applePlatform} />,
        }))}
        onAction={choose}
        onUnavailable={unavailable}
        onKeyDown={keyDown}
      />
      <p role="status" className={styles.visuallyHidden}>
        {message}
      </p>
    </>
  );
}

export function CommandPalette() {
  const { ui } = useServices();
  const ctx = useStore(ui, (state) => state.palette);
  const close = () => {
    ui.getState().setPalette(null);
  };
  return (
    <Modal
      isOpen={ctx !== null}
      placement="top"
      onOpenChange={(open) => {
        if (!open) close();
      }}
    >
      <Dialog title={t("palette.title")}>
        {ctx !== null && <PaletteBody ctx={ctx} close={close} />}
      </Dialog>
    </Modal>
  );
}
