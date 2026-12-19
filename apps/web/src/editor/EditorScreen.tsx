// The editor, `/edit/:projectId` (SPEC-EDT-010 FR-3, FR-7 – FR-14). Any identifier shows
// the same new design until stored projects arrive (M3.11; SPEC-EDT-001 step 8). Each
// region is a landmark that F6 and Shift+F6 reach (FR-12). The arrangement follows the
// design editors people know: a coloured header with the menus and the title, a category
// rail whose items open the flyout panel beside it, the canvas on its ground, the
// Properties panel as a card on that ground, and a slim bottom bar with the zoom and, while
// images are being placed for longer than 300 ms, a busy indicator (SPEC-EDT-004 FR-25).
// Docked panels have resize handles toward the canvas; which panels are open and their
// widths are preferences, applied before the first paint (SPEC-EDT-006 FR-36 – FR-40).

import { Layers, Region, SlidersHorizontal } from "@chromavel/ui";
import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { useStore } from "zustand";

import { BrandMark } from "../app/BrandMark";
import { CommandToggle } from "../app/CommandToggle";
import { EngineStatus } from "../app/EngineStatus";
import { MenuBar } from "../app/MenuBar";
import { RegionBoundary } from "../app/RegionBoundary";
import { useServices } from "../app/services";
import { useScreen } from "../app/useScreen";
import { appMenus } from "../commands/app-commands";
import { useCommandContext } from "../commands/useCommands";
import { AlignmentBar } from "../features/arrange/AlignmentBar";
import { LayersPanel } from "../features/layers/LayersPanel";
import { PropertiesPanel } from "../features/properties/PropertiesPanel";
import { t } from "../i18n/messages";
import { PANEL_LIMITS } from "../stores/preferences";
import { openNewDesign } from "./canvas-host";
import { CanvasHost } from "./CanvasHost";
import styles from "./Editor.module.css";
import { Panel } from "./Panel";
import { type LayoutMetrics, measureLayout, panelLayout, sameMetrics } from "./panel-layout";
import { BUSY_DELAY_MS } from "./place-images";
import { ResizeHandle } from "./ResizeHandle";
import { ToolRail } from "./ToolRail";
import { ZoomControl } from "./ZoomControl";

export function EditorScreen() {
  const title = t("editor.untitled");
  const heading = useScreen(title);
  const ctx = useCommandContext("editor");
  const { preferences } = ctx.services;
  const panels = useStore(preferences, (state) => state.panels);
  const row = useRef<HTMLDivElement>(null);
  const [metrics, setMetrics] = useState<LayoutMetrics | null>(null);
  const measure = useCallback(() => {
    const element = row.current;
    if (element === null) return;
    const child = (name: string | undefined) =>
      name === undefined ? null : element.querySelector<HTMLElement>(`:scope > .${name}`);
    const canvas = child(styles.canvasHost);
    if (canvas === null) return;
    const next = measureLayout(element, canvas, {
      left: child(styles.left),
      right: child(styles.right),
    });
    setMetrics((previous) => (sameMetrics(previous, next) ? previous : next));
  }, []);
  // Before the first paint, and again whenever a panel opens, closes or is resized.
  useLayoutEffect(measure, [measure, panels]);
  useLayoutEffect(() => {
    const element = row.current;
    if (element === null || typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    return () => {
      observer.disconnect();
    };
  }, [measure]);
  const layout = panelLayout(panels, metrics);
  const resizable = metrics !== null && layout.docked;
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
        <div ref={row} className={styles.row}>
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
          {panels.left.open && (
            <Panel
              side="left"
              title={t("editor.region.layers")}
              empty={t("editor.layers.empty")}
              onFocusLost={focusCanvas}
              width={layout.widths.left}
              handle={
                resizable && (
                  <ResizeHandle
                    side="left"
                    label={t("editor.resize.left")}
                    value={layout.values.left}
                    min={PANEL_LIMITS.left.min}
                    max={layout.max.left}
                    onChange={(width) => {
                      preferences.getState().setPanelWidth("left", width);
                    }}
                    onReset={() => {
                      preferences.getState().setPanelWidth("left", null);
                    }}
                  />
                )
              }
            >
              {client !== null ? <LayersPanel client={client} ctx={ctx} /> : undefined}
            </Panel>
          )}
          <CanvasHost ref={canvasHost} ctx={ctx} />
          {panels.right.open && (
            <Panel
              side="right"
              title={t("editor.region.properties")}
              empty={t("editor.properties.empty")}
              onFocusLost={focusCanvas}
              width={layout.widths.right}
              handle={
                resizable && (
                  <ResizeHandle
                    side="right"
                    label={t("editor.resize.right")}
                    value={layout.values.right}
                    min={PANEL_LIMITS.right.min}
                    max={layout.max.right}
                    onChange={(width) => {
                      preferences.getState().setPanelWidth("right", width);
                    }}
                    onReset={() => {
                      preferences.getState().setPanelWidth("right", null);
                    }}
                  />
                )
              }
            >
              <div className={styles.panelStack}>
                <AlignmentBar ctx={ctx} />
                {client !== null ? <PropertiesPanel client={client} /> : undefined}
              </div>
            </Panel>
          )}
        </div>
      </div>
      <Region role="contentinfo" label={t("region.statusBar")} className={styles.statusBar}>
        <RegionBoundary>
          <EngineStatus />
          <PlacingStatus />
          {client !== null && <ZoomControl ctx={ctx} client={client} />}
        </RegionBoundary>
      </Region>
    </div>
  );
}

/** "Placing images…" once placements have run for 300 ms, announced politely (FR-25). */
function PlacingStatus() {
  const { ui } = useServices();
  const placing = useStore(ui, (state) => state.placing > 0);
  const [shown, setShown] = useState(false);
  useEffect(() => {
    if (!placing) return;
    const timer = setTimeout(() => {
      setShown(true);
    }, BUSY_DELAY_MS);
    return () => {
      clearTimeout(timer);
      setShown(false);
    };
  }, [placing]);
  return (
    <p aria-live="polite" className={styles.placing} data-testid="placing-status">
      {placing && shown && (
        <>
          <span aria-hidden className={styles.busy} />
          {t("place.busy")}
        </>
      )}
    </p>
  );
}
