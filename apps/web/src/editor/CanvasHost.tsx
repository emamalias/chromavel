// The canvas host (SPEC-EDT-010 FR-13): one focusable element named "Canvas", holding the
// canvas (hidden from assistive technology) and a polite live region. It draws nothing
// until the engine renders (M2.4); while the engine starts, it says so visually, and the
// status bar announces it.

import { Region } from "@chromavel/ui";
import type { Ref } from "react";
import { useStore } from "zustand";

import { RegionBoundary } from "../app/RegionBoundary";
import { useServices } from "../app/services";
import { t } from "../i18n/messages";
import styles from "./Editor.module.css";

export function CanvasHost({ ref }: { ref?: Ref<HTMLElement> }) {
  const { engine } = useServices();
  const starting = useStore(engine, (state) => state.status === "starting");
  return (
    <Region
      role="main"
      label={t("editor.region.canvas")}
      tabIndex={0}
      className={styles.canvasHost}
      {...(ref === undefined ? {} : { ref })}
    >
      <RegionBoundary>
        <canvas aria-hidden className={styles.canvas} />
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
