// The tool rail (SPEC-EDT-003 section 8, FR-22): a vertical toolbar named "Tools" at the top
// of the editor's category rail, with one rail item (icon over caption, apps/web/DESIGN.md)
// per tool the engine registered, in its order; the active tool's item is pressed. A button is named by the tool's message, with a tooltip that adds its shortcut,
// and pressing it runs the tool's command; a tool without a message or command is labeled
// with its ID and selected directly.

import type { EngineClient } from "@chromavel/engine-client";
import { Hand, type Icon, MousePointer2, ToggleButton, Toolbar } from "@chromavel/ui";
import { useStore } from "zustand";

import { HAND_TOOL, SELECT_TOOL, toolCommands } from "../commands/app-commands";
import type { CommandContext } from "../commands/context";
import { formatShortcut } from "../commands/shortcuts";
import { type MessageId, t } from "../i18n/messages";
import styles from "./Editor.module.css";

/** The tools the rail knows by name and icon. */
const KNOWN_TOOLS: Record<string, { name: MessageId; icon: Icon }> = {
  [SELECT_TOOL]: { name: "tool.select", icon: MousePointer2 },
  [HAND_TOOL]: { name: "tool.hand", icon: Hand },
};

export function ToolRail({ ctx, client }: { ctx: CommandContext; client: EngineClient }) {
  const tools = useStore(client.viewModels.tool, (model) => model.state.tools);
  const active = useStore(client.viewModels.tool, (model) => model.state.active);
  if (tools.length === 0) {
    // Until the engine reports its tools: an invisible item of the same size, so that the
    // rail does not shift when they arrive (SPEC-EDT-010 TR-2).
    return (
      <div aria-hidden className={styles.toolsPending}>
        <ToggleButton
          label={t("tool.select")}
          caption={t("tool.select")}
          icon={MousePointer2}
          isDisabled
        />
        <ToggleButton label={t("tool.hand")} caption={t("tool.hand")} icon={Hand} isDisabled />
      </div>
    );
  }
  return (
    <Toolbar label={t("editor.tools.label")} orientation="vertical">
      {tools.map((id) => {
        const known = KNOWN_TOOLS[id];
        const command = toolCommands[id];
        const name = known === undefined ? id : t(known.name);
        const shortcut = command?.defaultShortcut?.[0];
        return (
          <ToggleButton
            key={id}
            {...(known === undefined ? {} : { icon: known.icon })}
            label={name}
            caption={name}
            tooltip={
              shortcut === undefined
                ? name
                : t("editor.tools.tooltip", {
                    name,
                    shortcut: formatShortcut(shortcut, ctx.services.applePlatform),
                  })
            }
            isSelected={id === active}
            onChange={() => {
              if (command !== undefined) ctx.services.commands.runCommand(command.id, ctx);
              else client.dispatch({ type: "SetTool", tool: id }).catch(() => undefined);
            }}
          />
        );
      })}
    </Toolbar>
  );
}
