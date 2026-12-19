// The export's entries outside its dialog (SPEC-EXP-001 FR-27, FR-30, section 8): the
// header's "Export" button, which runs `file.export` and shows its shortcut in a tooltip,
// and the status bar's "Exporting… {percent}" while an export runs with the dialog closed,
// a button that opens the dialog again. Neither is a live region.

import { Button, Tooltip, TooltipTrigger } from "@chromavel/ui";
import { useStore } from "zustand";

import { useServices } from "../../app/services";
import type { CommandContext } from "../../commands/context";
import { shortcutsFor } from "../../commands/registry";
import { formatShortcut } from "../../commands/shortcuts";
import { activeLocale } from "../../i18n/catalog";
import { t } from "../../i18n/messages";
import styles from "./Export.module.css";

export function ExportButton({ ctx }: { ctx: CommandContext }) {
  // Its enabled state follows the ui store and the document, which re-render the header.
  useStore(ctx.services.ui);
  const spec = ctx.services.commands.getCommand("file.export");
  if (spec === undefined) throw new Error("unknown command file.export");
  const [shortcut] = shortcutsFor(spec, ctx.services.applePlatform);
  const label = t("export.button");
  return (
    <TooltipTrigger>
      <Button
        isDisabled={!spec.isEnabled(ctx)}
        onPress={() => {
          ctx.services.commands.runCommand("file.export", ctx);
        }}
      >
        {label}
      </Button>
      <Tooltip>
        {shortcut === undefined
          ? label
          : `${label} (${formatShortcut(shortcut, ctx.services.applePlatform)})`}
      </Tooltip>
    </TooltipTrigger>
  );
}

export function ExportStatus() {
  const { ui } = useServices();
  const exporting = useStore(ui, (state) => state.exporting);
  const open = useStore(ui, (state) => state.exportOpen);
  if (exporting.phase !== "running" || open) return null;
  const percent = new Intl.NumberFormat(activeLocale(), { style: "percent" }).format(
    exporting.fraction,
  );
  return (
    <Button
      variant="quiet"
      onPress={() => {
        ui.getState().setExportOpen(true);
      }}
    >
      <span className={styles.status}>{t("export.status", { percent })}</span>
    </Button>
  );
}
