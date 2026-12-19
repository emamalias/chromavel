// The alignment bar of SPEC-EDT-007 (FR-24, FR-25, FR-28, section 8): a toolbar at the top
// of the right panel with one button per alignment and distribution command, generated from
// the command registry. A button whose command is disabled stays focusable and gives the
// engine's reason (FR-25); pressing it announces the reason. The bar holds no alignment
// logic: its state is the `Selection` view model's `arrange` (TR-8), and it renders only
// when that state, the selection's emptiness or the document changes (TR-9).

import type { EngineClient } from "@chromavel/engine-client";
import {
  AlignCenterHorizontal,
  AlignCenterVertical,
  AlignEndHorizontal,
  AlignEndVertical,
  AlignHorizontalSpaceAround,
  AlignStartHorizontal,
  AlignStartVertical,
  AlignVerticalSpaceAround,
  type Icon,
  IconButton,
  Toolbar,
  ToolbarSeparator,
} from "@chromavel/ui";
import { useStore } from "zustand";

import { ALIGN_IDS, DISTRIBUTE_IDS } from "../../commands/arrange-commands";
import type { CommandContext } from "../../commands/context";
import { type CommandId, shortcutsFor } from "../../commands/registry";
import { formatShortcut } from "../../commands/shortcuts";
import { t } from "../../i18n/messages";
import styles from "./AlignmentBar.module.css";

const ICONS: Record<string, Icon> = {
  "arrange.alignLeft": AlignStartVertical,
  "arrange.alignHorizontalCenter": AlignCenterVertical,
  "arrange.alignRight": AlignEndVertical,
  "arrange.alignTop": AlignStartHorizontal,
  "arrange.alignVerticalMiddle": AlignCenterHorizontal,
  "arrange.alignBottom": AlignEndHorizontal,
  "arrange.distributeHorizontal": AlignHorizontalSpaceAround,
  "arrange.distributeVertical": AlignVerticalSpaceAround,
};

export function AlignmentBar({ ctx }: { ctx: CommandContext }) {
  const client = ctx.services.client;
  return client === null ? null : <Bar ctx={ctx} client={client} />;
}

function Bar({ ctx, client }: { ctx: CommandContext; client: EngineClient }) {
  const { selection, documentInfo } = client.viewModels;
  const open = useStore(documentInfo, (model) => model.state !== null);
  const selected = useStore(selection, (model) => model.state.ids.length > 0);
  // Renders when the availability changes, which the buttons read from the registry; as
  // primitives, so that a patch of values alone does not render.
  useStore(selection, (model) => model.state.arrange.align ?? null);
  useStore(selection, (model) => model.state.arrange.distribute ?? null);
  if (!open || !selected) return null;
  const button = (id: CommandId) => <CommandButton key={id} id={id} ctx={ctx} />;
  return (
    <div className={styles.bar}>
      <Toolbar label={t("editor.arrange.toolbar")} wrap>
        {ALIGN_IDS.map(button)}
        <ToolbarSeparator />
        {DISTRIBUTE_IDS.map(button)}
      </Toolbar>
    </div>
  );
}

function CommandButton({ id, ctx }: { id: CommandId; ctx: CommandContext }) {
  const spec = ctx.services.commands.getCommand(id);
  if (spec === undefined) throw new Error(`unknown command ${id}`);
  const shortcut = shortcutsFor(spec, ctx.services.applePlatform)[0];
  const enabled = spec.isEnabled(ctx);
  const reason = enabled ? null : (spec.disabledReason?.(ctx) ?? null);
  return (
    <IconButton
      label={t(spec.titleKey)}
      icon={ICONS[id] ?? AlignStartVertical}
      {...(shortcut === undefined
        ? {}
        : { shortcut: formatShortcut(shortcut, ctx.services.applePlatform) })}
      {...(enabled
        ? {}
        : {
            unavailableReason: reason ?? t("error.session.no_document"),
            onUnavailablePress: () => {
              ctx.services.ui
                .getState()
                .announce("unavailable", { name: reason ?? t("error.session.no_document") });
            },
          })}
      onPress={() => {
        ctx.services.commands.runCommand(id, ctx);
      }}
    />
  );
}
