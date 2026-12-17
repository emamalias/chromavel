// The canvas host (SPEC-EDT-010 FR-13, SPEC-EDT-001 section 5): one focusable element named
// "Canvas", holding the canvas the engine draws on (hidden from assistive technology) and a
// polite live region. While the engine starts, it says so visually, and the status bar
// announces it. Wheel, pinch and pan drags over the canvas go to the engine
// (`canvas-input.ts`). Without an engine client (component tests) it draws nothing.

import { Region } from "@chromavel/ui";
import { type Ref, useEffect, useRef } from "react";
import { useStore } from "zustand";

import { RegionBoundary } from "../app/RegionBoundary";
import { useServices } from "../app/services";
import { t } from "../i18n/messages";
import { connectCanvas } from "./canvas-host";
import { connectInput } from "./canvas-input";
import styles from "./Editor.module.css";

export function CanvasHost({ ref }: { ref?: Ref<HTMLElement> }) {
  const { engine, client, theme, applePlatform } = useServices();
  const starting = useStore(engine, (state) => state.status === "starting");
  const layer = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const element = layer.current;
    if (element === null || client === null) return;
    const disconnectCanvas = connectCanvas(element, client, {
      className: styles.canvas ?? "",
      onThemeChange: (listener) => theme.subscribe(listener),
    });
    const disconnectInput = connectInput(element, client, { applePlatform });
    return () => {
      disconnectInput();
      disconnectCanvas();
    };
  }, [client, theme, applePlatform]);
  return (
    <Region
      role="main"
      label={t("editor.region.canvas")}
      tabIndex={0}
      className={styles.canvasHost}
      {...(ref === undefined ? {} : { ref })}
    >
      <RegionBoundary>
        <div ref={layer} className={styles.canvasLayer} />
        <div aria-live="polite" className={styles.liveRegion} />
        {starting && (
          <p aria-hidden className={styles.loading}>
            {t("engine.starting")}
          </p>
        )}
      </RegionBoundary>
    </Region>
  );
}
