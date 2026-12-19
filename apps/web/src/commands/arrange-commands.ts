// The alignment and distribution commands of SPEC-EDT-007 (FR-21 – FR-27, section 3): each
// sends `Align` or `Distribute`, which act on the selection. Whether a command applies, and
// why not, comes from the engine's `Selection` view model (`arrange`, FR-20); nothing here
// computes bounds or counts nodes (TR-8).

import type { Command } from "@chromavel/engine-client";

import { type MessageId, t } from "../i18n/messages";
import type { ArrangeActionKind } from "../stores/ui";
import type { CommandContext } from "./context";
import type { CommandId, CommandSpec, MenuSpec, Shortcut } from "./registry";

/** The six align commands share one state, the two distribute commands another (FR-22). */
type Family = "align" | "distribute";

/** No document, or the engine not ready: disabled, with nothing to explain. */
const NO_DOCUMENT = "session.no_document";

/** The code the engine reports for `family`; `null` when the command would run. */
function blocked(ctx: CommandContext, family: Family): string | null {
  const client = ctx.services.client;
  if (client?.status !== "ready" || client.viewModels.documentInfo.getState().state === null) {
    return NO_DOCUMENT;
  }
  return client.viewModels.selection.getState().state.arrange[family] ?? null;
}

/** The localized reason a command of `family` is disabled (FR-25); `null` when it is enabled
 * or when there is nothing to say. */
function reason(ctx: CommandContext, family: Family): string | null {
  const code = blocked(ctx, family);
  if (code === null || code === NO_DOCUMENT) return null;
  return t(`error.${code}` as MessageId);
}

function arrangeCommand(
  id: CommandId,
  shortcut: Shortcut,
  command: Command,
  announce: ArrangeActionKind,
): CommandSpec {
  const family: Family = command.type === "Align" ? "align" : "distribute";
  return {
    id,
    titleKey: `command.${id}` as MessageId,
    scope: "editor",
    defaultShortcut: [shortcut],
    suspendInTextFields: true,
    isEnabled: (ctx) => blocked(ctx, family) === null,
    disabledReason: (ctx) => reason(ctx, family),
    run: (ctx) => {
      ctx.services.client
        ?.dispatch(command)
        .then(() => {
          ctx.services.ui.getState().announce(announce);
        })
        .catch(() => undefined);
    },
  };
}

/** `Alt` (with `Shift`) and the letter key `key`, matched by the physical key, since `Alt`
 * with a letter types another character on Apple platforms (section 8). */
function alt(key: string, shift = false): Shortcut {
  return { key, code: `Key${key.toUpperCase()}`, alt: true, ...(shift ? { shift } : {}) };
}

/** The eight commands, in the order of the bar and the submenu (FR-23, FR-24). */
export const arrangeCommands: CommandSpec[] = [
  arrangeCommand(
    "arrange.alignLeft",
    alt("a"),
    { type: "Align", alignment: "left" },
    "alignedLeft",
  ),
  arrangeCommand(
    "arrange.alignHorizontalCenter",
    alt("h"),
    { type: "Align", alignment: "horizontalCenter" },
    "alignedHorizontalCenter",
  ),
  arrangeCommand(
    "arrange.alignRight",
    alt("d"),
    { type: "Align", alignment: "right" },
    "alignedRight",
  ),
  arrangeCommand("arrange.alignTop", alt("w"), { type: "Align", alignment: "top" }, "alignedTop"),
  arrangeCommand(
    "arrange.alignVerticalMiddle",
    alt("v"),
    { type: "Align", alignment: "verticalMiddle" },
    "alignedVerticalMiddle",
  ),
  arrangeCommand(
    "arrange.alignBottom",
    alt("s"),
    { type: "Align", alignment: "bottom" },
    "alignedBottom",
  ),
  arrangeCommand(
    "arrange.distributeHorizontal",
    alt("h", true),
    { type: "Distribute", axis: "horizontal" },
    "distributedHorizontal",
  ),
  arrangeCommand(
    "arrange.distributeVertical",
    alt("v", true),
    { type: "Distribute", axis: "vertical" },
    "distributedVertical",
  ),
];

/** The align commands' IDs, then the distribute commands'. */
export const ALIGN_IDS: CommandId[] = arrangeCommands.slice(0, 6).map((spec) => spec.id);
export const DISTRIBUTE_IDS: CommandId[] = arrangeCommands.slice(6).map((spec) => spec.id);

/** Arrange › "Align and distribute" (FR-23). */
export const alignMenu: MenuSpec = {
  id: "arrange.align",
  titleKey: "menu.arrange.align",
  items: [...ALIGN_IDS, "separator", ...DISTRIBUTE_IDS],
};
