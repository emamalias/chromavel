// The editor, `/edit/:projectId` (SPEC-EDT-010 FR-3, FR-7 – FR-14). Any identifier shows
// the same new design until stored projects arrive (M3.11; SPEC-EDT-001 step 8). Each
// region is a landmark that F6 and Shift+F6 reach (FR-12). The arrangement follows the
// design editors people know: a coloured header with the menus and the title, a category
// rail whose items open the flyout panel beside it, the canvas on its ground, the
// Properties panel as a card on that ground, and a slim bottom bar with the zoom.

import { Layers, Region, SlidersHorizontal } from "@chromavel/ui";
import { useEffect, useRef } from "react";
import { useStore } from "zustand";

import { BrandMark } from "../app/BrandMark";
import { CommandToggle } from "../app/CommandToggle";
import { EngineStatus } from "../app/EngineStatus";
import { MenuBar } from "../app/MenuBar";
import { RegionBoundary } from "../app/RegionBoundary";
import { useScreen } from "../app/useScreen";
import { appMenus } from "../commands/app-commands";
import { useCommandContext } from "../commands/useCommands";
import { t } from "../i18n/messages";
import { openNewDesign } from "./canvas-host";
import { CanvasHost } from "./CanvasHost";
import styles from "./Editor.module.css";
import { Panel } from "./Panel";
import { ToolRail } from "./ToolRail";
import { ZoomControl } from "./ZoomControl";

export function EditorScreen() {
  const title = t("editor.untitled");
  const heading = useScreen(title);
  const ctx = useCommandContext("editor");
  const panels = useStore(ctx.services.ui, (state) => state.panels);
  const canvasHost = useRef<HTMLElement>(null);
  const focusCanvas = () => canvasHost.current?.focus();
  const { client } = ctx.services;
  useEffect(() => {
    if (client === null) return;
    openNewDesign(client, {
      name: title,
      pageName: t("editor.newDesign.page"),
      artboardName: t("editor.newDesign.artboard"),
    });
  }, [client, title]);
  return (
    <div className={styles.editor}>
      <Region role="banner" label={t("region.menuBar")} scheme="dark" className={styles.menuBar}>
        <RegionBoundary>
          <BrandMark />
          <MenuBar menus={appMenus} ctx={ctx} />
          <span className={styles.divider} />
          <h1 ref={heading} tabIndex={-1} className={styles.title}>
            {title}
          </h1>
          <div className={styles.headerEnd}>
            <CommandToggle id="view.togglePropertiesPanel" icon={SlidersHorizontal} ctx={ctx} />
          </div>
        </RegionBoundary>
      </Region>
      <div className={styles.middle}>
        <div className={styles.row}>
          <Region role="region" label={t("editor.region.tools")} className={styles.toolRail}>
            <RegionBoundary>
              {client !== null && <ToolRail ctx={ctx} client={client} />}
              <hr className={styles.railDivider} />
              <CommandToggle
                id="view.toggleLayersPanel"
                icon={Layers}
                caption={t("editor.region.layers")}
                ctx={ctx}
              />
            </RegionBoundary>
          </Region>
          {panels.left && (
            <Panel
              side="left"
              title={t("editor.region.layers")}
              empty={t("editor.layers.empty")}
              onFocusLost={focusCanvas}
            />
          )}
          <CanvasHost ref={canvasHost} />
          {panels.right && (
            <Panel
              side="right"
              title={t("editor.region.properties")}
              empty={t("editor.properties.empty")}
              onFocusLost={focusCanvas}
            />
          )}
        </div>
      </div>
      <Region role="contentinfo" label={t("region.statusBar")} className={styles.statusBar}>
        <RegionBoundary>
          <EngineStatus />
          {client !== null && <ZoomControl ctx={ctx} client={client} />}
        </RegionBoundary>
      </Region>
    </div>
  );
}
