// The tool rail (SPEC-EDT-003 section 8, FR-22): a vertical toolbar named "Tools" at the top
// of the editor's category rail, with one rail item (icon over caption, apps/web/DESIGN.md)
// per tool the engine registered, in its order; the active tool's item is pressed. A button is named by the tool's message, with a tooltip that adds its shortcut,
// and pressing it runs the tool's command; a tool without a message or command is labeled
// with its ID and selected directly. After the tools, "Image" runs "Place image…" and the
// "Keep tool active" toggle sets the engine's tool lock (SPEC-EDT-004 FR-7, FR-20, section 8).

import type { EngineClient } from "@chromavel/engine-client";
import {
  Circle,
  Frame,
  Hand,
  type Icon,
  ImagePlus,
  MousePointer2,
  Pin,
  Slash,
  Square,
  Star,
  ToggleButton,
  Toolbar,
  Triangle,
  Type,
} from "@chromavel/ui";
import { useStore } from "zustand";

import {
  ARTBOARD_TOOL,
  ELLIPSE_TOOL,
  HAND_TOOL,
  LINE_TOOL,
  POLYGON_TOOL,
  RECTANGLE_TOOL,
  SELECT_TOOL,
  STAR_TOOL,
  TEXT_TOOL,
  toolCommands,
} from "../commands/app-commands";
import type { CommandContext } from "../commands/context";
import { shortcutsFor } from "../commands/registry";
import { formatShortcut } from "../commands/shortcuts";
import { type MessageId, t } from "../i18n/messages";
import styles from "./Editor.module.css";

/** The tools the rail knows by name and icon. */
const KNOWN_TOOLS: Record<string, { name: MessageId; icon: Icon }> = {
  [SELECT_TOOL]: { name: "tool.select", icon: MousePointer2 },
  [HAND_TOOL]: { name: "tool.hand", icon: Hand },
  [RECTANGLE_TOOL]: { name: "tool.rectangle", icon: Square },
  [ELLIPSE_TOOL]: { name: "tool.ellipse", icon: Circle },
  [LINE_TOOL]: { name: "tool.line", icon: Slash },
  [POLYGON_TOOL]: { name: "tool.polygon", icon: Triangle },
  [STAR_TOOL]: { name: "tool.star", icon: Star },
  [TEXT_TOOL]: { name: "tool.text", icon: Type },
  [ARTBOARD_TOOL]: { name: "tool.artboard", icon: Frame },
};

export function ToolRail({ ctx, client }: { ctx: CommandContext; client: EngineClient }) {
  const tools = useStore(client.viewModels.tool, (model) => model.state.tools);
  const active = useStore(client.viewModels.tool, (model) => model.state.active);
  const locked = useStore(client.viewModels.tool, (model) => model.state.locked);
  if (tools.length === 0) {
    // Until the engine reports its tools: invisible items of the same size, one per known tool
    // and the lock, so that the rail does not shift when they arrive (SPEC-EDT-010 TR-2).
    return (
      <div aria-hidden className={styles.toolsPending}>
        {Object.entries(KNOWN_TOOLS).map(([id, { name, icon }]) => (
          <ToggleButton key={id} label={t(name)} caption={t(name)} icon={icon} isDisabled />
        ))}
        <ToggleButton
          label={t("command.file.placeImage")}
          caption={t("editor.tools.image")}
          icon={ImagePlus}
          isDisabled
        />
        <ToggleButton
          label={t("editor.tools.lock")}
          caption={t("editor.tools.lockCaption")}
          icon={Pin}
          isDisabled
        />
      </div>
    );
  }
  return (
    <Toolbar label={t("editor.tools.label")} orientation="vertical">
      {tools.map((id) => {
        const known = KNOWN_TOOLS[id];
        const command = toolCommands[id];
        const name = known === undefined ? id : t(known.name);
        const shortcut =
          command === undefined ? undefined : shortcutsFor(command, ctx.services.applePlatform)[0];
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
      <PlaceImageButton ctx={ctx} client={client} />
      <ToggleButton
        icon={Pin}
        label={t("editor.tools.lock")}
        caption={t("editor.tools.lockCaption")}
        tooltip={t("editor.tools.lock")}
        isSelected={locked}
        onChange={(selected) => {
          client.dispatch({ type: "SetToolLock", locked: selected }).catch(() => undefined);
        }}
      />
    </Toolbar>
  );
}

/** "Image": runs "Place image…" (SPEC-EDT-004 section 8); a button, never pressed. */
function PlaceImageButton({ ctx, client }: { ctx: CommandContext; client: EngineClient }) {
  // Enabled with an editable document, so it follows the document's information.
  useStore(client.viewModels.documentInfo);
  const spec = ctx.services.commands.getCommand("file.placeImage");
  if (spec === undefined) return null;
  const name = t(spec.titleKey);
  const shortcut = shortcutsFor(spec, ctx.services.applePlatform)[0];
  return (
    <ToggleButton
      icon={ImagePlus}
      label={name}
      caption={t("editor.tools.image")}
      tooltip={
        shortcut === undefined
          ? name
          : t("editor.tools.tooltip", {
              name,
              shortcut: formatShortcut(shortcut, ctx.services.applePlatform),
            })
      }
      isSelected={false}
      isDisabled={!spec.isEnabled(ctx)}
      onChange={() => {
        ctx.services.commands.runCommand(spec.id, ctx);
      }}
    />
  );
}
