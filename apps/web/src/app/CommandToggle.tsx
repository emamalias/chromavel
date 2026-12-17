// A toggle button generated from a command (SPEC-EDT-010 FR-8, FR-15): its label is the
// command's title, it is pressed while the command is checked, and pressing it runs the
// command. With `caption`, it is a rail item: the icon above the caption.

import { type Icon, ToggleButton } from "@chromavel/ui";
import { useStore } from "zustand";

import type { CommandContext } from "../commands/context";
import type { CommandId } from "../commands/registry";
import { t } from "../i18n/messages";

export function CommandToggle({
  id,
  icon,
  ctx,
  caption,
}: {
  id: CommandId;
  icon: Icon;
  ctx: CommandContext;
  caption?: string;
}) {
  // The checked state of the M1.5 toggles lives in the UI store.
  useStore(ctx.services.ui);
  const spec = ctx.services.commands.getCommand(id);
  if (spec === undefined) throw new Error(`unknown command ${id}`);
  return (
    <ToggleButton
      label={t(spec.titleKey)}
      icon={icon}
      {...(caption === undefined ? {} : { caption })}
      isSelected={spec.isChecked?.(ctx) ?? false}
      isDisabled={!spec.isEnabled(ctx)}
      onChange={() => {
        ctx.services.commands.runCommand(id, ctx);
      }}
    />
  );
}
