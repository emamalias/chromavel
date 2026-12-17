// The canvas host (SPEC-EDT-010 FR-13, SPEC-EDT-001 sections 5 and 8): the `main` landmark
// named "Canvas", holding one focusable `application` element of the same name, with a
// description pointing to the Layers panel, in which the engine's canvas is drawn (hidden
// from assistive technology), and a polite live region. While the engine starts, it says so
// visually, and the status bar announces it. The live region announces selection changes
// (SPEC-EDT-002 FR-16). Wheel, pinch, pointer and key input over the
// canvas go to the engine, and the canvas shows the engine's cursor (`canvas-input.ts`). Without an engine client (component
// tests) it draws nothing. The forwarded ref is the focusable element.

import { Region } from "@chromavel/ui";
import { type Ref, useEffect, useId, useImperativeHandle, useRef } from "react";
import { useStore } from "zustand";

import { RegionBoundary } from "../app/RegionBoundary";
import { useServices } from "../app/services";
import { t } from "../i18n/messages";
import { connectCanvas } from "./canvas-host";
import { connectCursor, connectInput } from "./canvas-input";
import styles from "./Editor.module.css";
import { connectAnnouncer } from "./selection-announcer";

export function CanvasHost({ ref }: { ref?: Ref<HTMLElement> }) {
  const { engine, client, theme, applePlatform } = useServices();
  const starting = useStore(engine, (state) => state.status === "starting");
  const layer = useRef<HTMLDivElement>(null);
  const live = useRef<HTMLDivElement>(null);
  useImperativeHandle(ref, () => layer.current as HTMLElement, []);
  const description = useId();
  useEffect(() => {
    const element = layer.current;
    if (element === null || client === null) return;
    const disconnectCanvas = connectCanvas(element, client, {
      className: styles.canvas ?? "",
      onThemeChange: (listener) => theme.subscribe(listener),
    });
    const disconnectInput = connectInput(element, client, {
      applePlatform,
      selectionEmpty: () => client.viewModels.selection.getState().state.ids.length === 0,
    });
    const disconnectCursor = connectCursor(element, client.viewModels.tool);
    const region = live.current;
    const disconnectAnnouncer =
      region === null
        ? () => undefined
        : connectAnnouncer(
            region,
            client.viewModels.selection,
            (id) => client.viewModels.layerTree.getState().byId.get(id)?.name,
          );
    return () => {
      disconnectAnnouncer();
      disconnectCursor();
      disconnectInput();
      disconnectCanvas();
    };
  }, [client, theme, applePlatform]);
  return (
    <Region role="main" label={t("editor.region.canvas")} className={styles.canvasHost}>
      <RegionBoundary>
        <div
          ref={layer}
          role="application"
          aria-label={t("editor.region.canvas")}
          aria-describedby={description}
          // The canvas is one control that takes keys itself (SPEC-EDT-001 section 8).
          // eslint-disable-next-line jsx-a11y/no-noninteractive-tabindex
          tabIndex={0}
          className={styles.canvasLayer}
        />
        <p id={description} hidden>
          {t("editor.canvas.description")}
        </p>
        <div ref={live} aria-live="polite" className={styles.liveRegion} />
        {starting && (
          <p aria-hidden className={styles.loading}>
            {t("engine.starting")}
          </p>
        )}
      </RegionBoundary>
    </Region>
  );
}
