// The status bar's zoom control (SPEC-EDT-001 FR-6, section 8): a field showing the zoom as
// a percentage, which zooms to what is typed on Enter or when it loses focus ("150" and
// "150%" both mean 150%; anything else puts the shown value back), and a menu of the zoom
// commands. The engine clamps the zoom and owns it; the field only shows its view model.

import type { EngineClient } from "@chromavel/engine-client";
import { ChevronDown, IconButton, Menu, MenuTrigger, TextField } from "@chromavel/ui";
import { useState } from "react";
import { useStore } from "zustand";

import { MenuEntries } from "../app/MenuBar";
import { zoomMenu } from "../commands/app-commands";
import type { CommandContext } from "../commands/context";
import { activeLocale } from "../i18n/catalog";
import { t } from "../i18n/messages";
import styles from "./Editor.module.css";

/** The zoom as a percentage: whole percents, with one decimal below 10%. */
export function formatZoom(zoom: number, locale: string = activeLocale()): string {
  return new Intl.NumberFormat(locale, {
    style: "percent",
    maximumFractionDigits: zoom < 0.1 ? 1 : 0,
  }).format(zoom);
}

/** The zoom a typed percentage asks for ("150", "150 %", "12.5%"), or null if it is none. */
export function parseZoom(text: string): number | null {
  const match = /^\s*(\d+(?:[.,]\d+)?)\s*%?\s*$/.exec(text);
  if (match?.[1] === undefined) return null;
  const percent = Number(match[1].replace(",", "."));
  return percent > 0 ? percent / 100 : null;
}

export function ZoomControl({ ctx, client }: { ctx: CommandContext; client: EngineClient }) {
  const zoom = useStore(client.viewModels.viewport, (model) => model.state.zoom);
  const open = useStore(client.viewModels.documentInfo, (model) => model.state !== null);
  // What is being typed; null while the field shows the engine's zoom.
  const [draft, setDraft] = useState<string | null>(null);
  const disabled = !open;

  const commit = () => {
    if (draft === null) return;
    setDraft(null);
    const value = parseZoom(draft);
    if (value !== null) client.dispatch({ type: "ZoomTo", zoom: value }).catch(() => undefined);
  };

  return (
    <div className={styles.zoomControl}>
      <TextField
        label={t("editor.zoom.label")}
        hideLabel
        compact
        isDisabled={disabled}
        value={draft ?? formatZoom(zoom)}
        onChange={setDraft}
        onBlur={commit}
        onKeyDown={(event) => {
          if (event.key === "Enter") commit();
          else if (event.key === "Escape" && draft !== null) setDraft(null);
          else event.continuePropagation();
        }}
      />
      <MenuTrigger>
        <IconButton label={t("editor.zoom.options")} icon={ChevronDown} isDisabled={disabled} />
        <Menu>
          <MenuEntries menu={zoomMenu} ctx={ctx} />
        </Menu>
      </MenuTrigger>
    </div>
  );
}
